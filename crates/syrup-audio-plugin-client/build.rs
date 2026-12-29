#[cfg(feature = "format-aax")]
mod aax {
    use std::error::Error;
    use std::path::{Path, PathBuf};
    use std::{env, fs};

    pub const SDK: &str = "SYRUP_AAX_SDK_PATH";
    const LIBRARY: &str = "Libs/AAXLibrary";

    /// The folder of the SDK, which may be one level deeper than where the archive was extracted.
    fn find_sdk(folder: &Path) -> Option<PathBuf> {
        let is_sdk = |folder: &Path| folder.join("Interfaces/AAX_Version.h").is_file();
        if is_sdk(folder) {
            return Some(folder.to_owned());
        }
        let inner = fs::read_dir(folder).ok()?.flatten();
        inner.map(|entry| entry.path()).find(|inner| is_sdk(inner))
    }

    pub fn build(system: &str) -> Result<(), Box<dyn Error>> {
        let Some(folder) = env::var_os(SDK).filter(|folder| !folder.is_empty()) else {
            return Ok(());
        };
        let sdk = find_sdk(Path::new(&folder))
            .ok_or_else(|| format!("{SDK} is {folder:?}, which is not an AAX SDK"))?;
        let is_windows = system == "windows";
        let interfaces = sdk.join("Interfaces");
        let mut build = cc::Build::new();
        build
            .cpp(true)
            .std("c++17")
            .warnings(false)
            .include(&interfaces)
            .include(interfaces.join("ACF"))
            .include(sdk.join(LIBRARY).join("include"))
            .define(
                if is_windows {
                    "WIN_VERSION"
                } else {
                    "MAC_VERSION"
                },
                "1",
            )
            .flag_if_supported("-Wno-multichar")
            .flag_if_supported("-Wno-undef-prefix");
        if is_windows {
            build
                .flag_if_supported("/EHsc")
                .flag_if_supported("/bigobj");
            build
                .define("WIN32", None)
                .define("_CRT_SECURE_NO_DEPRECATE", None);
        }
        for entry in fs::read_dir(sdk.join(LIBRARY).join("source"))? {
            let file = entry?.path();
            let is_source = file
                .extension()
                .is_some_and(|extension| extension == "cpp" || (extension == "mm" && !is_windows));
            if is_source {
                build.file(file);
            }
        }
        build
            .file(interfaces.join("ACF/CACFClassFactory.cpp"))
            .file("cpp/syrup_aax_bridge.cpp")
            .try_compile("syrup_aax_bridge")?;
        if !is_windows {
            println!("cargo::rustc-link-lib=framework=Foundation");
        }
        println!("cargo::rerun-if-changed={}", interfaces.display());
        println!("cargo::rustc-cfg=syrup_aax_sdk");
        Ok(())
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=cpp");
    println!("cargo::rustc-check-cfg=cfg(syrup_aax, syrup_aax_sdk, syrup_au)");
    #[cfg(feature = "format-au")]
    if matches!(
        std::env::var("CARGO_CFG_TARGET_OS")?.as_str(),
        "ios" | "macos"
    ) {
        println!("cargo::rustc-cfg=syrup_au");
    }
    #[cfg(feature = "format-aax")]
    {
        println!("cargo::rerun-if-env-changed={}", aax::SDK);
        let system = std::env::var("CARGO_CFG_TARGET_OS")?;
        let processor = std::env::var("CARGO_CFG_TARGET_ARCH")?;
        if system == "macos" || (system == "windows" && processor == "x86_64") {
            println!("cargo::rustc-cfg=syrup_aax");
            aax::build(&system)?;
        }
    }
    Ok(())
}
