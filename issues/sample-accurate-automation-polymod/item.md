---
created: 2026-12-24
updated: 2026-12-28
type: story
status: open
priority: high
epic: processors-and-hosting
labels: [dsp, rt-safety, clap, vst3]
---

# Sample-accurate parameter automation, polyphonic modulation, and derive Params API

## Goal

Deliver first-class **sample-accurate parameter automation**, **per-voice polyphonic modulation**, and a clean declarative **`#[derive(Params)]`** Rust parameter API so DSP renders identically regardless of host buffer size (64 vs. 1024 samples).

## Scope

- **Sample-Accurate Automation**:
  - Per-sample / sub-block automation ramp & step events in `ProcessContext` (distinguishing instantaneous discrete switches/bypasses from smooth ramps).
  - Automatic sub-block splitting helper for processors that prefer fixed-parameter chunks alongside direct per-sample iterator APIs.
- **Polyphonic & Audio-Rate Modulation**:
  - Non-destructive per-voice modulation offsets wired cleanly to CLAP polyphonic modulation, MPE per-note expressions, and MIDI 2.0 per-note controllers.
- **Ergonomic Parameter Model**:
  - Declarative `#[derive(Params)]` proc-macro (by-value ownership on the processor), supporting `f32`, `f64` (double-precision parameters), `i32`, `bool`, and enum choices.
  - Non-owning parameter groups, non-published UI-only attachments, `HostProvidedContextMenu` integration, and custom deterministic VST3 / CLAP parameter & plugin UIDs.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `automation-subblocks`: Apply automation at exact sample positions
- `polyphonic-modulation`: Add per-voice polyphonic modulation
- `derive-params-macro`: Add the derive(Params) macro
