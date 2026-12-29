# ADR-0005: Accepted design answers for every sub-ticket

- **Status:** Accepted
- **Date:** 2026-12-28
- **Source:** The owner told the agent to take the recommended answer for each ticket question (2026-12-28). The VST2 license answers were given by the owner directly.

## Context

Every ticket carries design questions with a recommended answer. Work could not start while they were open.

## Decision

The recommended answers below are accepted. The full question is in the ticket named in each row.

### `audio-devices-midi`

| Ticket | Question | Answer |
| --- | --- | --- |
| `atome-android-audio` | Oboe or AAudio | Yes. ADR-0002 names Oboe as the default, and it carries fixes for many device-specific bugs. |
| `atome-apple-audio` | iOS session owner | Yes. In an extension, the host app owns the session. |
| `atome-linux-audio` | Native PipeWire | Yes. The compatibility layers cover current distros, and the scope names only ALSA and JACK. |
| `atome-windows-audio` | Default Windows mode | Yes. Latency is lower without locking other apps out of the device. |
| `audio-buffers-channels` | Buffer layout | Yes. Plugin formats pass separate channel pointers, so processing needs no copy. |
| `audio-buffers-channels` | Sample types | Yes. No plugin format processes integer audio. |
| `audio-device-manager` | Upstream split with `atome` | Yes — push all audio device I/O, duplex, and clock-drift upgrades upstream into `atome`, and keep MIDI/UMP/MIDI-CI/OSC in `syrup-*`. |
| `audio-device-manager` | Lost device | Yes. Audio keeps running and the user's choice is kept. |
| `duplex-clock-drift` | When to resample | Yes. A single interface needs no resampling and keeps bit-exact audio. |
| `midi-ci-protocol` | Roles | Yes. Hosts need one side and plugins the other, and testing one needs its counterpart. |
| `midi-device-io` | MIDI backend | Yes. The common paths are already covered there. |
| `midi-event-buffer` | Internal plugin event representation | Yes — store UMP natively inside `MidiEventBuffer` with zero-allocation MIDI 1.0 compatibility adapters so MIDI 2.0 precision is never truncated. |
| `midi-event-buffer` | Buffer overflow | Yes. Growing the buffer would allocate on the audio thread. |
| `mpe-synthesiser` | Voice stealing | Yes. This is the least audible order, and a custom rule can replace it. |
| `osc-messaging` | OSC crate | Yes. The wire format is fixed, so a second encoder adds nothing. |
| `windows-midi-services` | Windows MIDI Services 2.0 packaging | Yes — opt-in `windows-midi-services` feature with automatic runtime fallback to WinRT BLE or WinMM on older Windows builds. |
| `workgroups-playhead` | Missing transport data | Yes. Invented tempo values cause sync bugs that are hard to trace. |

### `audio-formats-codecs`

| Ticket | Question | Answer |
| --- | --- | --- |
| `audio-format-traits` | Format detection | Yes. Wrong extensions are common in sample libraries. |
| `compressed-audio-formats` | C encoders | Yes. The reference encoders give the best quality, and only users who write these formats need a C compiler. |
| `lame-mp3-encoder` | Finding LAME | Yes. Running whatever `lame` is first on `PATH` is a security risk inside a DAW. |
| `legacy-audio-cd` | Legacy Audio CD backend scope (`legacy-cd`) | Yes — implement native desktop optical APIs behind `legacy-cd` and return a clear `UnsupportedPlatform` error on mobile targets. |
| `os-native-codecs` | Linux AAC | Yes. ADR-0001 leaves AAC to the OS, and GStreamer is the closest Linux equivalent. |
| `transport-playback` | Read-ahead underrun | Yes. The audio thread must never wait for the disk. |
| `wav-aiff-formats` | Upstream audio writers into `atome` | Yes — add WAV, AIFF, Ogg Vorbis, and Opus writers upstream in `atome::export`, and wrap them in `syrup-audio-formats`'s `AudioFormatWriter` trait. |
| `wav-aiff-formats` | Files over 4 GB | Yes. Long multichannel recordings would otherwise be corrupted. |

### `core-events-data`

