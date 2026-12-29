use std::ffi::c_void;
use std::sync::{Arc, Mutex};

use block2::{Block, RcBlock};
use syrup_rt::Workgroup;

/// `AudioUnitRenderContext`
#[repr(C)]
struct RenderContext {
    workgroup: *mut c_void,
    reserved: [u32; 6],
}

/// `AURenderContextObserver`
pub(super) type Observer = *mut Block<dyn Fn(*const c_void)>;

/// The workgroup that the system announced last. The block of [`Context::observer`] may live longer
/// than the plugin, so it shares this.
#[derive(Default)]
pub(super) struct Context(Arc<Mutex<Option<Workgroup>>>);

impl Context {
    /// A block for the system, which owns it from then on.
    pub(super) fn observer(&self) -> Observer {
        let latest = Arc::clone(&self.0);
        RcBlock::into_raw(RcBlock::new(move |context: *const c_void| {
            // SAFETY: the system passes null or a context that lives during the call.
            let workgroup = unsafe {
                let context = context.cast::<RenderContext>().as_ref();
                context.and_then(|context| Workgroup::from_raw(context.workgroup))
            };
            if let Ok(mut latest) = latest.try_lock() {
                *latest = workgroup;
            }
        }))
    }

    pub(super) fn copy_to(&self, target: &mut Option<Workgroup>) {
        let latest = self.0.try_lock().ok();
        if let Some(latest) = latest.filter(|latest| **latest != *target) {
            target.clone_from(&latest);
        }
    }
}
