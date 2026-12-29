#![no_main]

use libfuzzer_sys::fuzz_target;
use syrup_core::json::Limits;
use syrup_data_structures::{Tree, TreeData};

fuzz_target!(|data: &[u8]| {
    let Ok(tree) = TreeData::from_bytes(data, Limits::default()) else {
        return;
    };
    let bytes = tree.to_bytes().expect("the tree was read from bytes");
    let again = TreeData::from_bytes(&bytes, Limits::default()).expect("SYRUP reads its own tree");
    assert_eq!(again.to_bytes().ok(), Some(bytes));
    let _ = Tree::from_data(&tree).to_data();
    let _ = (tree.to_json(), tree.to_xml().to_text());
});
