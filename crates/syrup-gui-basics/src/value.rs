use syrup_graphics::geometry::Point;

/// The number behind a slider, a knob, a toggle or a combo box. Positions go from 0 to 1.
pub trait Value: 'static {
    fn position(&self) -> f64;

    fn set_position(&mut self, position: f64);

    /// Where a double click goes.
    fn default_position(&self) -> f64;

    fn text(&self, position: f64) -> String;

    /// Reads what the user typed.
    fn parse(&self, text: &str) -> Option<f64>;

    /// What it is called, for screen readers.
    fn name(&self) -> String {
        String::new()
    }

    /// How many steps there are from one end to the other. `None` if the value moves smoothly.
    fn steps(&self) -> Option<u32> {
        None
    }

    /// Where the colored part of a slider starts.
    fn origin(&self) -> f64 {
        0.0
    }

    /// Runs before the first change of a gesture.
    fn begin(&mut self) {}

    /// Runs after the last change of a gesture.
    fn end(&mut self) {}

    /// Runs after a right click, with a point of the window. Returns whether it shows a menu.
    fn show_menu(&mut self, at: Point) -> bool {
        let _ = at;
        false
    }
}

/// A [`Value`] that belongs to the interface alone. Parameters of a plugin have their own.
#[derive(Clone, Debug, PartialEq)]
pub struct Number {
    pub value: f64,
    min: f64,
    max: f64,
    default: f64,
    step: Option<f64>,
    decimals: usize,
    unit: String,
    name: String,
}

impl Number {
    pub fn new(min: f64, max: f64, default: f64) -> Self {
        let max = if max > min { max } else { min + 1.0 };
        let default = default.clamp(min, max);
        Self {
            value: default,
            min,
            max,
            default,
            step: None,
            decimals: 2,
            unit: String::new(),
            name: String::new(),
        }
    }

    /// Allows only values with this distance between them.
    pub fn step(mut self, step: f64) -> Self {
        self.step = (step > 0.0).then_some(step);
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }

    /// Text after the number, such as ` dB`.
    pub fn unit(mut self, unit: &str) -> Self {
        self.unit = unit.to_owned();
        self
    }

    /// What screen readers call it.
    pub fn named(mut self, name: &str) -> Self {
        self.name = name.to_owned();
        self
    }

    fn to_position(&self, value: f64) -> f64 {
        ((value - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
    }

    fn at(&self, position: f64) -> f64 {
        let value = self.min + position.clamp(0.0, 1.0) * (self.max - self.min);
        let round =
            |step: f64| (self.min + ((value - self.min) / step).round() * step).min(self.max);
        self.step.map_or(value, round)
    }
}

impl Value for Number {
    fn name(&self) -> String {
        self.name.clone()
    }

    fn position(&self) -> f64 {
        self.to_position(self.value)
    }

    fn set_position(&mut self, position: f64) {
        self.value = self.at(position);
    }

    fn default_position(&self) -> f64 {
        self.to_position(self.default)
    }

    fn text(&self, position: f64) -> String {
        format!("{:.*}{}", self.decimals, self.at(position), self.unit)
    }

    fn parse(&self, text: &str) -> Option<f64> {
        let text = text.trim();
        let text = text.strip_suffix(self.unit.trim()).unwrap_or(text).trim();
        let value: f64 = text.replace(',', ".").parse().ok()?;
        value.is_finite().then(|| self.to_position(value))
    }

    fn steps(&self) -> Option<u32> {
        self.step
            .map(|step| ((self.max - self.min) / step).round() as u32)
    }

    fn origin(&self) -> f64 {
        if self.min == -self.max { 0.5 } else { 0.0 }
    }
}

/// One of several names, for a [`ComboBox`](crate::ComboBox).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub chosen: usize,
    names: Vec<String>,
    default: usize,
    name: String,
}

impl Choice {
    pub fn new<T: Into<String>>(names: impl IntoIterator<Item = T>, chosen: usize) -> Self {
        let names: Vec<_> = names.into_iter().map(Into::into).collect();
        let chosen = chosen.min(names.len().saturating_sub(1));
        Self {
            chosen,
            names,
            default: chosen,
            name: String::new(),
        }
    }

    /// What screen readers call it.
    pub fn named(mut self, name: &str) -> Self {
        self.name = name.to_owned();
        self
    }

    fn last(&self) -> usize {
        self.names.len().saturating_sub(1)
    }

    fn at(&self, position: f64) -> usize {
        (position.clamp(0.0, 1.0) * self.last() as f64).round() as usize
    }

    fn position_of(&self, index: usize) -> f64 {
        index as f64 / self.last().max(1) as f64
    }
}

impl Value for Choice {
    fn name(&self) -> String {
        self.name.clone()
    }

    fn position(&self) -> f64 {
        self.position_of(self.chosen)
    }

    fn set_position(&mut self, position: f64) {
        self.chosen = self.at(position);
    }

    fn default_position(&self) -> f64 {
        self.position_of(self.default)
    }

    fn text(&self, position: f64) -> String {
        self.names
            .get(self.at(position))
            .cloned()
            .unwrap_or_default()
    }

    fn parse(&self, text: &str) -> Option<f64> {
        let text = text.trim();
        let index = self
            .names
            .iter()
            .position(|name| name.eq_ignore_ascii_case(text))?;
        Some(self.position_of(index))
    }

    fn steps(&self) -> Option<u32> {
        u32::try_from(self.last()).ok()
    }
}
