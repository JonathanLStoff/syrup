# SYRUP Plugin Formats (Build & Host Matrix)

SYRUP supports both **building** plugins (`syrup-audio-plugin-client` + `syrup-cli`) and **hosting** plugins (`syrup-audio-processors-headless` built on `atome`). Multiple `AudioProcessor` instances inside a single plugin binary are supported as a first-class capability.

## Format Support Matrix

| Format | Tier | Build Target (`syrup-audio-plugin-client`) | Host Support (`syrup-audio-processors-headless`) | Notes & SDK Policy |
| --- | --- | --- | --- | --- |
| **CLAP** | Tier 1 | Yes | Yes | First-class open plugin ABI across Windows, macOS, and Linux |
| **VST3** | Tier 1 | Yes | Yes | Primary cross-platform format; optional custom SDK path override (`SYRUP_CUSTOM_VST3_SDK`) |
| **AU** | Tier 1 | Yes | Yes | macOS Audio Unit v2. See [Audio Units](#audio-units) |
| **AUv3** | Tier 1 | Yes | Yes | macOS & iOS App Extension format (`.appex`) |
| **LV2** | Tier 1 | Yes | Yes | Native cross-platform open plugin standard. See [LV2 plugins](#lv2-plugins) |
| **Standalone** | Tier 1 | Yes | N/A | Self-contained executable (`StandaloneFilterWindow`, `StandalonePluginHolder`) with Tauri v2 or native GUI across Desktop, iOS, and Android |
| **AAX** | Tier 2 (Opt-in) | Yes | No | Windows x86-64 and macOS. Built via `build.rs`/`cc` thin C++ bridge against user-supplied `SYRUP_AAX_SDK_PATH` (zero Avid files in repo), as the [AAX guide](./aax-eden-guide.md) shows; mono to 9.1.6 and Ambisonics; supports **AudioSuite offline processing**, AAX 2.10 dynamic scale factor, Pro Tools gain-reduction metering, and EUCON Page Tables |
| **ARA** | Tier 2 (Opt-in) | SDK integration hook | Yes | Audio Random Access; configure external ARA SDK path before building |
| **VST2** | Tier 2 (Opt-in) | Yes | Yes | Legacy format; requires user-supplied VST2 SDK path (`SYRUP_VST2_SDK_PATH`) |
| **Unity** | Tier 2 (Opt-in) | Yes | No | Native audio plugin target for Unity Engine |
| **LADSPA** | Tier 2 (Opt-in) | No | Yes | Linux/cross-platform host support with optional custom LADSPA include path |

The [hosting guide](./hosting.md) shows how to find, open and play plugins.

## Audio Units

Give the plugin its permanent codes, and `cargo syrup bundle --format au` makes a `.component` on a Mac:

```rust
const AU: Option<AuIds> = Some(AuIds::new(b"Manu", b"Prod"));
```

- **Codes:** the manufacturer needs a capital letter, and each of your plugins needs its own second code. Projects save both, so never change them. A plugin without codes is not exported as an Audio Unit
- **Kind:** instruments become `aumu`, note effects `aumi`, effects with MIDI input `aumf`, and other effects `aufx`. Projects save this too
- **Check:** `cargo syrup validate` runs Apple's `auval`. It sees only installed plugins, so this copies a debug build to `~/Library/Audio/Plug-Ins/Components` and leaves it there
- **Window:** the host must open the window in the same process as the plugin

## AUv3 on iPhone, iPad and Mac

An AUv3 plugin is an extension inside an app. SYRUP uses your plugin's Standalone app for this, so people can also play the plugin without a host. It uses the same codes as the Audio Unit above.

| Command | Result |
| --- | --- |
| `cargo syrup bundle --target aarch64-apple-ios` | `target/bundled/ios/<Name>.app` for devices |
| `cargo syrup bundle --target aarch64-apple-ios-sim` | `target/bundled/ios-simulator/<Name>.app` for the simulator |
| `cargo syrup bundle --format auv3` | `target/bundled/macos/<Name>.app` for this Mac |

- **Systems:** iOS 15 and macOS 11, or newer
- **Try it in the simulator:** `xcrun simctl install <device> "target/bundled/ios-simulator/<Name>.app"`
- **On a real iPhone:** sign the extension and then the app with your own Apple certificate and provisioning profiles. SYRUP signs without naming a developer, which iPhones refuse
- **Window:** a window without a phone layout is shown smaller until it fits. To fill the screen instead, make a [phone layout](./platforms.md#phones-and-tablets)

Tested in the iPhone simulator with our own host. Not yet tested on a real device or in a DAW.

## LV2 Plugins

`cargo syrup bundle --format lv2` makes a folder such as `My Gain.lv2`. It loads the plugin it just built and asks it for the text files that LV2 hosts read, so build on a computer that can run the plugin.

- **Names:** the plugin is `urn:syrup:<id>`. Hosts save this name in projects, so never change the id
- **Layouts:** LV2 ports never change, so each entry of `other_layouts` is a plugin of its own, such as "My Gain (Mono)"
- **Parameters:** each one is a control port. A bypass parameter becomes the "Enabled" port that hosts use to turn a plugin off
- **Window:** the host must share the plugin with its window (`instance-access`). Hosts that run windows in another program show their own controls instead
- **Restarts:** a parameter with `restarts` needs a host with a worker. Others use the new value the next time they start the plugin

## Hybrid WebView Compatibility Across Plugin Formats

Full `tauri::App` owns the OS event loop and is used for **Standalone** targets across all 5 platforms. Inside DAW plugin binaries (**CLAP, VST3, AU, AUv3, LV2, AAX**), SYRUP embeds Tauri's **`wry`** engine as a child view (`WebViewBuilder::new_as_child`) directly inside the host-provided native window handle:

- **Windows (CLAP / VST3 / AAX / VST2):** Child WebView2 (`WS_CHILD`) attached to host `HWND`
- **macOS (CLAP / VST3 / AU / AUv3 / AAX):** `WKWebView` attached as subview (`addSubview:`) to host `NSView`
- **iOS (AUv3):** `WKWebView` attached to extension `UIView`
- **Linux (CLAP / VST3 / LV2):** `WebKitGTK` attached to host X11 / Wayland plugin surface

Every plugin format and Standalone target speaks the exact same SYRUP Rust↔JS IPC bridge, `syrup://` binary asset protocol, and `@syrup/ui` Web Component binding layer.
