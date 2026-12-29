//! Helpers for `build.rs`.
#![forbid(unsafe_code)]

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

use flate2::Compression;
use flate2::write::GzEncoder;

/// Puts every file of a folder into the program.
///
/// It writes `<name>.rs` to `OUT_DIR` with a list called `FILES`, which pairs each path inside
/// the folder with its contents. Include it like this:
///
/// ```ignore
/// mod ui {
///     include!(concat!(env!("OUT_DIR"), "/ui.rs"));
/// }
/// ```
///
/// A folder that does not exist gives an empty list and a build warning, because debug builds
/// can load an interface from a development server instead.
pub fn embed_folder(folder: impl AsRef<Path>, name: &str) -> io::Result<()> {
    embed(folder.as_ref(), name, false)
}

/// Does the same as [`embed_folder`], but compresses each file that becomes smaller.
///
/// The names of compressed files start with `gz:`. A `WebEditor` unpacks them when the page asks
/// for them, and `syrup::core::archive::gunzip` does so elsewhere.
pub fn embed_folder_compressed(folder: impl AsRef<Path>, name: &str) -> io::Result<()> {
    embed(folder.as_ref(), name, true)
}

fn embed(folder: &Path, name: &str, is_compressed: bool) -> io::Result<()> {
    let variable = |name: &str| {
        env::var_os(name).map(PathBuf::from).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("{name} is only set in build scripts"),
            )
        })
    };
    let folder = variable("CARGO_MANIFEST_DIR")?.join(folder);
    println!("cargo::rerun-if-changed={}", folder.display());
    let mut files = Vec::new();
    if folder.is_dir() {
        collect(&folder, "", &mut files)?;
    } else {
        println!(
            "cargo::warning={} does not exist, so nothing was embedded",
            folder.display()
        );
    }
    files.sort();
    let mut code = String::from("pub static FILES: &[(&str, &[u8])] = &[\n");
    let packed_folder = variable("OUT_DIR")?.join(format!("{name}-packed"));
    if is_compressed {
        fs::create_dir_all(&packed_folder)?;
    }
    for (index, (name, path)) in files.iter().enumerate() {
        if is_compressed {
            let contents = fs::read(path)?;
            let mut packer = GzEncoder::new(Vec::new(), Compression::best());
            packer.write_all(&contents)?;
            let packed = packer.finish()?;
            if packed.len() < contents.len() {
                let path = packed_folder.join(format!("{index}.gz"));
                fs::write(&path, packed)?;
                let name = format!("gz:{name}");
                writeln!(code, "    ({name:?}, include_bytes!({path:?})),")
                    .map_err(io::Error::other)?;
                continue;
            }
        }
        writeln!(code, "    ({name:?}, include_bytes!({path:?})),").map_err(io::Error::other)?;
    }
    code.push_str("];\n");
    fs::write(variable("OUT_DIR")?.join(format!("{name}.rs")), code)
}

fn collect(folder: &Path, prefix: &str, files: &mut Vec<(String, String)>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        let text = |text: Option<&str>| {
            text.map(str::to_owned).ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("{} is not Unicode", path.display()),
                )
            })
        };
        let name = text(path.file_name().and_then(|name| name.to_str()))?;
        if path.is_dir() {
            collect(&path, &format!("{prefix}{name}/"), files)?;
        } else {
            files.push((format!("{prefix}{name}"), text(path.to_str())?));
        }
    }
    Ok(())
}
