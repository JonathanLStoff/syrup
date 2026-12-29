//! Apps for macOS, iPhone and iPad with an Audio Unit version 3 inside.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use syrup_core::files::safe_file_name;

use crate::bundle::{Product, build, describe_components, host_target, join_mac, xml};
use crate::project::Project;
use crate::{BundleOptions, Error};

/// The oldest systems that have everything that the extension uses.
const OLDEST_MAC: &str = "11.0";
const OLDEST_PHONE: &str = "15.0";

/// The program of the extension. All of its work is in the library of the plugin.
const PROGRAM: &str = "
#import <AudioToolbox/AudioToolbox.h>
#import <CoreAudioKit/CoreAudioKit.h>
extern int syrup_au_extension(void);
extern int NSExtensionMain(int count, char **arguments);
int main(int count, char **arguments) {
    if (!@protocol(AUAudioUnitFactory) || ![AUViewController class] || syrup_au_extension()) {
        return 1;
    }
    return NSExtensionMain(count, arguments);
}
";

/// The system runs Mac extensions only in a sandbox. A WebView needs the network permission even
/// for its own files.
const ENTITLEMENTS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">
<plist version=\"1.0\">
<dict>
  <key>com.apple.security.app-sandbox</key>
  <true/>
  <key>com.apple.security.files.user-selected.read-write</key>
  <true/>
  <key>com.apple.security.network.client</key>
  <true/>
</dict>
</plist>
";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum AppleSystem {
    Mac,
    Phone,
    Simulator,
}

pub(crate) const SYSTEMS: [AppleSystem; 3] =
    [AppleSystem::Mac, AppleSystem::Phone, AppleSystem::Simulator];

pub(crate) fn is_phone(target: &str) -> bool {
    AppleSystem::Phone.has(target) || AppleSystem::Simulator.has(target)
}

impl AppleSystem {
    pub(crate) fn has(self, target: &str) -> bool {
        let is_simulator = target.ends_with("-apple-ios-sim") || target == "x86_64-apple-ios";
        match self {
            Self::Mac => target.ends_with("-apple-darwin"),
            Self::Phone => target.ends_with("-apple-ios") && !is_simulator,
            Self::Simulator => is_simulator,
        }
    }

    pub(crate) fn is_mac(self) -> bool {
        self == Self::Mac
    }

    fn folder(self) -> &'static str {
        match self {
            Self::Mac => "macos",
            Self::Phone => "ios",
            Self::Simulator => "ios-simulator",
        }
    }

    fn sdk(self) -> &'static str {
        match self {
            Self::Mac => "macosx",
            Self::Phone => "iphoneos",
            Self::Simulator => "iphonesimulator",
        }
    }

    fn oldest(self) -> String {
        match self {
            Self::Mac => format!("-mmacosx-version-min={OLDEST_MAC}"),
            Self::Phone => format!("-miphoneos-version-min={OLDEST_PHONE}"),
            Self::Simulator => format!("-mios-simulator-version-min={OLDEST_PHONE}"),
        }
    }

    /// Where a bundle keeps its files. Bundles on phones have no `Contents`.
    fn contents(self, bundle: &Path) -> PathBuf {
        if self.is_mac() {
            bundle.join("Contents")
        } else {
            bundle.to_owned()
        }
    }

    fn program(self, bundle: &Path, name: &str) -> PathBuf {
        if self.is_mac() {
            bundle.join("Contents/MacOS").join(name)
        } else {
            bundle.join(name)
        }
    }
}

/// Lets cargo build for the oldest phones that the bundle supports.
pub(crate) fn set_oldest_system(command: &mut Command, target: &str) {
    const VARIABLE: &str = "IPHONEOS_DEPLOYMENT_TARGET";
    if is_phone(target) && std::env::var_os(VARIABLE).is_none() {
        command.env(VARIABLE, OLDEST_PHONE);
    }
}

