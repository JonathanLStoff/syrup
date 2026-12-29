use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

use crate::bundle::aax_folder;
use crate::{AaxSetupOptions, Error};

const SDK: &str = "SYRUP_AAX_SDK_PATH";
const SIGN_ID: &str = "SYRUP_SIGN_ID";
const WRAP_CONFIG: &str = "SYRUP_PACE_WCGUID";
const CUSTOMER_NUMBER: &str = "SYRUP_PACE_CUSTOMER_NUMBER";
const CUSTOMER_NAME: &str = "SYRUP_PACE_CUSTOMER_NAME";
const ACCOUNT: &str = "SYRUP_PACE_ACCOUNT";
const PASSWORD: &str = "SYRUP_PACE_PASSWORD";

const CONFIG: &str = ".cargo/config.toml";
const OLDEST_SDK: u32 = 0x0203;
const SCALING_SDK: u32 = 0x020A;
/// Microsoft's compiler cannot open files with longer paths.
const LONGEST_PATH: usize = 259;

/// A setting from the environment, or from the `[env]` table that cargo gives to builds.
fn setting(key: &str) -> Result<Option<String>, Error> {
    if let Ok(value) = env::var(key) {
        return Ok(Some(value).filter(|value| !value.is_empty()));
    }
    for folder in env::current_dir()?.ancestors() {
        let file = folder.join(CONFIG);
        let Ok(text) = fs::read_to_string(&file) else {
            continue;
        };
        let config: toml::Table = text
            .parse()
            .map_err(|error| format!("{}: {error}", file.display()))?;
        let entry = config.get("env").and_then(|env| env.get(key));
        let value = entry.and_then(|entry| entry.get("value").unwrap_or(entry).as_str());
        if let Some(value) = value.filter(|value| !value.is_empty()) {
            return Ok(Some(value.to_owned()));
        }
    }
    Ok(None)
}

struct Sdk {
    folder: PathBuf,
    version: u32,
}

impl Sdk {
    /// Finds the SDK in a folder, or one level deeper, where archives put it.
    fn find(folder: &Path) -> Result<Self, Error> {
        let header = "Interfaces/AAX_Version.h";
        let inner = fs::read_dir(folder)
            .map_err(|error| format!("{}: {error}", folder.display()))?
            .flatten()
            .map(|entry| entry.path());
        let folder = std::iter::once(folder.to_owned())
            .chain(inner)
            .find(|folder| folder.join(header).is_file())
            .ok_or_else(|| format!("{} is not an extracted AAX SDK", folder.display()))?;
        let text = String::from_utf8_lossy(&fs::read(folder.join(header))?).into_owned();
        let version = text
            .lines()
            .filter_map(|line| line.trim().strip_prefix("#define"))
            .filter_map(|line| line.trim().strip_prefix("AAX_SDK_VERSION"))
            .find_map(|value| {
                let digits = value.trim_matches(|c: char| c.is_whitespace() || "()".contains(c));
                u32::from_str_radix(digits.strip_prefix("0x")?, 16).ok()
            })
            .ok_or("this AAX SDK does not say which version it is")?;
        Ok(Self { folder, version })
    }

    fn version_name(&self) -> String {
        format!("{}.{}", self.version >> 8, self.version & 0xFF)
    }

    fn longest_path(&self) -> usize {
        let parts = ["Interfaces", "Libs/AAXLibrary"];
        let longest = parts
            .iter()
            .map(|part| longest_path(&self.folder.join(part)));
        longest.max().unwrap_or(0)
    }
}

fn longest_path(folder: &Path) -> usize {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let lengths = entries.map(|entry| {
        let path = entry.path();
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            longest_path(&path)
        } else {
            path.as_os_str().len()
        }
    });
    lengths.max().unwrap_or(0)
}

/// The newest PACE signing tool on this computer.
fn wraptool() -> Option<PathBuf> {
    let (roots, tools): (Vec<PathBuf>, &[&str]) = if cfg!(windows) {
        let keys = ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"];
        let roots = keys.iter().filter_map(env::var_os).map(PathBuf::from);
        (roots.collect(), &["bin/wraptool.exe", "wraptool.exe"])
    } else {
        (vec!["/Applications".into()], &["bin/wraptool", "wraptool"])
    };
    let versions = roots
        .iter()
        .filter_map(|root| fs::read_dir(root.join("PACEAntiPiracy/Eden/Fusion/Versions")).ok())
        .flat_map(|entries| entries.flatten().map(|entry| entry.path()));
    let found = versions.filter_map(|folder| {
        let number: u32 = folder.file_name()?.to_str()?.parse().ok()?;
        let tool = tools.iter().map(|tool| folder.join(tool));
        Some((number, tool.into_iter().find(|tool| tool.is_file())?))
    });
    found
        .max_by_key(|(number, _)| *number)
        .map(|(_, tool)| tool)
}

