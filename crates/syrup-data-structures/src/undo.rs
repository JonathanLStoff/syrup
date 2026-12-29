use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use crate::tree::{Change, ChangeKind, Subscription, Tree, TreeError};

/// How much history to keep. The oldest steps go first, once both limits are passed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HistoryLimits {
    pub bytes: usize,
    pub least_steps: usize,
}

impl Default for HistoryLimits {
    fn default() -> Self {
        Self {
            bytes: 30_000_000,
            least_steps: 30,
        }
    }
}

struct Step {
    name: String,
    changes: Vec<Change>,
    size: usize,
}

struct History {
    limits: HistoryLimits,
    undo: VecDeque<Step>,
    redo: Vec<Step>,
    next_name: Option<String>,
    size: usize,
    paused: bool,
}

/// Records every change to a tree and everything below it, so that it can be undone.
pub struct UndoManager {
    history: Rc<RefCell<History>>,
    _subscription: Subscription,
}

impl std::fmt::Debug for UndoManager {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let history = self.history.borrow();
        formatter
            .debug_struct("UndoManager")
            .field("undo", &history.undo.len())
            .field("redo", &history.redo.len())
            .finish_non_exhaustive()
    }
}

fn tree_size(tree: &Tree) -> usize {
    let properties = tree.property_names();
    let own: usize = properties
        .iter()
        .map(|name| name.len() + tree.get(name).map_or(0, |value| value.size()))
        .sum();
    size_of::<Change>() + own + tree.children().iter().map(tree_size).sum::<usize>()
}

fn change_size(change: &Change) -> usize {
    size_of::<Change>()
        + match &change.what {
            ChangeKind::Property { name, old, new } => {
                name.len()
                    + [old, new]
                        .into_iter()
                        .flatten()
                        .map(|value| value.size())
                        .sum::<usize>()
            }
            ChangeKind::ChildRemoved { child, .. } | ChangeKind::ChildAdded { child, .. } => {
                tree_size(child)
            }
            ChangeKind::ChildMoved { .. } => 0,
        }
}

impl History {
    fn record(&mut self, change: &Change) {
        if self.paused {
            return;
        }
        self.size -= self.redo.drain(..).map(|step| step.size).sum::<usize>();
        if let Some(name) = self.next_name.take() {
            self.undo.push_back(Step {
                name,
                changes: Vec::new(),
                size: 0,
            });
        } else if self.undo.is_empty() {
            self.undo.push_back(Step {
                name: String::new(),
                changes: Vec::new(),
                size: 0,
            });
        }
        if let Some(step) = self.undo.back_mut() {
            let before = step.size;
            match (step.changes.last_mut(), &change.what) {
                (
                    Some(Change {
                        tree,
                        what: ChangeKind::Property { name, new, .. },
                    }),
                    ChangeKind::Property {
                        name: next_name,
                        new: next,
                        ..
                    },
                ) if tree.is_same(&change.tree) && name == next_name => {
                    step.size -= new.as_ref().map_or(0, |value| value.size());
                    step.size += next.as_ref().map_or(0, |value| value.size());
                    new.clone_from(next);
                }
                _ => {
                    step.size += change_size(change);
                    step.changes.push(change.clone());
                }
            }
            self.size = self.size - before + step.size;
        }
        while self.size > self.limits.bytes && self.undo.len() > self.limits.least_steps.max(1) {
            if let Some(step) = self.undo.pop_front() {
                self.size -= step.size;
            }
        }
    }
}

fn revert(change: &Change) -> Result<(), TreeError> {
    let tree = &change.tree;
    match &change.what {
        ChangeKind::Property { name, old, .. } => tree.replace(name, old.clone()),
        ChangeKind::ChildAdded { index, .. } => {
            tree.remove_child(*index)?;
        }
        ChangeKind::ChildRemoved { index, child } => tree.insert(*index, child)?,
        ChangeKind::ChildMoved { from, to } => tree.move_child(*to, *from)?,
    }
    Ok(())
}

fn repeat(change: &Change) -> Result<(), TreeError> {
    let tree = &change.tree;
    match &change.what {
        ChangeKind::Property { name, new, .. } => tree.replace(name, new.clone()),
        ChangeKind::ChildAdded { index, child } => tree.insert(*index, child)?,
        ChangeKind::ChildRemoved { index, .. } => {
            tree.remove_child(*index)?;
        }
        ChangeKind::ChildMoved { from, to } => tree.move_child(*from, *to)?,
    }
    Ok(())
}

impl UndoManager {
    pub fn new(tree: &Tree, limits: HistoryLimits) -> Self {
        let history = Rc::new(RefCell::new(History {
            limits,
            undo: VecDeque::new(),
            redo: Vec::new(),
            next_name: None,
            size: 0,
            paused: false,
        }));
        let target = Rc::clone(&history);
        Self {
            history,
            _subscription: tree.listen(move |change| target.borrow_mut().record(change)),
        }
    }

    /// Makes the following changes one step, with a name to show in a menu.
    /// Repeated changes to the same property within a step are stored once.
    pub fn begin(&self, name: &str) {
        self.history.borrow_mut().next_name = Some(name.to_owned());
    }

    /// The name of the step that [`UndoManager::undo`] would take back.
    pub fn undo_name(&self) -> Option<String> {
        self.history
            .borrow()
            .undo
            .back()
            .map(|step| step.name.clone())
    }

    pub fn redo_name(&self) -> Option<String> {
        self.history
            .borrow()
            .redo
            .last()
            .map(|step| step.name.clone())
    }

    /// Takes back the last step. Returns `false` if there is none.
    ///
    /// Changes that listeners make while a step is being taken back are not recorded.
    ///
    /// It fails if a listener changed the tree while a step was being taken back. The history is
    /// then cleared, because it no longer matches the tree.
    pub fn undo(&self) -> Result<bool, TreeError> {
        let step = self.history.borrow_mut().undo.pop_back();
        self.apply(
            step,
            |step| step.changes.iter().rev().try_for_each(revert),
            |history, step| {
                history.redo.push(step);
            },
        )
    }

    /// Repeats the last step taken back. Returns `false` if there is none.
    /// It can fail in the same way as [`UndoManager::undo`].
    pub fn redo(&self) -> Result<bool, TreeError> {
        let step = self.history.borrow_mut().redo.pop();
        self.apply(
            step,
            |step| step.changes.iter().try_for_each(repeat),
            |history, step| {
                history.undo.push_back(step);
            },
        )
    }

    fn apply(
        &self,
        step: Option<Step>,
        run: impl FnOnce(&Step) -> Result<(), TreeError>,
        store: impl FnOnce(&mut History, Step),
    ) -> Result<bool, TreeError> {
        let Some(step) = step else {
            return Ok(false);
        };
        self.history.borrow_mut().paused = true;
        let result = run(&step);
        let mut history = self.history.borrow_mut();
        history.paused = false;
        if history.next_name.is_none() {
            history.next_name = Some(String::new());
        }
        match result {
            Ok(()) => {
                store(&mut history, step);
                Ok(true)
            }
            Err(error) => {
                history.undo.clear();
                history.redo.clear();
                history.size = 0;
                Err(error)
            }
        }
    }

    pub fn clear(&self) {
        let mut history = self.history.borrow_mut();
        history.undo.clear();
        history.redo.clear();
        history.size = 0;
    }
}