| Ticket | Question | Answer |
| --- | --- | --- |
| `archive-hardening` | Unsafe entries | Yes. Such an archive is broken or hostile, and a partial result hides that. |
| `core-archives` | Archive crates | Yes. No C toolchain is needed on any platform. |
| `core-foundation` | Standard library first | Yes. There is less code to maintain, and it works with every other Rust crate. |
| `core-foundation` | Machine ID privacy | Yes. Licensing still works, and the raw hardware identifier never leaves the machine. |
| `core-http-client` | Async runtime posture for `syrup-core` HTTP/I/O | Keep `syrup-core` synchronous by default with zero mandatory async runtime (matching `atome`), plus an opt-in `libcurl` Linux transport feature. |
| `core-json-xml` | Parser crates | Yes. ADR-0001 allows permissively licensed crates behind SYRUP APIs, and mature parsers are safer. |
| `event-timers` | Shared timer thread | Yes. A session with many plugin instances should not create a thread for each one. |
| `fuzz-targets` | Fuzzing schedule | Yes. Fuzzing needs long runs, and nightly stays out of normal builds. |
| `message-loop` | callSync deadlocks | Yes. Both cases would otherwise block or deadlock the host. |
| `parser-hardening` | Limit defaults | Yes. The safe case should need no setup. |
| `plugin-validation-ci` | CI strictness for `pluginval --rtcheck` | Yes — enforce zero allocations and zero locks in `process_block` as a hard CI gate on all example plugins. |
| `rt-alloc-guard` | Default behavior of `assert_no_rt_allocs` in debug builds | Yes — enable `assert_no_rt_allocs` by default in debug/test builds so RT bugs are caught immediately during local development. |
| `rt-alloc-guard` | Violation response | Yes. Tests must fail, but a debug plugin should not crash the owner's DAW session. |
| `rt-lockfree-primitives` | Existing queue crates | Yes. Those two are already in the dependency tree, and new lock-free code is hard to get right. |
| `rt-lockfree-primitives` | Full queue behavior | Yes. Dropped events should be visible. Telemetry uses the triple buffer, where the latest value wins. |
| `sbom-security-policy` | Reporting channel | Yes. It is private, and no personal address is published. |
| `sbom-security-policy` | SBOM format | Yes. One format is enough until someone asks for SPDX. |
| `undo-manager` | History limit | Yes. Large edits stay bounded, and small sessions never lose recent undo steps. |
| `value-tree` | `ValueTree` thread-safety contract | Enforce message-thread mutation on `ValueTree` with lock-free atomic/ring-buffer snapshots for the audio thread so the RT callback never locks. |
| `value-tree` | Binary format stability | Yes. DAW projects store this data for years. |

### `dsp-engine-convolution`

| Ticket | Question | Answer |
| --- | --- | --- |
| `atome-effect-wrappers` | Effect count | Yes. The docs were written against an older `atome`. |
| `dsp-dynamics-delay` | Stereo linking | Yes. Unlinked compression moves the stereo image. |
| `dsp-filters` | Biquad form | Yes. Low-frequency filters at high sample rates are inaccurate with `f32` state. |
| `dsp-oscillators-phaser` | Band limiting | Yes. Aliasing-free shapes are what users expect, and the callback form still allows raw waves. |
| `dsp-oversampling` | Default filter | Yes. It keeps the phase intact for dry/wet mixing. |
| `dsp-process-context` | Variable block sizes | Yes. Hosts send such blocks, and assuming a fixed size is a common crash cause. |
| `fft-backends` | Default FFT | Yes. Both are pure Rust, permissively licensed and already SIMD-optimized. |
| `partitioned-convolution` | Background IR preparation for `Convolution::loadImpulseResponse` | Own a lightweight lazy background worker thread (with an optional caller-supplied executor override) so `loadImpulseResponse()` is wait-free out of the box. |
| `partitioned-convolution` | Swapping responses | Yes. An instant switch clicks. |
| `pitch-time-stretch` | Pitch/time-stretching licensing & implementation | Yes — pure Rust inside `syrup-dsp` so it compiles identically across Windows, macOS, Linux, iOS, Android, and WASM with zero C++ toolchain friction. |
| `pitch-time-stretch` | Quality target | Yes. No single measurement captures stretch quality. |
| `sample-rate-conversion` | Resampler crate | Yes. It is pure Rust, real-time safe and covers both modes. |
| `simd-register` | SIMD implementation on Rust 2024 stable | Yes — use stable `std::arch` intrinsics (isolated with `// SAFETY:` proofs) so SYRUP never requires a nightly compiler. |
| `simd-register` | CPU detection | Yes. One binary then runs on old and new CPUs. |
| `surround-channel-sets` | Internal order | Yes. Plugin code then sees the same order in every DAW. |
| `tpt-ladder-utilities` | Ladder accuracy | Yes. It sounds close to the analog circuit and has a predictable worst case. |

