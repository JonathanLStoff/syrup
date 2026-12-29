use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use syrup_audio_processors_headless::{EditorHost, ParamEdit, ParamStore};
use syrup_events::{call_async, is_message_thread};

thread_local! {
    static HOSTS: RefCell<HashMap<u64, Rc<dyn EditorHost>>> = RefCell::default();
}

/// Connects components to the parameters and the host of a plugin.
///
/// Copies go anywhere. On Linux the components run on a thread of their own, and what they do
/// reaches the host on the message thread.
#[derive(Clone, Debug)]
pub struct EditorLink {
    params: ParamStore,
    id: u64,
}

impl EditorLink {
    pub(crate) fn open(host: Rc<dyn EditorHost>) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let params = host.params().clone();
        HOSTS.with_borrow_mut(|hosts| hosts.insert(id, host));
        Self { params, id }
    }

    /// Everything after this has no effect.
    pub(crate) fn close(&self) {
        let host = HOSTS.with_borrow_mut(|hosts| hosts.remove(&self.id));
        drop(host);
    }

    pub fn params(&self) -> &ParamStore {
        &self.params
    }

    /// Applies a change the user made and passes it to the host.
    /// Put `Begin` before the first change of a gesture and `End` after the last.
    pub fn edit(&self, edit: ParamEdit) {
        if !is_message_thread()
            && let ParamEdit::Change { index, value } = edit
        {
            self.params.set(index, value);
        }
        self.with_host(move |host| host.edit(edit));
    }

    /// Tells the host that the plugin has new data to save besides the parameters.
    pub fn state_changed(&self) {
        self.with_host(|host| host.state_changed());
    }

    /// Asks the host for another window size in points.
    pub fn request_size(&self, width: u32, height: u32) {
        self.with_host(move |host| {
            host.request_size(width, height);
        });
    }

    /// Shows the host's own menu for a parameter, or for the whole plugin. The position is in
    /// points from the top left of the editor.
    pub fn show_menu(&self, index: Option<usize>, x: u32, y: u32) {
        self.with_host(move |host| {
            host.show_menu(index, x, y);
        });
    }

    fn with_host(&self, run: impl FnOnce(&dyn EditorHost) + Send + 'static) {
        let id = self.id;
        let run = move || {
            let host = HOSTS.with_borrow(|hosts| hosts.get(&id).cloned());
            if let Some(host) = host {
                run(&*host);
            }
        };
        if is_message_thread() {
            run();
        } else {
            let _ = call_async(run);
        }
    }
}

impl EditorHost for EditorLink {
    fn params(&self) -> &ParamStore {
        &self.params
    }

    fn edit(&self, edit: ParamEdit) {
        Self::edit(self, edit);
    }

    fn state_changed(&self) {
        Self::state_changed(self);
    }

    /// The answer comes later than this returns, so it is always `true`.
    fn request_size(&self, width: u32, height: u32) -> bool {
        Self::request_size(self, width, height);
        true
    }
}
