use std::fs;
use std::io;
use std::path::Path;

use crate::{Error, NewOptions};

const FILES: &[(&str, &str)] = &[
    (
        "Cargo.toml",
        include_str!("../templates/react/Cargo.toml.in"),
    ),
    ("build.rs", include_str!("../templates/react/build.rs")),
    (".gitignore", include_str!("../templates/react/gitignore")),
    ("README.md", include_str!("../templates/react/README.md")),
    ("src/lib.rs", include_str!("../templates/react/src/lib.rs")),
    (
        "src/main.rs",
        include_str!("../templates/react/src/main.rs"),
    ),
    (
        "ui/package.json",
        include_str!("../templates/react/ui/package.json"),
    ),
    (
        "ui/tsconfig.json",
        include_str!("../templates/react/ui/tsconfig.json"),
    ),
    (
        "ui/vite.config.ts",
        include_str!("../templates/react/ui/vite.config.ts"),
    ),
    (
        "ui/index.html",
        include_str!("../templates/react/ui/index.html"),
    ),
    (
        "ui/src/main.tsx",
        include_str!("../templates/react/ui/src/main.tsx"),
    ),
    (
        "ui/src/App.tsx",
        include_str!("../templates/react/ui/src/App.tsx"),
    ),
    (
        "ui/src/style.css",
        include_str!("../templates/react/ui/src/style.css"),
    ),
    (
        "ui/src/syrup.ts",
        include_str!("../../../packages/syrup-ui/src/syrup.ts"),
    ),
    (
        "ui/src/react.ts",
        include_str!("../../../packages/syrup-ui/src/react.ts"),
    ),
];

/// Splits a name into words, so that `my-gain`, `my_gain` and `My Gain` are the same.
fn words(name: &str) -> Vec<String> {
    name.split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

fn capitalized(word: &str) -> String {
    let (first, rest) = word.split_at(1);
    format!("{}{rest}", first.to_ascii_uppercase())
}

fn escaped(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

pub(crate) fn run(options: &NewOptions) -> Result<(), Error> {
    let name = options.path.file_name().and_then(|name| name.to_str());
    let words = words(name.ok_or("the folder needs a name")?);
    if !words
        .first()
        .is_some_and(|word| word.starts_with(|first: char| first.is_ascii_alphabetic()))
    {
        return Err("the name must start with a letter from a to z".into());
    }
    let vendor = options.vendor.trim();
    if vendor.is_empty() || vendor.chars().any(char::is_control) {
        return Err("the vendor name is not usable".into());
    }
    let is_empty = match fs::read_dir(&options.path) {
        Ok(mut entries) => entries.next().is_none(),
        Err(error) => error.kind() == io::ErrorKind::NotFound,
    };
    if !is_empty {
        return Err(format!("{} already exists and is not empty", options.path.display()).into());
    }
    let source = match &options.syrup_path {
        Some(path) => {
            let crates = std::path::absolute(path)?.join("crates");
            if !crates.join("syrup/Cargo.toml").exists() {
                return Err(format!("{} is not a copy of SYRUP", path.display()).into());
            }
            let folder = escaped(&crates.display().to_string().replace('\\', "/"));
            (
                format!("path = \"{folder}/syrup\""),
                format!("path = \"{folder}/syrup-build\""),
            )
        }
        None => {
            let git = format!("git = \"{}\"", env!("CARGO_PKG_REPOSITORY"));
            (git.clone(), git)
        }
    };
    let vendor_id: String = vendor.chars().filter(char::is_ascii_alphanumeric).collect();
    let vendor_id = if vendor_id.is_empty() {
        "vendor".to_owned()
    } else {
        vendor_id.to_ascii_lowercase()
    };
    let package = words.join("-");
    let title = words
        .iter()
        .map(|word| capitalized(word))
        .collect::<Vec<_>>();
    let values = [
        ("{{package}}", package.clone()),
        ("{{crate}}", package.replace('-', "_")),
        ("{{name}}", title.join(" ")),
        ("{{type}}", title.concat()),
        ("{{vendor}}", escaped(vendor)),
        ("{{id}}", format!("com.{vendor_id}.{package}")),
        ("{{syrup}}", source.0),
        ("{{syrup-build}}", source.1),
    ];
    for (path, contents) in FILES {
        let path = options.path.join(path);
        fs::create_dir_all(path.parent().unwrap_or(Path::new(".")))?;
        let contents = values
            .iter()
            .fold((*contents).to_owned(), |text, (key, value)| {
                text.replace(key, value)
            });
        fs::write(path, contents)?;
    }
    println!(
        "Created {}\n\n  cd {}\n  cargo syrup bundle --install",
        options.path.display(),
        options.path.display()
    );
    Ok(())
}