### `dsp-test-bench`

| Ticket | Question | Answer |
| --- | --- | --- |
| `bench-gemini-summary` | Opt-in only | Yes. The bench stays usable offline, and nothing leaves the machine by accident. |
| `bench-measure-baseline` | Python packages | Yes. Hand-written FFT and peak code in plain Python would be slow and less trustworthy. |
| `bench-measure-baseline` | Updating a baseline | Yes. A regression should never become the new normal silently. |
| `bench-render-nodes` | Render format | Yes. Integer output would add its own error to the measurement. |

### `example-plugins-showcase`

| Ticket | Question | Answer |
| --- | --- | --- |
| `example-chorus-flanger-dsp` | Through-zero flanging support | Yes — provide classic zero-latency flanging by default plus a Through-Zero toggle that reports its fixed delay offset to the host. |
| `example-chorus-flanger-dsp` | Tempo-synced LFO | Yes. Bounces then match what was heard. |
| `example-chorus-flanger-ui` | Voice display | Yes. It shows what the voice count does. |
| `example-compressor-dsp` | Compressor topology modes | Ship a clean VCA mode plus a selectable Optical soft-knee mode so the preset bar and selector attachment are both demonstrated without bloating the example. |
| `example-compressor-ui` | Transfer curve editing | Yes. It shows two-way binding between a custom web control and parameters. |
| `example-limiter-gate-dsp` | Default lookahead latency | Yes — default to `2.0 ms` lookahead with a zero-latency live toggle that updates host latency reporting cleanly. |
| `example-limiter-gate-dsp` | Order | Yes. The limiter must be last to guarantee the ceiling. |
| `example-limiter-gate-ui` | Trace length | Yes. It is long enough to see release behavior. |
| `example-midi-arpeggiator-dsp` | Host stopped | Yes. Players expect it to respond while the song is stopped. |
| `example-midi-arpeggiator-ui` | Standalone MIDI preview synth | Yes — route MIDI to selected output devices and include an opt-in internal sine/pluck preview toggle for quick standalone testing. |
| `example-multimode-filter-dsp` | Self-oscillation safety | Yes — permit controlled self-oscillation with soft saturation and `snapToZero` protection. |
| `example-multimode-filter-dsp` | Filter switching | Yes. The type can then be automated. |
| `example-multimode-filter-ui` | XY pad axes | Yes. That is the common layout, and it matches the curve behind it. |
| `example-multisampler-dsp` | Sample memory loading strategy | Yes — background-thread RAM loading with atomic voice-table swap keeps the example clean and strictly RT-safe. |
| `example-multisampler-dsp` | Samples in sessions | Yes. Projects stay small, and moved files can be found again. |
| `example-multisampler-ui` | Dropping several files | Yes. Most libraries can be loaded without manual mapping. |
| `example-parametric-eq-dsp` | Phase mode | Yes. It keeps zero latency and a clear example. |
| `example-parametric-eq-ui` | Spectrum analyzer resolution | Yes — 4096-point Hann FFT with 3 dB/oct tilt and a freeze toggle streamed over the binary telemetry channel. |
| `example-phaser-dsp` | LFO waveform set | Yes — support Sine, Triangle, and Sample-and-Hold in v1 (keeping Barberpole optional if extra all-pass stages are added later). |
| `example-phaser-ui` | Notch display | Yes. It helps users hear and see the same thing. |
| `example-poly-synth-dsp` | Polyphonic modulation in CLAP | Yes — support CLAP polyphonic modulation alongside MPE and MIDI 2.0 UMP so all modern expressive note protocols work out of the box. |
| `example-poly-synth-dsp` | Modulation routing | Yes. The example stays readable. |
| `example-poly-synth-ui` | Panel layout | Yes. It shows every component at once. |
| `example-reverb-dsp` | Bundled factory impulse responses | Yes — embed 3 compact procedural/royalty-free IRs via `BinaryData` plus custom user IR file loading. |
| `example-reverb-dsp` | IR in sessions | Yes. Most sessions then move between computers without missing files. |
| `example-spectrum-loudness-meter-dsp` | Integration reset behavior | Yes — provide a manual Reset button plus an opt-in "Reset on Transport Start" toggle enabled by default. |
| `example-spectrum-loudness-meter-dsp` | Audio path | Yes. A meter must not change the signal. |
| `example-spectrum-loudness-meter-ui` | Loudness target | Yes. These cover common streaming and broadcast targets. |
| `example-stereo-delay-dsp` | Delay-time modulation behavior | Yes — smooth tape pitch-slew by default with a toggle for clean crossfaded time changes. |
| `example-stereo-delay-dsp` | Feedback above 100% | Yes. Runaway echoes are a core tape sound. |
| `example-tape-saturator-dsp` | Default oversampling factor | Yes — default to `4x` oversampling with `1x`/`2x`/`8x` choices and dynamic host latency updates. |
| `example-tape-saturator-dsp` | Auto gain | Yes. It behaves the same every time and adds no pumping. |
| `example-tape-saturator-ui` | VU calibration | Yes. That is a common studio reference. |
| `example-waveshaper-crusher-dsp` | Curve updates | Yes. Dragging points then never causes a dropout. |
| `example-waveshaper-crusher-ui` | Curve editor undo/redo integration | Yes — coalesce pointer drags into one `UndoManager` transaction to showcase `syrup-data-structures` undo/redo in a real plugin. |
| `example-workspace-scaffold` | Workspace layout for examples | Yes — place them under `examples/plugins/<name>/` as workspace members with a dedicated `make examples` target. |
| `example-workspace-scaffold` | Pairing both UI stacks per category | Keep the 1-WebView + 1-Native split per category so every plugin class validates both UI pipelines (or switch all 14 to `@syrup/ui` if you prefer). |

