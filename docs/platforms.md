# SYRUP Platform Targets & Backends

SYRUP treats **all five major operating systems as Tier 1 simultaneously** so a single codebase compiles cleanly across desktop and mobile without platform forks.

## Developer Toolchain Minimums

- **Rust:** Edition **2024**, MSRV policy of latest stable minus 2 (floor **1.85+**; the `formats`, `devices` and `standalone` features need **1.97**, `graphics` needs **1.96** and `javascript` needs **1.91**, because the libraries under them do)
- **Windows:** Visual Studio 2019+ Build Tools (Windows 10 v1607 SDK; Windows SDK `10.0.20348.0+` when enabling Windows MIDI Services / MIDI 2.0)
- **macOS / iOS:** Xcode 12.4+ (modern Xcode 27 / iOS 26 compatibility tracked continuously)
- **32-bit Windows with the `http` feature:** [NASM](https://nasm.us) and CMake, which build the encryption library
- **Linux:** GCC 7.0+ or Clang 6.0+ (for C-ABI plugin SDKs and system libraries); see [Linux Dependencies](./linux-dependencies.md)
- **Android:** Android Studio + Android NDK 26+ (buildable from Windows, macOS, or Linux)

## Deployment Matrix (All Tier 1)

| Platform | Minimum OS | Architectures | Audio Backends | MIDI Backends | Graphics / WebView Backends |
| --- | --- | --- | --- | --- | --- |
| **Windows** | Windows 10 v1607 | `x86_64`, `x86` (web windows only, because baseview does not compile there), `Arm64`, `Arm64EC` | WASAPI (default: shared, exclusive, sharedLowLatency), DirectSound (`legacy-directsound`), ASIO (opt-in SDK) | WinMM, WinRT MIDI / BLE (Win10 1809+), Windows MIDI Services / MIDI 2.0 (opt-in) | `wgpu`, Direct2D (w/ CPU backup), Software, OpenGL; Edge WebView2 (dynamic or static loader); touch/trackpad gestures enabled by default |
| **macOS** | macOS 10.11 | `x86_64`, `Arm64` | CoreAudio (low-latency aggregate devices, drift compensation, physical sub-device channel naming) | CoreMIDI, UMP / MIDI 2.0, MIDI-CI | `wgpu`, CoreGraphics, Software, OpenGL; WKWebView; AU & AUv3 support |
| **Linux** | Mainstream distros | `x86_64`, `Arm64` (`aarch64`) | ALSA (default), JACK (opt-in) | ALSA Sequencer / RawMIDI, UMP / MIDI 2.0, MIDI-CI | X11 and native Wayland; `wgpu`, SIMD-vectorized Software, OpenGL & automatic OpenGL ES on embedded Linux; WebKitGTK (`webkit2gtk-4.1` / `4.0`) |
| **iOS** | iOS 12 | Apple ARM (`aarch64-apple-ios`) | CoreAudio (`AVAudioSession`) | CoreMIDI, UMP / MIDI 2.0, MIDI-CI | `wgpu`, CoreGraphics, OpenGL ES; WKWebView; AUv3 App Extensions & Tauri v2 mobile standalone |
| **Android** | Android 7 – Nougat (API 24) | `aarch64`, `armv7`, `x86_64` (NDK) | Oboe (default, w/ optional stabilized callback), OpenSL ES (`legacy-opensles`) | Android MIDI API, UMP / MIDI 2.0, MIDI-CI | `wgpu`, Software, OpenGL ES; Android WebView; Tauri v2 mobile standalone |

## ASIO

ASIO is off by default, because building it needs Steinberg's SDK. To turn it on:

1. Download the [ASIO SDK](https://www.steinberg.net/asiosdk) and extract it outside your project
2. Install LLVM
3. Add `syrup-audio-devices = { version = "0.1", features = ["asio"] }` to your `Cargo.toml`
4. Set these variables, with your own folders:

```powershell
$env:CPAL_ASIO_DIR = "C:/sdk/ASIOSDK"
$env:CXXFLAGS = "-IC:/sdk/ASIOSDK"
$env:BINDGEN_EXTRA_CLANG_ARGS = "-IC:/sdk/ASIOSDK"
$env:LIBCLANG_PATH = "C:/Program Files/LLVM/bin"
```

## Standalone Apps

`syrup::standalone::run::<MyPlugin>()` opens the plugin's window and plays through the devices that the user chose. The audio input is off at the first start, because a microphone near loudspeakers can howl.

- Windows and macOS: **Options > Audio and MIDI settings**
- Linux: right-click a control, or start the app with `--settings`

### With Tauri

`tauri-plugin-syrup` shows the same page in a [Tauri](https://tauri.app) app. Use it for Android and iOS, or when the app needs other Tauri plugins. It needs Rust 1.97.

1. Make a Tauri app, and leave `app.windows` empty in `tauri.conf.json`. The plugin decides the size of its window
2. Start the plugin from `src/lib.rs`:

```rust
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri_plugin_syrup::run::<MyPlugin>(tauri::generate_context!()).expect("the app starts");
}
```

3. Allow the page to use the bridge, in `capabilities/default.json`:

```json
{ "identifier": "default", "windows": ["main", "syrup-settings"], "permissions": ["syrup:default"] }
```

The page can then use `window.syrup` and nothing else. Files, programs and other Tauri commands stay closed until your app adds their permissions.

- On phones, a bar above the page has the name of the plugin and a button for the audio and MIDI settings. The page fills the rest of the screen
- `crates/tauri-plugin-syrup/example` is a complete app
- For the microphone, iOS needs `NSMicrophoneUsageDescription` in `Info.ios.plist`, and Android needs `<uses-permission android:name="android.permission.RECORD_AUDIO" />` in its manifest. The app asks the user when they turn the input on
- If your page is always dark, set `UIUserInterfaceStyle` to `Dark` in `Info.ios.plist`, as the example does. The status bar then matches it
- To develop with a local server, give `build.devUrl` in `tauri.conf.json` the same address as `WebEditor::dev_server`
- An app with more Tauri plugins uses `tauri_plugin_syrup::init::<MyPlugin>()` instead of `run`

## Phones and Tablets

Call `phone` with the smallest size that your layout supports, in points. The window then fills the screen, in portrait and landscape. It changes nothing on computers.

**Web windows:** `WebEditor::phone((300, 240))`, then adapt the page:

```html
<meta name="viewport" content="width=device-width, initial-scale=1">
<style>
  @media (max-width: 640px) { main { flex-direction: column; } }
</style>
```

**Native windows:** `NativeEditor::phone((320, 300))`, then:

- `Theme::for_touch` makes the text and controls larger on phones and tablets
- `Panel::narrow` and `Item::narrow` place things in another way below a width
- `ScrollView::vertical` around everything keeps the rest in reach

```rust
let one = Track::Share(1.0);
let knobs = Panel::row().narrow(640.0, Panel::grid(&[one, one, one]).gap(8.0));
```

Every plugin in `examples/plugins/` works this way.

## Multi-OS Verification Strategy

SYRUP builds on `atome`'s multi-OS test harness to validate compilation and audio/codec behavior across:
- Native Windows, macOS (plus iOS cross-builds), and Linux runners
- Containerized Debian, Ubuntu, Fedora, and Alpine images with null ALSA devices and fixture generation
- Cross-builds for Windows (Wine) and Android (NDK)

## Faster Fourier Transforms

The default is `rustfft`. In our measurements it was as fast as the libraries below or faster (x86-64 with AVX2, 512 to 131,072 samples), so change it only if you measured a gain in your own plugin. Turn on one of these features:

| Feature | Library | Where to find it |
|---|---|---|
| `fft-fftw-shared` | `fftw3f`, loaded at run time | `SYRUP_FFTW_DIR` |
| `fft-fftw-static` | `fftw3f`, built into your plugin | `SYRUP_FFTW_DIR` |
| `fft-intel-mkl` | `mkl_rt`, loaded at run time, on one thread | `MKLROOT` |

The variables are not needed if the linker finds the library by itself. If you turn on several, MKL wins, then static FFTW.

**FFTW is under the GPL.** A plugin that contains it must be GPL too, unless you buy a licence. With a library loaded at run time, your installer must also install that library.

## Building the Example Plugins

`examples/plugins/` holds real plugins that show how to use SYRUP. A normal build leaves them out.

| Command | Result |
|---|---|
| `make examples` | Every example as CLAP, LV2, VST3 and an app |
| `make build-vst3 PLUGIN=compressor` | One example in one format: `clap`, `lv2`, `vst3`, `aax` or `standalone` |
| `make build-windows` | x86-64, ARM64, 32-bit and ARM64EC |
| `make build-ios` | Apps with AUv3 plugins for iPhone, iPad and the simulator. Needs a Mac |
| `make build-macos`, `make build-linux` | Both Mac processors, or the processor of this Linux computer |
| `make check-formats` | Lints SYRUP with each plugin format on its own |
| `make validate-plugins` | Checks each example with `clap-validator`, `pluginval` and, on a Mac, `auval` |

`FLAGS="--install"` also copies the results into your plugin folders. In your own project, use `cargo syrup bundle` and `cargo syrup validate`. The second one also fails if your audio code uses memory.
