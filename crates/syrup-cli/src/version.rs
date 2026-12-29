use std::path::Path;
use std::{fs, iter};

use editpe::types::{FixedFileInfo, VersionU16, VersionU32};
use editpe::{Image, VersionInfo, VersionStringTable};

use crate::Error;
use crate::project::Project;

const DLL: u32 = 2;
const US_ENGLISH: u16 = 0x0409;
const UNICODE: u16 = 1200;

fn numbers(version: &str) -> VersionU32 {
    let core = version.split(['-', '+']).next().unwrap_or_default();
    let mut parts = core
        .split('.')
        .map(|part| part.parse::<u16>().unwrap_or(u16::MAX))
        .chain(iter::repeat(0))
        .map(u32::from);
    let mut pair = || (parts.next().unwrap_or(0) << 16) | parts.next().unwrap_or(0);
    VersionU32 {
        major: pair(),
        minor: pair(),
    }
}

/// Writes the details that Windows shows for a file, unless the plugin brought its own.
pub(crate) fn stamp(library: &Path, project: &Project) -> Result<(), Error> {
    let mut image = Image::parse(fs::read(library)?)?;
    let mut resources = image.resource_directory().cloned().unwrap_or_default();
    if resources.get_version_info()?.is_some() {
        return Ok(());
    }
    let file = library.file_name().unwrap_or_default().to_string_lossy();
    let description = project.description.as_ref().unwrap_or(&project.name);
    let mut strings = VersionStringTable {
        key: format!("{US_ENGLISH:04x}{UNICODE:04x}"),
        ..VersionStringTable::default()
    };
    let entries = [
        ("CompanyName", project.vendor.as_deref()),
        ("FileDescription", Some(description)),
        ("FileVersion", Some(&project.version)),
        ("OriginalFilename", Some(&file)),
        ("ProductName", Some(&project.name)),
        ("ProductVersion", Some(&project.version)),
    ];
    for (key, value) in entries {
        if let Some(value) = value {
            strings.strings.insert(key.to_owned(), value.to_owned());
        }
    }
    resources.set_version_info(&VersionInfo {
        info: FixedFileInfo {
            file_version: numbers(&project.version),
            product_version: numbers(&project.version),
            file_type: DLL,
            ..FixedFileInfo::default()
        },
        strings: vec![strings],
        vars: vec![VersionU16 {
            major: US_ENGLISH,
            minor: UNICODE,
        }],
    })?;
    image.set_resource_directory(resources)?;
    Ok(fs::write(library, image.data())?)
}