### `graphics-text-opengl`

| Ticket | Question | Answer |
| --- | --- | --- |
| `bidi-glyph-cache` | Tabular numerals | Yes. Meter and knob values stop jumping sideways as they change. |
| `blur-shadow-effects` | CPU blur | Yes. The difference is hard to see, and cost no longer grows with radius. |
| `extended-image-codecs` | WebP writing | Yes. The pure-Rust encoder is lossless only, and UI assets rarely need more. |
| `gradient-dithering` | Dither pattern | Yes. A fixed pattern does not shimmer and does not force repaints. |
| `graphics-context-wgpu` | `wgpu` 2D vector engine choice | Use `vello` on `wgpu` with `tiny-skia` / SIMD software fallback behind `syrup-graphics`'s `GraphicsContext` trait so the backend stays swappable. |
| `graphics-context-wgpu` | Shared GPU device | Yes. A device per instance wastes memory and slows opening in large sessions. |
| `image-codecs` | Image crate | Yes. It is already in the dependency tree and covers all three. |
| `native-2d-backends` | Direct2D / CoreGraphics backend priority | Opt-in Cargo features (`backend-direct2d`, `backend-coregraphics`) with unified `wgpu` + software as default so rendering output is pixel-consistent across all 5 platforms out of the box. |
| `opengl-contexts` | OpenGL version | Yes. Every Tier 1 platform supports those. |
| `software-renderer` | Matching output | Yes. Exact pixel equality between two rasterizers is not realistic. |
| `svg-renderer` | SVG crate | Yes. They are pure Rust, and leaving those out keeps untrusted files safe. |
| `text-shaping-fonts` | Default font | Yes. UIs then look the same on all five platforms. |
| `wgsl-shader-api` | Shader authoring language | Yes — WGSL as the primary first-class shader language, with optional `naga`-backed GLSL front-end support for porting existing shaders. |
| `wgsl-shader-api` | Without a GPU | Yes. The plugin still opens, and the author decides what appears. |
| `wine-render-fallback` | Override | Yes. It turns many support cases into a one-line fix. |

### `gui-widgets-animation`

