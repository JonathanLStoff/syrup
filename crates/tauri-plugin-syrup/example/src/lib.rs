#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let context = tauri::generate_context!();
    tauri_plugin_syrup::run::<example_compressor::Compressor>(context).expect("the app starts");
}
