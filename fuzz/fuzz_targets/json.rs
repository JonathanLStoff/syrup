#![no_main]

use libfuzzer_sys::fuzz_target;
use syrup_core::json::{Limits, parse, to_text};
use syrup_data_structures::TreeData;

fuzz_target!(|data: &[u8]| {
    let Ok(value) = parse(data, Limits::default()) else {
        return;
    };
    let text = to_text(&value);
    let again = parse(text.as_bytes(), Limits::default()).expect("SYRUP reads its own JSON");
    assert_eq!(to_text(&again), text);
    if let Ok(tree) = TreeData::from_json(&value) {
        let tree = TreeData::from_json(&tree.to_json()).expect("SYRUP reads its own tree");
        assert!(tree.to_bytes().is_ok());
    }
});
