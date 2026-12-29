#![no_main]

use libfuzzer_sys::fuzz_target;
use syrup_core::xml::{Limits, parse};
use syrup_data_structures::TreeData;

fuzz_target!(|text: &str| {
    let Ok(element) = parse(text, Limits::default()) else {
        return;
    };
    if let Ok(text) = element.to_text() {
        let again = parse(&text, Limits::default()).expect("SYRUP reads its own XML");
        assert_eq!(again.name, element.name);
    }
    if let Ok(tree) = TreeData::from_xml(&element) {
        assert!(tree.to_bytes().is_ok());
    }
});
