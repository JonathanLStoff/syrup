//! Runs a SYRUP plugin as a [Tauri](https://tauri.app) app, on computers and phones.
//!
//! The window shows the same page as the plugin does in a DAW, with the same `window.syrup`:
//!
//! ```ignore
//! #[cfg_attr(mobile, tauri::mobile_entry_point)]
//! pub fn run() {
//!     tauri_plugin_syrup::run::<MyPlugin>(tauri::generate_context!()).expect("the app starts");
//! }
//! ```
//!
//! The page can use only what a capability of the app allows. `syrup:default` is all it needs:
//!
//! ```json
//! { "identifier": "default", "windows": ["main", "syrup-settings"], "permissions": ["syrup:default"] }
//! ```

mod phone;
mod shell;

use syrup_audio_processors_headless::Plugin;
use syrup_gui_extra::http::{Response, StatusCode};
use tauri::plugin::TauriPlugin;
use tauri::{RunEvent, WebviewWindow, WindowEvent, Wry};

use shell::Files;

/// The JavaScript function that sends a text of the page to [`message`].
const POST: &str = "(text) => window.__TAURI_INTERNALS__.invoke('plugin:syrup|message', { text })";
/// What Tauri's own messages need from the content security policy.
const CONNECTIONS: &str = "ipc: http://ipc.localhost";

/// Runs the plugin until the user closes its window.
///
/// Leave `app.windows` empty in `tauri.conf.json`, because the plugin decides the size of its
/// window.
pub fn run<P: Plugin>(context: tauri::Context) -> tauri::Result<()> {
    tauri::Builder::default().plugin(init::<P>()).run(context)
}

/// The Tauri plugin behind [`run`], for an app that has more of its own.
pub fn init<P: Plugin>() -> TauriPlugin<Wry> {
    let files = Files::default();
    tauri::plugin::Builder::new("syrup")
        .invoke_handler(tauri::generate_handler![message])
        .register_uri_scheme_protocol("syrup", {
            let files = files.clone();
            move |context, request| match files.respond(context.webview_label(), &request) {
                Some(response) => response,
                None => {
                    let mut response = Response::new(b"Not found"[..].into());
                    *response.status_mut() = StatusCode::NOT_FOUND;
                    response
                }
            }
        })
        .on_event(move |app, event| match event {
            RunEvent::Ready => shell::start::<P>(app, &files),
            RunEvent::WindowEvent {
                label,
                event: WindowEvent::Destroyed,
                ..
            } => shell::closed(app, label),
            RunEvent::Exit => shell::stop(),
            _ => {}
        })
        .build()
}

#[tauri::command]
fn message(window: WebviewWindow, text: String, page: Option<String>) -> tauri::Result<()> {
    let page = page.filter(|_| cfg!(mobile));
    let label = page.unwrap_or_else(|| window.label().to_owned());
    window.run_on_main_thread(move || shell::message(&label, &text))
}
