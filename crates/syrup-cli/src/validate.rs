use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use syrup_core::json::{Limits, parse};

use crate::{BundleOptions, Error, Format, ValidateOptions, bundle};

/// A program that checks plugins of one format.
struct Validator {
    format: Format,
    program: &'static str,
    /// The variable that says where the program is.
    variable: &'static str,
    arguments: &'static [&'static str],
    source: &'static str,
}

const VALIDATORS: [Validator; 2] = [
    Validator {
        format: Format::Clap,
        program: "clap-validator",
        variable: "CLAP_VALIDATOR",
        arguments: &["validate"],
        source: "https://github.com/free-audio/clap-validator/releases",
    },
    Validator {
        format: Format::Vst3,
        program: "pluginval",
        variable: "PLUGINVAL",
        arguments: &["--strictness-level", "10", "--validate"],
        source: "https://github.com/Tracktion/pluginval/releases",
    },
];

/// Debug builds of SYRUP plugins print this when their audio code uses memory.
const HEAP_WARNING: &str = "used the heap";

/// The type, subtype and manufacturer of every Audio Unit in a bundle.
fn au_codes(plugin: &Path) -> Result<Vec<[String; 3]>, Error> {
    let output = Command::new("plutil")
        .args(["-extract", "AudioComponents", "json", "-o", "-"])
        .arg(plugin.join("Contents/Info.plist"))
        .output()?;
    if !output.status.success() {
        return Err(format!("{} lists no Audio Units", plugin.display()).into());
    }
    let components = parse(&output.stdout, Limits::default())?;
    let components = components.as_array().into_iter().flatten();
    Ok(components
        .map(|component| {
            ["type", "subtype", "manufacturer"]
                .map(|key| component[key].as_str().unwrap_or_default().to_owned())
        })
        .collect())
}

/// Installs an Audio Unit and checks it. Apple's auval sees only installed plugins.
fn check_au(plugin: &Path) -> Result<(), Error> {
    let installed = bundle::install(Format::Au, plugin)?;
    for codes in au_codes(&installed)? {
        let output = Command::new("auval").arg("-v").args(&codes).output()?;
        judge("auval", &output, plugin)?;
    }
    Ok(())
}

/// Reports what a validator found.
fn judge(program: &str, output: &Output, plugin: &Path) -> Result<(), Error> {
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    let uses_heap = text.contains(HEAP_WARNING);
    if output.status.success() && !uses_heap {
        println!("Passed {program}: {}", plugin.display());
        return Ok(());
    }
    eprintln!("{text}");
    let reason = if uses_heap {
        "its audio code uses memory"
    } else {
        "it failed"
    };
    Err(format!("{program}: {reason}: {}", plugin.display()).into())
}

impl Validator {
    fn check(&self, plugin: &Path) -> Result<(), Error> {
        let program = std::env::var_os(self.variable)
            .map_or_else(|| PathBuf::from(self.program), PathBuf::from);
        let output = Command::new(&program)
            .args(self.arguments)
            .arg(plugin)
            .output()
            .map_err(|error| match error.kind() {
                ErrorKind::NotFound => format!(
                    "{} is missing. Download it from {} and put it on your PATH, or set {} to it",
                    program.display(),
                    self.source,
                    self.variable
                ),
                _ => format!("could not run {}: {error}", program.display()),
            })?;
        judge(self.program, &output, plugin)
    }
}

/// Builds a plugin and runs the validator of every format it exports.
pub(crate) fn run(options: ValidateOptions) -> Result<(), Error> {
    let bundles = bundle::run(&BundleOptions {
        package: options.package,
        features: options.features,
        debug: true,
        format: Vec::new(),
        target: Vec::new(),
        install: false,
        sign: false,
    })?;
    for (format, plugin) in &bundles {
        if *format == Format::Au {
            check_au(plugin)?;
            continue;
        }
        match VALIDATORS
            .iter()
            .find(|validator| validator.format == *format)
        {
            Some(validator) => validator.check(plugin)?,
            None => println!(
                "Not checked, because {format:?} has no validator: {}",
                plugin.display()
            ),
        }
    }
    Ok(())
}
