use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{fs, io};

use syrup_core::files::safe_file_name;
use syrup_core::json::{Limits, Value, parse};

use crate::aax::Signer;
use crate::library::{lv2_files, module_info, page_tables};
use crate::project::{Project, cargo};
use crate::version::stamp;
use crate::{BundleOptions, Error, Format};

#[derive(Clone, Copy, PartialEq, Eq)]
enum System {
    Windows,
    Mac,
    Linux,
}

/// One processor type of one system.
struct Platform {
    system: System,
    processor: String,
}

impl Platform {
    fn of(target: &str) -> Result<Self, Error> {
        let processor = target.split('-').next().unwrap_or_default().to_owned();
        let system = if target.contains("-windows-") {
            System::Windows
        } else if target.ends_with("-apple-darwin") {
            System::Mac
        } else if target.contains("-linux-") && !target.contains("android") {
            System::Linux
        } else {
            return Err(format!("{target} has no plugin formats").into());
        };
        Ok(Self { system, processor })
    }

    fn system_name(&self) -> &'static str {
        match self.system {
            System::Windows => "windows",
            System::Mac => "macos",
            System::Linux => "linux",
        }
    }

    fn library_name(&self, name: &str) -> String {
        let extension = match self.system {
            System::Windows => "dll",
            System::Mac => "dylib",
            System::Linux => "so",
        };
        format!("{name}.{extension}")
    }

    /// The folder VST3 gives each platform, and the file name inside it.
    fn vst3_binary(&self, name: &str) -> Result<PathBuf, Error> {
        let (folder, extension) = match (self.system, self.processor.as_str()) {
            (System::Windows, "x86_64") => ("x86_64-win", ".vst3"),
            (System::Windows, "aarch64") => ("arm64-win", ".vst3"),
            (System::Windows, "arm64ec") => ("arm64ec-win", ".vst3"),
            (System::Windows, "i686") => ("x86-win", ".vst3"),
            (System::Mac, _) => ("MacOS", ""),
            (System::Linux, "x86_64") => ("x86_64-linux", ".so"),
            (System::Linux, "aarch64") => ("aarch64-linux", ".so"),
            (System::Linux, "i686") => ("i386-linux", ".so"),
            (System::Linux, "armv7") => ("armv7l-linux", ".so"),
            (_, processor) => return Err(format!("VST3 does not support {processor}").into()),
        };
        Ok(Path::new("Contents")
            .join(folder)
            .join(format!("{name}{extension}")))
    }
}

fn host_target() -> Result<String, Error> {
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let output = Command::new(rustc).arg("-vV").output()?;
    let text = String::from_utf8(output.stdout)?;
    let host = text.lines().find_map(|line| line.strip_prefix("host: "));
    Ok(host.ok_or("rustc did not name its host")?.to_owned())
}

/// What cargo should make.
#[derive(Clone, Copy)]
enum Product<'a> {
    Library,
    /// The program with this name.
    App(&'a str),
}

/// Builds the plugin or its app and returns the file.
fn build(
    project: &Project,
    product: Product<'_>,
    target: Option<&str>,
    options: &BundleOptions,
) -> Result<PathBuf, Error> {
    let mut command = cargo();
    command
        .args(["build", "--message-format", "json-render-diagnostics"])
        .args(["--package", &project.package])
        .stderr(Stdio::inherit());
    match product {
        Product::Library => command.arg("--lib"),
        Product::App(name) => command.args(["--features", "standalone", "--bin", name]),
    };
    for feature in &options.features {
        command.args(["--features", feature]);
    }
    if !options.debug {
        command.arg("--release");
    }
    if let Some(target) = target {
        command.args(["--target", target]);
    }
    let output = command.output()?;
    if !output.status.success() {
        return Err("the plugin did not build".into());
    }
    let manifest = project.folder.join("Cargo.toml");
    let messages = output.stdout.split(|byte| *byte == b'\n').rev();
    for message in messages.filter_map(|line| parse(line, Limits::default()).ok()) {
        let is_ours = message["reason"] == "compiler-artifact"
            && message["manifest_path"].as_str().map(Path::new) == Some(manifest.as_path());
        if let Product::App(name) = product {
            let is_app = is_ours && message["target"]["name"] == name;
            match message["executable"].as_str().filter(|_| is_app) {
                Some(file) => return Ok(file.into()),
                None => continue,
            }
        }
        let files = message["filenames"].as_array().filter(|_| is_ours);
        let library = files
            .into_iter()
            .flatten()
            .filter_map(|file| file.as_str())
            .find(|file| {
                [".dll", ".so", ".dylib"]
                    .iter()
                    .any(|extension| file.ends_with(extension))
            });
        if let Some(library) = library {
            return Ok(library.into());
        }
    }
    Err("cargo built nothing that can be packaged".into())
}

