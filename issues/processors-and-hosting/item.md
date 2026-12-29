---
created: 2026-12-23
updated: 2026-12-23
type: epic
status: open
priority: high
labels: [host, rt-safety]
---

# Headless Audio Processor Graph & Multi-Format Plugin Hosting

## Goal

Implement the strict headless processing and plugin-hosting core (`syrup-audio-processors-headless`) alongside UI-coupled editors and parameter attachments (`syrup-audio-processors`), extending `atome`'s hosting layer across all target formats.

## Scope

- **`syrup-audio-processors-headless` (ZERO GUI deps)**:
  - `AudioProcessor` trait (prepare, release, process_block, bus layouts, latency, tail, state save/restore, presets, bypass, MIDI/MPE/UMP).
  - `AudioProcessorParameter` hierarchy (float, int, choice, bool, automation, smoothing) & APVTS-style reactive parameter store tied to `ValueTree`.
  - Lock-free `AudioProcessorGraph` (arbitrary audio + MIDI node routing, latency compensation, cycle detection, real-time graph swap).
  - `AudioPluginInstance` & `AudioPluginFormatManager` hosting built on `atome`:
    - Tier 1 hosts: **VST3**, **CLAP**, **AU**, **AUv3**, **LV2**.
    - Tier 2 opt-in hosts: **ARA** (`host-ara`), **VST2** (`host-vst2` via external SDK path), **LADSPA** (`host-ladspa` with optional custom include path).
- **`syrup-audio-processors` (UI-coupled)**:
  - `AudioProcessorEditor`, `GenericAudioProcessorEditor` (auto-generated parameter UI).
  - Typed parameter attachments for both native widgets (`SliderParameterAttachment`, `ComboBoxParameterAttachment`, `ButtonParameterAttachment`) and hybrid WebViews (`WebSliderParameterAttachment`, `WebComboBoxParameterAttachment`, `WebToggleButtonParameterAttachment`).

## Architecture References

- [ADR-0002](../../docs/adr/0002-modular-crates-platforms-and-formats.md)
- [docs/plugin-formats.md](../../docs/plugin-formats.md)

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `audio-processor-trait`: Define the AudioProcessor trait
- `parameters-state`: Build parameters and the parameter store
- `processor-graph`: Build the lock-free AudioProcessorGraph
- `plugin-format-manager`: Host VST3, AU and AUv3 through atome
- `host-clap-lv2`: Add CLAP and LV2 hosting to atome
- `host-legacy-formats`: Add opt-in VST2 and LADSPA hosting
- `host-ara`: Host ARA plugins
- `plugin-scanning`: Scan plugins without crashing the host
- `processor-editors`: Add plugin editors and native parameter attachments
