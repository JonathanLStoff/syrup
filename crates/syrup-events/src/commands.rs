use std::collections::BTreeMap;

/// A key with its modifiers, such as Ctrl+Shift+S.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Shortcut {
    /// The key's name in upper case, such as `S` or `F5`.
    pub key: String,
    /// Ctrl on Windows and Linux, and Command on Apple systems.
    pub command: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Shortcut {
    /// Reads text such as `cmd+shift+s`. Returns `None` for an unknown modifier or no key.
    pub fn parse(text: &str) -> Option<Self> {
        let mut shortcut = Self {
            key: String::new(),
            command: false,
            shift: false,
            alt: false,
        };
        let mut parts = text.split('+').map(str::trim).peekable();
        while let Some(part) = parts.next() {
            if parts.peek().is_none() {
                shortcut.key = part.to_uppercase();
                break;
            }
            match part.to_ascii_lowercase().as_str() {
                "cmd" | "ctrl" | "command" | "control" => shortcut.command = true,
                "shift" => shortcut.shift = true,
                "alt" | "option" => shortcut.alt = true,
                _ => return None,
            }
        }
        (!shortcut.key.is_empty()).then_some(shortcut)
    }
}

/// What menus, buttons and shortcut editors show for a command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandInfo {
    /// Identifies the command in saved shortcuts. It must never change after release.
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub shortcuts: Vec<Shortcut>,
    pub enabled: bool,
    pub ticked: bool,
}

impl CommandInfo {
    pub fn new(id: &str, name: &str, category: &str) -> Self {
        Self {
            id: id.to_owned(),
            name: name.to_owned(),
            description: String::new(),
            category: category.to_owned(),
            shortcuts: Vec::new(),
            enabled: true,
            ticked: false,
        }
    }

    pub fn shortcut(mut self, shortcut: Shortcut) -> Self {
        self.shortcuts.push(shortcut);
        self
    }
}

/// A command and the code that carries it out.
pub struct Command {
    pub info: CommandInfo,
    run: Box<dyn FnMut()>,
}

impl std::fmt::Debug for Command {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Command")
            .field("info", &self.info)
            .finish_non_exhaustive()
    }
}

/// Every command of an application, so that menus, buttons and keys share one definition.
#[derive(Debug, Default)]
pub struct CommandRegistry {
    commands: BTreeMap<String, Command>,
}

impl CommandRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a command, replacing one with the same id.
    pub fn register(&mut self, info: CommandInfo, run: impl FnMut() + 'static) {
        let command = Command {
            run: Box::new(run),
            info,
        };
        self.commands.insert(command.info.id.clone(), command);
    }

    pub fn commands(&self) -> impl Iterator<Item = &CommandInfo> {
        self.commands.values().map(|command| &command.info)
    }

    /// Lets the caller change what a command shows, such as whether it is enabled.
    pub fn info_mut(&mut self, id: &str) -> Option<&mut CommandInfo> {
        self.commands.get_mut(id).map(|command| &mut command.info)
    }

    pub fn find_shortcut(&self, shortcut: &Shortcut) -> Option<&CommandInfo> {
        self.commands()
            .find(|info| info.shortcuts.contains(shortcut))
    }

    /// Carries out a command. Returns `false` if it does not exist or is disabled.
    pub fn invoke(&mut self, id: &str) -> bool {
        match self.commands.get_mut(id) {
            Some(command) if command.info.enabled => {
                (command.run)();
                true
            }
            _ => false,
        }
    }
}