| Ticket | Question | Answer |
| --- | --- | --- |
| `accessibility-hooks` | Accessibility crate strategy | Yes — use `accesskit` behind SYRUP's accessibility traits to cover Windows, macOS, Linux, iOS, and Android from one tree model. |
| `animation-crate` | Reduced motion | Yes. It is an accessibility setting, and apps can override it. |
| `basic-widgets` | Knob drag | Yes. This is what most plugins do. |
| `component-tree-input` | Component ownership | Yes. IDs avoid borrow panics and reference cycles, which matter in a DAW process. |
| `declarative-ui-styles` | CSS subset | Yes. Full CSS is a browser's job, and silent failures are hard to debug. |
| `file-message-dialogs` | Dialog crate | Yes. It covers the three desktop systems, including the Linux portal. |
| `flex-grid-layout` | Layout crate | Yes. It implements both CSS models in pure Rust. |
| `inspector-profiler` | Dev inspector & profiler compilation gate | Yes — gate behind `dev-tools` (auto-enabled in debug builds, stripped cleanly in release builds unless opted in). |
| `look-and-feel` | Default theme | Yes. Most DAWs are dark, and two themes prove that theming works. |
| `native-child-windows` | Native windowing in DAW child handles | Yes — use raw-parent-handle child-view embedding inside DAW plugins (zero event-loop conflict) and top-level native windowing for standalone apps. |
| `native-child-windows` | Host scaling | Yes. Following the host avoids double scaling. |
| `native-visualizers` | Where analysis runs | Yes. The audio thread's cost stays small and constant. |
| `popup-menus-bars` | Menus in plugins | Yes. Small editors would clip them. Mobile and AUv3 draw them inside the view. |
| `text-editor-widget` | Host shortcuts | Yes. The space bar must still start playback. |
| `touch-gestures` | Two fingers, two knobs | Yes. Touch users expect it on a mixer or synth panel. |

### `js-crypto-analytics-unlock`

| Ticket | Question | Answer |
| --- | --- | --- |
| `analytics-events` | Consent | Yes. Several privacy laws require consent first, and users trust it more. |
| `crypto-primitives` | Legacy crypto guardrails | Yes — gate Blowfish and MD5 behind `legacy-crypto` so modern consumers cannot accidentally pull insecure primitives. |
| `crypto-primitives` | Crypto crates | Yes. Hand-written cryptography is a security risk. |
| `javascript-engine` | Embedded JavaScript engine crate | Use pure-Rust `boa_engine` by default behind `JavascriptEngine` (zero C toolchain across iOS/Android/Windows/macOS/Linux), with engine internals encapsulated so an alternative backend could be swapped later. |
| `javascript-engine` | Runaway scripts | Yes. A user script must not freeze the DAW. |
| `license-activation-flow` | Signature algorithm default | Yes — default to `Ed25519` for compact, fast, modern keys with `RSA` retained for legacy compatibility. |
| `license-activation-flow` | Expired trial | Yes. Sessions stay intact and buying restores them. |
| `license-key-unlock` | Server unreachable | Yes. Studio machines are often offline, and a session must open. |
| `storekit-purchases` | Receipt checks | Yes. StoreKit 2 transactions are signed, so a server is optional. |
| `unlock-form-ui` | Dialog blocking | Yes. A user must be able to reach the rest of their session. |

### `platforms-cli-ci`

| Ticket | Question | Answer |
| --- | --- | --- |
| `binary-asset-embedding` | Asset compression | Yes. Uncompressed data can be borrowed as `&'static [u8]` with no startup cost. Large web bundles can opt in. |
| `ci-platform-matrix` | When CI runs | Yes. Pull requests stay quick and the full matrix still runs before a release. |
| `cli-bundler-config` | CLI packaging config format | Yes — store all bundle metadata in `[package.metadata.syrup]` inside `Cargo.toml` so Cargo remains the single source of truth. |
| `cli-bundler-config` | Install destination | Yes. A build should not change what a DAW loads unless asked. |
| `cli-code-signing` | Code signing & notarization hooks | Yes — ad-hoc sign local macOS/iOS bundles by default so DAWs load dev builds immediately, with full signing flags for CI releases. |
| `docs-pages-deploy` | Custom domain vs. default GitHub Pages URL | Start with the default `https://jonathanlstoff.github.io/syrup/` URL (easy to add a custom `CNAME` later). |
| `docs-site-generator` | Documentation site generator | **Astro Starlight** so the docs site looks polished out of the box and can embed live interactive `@syrup/ui` knobs/meters/scopes directly in the guides alongside linked `cargo doc` API reference under `/api/`. |
| `format-make-targets` | Default plugin selection in `Makefile` targets | Yes — default to all example plugins when `PLUGIN` is unset, and allow `PLUGIN=<name>` to build a single example quickly. |
| `mcp-server` | Distribution of `syrup-mcp` | Yes — expose it directly as `cargo syrup mcp` (stdio MCP transport) bundled inside `syrup-cli`. |
| `mcp-server` | Offline index | Yes. Answers then match the installed version and work offline. |
| `plugin-matrix-workflow` | GitHub Actions workflow activation | Ship as `.github/workflows/plugin-matrix.yml.disabled` (matching `release.yml.disabled`) so pushes don't burn CI minutes before the first example plugin builds, with instructions to rename to `.yml` when ready. |
| `wasm-audioworklet-runtime` | Non-isolated fallback | Yes. GitHub Pages cannot set the isolation headers itself, so demos there need this path. |
| `wasm-bundle-loader` | First browser host | Yes. Plain embedding is what the docs demos need, and the other two build on it. |
| `wasm-ci-check` | WASM target tier | Yes — keep headless core + DSP crates `wasm32`-clean in CI from early milestones so browser/AudioWorklet export never rots. |
| `workspace-crate-layout` | Empty crates | Yes. Empty crates are placeholders, which `AGENTS.md` forbids. |
| `workspace-crate-layout` | Default features | Yes. Default builds stay small, and a GUI is one feature flag away. |

