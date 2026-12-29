//! Runs a plugin as an app of its own.

#[cfg(not(target_os = "ios"))]
mod desktop;
#[cfg(not(target_os = "ios"))]
mod menu;
#[cfg(target_os = "ios")]
mod phone;

#[cfg(not(target_os = "ios"))]
pub use desktop::run;
#[cfg(target_os = "ios")]
pub use phone::run;
