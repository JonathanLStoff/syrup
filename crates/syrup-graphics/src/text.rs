use std::ops::Range;
use std::sync::Arc;

use parley::fontique::Blob;
use parley::setting::Tag;
use parley::{
    Affinity, Alignment, AlignmentOptions, Cursor, FontContext, FontFamily, FontFeature,
    FontFeatures, FontStyle, FontVariation, FontVariations, FontWeight, FontWidth, Layout,
    LayoutContext, LineHeight, PositionedLayoutItem, Selection, StyleProperty,
};
use vello_common::kurbo::{Point, Rect, Size};

use crate::GraphicsError;

pub(crate) const DEFAULT_FONT: &[u8] = include_bytes!("../fonts/Inter.ttf");

/// Finds fonts and lays out text with them.
///
/// The Inter font comes with SYRUP, so that text looks the same on every computer. The fonts of
/// the computer fill in the characters that a font does not have.
pub struct Fonts {
    fonts: FontContext,
    layouts: LayoutContext<()>,
}

impl std::fmt::Debug for Fonts {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Fonts").finish_non_exhaustive()
    }
}

impl Default for Fonts {
    fn default() -> Self {
        Self::new()
    }
}

/// How text looks.
#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    /// Font names, separated by commas. The first one that exists is used.
    pub font: String,
    /// The height of the letters in points.
    pub size: f32,
    /// From 100 for thin to 900 for black. 400 is normal and 700 is bold.
    pub weight: f32,
    /// How wide the letters are, for fonts that offer it. 1 is normal.
    pub width: f32,
    pub slant: Slant,
    /// Extra space between letters in points.
    pub letter_spacing: f32,
    /// The distance between lines, as a multiple of what the font asks for.
    pub line_height: f32,
    pub align: TextAlign,
    /// Gives all digits the same width, so that a changing number does not move.
    pub has_even_digits: bool,
    /// Joins letters such as `fi` where the font has a shape for it.
    pub has_ligatures: bool,
    /// Other features of the font, such as `(*b"ss01", 1)`.
    pub features: Vec<([u8; 4], u16)>,
    /// Other axes of a variable font, such as `(*b"opsz", 32.0)`.
    pub axes: Vec<([u8; 4], f32)>,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            font: "Inter".to_owned(),
            size: 13.0,
            weight: 400.0,
            width: 1.0,
            slant: Slant::Upright,
            letter_spacing: 0.0,
            line_height: 1.0,
            align: TextAlign::Start,
            has_even_digits: false,
            has_ligatures: true,
            features: Vec::new(),
            axes: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Slant {
    #[default]
    Upright,
    Italic,
    /// Slanted by degrees.
    Degrees(f32),
}

/// Where lines of text begin or end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextAlign {
    /// The left for text that is read from the left, and the right for the others.
    #[default]
    Start,
    Center,
    End,
    Left,
    Right,
    Justify,
}

impl Fonts {
    pub fn new() -> Self {
        let mut fonts = Self {
            fonts: FontContext::new(),
            layouts: LayoutContext::new(),
        };
        fonts.register(Blob::new(Arc::new(DEFAULT_FONT)));
        fonts
    }

    /// Adds the fonts of a TTF, OTF or TTC file, and returns their names.
    pub fn add(&mut self, file: Vec<u8>) -> Result<Vec<String>, GraphicsError> {
        let names = self.register(Blob::new(Arc::new(file)));
        if names.is_empty() {
            return Err(GraphicsError::Font);
        }
        Ok(names)
    }

    fn register(&mut self, file: Blob<u8>) -> Vec<String> {
        let collection = &mut self.fonts.collection;
        let families = collection.register_fonts(file, None);
        let names = families
            .iter()
            .filter_map(|(id, _)| collection.family_name(*id).map(str::to_owned));
        names.collect()
    }

    /// The names of all fonts, in alphabetical order.
    pub fn names(&mut self) -> Vec<String> {
        let names = self.fonts.collection.family_names();
        let mut names: Vec<String> = names.map(str::to_owned).collect();
        names.sort_unstable();
        names.dedup();
        names
    }

