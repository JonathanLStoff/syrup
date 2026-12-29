use crate::{Key, KeyPress, Modifiers, NamedKey};

/// Keys that choose a line of a menu, such as Ctrl+S.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shortcut {
    key: Key,
    modifiers: Modifiers,
}

impl Shortcut {
    /// A letter or digit together with Ctrl, or with Cmd on macOS.
    pub fn command(key: char) -> Self {
        let modifier = if cfg!(target_os = "macos") {
            Modifiers::META
        } else {
            Modifiers::CONTROL
        };
        Self {
            key: Key::Character(key.to_lowercase().collect()),
            modifiers: modifier,
        }
    }

    /// A key without letters, such as F5 or Delete.
    pub fn named(key: NamedKey) -> Self {
        Self {
            key: Key::Named(key),
            modifiers: Modifiers::empty(),
        }
    }

    pub fn shift(mut self) -> Self {
        self.modifiers |= Modifiers::SHIFT;
        self
    }

    pub fn alt(mut self) -> Self {
        self.modifiers |= Modifiers::ALT;
        self
    }

    pub fn matches(&self, press: &KeyPress) -> bool {
        let used = Modifiers::SHIFT | Modifiers::ALT | Modifiers::CONTROL | Modifiers::META;
        let is_key = match (&self.key, &press.key) {
            (Key::Character(key), Key::Character(pressed)) => *key == pressed.to_lowercase(),
            (key, pressed) => key == pressed,
        };
        is_key && press.modifiers & used == self.modifiers
    }

    /// Whether a key can be a shortcut at all, because it does not type text.
    pub(crate) fn is_possible(press: &KeyPress) -> bool {
        let command = Modifiers::ALT | Modifiers::CONTROL | Modifiers::META;
        !matches!(press.key, Key::Character(_)) || press.modifiers.intersects(command)
    }

    /// The names of the keys with a plus between them.
    #[cfg(all(feature = "window", target_os = "macos"))]
    pub(crate) fn code(&self) -> String {
        let names = [
            (Modifiers::CONTROL, "Ctrl"),
            (Modifiers::META, "Cmd"),
            (Modifiers::ALT, "Alt"),
            (Modifiers::SHIFT, "Shift"),
        ];
        let names = names
            .into_iter()
            .filter(|(modifier, _)| self.modifiers.contains(*modifier));
        let mut code: String = names.map(|(_, name)| format!("{name}+")).collect();
        code.push_str(&self.key.to_string());
        code
    }
}

/// How menus on this system write the keys.
impl std::fmt::Display for Shortcut {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names = if cfg!(target_os = "macos") {
            ["\u{2303}", "\u{2325}", "\u{21e7}", "\u{2318}"]
        } else {
            ["Ctrl+", "Alt+", "Shift+", "Super+"]
        };
        let modifiers = [
            Modifiers::CONTROL,
            Modifiers::ALT,
            Modifiers::SHIFT,
            Modifiers::META,
        ];
        for (modifier, name) in modifiers.into_iter().zip(names) {
            if self.modifiers.contains(modifier) {
                formatter.write_str(name)?;
            }
        }
        match &self.key {
            Key::Character(key) => formatter.write_str(&key.to_uppercase()),
            Key::Named(NamedKey::ArrowUp) => formatter.write_str("Up"),
            Key::Named(NamedKey::ArrowDown) => formatter.write_str("Down"),
            Key::Named(NamedKey::ArrowLeft) => formatter.write_str("Left"),
            Key::Named(NamedKey::ArrowRight) => formatter.write_str("Right"),
            Key::Named(key) => write!(formatter, "{key}"),
        }
    }
}