/// The formats a library exports, found by the entry point each one needs.
fn exported(library: &Path) -> io::Result<Vec<Format>> {
    let bytes = fs::read(library)?;
    let has = |name: &[u8]| bytes.windows(name.len()).any(|part| part == name);
    let entries = [
        (Format::Clap, &b"clap_entry"[..]),
        (Format::Vst3, b"GetPluginFactory"),
        (Format::Lv2, b"lv2_descriptor"),
        (Format::Aax, b"ACFRegisterPlugin"),
    ];
    Ok(entries
        .into_iter()
        .filter(|(_, name)| has(name))
        .map(|(format, _)| format)
        .collect())
}

/// Pro Tools reads plugins only from a folder that all users share.
pub(crate) fn aax_folder() -> Option<PathBuf> {
    if cfg!(windows) {
        let common = PathBuf::from(std::env::var_os("CommonProgramW6432")?);
        Some(common.join("Avid/Audio/Plug-Ins"))
    } else if cfg!(target_os = "macos") {
        Some("/Library/Application Support/Avid/Audio/Plug-Ins".into())
    } else {
        None
    }
}

fn is_shared(path: &Path) -> bool {
    aax_folder().is_some_and(|folder| path.starts_with(folder))
}

fn copy(from: &Path, to: &Path) -> Result<(), Error> {
    let explain = |error: io::Error| {
        let hint = if error.kind() == io::ErrorKind::PermissionDenied && is_shared(to) {
            ". Run this again as an administrator"
        } else if cfg!(windows) && matches!(error.raw_os_error(), Some(5 | 32)) {
            ". A DAW may have the plugin open"
        } else {
            ""
        };
        format!("could not write {}: {error}{hint}", to.display())
    };
    if from.is_dir() {
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy(&entry.path(), &to.join(entry.file_name()))?;
        }
        return Ok(());
    }
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder).map_err(explain)?;
    }
    fs::copy(from, to)
        .map(drop)
        .map_err(|error| explain(error).into())
}

fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn write_mac_information(
    bundle: &Path,
    project: &Project,
    name: &str,
    format: Format,
) -> io::Result<()> {
    let (kind, signature) = match format {
        Format::Aax => ("TDMw", "PTul"),
        Format::Standalone => ("APPL", "????"),
        Format::Clap | Format::Lv2 | Format::Vst3 => ("BNDL", "????"),
    };
    let entries = [
        ("CFBundleDevelopmentRegion", "en"),
        ("CFBundleExecutable", name),
        ("CFBundleIdentifier", &project.bundle_id),
        ("CFBundleInfoDictionaryVersion", "6.0"),
        ("CFBundleName", name),
        ("CFBundlePackageType", kind),
        ("CFBundleShortVersionString", &project.version),
        ("CFBundleSignature", signature),
        ("CFBundleVersion", &project.version),
    ];
    let microphone = format!("{name} plays and records through your audio input.");
    let app_entries = [("NSMicrophoneUsageDescription", microphone.as_str())];
    let app_entries = app_entries.iter().filter(|_| format == Format::Standalone);
    let entries: String = entries
        .iter()
        .chain(app_entries)
        .map(|(key, value)| format!("  <key>{key}</key>\n  <string>{}</string>\n", xml(value)))
        .collect();
    let list = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n{entries}</dict>\n</plist>\n"
    );
    fs::write(bundle.join("Contents/Info.plist"), list)?;
    fs::write(
        bundle.join("Contents/PkgInfo"),
        format!("{kind}{signature}"),
    )
}

