//! The menus of an app where its system has them: at the top of the window on Windows, and at the
//! top of the screen on macOS.

use std::collections::HashMap;
use std::sync::Arc;

use baseview::WindowContext;
use muda::accelerator::Accelerator;
use muda::{CheckMenuItem, IsMenuItem, MenuEvent, MenuId, PredefinedMenuItem, Submenu};

#[cfg(windows)]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::Tree;
use crate::widgets::{Kind, MenuItem, Menus};

type Pick = Box<dyn FnOnce(&mut Tree)>;

pub(crate) struct AppMenu {
    /// It leaves the window when it is dropped.
    bar: muda::Menu,
    menus: Menus,
    lists: Vec<Submenu>,
    picks: HashMap<MenuId, Pick>,
    #[cfg(target_os = "macos")]
    quit: MenuId,
}

/// What the user chose.
pub(crate) enum Choice {
    Line(Pick),
    #[cfg(target_os = "macos")]
    Quit,
}

/// Windows only shows the keys, and [`crate::MenuBar`] reacts to them.
#[cfg(windows)]
fn with_keys(item: &MenuItem) -> (String, Option<Accelerator>) {
    let text = item.shortcut.as_ref().map_or_else(
        || item.text.clone(),
        |shortcut| format!("{}\t{shortcut}", item.text),
    );
    (text, None)
}

#[cfg(target_os = "macos")]
fn with_keys(item: &MenuItem) -> (String, Option<Accelerator>) {
    let keys = item.shortcut.as_ref().and_then(|shortcut| {
        let keys = shortcut.code().parse();
        keys.inspect_err(|error| tracing::warn!("a menu does not show its keys: {error}"))
            .ok()
    });
    (item.text.clone(), keys)
}

fn add(
    list: &Submenu,
    items: Vec<MenuItem>,
    picks: &mut HashMap<MenuId, Pick>,
) -> muda::Result<()> {
    for item in items {
        let (text, keys) = with_keys(&item);
        let line: Box<dyn IsMenuItem> = match item.kind {
            Kind::Separator => Box::new(PredefinedMenuItem::separator()),
            Kind::Heading => Box::new(muda::MenuItem::new(&item.text, false, None)),
            Kind::Submenu(items) => {
                let inner = Submenu::new(&item.text, item.is_enabled);
                add(&inner, items, picks)?;
                Box::new(inner)
            }
            Kind::Waiting(_) | Kind::Component(_) => continue,
            Kind::Line if item.is_chosen => {
                Box::new(CheckMenuItem::new(&text, item.is_enabled, true, keys))
            }
            Kind::Line => Box::new(muda::MenuItem::new(&text, item.is_enabled, keys)),
        };
        if let Some(pick) = item.pick {
            picks.insert(line.id().clone(), pick);
        }
        list.append(&*line)?;
    }
    Ok(())
}

impl AppMenu {
    /// Makes the menus. `chosen` gets each choice, from any thread.
    pub(crate) fn new(
        menus: Menus,
        #[cfg(target_os = "macos")] name: &str,
        chosen: impl Fn(MenuId) + Send + Sync + 'static,
    ) -> muda::Result<Self> {
        let bar = muda::Menu::new();
        #[cfg(target_os = "macos")]
        let quit = {
            let keys = "Cmd+Q".parse::<Accelerator>().ok();
            let quit = muda::MenuItem::new(format!("Quit {name}"), true, keys);
            let app = Submenu::with_items(
                name,
                true,
                &[
                    &PredefinedMenuItem::about(None, None),
                    &PredefinedMenuItem::separator(),
                    &PredefinedMenuItem::services(None),
                    &PredefinedMenuItem::separator(),
                    &PredefinedMenuItem::hide(None),
                    &PredefinedMenuItem::hide_others(None),
                    &PredefinedMenuItem::show_all(None),
                    &PredefinedMenuItem::separator(),
                    &quit,
                ],
            )?;
            bar.append(&app)?;
            quit.id().clone()
        };
        let lists: Vec<_> = menus
            .iter()
            .map(|(title, _)| Submenu::new(title, true))
            .collect();
        for list in &lists {
            bar.append(list)?;
        }
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| chosen(event.id))));
        Ok(Self {
            bar,
            menus,
            lists,
            picks: HashMap::new(),
            #[cfg(target_os = "macos")]
            quit,
        })
    }

    #[cfg(windows)]
    pub(crate) fn attach(&self, window: &WindowContext) -> muda::Result<()> {
        let window = window.window_handle().map(|window| window.as_raw());
        if let Ok(RawWindowHandle::Win32(window)) = window {
            let (window, theme) = (window.hwnd.get(), muda::MenuTheme::Auto);
            // SAFETY: the window is live, and it drops the menu before it goes away.
            unsafe { self.bar.init_for_hwnd_with_theme(window, theme) }?;
        }
        Ok(())
    }

    #[cfg(target_os = "macos")]
    #[expect(clippy::unnecessary_wraps, reason = "it can fail on Windows")]
    pub(crate) fn attach(&self, _window: &WindowContext) -> muda::Result<()> {
        self.bar.init_for_nsapp();
        Ok(())
    }

    /// Asks for all lines again.
    pub(crate) fn refresh(&mut self, tree: &mut Tree) -> muda::Result<()> {
        self.picks.clear();
        for ((_, build), list) in self.menus.iter().zip(&self.lists) {
            while list.remove_at(0).is_some() {}
            add(list, build(tree), &mut self.picks)?;
        }
        Ok(())
    }

    pub(crate) fn take(&mut self, id: &MenuId) -> Option<Choice> {
        #[cfg(target_os = "macos")]
        if *id == self.quit {
            return Some(Choice::Quit);
        }
        self.picks.remove(id).map(Choice::Line)
    }
}
