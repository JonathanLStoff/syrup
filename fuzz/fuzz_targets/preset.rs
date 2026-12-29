#![no_main]

use std::path::PathBuf;

use libfuzzer_sys::fuzz_target;
use syrup_audio_processors_headless::PresetManager;
use syrup_fuzz::PLUGIN_ID;

fuzz_target!(|data: &[u8]| {
    let presets = PresetManager::in_folders(PLUGIN_ID, PathBuf::new(), PathBuf::new());
    let Ok(preset) = presets.decode(data) else {
        return;
    };
    let text = presets.encode(&preset);
    let again = presets.decode(text.as_bytes());
    let again = again.expect("SYRUP reads its own presets");
    assert_eq!(again.info.name, preset.info.name);
    assert_eq!(again.params, preset.params);
});