/// The certificates that can sign programs, one per line.
fn certificates() -> Result<Vec<String>, Error> {
    let output = if cfg!(windows) {
        let script = "foreach ($place in 'CurrentUser', 'LocalMachine') { \
            $store = New-Object Security.Cryptography.X509Certificates.X509Store 'My', $place; \
            $store.Open(0); \
            $store.Certificates.Find('FindByApplicationPolicy', '1.3.6.1.5.5.7.3.3', $true) | \
            ForEach-Object { $_.Thumbprint + ' ' + $_.Subject } }";
        Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .output()?
    } else {
        Command::new("security")
            .args(["find-identity", "-v", "-p", "codesigning"])
            .output()?
    };
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().into());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let lines = text.lines().map(str::trim);
    let is_certificate = |line: &&str| {
        !line.is_empty() && (cfg!(windows) || line.starts_with(|c: char| c.is_ascii_digit()))
    };
    Ok(lines
        .filter(is_certificate)
        .filter(|line| !line.ends_with("valid identities found"))
        .map(str::to_owned)
        .collect())
}

fn pro_tools() -> Vec<PathBuf> {
    let folder = if cfg!(windows) {
        env::var_os("ProgramW6432").map(|root| PathBuf::from(root).join("Avid"))
    } else {
        Some("/Applications".into())
    };
    let entries = folder.and_then(|folder| fs::read_dir(folder).ok());
    let paths = entries.into_iter().flatten().flatten();
    paths
        .map(|entry| entry.path())
        .filter(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            name.starts_with("Pro Tools")
        })
        .collect()
}

fn good(text: impl std::fmt::Display) {
    println!("  ok   {text}");
}

fn problem(text: impl std::fmt::Display, fix: impl std::fmt::Display) {
    println!("  FIX  {text}\n       {fix}");
}

fn check_sdk() -> Result<bool, Error> {
    let get = "Download it from https://my.avid.com/products/cppsdk, extract it, then run: \
               cargo syrup aax-setup --sdk <folder>";
    let Some(folder) = setting(SDK)? else {
        problem("the AAX SDK is not set up", get);
        return Ok(false);
    };
    let sdk = match Sdk::find(Path::new(&folder)) {
        Ok(sdk) => sdk,
        Err(error) => {
            problem(error, get);
            return Ok(false);
        }
    };
    let name = sdk.version_name();
    if sdk.version < OLDEST_SDK {
        problem(format!("AAX SDK {name} is too old"), get);
        return Ok(false);
    }
    good(format!("AAX SDK {name} in {}", sdk.folder.display()));
    if sdk.version < SCALING_SDK {
        problem(
            format!("SDK {name} cannot follow Pro Tools window scaling"),
            "Use SDK 2.10 or later",
        );
    }
    let length = sdk.longest_path();
    if cfg!(windows) && length > LONGEST_PATH {
        problem(
            format!("SDK files have paths of up to {length} characters, too long for the compiler"),
            r"Move the SDK to a short folder such as C:\aax",
        );
        return Ok(false);
    }
    Ok(true)
}

fn check_signing() -> Result<(), Error> {
    match wraptool() {
        Some(tool) => good(tool.display()),
        None => problem(
            "PACE's wraptool is not installed",
            "Ask audiosdk@avid.com for signing access, then install the tools PACE gives you",
        ),
    }
    match certificates() {
        Ok(list) if list.is_empty() => problem(
            "no certificate for signing programs was found",
            if cfg!(windows) {
                "Install an Authenticode certificate into your Personal store"
            } else {
                "Install a Developer ID Application certificate into your keychain"
            },
        ),
        Ok(list) => {
            for certificate in list {
                good(format!("certificate {certificate}"));
            }
            if setting(SIGN_ID)?.is_none() {
                problem(
                    format!("{SIGN_ID} is not set"),
                    "Set it to the certificate to use: its thumbprint on Windows, its name on macOS",
                );
            }
        }
        Err(error) => problem(
            format!("certificates could not be listed: {error}"),
            "Check them in your system's certificate manager",
        ),
    }
    match Publisher::find() {
        Ok(_) => good("PACE publisher settings"),
        Err(error) => problem(error, "PACE Central shows these values for your company"),
    }
    Ok(())
}

fn check_pro_tools() {
    let copies = pro_tools();
    for copy in &copies {
        good(copy.display());
    }
    let is_developer = |copy: &PathBuf| copy.to_string_lossy().contains("Developer");
    if !copies.iter().any(is_developer) {
        problem(
            "Pro Tools Developer was not found",
            "Get it from your Avid developer account. Other copies load only signed plugins",
        );
    }
    match aax_folder() {
        Some(folder) if folder.is_dir() => good(format!("plugin folder {}", folder.display())),
        Some(folder) => problem(
            format!("the plugin folder {} does not exist", folder.display()),
            "Installing Pro Tools creates it",
        ),
        None => {}
    }
}

fn check_system() -> Result<(), Error> {
    if cfg!(any(windows, target_os = "macos")) {
        Ok(())
    } else {
        Err("AAX plugins exist only on Windows and macOS".into())
    }
}