### `plugin-format-wrappers`

| Ticket | Question | Answer |
| --- | --- | --- |
| `aax-bridge-build` | First SDK target | Yes. Every feature in the parent ticket is then available from the start, and 2.3.2 proves the version guards work. |
| `aax-gui-metering` | Page tables | Yes. Every plugin works on a control surface without extra effort. |
| `aax-realtime-native` | AAX identifiers | Yes. Pro Tools sessions depend on them forever. |
| `aax-setup-doctor` | Changing the system | Yes. SDK downloads and iLok changes need your own accounts. |
| `aax-sign-bundle` | Default signing mode & ILM credential flow | Yes — omit `--account`/`--password` locally so ILM/OS secure storage handles auth seamlessly, read env vars only in CI, and support both `--wcguid` and direct company credentials (`--customernumber` + `--customername` + `--productname`). |
| `aax-sign-bundle` | Unsigned Pro Tools Developer Build mode | Yes — unsigned by default for rapid local Pro Tools Developer Build iteration, with `--sign` invoking PACE Eden `wraptool sign` + `wraptool verify` for release/retail Pro Tools builds. |
| `audiosuite-processing` | Offline processing trait shape across formats | Yes — define a format-agnostic `OfflineAudioProcessor` trait in `syrup-audio-processors-headless` so one implementation powers AAX AudioSuite, ARA analysis, and CLI/batch offline rendering. |
| `audiosuite-processing` | AudioSuite dual-mode registration | Yes — let `PluginDescriptor` declare Native and/or AudioSuite (plus optional analysis pass) so one binary exports both variants cleanly in Pro Tools. |
| `auv3-export` | Container app | Yes. Apple requires a container app, and the Standalone is already useful by itself. |
| `clap-export` | CLAP first | Yes. It is the simplest C interface and can be validated on this PC. |
| `export-macro-descriptor` | Macro ergonomics for exporting plugins | Yes — single `export_plugin!` / `export_plugins!` macro reading a shared `PluginDescriptor` so authors never write format-specific boilerplate. |
| `lv2-export` | TTL generation | Yes. The manifest then always matches the binary. |
| `plugin-ara-hooks` | ARA over which format | Yes. Most ARA hosts support it, and hosting starts there too. |
| `standalone-runner` | Input feedback | Yes. A laptop microphone and speakers can howl at first launch. |
| `unity-export` | Custom Unity UI | Yes. It covers mixer use, and a custom inspector can come later. |
| `vst2-export` | Go ahead | Yes. If not, move it to `deferred`. |
| `vst3-export` | VST3 ABI implementation strategy | Yes — pure-Rust VST3 COM ABI by default (zero C++ compiler needed) with opt-in `SYRUP_CUSTOM_VST3_SDK` support. |

### `processors-and-hosting`

