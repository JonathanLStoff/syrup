---
created: 2026-12-23
updated: 2026-12-23
type: epic
status: open
priority: high
labels: [vst3, clap, au]
---

# Plugin Format Export Wrappers & Standalone Runner

## Goal

Build `syrup-audio-plugin-client` so any SYRUP `AudioProcessor` (or multiple `AudioProcessor` types inside a single binary) compiles cleanly into every Tier 1 and Tier 2 plugin format plus Standalone executables across all 5 platforms.

## Scope

- **Tier 1 Export Formats**:
  - **CLAP** (Windows, macOS, Linux; polyphonic modulation, thread-pool, note expressions, GUI embedding).
  - **VST3** (Windows, macOS, Linux; optional `SYRUP_CUSTOM_VST3_SDK` override, IComponent/IEditController split, `moduleinfo.json`).
  - **AU** (macOS Audio Unit v2 component).
  - **AUv3** (macOS & iOS App Extension `.appex`).
  - **LV2** (Windows, macOS, Linux; TTL manifest generation).
  - **Standalone** (`StandaloneFilterWindow`, `StandalonePluginHolder`, audio/MIDI device settings, Tauri v2 or native GUI on Desktop, iOS, and Android).
  - **Multi-processor-per-binary**: Export multiple distinct `AudioProcessor` plugins from a single compiled library/bundle (CLAP, VST3, AU, AUv3, LV2).
- **Tier 2 Opt-In Export Formats**:
  - **AAX** (`format-aax`; external Avid AAX SDK 2.10+ with dynamic scale factor API).
  - **ARA** (`format-ara`; Audio Random Access SDK integration hooks).
  - **VST2** (`format-vst2`; user-supplied `SYRUP_VST2_SDK_PATH`).
  - **Unity** (`format-unity`; Unity native audio plugin ABI).

## Architecture References

- [ADR-0002](../../docs/adr/0002-modular-crates-platforms-and-formats.md)
- [docs/plugin-formats.md](../../docs/plugin-formats.md)

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `export-macro-descriptor`: Build the export macro and PluginDescriptor
- `clap-export`: Export plugins as CLAP
- `vst3-export`: Export plugins as VST3
- `au-v2-export`: Export plugins as Audio Units v2
- `auv3-export`: Export plugins as AUv3 app extensions
- `lv2-export`: Export plugins as LV2
- `standalone-runner`: Run plugins as standalone apps
- `plugin-ara-hooks`: Add ARA support to exported plugins
- `vst2-export`: Export plugins as VST2
- `unity-export`: Export plugins for Unity

## Comments

### 2026-12-24T03:34:38Z · @antigravity

Human decision (2026-12-23): AAX uses Option 2B (build.rs/cc thin C++ bridge against user-supplied SYRUP_AAX_SDK_PATH) to support AudioSuite offline processing, AAX 2.10 dynamic scale factor, GR metering, and EUCON Page Tables. Tracked in aax-native-bridge-audiosuite and ADR-0002.
