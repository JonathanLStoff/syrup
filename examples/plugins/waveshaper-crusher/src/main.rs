#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> Result<(), syrup::processors::PluginError> {
    syrup::standalone::run::<example_waveshaper_crusher::WaveshaperCrusher>()
}
