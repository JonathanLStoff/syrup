use syrup_audio_processors_headless::ParamKind;
use syrup_gui_basics::graphics::TextAlign;
use syrup_gui_basics::{Align, ComboBox, Item, Label, Panel, Slider, Toggle};

use crate::EditorLink;

impl EditorLink {
    /// A control for a parameter with its name: a knob, a switch or a menu, whichever suits it.
    ///
    /// Use [`EditorLink::value`] to choose the widget yourself.
    pub fn control(&self, id: &str) -> Panel {
        let panel = Panel::column().gap(4.0).align(Align::Center);
        let Some(value) = self.value(id) else {
            return panel.with(Label::new(format!("No parameter {id}")), Item::new());
        };
        let spec = self.params().spec(value.index());
        let name = Label::new(&spec.name).align(TextAlign::Center).weak();
        match spec.kind {
            ParamKind::Bool => panel.with(Toggle::new(&spec.name, value), Item::new()),
            ParamKind::Choice(_) => panel
                .with(name, Item::new())
                .with(ComboBox::new(value), Item::new()),
            _ => panel
                .with(name, Item::new())
                .with(Slider::knob(value), Item::new()),
        }
    }
}
