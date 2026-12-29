# SYRUP Modules

SYRUP organizes all 24 framework domains into modular Cargo workspace crates (`syrup-*`), re-exported by the top-level `syrup` crate behind granular feature flags. Headless crates never depend on GUI crates. Legacy compatibility features are isolated behind explicit opt-in Cargo flags (`legacy-*`) so modern builds stay lean while maintaining 100% capability parity.

## Official 24 Framework Crates

### Core, Events & Data Structures (Headless)

| Crate | Purpose |
| --- | --- |
| `syrup-core` | Mandatory foundation: UTF/string utilities, containers, memory/leak diagnostics, threading primitives, file I/O, JSON/XML, zip/gzip, HTTP/networking (`libcurl` option on Linux), logging |
| `syrup-events` | Main message/event loop abstraction, lock-free async messages, timers, host idle integration. The feature `dialogs` adds the system's file choosers and message boxes on Windows, macOS and Linux (Rust 1.92) |
| `syrup-data-structures` | Reactive `ValueTree`, undo/redo transaction manager, observable property/state trees |

### Audio, MIDI, DSP & Codecs (Headless)

| Crate | Purpose |
| --- | --- |
| `syrup-audio-basics` | `AudioBuffer`, `ChannelSet` (mono to 9.1.6, Ambisonics up to 7th order, and discrete channels, in the same order in every format), MIDI 1.0/2.0 message handling, MPE, `Synthesiser`, resamplers/interpolators (Linear, Lagrange, Catmull-Rom, Windowed Sinc, Zero-Order Hold), `FloatVectorOperations`, `ScopedNoDenormals` |
| `syrup-audio-devices` | `AudioDeviceManager`: lists, opens and remembers audio devices, moves to the default when one goes away and back when it returns, records and plays on devices with different clocks, and reads or sets the system volume. `MidiManager`: ports, notes at exact frames, ports that come and go, and virtual ports on macOS and Linux. WASAPI, CoreAudio, ALSA and Android, with `asio`, `jack` and `winrt-midi` as opt-in features ([setup](./platforms.md#asio)). Needs Rust 1.97 (`syrup` feature `devices`) |
| `syrup-audio-formats` | Codec readers/writers built on `atome`: `AudioFormat`, `AudioFormatReader`, `AudioFormatWriter`, WAV, AIFF, FLAC (read/write), Ogg Vorbis, Opus (48 kHz decode + encode), MP3, LAME external-binary encoder (`legacy-lame`), OS-native CoreAudioFormat (CAF/AAC), WindowsMediaAudioFormat, Android MediaCodec |
| `syrup-dsp` | Real-time DSP framework: `ProcessSpec`/`ProcessContext`, `snapToZero`, `simd` (`Register`, `Kernel` and `Level`: NEON, SSE2 or AVX2 picked while running, or plain numbers), FFT backends (pure Rust + opt-in FFTW shared/static + opt-in Intel MKL), wait-free fixed-latency and non-uniform partitioned `Convolution` (`loadImpulseResponse`), FIR/IIR/SVF filters, oversampling, fast math, `Oscillator` (callback/wavetable), `Phaser`, `Gate`, true-peak `Limiter`, `sampler` (`SamplerSound`, `SamplerVoice`), `Stretcher` and `stretch` (speed and pitch of sound, each on its own), `PitchTracker` (the note that a voice sings), `LoudnessMeter` (ITU-R BS.1770, EBU R 128, true peak), `analysis` (peak meter, tap, lossless stream, spectrum with one or three resolutions) for displays, and `effects`, the 17 built-in effects of `atome` (`syrup` feature `effects`): gain, pan, width, filter, EQ, compressor, limiter, gate, saturation, tremolo, delay, chorus, flanger, reverb, polarity, phaser and de-esser |
| `syrup-midi-ci` | MIDI Capability Inquiry 1.2 for both sides: `Device` finds other devices, turns profiles on and off, reads, changes and subscribes to properties, and reports its state as MIDI messages. It opens no ports, so it works in plugins and apps (`syrup` feature `midi-ci`) |
| `syrup-audio-formats` | Reads WAV, RF64, AIFF, FLAC, MP3, Ogg Vorbis, Opus, Apple Lossless, AAC (through the operating system) and CAF files with their tags, cover art, sample loops and speaker layouts. Writes WAV (RF64 past 4 GB), AIFF, FLAC, Ogg Vorbis and Opus. On macOS and iOS, `CoreAudioFormat` also writes AAC (M4A or ADTS, up to 5.1 and 48 kHz) and CAF. `LameFormat` writes MP3 with a LAME program that the user installs (`formats-legacy-lame`). Finds the format from the contents, not the name (`syrup` features `formats`, `formats-opus` and `formats-vorbis`; the last two compile C libraries, and Opus needs CMake). Needs Rust 1.97 |
| `syrup-osc` | Open Sound Control messages, bundles, address patterns, and sending and receiving over UDP and TCP (`syrup` feature `osc`) |

### Audio Processors & Plugin Formats

| Crate | Purpose |
| --- | --- |
| `syrup-audio-processors-headless` | Headless audio processing & multi-format plugin hosting (zero GUI deps): `AudioProcessor`, `AudioProcessorGraph`, `AudioPluginInstance`, `AudioProcessorParameter`, and [hosting](./hosting.md) of VST3, CLAP and LV2 plugins through `atome`. `PresetManager` keeps presets, and `host_presets` reads and writes `.vstpreset` and `.aupreset` files |
| `syrup-audio-processors` | `NativeEditor` shows a component tree as the plugin window, also on iPhone and iPad. `EditorLink` reads and edits parameters from it and tells the host about other changes (`state_changed`). `EditorLink::control` makes a labelled control for a parameter, `EditorLink::value` connects a widget of your choice, `PresetBar` shows, searches and saves presets, and `EditorLink::play` connects a `Keyboard` to the notes of the plugin. |
| `syrup-audio-plugin-client` | Exports CLAP, LV2, VST3, AAX and Audio Units (versions 2 and 3, also for iPhone and iPad) with several plugins per binary, and runs a plugin as an app with `syrup::standalone::run` (`syrup` feature `standalone`). CLAP hosts list and load the presets that `Plugin::presets` returns. MIDI 2.0 keeps its resolution in CLAP and Audio Units. VST3 can send controllers with 7 bits only, and LV2 has only MIDI 1.0. Planned: AUv3, and opt-in ARA, VST2 and Unity |
| `syrup-audio-utils` | `Transport` plays a file with play, stop, seek and gapless repeat, reading ahead on its own thread. `SoundPlayer` mixes sounds, files and a test tone into a device (`syrup` feature `playback`). `Thumbnail` and `ThumbnailCache` read waveforms in the background. With `gui`, `DeviceSelector` lets the user choose audio and MIDI devices and `AudioApp` is the root of an app that makes sound. `ProcessorPlayer` in `syrup-audio-plugin-client` plays any processor. Planned: `AudioCDReader` and `AudioCDBurner` (`legacy-cd`) |

### Graphics, GUI, Hybrid WebView & Animation

| Crate | Purpose |
| --- | --- |
| `syrup-graphics` | `GraphicsContext`: paths, strokes, gradients, clips, layers, shadows and images. `WindowRenderer` shows it with the graphics card (Metal, Vulkan or DX12, and OpenGL ES on Android) and falls back to the processor, which repaints only what changed. All windows of a plugin share one graphics card connection. `SoftwareRenderer` and `Gpu::draw_pixels` draw without a window. `Image::decode` and `Image::encode` read and write PNG, JPEG and GIF files, with size limits (`syrup` feature `images`). `Fonts` lays out text in every script, with the built-in Inter font first and the fonts of the computer for the rest: variable axes, font features, even digits, carets and selections (`syrup` feature `graphics`). `Svg` reads SVG files, draws them as shapes that stay sharp at every size, and turns them into images; scripts and links to files or websites do nothing (`syrup` feature `svg`). `Shader` colors an area with WGSL (GLSL with the feature `glsl`), and `GpuTexture` shows the result of your own `wgpu` render and compute passes. |
| `syrup-opengl` | Explicit desktop OpenGL and embedded/mobile OpenGL ES rendering contexts inside SYRUP windows |
| `syrup-gui-basics` | `Component` and `Tree`: painting, layout, pointer, wheel, zoom and keyboard input, focus and animation. Widgets: `Button`, `Toggle`, `Slider` (knob, horizontal, vertical), `ComboBox`, `Menu` (submenus, shortcuts, own components as lines), `MenuBar`, `Popover`, `Label`, `TextField`, `ScrollView`, `List`, `Table`, `TreeView`, `Keyboard`, `Meter`, `Goniometer`, `Scope`, `SpectrumView` (spectrum and EQ curve), `WaveformView`, `ShaderView`. `Panel` places children in rows, columns and grids, with other arrangements for narrow windows. `Theme` and `Look` change colors and drawing. `ChildWindow` opens a tree inside a host window on Windows, macOS and X11, and `AppWindow` opens a window of its own, with native menus on Windows and macOS. Screen readers on Windows, macOS and Linux read every widget. Your own components join in with `Component::describe` and `Component::act`, and `Tree::set_access_name` names a control. Menus and popovers open in windows of their own where the interface has no room for them. |
| `syrup-gui-extra` | `WebEditor`, a plugin window that shows a web page through `wry` (WebView2, WKWebView, WebKitGTK): `window.syrup` bridge, embedded `syrup://` files, start data, user scripts, live reload in debug builds and binary data for meters. |
| `tauri-plugin-syrup` | Runs a plugin as a Tauri v2 app with the same page and bridge, for computers and phones ([guide](./platforms.md#with-tauri)). It has a workspace of its own, because Tauri needs a newer Rust than plugins do |
| `syrup-animation` | `Animation` with `Easing` curves and springs, delays and repeats, `Timeline` for several in order, and `Animator` to run them. Follows the reduced motion setting of Windows, macOS, iOS and X11 desktops. A component starts one with `Context::animate`. |

### Video, Physics, Scripting, Security & Telemetry

| Crate | Purpose |
| --- | --- |
| `syrup-video` | Video playback built on `vtome` (OS-native H.264, AV1, `wgpu` rendering, `atome`-clock sync) plus cross-platform camera capture |
| `syrup-box2d` | 2D physics with the words of Box2D: `World`, bodies, fixtures, joints (revolute, prismatic, distance, rope, weld, wheel), sensors, contact events, ray casts and dragging with the mouse. Rapier does the work, so there is no C++ to build. `draw` shows the outlines of a world (`syrup` features `box2d` and `box2d-draw`) |
| `syrup-javascript` | Embedded modern JavaScript interpreter (`JavascriptEngine`) |
| `syrup-cryptography` | `ed25519` signatures, `rsa` signatures (PSS, PKCS #1 v1.5) and encryption (OAEP), and `hash` with SHA-256, SHA-512 and SHA-1, from the RustCrypto and `ed25519-dalek` crates (`syrup` feature `cryptography`). Blowfish and MD5 for old data are in `legacy` (`legacy-crypto`). Needs Rust 1.87 |
| `syrup-analytics` | `Analytics` records usage events only after the user agrees, stores them while there is no connection and sends them in batches to an `HttpDestination` or your own `Destination` (`syrup` feature `analytics`) |
| `syrup-javascript` | `JavascriptEngine` runs scripts for macros and preset automation with Boa, on a thread of its own. `register` gives scripts native functions, `set` gives them values, and `call` runs their functions. Scripts reach no files and no network. Time, loops, recursion and nested brackets are limited, but memory is not, so run only scripts that the user trusts. Needs Rust 1.91. |
| `syrup-product-unlocking` | `License` is signed by the developer with Ed25519 and can name computers, features and an end. `OnlineUnlockStatus` checks and stores it, stays unlocked offline and tells the audio thread. `Server` asks your own web server for a license (`syrup` feature `product-unlocking`) |

## Companion Packages & Tooling

| Package | Purpose |
| --- | --- |
| `@syrup/ui` | Framework-agnostic plug-and-play audio Web Components (`<syrup-knob>`, `<syrup-slider>`, `<syrup-meter>`, `<syrup-scope>`, `<syrup-spectrum>`, `<syrup-adsr>`, `<syrup-xy-pad>`, `<syrup-keyboard>`, `<syrup-preset-bar>`, `<syrup-toggle>`, `<syrup-select>`) auto-bound to SYRUP parameters; works in plain HTML, React, Svelte, Vue, or Solid |
| `syrup-cli` (`cargo syrup`) | `cargo syrup new` creates an effect, or a synth (`--kind instrument`), with a React window or one made from its parameters (`--ui none`). `cargo syrup bundle` packages `.clap`, `.lv2` and `.vst3` for Windows, macOS and Linux `.component` for macOS, apps with AUv3 plugins for macOS and iOS, and `.aaxplugin` for Windows and macOS, and `--install` copies them to your plugin folders. Windows files get version details; set `vendor` in `[package.metadata.syrup]` to name your company. `--sign` signs AAX plugins, and `aax-setup` and `aax-doctor` prepare a computer for them ([guide](./aax-eden-guide.md)). `--format standalone` makes an app. Planned: `.appex`, Unity, iOS and Android |
| `syrup-macros` | `#[derive(Params)]` and `#[derive(ParamChoice)]`, re-exported by `syrup-audio-processors-headless` |
| `syrup-build` | `embed_folder` for `build.rs`, which puts a folder such as a built web interface into the plugin. Planned: compression per folder and metadata for binaries with several processors |
