use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use syrup_core::json::{Limits, Value, parse};

use crate::Error;

/// A plugin package and its `[package.metadata.syrup]` settings.
pub(crate) struct Project {
    pub package: String,
    pub folder: PathBuf,
    pub target_folder: PathBuf,
    pub version: String,
    pub description: Option<String>,
    pub vendor: Option<String>,
    /// The name of the bundle files.
    pub name: String,
    pub bundle_id: String,
    /// The program that runs the plugin without a DAW.
    pub app: Option<String>,
    /// A hand-written control surface layout for AAX, instead of the generated one.
    pub page_tables: Option<PathBuf>,
    /// The folder and command that build the web interface.
    pub frontend: Option<(PathBuf, String)>,
}

pub(crate) fn cargo() -> Command {
    Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key)?.as_str().map(str::to_owned)
}

fn builds_library(package: &Value) -> bool {
    let targets = package["targets"].as_array().into_iter().flatten();
    let mut kinds =
        targets.flat_map(|target| target["crate_types"].as_array().into_iter().flatten());
    kinds.any(|kind| kind == "cdylib")
}

fn app(package: &Value) -> Option<String> {
    let is_app = |target: &&Value| {
        let has = |list: &str, wanted: &str| {
            let list = target[list].as_array().into_iter().flatten();
            list.into_iter().any(|item| item == wanted)
        };
        has("kind", "bin") && has("required-features", "standalone")
    };
    let app = package["targets"].as_array()?.iter().find(is_app)?;
    text(app, "name")
}

impl Project {
    pub(crate) fn find(wanted: Option<&str>) -> Result<Self, Error> {
        let output = cargo()
            .args(["metadata", "--no-deps", "--format-version", "1"])
            .stderr(Stdio::inherit())
            .output()?;
        if !output.status.success() {
            return Err("cargo could not read this project".into());
        }
        let metadata = parse(&output.stdout, Limits::default())?;
        let here = std::env::current_dir()?.join("Cargo.toml");
        let packages: Vec<&Value> = metadata["packages"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|package| wanted.is_none_or(|name| package["name"] == name))
            .filter(|package| builds_library(package))
            .collect();
        let is_here = |package: &&&Value| {
            let manifest = package["manifest_path"].as_str().map(Path::new);
            manifest == Some(here.as_path())
        };
        let package = match (packages.iter().find(is_here), packages.as_slice()) {
            (Some(package), _) => *package,
            (None, [package]) => *package,
            (None, []) => {
                return Err(
                    "no plugin found: its Cargo.toml needs crate-type = [\"cdylib\"]".into(),
                );
            }
            (None, several) => {
                let names: Vec<_> = several
                    .iter()
                    .filter_map(|package| text(package, "name"))
                    .collect();
                return Err(format!("choose a plugin with -p: {}", names.join(", ")).into());
            }
        };
        let missing = "cargo gave incomplete information about this package";
        let package_name = text(package, "name").ok_or(missing)?;
        let manifest = PathBuf::from(text(package, "manifest_path").ok_or(missing)?);
        let folder = manifest.parent().ok_or(missing)?.to_owned();
        let settings = &package["metadata"]["syrup"];
        let frontend = settings.get("frontend").map(|frontend| {
            let build = text(frontend, "build").unwrap_or_else(|| "npm run build".to_owned());
            (
                folder.join(text(frontend, "folder").unwrap_or_default()),
                build,
            )
        });
        let bundle_id =
            text(settings, "id").unwrap_or_else(|| format!("com.example.{package_name}"));
        Ok(Self {
            name: text(settings, "name").unwrap_or_else(|| package_name.clone()),
            description: text(package, "description"),
            vendor: text(settings, "vendor")
                .or_else(|| text(&metadata["metadata"]["syrup"], "vendor")),
            version: text(package, "version").ok_or(missing)?,
            target_folder: text(&metadata, "target_directory").ok_or(missing)?.into(),
            package: package_name,
            page_tables: text(settings, "aax-page-tables").map(|file| folder.join(file)),
            bundle_id,
            app: app(package),
            frontend,
            folder,
        })
    }

    /// Builds the web interface, installing its packages the first time.
    pub(crate) fn build_frontend(&self) -> Result<(), Error> {
        let Some((folder, build)) = &self.frontend else {
            return Ok(());
        };
        let npm = if cfg!(windows) { "npm.cmd" } else { "npm" };
        if build.starts_with("npm ") && Command::new(npm).arg("--version").output().is_err() {
            return Err("the window of this plugin needs Node.js: https://nodejs.org".into());
        }
        if folder.join("package.json").exists() && !folder.join("node_modules").exists() {
            run_shell("npm install", folder)?;
        }
        run_shell(build, folder)
    }
}

fn run_shell(line: &str, folder: &Path) -> Result<(), Error> {
    let (shell, flag) = if cfg!(windows) {
        ("cmd", "/C")
    } else {
        ("sh", "-c")
    };
    let status = Command::new(shell)
        .args([flag, line])
        .current_dir(folder)
        .status()
        .map_err(|error| format!("could not run \"{line}\": {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("\"{line}\" failed in {}", folder.display()).into())
    }
}
