# Decisions

Every choice made for you while building SYRUP, atome and vtome.

**To change one:** type after `New answer:` and save. The agent applies it, updates the ticket and saves it as an ADR.
Leave it empty to keep the current answer. Everything else in this file is rebuilt, so only write after `New answer:`.

# Waiting for you

## Add analytics event collection

Optional usage statistics for apps, with privacy controls. *(syrup/analytics-events, testing)*

- **Who sent it:** Should each installation have a random number that a withdrawn consent deletes, and nothing from the hardware?
  - Rec: Yes. It counts installations without saying whose they are.
<!-- syrup/analytics-events Q2 -->
  - **New answer:** 
<!-- end -->

- **Where events go:** Should SYRUP post JSON to a server of the developer or a destination of their own, without support for one certain service?
  - Rec: Yes. A `Destination` for any service is a few lines.
<!-- syrup/analytics-events Q3 -->
  - **New answer:** 
<!-- end -->

## Export plugins as AUv3 app extensions

Builds Audio Unit v3 plugins for macOS and iOS. *(syrup/auv3-export, testing)*

- **iOS app shell:** Should the iOS app use SYRUP's own small UIKit shell instead of `winit`?
  - Rec: Yes. `winit` 0.30 does not support the scenes that new iOS versions need.
<!-- syrup/auv3-export Q2 -->
  - **New answer:** 
<!-- end -->

- **Oldest systems:** Should AUv3 plugins need iOS 15 and macOS 11?
  - Rec: Yes.
<!-- syrup/auv3-export Q3 -->
  - **New answer:** 
<!-- end -->

- **Signature:** Should `cargo syrup bundle` sign without naming a developer, until `cli-code-signing` adds certificates?
  - Rec: Yes. That is enough for the simulator and this Mac. A real iPhone needs a certificate.
<!-- syrup/auv3-export Q4 -->
  - **New answer:** 
<!-- end -->

- **Phone layouts:** Should a window say with `phone` that it has a phone layout, and be made smaller if it has none?
  - Rec: Yes. A desktop window stays usable that way.
<!-- syrup/auv3-export Q5 -->
  - **New answer:** 
<!-- end -->

## Make a launch video of SYRUP with the /brag skill

*(syrup/brag-launch-video, open)*

- **Which skill:** is `latent-spaces/brag` the one you mean, and may it be installed?
  - Rec: Yes, after its files have been read.
<!-- syrup/brag-launch-video Q1 -->
  - **New answer:** 
<!-- end -->

- **What the video shows:** the whole framework, or one plugin?
  - Rec: One plugin, the vocoder Sweet Talk, that sings on a Mac and on an iPhone, and ends with "made with SYRUP".
<!-- syrup/brag-launch-video Q2 -->
  - **New answer:** 
<!-- end -->

- **Music:** the skill's own music, or sound made by the SYRUP examples?
  - Rec: Sound made by the examples, so that people hear the product and no music licence is needed.
<!-- syrup/brag-launch-video Q3 -->
  - **New answer:** 
<!-- end -->

- **When:** now, or once the examples and the website are public?
  - Rec: Once they are public, so that people who see the video can try it.
<!-- syrup/brag-launch-video Q4 -->
  - **New answer:** 
<!-- end -->

- **Where it is used:** only on the website and in the README, or also in posts?
  - Rec: On the website and in the README first. The text for posts is prepared, and you post it yourself.
<!-- syrup/brag-launch-video Q5 -->
  - **New answer:** 
<!-- end -->

## Check automation and import it from DAW projects

Tests how a plugin reacts to automation, and lets it play the automation lanes of a real DAW project. *(syrup/check-automation-import, open)*

- **What pulling in means:** Should this read automation lanes from project files, so that a developer can test a plugin with real automation from a real song?
  - Rec: Yes. The other meaning, a plugin that shows its own lanes while it runs in a DAW, is not possible through the plugin formats. It could only record the values as they are played.
<!-- syrup/check-automation-import Q1 -->
  - **New answer:** 
<!-- end -->

- **First project format:** Should DAWproject come first, then REAPER, then Ableton Live?
  - Rec: Yes. DAWproject is open and covers several DAWs with one reader. REAPER is plain text. Live needs reverse engineering, and each new version can change it.
<!-- syrup/check-automation-import Q2 -->
  - **New answer:** 
<!-- end -->

- **Where the check runs:** Should `cargo syrup validate` always include the automation check, with `--automation <project file>` to add lanes from a DAW?
  - Rec: Yes. Every plugin then gets the check without more setup.
<!-- syrup/check-automation-import Q3 -->
  - **New answer:** 
<!-- end -->

- **What fails:** Should wrong values, sound that is not a number, memory use on the audio thread and results that change with the block size be errors, and clicks only a warning?
  - Rec: Yes. Some plugins jump on purpose, for example when a waveform is switched.
<!-- syrup/check-automation-import Q4 -->
  - **New answer:** 
<!-- end -->

- **Use inside apps:** Should the reader be a public part of SYRUP, so that hosts and plugins made with it can import automation too?
  - Rec: Yes. It is the same code, and plugins could offer "import automation" to their users.
<!-- syrup/check-automation-import Q5 -->
  - **New answer:** 
<!-- end -->

- **Macros:** Should the reader also bring in macro knobs, which are single knobs in a DAW that move several parameters at once, with the parameters and ranges that each one moves?
  - Rec: Yes, where the project file has them. An automated macro would otherwise look as if nothing moved.
<!-- syrup/check-automation-import Q6 -->
  - **New answer:** 
<!-- end -->

## Describe native windows to VoiceOver on iOS

Lets blind people use Rust-drawn plugin windows on iPhone and iPad. *(syrup/describe-native-windows, open)*

- **Own code:** Should SYRUP make the `UIAccessibilityElement`s itself from `Tree::access_nodes`, if AccessKit has no released iOS adapter?
  - Rec: Yes. The tree already holds everything VoiceOver needs. Use AccessKit's adapter instead if one is released by then.
<!-- syrup/describe-native-windows Q1 -->
  - **New answer:** 
<!-- end -->

## Fuzz the file, network and preset parsers

Feeds random data to the file readers to find crashes. *(syrup/fuzz-targets, testing)*

- **Example files:** Should a small program write the example files that fuzzing starts from, instead of keeping them in the repository?
  - Rec: Yes. `fuzz/src/seeds.rs` makes them with SYRUP's own writers, so they follow every change of a format.
<!-- syrup/fuzz-targets Q2 -->
  - **New answer:** 
<!-- end -->

- **Audio decoders:** Should panics inside the audio decoders be ignored while fuzzing?
  - Rec: Yes. `guarded` in `crates/syrup-audio-formats/src/read.rs` turns them into errors. Panics that get out still count, and so do memory errors, endless loops and large memory use.
<!-- syrup/fuzz-targets Q3 -->
  - **New answer:** 
<!-- end -->

- **Time:** Should the weekly run give each target 15 minutes?
  - Rec: Yes. The 11 targets run next to each other, and what they learn is kept for the next week.
<!-- syrup/fuzz-targets Q4 -->
  - **New answer:** 
<!-- end -->

## Use less memory for scripts

Scripts have no memory limit, so the engine should use little and give it back. *(syrup/javascript-memory, open)*

- **Engines for each plugin:** Should an instance make its engine only when the first script runs?
  - Rec: Yes. Most instances never run a script.
<!-- syrup/javascript-memory Q1 -->
  - **New answer:** 
<!-- end -->

## Add license keys and online unlocking

License keys and online unlocking. *(syrup/license-key-unlock, testing)*

- **License format:** Should a license be readable text with an Ed25519 signature, which can name computers, extra features and an end?
  - Rec: Yes. The product can then check it without a connection, and the same text works from a server, a file or an email.
<!-- syrup/license-key-unlock Q2 -->
  - **New answer:** 
<!-- end -->

- **Connection:** Should the unlock request refuse servers without HTTPS, except on the same computer?
  - Rec: Yes. It carries the password of the customer.
<!-- syrup/license-key-unlock Q3 -->
  - **New answer:** 
<!-- end -->

## Make a new plugin need almost no setup

A new plugin builds for every format at once, and its author writes only parameters, sound and window. *(syrup/make-new-plugin, testing)*

- **Audio Unit codes:** Should the manufacturer code come from the vendor's name and the plugin code from the plugin's id?
  - Rec: Yes. The same project always gets the same codes, and two plugins of one vendor get different ones.
<!-- syrup/make-new-plugin Q1 -->
  - **New answer:** 
<!-- end -->

- **Window:** Should React stay the default, with `--ui none` for a window made from the parameters?
  - Rec: Yes. ADR-0004 makes React the default.
<!-- syrup/make-new-plugin Q2 -->
  - **New answer:** 
<!-- end -->

## Measure how much memory plugins use

Shows how much memory each plugin and window takes, so that savings can be proven. *(syrup/memory-baseline, open)*

- **What fails the check:** Should a rise of more than 10 percent over the stored result fail the check?
  - Rec: Yes. Smaller changes come from the system and would raise false alarms.
<!-- syrup/memory-baseline Q1 -->
  - **New answer:** 
<!-- end -->

- **Which plugins:** Should it measure the Compressor, the Poly Synth and the Vocoder in release builds?
  - Rec: Yes. They cover a small effect, an instrument and a large effect.
<!-- syrup/memory-baseline Q2 -->
  - **New answer:** 
<!-- end -->

## Implement MIDI-CI in syrup-midi-ci

MIDI 2.0 devices discovering each other's abilities. *(syrup/midi-ci-protocol, testing)*

- **No ports of its own:** Should a device take and give messages and leave the MIDI ports, threads and clock to the caller?
  - Rec: Yes. The same code then works in a plugin, in an app and in a test.
<!-- syrup/midi-ci-protocol Q2 -->
  - **New answer:** 
<!-- end -->

- **Old protocol negotiation:** Should SYRUP leave out the messages that choose between MIDI 1.0 and 2.0, which MIDI-CI 1.2 dropped?
  - Rec: Yes. UMP endpoints choose the protocol now, in `ump-endpoints-hotplug`.
<!-- syrup/midi-ci-protocol Q3 -->
  - **New answer:** 
<!-- end -->

## Open native windows on 32-bit Windows

Plugins with native windows do not build for 32-bit Windows yet. Plugins with web windows do. *(syrup/native-window-win32, open)*

- **Where to fix it:** Should the fix go to the baseview project first, with a fork of ours only if they do not take it?
  - Rec: Yes. It is one line, and a fork would need care for ever.
<!-- syrup/native-window-win32 Q1 -->
  - **New answer:** 
<!-- end -->

## Add undo and redo for parameters to every plugin window

Undo and redo for a plugin's knobs, inside the plugin, in every SYRUP plugin. *(syrup/parameter-undo, open)*

- **On by default:** (a) every SYRUP plugin window has parameter undo unless the plugin turns it off; (b) a plugin turns it on, as in JUCE.
  - Rec: (a). Plugin authors get it with no work, and one setting turns it off.
<!-- syrup/parameter-undo Q1 -->
  - **New answer:** 
<!-- end -->

- **One history or several:** Should knob changes, preset loads and a plugin's own data (such as the Waveshaper curve) share one history, so that Undo always takes back the last thing done?
  - Rec: Yes. Two histories in one window make Undo hard to predict.
<!-- syrup/parameter-undo Q2 -->
  - **New answer:** 
<!-- end -->

- **Cmd/Ctrl+Z:** The plugin window could take these keys from the host. (a) Take them only while there is a step to undo or redo, and pass them on otherwise; (b) always take them; (c) never take them, and only show buttons.
  - Rec: (a). It works in the plugin's window, and the host's own undo still works when the plugin has nothing to undo.
<!-- syrup/parameter-undo Q3 -->
  - **New answer:** 
<!-- end -->

- **After the window closes:** Should the history stay until the plugin is removed, or be cleared when its window closes?
  - Rec: Keep it until the plugin is removed. It is not saved in the session. The size limit of `undo-manager` applies.
<!-- syrup/parameter-undo Q4 -->
  - **New answer:** 
<!-- end -->

- **State loaded by the host:** When the host loads a session or a preset, or its own undo sends old settings, should the plugin's history be cleared?
  - Rec: Yes. Steps from before the load would bring back values that no longer belong to the sound.
<!-- syrup/parameter-undo Q5 -->
  - **New answer:** 
<!-- end -->

## Use less memory for each plugin instance

Large projects open many instances, so each one should be small. *(syrup/plugin-instance-memory, open)*

- **Smaller buffers:** Should plugins with MIDI keep room for 4096 events in each block?
  - Rec: Yes, until the measurement shows that it matters. Lost notes are worse than 80 KB.
<!-- syrup/plugin-instance-memory Q2 -->
  - **New answer:** 
<!-- end -->

## Use less memory for sounds and samples

Instruments with many samples should load each sound once and store it small. *(syrup/sample-memory, open)*

- **16-bit storage:** Should sounds from 16-bit files stay in 16 bits in memory and be converted while they play?
  - Rec: Yes, if the measurement shows that playback stays fast enough. It halves the memory without a loss.
<!-- syrup/sample-memory Q2 -->
  - **New answer:** 
<!-- end -->

- **Streaming:** Should streaming long samples from the disk be a ticket of its own?
  - Rec: Yes. It needs reading ahead and changes how voices start.
<!-- syrup/sample-memory Q3 -->
  - **New answer:** 
<!-- end -->

## Add the headless SVG parser and renderer

Reads and draws SVG images. *(syrup/svg-renderer, testing)*

- **Effects without shapes:** Should filters, masks, patterns and pictures inside of an SVG file become pixels at the scale of the screen, while everything else stays shapes?
  - Rec: Yes. Both renderers then show the whole file, and the pixels are made again only when the size changes.
<!-- syrup/svg-renderer Q2 -->
  - **New answer:** 
<!-- end -->

- **Fonts in SVG text:** Should text use only the fonts that the app gives and Inter, and not the fonts of the computer?
  - Rec: Yes. An image then looks the same on every computer.
<!-- syrup/svg-renderer Q3 -->
  - **New answer:** 
<!-- end -->

## Build and check the Tauri shell on Android and iOS

Runs the Tauri example on a phone. *(syrup/tauri-mobile-check, in-progress)*

- **Which phone:** May an agent install the example on the phone that is connected to this computer?
  - Rec: Yes, after you say so. It is your own phone, so nothing was installed on it.
<!-- syrup/tauri-mobile-check Q1 -->
  - **New answer:** 
<!-- end -->

## Show audio and MIDI settings on phones

Lets phone users choose audio and MIDI devices. *(syrup/tauri-mobile-settings, testing)*

- **How both pages share the window:** Should an outer page with a bar show the plugin and the settings in frames?
  - Rec: Yes. The plugin page gets its true height, and it keeps its state while the settings are open.
<!-- syrup/tauri-mobile-settings Q2 -->
  - **New answer:** 
<!-- end -->

- **Status bar:** Should the space behind the status bar take the plugin's color only when the text of the bar stays readable on it?
  - Rec: Yes. Tauri cannot change the color of that text.
<!-- syrup/tauri-mobile-settings Q3 -->
  - **New answer:** 
<!-- end -->

## Use less memory for open and closed windows

Windows should share fonts and pictures, and give memory back when they close. *(syrup/window-memory, open)*

- **Closed windows:** Should a closed native window free everything, even if it then opens a little slower?
  - Rec: Yes. Most windows in a large project are closed.
<!-- syrup/window-memory Q1 -->
  - **New answer:** 
<!-- end -->

## Android AAC: output slice built from unchecked MediaCodec offset+size

*(atome/android-aac-output, open)*

- **How to handle a MediaCodec buffer whose reported offset+size exceeds the written length:** (a) clamp size to the reported buffer length (use the overlapping bytes, matches the input-side guard); (b) skip/drop that output frame entirely and continue; (c) treat it as a decode error and stop.
  - Rec: (a): clamp offset+size into the buffer bounds before building the slice, mirroring the existing input-side `size < packet.len()` check. Simplest, keeps playback going, removes the UB. "yes" = clamp.
<!-- atome/android-aac-output Q1 -->
  - **New answer:** 
<!-- end -->

## Import: cover-art size not capped before copy; unchecked AAC duration/frame-count math

*(atome/import-cover-art, open)*

- **Cap cover-art before allocation (finding 1):** Stop a huge tag-declared picture size from allocating. Options: (a) set a MetadataOptions limit so symphonia itself bounds the visual size during probe; (b) if symphonia exposes no such limit, skip reading visuals in probe and read the picture separately with an atome size cap, rejecting over N MB.
  - Rec: (a) if available, else (b): the cap must apply before/at the probe allocation, not after to_vec. Pick a sane cap (e.g. 32 MB cover art). "yes" = cap cover-art at/ before probe.
<!-- atome/import-cover-art Q1 -->
  - **New answer:** 
<!-- end -->

- **Checked duration/frame math (findings 2,3,4):** Make the AAC duration multiply, the frames_at cast, and the channel-count conversion overflow-safe. Options: (a) checked_mul/u128 for the duration, u64::try_from for frames_at (None = unknown), u16::try_from for channels (error on overflow).
  - Rec: (a): a multi-GB or hostile file should yield a clean error or 'unknown', never a panic or a wrapped wrong value. "yes" = checked math + try_from everywhere here.
<!-- atome/import-cover-art Q2 -->
  - **New answer:** 
<!-- end -->

## Import: MP4 box walk overflow, AAC priming replayed in Matroska loops, raw AAC stops at a refused frame

*(atome/import-mp4-box, open)*

- **Lost ADTS sync (item 3b):** scan forward to the next valid header, requiring a second valid header at the computed length?
  - Rec: Yes: one bad block should not end the sound, and the second header keeps junk from being decoded.
<!-- atome/import-mp4-box Q1 -->
  - **New answer:** 
<!-- end -->

## A level change during a fade-out cancels the stop

*(atome/level-change-during, open)*

- **A fade-out is final:** later level changes are ignored?
  - Rec: Yes: it is documented as a stop.
<!-- atome/level-change-during Q1 -->
  - **New answer:** 
<!-- end -->

## Output: first buffer before its gain, clock jump ahead, and sample index wrap on 32-bit

*(atome/output-first-buffer, open)*

- **Index width (item 3):** change to `u64` with the next breaking release, not now?
  - Rec: Yes: it needs 12 hours without an idle minute on a 32-bit phone.
<!-- atome/output-first-buffer Q1 -->
  - **New answer:** 
<!-- end -->

## Release 0.8.22: ship the unreleased audio fixes

*(atome/release-0-8, done)*

- **Deploy mechanism:** How should OrbitX build against this release? (a) make release v=0.8.22 + cargo publish to crates.io, then raise OrbitX Cargo.toml to 0.8.22; (b) a local [patch.crates-io] / path dep in OrbitX pointing at ../rust_libs/atome for dev builds now (breaks CI, which has no ../rust_libs), publish later; (c) commit + make release + bump Cargo.toml but owner runs cargo publish.
  - Rec: (a): a clean published release keeps CI and every machine building the same code; (b) only as a stopgap. "yes" = publish 0.8.22 and pin OrbitX to it. Owner must confirm before any publish/commit.
<!-- atome/release-0-8 Q1 -->
  - **New answer:** 
<!-- end -->

## Remote::call/process has no read timeout: a hung plugin helper blocks the audio callback forever

*(atome/remote-call-process, open)*

