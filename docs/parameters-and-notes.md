# Parameters, Automation and Notes

How a SYRUP plugin declares its controls, follows automation and plays single notes.

## Declare parameters

```rust
use syrup::processors::{Param, ParamChoice, Params};

#[derive(Clone, Copy, PartialEq, ParamChoice)]
enum Shape {
    Sine,
    #[name = "Saw up"]
    SawUp,
}

#[derive(Params)]
struct Controls {
    #[param(id = "gain", range = -60.0..=12.0, default = 0.0, unit = "dB")]
    gain: Param<f32>,
    #[param(id = "shape", default = Shape::Sine)]
    shape: Param<Shape>,
    #[param(id = "bypass", default = false, bypass)]
    bypass: Param<bool>,
}
```

- `Controls::specs()` is the list for `Plugin::params`. `Controls::attach(params)` gives the
  processor its copy.
- An id is part of every saved session. Never change one after a release.
- `#[nested(id_prefix = "low.", group = "Low band")]` reuses a struct of parameters.
- More options: `name`, `group`, `decimals`, `centre`, `modulation`, `ui_only` and
  `not_automatable`.
- `restarts` is for settings that change the latency or need memory, such as oversampling. Read
  such a parameter in `prepare` only. After a change, SYRUP has the plugin prepared again, and the
  host learns the new latency.

`ParamSpec` builds the same list by hand.

## Follow automation

SYRUP splits a block wherever a value jumps, so `get()` is right for the whole block that the
processor sees. VST3 hosts also send lines from one value to another. Pick one way to follow them:

| Way | When |
| --- | --- |
| `param.values()` | You need the exact value at each frame |
| `param.smoothed(milliseconds)` | You want jumps from the mouse to be soft too |
| `PluginDescriptor::control_interval` | Your code reads its parameters once for each block, such as filter coefficients |

All three give the same sound at every block size of the host.

## Double precision

Return `Some(self)` from `AudioProcessor::double` and implement `DoubleProcessor`. Hosts that mix in
64 bits then pass such blocks directly. Without it SYRUP converts.

## Single notes

Set `PluginDescriptor::voices` to the number of notes that can sound at once. Hosts then offer to
change each note.

| From the host | In the plugin |
| --- | --- |
| CLAP and VST3 note expressions (tuning, volume, pan, vibrato, expression, brightness) | MIDI 2.0 per-note controllers in `ProcessBlock::midi_in`. See `NoteController` |
| CLAP polyphonic modulation | `ProcessBlock::modulations`, for parameters with `Modulation::EachNote` |
| CLAP modulation of all notes | Included in `ParamHandle::get`, for `Modulation::Whole` and `EachNote` |
| System exclusive messages | Packets in `midi_in`. `SysexCollector` joins them, and `Ump::sysex` makes them |

Modulation never changes the value that the interface shows or a session saves.

`syrup::dsp::synth::Synth::play` handles all of this:

```rust
self.synth.play(block.audio, block.midi_in, block.modulations, block.ended_notes);
```

Implement `Voice::modulate`, and read the parameter with `handle.get_with(amount)`. The synth reports
each note that has ended, so that the host stops modulating it. A synth of your own must put a
note-off in `block.ended_notes` for this.

## More threads

`block.parallel(tasks, &work)` runs `work` on the threads of a CLAP host that offers them, and in
order on the audio thread everywhere else.

## The host's menu

The web controls open the host's own menu on a right click, with entries such as automation and MIDI
learn. In your own controls call `syrup.menu(id, event.clientX, event.clientY)`, or
`EditorHost::show_menu` in Rust. CLAP and VST3 hosts have such menus.

## Undo for parameters

`ParamTree` keeps a `Tree` and the parameters of an open editor the same. Listeners and
`UndoManager` then work for parameters as for all other state. Call `refresh` from the timer of the
editor to bring in changes from the host.
