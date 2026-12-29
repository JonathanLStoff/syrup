use std::collections::BTreeMap;
use std::ffi::c_void;
use std::fmt::Write as _;

use syrup_audio_processors_headless::{AaxIds, ParamStore, Plugin};

use super::Registration;
use super::effect::{Write, param_text_id, shorten};
use crate::render::contain;

const BYPASS: &str = "MasterBypassID";

/// Control surfaces that list parameters, with how many fit on a page.
const LISTS: [(&str, usize); 6] = [
    ("PcTL", 16),
    ("MkTL", 8),
    ("HgTL", 8),
    ("FrTL", 24),
    ("BkCS", 12),
    ("BkSF", 16),
];

/// EUCON surfaces, with the rows, the columns and the most pages they take.
const GRIDS: [(&str, usize, usize, usize); 4] = [
    ("Av81", 8, 1, usize::MAX),
    ("Av18", 1, 8, usize::MAX),
    ("Av48", 4, 8, 2),
    ("Av46", 4, 6, usize::MAX),
];

struct Control {
    id: String,
    name: String,
    is_stepped: bool,
    is_bypass: bool,
}

/// How a plugin's parameters are spread over the knobs of control surfaces.
#[derive(Debug)]
pub(super) struct Pages {
    codes: Vec<[u8; 4]>,
    name: String,
    layout: String,
    names: Vec<(String, String)>,
}

fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn list(kind: &str, size: usize, controls: &[&Control]) -> String {
    let mut text = format!("      <PageTable type='{kind}' pgsz='{size}'>\n");
    for (index, page) in controls.chunks(size).enumerate() {
        let _ = writeln!(text, "        <Page num='{}'>", index + 1);
        let ids = page.iter().map(|control| xml(&control.id));
        for id in ids.chain(std::iter::repeat_n(" ".to_owned(), size - page.len())) {
            let _ = writeln!(text, "          <ID>{id}</ID>");
        }
        text.push_str("        </Page>\n");
    }
    text.push_str("      </PageTable>\n");
    text
}

/// Fills the row nearest to the user first, from the left. A switch also gets the button beside
/// its knob.
fn grid(kind: &str, rows: usize, columns: usize, most: usize, controls: &[&Control]) -> String {
    let size = rows * columns;
    let mut text = format!("      <PageTable type='{kind}' pgsz='{}'>\n", size * 3);
    for (index, page) in controls.chunks(size).take(most).enumerate() {
        let _ = writeln!(text, "        <Page num='{}'>", index + 1);
        for column in 0..columns {
            for row in 0..rows {
                let control = page.get((rows - 1 - row) * columns + column);
                let id = control.map(|control| xml(&control.id)).unwrap_or_default();
                let is_stepped = control.is_some_and(|control| control.is_stepped);
                let button = if is_stepped { id.as_str() } else { "" };
                let _ = writeln!(
                    text,
                    "          <Cell row='{}' col='{}' knobID=\"{id}\" inOutButtonID=\"{button}\" \
                     selectButtonID=\"\"/>",
                    row + 1,
                    column + 1,
                );
            }
        }
        text.push_str("        </Page>\n");
    }
    text.push_str("      </PageTable>\n");
    text
}

pub(super) fn pages<P: Plugin>(ids: AaxIds) -> Option<Pages> {
    let params = ParamStore::new(P::params()).ok()?;
    let controls: Vec<Control> = (0..params.len())
        .filter(|index| params.spec(*index).automatable)
        .map(|index| {
            let spec = params.spec(index);
            Control {
                id: if spec.bypass {
                    BYPASS.to_owned()
                } else {
                    param_text_id(&params, index)
                },
                name: spec.name.clone(),
                is_stepped: spec.is_stepped(),
                is_bypass: spec.bypass,
            }
        })
        .collect();
    let all: Vec<&Control> = controls.iter().collect();
    let knobs: Vec<&Control> = controls
        .iter()
        .filter(|control| !control.is_bypass)
        .collect();
    let mut layout = list("PgTL", 1, &all);
    if !knobs.is_empty() {
        for (kind, size) in LISTS {
            layout.push_str(&list(kind, size, &knobs));
        }
        for (kind, rows, columns, most) in GRIDS {
            layout.push_str(&grid(kind, rows, columns, most, &knobs));
        }
    }
    let names = controls.iter().map(|control| {
        let mut names = format!("    <Ctrl ID='{}'>\n", xml(&control.id));
        for size in 3..=8 {
            let name = xml(&shorten(&control.name, size));
            let _ = writeln!(names, "      <name typ='PgTL' sz='{size}'>{name}</name>");
        }
        names.push_str("    </Ctrl>\n");
        (control.id.clone(), names)
    });
    Some(Pages {
        codes: std::iter::once((ids.native, ids.audiosuite))
            .chain(
                ids.other_layouts
                    .iter()
                    .map(|codes| (codes.native, codes.audiosuite)),
            )
            .flat_map(|(native, audiosuite)| [native, audiosuite])
            .flatten()
            .collect(),
        name: P::descriptor().name,
        layout,
        names: names.collect(),
    })
}

/// Writes the page tables of every plugin in a binary as the XML file that AAX hosts read.
fn document(effects: &[Registration]) -> Option<String> {
    let mut plugins = String::new();
    let mut layouts = String::new();
    let mut names = BTreeMap::new();
    for (index, effect) in effects.iter().enumerate() {
        let ids = (effect.ids)();
        let pages = (effect.pages)()?;
        let code = |code: &[u8; 4]| xml(&String::from_utf8_lossy(code));
        for plugin in &pages.codes {
            let _ = write!(
                plugins,
                "    <Plugin manID='{}' prodID='{}' plugID='{}'>\n      \
                 <Desc>{}</Desc>\n      <Layout>Layout {index}</Layout>\n    </Plugin>\n",
                code(&ids.manufacturer),
                code(&ids.product),
                code(plugin),
                xml(&pages.name),
            );
        }
        let _ = write!(
            layouts,
            "    <PTLayout name='Layout {index}'>\n{}    </PTLayout>\n",
            pages.layout
        );
        for (id, name) in pages.names {
            names.entry(id).or_insert(name);
        }
    }
    let names: String = names.into_values().collect();
    Some(format!(
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n\
         <PageTables vers='6.4.0.89'>\n  <PageTableLayouts>\n{plugins}{layouts}  \
         </PageTableLayouts>\n  <ControlNamesVariations>\n{names}  </ControlNamesVariations>\n\
         </PageTables>\n"
    ))
}

/// Passes the control surface layouts to `cargo syrup bundle`, which puts them into the bundle.
///
/// # Safety
///
/// `write` must accept `target` and any UTF-8 text.
pub unsafe fn page_tables(effects: &[Registration], target: *mut c_void, write: Write) {
    if let Some(text) = contain(None, || document(effects)) {
        // SAFETY: the text is valid for the call and the caller promises the rest.
        unsafe { write(target, text.as_ptr(), text.len()) };
    }
}