/// Joins libraries for several Mac processors into one file.
fn join_mac(libraries: &[&PathBuf], target: &Path) -> Result<(), Error> {
    if let [library] = libraries {
        return copy(library, target);
    }
    if let Some(folder) = target.parent() {
        fs::create_dir_all(folder)?;
    }
    let status = Command::new("lipo")
        .arg("-create")
        .args(libraries)
        .arg("-output")
        .arg(target)
        .status()
        .map_err(|error| format!("joining Mac processors needs Apple's lipo: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("lipo could not join the libraries".into())
    }
}

/// Lets VST3 hosts list the plugins without loading them.
fn write_module_info(
    bundle: &Path,
    project: &Project,
    name: &str,
    libraries: &[&PathBuf],
) -> Result<(), Error> {
    let Some(text) = libraries.iter().find_map(|file| module_info(file).ok()) else {
        println!("No moduleinfo.json: this computer cannot run the plugin it was built for");
        return Ok(());
    };
    let mut info: Value = serde_json::from_str(&text)?;
    info["Name"] = name.into();
    info["Version"] = project.version.as_str().into();
    let folder = bundle.join("Contents/Resources");
    fs::create_dir_all(&folder)?;
    let text = serde_json::to_string_pretty(&info)?;
    Ok(fs::write(folder.join("moduleinfo.json"), text)?)
}

/// Puts the control surface layout into an AAX bundle.
fn write_page_tables(
    bundle: &Path,
    project: &Project,
    libraries: &[&PathBuf],
) -> Result<(), Error> {
    let target = bundle.join("Contents/Resources/PageTables.xml");
    if let Some(file) = &project.page_tables {
        return copy(file, &target);
    }
    let mut result = Err("no library was built".into());
    for library in libraries {
        result = page_tables(library);
        if result.is_ok() {
            break;
        }
    }
    let text = result.map_err(|error| {
        format!(
            "could not generate the AAX page tables: {error}. Build on a computer that can run \
             the plugin, or name your own file in aax-page-tables"
        )
    })?;
    fs::create_dir_all(bundle.join("Contents/Resources"))?;
    Ok(fs::write(target, text)?)
}

/// Writes the text files that tell LV2 hosts what is in the library.
fn write_lv2_files(
    bundle: &Path,
    name: &str,
    binary: &str,
    libraries: &[&PathBuf],
) -> Result<(), Error> {
    let mut result = Err("no library was built".into());
    for library in libraries {
        result = lv2_files(library);
        if result.is_ok() {
            break;
        }
    }
    let [manifest, details] = result.map_err(|error| {
        format!(
            "could not describe the LV2 plugin: {error}. Build on a computer that can run the \
             plugin"
        )
    })?;
    let details_file = format!("{name}.ttl");
    let manifest = manifest
        .replace("@BINARY@", &in_uri(binary))
        .replace("@DETAILS@", &in_uri(&details_file));
    fs::write(bundle.join("manifest.ttl"), manifest)?;
    Ok(fs::write(bundle.join(details_file), details)?)
}

/// A file name as part of a URI.
fn in_uri(name: &str) -> String {
    let encode = |byte: u8| {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            char::from(byte).to_string()
        } else {
            format!("%{byte:02X}")
        }
    };
    name.bytes().map(encode).collect()
}