pub(crate) fn doctor() -> Result<(), Error> {
    check_system()?;
    println!("Building");
    let can_build = check_sdk()?;
    println!("Running");
    check_pro_tools();
    println!("Signing");
    check_signing()?;
    if can_build {
        println!("\nReady to build: cargo syrup bundle --format aax");
        Ok(())
    } else {
        Err("AAX plugins cannot be built yet".into())
    }
}

pub(crate) fn setup(options: &AaxSetupOptions) -> Result<(), Error> {
    check_system()?;
    let sdk = Sdk::find(&std::path::absolute(&options.sdk)?)?;
    if sdk.version < OLDEST_SDK {
        return Err(format!("AAX SDK {} is too old", sdk.version_name()).into());
    }
    let folder = sdk
        .folder
        .to_str()
        .ok_or("the path of the SDK must be valid Unicode")?;
    let file = Path::new(CONFIG);
    let line = format!("{SDK} = {}", toml::Value::from(folder));
    if file.exists() {
        println!("{CONFIG} already exists. Add this to its [env] table:\n\n{line}");
        return Ok(());
    }
    fs::create_dir_all(".cargo")?;
    let text = format!(
        "[env]\n{line}\n\n\
         # To sign for all copies of Pro Tools, fill in the certificate and one of the two\n\
         # ways to name your company to PACE.\n\
         # {SIGN_ID} = \"\"\n\
         # {WRAP_CONFIG} = \"\"\n\
         # {CUSTOMER_NUMBER} = \"\"\n\
         # {CUSTOMER_NAME} = \"\"\n"
    );
    ignore_config()?;
    fs::write(file, text)?;
    println!("Created {CONFIG}, which git ignores");
    println!("Next: cargo syrup aax-doctor");
    Ok(())
}

fn ignore_config() -> Result<(), Error> {
    let file = Path::new(".gitignore");
    let mut text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(format!(".gitignore: {error}").into()),
    };
    let line = format!("/{CONFIG}");
    if text.lines().any(|other| other.trim() == line) {
        return Ok(());
    }
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&line);
    text.push('\n');
    Ok(fs::write(file, text)?)
}

/// How PACE knows the company that signs.
enum Publisher {
    WrapConfig(String),
    Customer { number: String, name: String },
}

impl Publisher {
    fn find() -> Result<Self, Error> {
        if let Some(id) = setting(WRAP_CONFIG)? {
            return Ok(Self::WrapConfig(id));
        }
        match (setting(CUSTOMER_NUMBER)?, setting(CUSTOMER_NAME)?) {
            (Some(number), Some(name)) => Ok(Self::Customer { number, name }),
            _ => Err(format!(
                "PACE signing needs {WRAP_CONFIG}, or both {CUSTOMER_NUMBER} and {CUSTOMER_NAME}"
            )
            .into()),
        }
    }
}

/// Signs AAX bundles with PACE's tool.
pub(crate) struct Signer {
    tool: PathBuf,
    publisher: Publisher,
    certificate: String,
    login: Vec<(&'static str, String)>,
}

impl Signer {
    /// Collects everything signing needs, so that a missing setting shows before a long build.
    pub(crate) fn find() -> Result<Self, Error> {
        check_system()?;
        let tool = wraptool()
            .ok_or("PACE's wraptool is not installed. Run cargo syrup aax-doctor for help")?;
        let certificate = setting(SIGN_ID)?
            .ok_or_else(|| format!("signing needs {SIGN_ID}. Run cargo syrup aax-doctor"))?;
        let login = [("--account", ACCOUNT), ("--password", PASSWORD)];
        let login = login
            .into_iter()
            .filter_map(|(flag, key)| Some((flag, env::var(key).ok()?)))
            .collect();
        Ok(Self {
            tool,
            publisher: Publisher::find()?,
            certificate,
            login,
        })
    }

    pub(crate) fn sign(&self, bundle: &Path, product: &str) -> Result<(), Error> {
        let mut command = Command::new(&self.tool);
        command.arg("sign").args(["--signid", &self.certificate]);
        match &self.publisher {
            Publisher::WrapConfig(id) => command.args(["--wcguid", id]),
            Publisher::Customer { number, name } => command
                .args(["--customernumber", number])
                .args(["--customername", name])
                .args(["--productname", product]),
        };
        for (flag, value) in &self.login {
            command.args([flag, value.as_str()]);
        }
        if self.login.len() == 2 {
            command.arg("--allowsigningservice");
        }
        command.arg("--in").arg(bundle);
        self.run(command, "sign", bundle)?;
        let mut command = Command::new(&self.tool);
        command.arg("verify").arg("--in").arg(bundle);
        self.run(command, "verify", bundle)
    }

    fn run(&self, mut command: Command, action: &str, bundle: &Path) -> Result<(), Error> {
        let status = command
            .status()
            .map_err(|error| format!("could not run {}: {error}", self.tool.display()))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("wraptool could not {action} {}", bundle.display()).into())
        }
    }
}