fn run(command: &mut Command, purpose: &str) -> Result<(), Error> {
    let output = command
        .output()
        .map_err(|error| format!("{purpose} needs Apple's Xcode: {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    let reason = String::from_utf8_lossy(&output.stderr);
    Err(format!("{purpose} failed: {reason}").into())
}

fn text(key: &str, value: &str) -> String {
    format!("  <key>{key}</key>\n  <string>{}</string>\n", xml(value))
}

/// The entries that every kind of bundle has.
fn identity(project: &Project, system: AppleSystem, id: &str, name: &str, kind: &str) -> String {
    let mut entries = [
        ("CFBundleDevelopmentRegion", "en"),
        ("CFBundleDisplayName", &project.name),
        ("CFBundleExecutable", name),
        ("CFBundleIdentifier", id),
        ("CFBundleInfoDictionaryVersion", "6.0"),
        ("CFBundleName", name),
        ("CFBundlePackageType", kind),
        ("CFBundleShortVersionString", &project.version),
        ("CFBundleVersion", &project.version),
    ]
    .map(|(key, value)| text(key, value))
    .concat();
    let platform = match system {
        AppleSystem::Mac => return entries + &text("LSMinimumSystemVersion", OLDEST_MAC),
        AppleSystem::Phone => "iPhoneOS",
        AppleSystem::Simulator => "iPhoneSimulator",
    };
    entries += &text("MinimumOSVersion", OLDEST_PHONE);
    entries += &format!(
        "  <key>CFBundleSupportedPlatforms</key>\n  <array>\n    <string>{platform}</string>\n  \
         </array>\n  <key>UIDeviceFamily</key>\n  <array>\n    <integer>1</integer>\n    \
         <integer>2</integer>\n  </array>\n"
    );
    entries
}

fn write_information(folder: &Path, entries: &str) -> Result<(), Error> {
    fs::create_dir_all(folder)?;
    let list = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n{entries}</dict>\n</plist>\n"
    );
    Ok(fs::write(folder.join("Info.plist"), list)?)
}

/// What an iPhone needs to know about the app itself.
const PHONE_APP: &str = "  <key>LSRequiresIPhoneOS</key>
  <true/>
  <key>UIApplicationSceneManifest</key>
  <dict>
    <key>UIApplicationSupportsMultipleScenes</key>
    <false/>
    <key>UISceneConfigurations</key>
    <dict>
      <key>UIWindowSceneSessionRoleApplication</key>
      <array>
        <dict>
          <key>UISceneConfigurationName</key>
          <string>Main</string>
          <key>UISceneDelegateClassName</key>
          <string>SyrupScene</string>
        </dict>
      </array>
    </dict>
  </dict>
  <key>UIApplicationSupportsIndirectInputEvents</key>
  <true/>
  <key>UIBackgroundModes</key>
  <array>
    <string>audio</string>
  </array>
  <key>UILaunchScreen</key>
  <dict/>
  <key>UISupportedInterfaceOrientations</key>
  <array>
    <string>UIInterfaceOrientationPortrait</string>
    <string>UIInterfaceOrientationLandscapeLeft</string>
    <string>UIInterfaceOrientationLandscapeRight</string>
  </array>
  <key>UISupportedInterfaceOrientations~ipad</key>
  <array>
    <string>UIInterfaceOrientationPortrait</string>
    <string>UIInterfaceOrientationPortraitUpsideDown</string>
    <string>UIInterfaceOrientationLandscapeLeft</string>
    <string>UIInterfaceOrientationLandscapeRight</string>
  </array>
";

/// The components of the extension, made from those of the version 2 bundle.
fn extension_entries(components: &str) -> String {
    let factory = "      <key>factoryFunction</key>\n      <string>syrup_au_factory</string>\n";
    let components = components.replace(factory, "      <key>sandboxSafe</key>\n      <true/>\n");
    format!(
        "  <key>NSExtension</key>\n  <dict>\n    <key>NSExtensionPointIdentifier</key>\n    \
         <string>com.apple.AudioUnit-UI</string>\n    <key>NSExtensionPrincipalClass</key>\n    \
         <string>SyrupAudioUnitController</string>\n    <key>NSExtensionAttributes</key>\n    \
         <dict>\n    <key>AudioComponents</key>\n    <array>\n{components}    </array>\n    \
         </dict>\n  </dict>\n"
    )
}

/// Signs without naming a developer. To use the app on an iPhone or share it, sign it again with
/// your own certificate.
fn seal(bundle: &Path, entitlements: Option<&Path>) -> Result<(), Error> {
    let mut command = Command::new("codesign");
    command.args(["--force", "--sign", "-"]);
    if let Some(file) = entitlements {
        command.arg("--entitlements").arg(file);
    }
    run(command.arg(bundle), "signing for Apple's systems")
}

/// Puts the library of the plugin where the extension finds it. Phones accept only frameworks.
fn add_library(
    project: &Project,
    system: AppleSystem,
    app: &Path,
    name: &str,
    libraries: &[&PathBuf],
) -> Result<(PathBuf, PathBuf), Error> {
    let name = format!("{name} Plugin");
    let folder = system.contents(app).join("Frameworks");
    let (bundle, library, inner) = if system.is_mac() {
        let file = format!("{name}.dylib");
        (folder.join(&file), folder.join(&file), file)
    } else {
        let bundle = folder.join(format!("{name}.framework"));
        let id = format!("{}.library", project.bundle_id);
        write_information(&bundle, &identity(project, system, &id, &name, "FMWK"))?;
        let library = bundle.join(&name);
        (bundle, library, format!("{name}.framework/{name}"))
    };
    join_mac(libraries, &library)?;
    run(
        Command::new("install_name_tool")
            .args(["-id", &format!("@rpath/{inner}")])
            .arg(&library),
        "naming the library",
    )?;
    Ok((bundle, library))
}

fn link_extension(
    system: AppleSystem,
    targets: &[&String],
    library: &Path,
    program: &Path,
) -> Result<(), Error> {
    if let Some(folder) = program.parent() {
        fs::create_dir_all(folder)?;
    }
    let frameworks = if system.is_mac() {
        "-Wl,-rpath,@executable_path/../../../../Frameworks"
    } else {
        "-Wl,-rpath,@executable_path/../../Frameworks"
    };
    let mut command = Command::new("xcrun");
    command
        .args(["--sdk", system.sdk(), "clang", "-Os", "-fobjc-arc"])
        .arg(system.oldest());
    for target in targets {
        let processor = match target.split('-').next() {
            Some("aarch64") => "arm64",
            Some(processor) => processor,
            None => continue,
        };
        command.args(["-arch", processor]);
    }
    let mut child = command
        .args(["-x", "objective-c", "-", "-x", "none"])
        .arg(library)
        .args(["-framework", "Foundation"])
        .args(["-framework", "AudioToolbox"])
        .args(["-framework", "CoreAudioKit"])
        .arg(frameworks)
        .arg("-o")
        .arg(program)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|error| format!("an Audio Unit version 3 needs Apple's Xcode: {error}"))?;
    if let Some(mut input) = child.stdin.take() {
        input.write_all(PROGRAM.as_bytes())?;
    }
    if child.wait()?.success() {
        Ok(())
    } else {
        Err("clang could not link the extension".into())
    }
}