fn install_folder(format: Format) -> Option<PathBuf> {
    let (clap, lv2, vst3, apps) = if cfg!(windows) {
        let programs = dirs::data_local_dir()?.join("Programs");
        let common = programs.join("Common");
        let lv2 = dirs::config_dir()?.join("LV2");
        (common.join("CLAP"), lv2, common.join("VST3"), programs)
    } else if cfg!(target_os = "macos") {
        let home = dirs::home_dir()?;
        let plugins = home.join("Library/Audio/Plug-Ins");
        (
            plugins.join("CLAP"),
            plugins.join("LV2"),
            plugins.join("VST3"),
            home.join("Applications"),
        )
    } else {
        let home = dirs::home_dir()?;
        (
            home.join(".clap"),
            home.join(".lv2"),
            home.join(".vst3"),
            home.join(".local/bin"),
        )
    };
    match format {
        Format::Clap => Some(clap),
        Format::Lv2 => Some(lv2),
        Format::Vst3 => Some(vst3),
        Format::Aax => aax_folder(),
        Format::Standalone => Some(apps),
    }
}

/// Returns every bundle with its format.
pub(crate) fn run(options: &BundleOptions) -> Result<Vec<(Format, PathBuf)>, Error> {
    let project = Project::find(options.package.as_deref())?;
    let signer = options.sign.then(Signer::find).transpose()?;
    let host = host_target()?;
    let targets = if options.target.is_empty() {
        vec![host.clone()]
    } else {
        options.target.clone()
    };
    let platforms = targets
        .iter()
        .map(|target| Platform::of(target))
        .collect::<Result<Vec<_>, _>>()?;
    let wants_app = options.format.contains(&Format::Standalone);
    let wants_plugin = !wants_app || options.format.len() > 1;
    let app = project.app.as_deref().filter(|_| wants_app);
    if wants_app && app.is_none() {
        return Err(
            "this plugin has no app: it needs a program with required-features = [\"standalone\"]"
                .into(),
        );
    }
    project.build_frontend()?;
    let mut built = Vec::new();
    for (target, platform) in targets.iter().zip(platforms) {
        let flag = (*target != host).then_some(target.as_str());
        let is_plugin_only = platform.processor == "arm64ec";
        if is_plugin_only && app.is_some() {
            println!("No {target} app: ARM64EC is for plugins in x86-64 hosts, and ARM64 for apps");
        }
        if let Some(app) = app.filter(|_| !is_plugin_only) {
            let app = build(&project, Product::App(app), flag, options)?;
            let platform = Platform::of(target)?;
            built.push((target, platform, app, vec![Format::Standalone]));
        }
        if !wants_plugin {
            continue;
        }
        let library = build(&project, Product::Library, flag, options)?;
        let formats = exported(&library)?;
        if let Some(format) = options
            .format
            .iter()
            .find(|format| **format != Format::Standalone && !formats.contains(format))
        {
            return Err(format!(
                "this plugin does not export {format:?}. Turn on its SYRUP feature"
            )
            .into());
        }
        if formats.is_empty() {
            return Err("this library exports no plugins. Call syrup::export_plugin!".into());
        }
        built.push((target, platform, library, formats));
    }

    let name = safe_file_name(&project.name);
    let root = project.target_folder.join("bundled");
    let is_wanted = |format| options.format.is_empty() || options.format.contains(&format);
    let mut bundles: Vec<(Format, PathBuf, bool)> = Vec::new();
    for format in [
        Format::Clap,
        Format::Lv2,
        Format::Vst3,
        Format::Aax,
        Format::Standalone,
    ]
    .into_iter()
    .filter(|format| is_wanted(*format))
    {
        let able: Vec<_> = built
            .iter()
            .filter(|build| build.3.contains(&format))
            .collect();
        for (target, platform, library, _) in &able {
            let system = root.join(platform.system_name());
            let extension = match (format, platform.system) {
                (Format::Clap, _) => ".clap",
                (Format::Lv2, _) => ".lv2",
                (Format::Vst3, _) => ".vst3",
                (Format::Aax, _) => ".aaxplugin",
                (Format::Standalone, System::Windows) => ".exe",
                (Format::Standalone, System::Mac) => ".app",
                (Format::Standalone, System::Linux) => "",
            };
            let file = format!("{name}{extension}");
            let bundle = match format {
                Format::Clap | Format::Lv2 | Format::Standalone
                    if platform.system != System::Mac =>
                {
                    root.join(format!("{}-{}", platform.system_name(), platform.processor))
                        .join(&file)
                }
                _ => system.join(&file),
            };
            if platform.system == System::Mac {
                if !bundles.iter().any(|(_, other, _)| *other == bundle) {
                    let mac = able.iter().filter(|build| build.1.system == System::Mac);
                    let libraries: Vec<_> = mac.map(|build| &build.2).collect();
                    if format == Format::Lv2 {
                        join_mac(&libraries, &bundle.join(format!("{name}.dylib")))?;
                    } else {
                        join_mac(&libraries, &bundle.join("Contents/MacOS").join(&name))?;
                        write_mac_information(&bundle, &project, &name, format)?;
                    }
                }
            } else {
                let binary = match format {
                    Format::Clap | Format::Standalone => bundle.clone(),
                    Format::Lv2 => bundle.join(platform.library_name(&name)),
                    Format::Vst3 => bundle.join(platform.vst3_binary(&name)?),
                    Format::Aax => bundle.join("Contents/x64").join(&file),
                };
                copy(library, &binary)?;
                if platform.system == System::Windows {
                    stamp(&binary, &project)?;
                }
            }
            if format == Format::Lv2 && !bundles.iter().any(|(_, other, _)| *other == bundle) {
                let is_same = |other: &Platform| {
                    other.system == platform.system
                        && (platform.system == System::Mac || other.processor == platform.processor)
                };
                let same = able.iter().filter(|build| is_same(&build.1));
                let libraries: Vec<_> = same.map(|build| &build.2).collect();
                write_lv2_files(&bundle, &name, &platform.library_name(&name), &libraries)?;
            }
            if format == Format::Vst3 && !bundles.iter().any(|(_, other, _)| *other == bundle) {
                let same = able
                    .iter()
                    .filter(|build| build.1.system == platform.system);
                let libraries: Vec<_> = same.map(|build| &build.2).collect();
                write_module_info(&bundle, &project, &name, &libraries)?;
            }
            if format == Format::Aax && !bundles.iter().any(|(_, other, _)| *other == bundle) {
                let same = able
                    .iter()
                    .filter(|build| build.1.system == platform.system);
                let libraries: Vec<_> = same.map(|build| &build.2).collect();
                write_page_tables(&bundle, &project, &libraries)?;
            }
            bundles.push((format, bundle, **target == host));
        }
    }
    bundles.dedup_by(|a, b| {
        a.1 == b.1 && {
            b.2 |= a.2;
            true
        }
    });
    if signer.is_some()
        && !bundles
            .iter()
            .any(|(format, _, here)| *format == Format::Aax && *here)
    {
        return Err("--sign needs an AAX plugin for this system".into());
    }
    for (format, bundle, runs_here) in &bundles {
        println!("Created {}", bundle.display());
        if let Some(signer) = &signer {
            if *format == Format::Aax && *runs_here {
                signer.sign(bundle, &project.name)?;
                println!("Signed {}", bundle.display());
            } else {
                println!("Not signed: --sign covers only AAX plugins for this system");
            }
        }
        if options.install && *runs_here {
            let folder = install_folder(*format).ok_or("this user has no plugin folder")?;
            let installed = folder.join(bundle.file_name().unwrap_or_default());
            copy(bundle, &installed)?;
            println!("Installed {}", installed.display());
        }
    }
    let bundles = bundles.into_iter();
    Ok(bundles
        .map(|(format, bundle, _)| (format, bundle))
        .collect())
}
