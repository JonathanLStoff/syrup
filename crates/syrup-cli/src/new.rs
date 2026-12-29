use std::fs;
use std::io;
use std::path::Path;

use crate::{Error, Kind, NewOptions, Window};

const FILES: &[(&str, &str)] = &[
    (
        "Cargo.toml",
        include_str!("../templates/react/Cargo.toml.in"),
    ),
    ("build.rs", include_str!("../templates/react/build.rs")),
    (".gitignore", include_str!("../templates/react/gitignore")),
    ("README.md", include_str!("../templates/react/README.md")),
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
    ("ui/src/syrup.ts", include_str!("../assets/syrup.ts")),
    ("ui/src/react.ts", include_str!("../assets/react.ts")),
    ("ui/src/syrup-ui.js", include_str!("../assets/syrup-ui.js")),
];

const EFFECT: &[(&str, &str)] = &[
    ("src/lib.rs", include_str!("../templates/react/src/lib.rs")),
    (
        "ui/src/App.tsx",
        include_str!("../templates/react/ui/src/App.tsx"),
    ),
    (
        "ui/src/style.css",
        include_str!("../templates/react/ui/src/style.css"),
    ),
];

const INSTRUMENT: &[(&str, &str)] = &[
    ("src/lib.rs", include_str!("../templates/instrument/lib.rs")),
    (
        "ui/src/App.tsx",
        include_str!("../templates/instrument/App.tsx"),
    ),
    (
        "ui/src/style.css",
        include_str!("../templates/instrument/style.css"),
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

/// Keeps or drops the lines between `{{part}}` and `{{/part}}`.
fn choose(text: &str, part: &str, is_kept: bool) -> String {
    let (start, end) = (format!("{{{{{part}}}}}"), format!("{{{{/{part}}}}}"));
    let mut is_inside = false;
    let mut chosen = String::with_capacity(text.len());
    for line in text.lines() {
        if line == start || line == end {
            is_inside = line == start;
        } else if is_kept || !is_inside {
            chosen.push_str(line);
            chosen.push('\n');
        }
    }
    chosen
}

/// The Audio Unit code of a vendor: its first four letters and digits. Apple wants a capital.
fn vendor_code(vendor: &str) -> String {
    let mut code: String = vendor
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .chain("xxxx".chars())
        .take(4)
        .collect();
    if !code.contains(|character: char| character.is_ascii_uppercase()) {
        let first = code.find(|character: char| character.is_ascii_alphabetic());
        match first {
            Some(first) => code[first..=first].make_ascii_uppercase(),
            None => code.replace_range(3.., "X"),
        }
    }
    code
}

/// An Audio Unit code that is the same each time for one plugin and differs between plugins.
fn plugin_code(id: &str) -> String {
    const CHARACTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let mut hash = id.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    let count = CHARACTERS.len() as u64;
    (0..4)
        .map(|_| {
            let character = CHARACTERS[(hash % count) as usize];
            hash /= count;
            char::from(character)
        })
        .collect()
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
    let has_window = options.ui == Window::React;
    let is_instrument = options.kind == Kind::Instrument;
    let own_files = if is_instrument { INSTRUMENT } else { EFFECT };
    let id = format!("com.{vendor_id}.{package}");
    let values = [
        ("{{package}}", package.clone()),
        ("{{crate}}", package.replace('-', "_")),
        ("{{name}}", title.join(" ")),
        ("{{type}}", title.concat()),
        ("{{vendor}}", escaped(vendor)),
        ("{{au-vendor}}", vendor_code(vendor)),
        ("{{au-plugin}}", plugin_code(&id)),
        ("{{id}}", id),
        (
            "{{editor}}",
            if has_window { "Editor, " } else { "" }.to_owned(),
        ),
        ("{{syrup}}", source.0),
        ("{{syrup-build}}", source.1),
    ];
    for (path, contents) in FILES.iter().chain(own_files) {
        if !has_window && (path.starts_with("ui/") || *path == "build.rs") {
            continue;
        }
        let contents = choose(contents, "window", has_window);
        let contents = choose(&contents, "plain", !has_window);
        let contents = choose(&contents, "instrument", is_instrument);
        let contents = choose(&contents, "effect", !is_instrument);
        let path = options.path.join(path);
        fs::create_dir_all(path.parent().unwrap_or(Path::new(".")))?;
        let contents = values
            .iter()
            .fold(contents, |text, (key, value)| text.replace(key, value));
        fs::write(path, contents)?;
    }
    println!(
        "Created {}\n\n  cd {}\n  cargo syrup bundle --install",
        options.path.display(),
        options.path.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{choose, plugin_code, vendor_code};

    #[test]
    fn every_vendor_gets_a_code_that_apple_accepts() {
        for (vendor, code) in [
            ("My Company", "MyCo"),
            ("ab", "Abxx"),
            ("3d audio", "3Dau"),
            ("4711 0", "471X"),
            ("Ü", "Xxxx"),
        ] {
            assert_eq!(vendor_code(vendor), code);
        }
    }

    #[test]
    fn a_plugin_keeps_its_code() {
        let code = plugin_code("com.mycompany.my-gain");
        assert_eq!(code, plugin_code("com.mycompany.my-gain"));
        assert_ne!(code, plugin_code("com.mycompany.my-delay"));
        assert!(code.len() == 4 && code.bytes().all(|byte| byte.is_ascii_alphanumeric()));
    }

    #[test]
    fn a_part_is_kept_or_dropped() {
        let text = "a\n{{window}}\nb\n{{/window}}\nc\n";
        assert_eq!(choose(text, "window", true), "a\nb\nc\n");
        assert_eq!(choose(text, "window", false), "a\nc\n");
    }
}
