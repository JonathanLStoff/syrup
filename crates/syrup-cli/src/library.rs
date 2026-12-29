use std::ffi::c_void;
use std::path::Path;

use crate::Error;

type Write = unsafe extern "C" fn(target: *mut c_void, text: *const u8, length: usize);
type Describe = unsafe extern "C" fn(target: *mut c_void, write: Write);

unsafe extern "C" fn write(target: *mut c_void, text: *const u8, length: usize) {
    // SAFETY: `describe` passes its own text as the target, and the plugin passes valid bytes.
    let (target, text) = unsafe {
        (
            &mut *target.cast::<Vec<u8>>(),
            std::slice::from_raw_parts(text, length),
        )
    };
    target.extend_from_slice(text);
}

/// The control surface layouts of an AAX plugin that was just built.
pub(crate) fn page_tables(library: &Path) -> Result<String, Error> {
    describe(library, b"syrup_aax_page_tables")
}

/// The content of `moduleinfo.json` for a VST3 plugin that was just built.
pub(crate) fn module_info(library: &Path) -> Result<String, Error> {
    describe(library, b"syrup_vst3_module_info")
}

/// The manifest and the details of an LV2 plugin that was just built.
pub(crate) fn lv2_files(library: &Path) -> Result<[String; 2], Error> {
    Ok([
        describe(library, b"syrup_lv2_manifest")?,
        describe(library, b"syrup_lv2_details")?,
    ])
}

/// The `AudioComponents` of a library that was just built. It is empty if no plugin in it has
/// Audio Unit codes.
pub(crate) fn au_components(library: &Path) -> Result<String, Error> {
    read(library, b"syrup_au_components")
}

fn describe(library: &Path, function: &[u8]) -> Result<String, Error> {
    let text = read(library, function)?;
    if text.is_empty() {
        return Err("the plugin did not describe itself".into());
    }
    Ok(text)
}

fn read(library: &Path, function: &[u8]) -> Result<String, Error> {
    let mut text: Vec<u8> = Vec::new();
    // SAFETY: a SYRUP library runs no code when it loads, and the function has this signature in
    // every library that the export macros make.
    unsafe {
        let library = libloading::Library::new(library)?;
        let describe = library.get::<Describe>(function)?;
        describe((&raw mut text).cast(), write);
    }
    Ok(String::from_utf8(text)?)
}
