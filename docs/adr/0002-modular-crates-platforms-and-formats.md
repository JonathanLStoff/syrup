# ADR-0002: Modular 24-Domain Crates, Unified 5-Platform Tier 1, Headless Split, and Plugin Format Matrix

- **Status:** Accepted
- **Date:** 2026-12-23
- **Source:** Human-approved during initial architecture grilling session (2026-12-23)

## Context

Audio developers build everything from tiny headless DSP servers and command-line batch processors to multi-format DAW plugins and full cross-platform desktop/mobile instruments. A monolithic crate forces GUI and video dependencies onto headless hosts, while splitting desktop and mobile into separate architectures causes divergent codebases.

SYRUP must cover all 24 functional domains expected of a comprehensive audio application framework—including opt-in legacy parity—across every major desktop and mobile platform and every relevant plugin build and host format.

## Decision

1. **Modular 24-Domain Workspace Architecture + Full Legacy Parity:**
   - SYRUP is organized into modular workspace crates (`syrup-*`) re-exported from the top-level `syrup` umbrella crate behind granular Cargo feature flags:
     - Core & State: `syrup-core`, `syrup-events`, `syrup-data-structures`
     - Audio, MIDI & DSP: `syrup-audio-basics`, `syrup-audio-devices`, `syrup-audio-formats`, `syrup-dsp`, `syrup-midi-ci`, `syrup-osc`
     - Processors & Plugins: `syrup-audio-processors-headless`, `syrup-audio-processors`, `syrup-audio-plugin-client`, `syrup-audio-utils`
     - Graphics, GUI & WebView: `syrup-graphics`, `syrup-opengl`, `syrup-gui-basics`, `syrup-gui-extra`, `syrup-animation`
     - Media, Physics & Auxiliary: `syrup-video`, `syrup-box2d`, `syrup-javascript`, `syrup-cryptography`, `syrup-analytics`, `syrup-product-unlocking`
   - Legacy capabilities required for 100% feature parity (DirectSound, OpenSL ES, physical Audio CD reader/burner, external LAME binary encoder, Blowfish/MD5, VST2, LADSPA) are included behind explicit opt-in legacy Cargo feature flags so default builds stay lean while full parity remains available.
2. **Strict Headless vs. UI Crate Boundary:**
   - Headless crates (`syrup-core`, `syrup-events`, `syrup-data-structures`, `syrup-audio-basics`, `syrup-audio-devices`, `syrup-audio-formats`, `syrup-dsp`, `syrup-midi-ci`, `syrup-osc`, `syrup-audio-processors-headless`) never depend on windowing, graphics, or WebView crates.
   - UI-coupled crates (`syrup-audio-processors`, `syrup-audio-utils` GUI widgets, `syrup-audio-plugin-client` editor wrappers, GUI/WebView/video crates) layer cleanly on top.
3. **All 5 Platforms as Tier 1 in One Unified Codebase:**
   - **Windows** (Windows 10 v1607+; `x86_64`, `x86`, `Arm64`, `Arm64EC`)
   - **macOS** (macOS 10.11+ deployment / modern Xcode toolchain; `x86_64`, `Arm64`)
   - **Linux** (mainstream distros; `x86_64`, `Arm64`/`aarch64`; X11 and native Wayland)
   - **iOS** (iOS 12+; Apple ARM; including AUv3 extensions)
   - **Android** (Android 7 API 24+; Android NDK targets; Oboe default audio)
   - Platform abstractions are designed once across desktop and mobile so one application/plugin codebase compiles for every target without architectural forks.
4. **Plugin Format Tiers (Build & Host):**
   - **Tier 1 (First-class native build + host where applicable):** **CLAP**, **VST3** (with optional custom SDK path), **AU** (macOS), **AUv3** (macOS/iOS), **LV2**, and **Standalone**, including **multi-processor-per-binary** export support.
   - **Tier 2 (Opt-in SDK / legacy extension crates):** **AAX** (build; external `SYRUP_AAX_SDK_PATH` via `build.rs`/`cc` thin C++ bridge calling `extern "C"` Rust hooks — supporting **AudioSuite offline processing**, AAX 2.10 dynamic scale factor, Pro Tools gain-reduction metering, EUCON Page Tables, and direct `HWND`/`NSView` `wry` embedding, with zero Avid SDK files in SYRUP's repo), **ARA** (SDK integration hook + host), **VST2** (build + host via bring-your-own-SDK path), **Unity** (build), and **LADSPA** (host with custom include path).

## Consequences

- **Positive:** Minimal compile footprints for headless tools and DSP-only crates; single codebase across desktop and mobile; first-class modern CLAP support alongside industry-standard VST3/AU/AUv3/LV2; 100% parity without polluting modern defaults with legacy APIs.
- **Negative:** Maintaining 5 Tier 1 platforms simultaneously increases CI matrix complexity and demands strict platform trait boundaries from early milestones.

## Alternatives Considered

- **Desktop Tier 1 / Mobile Tier 2 deferral:** Rejected because retrofitting mobile constraints (iOS AUv3 lifecycle, Android NDK/Oboe, touch input, mobile WebViews) later causes painful architectural rewrites.
- **Dropping legacy features or non-audio modules:** Rejected in favor of full 24-domain parity gated by optional crates and legacy Cargo features.
- **Wrapping CLAP into AAX via `clap-wrapper` (Option 2A) instead of a native `build.rs` C++ bridge (Option 2B):** Rejected because AAX **AudioSuite offline processing** (plus Pro Tools gain-reduction metering, EUCON Page Tables, and direct AAX 2.10 dynamic scale factor control) requires direct `AAX_CHostProcessor` / AAX API access.

## Source Files

- [docs/modules.md](../modules.md)
- [docs/platforms.md](../platforms.md)
- [docs/plugin-formats.md](../plugin-formats.md)
- [docs/linux-dependencies.md](../linux-dependencies.md)
