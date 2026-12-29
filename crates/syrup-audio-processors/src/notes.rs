use syrup_audio_basics::midi::{NoteController, Ump};
use syrup_gui_basics::KeyEvent;

use crate::EditorLink;

/// The usual range of a bend that belongs to one note.
const BEND_RANGE: f32 = 48.0;
const FULL: f32 = 4_294_967_040.0;
const MIDDLE: u32 = 1 << 31;

fn full(value: f32) -> u32 {
    (value.clamp(0.0, 1.0) * FULL) as u32
}

impl EditorLink {
    /// Plays what the user does on a [`Keyboard`](syrup_gui_basics::Keyboard). The processor gets
    /// the notes at the start of the next block.
    pub fn play(&self, event: KeyEvent) {
        let play = |packet| {
            if !self.params().play_note(packet) {
                tracing::debug!("too many notes wait, so one was lost");
            }
        };
        match event {
            KeyEvent::Down { note, velocity } => {
                play(Ump::per_note_pitch_bend(0, 0, note, MIDDLE));
                let velocity = (velocity.clamp(0.0, 1.0) * f32::from(u16::MAX)) as u16;
                play(Ump::note_on(0, 0, note, velocity));
            }
            KeyEvent::Up { note } => play(Ump::note_off(0, 0, note, 0)),
            KeyEvent::Move {
                note,
                bend,
                slide,
                pressure,
            } => {
                let bend = f64::from((bend / BEND_RANGE).clamp(-1.0, 1.0));
                let bend = f64::from(MIDDLE) + bend * f64::from(MIDDLE - 1);
                play(Ump::per_note_pitch_bend(0, 0, note, bend as u32));
                play(Ump::poly_pressure(0, 0, note, full(pressure)));
                let timbre = NoteController::Brightness;
                play(Ump::per_note_controller(0, 0, note, timbre, full(slide)));
            }
            _ => {}
        }
    }
}
