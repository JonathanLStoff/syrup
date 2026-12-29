#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(target_vendor = "apple", path = "apple.rs")]
#[cfg_attr(not(any(windows, target_vendor = "apple")), path = "portable.rs")]
mod system;

pub(crate) use system::{quit, run, start, stop, wake};
