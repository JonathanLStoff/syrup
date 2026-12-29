//! Passes descriptions on to the screen readers of each system.

use std::collections::HashMap;

use accesskit::{
    Action, ActionData, ActionHandler, ActionRequest, ActivationHandler, Node, NodeId,
    Role as NativeRole, TextPosition, TextSelection, Toggled, TreeId, TreeInfo, TreeUpdate,
};
use baseview::WindowContext;
use unicode_segmentation::UnicodeSegmentation;

use crate::access::{AccessAction, AccessNode, Description, Role};
use crate::{ComponentId, Tree};

const ROOT: NodeId = NodeId(0);

/// Tells the window that somebody listens.
pub(crate) struct Activation<F>(pub(crate) F);

impl<F: FnMut()> ActivationHandler for Activation<F> {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        (self.0)();
        None
    }
}

pub(crate) struct Requests<F>(pub(crate) F);

impl<F: FnMut(ActionRequest)> ActionHandler for Requests<F> {
    fn do_action(&mut self, request: ActionRequest) {
        (self.0)(request);
    }
}

/// A component, or one of its parts, or the text in one of them.
type Key = (ComponentId, Option<u32>, bool);

pub(crate) struct Bridge {
    adapter: system::Adapter,
    ids: HashMap<Key, NodeId>,
    keys: HashMap<NodeId, Key>,
    next: u64,
    /// What the system knows, to pass on changes only.
    known: HashMap<NodeId, Node>,
    focus: NodeId,
}

impl Bridge {
    /// Has to run before the window shows for the first time.
    pub(crate) fn new(
        window: &WindowContext,
        activated: impl FnMut() + Send + 'static,
        asked: impl FnMut(ActionRequest) + Send + 'static,
    ) -> Option<Self> {
        Some(Self {
            adapter: system::Adapter::new(window, Activation(activated), Requests(asked))?,
            ids: HashMap::new(),
            keys: HashMap::new(),
            next: 1,
            known: HashMap::new(),
            focus: ROOT,
        })
    }

    /// Starts over, because a new screen reader knows nothing yet.
    pub(crate) fn forget(&mut self) {
        self.known.clear();
    }

    pub(crate) fn set_focused(&mut self, is_focused: bool) {
        self.adapter.set_focused(is_focused);
    }

    fn id(&mut self, key: Key) -> NodeId {
        *self.ids.entry(key).or_insert_with(|| {
            let id = NodeId(self.next);
            self.next += 1;
            self.keys.insert(id, key);
            id
        })
    }

    /// Passes on what changed. `scale` is how many pixels a point has.
    pub(crate) fn update(&mut self, tree: &mut Tree, title: &str, scale: f64) {
        let mut nodes = Vec::new();
        let mut focus = ROOT;
        let top = tree.access_nodes();
        let children: Vec<_> = top
            .into_iter()
            .map(|node| self.convert(node, scale, &mut nodes, &mut focus))
            .collect();
        let mut root = Node::new(NativeRole::Window);
        root.set_label(title);
        root.set_children(children);
        nodes.push((ROOT, root));

        let is_first = self.known.is_empty();
        let known = std::mem::take(&mut self.known);
        self.known = nodes.iter().cloned().collect();
        let current = &self.known;
        let (ids, keys) = (&mut self.ids, &mut self.keys);
        ids.retain(|_, id| current.contains_key(id));
        keys.retain(|id, _| current.contains_key(id));
        nodes.retain(|(id, node)| known.get(id) != Some(node));
        if nodes.is_empty() && self.focus == focus {
            return;
        }
        self.focus = focus;
        self.adapter.update(TreeUpdate {
            nodes,
            tree: is_first.then(|| TreeInfo::new(ROOT)),
            tree_id: TreeId::ROOT,
            focus,
        });
    }

    fn convert(
        &mut self,
        node: AccessNode,
        scale: f64,
        nodes: &mut Vec<(NodeId, Node)>,
        focus: &mut NodeId,
    ) -> NodeId {
        let key = (node.component, node.part, false);
        let id = self.id(key);
        if node.has_focus {
            *focus = id;
        }
        let mut native = native(&node.description);
        let area = node.area.scale_from_origin(scale);
        native.set_bounds(accesskit::Rect {
            x0: area.x0,
            y0: area.y0,
            x1: area.x1,
            y1: area.y1,
        });
        if node.accepts_focus {
            native.add_action(Action::Focus);
        }
        native.add_action(Action::ScrollIntoView);
        let mut children: Vec<_> = node
            .children
            .into_iter()
            .map(|child| self.convert(child, scale, nodes, focus))
            .collect();
        if node.description.role == Role::TextField {
            let run = self.id((node.component, node.part, true));
            let text = node.description.value.as_deref().unwrap_or_default();
            nodes.push((run, text_run(text)));
            children.push(run);
            if let Some((anchor, caret)) = node.description.selection {
                let position = |byte: usize| TextPosition {
                    node: run,
                    character_index: text
                        .grapheme_indices(true)
                        .take_while(|(start, _)| *start < byte)
                        .count(),
                };
                native.set_text_selection(TextSelection {
                    anchor: position(anchor),
                    focus: position(caret),
                });
            }
        }
        native.set_children(children);
        nodes.push((id, native));
        id
    }