    /// Lays out text, and breaks lines that are wider than `width`.
    pub fn text(&mut self, text: &str, style: &TextStyle, width: Option<f64>) -> Text {
        let names = format!("{}, Inter, system-ui, sans-serif", style.font);
        let names = names.trim_start_matches([',', ' ']);
        let mut features = vec![
            FontFeature::new(Tag::new(b"tnum"), style.has_even_digits.into()),
            FontFeature::new(Tag::new(b"liga"), style.has_ligatures.into()),
            FontFeature::new(Tag::new(b"clig"), style.has_ligatures.into()),
            FontFeature::new(Tag::new(b"calt"), style.has_ligatures.into()),
        ];
        let others = style.features.iter();
        features.extend(others.map(|(tag, value)| FontFeature::new(Tag::new(tag), *value)));
        let axes = style.axes.iter();
        let axes: Vec<_> = axes
            .map(|(tag, value)| FontVariation::new(Tag::new(tag), *value))
            .collect();
        let slant = match style.slant {
            Slant::Upright => FontStyle::Normal,
            Slant::Italic => FontStyle::Italic,
            Slant::Degrees(degrees) => FontStyle::Oblique(Some(degrees)),
        };

        let mut builder = self
            .layouts
            .ranged_builder(&mut self.fonts, text, 1.0, false);
        builder.push_default(StyleProperty::FontFamily(FontFamily::Source(names.into())));
        builder.push_default(StyleProperty::FontSize(style.size));
        builder.push_default(StyleProperty::FontWeight(FontWeight::new(style.weight)));
        builder.push_default(StyleProperty::FontWidth(FontWidth::from_ratio(style.width)));
        builder.push_default(StyleProperty::FontStyle(slant));
        builder.push_default(StyleProperty::LetterSpacing(style.letter_spacing));
        let line_height = LineHeight::MetricsRelative(style.line_height);
        builder.push_default(StyleProperty::LineHeight(line_height));
        builder.push_default(StyleProperty::FontFeatures(FontFeatures::from(
            &features[..],
        )));
        builder.push_default(StyleProperty::FontVariations(FontVariations::from(
            &axes[..],
        )));
        let mut layout = builder.build(text);
        let align = match style.align {
            TextAlign::Start => Alignment::Start,
            TextAlign::Center => Alignment::Center,
            TextAlign::End => Alignment::End,
            TextAlign::Left => Alignment::Left,
            TextAlign::Right => Alignment::Right,
            TextAlign::Justify => Alignment::Justify,
        };
        layout.set_alignment(align, AlignmentOptions::default());
        layout.break_all_lines(width.map(|width| width as f32));
        Text { layout }
    }
}

/// Text that is ready to draw. Positions in it are bytes of the original string.
#[derive(Clone)]
pub struct Text {
    layout: Layout<()>,
}

impl std::fmt::Debug for Text {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Text")
            .field("size", &self.size())
            .finish_non_exhaustive()
    }
}

impl Text {
    pub fn size(&self) -> Size {
        Size::new(self.layout.width().into(), self.layout.height().into())
    }

    pub fn line_count(&self) -> usize {
        self.layout.len()
    }

    /// How far below the top the letters of the first line stand.
    pub fn baseline(&self) -> f64 {
        self.layout.first_baseline().unwrap_or_default().into()
    }

    /// The caret that is closest to a point.
    pub fn caret_at(&self, point: Point) -> Caret {
        Caret(Cursor::from_point(
            &self.layout,
            point.x as f32,
            point.y as f32,
        ))
    }

    /// The caret before the letter at a position in the string.
    pub fn caret(&self, position: usize) -> Caret {
        let cursor = Cursor::from_byte_index(&self.layout, position, Affinity::Downstream);
        Caret(cursor)
    }

    /// Where a caret is drawn.
    pub fn caret_area(&self, caret: Caret, width: f64) -> Rect {
        rect(caret.0.geometry(&self.layout, width as f32))
    }

    /// The areas to highlight for a selected part of the string.
    pub fn selection(&self, range: Range<usize>) -> Vec<Rect> {
        let selection = Selection::new(self.caret(range.start).0, self.caret(range.end).0);
        let areas = selection.geometry(&self.layout);
        areas.into_iter().map(|(area, _)| rect(area)).collect()
    }

    /// Moves a caret as it is seen, also through text that is read from the right.
    pub fn step(&self, caret: Caret, step: Step) -> Caret {
        let layout = &self.layout;
        let line = Selection::from(caret.0);
        Caret(match step {
            Step::Left => caret.0.previous_visual(layout),
            Step::Right => caret.0.next_visual(layout),
            Step::WordLeft => caret.0.previous_visual_word(layout),
            Step::WordRight => caret.0.next_visual_word(layout),
            Step::Up => line.previous_line(layout, false).focus(),
            Step::Down => line.next_line(layout, false).focus(),
            Step::LineStart => line.line_start(layout, false).focus(),
            Step::LineEnd => line.line_end(layout, false).focus(),
        })
    }

    /// The word around a point, for a double click.
    pub fn word_at(&self, point: Point) -> Range<usize> {
        Selection::word_from_point(&self.layout, point.x as f32, point.y as f32).text_range()
    }

    pub(crate) fn runs(&self) -> impl Iterator<Item = parley::GlyphRun<'_, ()>> {
        let items = self.layout.lines().flat_map(|line| line.items());
        items.filter_map(|item| match item {
            PositionedLayoutItem::GlyphRun(run) => Some(run),
            PositionedLayoutItem::InlineBox(_) => None,
        })
    }
}

/// A place between two letters. Where text changes its direction, two carets can have the same
/// position in the string.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caret(Cursor);

impl Caret {
    /// The position in the string, in bytes.
    pub fn position(self) -> usize {
        self.0.index()
    }
}

/// One move of a caret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Left,
    Right,
    WordLeft,
    WordRight,
    Up,
    Down,
    LineStart,
    LineEnd,
}

fn rect(area: parley::BoundingBox) -> Rect {
    Rect::new(area.x0, area.y0, area.x1, area.y1)
}