- **Read-timeout policy for the plugin helper IPC:** add a bounded read timeout to read_frame/Remote::call so a hung helper cannot block the caller forever. What timeout per op? Options: (a) a short per-call timeout on PROCESS (e.g. 100-250 ms, sized so a worst-case block cannot exceed one audio period's tolerance) and a longer one on LOAD/set_state (e.g. 2-5 s); (b) one timeout for all ops; (c) a deadline passed in by the caller.
  - Rec: (a): PROCESS must fail fast (it is on the realtime thread) while LOAD may legitimately take seconds. On any timeout set self.dead=true and return Err so OrbitX outputs silence and can respawn. 'yes' = (a).
<!-- atome/remote-call-process Q1 -->
  - **New answer:** 
<!-- end -->

- **Partial-frame state after a timeout:** if a PROCESS reply times out but the helper later writes the frame, the stream is desynced. Should a timed-out Remote be treated as permanently dead (requiring respawn), or try to resync by draining?
  - Rec: Treat it as dead and respawn - draining a desynced length-prefixed stream is error-prone and a hung helper is already suspect. Mark dead, let the host respawn on next use.
<!-- atome/remote-call-process Q2 -->
  - **New answer:** 
<!-- end -->

## Reverb width narrows the dry sound, not just the tail

*(atome/reverb-width-narrows, open)*

- **Existing shows with `width < 1` will sound wider after the fix:** accept that?
  - Rec: Yes: it then matches the label.
<!-- atome/reverb-width-narrows Q1 -->
  - **New answer:** 
<!-- end -->

## VST3 knob turns made while the cue is not playing are missing from the saved state

*(atome/vst3-knob-turns, open)*

- **Flush with a zero-sample block**, not one silent block? ➡️ Yes: a silent block would advance tails and could disturb a playing cue. ❓ **Q2** - **Controller-only state:** a separate ticket with a format version marker, after this one?
  - Rec: Yes: it changes saved data.
<!-- atome/vst3-knob-turns Q1 -->
  - **New answer:** 
<!-- end -->

## Bad MP4 sample tables or a zero timescale panic in release builds and kill the engine thread for every output

*(vtome/bad-mp4-sample, open)*

- **`stts` shorter than `stsz`:** play up to the last timed sample, instead of refusing the file?
  - Rec: Yes: a slightly damaged file still plays.
<!-- vtome/bad-mp4-sample Q1 -->
  - **New answer:** 
<!-- end -->

## A crafted MP4, MOV or MKV, and some valid old .mov files, hang open() forever or abort the process

*(vtome/crafted-mp4-mov, open)*

- **Matroska fix:** carry a small fork through `[patch]` and send the fix upstream, instead of wrapping the reader in a read/seek budget?
  - Rec: Yes: it fixes the cause; a budget has to be tuned for long files.
<!-- vtome/crafted-mp4-mov Q1 -->
  - **New answer:** 
<!-- end -->

## H.264 SPS parser: unchecked u32 overflow on crafted dimensions; scaler divide-by-zero

*(vtome/h-264-sps, open)*

- **Checked SPS arithmetic (findings 1,2,5):** Make the SPS/bitstream field math reject out-of-range values instead of panicking/wrapping. Options: (a) use checked_mul/checked_add (and bound ue()/se() results) in bitstream.rs, returning a decode error on overflow; (b) clamp each parsed field to a sane maximum (e.g. dimensions, bit_depth 8..=16) before use.
  - Rec: (a) with (b) for the semantically-bounded fields (bit_depth, mb counts): a crafted SPS must produce a clean decode error, never a panic or a wrong size. "yes" = checked arithmetic + field clamps in the SPS parser.
<!-- vtome/h-264-sps Q1 -->
  - **New answer:** 
<!-- end -->

- **Scaler zero/overflow (findings 3,4):** Guard shrink_plane against a zero-sized source and a >2^24-sample column. Options: (a) reject a 0 from_width/from_height at the scaler entry (and at the decode boundary) and widen the accumulator to u64; (b) only fix at the caller.
  - Rec: (a): the scaler should not divide by zero or overflow regardless of caller; use u64 sums and bail on a zero source. "yes" = zero-source guard + u64 accumulator.
<!-- vtome/h-264-sps Q2 -->
  - **New answer:** 
<!-- end -->

## Matroska and WebM seek lands mid-GOP instead of on a keyframe, and can land on nothing

*(vtome/matroska-webm-seek, open)*

- **Files using only BlockGroups (no keyframe flag):** decode from the start, instead of detecting keyframes from the bitstream?
  - Rec: Yes for now: always correct, only slow.
<!-- vtome/matroska-webm-seek Q1 -->
  - **New answer:** 
<!-- end -->

## An output wider or taller than 8192 px crashes the app, and again at every start

*(vtome/output-wider-taller, open)*

- **Oversize output:** skip only that output and list it in `skipped` with the reason, instead of clamping it to the GPU limit?
  - Rec: Yes: the other monitors still open and the user sees why.
<!-- vtome/output-wider-taller Q1 -->
  - **New answer:** 
<!-- end -->

## Release 0.3.16: ship the unreleased video fixes

*(vtome/release-0-3, done)*

- **Deploy mechanism:** Same choice as atome's release ticket — (a) make release v=0.3.16 + cargo publish, then raise OrbitX Cargo.toml to 0.3.16; (b) local [patch]/path for dev now (breaks CI); (c) owner runs cargo publish.
  - Rec: (a). "yes" = publish 0.3.16 and pin OrbitX to it. Owner must confirm before any publish/commit.
<!-- vtome/release-0-3 Q1 -->
  - **New answer:** 
<!-- end -->

# Already chosen

## Compile the AAX bridge against a local SDK

Lets SYRUP build Pro Tools plugins using the AAX SDK on your PC. *(syrup/aax-bridge-build, testing)*

- **First SDK target:** Should the bridge target SDK 2.10 first, with a compile check against the local 2.3.2 SDK for older setups?
  - Rec: Yes. Every feature in the parent ticket is then available from the start, and 2.3.2 proves the version guards work.
<!-- syrup/aax-bridge-build Q1 -->
  - **New answer:** 
<!-- end -->

- **Own bridge or Avid's helper classes:** Should the bridge copy Avid's sample wrapper or be written from scratch against the public interfaces?
  - Rec: From scratch. No Avid code then enters the repository.
<!-- syrup/aax-bridge-build Q2 -->
  - **New answer:** 
<!-- end -->

- **Building without the SDK:** What happens when the `aax` feature is on but no SDK is set?
  - Rec: The build of the plugin stops with an error that names the setting. A silent gap would only show up in Pro Tools.
<!-- syrup/aax-bridge-build Q3 -->
  - **New answer:** 
<!-- end -->

## Add AAX editors, metering and control surfaces

Shows plugin windows, meters and control-surface support inside Pro Tools. *(syrup/aax-gui-metering, in-progress)*

- **Page tables:** Should page tables be generated from parameter order by default, with an optional hand-written file?
  - Rec: Yes. Every plugin works on a control surface without extra effort.
<!-- syrup/aax-gui-metering Q1 -->
  - **New answer:** 
<!-- end -->

- **Gain reduction:** How does a plugin report gain reduction?
  - Rec: `AudioProcessor::gain_reduction` in decibels, and a flag in the descriptor so that Pro Tools knows about the meter.
<!-- syrup/aax-gui-metering Q2 -->
  - **New answer:** 
<!-- end -->

- **Getting page tables:** How does the bundler learn the parameters?
  - Rec: It loads the built plugin and asks it. `aax-page-tables` in `Cargo.toml` names a file to use instead.
<!-- syrup/aax-gui-metering Q3 -->
  - **New answer:** 
<!-- end -->

- **Session features:** Should task agents, session documents and PTSL stay in this ticket?
  - Rec: No. They are now in `aax-session-apis`.
<!-- syrup/aax-gui-metering Q4 -->
  - **New answer:** 
<!-- end -->

## Open the host's parameter menu and modifier clicks in Pro Tools

Let Pro Tools handle right clicks and modifier clicks on a control, for its automation menu. *(syrup/aax-mouse-modifiers, open)*

- **Shortcuts of Pro Tools:** Should the shortcuts of Pro Tools win over those of the plugin on a parameter control?
  - Rec: Yes. Users of Pro Tools expect the same clicks in every plugin.
<!-- syrup/aax-mouse-modifiers Q1 -->
  - **New answer:** 
<!-- end -->

## Run SYRUP processors as real-time AAX Native

Runs SYRUP plugins live on Pro Tools tracks. *(syrup/aax-realtime-native, testing)*

- **AAX identifiers:** Should the four-character manufacturer, product and plugin IDs be required in `PluginDescriptor` for AAX builds, never generated?
  - Rec: Yes. Pro Tools sessions depend on them forever.
<!-- syrup/aax-realtime-native Q1 -->
  - **New answer:** 
<!-- end -->

- **Where AAX codes live:** Should they be a compile-time `const AAX` on `Plugin` or fields of `PluginDescriptor`?
  - Rec: A constant. Wrong characters and duplicate codes are then compile errors.
<!-- syrup/aax-realtime-native Q2 -->
  - **New answer:** 
<!-- end -->

- **Bypass:** Should the wrapper save bypass with the plugin's state?
  - Rec: No. Pro Tools keeps it. Pro Tools gets a bypass button only when the plugin has a bypass parameter.
<!-- syrup/aax-realtime-native Q3 -->
  - **New answer:** 
<!-- end -->

- **Long SysEx:** Should SysEx that spans several AAX packets be joined?
  - Rec: Not yet. It is dropped for now.
<!-- syrup/aax-realtime-native Q4 -->
  - **New answer:** 
<!-- end -->

## Add Pro Tools session features to AAX plugins

*(syrup/aax-session-apis, open)*

- **First session feature:** Which one comes first: session document access, background tasks or PTSL?
  - Rec: Session document access, because tempo maps help AudioSuite effects. PTSL last, since it controls Pro Tools from outside and is not a plugin feature.
<!-- syrup/aax-session-apis Q1 -->
  - **New answer:** 
<!-- end -->

- **Shape of the API:** Should session access be an optional trait that other formats can also offer (for example from ARA), or an AAX-only type?
  - Rec: An optional trait in the headless crate, so a plugin does not depend on one format.
<!-- syrup/aax-session-apis Q2 -->
  - **New answer:** 
<!-- end -->

## Add cargo syrup aax-setup and aax-doctor

A command that checks your AAX setup and tells you how to fix it. *(syrup/aax-setup-doctor, testing)*

- **Changing the system:** Should `aax-setup` write only SYRUP's local config, and print the steps for anything outside the project?
  - Rec: Yes. SDK downloads and iLok changes need your own accounts.
<!-- syrup/aax-setup-doctor Q1 -->
  - **New answer:** 
<!-- end -->

- **Where settings live:** Where does `aax-setup` write its settings?
  - Rec: `.cargo/config.toml`, which it adds to `.gitignore`. It never overwrites an existing file.
<!-- syrup/aax-setup-doctor Q2 -->
  - **New answer:** 
<!-- end -->

## Build and sign AAX bundles in one command

Signs Pro Tools plugins with PACE in one command. *(syrup/aax-sign-bundle, testing)*

- **Default signing mode & ILM credential flow:** Should `cargo syrup bundle --format aax --sign` default to relying on the active iLok License Manager session (no `--account`/`--password` flags passed unless explicit CI env vars `SYRUP_PACE_ACCOUNT`/`SYRUP_PACE_PASSWORD` are set), and support both `--wcguid` and `--customernumber`/`--customername`/`--productname`?
  - Rec: Yes — omit `--account`/`--password` locally so ILM/OS secure storage handles auth seamlessly, read env vars only in CI, and support both `--wcguid` and direct company credentials (`--customernumber` + `--customername` + `--productname`).
<!-- syrup/aax-sign-bundle Q1 -->
  - **New answer:** 
<!-- end -->

- **Unsigned Pro Tools Developer Build mode:** Should `cargo syrup bundle --format aax` default to unsigned `.aaxplugin` bundles for fast local testing in Pro Tools Developer Build, and run PACE Eden `wraptool` when `--sign` is passed?
  - Rec: Yes — unsigned by default for rapid local Pro Tools Developer Build iteration, with `--sign` invoking PACE Eden `wraptool sign` + `wraptool verify` for release/retail Pro Tools builds.
<!-- syrup/aax-sign-bundle Q2 -->
  - **New answer:** 
<!-- end -->

- **Other formats:** Should `--sign` also sign CLAP and VST3 bundles now?
  - Rec: Only AAX for now. `cli-code-signing` covers the others.
<!-- syrup/aax-sign-bundle Q3 -->
  - **New answer:** 
<!-- end -->

## Make the widgets work with screen readers

Makes the native widgets work with screen readers. *(syrup/accessibility-hooks, testing)*

- **Accessibility crate strategy:** Should `syrup-gui-basics` delegate native screen-reader bridges (UIA, NSAccessibility, AT-SPI, Android) through `accesskit` behind SYRUP's accessibility trait?
  - Rec: Yes — use `accesskit` behind SYRUP's accessibility traits to cover Windows, macOS, Linux, iOS, and Android from one tree model.
<!-- syrup/accessibility-hooks Q1 -->
  - **New answer:** 
<!-- end -->

- **Phones:** Should VoiceOver and TalkBack on phones get their own ticket, `accessibility-phones`?
  - Rec: Yes. SYRUP has no native window on phones yet, so there is nothing to connect.
<!-- syrup/accessibility-hooks Q2 -->
  - **New answer:** 
<!-- end -->

- **Menus and lists:** Should lists tell screen readers only about the rows in view?
  - Rec: Yes. A list can have 100,000 rows. Each row says its number and how many there are, and arrow keys scroll.
<!-- syrup/accessibility-hooks Q3 -->
  - **New answer:** 
<!-- end -->

## Connect native widgets to screen readers on phones

Lets VoiceOver on iPhones and TalkBack on Android read native SYRUP windows. *(syrup/accessibility-phones, open)*

- **Android windows:** Should TalkBack wait until SYRUP has native windows on Android, because apps there use a web interface today?
  - Rec: Yes. Web pages already work with TalkBack through the system's web view.
<!-- syrup/accessibility-phones Q1 -->
  - **New answer:** 
<!-- end -->

## Add analytics event collection

Optional usage statistics for apps, with privacy controls. *(syrup/analytics-events, testing)*

- **Consent:** Should analytics send nothing until the user has agreed, instead of sending until they opt out?
  - Rec: Yes. Several privacy laws require consent first, and users trust it more.
<!-- syrup/analytics-events Q1 -->
  - **New answer:** 
<!-- end -->

## Build syrup-animation

Smooth animations for interfaces. *(syrup/animation-crate, done)*

- **Reduced motion:** Should animations follow the OS reduced-motion setting by default?
  - Rec: Yes. It is an accessibility setting, and apps can override it.
<!-- syrup/animation-crate Q1 -->
  - **New answer:** 
<!-- end -->

- **Time source:** Should animations run on the frame events of the window instead of a timer of their own?
  - Rec: Yes. They then move once for each picture, and an idle window stays asleep.
<!-- syrup/animation-crate Q2 -->
  - **New answer:** 
<!-- end -->

## Add Zip64 and safe archive extraction

Large zip files, and protection from malicious ones. *(syrup/archive-hardening, done)*

- **Unsafe entries:** Should extraction stop with an error at the first entry that escapes the target folder, instead of skipping it?
  - Rec: Yes. Such an archive is broken or hostile, and a partial result hides that.
<!-- syrup/archive-hardening Q1 -->
  - **New answer:** 
<!-- end -->

## Complete the Oboe and OpenSL ES backends in atome

Sound input and output on Android, in atome. *(syrup/atome-android-audio, open)*

- **Oboe or AAudio:** Should this bind Oboe, even though it adds C++ to Android builds, instead of calling AAudio directly from Rust?
  - Rec: Yes. ADR-0002 names Oboe as the default, and it carries fixes for many device-specific bugs.
<!-- syrup/atome-android-audio Q1 -->
  - **New answer:** 
<!-- end -->

## Complete the CoreAudio backends in atome

Sound input and output on macOS and iOS, in atome. *(syrup/atome-apple-audio, open)*

- **iOS session owner:** Should SYRUP set up the iOS audio session only in Standalone apps, and never inside an AUv3 extension?
  - Rec: Yes. In an extension, the host app owns the session.
<!-- syrup/atome-apple-audio Q1 -->
  - **New answer:** 
<!-- end -->

## Move the WAV, AIFF, Vorbis and Opus writers into atome

Moves the audio file writers from SYRUP into atome. *(syrup/atome-audio-writers, open)*

- **When to release:** Should this wait until the owner confirms the next atome release?
  - Rec: Yes. A release on crates.io cannot be removed, and SYRUP does not need the move to work.
<!-- syrup/atome-audio-writers Q1 -->
  - **New answer:** 
<!-- end -->

## Wrap atome's built-in effects for syrup-dsp

Lets SYRUP plugins use the effects atome already has. *(syrup/atome-effect-wrappers, testing)*

- **Effect count:** Should all 17 current effects be wrapped, and the "14" in the docs be corrected?
  - Rec: Yes. The docs were written against an older `atome`.
<!-- syrup/atome-effect-wrappers Q1 -->
  - **New answer:** 
<!-- end -->

## Read audio files with atome without linking an audio device library

Lets programs read audio files without the audio device library. *(syrup/atome-files-without-devices, open)*

- **Device feature:** Should atome get a `device` feature, on by default, that holds everything that needs cpal and ringbuf?
  - Rec: Yes. Existing users see no change, and file-only users drop ALSA.
<!-- syrup/atome-files-without-devices Q1 -->
  - **New answer:** 
<!-- end -->

## Complete the ALSA and JACK backends in atome

Sound input and output on Linux, in atome. *(syrup/atome-linux-audio, open)*

- **Native PipeWire:** Should a native PipeWire backend stay out of scope, relying on its ALSA and JACK compatibility?
  - Rec: Yes. The compatibility layers cover current distros, and the scope names only ALSA and JACK.
<!-- syrup/atome-linux-audio Q1 -->
  - **New answer:** 
<!-- end -->

## Complete the Windows audio backends in atome

Sound input and output on Windows, in atome. *(syrup/atome-windows-audio, open)*

- **Default Windows mode:** Should WASAPI low-latency shared mode be the default, falling back to normal shared mode when a driver refuses it?
  - Rec: Yes. Latency is lower without locking other apps out of the device.
<!-- syrup/atome-windows-audio Q1 -->
  - **New answer:** 
<!-- end -->

## Export plugins as Audio Units v2

*(syrup/au-v2-export, testing)*

- **Codes:** Where should the permanent Audio Unit codes come from?
  - Rec: `Plugin::AU`, which the developer writes, like `Plugin::AAX`. Without it the plugin is not exported as an Audio Unit. Generated codes could clash or change.
  - Current answer: `Plugin::AU`, the recommended answer, chosen by the agent under the owner's standing approval.
<!-- syrup/au-v2-export Q1 -->
  - **New answer:** 
<!-- end -->

- **Checking:** `auval` sees only installed plugins. Should `cargo syrup validate` install the plugin and leave it there?
  - Rec: Yes, and it says so.
<!-- syrup/au-v2-export Q2 -->
  - **New answer:** 
<!-- end -->

## Build AudioBuffer and AudioChannelSet

The basic containers that hold audio. *(syrup/audio-buffers-channels, done)*

- **Buffer layout:** Should `AudioBuffer` store channels separately (planar), converting to interleaved only at the `atome` boundary?
  - Rec: Yes. Plugin formats pass separate channel pointers, so processing needs no copy.
<!-- syrup/audio-buffers-channels Q1 -->
  - **New answer:** 
<!-- end -->

- **Sample types:** Should `AudioBuffer` support `f32` and `f64` only, leaving integer formats to file and device code?
  - Rec: Yes. No plugin format processes integer audio.
<!-- syrup/audio-buffers-channels Q2 -->
  - **New answer:** 
<!-- end -->

## Build AudioDeviceManager on top of atome

Lets an app pick, remember and recover its audio device. *(syrup/audio-device-manager, testing)*

- **Upstream split with `atome`:** Should ALSA, JACK, Oboe, DirectSound, OpenSL ES, duplex routing, and aggregate clock-drift compensation land directly in `atome` first (with `syrup-audio-devices` wrapping `atome`), while MIDI/UMP/MIDI-CI live in `syrup-audio-devices` & `syrup-midi-ci`?
  - Rec: Yes — push all audio device I/O, duplex, and clock-drift upgrades upstream into `atome`, and keep MIDI/UMP/MIDI-CI/OSC in `syrup-*`.
<!-- syrup/audio-device-manager Q1 -->
  - **New answer:** 
<!-- end -->

- **Lost device:** When the active device disappears, should SYRUP move to the system default, then return when the device comes back?
  - Rec: Yes. Audio keeps running and the user's choice is kept.
<!-- syrup/audio-device-manager Q2 -->
  - **New answer:** 
<!-- end -->

- **Where the streams open:** Should the device manager list devices through `atome` but open streams directly with `cpal`, the library that `atome` uses, because the `atome` output is a mixer behind a ring and adds delay?
  - Rec: Yes. It gives the shortest delay, and the same devices stay visible to both.
<!-- syrup/audio-device-manager Q3 -->
  - **New answer:** 
<!-- end -->

- **ASIO as an opt-in:** Should ASIO stay a feature of `syrup-audio-devices` only, not of the `syrup` crate, because building it needs the Steinberg SDK and LLVM?
  - Rec: Yes. Nobody should need that SDK by accident.
<!-- syrup/audio-device-manager Q4 -->
  - **New answer:** 
<!-- end -->

## Define the audio format reader, writer and manager

One common way to read and write every audio file type. *(syrup/audio-format-traits, done)*

- **Format detection:** Should the manager identify files by content first and use the extension only as a hint?
  - Rec: Yes. Wrong extensions are common in sample libraries.
<!-- syrup/audio-format-traits Q1 -->
  - **New answer:** 
<!-- end -->

- **Rust version:** Should `syrup-audio-formats` require Rust 1.97 while the plugin crates stay on 1.85?
  - Rec: Yes. `ringbuf` 0.5 (through `atome`) and `lofty` do not build on 1.85, and 1.97 is the latest stable minus 2, which is the policy in ADR-0001.
<!-- syrup/audio-format-traits Q2 -->
  - **New answer:** 
<!-- end -->

- **Damaged files:** Should a panic inside a decoder become an error, because the WAV parser that atome uses panics on some damaged files?
  - Rec: Yes. A damaged file must never close the host.
<!-- syrup/audio-format-traits Q3 -->
  - **New answer:** 
<!-- end -->

## Add the audio device selector, keyboard and app components

Device selector, piano keyboard and the root component of an audio app. *(syrup/audio-gui-widgets, done)*

- **Place of the device selector:** Should the device selector and the app root live in `syrup-audio-utils` behind a `gui` feature?
  - Rec: Yes. That crate already knows devices, and plugins do not pay for it.
<!-- syrup/audio-gui-widgets Q1 -->
  - **New answer:** 
<!-- end -->

- **Expressive keyboard:** Should one `Keyboard` widget cover both the plain and the expressive (MPE) keyboard, and send MIDI 2.0 per-note messages?
  - Rec: Yes. The synthesizer reads per-note messages, and one widget is easier to learn.
<!-- syrup/audio-gui-widgets Q2 -->
  - **New answer:** 
<!-- end -->

## Define the AudioProcessor trait

The main interface a plugin developer writes against. *(syrup/audio-processor-trait, done)*

- **Split processor and editor state:** Should the audio-thread part be a separate `Send` object from the controller that the UI and host talk to?
  - Rec: Yes. The compiler then prevents the UI from touching audio state.
<!-- syrup/audio-processor-trait Q1 -->
  - **New answer:** 
<!-- end -->

- **Double precision:** Should `f64` processing be optional, with SYRUP converting for processors that only support `f32`?
  - Rec: Yes. Most plugins stay simple, and hosts that ask for `f64` still work.
<!-- syrup/audio-processor-trait Q2 -->
  - **New answer:** 
<!-- end -->

- **Host threads:** Should `ProcessBlock` offer the host's threads, with a fallback in order on the audio thread?
  - Rec: Yes. CLAP hosts share their threads, and the code stays the same elsewhere.
<!-- syrup/audio-processor-trait Q3 -->
  - **New answer:** 
<!-- end -->

## Add offline processing and AudioSuite

Processes whole clips offline, including Pro Tools AudioSuite. *(syrup/audiosuite-processing, testing)*

- **Offline processing trait shape across formats:** Should `AudioSuite` share a single unified `OfflineAudioProcessor` trait in `syrup-audio-processors-headless` (reusable by AAX AudioSuite, ARA offline analysis, and standalone batch processing), rather than an AAX-only trait?
  - Rec: Yes — define a format-agnostic `OfflineAudioProcessor` trait in `syrup-audio-processors-headless` so one implementation powers AAX AudioSuite, ARA analysis, and CLI/batch offline rendering.
<!-- syrup/audiosuite-processing Q1 -->
  - **New answer:** 
<!-- end -->

- **AudioSuite dual-mode registration:** Should a SYRUP plugin opt into AudioSuite via `#[derive]` / descriptor flags (`aax_native: true`, `aax_audiosuite: true`, `audiosuite_analyze_pass: bool`) so a single plugin binary can export both Real-Time AAX Native and AudioSuite offline variants together?
  - Rec: Yes — let `PluginDescriptor` declare Native and/or AudioSuite (plus optional analysis pass) so one binary exports both variants cleanly in Pro Tools.
<!-- syrup/audiosuite-processing Q2 -->
  - **New answer:** 
<!-- end -->

- **Separate AudioSuite effect:** A plugin with its own offline processor needs a separate effect in the bundle, because a live effect cannot have one. Should its ID be the plugin ID plus `.offline`?
  - Rec: Yes. Both share the codes and the parameters.
<!-- syrup/audiosuite-processing Q3 -->
  - **New answer:** 
<!-- end -->

- **Longer results:** Should an offline processor be able to start its result before the clip?
  - Rec: No, it can only change the length. The result starts where the clip starts.
<!-- syrup/audiosuite-processing Q4 -->
  - **New answer:** 
<!-- end -->

- **Use outside Pro Tools:** Should the trait also work without a host?
  - Rec: Yes. `render_offline` runs it with progress and cancel.
<!-- syrup/audiosuite-processing Q5 -->
  - **New answer:** 
<!-- end -->

## Apply automation at exact sample positions

Applies host automation at the exact sample. *(syrup/automation-subblocks, done)*

- **Sub-block granularity default:** Should SYRUP's automatic block-splitting helper default to splitting on every automation breakpoint (exact sample accuracy) with an opt-in fixed control-rate quantum (e.g., 16/32 samples) for heavy filter coefficient recalculation?
  - Rec: Yes — exact sample-accurate breakpoints by default with an opt-in control-rate quantum for expensive coefficient updates.
<!-- syrup/automation-subblocks Q1 -->
  - **New answer:** 
<!-- end -->

- **Lines between points:** Should lines between VST3 automation points be straight in normalized units?
  - Rec: Yes. VST3 defines them so.
<!-- syrup/automation-subblocks Q2 -->
  - **New answer:** 
<!-- end -->

- **Limit for the split:** Should the plugin choose how often a block is split while a value moves, with no split by default?
  - Rec: Yes. Processors that read each frame then pay nothing.
<!-- syrup/automation-subblocks Q3 -->
  - **New answer:** 
<!-- end -->

## Export plugins as AUv3 app extensions

Builds Audio Unit v3 plugins for macOS and iOS. *(syrup/auv3-export, testing)*

- **Container app:** Should the container app be SYRUP's Standalone build of the same plugin?
  - Rec: Yes. Apple requires a container app, and the Standalone is already useful by itself.
<!-- syrup/auv3-export Q1 -->
  - **New answer:** 
<!-- end -->

## Add buttons, sliders, knobs, labels and combo boxes

Native buttons, sliders, knobs, labels and menus. *(syrup/basic-widgets, testing)*

- **Knob drag:** Should rotary knobs default to vertical drag, with Shift for fine adjustment?
  - Rec: Yes. This is what most plugins do.
<!-- syrup/basic-widgets Q1 -->
  - **New answer:** 
<!-- end -->

- **Double click:** Should a double click on a knob reset it, and a double click on its text open a text field?
  - Rec: Yes. Most plugins reset this way. Enter opens the text field from the keyboard.
<!-- syrup/basic-widgets Q2 -->
  - **New answer:** 
<!-- end -->

- **Space bar:** Should buttons react to Enter only, and leave the space bar to the DAW?
  - Rec: Yes. The space bar must still start playback after a click on a button.
<!-- syrup/basic-widgets Q3 -->
  - **New answer:** 
<!-- end -->

- **Values:** Should widgets work with a `Value` trait that both plain numbers and plugin parameters implement?
  - Rec: Yes. The widgets then need no knowledge of plugins, and the host still gets each gesture.
<!-- syrup/basic-widgets Q4 -->
  - **New answer:** 
<!-- end -->

- **Preset bar:** Should `syrup-audio-processors` have a ready preset bar (previous, next, list with search, favorites, save, delete, undo, A/B) for native windows?
  - Rec: Yes. Every plugin needs one.
<!-- syrup/basic-widgets Q5 -->
  - **New answer:** 
<!-- end -->

- **Ready controls:** Should `EditorLink::control(id)` pick a labelled knob, switch or menu from the kind of the parameter?
  - Rec: Yes. It is the shortest way to a complete window, and `EditorLink::value` stays for custom ones.
<!-- syrup/basic-widgets Q6 -->
  - **New answer:** 
<!-- end -->

## Explain bench results with Gemini

Optional AI explanation of a benchmark report. *(syrup/bench-gemini-summary, open)*

- **Opt-in only:** Should this run only with an explicit flag, sending the measurements but no source code or audio?
  - Rec: Yes. The bench stays usable offline, and nothing leaves the machine by accident.
<!-- syrup/bench-gemini-summary Q1 -->
  - **New answer:** 
<!-- end -->

## Measure renders and compare them with a baseline

Measures audio quality and warns when it gets worse. *(syrup/bench-measure-baseline, open)*

- **Python packages:** Should the script use `numpy` and `scipy`, listed in a requirements file beside it?
  - Rec: Yes. Hand-written FFT and peak code in plain Python would be slow and less trustworthy.
<!-- syrup/bench-measure-baseline Q1 -->
  - **New answer:** 
<!-- end -->

- **Updating a baseline:** Should a baseline change only through an explicit `--update-baseline` flag, reviewed in the commit?
  - Rec: Yes. A regression should never become the new normal silently.
<!-- syrup/bench-measure-baseline Q2 -->
  - **New answer:** 
<!-- end -->

## Render test signals through any DSP node

Renders test sounds through any audio block. *(syrup/bench-render-nodes, open)*

- **Render format:** Should renders be 32-bit float WAV, so distortion below the 24-bit floor stays measurable?
  - Rec: Yes. Integer output would add its own error to the measurement.
<!-- syrup/bench-render-nodes Q1 -->
  - **New answer:** 
<!-- end -->

## Add bidirectional text, OpenType features and a glyph cache

Right-to-left text, font features and faster text drawing. *(syrup/bidi-glyph-cache, testing)*

- **Tabular numerals:** Should numeric readouts use tabular numerals by default?
  - Rec: Yes. Meter and knob values stop jumping sideways as they change.
<!-- syrup/bidi-glyph-cache Q1 -->
  - **New answer:** 
<!-- end -->

- **Glyph cache:** Should SYRUP use the glyph outline cache of the renderer, and leave its experimental glyph atlas off?
  - Rec: Yes. Its authors do not recommend the atlas yet. A full page of text takes about 3 ms on the processor without it.
<!-- syrup/bidi-glyph-cache Q2 -->
  - **New answer:** 
<!-- end -->

- **Caret in mixed text:** Should a caret be a type of its own instead of a number?
  - Rec: Yes. Where the reading direction changes, one position in the string has two places on screen.
<!-- syrup/bidi-glyph-cache Q3 -->
  - **New answer:** 
<!-- end -->

## Embed binary assets at compile time with syrup-build

Packs images, fonts and other files into the plugin binary. *(syrup/binary-asset-embedding, done)*

- **Asset compression:** Should embedded assets be stored uncompressed by default, with per-folder compression opt-in?
  - Rec: Yes. Uncompressed data can be borrowed as `&'static [u8]` with no startup cost. Large web bundles can opt in.
<!-- syrup/binary-asset-embedding Q1 -->
  - **New answer:** 
<!-- end -->

- **Marking compressed files:** Should compressed files keep their list and get `gz:` before the name, instead of a second list type?
  - Rec: Yes. Existing code keeps working.
<!-- syrup/binary-asset-embedding Q2 -->
  - **New answer:** 
<!-- end -->

## Add fast shadows and blurs

Fast shadows and blurs. *(syrup/blur-shadow-effects, open)*

- **CPU blur:** Should the CPU version use a fast approximation (three box passes) instead of a true Gaussian?
  - Rec: Yes. The difference is hard to see, and cost no longer grows with radius.
<!-- syrup/blur-shadow-effects Q1 -->
  - **New answer:** 
<!-- end -->

## Add the 2D physics crate

2D physics for interfaces and games. *(syrup/box2d-physics, open)*

- **Box2D backend implementation:** Should `syrup-box2d` wrap pure-Rust `rapier2d` with a Box2D-compatible facade API (avoiding C++ build requirements on all 5 platforms) or bind upstream C/C++ Box2D v3?
  - Rec: Wrap Box2D v3 (C99) behind an optional C-FFI backend or pure-Rust `rapier2d` facade — recommend pure-Rust `rapier2d` default with an optional `box2d-c` feature if exact C Box2D determinism is required.
<!-- syrup/box2d-physics Q1 -->
  - **New answer:** 
<!-- end -->

- **Contacts:** Should a world list its contacts after each step (`World::events`), instead of calling a function of yours during the step?
  - Rec: Yes. The code may then change the world at once. Box2D 3 works the same way. Only `set_filter`, which decides what may touch, is a function that runs during the step.
  - Current answer: yes, chosen by the agent.
<!-- syrup/box2d-physics Q2 -->
  - **New answer:** 
<!-- end -->

- **Joints left out:** Should gears, pulleys and the `box2d-c` feature wait until someone needs them?
  - Rec: Yes. Rapier has no gears and pulleys, and Box2D 3 dropped them as well. The first answer asks for `box2d-c` only if results must be the same as in Box2D.
  - Current answer: yes, chosen by the agent.
<!-- syrup/box2d-physics Q3 -->
  - **New answer:** 
<!-- end -->

## Capture camera video in vtome

Live camera video, in vtome. *(syrup/camera-capture, open)*

- **Upstream camera capture into `vtome`:** Should cross-platform camera capture live in `vtome` (exposed through `syrup-video`) or exclusively inside `syrup-video`?
  - Rec: Upstream camera capture into `vtome` so both `vtome` and `syrup-video` share one frame/surface pipeline.
<!-- syrup/camera-capture Q1 -->
  - **New answer:** 
<!-- end -->

## Check every crate on all five platforms in CI

Checks every change on every platform automatically. *(syrup/ci-platform-matrix, in-progress)*

- **When CI runs:** Should pull requests run Windows, macOS and Linux checks, with iOS, Android and the distro containers on pushes to `main` and manual runs?
  - Rec: Yes. Pull requests stay quick and the full matrix still runs before a release.
<!-- syrup/ci-platform-matrix Q1 -->
  - **New answer:** 
<!-- end -->

- **Processor support:** Should every desktop and mobile platform support both ARM64 and 64-bit x86, with 32-bit x86 only on Windows, and 64-bit x86 on iOS only in the simulator?
  - Rec: Yes. You asked for ARM64 and x86 on all platforms. No current Mac, iPhone or major Linux DAW runs 32-bit x86, and Apple ships no x86 iPhone.
<!-- syrup/ci-platform-matrix Q2 -->
  - **New answer:** 
<!-- end -->

- **Runners:** Should the checks run on real ARM64 machines for Windows, macOS and Linux as well as x86?
  - Rec: Yes. GitHub offers all three, and a real machine finds more than a cross-build.
<!-- syrup/ci-platform-matrix Q3 -->
  - **New answer:** 
<!-- end -->

## Export plugins as CLAP

Builds CLAP plugins. *(syrup/clap-export, testing)*

- **CLAP first:** Should CLAP be the first format finished, setting the pattern for the rest?
  - Rec: Yes. It is the simplest C interface and can be validated on this PC.
<!-- syrup/clap-export Q1 -->
  - **New answer:** 
<!-- end -->

## Build the cargo syrup bundler and its configuration

One command that packages a plugin for every format. *(syrup/cli-bundler-config, in-progress)*

- **CLI packaging config format:** Should `syrup-cli` read plugin bundle metadata (bundle ID, vendor, categories, format list, icons, macOS/iOS entitlements) from `[package.metadata.syrup]` in `Cargo.toml` rather than a separate project file?
  - Rec: Yes — store all bundle metadata in `[package.metadata.syrup]` inside `Cargo.toml` so Cargo remains the single source of truth.
<!-- syrup/cli-bundler-config Q1 -->
  - **New answer:** 
<!-- end -->

- **Install destination:** Should `cargo syrup bundle` write only to `target/bundled/`, with an explicit `--install` flag to copy into the system plugin folders?
  - Rec: Yes. A build should not change what a DAW loads unless asked.
<!-- syrup/cli-bundler-config Q2 -->
  - **New answer:** 
<!-- end -->

- **One VST3 for several processors:** Should `cargo syrup bundle` put x86 and ARM64 for one system into a single VST3, and make one CLAP file for each?
  - Rec: Yes. VST3 bundles are made for this. CLAP has no such bundle on Windows and Linux.
<!-- syrup/cli-bundler-config Q3 -->
  - **New answer:** 
<!-- end -->

- **Per-user install:** Should `--install` use the plugin folders of the current user instead of the shared system folders?
  - Rec: Yes. It needs no administrator rights, and DAWs that follow the CLAP and VST3 rules look there.
<!-- syrup/cli-bundler-config Q4 -->
  - **New answer:** 
<!-- end -->

## Sign and notarize bundles from cargo syrup

Signs and notarizes plugins so systems trust them. *(syrup/cli-code-signing, open)*

- **Code signing & notarization hooks:** Should `syrup-cli` support opt-in ad-hoc signing by default (for local DAW testing on Apple Silicon/AUv3) plus environment-driven Developer ID / Authenticode signing for release builds?
  - Rec: Yes — ad-hoc sign local macOS/iOS bundles by default so DAWs load dev builds immediately, with full signing flags for CI releases.
<!-- syrup/cli-code-signing Q1 -->
  - **New answer:** 
<!-- end -->

## Add cargo syrup new with a React template

One command that creates a working plugin with a React window. *(syrup/cli-new-project, done)*

- **Build tool:** Should the template use Vite with TypeScript?
  - Rec: Yes. It is Tauri's default for React too, so standalone apps can share the project.
<!-- syrup/cli-new-project Q1 -->
  - **New answer:** 
<!-- end -->

- **Where SYRUP comes from:** Should new projects use the SYRUP repository on GitHub until SYRUP is on crates.io, with `--syrup-path` for a local copy?
  - Rec: Yes. It needs no published release.
<!-- syrup/cli-new-project Q2 -->
  - **New answer:** 
<!-- end -->

## Build the Component tree, input and focus

The base for native interfaces: layout tree, mouse, keyboard and focus. *(syrup/component-tree-input, testing)*

- **Component ownership:** Should the tree own its components and give out lightweight IDs, instead of `Rc<RefCell<...>>` references?
  - Rec: Yes. IDs avoid borrow panics and reference cycles, which matter in a DAW process.
<!-- syrup/component-tree-input Q1 -->
  - **New answer:** 
<!-- end -->

- **Changing other components:** While a component handles an event, should it be taken out of the tree so that it can change all other components?
  - Rec: Yes. Rust allows it without locks or `RefCell`, and a panic in one component leaves the tree working.
<!-- syrup/component-tree-input Q2 -->
  - **New answer:** 
<!-- end -->

- **Unhandled keys:** Should keys that no component wants, except Tab, be reported as unused, so that the DAW gets them?
  - Rec: Yes. The space bar then still starts playback.
<!-- syrup/component-tree-input Q3 -->
  - **New answer:** 
<!-- end -->

## Write FLAC, Ogg Vorbis and Opus files

Writes FLAC, Ogg Vorbis and Opus files. *(syrup/compressed-audio-formats, done)*

- **C encoders:** Should Vorbis and Opus writing use the reference C libraries behind opt-in features, keeping default builds C-free?
  - Rec: Yes. The reference encoders give the best quality, and only users who write these formats need a C compiler.
<!-- syrup/compressed-audio-formats Q1 -->
  - **New answer:** 
<!-- end -->

- **Opus decoder:** Should SYRUP decode Opus with its own Ogg reader and libopus, not with `import-opus`, which stops at two channels?
  - Rec: Yes. It reads up to 7.1 and needs no newer Rust.
<!-- syrup/compressed-audio-formats Q2 -->
  - **New answer:** 
<!-- end -->

- **Opus sample rates:** Should writing Opus fail with a clear message for rates that Opus does not have, such as 44.1 kHz?
  - Rec: Yes. Resampling changes the sound, so the caller decides how to do it.
<!-- syrup/compressed-audio-formats Q3 -->
  - **New answer:** 
<!-- end -->

## Read and write zip and gzip archives in syrup-core

Reads and writes zip and gzip files. *(syrup/core-archives, done)*

- **Archive crates:** Should this wrap the `zip` and `flate2` crates with the pure-Rust deflate backend?
  - Rec: Yes. No C toolchain is needed on any platform.
<!-- syrup/core-archives Q1 -->
  - **New answer:** 
<!-- end -->

## Build syrup-core files, threads, logging and diagnostics

Files, threads, logging and other basics. *(syrup/core-foundation, done)*

- **Standard library first:** Should `syrup-core` re-use `std` types (`String`, `Vec`, `Path`, `std::thread`) and add only what `std` lacks, instead of wrapping them in SYRUP types?
  - Rec: Yes. There is less code to maintain, and it works with every other Rust crate.
<!-- syrup/core-foundation Q1 -->
  - **New answer:** 
<!-- end -->

- **Machine ID privacy:** Should the machine ID be exposed only as a salted hash, with a per-product salt?
  - Rec: Yes. Licensing still works, and the raw hardware identifier never leaves the machine.
<!-- syrup/core-foundation Q2 -->
  - **New answer:** 
<!-- end -->

## Add the syrup-core HTTP client

Web requests and downloads. *(syrup/core-http-client, testing)*

- **Async runtime posture for `syrup-core` HTTP/I/O:** Should `syrup-core` networking stay synchronous/thread-based by default (matching `atome`'s no-async-runtime design, e.g. `ureq` + optional Linux `libcurl` feature) with an optional `async` adapter feature, or require Tokio?
  - Rec: Keep `syrup-core` synchronous by default with zero mandatory async runtime (matching `atome`), plus an opt-in `libcurl` Linux transport feature.
<!-- syrup/core-http-client Q1 -->
  - **New answer:** 
<!-- end -->

- **Encryption library:** Should HTTPS use the default library of rustls (aws-lc) instead of ring?
  - Rec: Yes. rustls has marked ring as outdated because it lacks protection against future quantum computers. The cost is that 32-bit Windows builds need NASM and CMake.
<!-- syrup/core-http-client Q2 -->
  - **New answer:** 
<!-- end -->

- **libcurl on macOS:** Should the `libcurl` feature also work on macOS, where the system has the library too?
  - Rec: Yes. It costs nothing, and its tests then run on Macs. On other systems the feature has no effect.
  - Current answer: yes, chosen by the agent.
<!-- syrup/core-http-client Q3 -->
  - **New answer:** 
<!-- end -->

## Parse and write JSON and XML in syrup-core

Reads and writes JSON and XML. *(syrup/core-json-xml, done)*

- **Parser crates:** Should this use `serde_json` for JSON and `quick-xml` for XML instead of in-house parsers?
  - Rec: Yes. ADR-0001 allows permissively licensed crates behind SYRUP APIs, and mature parsers are safer.
<!-- syrup/core-json-xml Q1 -->
  - **New answer:** 
<!-- end -->

## Add cryptographic primitives

Encryption and signature tools, mainly for licensing. *(syrup/crypto-primitives, testing)*

- **Legacy crypto guardrails:** Should Blowfish and MD5 live strictly behind the opt-in `legacy-crypto` Cargo feature with deprecation/non-security doc notes while RSA and SHA-2 remain enabled by default in `syrup-cryptography`?
  - Rec: Yes — gate Blowfish and MD5 behind `legacy-crypto` so modern consumers cannot accidentally pull insecure primitives.
<!-- syrup/crypto-primitives Q1 -->
  - **New answer:** 
<!-- end -->

- **Crypto crates:** Should this wrap the RustCrypto and `ed25519-dalek` crates instead of new implementations?
  - Rec: Yes. Hand-written cryptography is a security risk.
<!-- syrup/crypto-primitives Q2 -->
  - **New answer:** 
<!-- end -->

## Add declarative layouts, stylesheets and hot reload

Describes native interfaces with stylesheets and reloads them live. *(syrup/declarative-ui-styles, open)*

- **CSS subset:** Should stylesheets support a documented CSS subset (classes, states, variables, flex and grid) and report unknown properties as errors?
  - Rec: Yes. Full CSS is a browser's job, and silent failures are hard to debug.
<!-- syrup/declarative-ui-styles Q1 -->
  - **New answer:** 
<!-- end -->

## Add the derive(Params) macro

Declares plugin parameters with one line on a struct. *(syrup/derive-params-macro, done)*

- **Missing ID:** Should the macro refuse to compile when a parameter has no explicit ID, instead of using the field name?
  - Rec: Yes. Renaming a field would otherwise break saved sessions.
<!-- syrup/derive-params-macro Q1 -->
  - **New answer:** 
<!-- end -->

- **Host menus:** Should the web controls open the host's menu on a right click without any code by the author?
  - Rec: Yes. Players expect it, and an author can still call it by hand.
<!-- syrup/derive-params-macro Q2 -->
  - **New answer:** 
<!-- end -->

## Deploy the docs site and API reference to GitHub Pages

Publishes the documentation website. *(syrup/docs-pages-deploy, open)*

- **Custom domain vs. default GitHub Pages URL:** Should GitHub Pages deploy to the default `https://jonathanlstoff.github.io/syrup/` URL initially, or configure a custom domain `CNAME` right away?
  - Rec: Start with the default `https://jonathanlstoff.github.io/syrup/` URL (easy to add a custom `CNAME` later).
<!-- syrup/docs-pages-deploy Q1 -->
  - **New answer:** 
<!-- end -->

## Build the documentation site from docs/

Builds the documentation website. *(syrup/docs-site-generator, testing)*

- **Documentation site generator:** Should SYRUP use **Astro Starlight** (rich modern UI, search, dark/light mode, and native support for embedding live interactive `@syrup/ui` Web Component demos) or **`mdBook`** (pure Rust, zero Node dependency, simpler prose-only layout)?
  - Rec: **Astro Starlight** so the docs site looks polished out of the box and can embed live interactive `@syrup/ui` knobs/meters/scopes directly in the guides alongside linked `cargo doc` API reference under `/api/`.
<!-- syrup/docs-site-generator Q1 -->
  - **New answer:** 
<!-- end -->

## Add dynamics processors and delay lines

Compressor, limiter, gate, expander and delay. *(syrup/dsp-dynamics-delay, done)*

- **Stereo linking:** Should dynamics processors link channels by default, with an adjustable link amount?
  - Rec: Yes. Unlinked compression moves the stereo image.
<!-- syrup/dsp-dynamics-delay Q1 -->
  - **New answer:** 
<!-- end -->

## Add IIR and FIR filters

Standard audio filters. *(syrup/dsp-filters, done)*

- **Biquad form:** Should biquads use transposed direct form II with `f64` state, even when audio is `f32`?
  - Rec: Yes. Low-frequency filters at high sample rates are inaccurate with `f32` state.
<!-- syrup/dsp-filters Q1 -->
  - **New answer:** 
<!-- end -->

## Add oscillators, waveshaping and the phaser block

Oscillators, wave shaping and phaser. *(syrup/dsp-oscillators-phaser, done)*

- **Band limiting:** Should the built-in saw, square and triangle be band-limited by default?
  - Rec: Yes. Aliasing-free shapes are what users expect, and the callback form still allows raw waves.
<!-- syrup/dsp-oscillators-phaser Q1 -->
  - **New answer:** 
<!-- end -->

## Add 2x to 16x oversampling

Runs effects at a higher rate to avoid harsh artifacts. *(syrup/dsp-oversampling, done)*

- **Default filter:** Should FIR (linear phase) be the default, with IIR as the low-latency choice?
  - Rec: Yes. It keeps the phase intact for dry/wet mixing.
<!-- syrup/dsp-oversampling Q1 -->
  - **New answer:** 
<!-- end -->

## Build the syrup-dsp processing architecture

How audio blocks connect into a chain. *(syrup/dsp-process-context, done)*

- **Variable block sizes:** Should every DSP block accept any block size up to the prepared maximum, including zero samples?
  - Rec: Yes. Hosts send such blocks, and assuming a fixed size is a common crash cause.
<!-- syrup/dsp-process-context Q1 -->
  - **New answer:** 
<!-- end -->

## Add duplex I/O with clock drift correction to atome

Records and plays on different devices without drifting apart, in atome. *(syrup/duplex-clock-drift, in-progress)*

- **When to resample:** Should drift correction run only when input and output use different clocks?
  - Rec: Yes. A single interface needs no resampling and keeps bit-exact audio.
<!-- syrup/duplex-clock-drift Q1 -->
  - **New answer:** 
<!-- end -->

- **Drift correction in SYRUP first:** Should SYRUP keep its own working drift correction until `atome` has the same, because every `atome` release is final?
  - Rec: Yes. Apps work today, and the code can move without a change for users.
<!-- syrup/duplex-clock-drift Q2 -->
  - **New answer:** 
<!-- end -->

## Add message-thread and high-resolution timers

Repeating timers for interfaces and precise background work. *(syrup/event-timers, done)*

- **Shared timer thread:** Should all high-resolution timers in a process share one thread, with a dedicated thread as an option?
  - Rec: Yes. A session with many plugin instances should not create a thread for each one.
<!-- syrup/event-timers Q1 -->
  - **New answer:** 
<!-- end -->

## Build the Stereo Chorus & Flanger audio engine

The sound part of the Stereo Chorus & Flanger example plugin. *(syrup/example-chorus-flanger-dsp, testing)*

- **Through-zero flanging support:** Should the flanger mode include true through-zero delay offset (with small reported latency) in addition to classic zero-latency flanging?
  - Rec: Yes — provide classic zero-latency flanging by default plus a Through-Zero toggle that reports its fixed delay offset to the host.
<!-- syrup/example-chorus-flanger-dsp Q1 -->
  - **New answer:** 
<!-- end -->

- **Tempo-synced LFO:** Should a synced LFO lock its phase to the song position, so every playback sounds the same?
  - Rec: Yes. Bounces then match what was heard.
<!-- syrup/example-chorus-flanger-dsp Q2 -->
  - **New answer:** 
<!-- end -->

- **Voices and stereo:** Should the voice count be shared between left and right, so 4 voices means 2 on each side?
  - Rec: Yes. The voices then stay evenly spread at every stereo setting.
<!-- syrup/example-chorus-flanger-dsp Q3 -->
  - **New answer:** 
<!-- end -->

- **Through-zero delay:** Should through-zero mode hold the dry signal back by a fixed 5 ms?
  - Rec: Yes. It is long enough for a deep sweep and short enough to play along with.
<!-- syrup/example-chorus-flanger-dsp Q4 -->
  - **New answer:** 
<!-- end -->

## Build the Stereo Chorus & Flanger interface and bundles

The window and installable files of the Stereo Chorus & Flanger example plugin. *(syrup/example-chorus-flanger-ui, in-progress)*

- **Voice display:** Should the LFO view show one moving dot per chorus voice?
  - Rec: Yes. It shows what the voice count does.
<!-- syrup/example-chorus-flanger-ui Q1 -->
  - **New answer:** 
<!-- end -->

## Build the Compressor audio engine

The sound part of the Compressor example plugin. *(syrup/example-compressor-dsp, testing)*

- **Compressor topology modes:** Should the example ship a single clean VCA mode or include switchable VCA / Optical / FET detector curves?
  - Rec: Ship a clean VCA mode plus a selectable Optical soft-knee mode so the preset bar and selector attachment are both demonstrated without bloating the example.
<!-- syrup/example-compressor-dsp Q1 -->
  - **New answer:** 
<!-- end -->

- **Feedback:** Should the optical style be the one that measures its own output, instead of a separate feedback switch?
  - Rec: Yes. Optical compressors work that way, and one control stays easy to understand.
<!-- syrup/example-compressor-dsp Q2 -->
  - **New answer:** 
<!-- end -->

## Build the Compressor interface and bundles

The window and installable files of the Compressor example plugin. *(syrup/example-compressor-ui, in-progress)*

- **Transfer curve editing:** Should the transfer curve be draggable for threshold and ratio, not only a display?
  - Rec: Yes. It shows two-way binding between a custom web control and parameters.
<!-- syrup/example-compressor-ui Q1 -->
  - **New answer:** 
<!-- end -->

## Build the True-Peak Limiter & Noise Gate audio engine

The sound part of the True-Peak Limiter & Noise Gate example plugin. *(syrup/example-limiter-gate-dsp, testing)*

- **Default lookahead latency:** Should lookahead default to `2.0 ms` (with a zero-latency mode toggle for live tracking) and dynamically report sample latency to the DAW host?
  - Rec: Yes — default to `2.0 ms` lookahead with a zero-latency live toggle that updates host latency reporting cleanly.
<!-- syrup/example-limiter-gate-dsp Q1 -->
  - **New answer:** 
<!-- end -->

- **Order:** Should the gate run before the limiter?
  - Rec: Yes. The limiter must be last to guarantee the ceiling.
<!-- syrup/example-limiter-gate-dsp Q2 -->
  - **New answer:** 
<!-- end -->

- **True peak in live mode:** The live mode has no delay, so it can only limit sample values, not the level between samples. Is that acceptable?
  - Rec: Yes. True-peak limiting needs lookahead, and the switch is named "No latency".
<!-- syrup/example-limiter-gate-dsp Q3 -->
  - **New answer:** 
<!-- end -->

## Build the True-Peak Limiter & Noise Gate interface and bundles

The window and installable files of the True-Peak Limiter & Noise Gate example plugin. *(syrup/example-limiter-gate-ui, in-progress)*

- **Trace length:** Should the gain-reduction trace show the last 5 seconds by default?
  - Rec: Yes. It is long enough to see release behavior.
<!-- syrup/example-limiter-gate-ui Q1 -->
  - **New answer:** 
<!-- end -->

## Build the MIDI Arpeggiator & Chord Generator audio engine

The sound part of the MIDI Arpeggiator & Chord Generator example plugin. *(syrup/example-midi-arpeggiator-dsp, open)*

- **Host stopped:** When the DAW transport is stopped, should the arpeggiator still run on its own clock at the last known tempo?
  - Rec: Yes. Players expect it to respond while the song is stopped.
<!-- syrup/example-midi-arpeggiator-dsp Q1 -->
  - **New answer:** 
<!-- end -->

## Build the MIDI Arpeggiator & Chord Generator interface and bundles

The window and installable files of the MIDI Arpeggiator & Chord Generator example plugin. *(syrup/example-midi-arpeggiator-ui, open)*

- **Standalone MIDI preview synth:** When running as a Standalone app (no DAW synth downstream), should the arpeggiator include an optional internal test-tone synth toggle in addition to hardware/virtual MIDI output?
  - Rec: Yes — route MIDI to selected output devices and include an opt-in internal sine/pluck preview toggle for quick standalone testing.
<!-- syrup/example-midi-arpeggiator-ui Q1 -->
  - **New answer:** 
<!-- end -->

## Build the Analog-Modeled Multimode Filter audio engine

The sound part of the Analog-Modeled Multimode Filter example plugin. *(syrup/example-multimode-filter-dsp, testing)*

- **Self-oscillation safety:** Should resonance allow musical self-oscillation bounded by an internal soft-clipper so extreme settings never blow up to NaN/Inf?
  - Rec: Yes — permit controlled self-oscillation with soft saturation and `snapToZero` protection.
<!-- syrup/example-multimode-filter-dsp Q1 -->
  - **New answer:** 
<!-- end -->

- **Filter switching:** Should changing the filter type crossfade briefly to avoid a click?
  - Rec: Yes. The type can then be automated.
<!-- syrup/example-multimode-filter-dsp Q2 -->
  - **New answer:** 
<!-- end -->

## Build the Analog-Modeled Multimode Filter interface and bundles

The window and installable files of the Analog-Modeled Multimode Filter example plugin. *(syrup/example-multimode-filter-ui, open)*

- **XY pad axes:** Should the pad be fixed to cutoff across and resonance up?
  - Rec: Yes. That is the common layout, and it matches the curve behind it.
<!-- syrup/example-multimode-filter-ui Q1 -->
  - **New answer:** 
<!-- end -->

## Build the Multi-Sample Instrument Sampler audio engine

The sound part of the Multi-Sample Instrument Sampler example plugin. *(syrup/example-multisampler-dsp, open)*

- **Sample memory loading strategy:** Should samples load into pre-decoded RAM buffers on a background thread (swapped atomically into voices) rather than disk streaming for this example?
  - Rec: Yes — background-thread RAM loading with atomic voice-table swap keeps the example clean and strictly RT-safe.
<!-- syrup/example-multisampler-dsp Q1 -->
  - **New answer:** 
<!-- end -->

- **Samples in sessions:** Should a saved session store sample paths plus a content hash, not the audio itself?
  - Rec: Yes. Projects stay small, and moved files can be found again.
<!-- syrup/example-multisampler-dsp Q2 -->
  - **New answer:** 
<!-- end -->

## Build the Multi-Sample Instrument Sampler interface and bundles

The window and installable files of the Multi-Sample Instrument Sampler example plugin. *(syrup/example-multisampler-ui, open)*

- **Dropping several files:** When several files are dropped, should they map automatically by note names in the file names, else one key each?
  - Rec: Yes. Most libraries can be loaded without manual mapping.
<!-- syrup/example-multisampler-ui Q1 -->
  - **New answer:** 
<!-- end -->

## Build the Multi-Band Parametric EQ audio engine

The sound part of the Multi-Band Parametric EQ example plugin. *(syrup/example-parametric-eq-dsp, testing)*

- **Phase mode:** Should the EQ be minimum phase only, with no linear-phase mode?
  - Rec: Yes. It keeps zero latency and a clear example.
<!-- syrup/example-parametric-eq-dsp Q1 -->
  - **New answer:** 
<!-- end -->

- **Cut filters:** Should the low and high cuts always be Butterworth filters, without a Q control?
  - Rec: Yes. They stay flat up to the cut at every slope.
<!-- syrup/example-parametric-eq-dsp Q2 -->
  - **New answer:** 
<!-- end -->

## Build the Multi-Band Parametric EQ interface and bundles

The window and installable files of the Multi-Band Parametric EQ example plugin. *(syrup/example-parametric-eq-ui, in-progress)*

- **Spectrum analyzer resolution:** Should the EQ overlay default to a 4096-point Hann-windowed FFT with 3 dB/oct pink tilt and configurable decay/freeze?
  - Rec: Yes — 4096-point Hann FFT with 3 dB/oct tilt and a freeze toggle streamed over the binary telemetry channel.
<!-- syrup/example-parametric-eq-ui Q1 -->
  - **New answer:** 
<!-- end -->

- **Solo:** Should solo work only while the window is open, and never be saved in the session?
  - Rec: Yes. Nobody can then export a song with one band soloed by accident.
<!-- syrup/example-parametric-eq-ui Q2 -->
  - **New answer:** 
<!-- end -->

## Build the Multi-Stage All-Pass Phaser audio engine

The sound part of the Multi-Stage All-Pass Phaser example plugin. *(syrup/example-phaser-dsp, testing)*

- **LFO waveform set:** Should the phaser LFO support Sine, Triangle, Sample-and-Hold, and Barberpole (endless sweep) modes?
  - Rec: Yes — support Sine, Triangle, and Sample-and-Hold in v1 (keeping Barberpole optional if extra all-pass stages are added later).
<!-- syrup/example-phaser-dsp Q1 -->
  - **New answer:** 
<!-- end -->

- **Changing stages:** Should the effect fade out and in for 10 ms when the number of stages changes?
  - Rec: Yes. It avoids a click.
<!-- syrup/example-phaser-dsp Q2 -->
  - **New answer:** 
<!-- end -->

## Build the Multi-Stage All-Pass Phaser interface and bundles

The window and installable files of the Multi-Stage All-Pass Phaser example plugin. *(syrup/example-phaser-ui, in-progress)*

- **Notch display:** Should the display show the real frequency response of the current stages, not a decorative animation?
  - Rec: Yes. It helps users hear and see the same thing.
<!-- syrup/example-phaser-ui Q1 -->
  - **New answer:** 
<!-- end -->

- **Two curves:** Should the window show the response of the right channel as a second, paler curve?
  - Rec: Yes. The stereo offset is then visible.
<!-- syrup/example-phaser-ui Q2 -->
  - **New answer:** 
<!-- end -->

## Build the Polyphonic MPE Subtractive Synth audio engine

The sound part of the Polyphonic MPE Subtractive Synth example plugin. *(syrup/example-poly-synth-dsp, in-progress)*

- **Polyphonic modulation in CLAP:** Should the synth wire per-voice filter cutoff and pitch directly to CLAP polyphonic modulation in addition to MPE and MIDI 2.0 per-note controllers?
  - Rec: Yes — support CLAP polyphonic modulation alongside MPE and MIDI 2.0 UMP so all modern expressive note protocols work out of the box.
<!-- syrup/example-poly-synth-dsp Q1 -->
  - **New answer:** 
<!-- end -->

- **Modulation routing:** Should modulation use a fixed set of routes with depth knobs, not a free matrix?
  - Rec: Yes. The example stays readable.
<!-- syrup/example-poly-synth-dsp Q2 -->
  - **New answer:** 
<!-- end -->

- **MPE switch:** Should MPE be off at first, with a switch, while controllers can also turn it on themselves?
  - Rec: Yes. Ordinary keyboards then work without setup.
<!-- syrup/example-poly-synth-dsp Q3 -->
  - **New answer:** 
<!-- end -->

- **Echo time:** Should the echo always follow the song tempo, with note lengths instead of milliseconds?
  - Rec: Yes. It keeps the synth simple. The delay example has free times.
<!-- syrup/example-poly-synth-dsp Q4 -->
  - **New answer:** 
<!-- end -->

- **Touch:** Should finger pressure and slide move the filter together, with one depth knob?
  - Rec: Yes. One knob is enough for an example.
<!-- syrup/example-poly-synth-dsp Q5 -->
  - **New answer:** 
<!-- end -->

## Build the Polyphonic MPE Subtractive Synth interface and bundles

The window and installable files of the Polyphonic MPE Subtractive Synth example plugin. *(syrup/example-poly-synth-ui, in-progress)*

- **Panel layout:** Should the whole synth fit on one page with no tabs?
  - Rec: Yes. It shows every component at once.
<!-- syrup/example-poly-synth-ui Q1 -->
  - **New answer:** 
<!-- end -->

## Build the Algorithmic & Convolution Reverb audio engine

The sound part of the Algorithmic & Convolution Reverb example plugin. *(syrup/example-reverb-dsp, testing)*

- **Bundled factory impulse responses:** Should the plugin embed 3 small royalty-free synthesized IRs (Room, Hall, Plate) via `syrup-build` `BinaryData` so convolution works immediately out of the box?
  - Rec: Yes — embed 3 compact procedural/royalty-free IRs via `BinaryData` plus custom user IR file loading.
<!-- syrup/example-reverb-dsp Q1 -->
  - **New answer:** 
<!-- end -->

- **IR in sessions:** Should a loaded impulse response be stored inside the session when it is under 5 MB, and as a path otherwise?
  - Rec: Yes. Most sessions then move between computers without missing files.
<!-- syrup/example-reverb-dsp Q2 -->
  - **New answer:** 
<!-- end -->

- **No file loaded:** If "Your file" is chosen and no file is loaded, should the convolution be silent?
  - Rec: Yes. The window says so. Playing the hall would hide the missing file.
<!-- syrup/example-reverb-dsp Q3 -->
  - **New answer:** 
<!-- end -->

- **Longest impulse:** Should impulse responses be limited to 30 seconds?
  - Rec: Yes. That covers the largest halls and keeps the processor load low.
<!-- syrup/example-reverb-dsp Q4 -->
  - **New answer:** 
<!-- end -->

## Build the Algorithmic & Convolution Reverb interface and bundles

*(syrup/example-reverb-ui, in-progress)*

- **Dropped files:** Should files dropped on the window be limited to 3 MB, with the button for larger ones?
  - Rec: Yes. The page has to send dropped files as text, and most impulse responses are smaller.
<!-- syrup/example-reverb-ui Q1 -->
  - **New answer:** 
<!-- end -->

## Build the Spectrum Analyzer & LUFS Loudness Meter audio engine

The sound part of the Spectrum Analyzer & LUFS Loudness Meter example plugin. *(syrup/example-spectrum-loudness-meter-dsp, testing)*

- **Integration reset behavior:** Should Integrated LUFS automatically reset on DAW transport start (with a manual Reset button and hold toggle)?
  - Rec: Yes — provide a manual Reset button plus an opt-in "Reset on Transport Start" toggle enabled by default.
<!-- syrup/example-spectrum-loudness-meter-dsp Q1 -->
  - **New answer:** 
<!-- end -->

- **Audio path:** Should audio pass through bit-exact when no utility control is active?
  - Rec: Yes. A meter must not change the signal.
<!-- syrup/example-spectrum-loudness-meter-dsp Q2 -->
  - **New answer:** 
<!-- end -->

- **Where to measure:** Should loudness be measured on the audio thread, so that it keeps counting while the window is closed?
  - Rec: Yes. The meter uses no memory after it is made, so this is safe.
<!-- syrup/example-spectrum-loudness-meter-dsp Q3 -->
  - **New answer:** 
<!-- end -->

- **Hold:** Should Hold pause the loudness numbers while the spectrum and the stereo display keep moving?
  - Rec: Yes.
<!-- syrup/example-spectrum-loudness-meter-dsp Q4 -->
  - **New answer:** 
<!-- end -->

## Build the Spectrum Analyzer & LUFS Loudness Meter interface and bundles

The window and installable files of the Spectrum Analyzer & LUFS Loudness Meter example plugin. *(syrup/example-spectrum-loudness-meter-ui, open)*

- **Loudness target:** Should the target line default to -14 LUFS, with -16 and -23 presets?
  - Rec: Yes. These cover common streaming and broadcast targets.
<!-- syrup/example-spectrum-loudness-meter-ui Q1 -->
  - **New answer:** 
<!-- end -->

- **Too loud:** Should a loudness bar turn red when it is more than 1 LU above the target?
  - Rec: Yes.
<!-- syrup/example-spectrum-loudness-meter-ui Q2 -->
  - **New answer:** 
<!-- end -->

## Build the Stereo Tape & Ping-Pong Delay audio engine

The sound part of the Stereo Tape & Ping-Pong Delay example plugin. *(syrup/example-stereo-delay-dsp, testing)*

- **Delay-time modulation behavior:** Should changing delay time smoothly slew the read head (classic tape pitch-shift effect) with a toggle for clickless crossfaded jumps?
  - Rec: Yes — smooth tape pitch-slew by default with a toggle for clean crossfaded time changes.
<!-- syrup/example-stereo-delay-dsp Q1 -->
  - **New answer:** 
<!-- end -->

- **Feedback above 100%:** Should feedback go up to 110%, held safe by the tape saturation?
  - Rec: Yes. Runaway echoes are a core tape sound.
<!-- syrup/example-stereo-delay-dsp Q2 -->
  - **New answer:** 
<!-- end -->

## Build the Oversampled Tape & Tube Saturator audio engine

The sound part of the Oversampled Tape & Tube Saturator example plugin. *(syrup/example-tape-saturator-dsp, testing)*

- **Default oversampling factor:** Should the saturator default to `4x` oversampling (good aliasing suppression vs. CPU) with `1x`/`2x`/`8x` selectable?
  - Rec: Yes — default to `4x` oversampling with `1x`/`2x`/`8x` choices and dynamic host latency updates.
<!-- syrup/example-tape-saturator-dsp Q1 -->
  - **New answer:** 
<!-- end -->

- **Auto gain:** Should automatic gain use a fixed curve per drive setting, not follow the signal?
  - Rec: Yes. It behaves the same every time and adds no pumping.
<!-- syrup/example-tape-saturator-dsp Q2 -->
  - **New answer:** 
<!-- end -->

- **Level for auto gain:** Should automatic gain keep a -12 dBFS sine wave equally loud?
  - Rec: Yes. That is a usual level for a single track.
<!-- syrup/example-tape-saturator-dsp Q3 -->
  - **New answer:** 
<!-- end -->

## Build the Oversampled Tape & Tube Saturator interface and bundles

The window and installable files of the Oversampled Tape & Tube Saturator example plugin. *(syrup/example-tape-saturator-ui, in-progress)*

- **VU calibration:** Should 0 VU equal -18 dBFS?
  - Rec: Yes. That is a common studio reference.
<!-- syrup/example-tape-saturator-ui Q1 -->
  - **New answer:** 
<!-- end -->

## Build a vocoder example plugin modelled on iZotope VocalSynth

*(syrup/example-vocoder, testing)*

- **Which plugin to copy:** is the vocoder the final pick, or another iZotope plugin?
  - Rec: The vocoder.
<!-- syrup/example-vocoder Q1 -->
  - **New answer:** 
<!-- end -->

- **How much of VocalSynth:** only the Vocoder module, or the other voice modules too (Biovox, Compuvox, Talkbox, Polyvox)?
  - Rec: Only the Vocoder module.
<!-- syrup/example-vocoder Q2 -->
  - **New answer:** 
<!-- end -->

- **How close the copy is:** match what it does with our own name, window, sound code and presets, or also match its look?
  - Rec: Match what it does only. Use no iZotope names, artwork, presets or code, and do not decompile it. Comparing by ear and with test signals is fine.
<!-- syrup/example-vocoder Q3 -->
  - **New answer:** 
<!-- end -->

- **What plays the synth sound:** MIDI notes, the pitch of the voice, a sidechain input, or all three?
  - Rec: A built-in synth played from MIDI, and a sidechain input. Following the pitch of the voice comes later in its own ticket, because it needs a pitch detector.
<!-- syrup/example-vocoder Q4 -->
  - **New answer:** 
<!-- end -->

- **Name:** what is it called?
  - Rec: "Sweet Talk" in the window, `vocoder` for the folder.
<!-- syrup/example-vocoder Q5 -->
  - **New answer:** 
<!-- end -->

- **Formats:** which ones first?
  - Rec: CLAP and VST3.
<!-- syrup/example-vocoder Q6 -->
  - **New answer:** 
<!-- end -->

## Build the Custom Waveshaper & Bitcrusher audio engine

The sound part of the Custom Waveshaper & Bitcrusher example plugin. *(syrup/example-waveshaper-crusher-dsp, testing)*

- **Curve updates:** Should an edited curve be built into a lookup table off the audio thread and swapped in?
  - Rec: Yes. Dragging points then never causes a dropout.
<!-- syrup/example-waveshaper-crusher-dsp Q1 -->
  - **New answer:** 
<!-- end -->

- **Aliasing:** Should the plugin run without oversampling, so that the rate reducer and the bit crusher keep their raw sound?
  - Rec: Yes. The tape example shows oversampling.
<!-- syrup/example-waveshaper-crusher-dsp Q2 -->
  - **New answer:** 
<!-- end -->

- **One bit:** Should 1 bit give the three levels -1, 0 and 1, so that silence stays silent?
  - Rec: Yes. Two levels would turn silence into a constant offset.
<!-- syrup/example-waveshaper-crusher-dsp Q3 -->
  - **New answer:** 
<!-- end -->

## Build the Custom Waveshaper & Bitcrusher interface and bundles

The window and installable files of the Custom Waveshaper & Bitcrusher example plugin. *(syrup/example-waveshaper-crusher-ui, in-progress)*

- **Curve editor undo/redo integration:** Should every transfer-curve breakpoint drag commit a single coalesced `UndoManager` transaction in `ValueTree` so Ctrl+Z / Cmd+Z works cleanly inside the plugin?
  - Rec: Yes — coalesce pointer drags into one `UndoManager` transaction to showcase `syrup-data-structures` undo/redo in a real plugin.
<!-- syrup/example-waveshaper-crusher-ui Q1 -->
  - **New answer:** 
<!-- end -->

## Set up the example plugins workspace

The folder and build setup for the example plugins. *(syrup/example-workspace-scaffold, done)*

- **Workspace layout for examples:** Should the 14 example plugins live in `examples/plugins/<name>/` as workspace members excluded from `default-members` (built explicitly via `cargo syrup build` or `--workspace`) so `cargo check` on core crates stays fast?
  - Rec: Yes — place them under `examples/plugins/<name>/` as workspace members with a dedicated `make examples` target.
<!-- syrup/example-workspace-scaffold Q1 -->
  - **New answer:** 
<!-- end -->

- **Pairing both UI stacks per category:** Each category currently pairs 1 `@syrup/ui` Tauri/`wry` plugin + 1 Native Rust GUI plugin. Do you want that 50/50 split, or should all 14 use `@syrup/ui` Tauri/`wry` by default?
  - Rec: Keep the 1-WebView + 1-Native split per category so every plugin class validates both UI pipelines (or switch all 14 to `@syrup/ui` if you prefer).
<!-- syrup/example-workspace-scaffold Q2 -->
  - **New answer:** 
<!-- end -->

## Build the export macro and PluginDescriptor

One line that turns a processor into a plugin. *(syrup/export-macro-descriptor, done)*

- **Macro ergonomics for exporting plugins:** Should plugin entrypoints be declared with a single declarative/proc macro (`syrup::export_plugin!(MyPlugin)` and `syrup::export_plugins!(PluginA, PluginB)`) that generates all enabled format ABIs (CLAP, VST3, AU, AUv3, LV2, AAX, VST2, Unity, Standalone) from one metadata struct?
  - Rec: Yes — single `export_plugin!` / `export_plugins!` macro reading a shared `PluginDescriptor` so authors never write format-specific boilerplate.
<!-- syrup/export-macro-descriptor Q1 -->
  - **New answer:** 
<!-- end -->

- **Default formats:** Should a plugin build as both CLAP and VST3 unless the developer turns one off?
  - Rec: Yes. One file then works in most DAWs.
<!-- syrup/export-macro-descriptor Q2 -->
  - **New answer:** 
<!-- end -->

## Add WebP, BMP, animated images and a codec registry

WebP, BMP and animated images. *(syrup/extended-image-codecs, open)*

- **WebP writing:** Should WebP support decode everything but encode lossless only?
  - Rec: Yes. The pure-Rust encoder is lossless only, and UI assets rarely need more.
<!-- syrup/extended-image-codecs Q1 -->
  - **New answer:** 
<!-- end -->

## Add the FFT with swappable backends

Frequency analysis, with optional faster libraries. *(syrup/fft-backends, done)*

- **Default FFT:** Should the default backend be `rustfft` with `realfft`, instead of an in-tree FFT?
  - Rec: Yes. Both are pure Rust, permissively licensed and already SIMD-optimized.
<!-- syrup/fft-backends Q1 -->
  - **New answer:** 
<!-- end -->

## Add file choosers and native message boxes

Native open, save and message dialogs. *(syrup/file-message-dialogs, in-progress)*

- **Dialog crate:** Should this use the `rfd` crate on desktop, with direct OS calls on iOS and Android?
  - Rec: Yes. It covers the three desktop systems, including the Linux portal.
<!-- syrup/file-message-dialogs Q1 -->
  - **New answer:** 
<!-- end -->

- **Button labels:** Should message boxes use only the standard buttons that the system names itself (OK, Cancel, Yes, No)?
  - Rec: Yes. Custom labels on Windows need a newer system library that a plugin cannot count on inside a DAW.
<!-- syrup/file-message-dialogs Q2 -->
  - **New answer:** 
<!-- end -->

- **Where dialogs live:** Should the dialogs be an optional part of `syrup-events`, so that web and native windows can both use them?
  - Rec: Yes. Neither kind of window then has to load the other.
<!-- syrup/file-message-dialogs Q3 -->
  - **New answer:** 
<!-- end -->

## Add FlexBox and Grid layout

Flexible row, column and grid layouts. *(syrup/flex-grid-layout, done)*

- **Layout crate:** Should layout use the `taffy` crate behind SYRUP's API?
  - Rec: Yes. It implements both CSS models in pure Rust.
<!-- syrup/flex-grid-layout Q1 -->
  - **New answer:** 
<!-- end -->

- **Container:** Should one `Panel` component place its children as a row, a column or a grid?
  - Rec: Yes. Panels inside panels are solved together, so one change of size settles in one pass.
<!-- syrup/flex-grid-layout Q2 -->
  - **New answer:** 
<!-- end -->

## Add Makefile targets for every plugin format and OS

Make commands for every plugin format and system. *(syrup/format-make-targets, in-progress)*

- **Default plugin selection in `Makefile` targets:** When running e.g. `make build-vst3` without `PLUGIN=...`, should it build all example plugins in `examples/plugins/` by default (with `PLUGIN=compressor` to target a single one)?
  - Rec: Yes — default to all example plugins when `PLUGIN` is unset, and allow `PLUGIN=<name>` to build a single example quickly.
<!-- syrup/format-make-targets Q1 -->
  - **New answer:** 
<!-- end -->

- **Formats without a target yet:** Should `make build-au`, `build-lv2` and the other missing formats be added together with the export of each format?
  - Rec: Yes. A target that cannot work would only confuse.
<!-- syrup/format-make-targets Q2 -->
  - **New answer:** 
<!-- end -->

## Fuzz the file, network and preset parsers

Feeds random data to the file readers to find crashes. *(syrup/fuzz-targets, testing)*

- **Fuzzing schedule:** Should fuzzing run weekly on Linux CI with a time limit, outside pull requests?
  - Rec: Yes. Fuzzing needs long runs, and nightly stays out of normal builds.
<!-- syrup/fuzz-targets Q1 -->
  - **New answer:** 
<!-- end -->

## Dither gradients to remove banding

Removes visible bands from gradients. *(syrup/gradient-dithering, open)*

- **Dither pattern:** Should the pattern be fixed in place (blue noise) instead of changing each frame?
  - Rec: Yes. A fixed pattern does not shimmer and does not force repaints.
<!-- syrup/gradient-dithering Q1 -->
  - **New answer:** 
<!-- end -->

## Build the GraphicsContext and wgpu renderer

Draws native interfaces on the graphics card. *(syrup/graphics-context-wgpu, testing)*

- **`wgpu` 2D vector engine choice:** Should `syrup-graphics`'s primary `wgpu` vector backend wrap `vello` (GPU compute-shader vector rendering with `tiny-skia` CPU fallback), or build a custom tessellating `wgpu` renderer (`lyon`)?
  - Rec: Use `vello` on `wgpu` with `tiny-skia` / SIMD software fallback behind `syrup-graphics`'s `GraphicsContext` trait so the backend stays swappable.
<!-- syrup/graphics-context-wgpu Q1 -->
  - **New answer:** 
<!-- end -->

- **Shared GPU device:** Should all editor windows of one plugin binary in a process share one GPU device?
  - Rec: Yes. A device per instance wastes memory and slows opening in large sessions.
<!-- syrup/graphics-context-wgpu Q2 -->
  - **New answer:** 
<!-- end -->

- **Which part of vello:** Should SYRUP use `vello_gpu`, the newer renderer of the vello project, instead of the compute-shader one?
  - Rec: Yes. It works without compute shaders, so older cards and GLES can draw too. It uses `wgpu` 30, the same as `vtome`.
<!-- syrup/graphics-context-wgpu Q3 -->
  - **New answer:** 
<!-- end -->

- **Cards that draw wrongly:** Should SYRUP draw a small test picture when it opens a graphics card, and use the processor if the picture is wrong?
  - Rec: Yes. The driver of Linux inside Windows drew white boxes without reporting an error. The test takes 5 to 20 ms, once.
<!-- syrup/graphics-context-wgpu Q4 -->
  - **New answer:** 
<!-- end -->

- **Card interfaces:** Should Windows use only DX12, and OpenGL ES only be tried on Android?
  - Rec: Yes. On the test computer Vulkan without vertical sync and OpenGL showed nothing inside a parent window, and the OpenGL driver crashed on Linux under WSL. The processor draws where these are missing.
<!-- syrup/graphics-context-wgpu Q5 -->
  - **New answer:** 
<!-- end -->

## Host ARA plugins

Hosts plugins that use ARA, such as pitch editors. *(syrup/host-ara, open)*

- **Which companion formats:** Should ARA hosting start with VST3 only and add CLAP and AU later?
  - Rec: Yes. Most ARA plugins ship as VST3.
<!-- syrup/host-ara Q1 -->
  - **New answer:** 
<!-- end -->

## Host AU and AUv3 plugins through the plugin instance API

Opens Audio Units through the same two halves as VST3 and CLAP. *(syrup/host-au-instances, open)*

- **Where the code goes:** Should Audio Units use the same `Controller` and `Processor` traits in atome as VST3 and CLAP?
  - Rec: Yes. ADR-0001 puts shared host work in atome, and SYRUP then needs only a new format entry.
<!-- syrup/host-au-instances Q1 -->
  - **New answer:** 
<!-- end -->

## Add CLAP and LV2 hosting to atome

Loads CLAP and LV2 plugins, in atome. *(syrup/host-clap-lv2, testing)*

- **Upstreaming CLAP & LV2 hosting into `atome`:** `atome` already hosts VST3, AU, and AUv3. Should CLAP, LV2, LADSPA, and VST2 host backends be added upstream in `atome::plugins` so SYRUP wraps a single unified `atome` host layer?
  - Rec: Yes — upstream CLAP, LV2, LADSPA, and opt-in VST2 hosting into `atome::plugins`, and layer SYRUP's `AudioPluginInstance`, graph, and ARA/editor extensions on top.
<!-- syrup/host-clap-lv2 Q1 -->
  - **New answer:** 
<!-- end -->

- **Longest LV2 block:** Some LV2 plugins have fixed buffers of 8192 frames and crash on longer blocks. Should longer blocks be split, or passed on whole?
  - Rec: Split them at 8192 frames. No plugin notices, and offline rendering stays safe.
<!-- syrup/host-clap-lv2 Q2 -->
  - **New answer:** 
<!-- end -->

- **LV2 features:** Should a plugin that requires an LV2 feature this host lacks still be opened?
  - Rec: No. Refuse it and name the feature in the error, because running it could crash the program.
<!-- syrup/host-clap-lv2 Q3 -->
  - **New answer:** 
<!-- end -->

## Add opt-in VST2 and LADSPA hosting

Loads old VST2 and LADSPA plugins. *(syrup/host-legacy-formats, open)*

- **VST2 license:** Do you hold a signed VST2 license, so this work can go ahead against your SDK copy?
  - Rec: Yes. If not, defer the VST2 half and ship LADSPA alone.
  - Current answer: yes. The owner holds a signed Steinberg VST2 license.
<!-- syrup/host-legacy-formats Q1 -->
  - **New answer:** 
<!-- end -->

## Decode and encode PNG, JPEG and GIF

Reads and writes PNG, JPEG and GIF. *(syrup/image-codecs, testing)*

- **Image crate:** Should this wrap the same `image` crate, with size limits on decode?
  - Rec: Yes. It is already in the dependency tree and covers all three.
<!-- syrup/image-codecs Q1 -->
  - **New answer:** 
<!-- end -->

## Add the live inspector and frame/DSP profiler

Live tool for inspecting interfaces and finding slow parts. *(syrup/inspector-profiler, open)*

- **Dev inspector & profiler compilation gate:** Should the Live Inspector and Perfetto profiler compile only when `--features dev-tools` (or `debug_assertions`) is active so release plugin binaries pay zero binary size or CPU overhead?
  - Rec: Yes — gate behind `dev-tools` (auto-enabled in debug builds, stripped cleanly in release builds unless opted in).
<!-- syrup/inspector-profiler Q1 -->
  - **New answer:** 
<!-- end -->

## Open native editors on iOS

Shows Rust-drawn plugin windows on iPhone and iPad. *(syrup/ios-native-editor, testing)*

- **Own view code:** Should SYRUP make the `UIView` itself with `objc2-ui-kit`, instead of adding iOS to `baseview`?
  - Rec: Yes. The view is small, and a change to `baseview` would need its owners to accept it.
<!-- syrup/ios-native-editor Q1 -->
  - **New answer:** 
<!-- end -->

- **Larger controls:** Should a window ask for finger-sized controls itself with `Theme::for_touch`, instead of getting them always?
  - Rec: Yes. Windows without a phone layout would overflow with larger controls.
  - Current answer: yes, chosen by the agent.
<!-- syrup/ios-native-editor Q2 -->
  - **New answer:** 
<!-- end -->

- **Scrolling:** Should a finger that moves on a button, switch or menu scroll the view, while knobs and sliders keep the finger?
  - Rec: Yes. Knobs need the movement, and the others only need a tap.
  - Current answer: yes, chosen by the agent.
<!-- syrup/ios-native-editor Q3 -->
  - **New answer:** 
<!-- end -->

## Add the embedded JavaScript engine

Runs small JavaScript scripts inside an app or plugin. *(syrup/javascript-engine, testing)*

- **Embedded JavaScript engine crate:** Should `syrup-javascript` use pure-Rust `boa_engine` (zero C compiler needed across all 5 platforms, `#![forbid(unsafe_code)]`-friendly) or QuickJS-NG via C FFI?
  - Rec: Use pure-Rust `boa_engine` by default behind `JavascriptEngine` (zero C toolchain across iOS/Android/Windows/macOS/Linux), with engine internals encapsulated so an alternative backend could be swapped later.
<!-- syrup/javascript-engine Q1 -->
  - **New answer:** 
<!-- end -->

- **Runaway scripts:** Should every script run with a time and memory limit by default?
  - Rec: Yes. A user script must not freeze the DAW.
<!-- syrup/javascript-engine Q2 -->
  - **New answer:** 
<!-- end -->

- **Memory limit:** Q1 chose Boa and Q2 asks for a time and a memory limit, but the documentation of Boa 0.22 shows no memory limit. It limits loop turns, recursion and stack size, and it can pause a script after a budget of instructions, which allows a time limit between instructions. QuickJS-NG, through `rquickjs` 0.15, has a memory limit and an interrupt handler, but it needs a C compiler, and its README lists no ready bindings for iOS and Android. Should SYRUP keep Boa, with limits on time, loops, recursion and stack, and say in the documentation that memory is not limited?
  - Rec: Yes. It builds everywhere without extra tools, and the time limit also bounds most scripts that fill the memory. Choose QuickJS-NG instead if scripts from strangers must run inside a DAW.
  - Current answer: "No limit is fine but we need tickets for opimzing memory". Boa stays, without a memory limit. The tickets are `memory-baseline`, `plugin-instance-memory`, `window-memory`, `sample-memory` and `javascript-memory`.
<!-- syrup/javascript-engine Q3 -->
  - **New answer:** 
<!-- end -->

- **Older text engine:** Should `syrup-graphics` use Parley 0.13 instead of 0.14 until a new Boa version is out?
  - Rec: Yes. Boa 0.22 needs ICU 2.3 and Parley 0.14 needs ICU 2.4, and Cargo allows only one of them. The next Boa version uses ICU 2.4 (seen in its repository on 2026-12-29). The tests for text and interfaces pass with Parley 0.13.
  - Current answer: yes, chosen by the agent.
<!-- syrup/javascript-engine Q4 -->
  - **New answer:** 
<!-- end -->

- **Memory for values:** Should a script hand over at most 100,000 values at once, nested up to 128 levels?
  - Rec: Yes. Macros need far less, and without a limit one wrong list length would fill the memory.
  - Current answer: yes, chosen by the agent.
<!-- syrup/javascript-engine Q5 -->
  - **New answer:** 
<!-- end -->

## Build the Rust to JavaScript bridge and syrup:// assets

Connects the React interface to the Rust code. *(syrup/js-bridge-resources, done)*

- **Remote pages:** Should the bridge be available only to `syrup://` pages, plus a local dev server in debug builds?
  - Rec: Yes. A remote page must not control the plugin.
<!-- syrup/js-bridge-resources Q1 -->
  - **New answer:** 
<!-- end -->

- **Outside content:** Should plugin pages be blocked from loading any script, font or data from the internet?
  - Rec: Yes. An outside script could control the plugin, and plugins must work offline. Rust code can still use the web.
<!-- syrup/js-bridge-resources Q2 -->
  - **New answer:** 
<!-- end -->

- **Development server not running:** Should debug builds show the embedded page when the development server does not run?
  - Rec: Yes. The plugin still works, instead of showing a browser error.
<!-- syrup/js-bridge-resources Q3 -->
  - **New answer:** 
<!-- end -->

## Encode MP3 through an external LAME binary

Writes MP3 through a separate LAME program. *(syrup/lame-mp3-encoder, testing)*

- **Finding LAME:** Should the app pass the path to LAME explicitly, with a search of `PATH` only as an opt-in helper?
  - Rec: Yes. Running whatever `lame` is first on `PATH` is a security risk inside a DAW.
<!-- syrup/lame-mp3-encoder Q1 -->
  - **New answer:** 
<!-- end -->

## Read and burn audio CDs behind legacy-cd

Reads and burns audio CDs. *(syrup/legacy-audio-cd, open)*

- **Legacy Audio CD backend scope (`legacy-cd`):** Should `AudioCDReader` / `AudioCDBurner` target native OS optical APIs on Windows (IMAPI2/IOCTL), macOS (DiskArbitration/IOKit), and Linux (`cdparanoia`/SCSI), returning an explicit unsupported-platform error on iOS/Android?
  - Rec: Yes — implement native desktop optical APIs behind `legacy-cd` and return a clear `UnsupportedPlatform` error on mobile targets.
<!-- syrup/legacy-audio-cd Q1 -->
  - **New answer:** 
<!-- end -->

## Add browser and offline license activation

Activates licenses in the browser or offline, including trials. *(syrup/license-activation-flow, open)*

- **Signature algorithm default:** Should new SYRUP license key verification default to modern `Ed25519` signatures while retaining `RSA` compatibility for legacy key workflows?
  - Rec: Yes — default to `Ed25519` for compact, fast, modern keys with `RSA` retained for legacy compatibility.
<!-- syrup/license-activation-flow Q1 -->
  - **New answer:** 
<!-- end -->

- **Expired trial:** When a trial ends, should the plugin still load and keep its settings while muting its output now and then?
  - Rec: Yes. Sessions stay intact and buying restores them.
<!-- syrup/license-activation-flow Q2 -->
  - **New answer:** 
<!-- end -->

## Add license keys and online unlocking

License keys and online unlocking. *(syrup/license-key-unlock, testing)*

- **Server unreachable:** Should a plugin that was unlocked before keep working offline without a time limit?
  - Rec: Yes. Studio machines are often offline, and a session must open.
<!-- syrup/license-key-unlock Q1 -->
  - **New answer:** 
<!-- end -->

## Add the LookAndFeel theming system

Themes for the native widgets. *(syrup/look-and-feel, done)*

- **Default theme:** Should SYRUP ship one neutral dark theme and one light theme, with dark as the default?
  - Rec: Yes. Most DAWs are dark, and two themes prove that theming works.
<!-- syrup/look-and-feel Q1 -->
  - **New answer:** 
<!-- end -->

- **Custom drawing:** Should one `Look` trait draw every widget, with a standard method for each?
  - Rec: Yes. A plugin replaces only the methods it wants, and the rest keeps working.
<!-- syrup/look-and-feel Q2 -->
  - **New answer:** 
<!-- end -->

## Export plugins as LV2

Builds LV2 plugins. *(syrup/lv2-export, testing)*

- **TTL generation:** Should `cargo syrup bundle` generate the TTL files by loading the built plugin?
  - Rec: Yes. The manifest then always matches the binary.
<!-- syrup/lv2-export Q1 -->
  - **New answer:** 
<!-- end -->

- **Plugin names:** Should a plugin be named `urn:syrup:<id>` in LV2?
  - Rec: Yes. It needs no web address and never changes when the company site moves.
<!-- syrup/lv2-export Q2 -->
  - **New answer:** 
<!-- end -->

- **Parameters:** Should parameters be control ports, not patch messages?
  - Rec: Yes. Every LV2 host can automate control ports, and few support patch messages.
<!-- syrup/lv2-export Q3 -->
  - **New answer:** 
<!-- end -->

- **Layouts:** Should each other channel layout be a plugin of its own?
  - Rec: Yes. LV2 ports are fixed, so a host cannot change them.
<!-- syrup/lv2-export Q4 -->
  - **New answer:** 
<!-- end -->

- **Window access:** Should the window need the `instance-access` feature?
  - Rec: Yes. Meters, presets and web windows read the plugin directly. Hosts without it show their own controls.
<!-- syrup/lv2-export Q5 -->
  - **New answer:** 
<!-- end -->

- **C interface:** Should SYRUP describe the LV2 interface itself, without the `lv2` crates?
  - Rec: Yes. It is a few small structs, and the crates add their own plugin model.
<!-- syrup/lv2-export Q6 -->
  - **New answer:** 
<!-- end -->

## Make a new plugin need almost no setup

A new plugin builds for every format at once, and its author writes only parameters, sound and window. *(syrup/make-new-plugin, testing)*

- **Instruments:** Should `cargo syrup new --kind instrument` create a small synth with voices?
  - Rec: Yes. Effects and instruments start very differently, and `syrup::dsp::synth` already does the hard part.
  - Current answer: yes, by the owner.
<!-- syrup/make-new-plugin Q3 -->
  - **New answer:** 
<!-- end -->

- **The synth:** Should the instrument template be one oscillator with an envelope and 16 voices, and leave filters and effects to the author?
  - Rec: Yes. It stays short enough to read in a few minutes, and the poly synth example shows a full one.
  - Current answer: yes, chosen by the agent.
<!-- syrup/make-new-plugin Q4 -->
  - **New answer:** 
<!-- end -->

## Ship a read-only SYRUP MCP server

Lets AI tools look up SYRUP's API. *(syrup/mcp-server, open)*

- **Distribution of `syrup-mcp`:** Should `syrup-mcp` ship as a subcommand of `syrup-cli` (`cargo syrup mcp`) so developers get it automatically with zero separate install?
  - Rec: Yes — expose it directly as `cargo syrup mcp` (stdio MCP transport) bundled inside `syrup-cli`.
<!-- syrup/mcp-server Q1 -->
  - **New answer:** 
<!-- end -->

- **Offline index:** Should the server answer from an index embedded in the binary at build time, with no network access?
  - Rec: Yes. Answers then match the installed version and work offline.
<!-- syrup/mcp-server Q2 -->
  - **New answer:** 
<!-- end -->

## Build the syrup-events message loop

Sends work to the interface thread safely. *(syrup/message-loop, testing)*

- **callSync deadlocks:** Should `callSync` return an error when called from the audio thread, and run inline when called from the message thread?
  - Rec: Yes. Both cases would otherwise block or deadlock the host.
<!-- syrup/message-loop Q1 -->
  - **New answer:** 
<!-- end -->

- **Audio thread requests:** Should requests from the audio thread wait up to about 15 milliseconds for the next check, instead of waking the interface at once?
  - Rec: Yes. Waking another thread is a system call, which the audio thread must avoid.
<!-- syrup/message-loop Q2 -->
  - **New answer:** 
<!-- end -->

## Implement MIDI-CI in syrup-midi-ci

MIDI 2.0 devices discovering each other's abilities. *(syrup/midi-ci-protocol, testing)*

- **Roles:** Should SYRUP implement both sides, initiator and responder, for all four parts?
  - Rec: Yes. Hosts need one side and plugins the other, and testing one needs its counterpart.
<!-- syrup/midi-ci-protocol Q1 -->
  - **New answer:** 
<!-- end -->

## Add MIDI device input and output on every platform

MIDI input and output on every platform. *(syrup/midi-device-io, testing)*

- **MIDI backend:** Should this extend the `midir` crate for basic ports and add direct OS calls only for BLE, UMP and hot-plug?
  - Rec: Yes. The common paths are already covered there.
<!-- syrup/midi-device-io Q1 -->
  - **New answer:** 
<!-- end -->

## Build the unified MIDI event buffer for process_block

Holds the MIDI events a plugin receives and sends. *(syrup/midi-event-buffer, testing)*

- **Internal plugin event representation:** Should `AudioProcessor` receive a unified `MidiEventBuffer` storing native UMP words internally (with zero-cost MIDI 1.0 view adapters for legacy processors)?
  - Rec: Yes — store UMP natively inside `MidiEventBuffer` with zero-allocation MIDI 1.0 compatibility adapters so MIDI 2.0 precision is never truncated.
<!-- syrup/midi-event-buffer Q1 -->
  - **New answer:** 
<!-- end -->

- **Buffer overflow:** When a block holds more events than reserved, should the buffer drop the excess and set an overflow flag the plugin can read?
  - Rec: Yes. Growing the buffer would allocate on the audio thread.
<!-- syrup/midi-event-buffer Q2 -->
  - **New answer:** 
<!-- end -->

- **Note expressions:** Should note expressions from CLAP and VST3 arrive as MIDI 2.0 per-note controllers?
  - Rec: Yes. A plugin then has one code path for every format.
<!-- syrup/midi-event-buffer Q3 -->
  - **New answer:** 
<!-- end -->

- **System exclusive:** Should system exclusive messages travel as MIDI 2.0 packets of six bytes, with a collector that joins them?
  - Rec: Yes. Events keep a fixed size, so nothing allocates on the audio thread.
<!-- syrup/midi-event-buffer Q4 -->
  - **New answer:** 
<!-- end -->

## Build the Synthesiser and MPESynthesiser

Base for polyphonic and MPE instruments. *(syrup/mpe-synthesiser, done)*

- **Voice stealing:** Should the default steal the oldest released voice first, then the quietest held voice, always protecting the lowest held note?
  - Rec: Yes. This is the least audible order, and a custom rule can replace it.
<!-- syrup/mpe-synthesiser Q1 -->
  - **New answer:** 
<!-- end -->

- **Automatic MPE:** Should the synth switch to MPE by itself when a controller sends the MPE setup message?
  - Rec: Yes. MPE keyboards send it when they connect, so players need no setting.
<!-- syrup/mpe-synthesiser Q2 -->
  - **New answer:** 
<!-- end -->

## Let one plugin support several channel layouts

*(syrup/multiple-bus-layouts, done)*

- **How a plugin lists its layouts:** Should it list every layout it supports, or answer yes or no for any layout that a host proposes?
  - Rec: List them. AAX and CLAP need the full list before an instance exists, and a list also answers VST3.
<!-- syrup/multiple-bus-layouts Q1 -->
  - **New answer:** 
<!-- end -->

- **AAX codes:** AAX needs its own codes for each layout. Should SYRUP derive them from the first code or should the plugin name each one?
  - Rec: Name each one. Sessions depend on them forever, so they must not change when the list changes.
<!-- syrup/multiple-bus-layouts Q2 -->
  - **New answer:** 
<!-- end -->

- **Changing layouts while playing:** May a host change the layout of a running plugin?
  - Rec: No. VST3 and CLAP hosts stop the plugin first, and SYRUP refuses a CLAP change while it is active.
<!-- syrup/multiple-bus-layouts Q3 -->
  - **New answer:** 
<!-- end -->

## Add the Direct2D and CoreGraphics backends

Draws with the built-in Windows and Apple graphics systems. *(syrup/native-2d-backends, open)*

- **Direct2D / CoreGraphics backend priority:** Should Direct2D (Windows) and CoreGraphics (Apple) backends be opt-in Cargo features (`backend-direct2d`, `backend-coregraphics`) alongside default `wgpu` + software, or compiled by default on their platforms?
  - Rec: Opt-in Cargo features (`backend-direct2d`, `backend-coregraphics`) with unified `wgpu` + software as default so rendering output is pixel-consistent across all 5 platforms out of the box.
<!-- syrup/native-2d-backends Q1 -->
  - **New answer:** 
<!-- end -->

## Open native windows standalone and inside DAWs

Opens plugin windows inside DAWs and as normal windows. *(syrup/native-child-windows, testing)*

- **Native windowing in DAW child handles:** Should `syrup-gui-basics` use `baseview`-style raw parent handle embedding (no event-loop takeover) for plugins and `winit` (or native surfaces) for standalone apps?
  - Rec: Yes — use raw-parent-handle child-view embedding inside DAW plugins (zero event-loop conflict) and top-level native windowing for standalone apps.
<!-- syrup/native-child-windows Q1 -->
  - **New answer:** 
<!-- end -->

- **Host scaling:** Should a plugin editor use the host's scale factor when given, and the monitor's DPI otherwise?
  - Rec: Yes. Following the host avoids double scaling.
<!-- syrup/native-child-windows Q2 -->
  - **New answer:** 
<!-- end -->

- **Window library:** Should windows inside a DAW use the `baseview` crate?
  - Rec: Yes. It already embeds in Windows, macOS and X11 parents without taking over the event loop. It has no iOS support, so that is a separate ticket.
<!-- syrup/native-child-windows Q3 -->
  - **New answer:** 
<!-- end -->

- **First picture:** Should a new window draw with the processor at once and change to the graphics card when that is open?
  - Rec: Yes. The window shows in milliseconds, although a card takes up to a second to open.
<!-- syrup/native-child-windows Q4 -->
  - **New answer:** 
<!-- end -->

- **Linux window thread:** Should an X11 editor run on its own thread and send its edits to the host on the message thread?
  - Rec: Yes. X11 hosts give no shared event loop. `EditorLink` hides the difference.
<!-- syrup/native-child-windows Q5 -->
  - **New answer:** 
<!-- end -->

## Add native meters, scopes, spectrum and waveform views

Native meters, scopes and spectrum displays. *(syrup/native-visualizers, done)*

- **Where analysis runs:** Should the audio thread only copy samples, with FFT and loudness work done on the UI side?
  - Rec: Yes. The audio thread's cost stays small and constant.
<!-- syrup/native-visualizers Q1 -->
  - **New answer:** 
<!-- end -->

- **Loudness standard:** Should the loudness meter follow ITU-R BS.1770 and EBU R 128, with true peak?
  - Rec: Yes. Broadcasters and streaming services use them.
<!-- syrup/native-visualizers Q2 -->
  - **New answer:** 
<!-- end -->

## Add explicit OpenGL and OpenGL ES contexts

Lets interfaces draw with OpenGL. *(syrup/opengl-contexts, open)*

- **OpenGL version:** Should the desktop minimum be OpenGL 3.2 core and the mobile minimum OpenGL ES 3.0?
  - Rec: Yes. Every Tier 1 platform supports those.
<!-- syrup/opengl-contexts Q1 -->
  - **New answer:** 
<!-- end -->

## Read and write AAC through the operating system

AAC and other files through the operating system. *(syrup/os-native-codecs, in-progress)*

- **Linux AAC:** Should AAC on Linux return a clear unsupported error unless GStreamer is present?
  - Rec: Yes. ADR-0001 leaves AAC to the OS, and GStreamer is the closest Linux equivalent.
<!-- syrup/os-native-codecs Q1 -->
  - **New answer:** 
<!-- end -->

## Add OSC over UDP and TCP

OSC control messages over the network. *(syrup/osc-messaging, done)*

- **OSC crate:** Should `syrup-osc` use the `rosc` crate for encoding and decoding, and add only transport and dispatch?
  - Rec: Yes. The wire format is fixed, so a second encoder adds nothing.
<!-- syrup/osc-messaging Q1 -->
  - **New answer:** 
<!-- end -->

- **TCP framing:** Should OSC over TCP put the length in front of each packet (OSC 1.0) instead of using SLIP (OSC 1.1)?
  - Rec: Yes. It is the most widely supported form, and SLIP can be added when someone needs it.
<!-- syrup/osc-messaging Q2 -->
  - **New answer:** 
<!-- end -->

- **Address matching:** Should SYRUP match address patterns itself instead of using the matcher in rosc?
  - Rec: Yes. The one in rosc does not let `*` match nothing, and lets `[a-c]` match several characters.
<!-- syrup/osc-messaging Q3 -->
  - **New answer:** 
<!-- end -->

## Restart a plugin when a setting changes its latency

Oversampling and lookahead switches change the latency. Hosts must stop and prepare the plugin again, and nothing told them to. *(syrup/param-restarts, done)*

- **Automation:** Should hosts be unable to automate a parameter that restarts the plugin?
  - Rec: Yes. Each change interrupts the sound for a moment.
<!-- syrup/param-restarts Q1 -->
  - **New answer:** 
<!-- end -->

- **AAX:** Pro Tools has no restart request. Should SYRUP prepare the same processor again and play silence until it is ready?
  - Rec: Yes. The audio thread never waits, and plugins need no extra code.
<!-- syrup/param-restarts Q2 -->
  - **New answer:** 
<!-- end -->

## Build parameters and the parameter store

Plugin parameters, automation and saved values. *(syrup/parameters-state, done)*

- **Parameter identity:** Should every parameter have a permanent string ID, with host numeric IDs derived from it by a fixed hash?
  - Rec: Yes. Parameters can be reordered or renamed without breaking saved sessions.
<!-- syrup/parameters-state Q1 -->
  - **New answer:** 
<!-- end -->

- **Tree and parameters:** Should a tree follow the parameters only while an editor is open, on the interface thread?
  - Rec: Yes. The parameters stay the single source of truth, and the audio thread never touches the tree.
<!-- syrup/parameters-state Q2 -->
  - **New answer:** 
<!-- end -->

## Bound every parser that reads untrusted data

Limits that stop bad files from crashing a plugin. *(syrup/parser-hardening, done)*

- **Limit defaults:** Should parsers ship with safe default limits that callers can raise, instead of no limits unless set?
  - Rec: Yes. The safe case should need no setup.
<!-- syrup/parser-hardening Q1 -->
  - **New answer:** 
<!-- end -->

## Build the wait-free partitioned convolution engine

Convolution reverb that is safe in real time. *(syrup/partitioned-convolution, done)*

- **Background IR preparation for `Convolution::loadImpulseResponse`:** Should impulse-response resampling/partitioning run on a dedicated background worker pool owned by `Convolution` (swapping prepared partitions via an atomic pointer/epoch queue), or require the caller to pass an executor?
  - Rec: Own a lightweight lazy background worker thread (with an optional caller-supplied executor override) so `loadImpulseResponse()` is wait-free out of the box.
<!-- syrup/partitioned-convolution Q1 -->
  - **New answer:** 
<!-- end -->

- **Swapping responses:** Should a new impulse response crossfade in over a short time (default 50 ms) instead of switching at once?
  - Rec: Yes. An instant switch clicks.
<!-- syrup/partitioned-convolution Q2 -->
  - **New answer:** 
<!-- end -->

## Build real-time pitch shifting and time stretching

Changes pitch or speed independently. *(syrup/pitch-time-stretch, testing)*

- **Pitch/time-stretching licensing & implementation:** Should SYRUP implement its real-time polyphonic pitch/time-stretcher in pure Rust inside `syrup-dsp` (clean `MITNC-1.0`, zero C++ deps, works on WASM + all 5 OSes)?
  - Rec: Yes — pure Rust inside `syrup-dsp` so it compiles identically across Windows, macOS, Linux, iOS, Android, and WASM with zero C++ toolchain friction.
<!-- syrup/pitch-time-stretch Q1 -->
  - **New answer:** 
<!-- end -->

- **Quality target:** Should quality be accepted by the owner's listening test against Signalsmith Stretch on a fixed set of clips?
  - Rec: Yes. No single measurement captures stretch quality.
<!-- syrup/pitch-time-stretch Q2 -->
  - **New answer:** 
<!-- end -->

## Add ARA support to exported plugins

Adds ARA support to exported plugins. *(syrup/plugin-ara-hooks, open)*

- **ARA over which format:** Should ARA export start with VST3 only?
  - Rec: Yes. Most ARA hosts support it, and hosting starts there too.
<!-- syrup/plugin-ara-hooks Q1 -->
  - **New answer:** 
<!-- end -->

## Host VST3, AU and AUv3 through atome

Loads VST3 and AU plugins through atome. *(syrup/plugin-format-manager, in-progress)*

- **Improve atome in place:** Should missing features, such as separate channel buffers and MIDI, be added to `atome` instead of a second host layer in SYRUP?
  - Rec: Yes. ADR-0001 puts shared host work in `atome`.
<!-- syrup/plugin-format-manager Q1 -->
  - **New answer:** 
<!-- end -->

- **Two halves:** Should an opened plugin come as a main-thread half and an audio-thread half?
  - Rec: Yes. The compiler then stops an editor call on the audio thread, and the audio half never locks or allocates.
<!-- syrup/plugin-format-manager Q2 -->
  - **New answer:** 
<!-- end -->

- **Telling the host about new data:** Should `EditorHost::state_changed` tell the host that a plugin has new data besides parameters?
  - Rec: Yes. Without it a DAW can close a project without asking to save a drawn curve.
<!-- syrup/plugin-format-manager Q3 -->
  - **New answer:** 
<!-- end -->

## Use less memory for each plugin instance

Large projects open many instances, so each one should be small. *(syrup/plugin-instance-memory, open)*

- **Plugins without MIDI:** Should a plugin that declares no MIDI get no event buffers at all?
  - Rec: Yes. Its host sends no events, so nothing is lost.
  - Current answer: yes. Q2 is still open.
<!-- syrup/plugin-instance-memory Q1 -->
  - **New answer:** 
<!-- end -->

## Add the format by OS GitHub Actions workflow

Builds plugins for every format and system in CI. *(syrup/plugin-matrix-workflow, testing)*

- **GitHub Actions workflow activation:** Existing release CI lives as `.github/workflows/release.yml.disabled`. Should the new format × OS matrix workflow also ship disabled (`.github/workflows/plugin-matrix.yml.disabled`) until the first example plugin compiles, or be active immediately on `workflow_dispatch` only?
  - Rec: Ship as `.github/workflows/plugin-matrix.yml.disabled` (matching `release.yml.disabled`) so pushes don't burn CI minutes before the first example plugin builds, with instructions to rename to `.yml` when ready.
<!-- syrup/plugin-matrix-workflow Q1 -->
  - **New answer:** 
<!-- end -->

## Scan plugins without crashing the host

Finds installed plugins without crashing the host. *(syrup/plugin-scanning, done)*

- **Plugin crash isolation / out-of-process scanning:** Should `AudioPluginFormatManager` run plugin discovery/scanning in a sandboxed child worker process by default so a misbehaving third-party plugin cannot crash the host during scan?
  - Rec: Yes — default to out-of-process scanning with an opt-in in-process mode for simple tools and mobile targets where subprocess spawning is restricted.
<!-- syrup/plugin-scanning Q1 -->
  - **New answer:** 
<!-- end -->

- **Hung plugins:** Should a plugin that takes longer than 30 seconds to scan be stopped, blocklisted and listed for retry?
  - Rec: Yes. One hung plugin should not block the whole scan.
<!-- syrup/plugin-scanning Q2 -->
  - **New answer:** 
<!-- end -->

- **Worker processes:** Should a scan use the host program itself as the worker, up to four at a time?
  - Rec: Yes. There is no second program to ship or sign, and the host adds one line to `main`.
<!-- syrup/plugin-scanning Q3 -->
  - **New answer:** 
<!-- end -->

- **When to try a failed plugin again:** Should a plugin that failed stay out until its files change or the user asks for a retry?
  - Rec: Yes. Otherwise a plugin that hangs would cost 30 seconds in every scan.
<!-- syrup/plugin-scanning Q4 -->
  - **New answer:** 
<!-- end -->

## Run pluginval and clap-validator on the example plugins

Runs the official plugin validators in CI. *(syrup/plugin-validation-ci, testing)*

- **CI strictness for `pluginval --rtcheck`:** Should SYRUP's CI fail the build if any example plugin triggers a heap allocation or mutex lock inside `process_block` under `pluginval --rtcheck` / `assert_no_rt_allocs`?
  - Rec: Yes — enforce zero allocations and zero locks in `process_block` as a hard CI gate on all example plugins.
<!-- syrup/plugin-validation-ci Q1 -->
  - **New answer:** 
<!-- end -->

- **Memory check:** Should validation use debug builds, so that SYRUP itself reports memory use on the audio thread?
  - Rec: Yes. This works on Windows too, where pluginval has no such check.
<!-- syrup/plugin-validation-ci Q2 -->
  - **New answer:** 
<!-- end -->

## Add per-voice polyphonic modulation

Modulates each note on its own. *(syrup/polyphonic-modulation, done)*

- **Combining sources:** Should offsets from several sources add together, with the total clamped to the parameter range?
  - Rec: Yes. This matches CLAP's model and keeps values valid.
<!-- syrup/polyphonic-modulation Q1 -->
  - **New answer:** 
<!-- end -->

- **Note end messages:** Should the synth tell the host when each note has gone silent?
  - Rec: Yes. CLAP hosts otherwise keep modulating a note that no longer sounds.
<!-- syrup/polyphonic-modulation Q2 -->
  - **New answer:** 
<!-- end -->

- **How offsets reach a voice:** Should modulation for one note come as a list next to the MIDI events, in the units of the parameter?
  - Rec: Yes. MIDI cannot name a plugin parameter, and the units match CLAP.
<!-- syrup/polyphonic-modulation Q3 -->
  - **New answer:** 
<!-- end -->

## Add popup menus and native menu bars

Popup menus and native menu bars. *(syrup/popup-menus-bars, testing)*

- **Menus in plugins:** Should popup menus open as separate top-level windows so they can extend past the editor?
  - Rec: Yes. Small editors would clip them. Mobile and AUv3 draw them inside the view.
<!-- syrup/popup-menus-bars Q1 -->
  - **New answer:** 
<!-- end -->

- **When to open a window:** Should a menu open in a window of its own only when the editor has no room for it?
  - Rec: Yes. A menu that fits stays inside, which opens faster and disturbs hosts less.
<!-- syrup/popup-menus-bars Q2 -->
  - **New answer:** 
<!-- end -->

- **Linux menu bar:** Should apps on Linux draw the menu bar themselves instead of loading GTK?
  - Rec: Yes. GTK is large, and it clashes with hosts that use another version.
<!-- syrup/popup-menus-bars Q3 -->
  - **New answer:** 
<!-- end -->

- **Custom lines in native bars:** Should native menu bars on Windows and macOS leave out lines that are components, such as sliders?
  - Rec: Yes. Those systems cannot show them there. Popup menus and drawn menu bars can.
<!-- syrup/popup-menus-bars Q4 -->
  - **New answer:** 
<!-- end -->

## Connect preset browsers to the PresetManager

*(syrup/preset-browser-ui, in-progress)*

- **Replacing and deleting:** Should saving under the name of an existing user preset show a Replace button, and should deleting need a second click?
  - Rec: Yes. Nobody loses a preset by accident, and no dialog window opens over the DAW.
<!-- syrup/preset-browser-ui Q1 -->
  - **New answer:** 
<!-- end -->

## Read and write host preset files

Reads and writes the preset files hosts use. *(syrup/preset-host-formats, testing)*

- **CLAP presets:** Should CLAP preset discovery index the native `.syruppreset` files, dropping a separate `.clap-preset` format?
  - Rec: Yes. Hosts see the same presets with one less file type.
<!-- syrup/preset-host-formats Q1 -->
  - **New answer:** 
<!-- end -->

## Build the PresetManager

Saves, finds and compares presets. *(syrup/preset-manager-core, done)*

- **Default SYRUP preset file format:** Should SYRUP's native preset format be human-readable UTF-8 JSON (`.syruppreset`, versioned with schema migration hooks) with optional compact binary/chunk export for host state blobs?
  - Rec: Yes — versioned UTF-8 JSON (`.syruppreset`) on disk for easy diffing, sharing, and debugging, with fast binary/chunk serialization for DAW project state.
<!-- syrup/preset-manager-core Q1 -->
  - **New answer:** 
<!-- end -->

- **Factory presets:** Should factory presets be read-only, with edits saved as a user copy?
  - Rec: Yes. An update can then replace factory presets without losing user work.
<!-- syrup/preset-manager-core Q2 -->
  - **New answer:** 
<!-- end -->

- **User preset folder:** Should user presets go in `Documents/<vendor>/<plugin>/Presets` on Windows, `~/Library/Audio/Presets` on macOS and `~/.local/share` on Linux?
  - Rec: Yes. People can find, copy and back them up easily.
<!-- syrup/preset-manager-core Q3 -->
  - **New answer:** 
<!-- end -->

- **What a preset leaves alone:** Should loading a preset leave bypass as it is, and return parameters that the preset does not mention to their defaults?
  - Rec: Yes. Presets then sound the same every time and never switch the plugin off.
<!-- syrup/preset-manager-core Q4 -->
  - **New answer:** 
<!-- end -->

## Add plugin editors and native parameter attachments

Connects a plugin to its window, with a basic default one. *(syrup/processor-editors, in-progress)*

- **Default editor:** Should a plugin with no editor of its own get the generic one automatically?
  - Rec: Yes. Authors can test DSP in a DAW before any UI exists.
<!-- syrup/processor-editors Q1 -->
  - **New answer:** 
<!-- end -->

- **Window size units:** Should developers give window sizes in points, with SYRUP converting them for each screen?
  - Rec: Yes. One size then looks the same on normal and high-resolution screens.
<!-- syrup/processor-editors Q2 -->
  - **New answer:** 
<!-- end -->

## Build the lock-free AudioProcessorGraph

Connects processors into a graph that can change while playing. *(syrup/processor-graph, done)*

- **Parallel processing:** Should the first version run the graph on one audio thread, with multi-core processing as a later ticket?
  - Rec: Yes. Correct routing and compensation come first, and the API can stay the same.
<!-- syrup/processor-graph Q1 -->
  - **New answer:** 
<!-- end -->

- **Feedback:** Should the graph refuse a connection that feeds sound back into itself?
  - Rec: Yes. Such a loop has no right order to run in. A plugin that wants feedback can build it with a delay line inside one processor.
<!-- syrup/processor-graph Q2 -->
  - **New answer:** 
<!-- end -->

## Detect allocations, locks and syscalls on the audio thread

Catches code that is unsafe on the audio thread. *(syrup/rt-alloc-guard, done)*

- **Default behavior of `assert_no_rt_allocs` in debug builds:** Should `syrup-audio-plugin-client` enable audio-thread allocation checking automatically in `debug_assertions` builds (with an opt-out feature for profiling)?
  - Rec: Yes — enable `assert_no_rt_allocs` by default in debug/test builds so RT bugs are caught immediately during local development.
<!-- syrup/rt-alloc-guard Q1 -->
  - **New answer:** 
<!-- end -->

- **Violation response:** Should a violation panic in tests, and log once per call site when running inside a DAW?
  - Rec: Yes. Tests must fail, but a debug plugin should not crash the owner's DAW session.
<!-- syrup/rt-alloc-guard Q2 -->
  - **New answer:** 
<!-- end -->

## Add lock-free queues, triple buffers and RT pools

Passes data between threads without locks. *(syrup/rt-lockfree-primitives, done)*

- **Existing queue crates:** Should the queues wrap `ringbuf` and `atomic-queue`, writing new code only for the triple buffer, `FixedSizeFunction` and pools?
  - Rec: Yes. Those two are already in the dependency tree, and new lock-free code is hard to get right.
<!-- syrup/rt-lockfree-primitives Q1 -->
  - **New answer:** 
<!-- end -->

- **Full queue behavior:** When a queue is full, should a push return the value to the caller as an error instead of overwriting old data?
  - Rec: Yes. Dropped events should be visible. Telemetry uses the triple buffer, where the latest value wins.
<!-- syrup/rt-lockfree-primitives Q2 -->
  - **New answer:** 
<!-- end -->

- **ringbuf version:** Should SYRUP stay on `ringbuf` 0.4 instead of the newer 0.5?
  - Rec: Yes. Version 0.5 does not build on Rust 1.85, the oldest version you accepted.
<!-- syrup/rt-lockfree-primitives Q3 -->
  - **New answer:** 
<!-- end -->

## Use less memory for sounds and samples

Instruments with many samples should load each sound once and store it small. *(syrup/sample-memory, open)*

- **Sharing:** Should instances share sounds by the content of the file, and free them when the last one is gone?
  - Rec: Yes. Two copies of one instrument then cost the samples once, even if the files have moved.
  - Current answer: yes. Q2 and Q3 are still open.
<!-- syrup/sample-memory Q1 -->
  - **New answer:** 
<!-- end -->

## Add high-quality sample-rate conversion

Converts audio between sample rates. *(syrup/sample-rate-conversion, done)*

- **Resampler crate:** Should this wrap the `rubato` crate, adding only presets and SYRUP buffer support?
  - Rec: Yes. It is pure Rust, real-time safe and covers both modes.
<!-- syrup/sample-rate-conversion Q1 -->
  - **New answer:** 
<!-- end -->

- **rubato version:** Should SYRUP use rubato 4 instead of 5?
  - Rec: Yes. Version 4 supports Rust 1.85, which is the oldest version SYRUP promises.
<!-- syrup/sample-rate-conversion Q2 -->
  - **New answer:** 
<!-- end -->

## Add SECURITY.md, SBOM output and dependency checks

Security policy and a list of what each release contains. *(syrup/sbom-security-policy, testing)*

- **Reporting channel:** Should `SECURITY.md` direct reports to GitHub private vulnerability reporting, instead of publishing an email address?
  - Rec: Yes. It is private, and no personal address is published.
<!-- syrup/sbom-security-policy Q1 -->
  - **New answer:** 
<!-- end -->

- **SBOM format:** Should the SBOM be CycloneDX, made with `cargo-cyclonedx`?
  - Rec: Yes. One format is enough until someone asks for SPDX.
<!-- syrup/sbom-security-policy Q2 -->
  - **New answer:** 
<!-- end -->

## Add the SIMDRegister abstraction

Processes several samples at once on each processor type. *(syrup/simd-register, testing)*

- **SIMD implementation on Rust 2024 stable:** Should `SIMDRegister` use stable `wide` / target-arch intrinsics (`std::arch` isolated in `syrup-dsp-simd`) rather than nightly `std::simd`, so SYRUP builds cleanly on stable Rust 1.85+?
  - Rec: Yes — use stable `std::arch` intrinsics (isolated with `// SAFETY:` proofs) so SYRUP never requires a nightly compiler.
<!-- syrup/simd-register Q1 -->
  - **New answer:** 
<!-- end -->

- **CPU detection:** Should x86 builds pick AVX2 at runtime, with SSE2 as the baseline?
  - Rec: Yes. One binary then runs on old and new CPUs.
<!-- syrup/simd-register Q2 -->
  - **New answer:** 
<!-- end -->

## Add the CPU software renderer

Draws without a graphics card. *(syrup/software-renderer, done)*

- **Matching output:** Should CPU and GPU output be allowed to differ slightly at antialiased edges, checked with an image tolerance?
  - Rec: Yes. Exact pixel equality between two rasterizers is not realistic.
<!-- syrup/software-renderer Q1 -->
  - **New answer:** 
<!-- end -->

- **The processor renderer:** Should `vello_cpu` replace `tiny-skia`?
  - Rec: Yes. It is the same engine as the graphics card path, so both draw text, gradients and shadows alike. It uses SIMD on x86 and ARM.
<!-- syrup/software-renderer Q2 -->
  - **New answer:** 
<!-- end -->

- **An imitated graphics card:** Should SYRUP draw with the processor when the system only imitates a graphics card?
  - Rec: Yes. Drawing directly is faster than an imitated card.
<!-- syrup/software-renderer Q3 -->
  - **New answer:** 
<!-- end -->

## Run plugins as standalone apps

Runs a plugin as its own app. *(syrup/standalone-runner, testing)*

- **Input feedback:** Should audio input start muted, with a visible notice, when input and output could feed back?
  - Rec: Yes. A laptop microphone and speakers can howl at first launch.
<!-- syrup/standalone-runner Q1 -->
  - **New answer:** 
<!-- end -->

- **Window library:** Should standalone windows use `winit` for the window and `muda` for the menu, the same parts Tauri builds on?
  - Rec: Yes. Both are small and run without a full Tauri setup.
<!-- syrup/standalone-runner Q2 -->
  - **New answer:** 
<!-- end -->

- **Settings on Linux:** Should the settings on Linux open from a right click on a control or with `--settings`, because menus there need a GTK window?
  - Rec: Yes. A GTK window can come with the Tauri shell.
<!-- syrup/standalone-runner Q3 -->
  - **New answer:** 
<!-- end -->

- **Apps on request:** Should `cargo syrup bundle` make the app only when `--format standalone` asks for it?
  - Rec: Yes. Most builds are for a DAW and stay faster.
<!-- syrup/standalone-runner Q4 -->
  - **New answer:** 
<!-- end -->

## Add StoreKit 2 purchases

In-app purchases on Apple systems. *(syrup/storekit-purchases, open)*

- **Receipt checks:** Should purchases be verified on the device by default, with a hook for a server check?
  - Rec: Yes. StoreKit 2 transactions are signed, so a server is optional.
<!-- syrup/storekit-purchases Q1 -->
  - **New answer:** 
<!-- end -->

## Add surround, Atmos and Ambisonics channel layouts

Surround, Atmos and Ambisonics layouts. *(syrup/surround-channel-sets, testing)*

- **Internal order:** Should SYRUP use one fixed internal channel order and convert at each format boundary?
  - Rec: Yes. Plugin code then sees the same order in every DAW.
<!-- syrup/surround-channel-sets Q1 -->
  - **New answer:** 
<!-- end -->

- **The internal order:** Which order do plugins see?
  - Rec: The order of VST3 and CLAP: left, right, centre, LFE, surrounds, then height speakers. Only AAX, which uses film order, has to be converted.
<!-- syrup/surround-channel-sets Q2 -->
  - **New answer:** 
<!-- end -->

- **Rear speakers in 7.1:** Are the plain surround speakers in 7.1 the side or the rear pair?
  - Rec: The rear pair, as in VST3 and CLAP. The side pair has its own names.
<!-- syrup/surround-channel-sets Q3 -->
  - **New answer:** 
<!-- end -->

- **Wide speakers in CLAP:** CLAP has no wide speakers. What does a 9.1.6 plugin report there?
  - Rec: A port with 16 channels and no speaker map. The channel order stays the same.
<!-- syrup/surround-channel-sets Q4 -->
  - **New answer:** 
<!-- end -->

## Add the headless SVG parser and renderer

Reads and draws SVG images. *(syrup/svg-renderer, testing)*

- **SVG crate:** Should this use `usvg` and `resvg`, without support for scripts and external links?
  - Rec: Yes. They are pure Rust, and leaving those out keeps untrusted files safe.
<!-- syrup/svg-renderer Q1 -->
  - **New answer:** 
<!-- end -->

## Build the @syrup/ui control components

Ready-made web knobs, sliders and buttons. *(syrup/syrup-ui-controls, testing)*

- **Distribution of `@syrup/ui`:** Should `@syrup/ui` live in-repo under `packages/syrup-ui/` (TypeScript + bundled ESM/IIFE output embedded directly by `syrup-gui-extra` so pure-Rust users need zero Node/npm toolchain for stock plug-and-play UIs, while web devs can also install it via npm)?
  - Rec: Yes — author in `packages/syrup-ui/` and ship a pre-built bundle embedded in `syrup-gui-extra` so Rust-only projects work with zero Node setup, while JS/TS projects can import `@syrup/ui` directly.
<!-- syrup/syrup-ui-controls Q1 -->
  - **New answer:** 
<!-- end -->

- **Styling:** Should components be styled through CSS variables and `::part()`, using shadow DOM?
  - Rec: Yes. Styles stay isolated in any framework and can still be themed.
<!-- syrup/syrup-ui-controls Q2 -->
  - **New answer:** 
<!-- end -->

- **Fine adjustment:** Should dragging with Shift held move a control ten times slower?
  - Rec: Yes. Most plugins do this.
<!-- syrup/syrup-ui-controls Q3 -->
  - **New answer:** 
<!-- end -->

- **Notes from the page:** Should notes that a page plays reach the processor through the parameter store, so that they work the same in every plugin format?
  - Rec: Yes. Nothing has to be added for each format.
<!-- syrup/syrup-ui-controls Q4 -->
  - **New answer:** 
<!-- end -->

## Build the @syrup/ui meter, scope and spectrum

Ready-made web meters, scopes and spectrum. *(syrup/syrup-ui-visualizers, done)*

- **Drawing method:** Should these draw with Canvas 2D first, adding WebGL only if measurements show a need?
  - Rec: Yes. It works in every WebView and is much simpler.
<!-- syrup/syrup-ui-visualizers Q1 -->
  - **New answer:** 
<!-- end -->

## Build the Syrup website from the reviewed design

*(syrup/syrup-website, testing)*

- **One site or two:** do the home page and the docs live in one Astro project, or separate ones?
  - Rec: One project in `website/`, with the home page at `/` and the docs from `docs-site-generator` beside it.
<!-- syrup/syrup-website Q1 -->
  - **New answer:** 
<!-- end -->

- **Demo sound:** should the demo have its own small synth and saturator, as the prototype does, or run the engine from `examples/plugins/tape-saturator`?
  - Rec: Run the real example's engine, so the site plays the plugin people can build. Keep the small synth only to feed it notes.
<!-- syrup/syrup-website Q2 -->
  - **New answer:** 
<!-- end -->

- **3D library:** load three.js from a public CDN or ship it with the site?
  - Rec: Ship it with the site, so nothing depends on another server.
<!-- syrup/syrup-website Q3 -->
  - **New answer:** 
<!-- end -->

- **When to go live:** publish as soon as it is built, or wait until the examples are on GitHub?
  - Rec: Wait for the examples, so no link is broken.
<!-- syrup/syrup-website Q4 -->
  - **New answer:** 
<!-- end -->

## Show audio and MIDI settings on phones

Lets phone users choose audio and MIDI devices. *(syrup/tauri-mobile-settings, testing)*

- **Where the settings open:** Should the settings cover the plugin page and have a button that returns to it?
  - Rec: Yes. A phone app has only one window.
<!-- syrup/tauri-mobile-settings Q1 -->
  - **New answer:** 
<!-- end -->

## Run standalone apps on Tauri v2

Runs standalone apps on Tauri. *(syrup/tauri-standalone-shell, in-progress)*

- **Tauri permissions:** Should the shell expose only SYRUP's bridge commands by default, with file system and shell access opt-in?
  - Rec: Yes. The UI needs no more than that.
<!-- syrup/tauri-standalone-shell Q1 -->
  - **New answer:** 
<!-- end -->

- **A Tauri plugin of its own:** Should the shell be a crate named `tauri-plugin-syrup` with its own workspace?
  - Rec: Yes. Tauri 2.13 needs Rust 1.92 and `wry` 0.58. Inside the main workspace it would raise the minimum Rust version of every plugin with a web window, which is 1.85 today.
<!-- syrup/tauri-standalone-shell Q2 -->
  - **New answer:** 
<!-- end -->

- **Two standalone shells:** Should the smaller `syrup::standalone` stay the default for computers, with Tauri for phones and apps that need its plugins?
  - Rec: Yes. Both share the same page, bridge, device settings and saved state, so an app can change from one to the other.
<!-- syrup/tauri-standalone-shell Q3 -->
  - **New answer:** 
<!-- end -->

## Stream meter and scope data to the WebView

Sends meter data to the web interface quickly. *(syrup/telemetry-channel, testing)*

- **High-rate meter/scope/spectrum streaming to `@syrup/ui`:** Should 60 fps meter/oscilloscope/FFT data flow over a compact binary base64/ArrayBuffer custom-protocol poll (or binary IPC frame) rather than JSON events to keep UI CPU low across multiple plugin instances?
  - Rec: Yes — use a binary ring-buffer snapshot channel (`ArrayBuffer` / custom `syrup://telemetry` frame) for scopes, spectra, and meters, reserving JSON IPC for discrete parameter/preset messages.
<!-- syrup/telemetry-channel Q1 -->
  - **New answer:** 
<!-- end -->

- **Computing the spectrum:** Should Rust compute the spectrum and send finished levels, instead of sending samples for JavaScript to analyze?
  - Rec: Yes. It is faster, and native interfaces can use the same code.
<!-- syrup/telemetry-channel Q2 -->
  - **New answer:** 
<!-- end -->

## Add the text editor widget

Native text input. *(syrup/text-editor-widget, open)*

- **Host shortcuts:** When a text field is not focused, should unhandled keys go back to the DAW?
  - Rec: Yes. The space bar must still start playback.
<!-- syrup/text-editor-widget Q1 -->
  - **New answer:** 
<!-- end -->

## Add text shaping and variable fonts

Draws text correctly in every script. *(syrup/text-shaping-fonts, testing)*

- **Default font:** Should SYRUP embed one open-licensed font as its default, with system fonts used only for missing scripts?
  - Rec: Yes. UIs then look the same on all five platforms.
<!-- syrup/text-shaping-fonts Q1 -->
  - **New answer:** 
<!-- end -->

- **The default font:** Should the built-in font be Inter?
  - Rec: Yes. It is made for interfaces, has all weights in one variable file (877 KB) and its Open Font License allows shipping it inside plugins. The licence text is next to it.
<!-- syrup/text-shaping-fonts Q2 -->
  - **New answer:** 
<!-- end -->

- **The text engine:** Should `parley` do shaping, line breaks and fallback fonts?
  - Rec: Yes. It comes from the same project as the renderer and covers Arabic, Indic, Thai, Chinese, Japanese, Korean and emoji. It raises the oldest Rust for `graphics` to 1.96.
<!-- syrup/text-shaping-fonts Q3 -->
  - **New answer:** 
<!-- end -->

## Add touch and trackpad gestures

Tap, drag, pinch and scroll. *(syrup/touch-gestures, open)*

- **Two fingers, two knobs:** Should two fingers be able to move two controls at the same time by default?
  - Rec: Yes. Touch users expect it on a mixer or synth panel.
<!-- syrup/touch-gestures Q1 -->
  - **New answer:** 
<!-- end -->

## Add the zero-delay state-variable and ladder filters

Analog-style filters that stay stable when moved fast. *(syrup/tpt-ladder-utilities, done)*

- **Ladder accuracy:** Should the ladder use one nonlinearity per stage with a fixed number of solver steps, so CPU cost never varies?
  - Rec: Yes. It sounds close to the analog circuit and has a predictable worst case.
<!-- syrup/tpt-ladder-utilities Q1 -->
  - **New answer:** 
<!-- end -->

## Add transport and player classes

Plays files and processors with play, stop and seek. *(syrup/transport-playback, done)*

- **Read-ahead underrun:** When the disk falls behind, should playback output silence and count the underrun, instead of waiting?
  - Rec: Yes. The audio thread must never wait for the disk.
<!-- syrup/transport-playback Q1 -->
  - **New answer:** 
<!-- end -->

- **One mixer for all sources:** Should one `SoundPlayer` mix files, sounds and custom sources, instead of a separate player class for each?
  - Rec: Yes. There is less to learn, and every source works together.
<!-- syrup/transport-playback Q2 -->
  - **New answer:** 
<!-- end -->

## Add UndoManager transactions over ValueTree

Undo and redo. *(syrup/undo-manager, done)*

- **History limit:** Should history be limited by total size (default 30 MB) and always keep at least 30 transactions?
  - Rec: Yes. Large edits stay bounded, and small sessions never lose recent undo steps.
<!-- syrup/undo-manager Q1 -->
  - **New answer:** 
<!-- end -->

## Export plugins for Unity

Builds plugins for Unity. *(syrup/unity-export, open)*

- **Custom Unity UI:** Should the first version use Unity's own parameter sliders, without the plugin's editor?
  - Rec: Yes. It covers mixer use, and a custom inspector can come later.
<!-- syrup/unity-export Q1 -->
  - **New answer:** 
<!-- end -->

## Build the unlock dialogs

Ready-made license entry screens. *(syrup/unlock-form-ui, open)*

- **Dialog blocking:** Should the dialog be dismissible, so a locked plugin can still be opened and looked at?
  - Rec: Yes. A user must be able to reach the rest of their session.
<!-- syrup/unlock-form-ui Q1 -->
  - **New answer:** 
<!-- end -->

## Build the reactive ValueTree

Holds app data and reports each change. *(syrup/value-tree, done)*

- **`ValueTree` thread-safety contract:** Should `ValueTree` enforce message-thread ownership with lock-free atomic mirrors for audio-thread parameter snapshots (preventing mutexes on the audio thread), or use interior `RwLock` sharing?
  - Rec: Enforce message-thread mutation on `ValueTree` with lock-free atomic/ring-buffer snapshots for the audio thread so the RT callback never locks.
<!-- syrup/value-tree Q1 -->
  - **New answer:** 
<!-- end -->

- **Binary format stability:** Should the binary format carry a version number and stay readable by every later SYRUP release?
  - Rec: Yes. DAW projects store this data for years.
<!-- syrup/value-tree Q2 -->
  - **New answer:** 
<!-- end -->

## Play video with vtome inside SYRUP

Plays video inside SYRUP windows. *(syrup/video-playback, open)*

- **Video in plugins:** Should video work inside plugin editors, not only in standalone apps?
  - Rec: Yes. `vtome`'s `embed` feature draws in a window it does not own.
<!-- syrup/video-playback Q1 -->
  - **New answer:** 
<!-- end -->

## Export plugins as VST2

Builds VST2 plugins under your signed license. *(syrup/vst2-export, open)*

- **Go ahead:** Do you hold a signed VST2 license, so this ticket should stay active?
  - Rec: Yes. If not, move it to `deferred`.
  - Current answer: yes. The owner holds a signed Steinberg VST2 license.
<!-- syrup/vst2-export Q1 -->
  - **New answer:** 
<!-- end -->

## Export plugins as VST3

Builds VST3 plugins. *(syrup/vst3-export, testing)*

- **VST3 ABI implementation strategy:** Should default VST3 export use pure-Rust COM bindings (zero C++ toolchain required out of the box) while supporting an optional C++ SDK path (`SYRUP_CUSTOM_VST3_SDK`) when custom Steinberg SDK builds are requested?
  - Rec: Yes — pure-Rust VST3 COM ABI by default (zero C++ compiler needed) with opt-in `SYRUP_CUSTOM_VST3_SDK` support.
<!-- syrup/vst3-export Q1 -->
  - **New answer:** 
<!-- end -->

- **One object or two:** Should the audio and control parts be one object instead of the two the scope names?
  - Rec: Yes. VST3 allows it, the official validator passes, and plugins need no messages between two halves. Hosts that run the halves on different computers cannot do so.
<!-- syrup/vst3-export Q2 -->
  - **New answer:** 
<!-- end -->

- **MIDI controllers:** Should MIDI controllers such as the mod wheel reach the plugin through hidden VST3 parameters?
  - Rec: Yes. VST3 sends controllers no other way.
<!-- syrup/vst3-export Q3 -->
  - **New answer:** 
<!-- end -->

- **Module info:** Should `cargo syrup bundle` write `moduleinfo.json` from the built plugin, and leave it out when this computer cannot load the plugin?
  - Rec: Yes. The file then always matches the plugin, and hosts work without it.
<!-- syrup/vst3-export Q4 -->
  - **New answer:** 
<!-- end -->

## Run a SYRUP processor inside an AudioWorklet

Runs a plugin inside a web page. *(syrup/wasm-audioworklet-runtime, open)*

- **Non-isolated fallback:** When the page is not cross-origin isolated, should parameters and meters fall back to `postMessage`, keeping audio processing inside the worklet?
  - Rec: Yes. GitHub Pages cannot set the isolation headers itself, so demos there need this path.
<!-- syrup/wasm-audioworklet-runtime Q1 -->
  - **New answer:** 
<!-- end -->

## Bundle a plugin for the browser with cargo syrup

Packages a plugin for the web. *(syrup/wasm-bundle-loader, open)*

- **First browser host:** Should plain Web Audio embedding ship first, then WAM, then WebCLAP?
  - Rec: Yes. Plain embedding is what the docs demos need, and the other two build on it.
<!-- syrup/wasm-bundle-loader Q1 -->
  - **New answer:** 
<!-- end -->

## Keep the headless crates building for wasm32

Checks that the core still builds for the web. *(syrup/wasm-ci-check, open)*

- **WASM target tier:** Should `wasm32-unknown-unknown` be verified in CI on every PR for all headless core/DSP crates (`syrup-core`, `syrup-audio-basics`, `syrup-dsp`, `syrup-audio-processors-headless`) while desktop/mobile remain the primary native plugin targets?
  - Rec: Yes — keep headless core + DSP crates `wasm32`-clean in CI from early milestones so browser/AudioWorklet export never rots.
<!-- syrup/wasm-ci-check Q1 -->
  - **New answer:** 
<!-- end -->

## Write WAV and AIFF files

Writes WAV and AIFF files. *(syrup/wav-aiff-formats, testing)*

- **Upstream audio writers into `atome`:** `atome` currently exports FLAC only. Should WAV, AIFF, Ogg Vorbis, and Opus writers be added upstream to `atome::export` so both `atome` and `syrup-audio-formats` share one tested codec layer?
  - Rec: Yes — add WAV, AIFF, Ogg Vorbis, and Opus writers upstream in `atome::export`, and wrap them in `syrup-audio-formats`'s `AudioFormatWriter` trait.
<!-- syrup/wav-aiff-formats Q1 -->
  - **New answer:** 
<!-- end -->

- **Files over 4 GB:** Should WAV writing switch to RF64 automatically when a file passes 4 GB?
  - Rec: Yes. Long multichannel recordings would otherwise be corrupted.
<!-- syrup/wav-aiff-formats Q2 -->
  - **New answer:** 
<!-- end -->

- **Where the writers live now:** Should the writers start in `syrup-audio-formats` and move to `atome::export` later, which `atome-audio-writers` tracks?
  - Rec: Yes. It gives SYRUP the writers now, and a new atome release needs the owner.
<!-- syrup/wav-aiff-formats Q3 -->
  - **New answer:** 
<!-- end -->

## Embed plugin editors in Wayland hosts

Shows plugin windows in Wayland hosts. *(syrup/wayland-plugin-embedding, open)*

- **WebView on Wayland:** If WebKitGTK cannot embed in a foreign Wayland surface, should the WebView open in its own floating window there?
  - Rec: Yes. The editor still works, and native GUIs keep true embedding.
<!-- syrup/wayland-plugin-embedding Q1 -->
  - **New answer:** 
<!-- end -->

## Support native Wayland windows

Native windows on Wayland. *(syrup/wayland-windowing, open)*

- **Session choice:** Should standalone apps use Wayland when available and X11 otherwise, with an override variable?
  - Rec: Yes. This is the normal order on current distros.
<!-- syrup/wayland-windowing Q1 -->
  - **New answer:** 
<!-- end -->

## Draw native components in a browser through WebGPU

Show native components on a web page. *(syrup/webgpu-canvas, open)*

- **Without WebGPU:** Should the canvas use the processor renderer in browsers without WebGPU?
  - Rec: Yes. The renderer exists already and the picture stays the same.
<!-- syrup/webgpu-canvas Q1 -->
  - **New answer:** 
<!-- end -->

## Recover when the web page's process crashes

Reloads the plugin window if its browser process crashes. *(syrup/webview-crash-recovery, in-progress)*

- **Repeated crashes:** Should SYRUP stop reloading after three crashes within a minute?
  - Rec: Yes. A page that always crashes would otherwise reload forever.
<!-- syrup/webview-crash-recovery Q1 -->
  - **New answer:** 
<!-- end -->

## Build the WebView end-to-end test driver

Tests web interfaces automatically. *(syrup/webview-e2e-driver, open)*

- **Driver method:** Should the driver use SYRUP's own bridge to simulate input, instead of a separate WebDriver on each OS?
  - Rec: Yes. WebDriver support is uneven across WebView engines, and one method then covers all of them.
<!-- syrup/webview-e2e-driver Q1 -->
  - **New answer:** 
<!-- end -->

## Make WebView editors cheap and stable

Keeps web plugin windows fast and stable. *(syrup/webview-lifecycle, done)*

- **Windows WebView2 shared environment pooling:** Should multiple instances of a SYRUP plugin inside the same DAW process automatically share one WebView2 user-data environment (drastically cutting per-instance RAM and startup time)?
  - Rec: Yes — pool one shared WebView2 environment per plugin vendor/process by default with an opt-out for strict isolation.
<!-- syrup/webview-lifecycle Q1 -->
  - **New answer:** 
<!-- end -->

- **Keyboard focus:** Should the keyboard go back to the DAW after each mouse click in the plugin, except in text fields and lists?
  - Rec: Yes. The space bar then still starts playback. People who move through the plugin with Tab keep the keyboard there.
<!-- syrup/webview-lifecycle Q2 -->
  - **New answer:** 
<!-- end -->

- **Page state:** Should pages choose what to keep when the window closes (`syrup.keep`), instead of SYRUP keeping each closed page in memory?
  - Rec: Yes. A hidden page costs tens of megabytes for each plugin, and a project can hold a hundred.
<!-- syrup/webview-lifecycle Q3 -->
  - **New answer:** 
<!-- end -->

- **Kept state in projects:** Should these kept values stay out of the saved project?
  - Rec: Yes. Opening another tab would otherwise mark the project as changed.
<!-- syrup/webview-lifecycle Q4 -->
  - **New answer:** 
<!-- end -->

## Embed a WebView inside plugin editors

Shows the React interface inside a DAW. *(syrup/webview-plugin-host, testing)*

- **Missing WebView2:** When the WebView2 runtime is missing, should the editor show a message with an install link and the generic parameter editor?
  - Rec: Yes. The plugin stays usable instead of opening a blank window.
<!-- syrup/webview-plugin-host Q1 -->
  - **New answer:** 
<!-- end -->

## Expose a public WGSL shader and compute API

Lets developers write their own graphics shaders. *(syrup/wgsl-shader-api, testing)*

- **Shader authoring language:** Should SYRUP standardize on **WGSL** (native to `wgpu` and WebGPU, zero external shader-compiler binary required) with optional build-time GLSL/Slang translation via `naga`?
  - Rec: Yes — WGSL as the primary first-class shader language, with optional `naga`-backed GLSL front-end support for porting existing shaders.
<!-- syrup/wgsl-shader-api Q1 -->
  - **New answer:** 
<!-- end -->

- **Without a GPU:** When only the software renderer is available, should a shader component call a plugin-supplied fallback paint function?
  - Rec: Yes. The plugin still opens, and the author decides what appears.
<!-- syrup/wgsl-shader-api Q2 -->
  - **New answer:** 
<!-- end -->

- **Access to the graphics card:** Should components get the `wgpu` device itself for passes of their own, next to the simple `Shader` type?
  - Rec: Yes. Every kind of pass is possible, and `Shader` covers the usual case in a few lines. A new major version of `wgpu` then also needs a new version of SYRUP.
<!-- syrup/wgsl-shader-api Q3 -->
  - **New answer:** 
<!-- end -->

## Support Windows MIDI Services 2.0

The new Windows MIDI 2.0 system. *(syrup/windows-midi-services, open)*

- **Windows MIDI Services 2.0 packaging:** Since Windows MIDI Services requires Windows SDK `10.0.20348.0+` and runtime package presence, should it be feature-gated (`windows-midi-services`) with graceful runtime fallback to WinRT/WinMM when absent?
  - Rec: Yes — opt-in `windows-midi-services` feature with automatic runtime fallback to WinRT BLE or WinMM on older Windows builds.
<!-- syrup/windows-midi-services Q1 -->
  - **New answer:** 
<!-- end -->

## Stamp version details into Windows plugins

*(syrup/windows-version-resource, done)*

- **Where the resource is made:** Should `cargo syrup bundle` write it into the finished file, or should `syrup-build` compile it from `build.rs`?
  - Rec: `cargo syrup bundle`, because existing plugins then get it without changing their `build.rs`, and it must happen before signing.
<!-- syrup/windows-version-resource Q1 -->
  - **New answer:** 
<!-- end -->

- **Company name:** Where does the company name come from?
  - Rec: `vendor` in `[package.metadata.syrup]`, which `cargo syrup new` fills in. Without it the field is left out, because Cargo's `authors` can hold private email addresses.
<!-- syrup/windows-version-resource Q2 -->
  - **New answer:** 
<!-- end -->

## Fall back safely when running under WINE

Keeps drawing working under WINE. *(syrup/wine-render-fallback, open)*

- **Override:** Should an environment variable force a renderer, so users can work around a bad driver?
  - Rec: Yes. It turns many support cases into a one-line fix.
<!-- syrup/wine-render-fallback Q1 -->
  - **New answer:** 
<!-- end -->

## Add audio workgroups, playhead and load measuring

Host tempo and position, and Apple audio thread groups. *(syrup/workgroups-playhead, testing)*

- **Missing transport data:** Should playhead fields be `Option`, so a plugin can tell "host did not say" from a default such as 120 BPM?
  - Rec: Yes. Invented tempo values cause sync bugs that are hard to trace.
<!-- syrup/workgroups-playhead Q1 -->
  - **New answer:** 
<!-- end -->

## Create the syrup-* workspace crates and umbrella feature routing

How the project is split into crates. *(syrup/workspace-crate-layout, done)*

- **Empty crates:** Should a crate be added only when its first working code lands, instead of creating all 24 names up front?
  - Rec: Yes. Empty crates are placeholders, which `AGENTS.md` forbids.
<!-- syrup/workspace-crate-layout Q1 -->
  - **New answer:** 
<!-- end -->

- **Default features:** Should the umbrella `syrup` crate default to the headless plugin set (core, events, data structures, audio basics, DSP, processors), with GUI, WebView, video and legacy parts opt-in?
  - Rec: Yes. Default builds stay small, and a GUI is one feature flag away.
<!-- syrup/workspace-crate-layout Q2 -->
  - **New answer:** 
<!-- end -->

- **Doc comments:** Should public functions carry short doc comments, although `AGENTS.md` bans explanatory comments?
  - Rec: Yes. The documentation site and code editors are built from them.
<!-- syrup/workspace-crate-layout Q3 -->
  - **New answer:** 
<!-- end -->

## Use Oboe on Android with an OpenSL ES fallback

Reliable low-delay sound on Android. *(atome/android-oboe-backend, open)*

- **Building Oboe:** Should Oboe be built from its C++ source through the Android NDK?
  - Rec: Yes. The NDK is already required for Android builds.
<!-- atome/android-oboe-backend Q1 -->
  - **New answer:** 
<!-- end -->

## Add aggregate devices, channel names and iOS audio sessions

Better device support on Mac and iPhone. *(atome/apple-aggregate-devices, open)*

- **Session owner:** Should atome leave the iOS audio session alone when it runs inside a plugin?
  - Rec: Yes. The host app owns the session there.
<!-- atome/apple-aggregate-devices Q1 -->
  - **New answer:** 
<!-- end -->

## Add the optional DirectSound backend

Sound on very old Windows setups. *(atome/directsound-backend, open)*

- **Off by default:** Should DirectSound stay off unless the feature is turned on?
  - Rec: Yes. Current Windows versions run it on top of WASAPI, which adds delay.
<!-- atome/directsound-backend Q1 -->
  - **New answer:** 
<!-- end -->

## Add duplex input and output with drift correction

Record on one device and play on another without them drifting apart. *(atome/duplex-drift-correction, open)*

- **When to resample:** Should resampling run only when the two devices use different clocks?
  - Rec: Yes. One device then keeps its exact samples.
<!-- atome/duplex-drift-correction Q1 -->
  - **New answer:** 
<!-- end -->

## Write Ogg Vorbis and Opus files

Save audio as small, free formats. *(atome/export-ogg-vorbis-opus, open)*

- **C encoders:** Should both use the reference C encoders behind their own features?
  - Rec: Yes. They sound best, and only programs that write these files need a C compiler.
<!-- atome/export-ogg-vorbis-opus Q1 -->
  - **New answer:** 
<!-- end -->

## Write WAV and AIFF files

Save audio as the two most common uncompressed files. *(atome/export-wav-aiff, open)*

- **Files over 4 GB:** Should WAV files switch to RF64 once they pass 4 GB?
  - Rec: Yes. A plain WAV header cannot hold a larger size.
<!-- atome/export-wav-aiff Q1 -->
  - **New answer:** 
<!-- end -->

- **Extra dependency:** Should the writers be written in atome without a new dependency?
  - Rec: Yes. Both headers are small and fixed.
<!-- atome/export-wav-aiff Q2 -->
  - **New answer:** 
<!-- end -->

## Host CLAP plugins

Load CLAP plugins, as atome already does for VST3 and AU. *(atome/host-clap-plugins, open)*

- **CLAP bindings:** Should this use the `clap-sys` crate?
  - Rec: Yes. SYRUP exports through the same crate.
<!-- atome/host-clap-plugins Q1 -->
  - **New answer:** 
<!-- end -->

## Host LV2 plugins

Load LV2 plugins, mostly used on Linux. *(atome/host-lv2-plugins, open)*

- **Reading manifests:** Should the manifests be read in Rust instead of through the `lilv` C library?
  - Rec: Yes. Windows and macOS builds then need nothing extra.
<!-- atome/host-lv2-plugins Q1 -->
  - **New answer:** 
<!-- end -->

## Host VST2 and LADSPA plugins

Load two old plugin formats. *(atome/host-vst2-ladspa, open)*

- **Off by default:** Should both stay out of the `plugins` feature?
  - Rec: Yes. VST2 needs a license that most users do not have.
<!-- atome/host-vst2-ladspa Q1 -->
  - **New answer:** 
<!-- end -->

## Add JACK as an optional Linux backend

Lets Linux users route sound through JACK. *(atome/linux-jack-output, open)*

- **Loading JACK:** Should JACK be loaded while running, so that a program still starts when it is not installed?
  - Rec: Yes. One build then works on every distribution.
<!-- atome/linux-jack-output Q1 -->
  - **New answer:** 
<!-- end -->

## Build and test atome on ARM64 and x86 for every platform

Makes sure atome works on both processor types everywhere. *(atome/test-arm64-and-x86, open)*

- **Oldest Rust version:** Should atome state Rust 1.85 as its oldest version, which means moving `ringbuf` from 0.5 back to 0.4?
  - Rec: Yes. SYRUP promises 1.85, and `ringbuf` 0.5 does not build on it.
<!-- atome/test-arm64-and-x86 Q1 -->
  - **New answer:** 
<!-- end -->

## Add low-latency shared and exclusive WASAPI modes

Lower delay on Windows without special drivers. *(atome/windows-low-latency-shared, open)*

- **Where the code goes:** Should these modes be a WASAPI backend inside atome instead of changes to `cpal`?
  - Rec: Yes. atome can ship it without waiting for another project.
<!-- atome/windows-low-latency-shared Q1 -->
  - **New answer:** 
<!-- end -->

## Capture live camera video

Show a camera as a video source. *(vtome/camera-capture, open)*

- **Permission:** Should vtome report a refused camera permission as its own error?
  - Rec: Yes. The app can then tell the user what to change.
<!-- vtome/camera-capture Q1 -->
  - **New answer:** 
<!-- end -->

## Draw video inside plugin windows

Play video in a plugin editor inside a DAW. *(vtome/embed-in-plugin-window, open)*

- **Shared graphics device:** Should an application be able to give vtome its own `wgpu` device?
  - Rec: Yes. SYRUP and vtome then share pictures without copying them.
<!-- vtome/embed-in-plugin-window Q1 -->
  - **New answer:** 
<!-- end -->

## Build and test vtome on ARM64 and x86 for every platform

Makes sure vtome works on both processor types everywhere. *(vtome/test-arm64-and-x86, open)*

- **Graphics in CI:** Should CI run the drawing tests on a software graphics driver?
  - Rec: Yes. Hosted machines have no graphics card.
<!-- vtome/test-arm64-and-x86 Q1 -->
  - **New answer:** 
<!-- end -->