    /// Does what a screen reader asks for.
    pub(crate) fn answer(&self, request: ActionRequest, tree: &mut Tree) {
        let Some((component, part, _)) = self.keys.get(&request.target_node).copied() else {
            return;
        };
        let text = |tree: &Tree| tree.describe(component).and_then(|shown| shown.value);
        let action = match (request.action, request.data) {
            (Action::Focus, _) => {
                tree.set_focus(Some(component));
                return;
            }
            (Action::Click, _) => AccessAction::Press,
            (Action::Increment, _) => AccessAction::Increase,
            (Action::Decrement, _) => AccessAction::Decrease,
            (Action::Expand, _) => AccessAction::Open,
            (Action::Collapse, _) => AccessAction::Close,
            (Action::ScrollIntoView, _) => AccessAction::Reveal,
            (Action::SetValue, Some(ActionData::NumericValue(value))) => {
                AccessAction::SetNumber(value)
            }
            (Action::SetValue, Some(ActionData::Value(text))) => AccessAction::SetText(text.into()),
            (Action::SetTextSelection, Some(ActionData::SetTextSelection(selection))) => {
                let text = text(tree).unwrap_or_default();
                let byte = |index: usize| {
                    let start = text.grapheme_indices(true).nth(index);
                    start.map_or(text.len(), |(start, _)| start)
                };
                let [anchor, caret] = [selection.anchor, selection.focus]
                    .map(|position| byte(position.character_index));
                AccessAction::Select(anchor..caret)
            }
            _ => return,
        };
        tree.act(component, part, &action);
    }
}

fn native(description: &Description) -> Node {
    let role = match description.role {
        Role::Group => NativeRole::Group,
        Role::Window => NativeRole::Window,
        Role::Dialog => NativeRole::Dialog,
        Role::Label => NativeRole::Label,
        Role::Heading => NativeRole::Heading,
        Role::Image => NativeRole::Image,
        Role::Button => NativeRole::Button,
        Role::Switch => NativeRole::Switch,
        Role::Slider => NativeRole::Slider,
        Role::ComboBox => NativeRole::ComboBox,
        Role::TextField => NativeRole::TextInput,
        Role::Meter => NativeRole::Meter,
        Role::List => NativeRole::ListBox,
        Role::ListItem => NativeRole::ListBoxOption,
        Role::Tree => NativeRole::Tree,
        Role::TreeItem => NativeRole::TreeItem,
        Role::Table => NativeRole::Group,
        Role::Menu => NativeRole::Menu,
        Role::MenuItem => NativeRole::MenuItem,
        Role::MenuBar => NativeRole::MenuBar,
    };
    let mut node = Node::new(role);
    if description.role == Role::Label {
        node.set_value(description.name.as_str());
    } else if !description.name.is_empty() {
        node.set_label(description.name.as_str());
    }
    if let Some(value) = &description.value {
        node.set_value(value.as_str());
    }
    if let Some(number) = description.number {
        node.set_numeric_value(number.value);
        node.set_min_numeric_value(number.min);
        node.set_max_numeric_value(number.max);
        if let Some(step) = number.step {
            node.set_numeric_value_step(step);
        }
    }
    if let Some(is_on) = description.is_on {
        node.set_toggled(if is_on { Toggled::True } else { Toggled::False });
    }
    if let Some(is_selected) = description.is_selected {
        node.set_selected(is_selected);
    }
    if let Some(level) = description.level {
        node.set_level(level + 1);
    }
    if let Some((place, count)) = description.place {
        node.set_position_in_set(place + 1);
        node.set_size_of_set(count);
    }
    if description.is_disabled {
        node.set_disabled();
        return node;
    }
    if let Some(is_open) = description.is_open {
        node.set_expanded(is_open);
        node.add_action(if is_open {
            Action::Collapse
        } else {
            Action::Expand
        });
    }
    match description.role {
        Role::Button
        | Role::Switch
        | Role::ComboBox
        | Role::ListItem
        | Role::TreeItem
        | Role::MenuItem => node.add_action(Action::Click),
        Role::Slider => {
            node.add_action(Action::Increment);
            node.add_action(Action::Decrement);
            node.add_action(Action::SetValue);
        }
        Role::TextField => {
            node.add_action(Action::SetValue);
            node.add_action(Action::SetTextSelection);
        }
        _ => {}
    }
    node
}

