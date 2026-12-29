#![deny(unsafe_code)]

mod aax;
mod apple;
mod bundle;
#[allow(unsafe_code)]
mod library;
mod new;
mod project;
mod validate;
mod version;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, ValueEnum};

pub(crate) type Error = Box<dyn std::error::Error>;

#[derive(Parser)]
#[command(name = "cargo", bin_name = "cargo")]
enum Cargo {
    /// Creates and packages SYRUP plugins
    Syrup(Syrup),
}

#[derive(Args)]
#[command(version)]
struct Syrup {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Creates a plugin project that is ready to build
    New(NewOptions),
    /// Builds a plugin and packages it for hosts
    Bundle(BundleOptions),
    /// Builds a plugin and checks it with clap-validator, pluginval and auval
    Validate(ValidateOptions),
    /// Tells this project where the AAX SDK is
    AaxSetup(AaxSetupOptions),
    /// Checks what this computer needs to build, run and sign AAX plugins
    AaxDoctor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum Window {
    React,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum Kind {
    Effect,
    Instrument,
}

#[derive(Args)]
pub(crate) struct NewOptions {
    /// The folder to create, which also names the plugin
    pub path: PathBuf,
    /// Your name or company, as hosts show it
    #[arg(long, default_value = "My Company")]
    pub vendor: String,
    /// An effect that changes sound, or an instrument that plays notes
    #[arg(long, value_enum, default_value_t = Kind::Effect)]
    pub kind: Kind,
    /// The window: a React page, or none to let SYRUP make one from the parameters
    #[arg(long, value_enum, default_value_t = Window::React)]
    pub ui: Window,
    /// Use a local copy of SYRUP instead of the one on GitHub
    #[arg(long)]
    pub syrup_path: Option<PathBuf>,
}

#[derive(Args)]
pub(crate) struct BundleOptions {
    /// The package to bundle, when there are several
    #[arg(short, long)]
    pub package: Option<String>,
    /// Build without optimizations
    #[arg(long)]
    pub debug: bool,
    /// Formats to create. All plugin formats that it exports are created by default
    #[arg(short, long, value_delimiter = ',')]
    pub format: Vec<Format>,
    /// Rust targets to build for, such as aarch64-pc-windows-msvc
    #[arg(short, long, value_delimiter = ',')]
    pub target: Vec<String>,
    /// Cargo features of the plugin to turn on
    #[arg(short = 'F', long, value_delimiter = ',')]
    pub features: Vec<String>,
    /// Copy the result into your plugin folders, so that DAWs find it
    #[arg(long)]
    pub install: bool,
    /// Sign AAX plugins with PACE, so that all copies of Pro Tools load them
    #[arg(long)]
    pub sign: bool,
}

#[derive(Args)]
pub(crate) struct ValidateOptions {
    /// The package to check, when there are several
    #[arg(short, long)]
    pub package: Option<String>,
    /// Cargo features of the plugin to turn on
    #[arg(short = 'F', long, value_delimiter = ',')]
    pub features: Vec<String>,
}

#[derive(Args)]
pub(crate) struct AaxSetupOptions {
    /// The folder with the extracted AAX SDK
    #[arg(long)]
    pub sdk: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum Format {
    /// An Audio Unit (version 2) for macOS
    Au,
    /// An Audio Unit (version 3) for macOS, iPhone and iPad, inside the standalone app. This is
    /// what targets such as aarch64-apple-ios get by default
    Auv3,
    Clap,
    Lv2,
    Vst3,
    Aax,
    /// An app that plays through the devices of the computer. Name it to get it
    Standalone,
}

fn main() -> ExitCode {
    let Cargo::Syrup(syrup) = Cargo::parse();
    let result = match syrup.command {
        Command::New(options) => new::run(&options),
        Command::Bundle(options) => bundle::run(&options).map(drop),
        Command::Validate(options) => validate::run(options),
        Command::AaxSetup(options) => aax::setup(&options),
        Command::AaxDoctor => aax::doctor(),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}
