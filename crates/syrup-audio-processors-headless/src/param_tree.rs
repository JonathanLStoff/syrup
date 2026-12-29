use std::cell::{Cell, RefCell};
use std::rc::Rc;

use syrup_data_structures::{ChangeKind, Subscription, Tree, Value};

use crate::{EditorHost, ParamEdit};

/// Keeps a [`Tree`] and the parameters of an open editor the same, so that listeners, undo and
/// saving work for parameters as for any other tree.
///
/// Each parameter is a property with its id as the name and its plain value. A change in the tree
/// goes to the host as one gesture. Call [`ParamTree::refresh`] from the editor's timer to bring in
/// what the host changed. Use it on the interface thread.
pub struct ParamTree {
    tree: Tree,
    host: Rc<dyn EditorHost>,
    seen: RefCell<Vec<f64>>,
    is_refreshing: Rc<Cell<bool>>,
    _subscription: Subscription,
}

impl std::fmt::Debug for ParamTree {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_tuple("ParamTree")
            .field(&self.tree)
            .finish()
    }
}

impl ParamTree {
    /// Follows the parameters in `tree`. The values of the parameters win over those in the tree.
    pub fn new(tree: Tree, host: Rc<dyn EditorHost>) -> Self {
        let params = host.params();
        let seen: Vec<f64> = (0..params.len()).map(|index| params.get(index)).collect();
        for (index, value) in seen.iter().enumerate() {
            tree.set(&params.spec(index).id, *value);
        }
        let is_refreshing = Rc::new(Cell::new(false));
        let (target, is_busy) = (Rc::clone(&host), Rc::clone(&is_refreshing));
        let own = tree.clone();
        let subscription = tree.listen(move |change| {
            if is_busy.get() || !change.tree.is_same(&own) {
                return;
            }
            let ChangeKind::Property { name, new, .. } = &change.what else {
                return;
            };
            let params = target.params();
            let Some(index) = params.index_of(name) else {
                return;
            };
            let value = match new {
                Some(Value::Bool(value)) => f64::from(u8::from(*value)),
                Some(value) => value.as_f64().unwrap_or(params.get(index)),
                None => params.spec(index).default,
            };
            let value = params.spec(index).constrain(value);
            if new.as_ref().and_then(Value::as_f64) != Some(value) {
                own.set(name, value);
            } else if value != params.get(index) {
                target.edit(ParamEdit::Begin { index });
                target.edit(ParamEdit::Change { index, value });
                target.edit(ParamEdit::End { index });
            }
        });
        Self {
            tree,
            host,
            seen: RefCell::new(seen),
            is_refreshing,
            _subscription: subscription,
        }
    }

    pub fn tree(&self) -> &Tree {
        &self.tree
    }

    /// Copies the values that changed since the last call into the tree.
    pub fn refresh(&self) {
        let params = self.host.params();
        for index in 0..params.len() {
            let value = params.get(index);
            if std::mem::replace(&mut self.seen.borrow_mut()[index], value) == value {
                continue;
            }
            self.is_refreshing.set(true);
            self.tree.set(&params.spec(index).id, value);
            self.is_refreshing.set(false);
        }
    }
}
