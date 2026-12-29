---
created: 2026-12-23
updated: 2026-12-28
type: story
status: open
priority: normal
epic: plugin-format-wrappers
related: ['@aax-eden-fast-track']
labels: [dsp, infra]
---

# Build native AAX build.rs C++ bridge with AudioSuite offline processing

## Goal

Implement SYRUP's native **AAX export backend** via a `build.rs` + `cc` thin C++ bridge (`syrup_aax_bridge.cpp` → `extern "C"` Rust hooks) compiled locally against the user's `SYRUP_AAX_SDK_PATH`, with first-class **AudioSuite offline processing** support.

## Scope

- **Zero-Redistribution Build Bridge (`syrup-audio-plugin-client` behind `format-aax`)**:
  - `build.rs` locates `SYRUP_AAX_SDK_PATH`, compiles `AAXLibrary` (~48 C++17 files + `AAX_CAutoreleasePool.OSX.mm` on macOS, `Interfaces/AAX_Exports.cpp`, `Interfaces/ACF/CACFClassFactory.cpp`) + original `syrup_aax_bridge.cpp` via `cc` (`-std=c++17`, PIC, `WIN_VERSION=1`/`MAC_VERSION=1`, `-Wno-multichar -Wno-undef-prefix`) with zero CMake required, and links directly with SYRUP's Rust staticlib into `.aaxplugin`.
  - `#if AAX_SDK_VERSION` / `AAX_SDK_CURRENT_REVISION` (`2MMmmrrr` format; `0x020A` / `20210000` for 2.10.0) guards supporting both legacy local SDKs (e.g., 2.3.2) and AAX SDK 2.10+.
  - Exact `.aaxplugin` bundle layout in `syrup-cli`:
    - Windows: `<Name>.aaxplugin/Contents/x64/<Name>.aaxplugin`, `Contents/Resources/`, `Contents/Factory Presets/`, optional `Contents/<icon>.ico`.
    - macOS: `Contents/MacOS/<Name>`, `Info.plist` (`CFBundlePackageType=TDMw`, `CFBundleSignature=PTul`), `Contents/PkgInfo` (`TDMwPTul`), `-o linker-signed`.
  - Zero Avid SDK files committed to SYRUP's repository (AAX SDK 2.10 is dual Commercial / GPL v3; GPL v3 is incompatible with `MITNC-1.0`).
- **AudioSuite Offline Processing API**:
  - Expose an offline-capable `AudioSuiteProcessor` / `OfflineRenderContext` extension on `AudioProcessor` supporting non-real-time clip rendering, whole-file / clip-by-clip analysis passes, handle/tail length, input/output region selection, and progress/cancellation reporting.
  - Wire AAX `AAX_CHostProcessor` callbacks (`AnalyzeAudio`, `RenderAudio`, `PreAnalyze`, `PostAnalyze`, `PreRender`, `PostRender`) cleanly to SYRUP's Rust trait (modeled against AAX 2.10's `DemoDelay_HostProcessor`).
- **AAX 2.10 Native Pro Tools Capabilities**:
  - Real-time AAX Native (`AAX_CEffectParameters` + `AAX_CEffectGUI`) with direct `HWND` / `NSView` parenting for `wry` child WebViews and native `syrup-gui-basics` views.
  - **Windows Dynamic DPI Scaling (`DemoScaling`)**: wire `AAX_IEffectGUI::UpdateScalingFactor` and `AAX_IViewContainer::GetScalingFactor` directly into `wry` WebView2 and `wgpu` surface resize handlers.
  - **VoiceOver / Accessibility**: expose `accessibilityChildren` on macOS plugin `NSView` for Pro Tools native accessibility.
  - Pro Tools mixer **gain-reduction metering** (`AAX_eMeterType_CLGain`), **EUCON Page Tables** XML generation, and optional hooks for AAX 2.10 `AAX_CTaskAgent`, `AAX_CSessionDocumentClient`, and PTSL integration.

## Architecture References

- [ADR-0002](../../docs/adr/0002-modular-crates-platforms-and-formats.md)
- [docs/plugin-formats.md](../../docs/plugin-formats.md)

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `aax-bridge-build`: Compile the AAX bridge against a local SDK
- `aax-realtime-native`: Run SYRUP processors as real-time AAX Native
- `audiosuite-processing`: Add offline processing and AudioSuite
- `aax-gui-metering`: Add AAX editors, metering and control surfaces