/// Builds the app for all `targets`, which belong to one system.
pub(crate) fn bundle(
    project: &Project,
    options: &BundleOptions,
    system: AppleSystem,
    targets: &[&String],
    has_extension: bool,
) -> Result<PathBuf, Error> {
    let app = project.app.as_deref().ok_or(
        "Apple allows an Audio Unit version 3 only inside an app, and this plugin has none: it \
         needs a program with required-features = [\"standalone\"]",
    )?;
    let host = host_target()?;
    let build = |product, target: &str| {
        let flag = (target != host).then_some(target);
        build(project, product, flag, options)
    };
    let mut programs = Vec::new();
    let mut libraries = Vec::new();
    for target in targets {
        programs.push(build(Product::App(app), target)?);
        if has_extension {
            libraries.push(build(Product::Library, target)?);
        }
    }

    let name = safe_file_name(&project.name);
    let folder = project.target_folder.join("bundled").join(system.folder());
    let bundle = folder.join(format!("{name}.app"));
    if bundle.exists() {
        fs::remove_dir_all(&bundle)?;
    }
    let programs: Vec<_> = programs.iter().collect();
    join_mac(&programs, &system.program(&bundle, &name))?;
    let microphone = format!("{name} plays and records through your audio input.");
    let mut entries = identity(project, system, &project.bundle_id, &name, "APPL");
    entries += &text("NSMicrophoneUsageDescription", &microphone);
    if !system.is_mac() {
        entries += PHONE_APP;
    }
    let contents = system.contents(&bundle);
    write_information(&contents, &entries)?;
    fs::write(contents.join("PkgInfo"), "APPL????")?;

    if has_extension {
        let libraries: Vec<_> = libraries.iter().collect();
        let components = match describe_components(&libraries) {
            Ok(components) => components,
            Err(_) => describe_components(&[&build(Product::Library, &host)?])?,
        };
        if components.is_empty() {
            return Err("this plugin has no Audio Unit codes. Set Plugin::AU".into());
        }
        let (sealed, library) = add_library(project, system, &bundle, &name, &libraries)?;
        let extension = contents.join("PlugIns").join(format!("{name}.appex"));
        link_extension(
            system,
            targets,
            &library,
            &system.program(&extension, &name),
        )?;
        let id = format!("{}.auv3", project.bundle_id);
        let entries =
            identity(project, system, &id, &name, "XPC!") + &extension_entries(&components);
        write_information(&system.contents(&extension), &entries)?;
        seal(&sealed, None)?;
        if system.is_mac() {
            let file = folder.join(format!("{name}.entitlements"));
            fs::write(&file, ENTITLEMENTS)?;
            let result = seal(&extension, Some(&file));
            fs::remove_file(&file)?;
            result?;
        } else {
            seal(&extension, None)?;
        }
    }
    seal(&bundle, None)?;
    Ok(bundle)
}
