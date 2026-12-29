---
created: 2026-12-23
updated: 2026-12-28
type: story
status: open
priority: normal
epic: example-plugins-showcase
labels: [dsp, vst3, clap, au, gui]
---

# Build Stereo Chorus & Flanger example plugin

## Goal

Create a real-time **Stereo Chorus & Flanger** example plugin (`examples/plugins/chorus-flanger`) — Modulation Example 1 of 2 — compiling to CLAP, VST3, AU, AUv3, LV2, and Standalone with a Tauri v2 / `wry` + `@syrup/ui` hybrid WebView interface.

## Scope

- **DSP**: Multi-voice modulated delay engine supporting 2/4/6-voice stereo chorus and through-zero/classic flanger modes, LFO rate (Hz or tempo-synced), depth, stereo phase spread, positive/negative feedback, high-pass dry protection, and mix.
- **UI (`@syrup/ui` WebView)**: Mode switch, `<syrup-knob>` bank, live LFO phase visualizer, `<syrup-scope>` stereo output display, and factory presets.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `example-chorus-flanger-dsp`: Build the Stereo Chorus & Flanger audio engine
- `example-chorus-flanger-ui`: Build the Stereo Chorus & Flanger interface and bundles
