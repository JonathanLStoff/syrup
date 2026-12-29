use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use syrup_graphics::Fonts;
use syrup_graphics::geometry::{Point, Rect, Size};

use crate::{Component, Context, Description, Event, Paint, Pointer, PointerButton, Role, Theme};

const BLACK_HEIGHT: f64 = 0.62;
const BLACK_WIDTH: f64 = 0.6;
/// The note of a finger that left the keyboard and still touches the screen.
const OUTSIDE: u8 = u8::MAX;

/// What a key does. Notes count from 0 to 127, and 60 is the middle C.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum KeyEvent {
    /// `velocity` goes from 0 to 1. It is higher closer to the front of the key.
    Down {
        note: u8,
        velocity: f32,
    },
    Up {
        note: u8,
    },
    /// How a finger moves on a held key, for expressive instruments.
    Move {
        note: u8,
        /// To the right in half tones.
        bend: f32,
        /// From 0 at the back to 1 at the front.
        slide: f32,
        /// From 0 to 1.
        pressure: f32,
    },
}

#[derive(Clone, Copy, Debug)]
struct Finger {
    note: u8,
    start: Point,
}

type Play = dyn FnMut(KeyEvent, &mut Context<'_>);
type Playing = dyn FnMut(u8) -> bool;

/// A piano keyboard. Each finger plays its own key.
pub struct Keyboard {
    notes: RangeInclusive<u8>,
    fingers: BTreeMap<u64, Finger>,
    is_expressive: bool,
    play: Box<Play>,
    playing: Option<Box<Playing>>,
    shown: u128,
}

impl std::fmt::Debug for Keyboard {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Keyboard")
            .field("notes", &self.notes)
            .field("fingers", &self.fingers)
            .finish_non_exhaustive()
    }
}

fn is_black(note: u8) -> bool {
    matches!(note % 12, 1 | 3 | 6 | 8 | 10)
}

