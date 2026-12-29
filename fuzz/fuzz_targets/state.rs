#![no_main]

use libfuzzer_sys::fuzz_target;
use syrup_audio_processors_headless::host_presets::load_host_preset;
use syrup_audio_processors_headless::{ParamStore, load_state, save_state};
use syrup_fuzz::plugin;

fn check(params: &ParamStore) {
    for index in 0..params.len() {
        let (low, high) = params.spec(index).range();
        assert!((low..=high).contains(&params.get(index)));
    }
}

fuzz_target!(|data: &[u8]| {
    let (mut plugin, params) = plugin();
    if let Ok(extra) = load_state(&params, data) {
        check(&params);
        let saved = save_state(&params, extra);
        assert_eq!(load_state(&params, &saved).ok(), Some(extra));
    }
    if load_host_preset(&mut plugin, &params, data).is_ok() {
        check(&params);
    }
});