| Ticket | Question | Answer |
| --- | --- | --- |
| `audio-processor-trait` | Split processor and editor state | Yes. The compiler then prevents the UI from touching audio state. |
| `audio-processor-trait` | Double precision | Yes. Most plugins stay simple, and hosts that ask for `f64` still work. |
| `automation-subblocks` | Sub-block granularity default | Yes — exact sample-accurate breakpoints by default with an opt-in control-rate quantum for expensive coefficient updates. |
| `derive-params-macro` | Missing ID | Yes. Renaming a field would otherwise break saved sessions. |
| `host-ara` | Which companion formats | Yes. Most ARA plugins ship as VST3. |
| `host-clap-lv2` | Upstreaming CLAP & LV2 hosting into `atome` | Yes — upstream CLAP, LV2, LADSPA, and opt-in VST2 hosting into `atome::plugins`, and layer SYRUP's `AudioPluginInstance`, graph, and ARA/editor extensions on top. |
| `host-legacy-formats` | VST2 license | Yes. If not, defer the VST2 half and ship LADSPA alone. |
| `parameters-state` | Parameter identity | Yes. Parameters can be reordered or renamed without breaking saved sessions. |
| `plugin-format-manager` | Improve atome in place | Yes. ADR-0001 puts shared host work in `atome`. |
| `plugin-scanning` | Plugin crash isolation / out-of-process scanning | Yes — default to out-of-process scanning with an opt-in in-process mode for simple tools and mobile targets where subprocess spawning is restricted. |
| `plugin-scanning` | Hung plugins | Yes. One hung plugin should not block the whole scan. |
| `polyphonic-modulation` | Combining sources | Yes. This matches CLAP's model and keeps values valid. |
| `preset-host-formats` | CLAP presets | Yes. Hosts see the same presets with one less file type. |
| `preset-manager-core` | Default SYRUP preset file format | Yes — versioned UTF-8 JSON (`.syruppreset`) on disk for easy diffing, sharing, and debugging, with fast binary/chunk serialization for DAW project state. |
| `preset-manager-core` | Factory presets | Yes. An update can then replace factory presets without losing user work. |
| `processor-editors` | Default editor | Yes. Authors can test DSP in a DAW before any UI exists. |
| `processor-graph` | Parallel processing | Yes. Correct routing and compensation come first, and the API can stay the same. |

### `tauri-webview-ui-kit`

| Ticket | Question | Answer |
| --- | --- | --- |
| `js-bridge-resources` | Remote pages | Yes. A remote page must not control the plugin. |
| `syrup-ui-controls` | Distribution of `@syrup/ui` | Yes — author in `packages/syrup-ui/` and ship a pre-built bundle embedded in `syrup-gui-extra` so Rust-only projects work with zero Node setup, while JS/TS projects can import `@syrup/ui` directly. |
| `syrup-ui-controls` | Styling | Yes. Styles stay isolated in any framework and can still be themed. |
| `syrup-ui-visualizers` | Drawing method | Yes. It works in every WebView and is much simpler. |
| `tauri-standalone-shell` | Tauri permissions | Yes. The UI needs no more than that. |
| `telemetry-channel` | High-rate meter/scope/spectrum streaming to `@syrup/ui` | Yes — use a binary ring-buffer snapshot channel (`ArrayBuffer` / custom `syrup://telemetry` frame) for scopes, spectra, and meters, reserving JSON IPC for discrete parameter/preset messages. |
| `wayland-plugin-embedding` | WebView on Wayland | Yes. The editor still works, and native GUIs keep true embedding. |
| `wayland-windowing` | Session choice | Yes. This is the normal order on current distros. |
| `webview-e2e-driver` | Driver method | Yes. WebDriver support is uneven across WebView engines, and one method then covers all of them. |
| `webview-lifecycle` | Windows WebView2 shared environment pooling | Yes — pool one shared WebView2 environment per plugin vendor/process by default with an opt-out for strict isolation. |
| `webview-plugin-host` | Missing WebView2 | Yes. The plugin stays usable instead of opening a blank window. |

### `video-and-physics`

| Ticket | Question | Answer |
| --- | --- | --- |
| `box2d-physics` | Box2D backend implementation | Wrap Box2D v3 (C99) behind an optional C-FFI backend or pure-Rust `rapier2d` facade — recommend pure-Rust `rapier2d` default with an optional `box2d-c` feature if exact C Box2D determinism is required. |
| `camera-capture` | Upstream camera capture into `vtome` | Upstream camera capture into `vtome` so both `vtome` and `syrup-video` share one frame/surface pipeline. |
| `video-playback` | Video in plugins | Yes. `vtome`'s `embed` feature draws in a window it does not own. |

## Consequences

- Every ticket can start as soon as its blockers are done.
- A later change to an answer needs a new decision from the owner and an update here and in the ticket.

## Alternatives Considered

- **Answering each question separately:** Not chosen by the owner, who accepted the recommendations together.

## Source Files

- [issues/](../../issues/)