fn text_run(text: &str) -> Node {
    let mut run = Node::new(NativeRole::TextRun);
    let lengths = text.graphemes(true).map(|part| part.len() as u8);
    run.set_character_lengths(lengths.collect::<Vec<_>>());
    let mut starts = Vec::new();
    let mut was_word = false;
    for (index, part) in text.graphemes(true).enumerate() {
        let is_word = !part.chars().all(char::is_whitespace);
        if is_word && !was_word {
            starts.extend(u8::try_from(index));
        }
        was_word = is_word;
    }
    run.set_word_starts(starts);
    run.set_value(text);
    run
}

#[cfg(windows)]
mod system {
    use accesskit::{ActionHandler, ActivationHandler, TreeUpdate};
    use accesskit_windows::{HWND, SubclassingAdapter};
    use baseview::WindowContext;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible;

    pub(super) struct Adapter(SubclassingAdapter);

    impl Adapter {
        pub(super) fn new(
            window: &WindowContext,
            activation: impl ActivationHandler + Send + 'static,
            actions: impl ActionHandler + Send + 'static,
        ) -> Option<Self> {
            let RawWindowHandle::Win32(handle) = window.window_handle().ok()?.as_raw() else {
                return None;
            };
            let window = handle.hwnd.get() as *mut std::ffi::c_void;
            // SAFETY: a window that is gone counts as hidden.
            if unsafe { IsWindowVisible(window) } != 0 {
                return None;
            }
            let adapter = SubclassingAdapter::new(HWND(window), activation, actions);
            Some(Self(adapter))
        }

        pub(super) fn update(&mut self, update: TreeUpdate) {
            if let Some(events) = self.0.update_if_active(|| update) {
                events.raise();
            }
        }

        /// The adapter sees this itself.
        pub(super) fn set_focused(&mut self, _is_focused: bool) {}
    }
}

#[cfg(target_os = "macos")]
mod system {
    use accesskit::{ActionHandler, ActivationHandler, TreeUpdate};
    use accesskit_macos::SubclassingAdapter;
    use baseview::WindowContext;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    pub(super) struct Adapter(SubclassingAdapter);

    impl Adapter {
        pub(super) fn new(
            window: &WindowContext,
            activation: impl ActivationHandler + Send + 'static,
            actions: impl ActionHandler + Send + 'static,
        ) -> Option<Self> {
            let RawWindowHandle::AppKit(handle) = window.window_handle().ok()?.as_raw() else {
                return None;
            };
            // SAFETY: the view is live, and the window drops this before the view goes away.
            let adapter =
                unsafe { SubclassingAdapter::new(handle.ns_view.as_ptr(), activation, actions) };
            Some(Self(adapter))
        }

        pub(super) fn update(&mut self, update: TreeUpdate) {
            if let Some(events) = self.0.update_if_active(|| update) {
                events.raise();
            }
        }

        pub(super) fn set_focused(&mut self, is_focused: bool) {
            if let Some(events) = self.0.update_view_focus_state(is_focused) {
                events.raise();
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod system {
    use accesskit::{ActionHandler, ActivationHandler, DeactivationHandler, TreeUpdate};
    use baseview::WindowContext;

    pub(super) struct Adapter(accesskit_unix::Adapter);

    /// The window keeps describing itself, and the adapter drops what nobody reads.
    struct Ignore;

    impl DeactivationHandler for Ignore {
        fn deactivate_accessibility(&mut self) {}
    }

    impl Adapter {
        pub(super) fn new(
            _window: &WindowContext,
            activation: impl ActivationHandler + Send + 'static,
            actions: impl ActionHandler + Send + 'static,
        ) -> Option<Self> {
            Some(Self(accesskit_unix::Adapter::new(
                activation, actions, Ignore,
            )))
        }

        pub(super) fn update(&mut self, update: TreeUpdate) {
            self.0.update_if_active(|| update);
        }

        pub(super) fn set_focused(&mut self, is_focused: bool) {
            self.0.update_window_focus_state(is_focused);
        }
    }
}