impl Keyboard {
    pub fn new(
        notes: RangeInclusive<u8>,
        play: impl FnMut(KeyEvent, &mut Context<'_>) + 'static,
    ) -> Self {
        let (mut low, mut high) = (*notes.start().min(&127), *notes.end().min(&127));
        if high <= low {
            (low, high) = (low.min(115), low.min(115) + 12);
        }
        low -= u8::from(is_black(low));
        high += u8::from(is_black(high));
        Self {
            notes: low..=high,
            fingers: BTreeMap::new(),
            is_expressive: false,
            play: Box::new(play),
            playing: None,
            shown: 0,
        }
    }

    /// A finger bends its note when it moves, instead of sliding to the next key.
    pub fn expressive(mut self) -> Self {
        self.is_expressive = true;
        self
    }

    /// Also marks the keys that something else plays.
    pub fn show_playing(mut self, playing: impl FnMut(u8) -> bool + 'static) -> Self {
        self.playing = Some(Box::new(playing));
        self
    }

    fn white_width(&self, size: Size) -> f64 {
        let white = self.notes.clone().filter(|note| !is_black(*note)).count();
        size.width / white as f64
    }

    fn area(&self, note: u8, size: Size) -> Rect {
        let width = self.white_width(size);
        let before = (*self.notes.start()..note).filter(|note| !is_black(*note));
        let left = before.count() as f64 * width;
        if is_black(note) {
            let half = width * BLACK_WIDTH / 2.0;
            Rect::new(left - half, 0.0, left + half, size.height * BLACK_HEIGHT)
        } else {
            Rect::new(left, 0.0, left + width, size.height)
        }
    }

    fn note_at(&self, point: Point, size: Size) -> Option<u8> {
        let hits = |note: &u8| self.area(*note, size).contains(point);
        let mut black = self.notes.clone().filter(|note| is_black(*note));
        let black = black.find(hits);
        black.or_else(|| {
            self.notes
                .clone()
                .find(|note| !is_black(*note) && hits(note))
        })
    }

    fn is_held(&self, note: u8) -> bool {
        self.fingers.values().any(|finger| finger.note == note)
    }

    fn press(&mut self, id: u64, note: u8, at: Point, context: &mut Context<'_>) {
        let was_held = self.is_held(note);
        self.fingers.insert(id, Finger { note, start: at });
        if !was_held {
            let area = self.area(note, context.size());
            let velocity = (0.3 + 0.7 * at.y / area.height().max(1.0)).clamp(0.05, 1.0) as f32;
            (self.play)(KeyEvent::Down { note, velocity }, context);
        }
        context.repaint();
    }

    fn lift(&mut self, id: u64, context: &mut Context<'_>) {
        if let Some(finger) = self.fingers.remove(&id) {
            if finger.note != OUTSIDE && !self.is_held(finger.note) {
                (self.play)(KeyEvent::Up { note: finger.note }, context);
            }
            context.repaint();
        }
    }

    fn lift_all(&mut self, context: &mut Context<'_>) {
        for id in self.fingers.keys().copied().collect::<Vec<_>>() {
            self.lift(id, context);
        }
    }

    fn slide(&mut self, pointer: &Pointer, context: &mut Context<'_>) {
        let size = context.size();
        let Some(finger) = self.fingers.get(&pointer.id).copied() else {
            return;
        };
        if self.is_expressive {
            let half_tone = self.white_width(size) * 7.0 / 12.0;
            let height = self.area(finger.note, size).height();
            let event = KeyEvent::Move {
                note: finger.note,
                bend: ((pointer.position.x - finger.start.x) / half_tone) as f32,
                slide: (pointer.position.y / height).clamp(0.0, 1.0) as f32,
                pressure: pointer.pressure,
            };
            (self.play)(event, context);
            return;
        }
        let place = Point::new(pointer.position.x, pointer.position.y.max(0.0));
        let note = self.note_at(place, size);
        if note != Some(finger.note) {
            self.lift(pointer.id, context);
            if let Some(note) = note {
                self.press(pointer.id, note, place, context);
            } else {
                let away = Finger {
                    note: OUTSIDE,
                    start: place,
                };
                self.fingers.insert(pointer.id, away);
            }
        }
    }

    /// The keys that are down, as bits.
    fn down(&mut self) -> u128 {
        let mut down = 0;
        for note in self.notes.clone() {
            let is_playing = self.playing.as_mut().is_some_and(|playing| playing(note));
            if is_playing || self.is_held(note) {
                down |= 1 << note;
            }
        }
        down
    }
}

impl Component for Keyboard {
    fn attached(&mut self, context: &mut Context<'_>) {
        context.set_animated(self.playing.is_some());
    }

    fn paint(&mut self, paint: &mut Paint<'_>) {
        self.shown = self.down();
        let theme = paint.theme;
        for is_black_row in [false, true] {
            for note in self.notes.clone() {
                if is_black(note) != is_black_row {
                    continue;
                }
                let area = self.area(note, paint.size);
                theme
                    .look
                    .piano_key(paint, area, note, self.shown & (1 << note) != 0);
            }
        }
    }

    fn measure(&self, _fonts: &mut Fonts, _theme: &Theme, width: Option<f64>) -> Size {
        let white = self.notes.clone().filter(|note| !is_black(*note)).count();
        Size::new(width.unwrap_or(white as f64 * 20.0), 80.0)
    }

    fn describe(&self, _size: Size, _theme: &Theme) -> Option<Description> {
        Some(Description::new(Role::Image, "Keyboard"))
    }

    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        match event {
            Event::Frame(_) => {
                if self.down() != self.shown {
                    context.repaint();
                }
                true
            }
            Event::Down(pointer) if pointer.button == PointerButton::Left => {
                if let Some(note) = self.note_at(pointer.position, context.size()) {
                    self.press(pointer.id, note, pointer.position, context);
                }
                true
            }
            Event::Drag(pointer) => {
                self.slide(pointer, context);
                true
            }
            Event::Up(pointer) => {
                self.lift(pointer.id, context);
                true
            }
            Event::Cancel => {
                self.lift_all(context);
                true
            }
            _ => false,
        }
    }
}
