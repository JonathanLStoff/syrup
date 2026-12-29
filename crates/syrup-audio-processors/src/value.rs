use syrup_audio_processors_headless::ParamEdit;
use syrup_gui_basics::Value;
use syrup_gui_basics::graphics::geometry::Point;

use crate::EditorLink;

/// A parameter as the [`Value`] of a slider, a toggle or a combo box.
///
/// The host records each gesture, and a right click opens the host's own menu.
#[derive(Clone, Debug)]
pub struct ParamValue {
    link: EditorLink,
    index: usize,
}

impl EditorLink {
    /// Connects a widget to a parameter. `None` if no parameter has this id.
    pub fn value(&self, id: &str) -> Option<ParamValue> {
        let index = self.params().index_of(id)?;
        Some(ParamValue {
            link: self.clone(),
            index,
        })
    }
}

impl ParamValue {
    pub fn index(&self) -> usize {
        self.index
    }

    pub fn name(&self) -> &str {
        &self.link.params().spec(self.index).name
    }
}

impl Value for ParamValue {
    fn position(&self) -> f64 {
        let params = self.link.params();
        params
            .spec(self.index)
            .to_normalized(params.get(self.index))
    }

    fn set_position(&mut self, position: f64) {
        let value = self
            .link
            .params()
            .spec(self.index)
            .from_normalized(position);
        let index = self.index;
        self.link.edit(ParamEdit::Change { index, value });
    }

    fn default_position(&self) -> f64 {
        let spec = self.link.params().spec(self.index);
        spec.to_normalized(spec.default)
    }

    fn text(&self, position: f64) -> String {
        let spec = self.link.params().spec(self.index);
        spec.to_text(spec.from_normalized(position))
    }

    fn parse(&self, text: &str) -> Option<f64> {
        let spec = self.link.params().spec(self.index);
        spec.from_text(text).map(|value| spec.to_normalized(value))
    }

    fn name(&self) -> String {
        self.link.params().spec(self.index).name.clone()
    }

    fn steps(&self) -> Option<u32> {
        let spec = self.link.params().spec(self.index);
        let (min, max) = spec.range();
        spec.is_stepped().then(|| (max - min).round() as u32)
    }

    fn origin(&self) -> f64 {
        let spec = self.link.params().spec(self.index);
        let (min, max) = spec.range();
        if min == -max {
            spec.to_normalized(0.0)
        } else {
            0.0
        }
    }

    fn begin(&mut self) {
        self.link.edit(ParamEdit::Begin { index: self.index });
    }

    fn end(&mut self) {
        self.link.edit(ParamEdit::End { index: self.index });
    }

    fn show_menu(&mut self, at: Point) -> bool {
        let (x, y) = (at.x.max(0.0) as u32, at.y.max(0.0) as u32);
        self.link.show_menu(Some(self.index), x, y);
        true
    }
}
