# Security

## Report a problem

Report security problems in private, through GitHub: open the **Security** tab of this repository and choose **Report a vulnerability**. Please do not open a public issue.

Tell us which version you use, what an attacker can do, and how to repeat it.

## What counts

SYRUP reads files, presets, network messages and web pages that can come from anyone. Crashes, endless loops, large memory use, or access outside a chosen folder through such data are security problems. So are weak or wrongly used signatures and encryption.

Plugins that you host run with the rights of your app. What a hosted plugin does is not a problem in SYRUP.

## Versions

Fixes go into the newest version.

## Fuzzing

`make fuzz` feeds random data to everything in SYRUP that reads files, presets, plugin states, keys, MIDI and OSC. It needs nightly Rust and `cargo install cargo-fuzz`. A run on Linux does the same every week.

- `make fuzz TARGET=audio SECONDS_EACH=600` runs one target for longer
- Data that breaks something lands in `fuzz/artifacts`. Repeat it with `cargo +nightly fuzz run audio <file>`
- Panics inside the audio decoders do not count, because SYRUP turns them into errors. Panics that get out do

## Dependencies

`make check-dependencies` compares all dependencies with the RustSec database and checks their licences. `deny.toml` lists the exceptions with reasons. `make sbom` lists everything SYRUP contains, in the CycloneDX format.
