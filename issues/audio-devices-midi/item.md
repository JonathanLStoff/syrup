---
created: 2026-12-23
updated: 2026-12-23
type: epic
status: open
priority: high
labels: [rt-safety, midi]
---

# Audio Basics, Real-Time Devices, MIDI 2.0/CI & OSC

## Goal

Deliver SYRUP's real-time audio buffer primitives, cross-platform hardware audio & MIDI I/O (upstreaming shared device backends into `atome`), MIDI 1.0/MPE/UMP/MIDI-CI protocols, and OSC networking (`syrup-audio-basics`, `syrup-audio-devices`, `syrup-midi-ci`, `syrup-osc`).

## Scope

- **`syrup-audio-basics`**: Generic `AudioBuffer`, `AudioChannelSet` (mono through surround/Ambisonics), MIDI message buffers, MPE (`MPESynthesiser`, zone layouts), polyphonic `Synthesiser`, resamplers/interpolators (`LinearInterpolator`, `LagrangeInterpolator`, `CatmullRomInterpolator`, `WindowedSincInterpolator`, `ZeroOrderHoldInterpolator`), `FloatVectorOperations`, and `ScopedNoDenormals`.
- **`syrup-audio-devices`** (built on & upstreamed to `atome`): `AudioDeviceManager`, `AudioIODevice`, `SystemAudioVolume`, duplex operation & clock drift compensation across:
  - Windows: WASAPI (shared, exclusive, `sharedLowLatency`), DirectSound (`legacy-directsound`), ASIO (opt-in external/bundled SDK feature).
  - macOS / iOS: CoreAudio (low-latency aggregate devices, drift compensation, physical sub-device channel naming).
  - Linux: ALSA (default), JACK (opt-in feature).
  - Android: Oboe (default, with optional stabilized callback), OpenSL ES (`legacy-opensles`).
- **MIDI & Protocols (`syrup-audio-devices`, `syrup-midi-ci`, `syrup-osc`)**: MIDI 1.0, MPE, Universal MIDI Packets (UMP / MIDI 2.0) backend, MIDI-CI (Discovery, Profiles, Property Exchange) across CoreMIDI, WinMM, WinRT MIDI/BLE (Win10 1809+), Windows MIDI Services 2.0 (opt-in SDK 10.0.20348.0+), ALSA, iOS, and Android; plus `syrup-osc` UDP/TCP OSC messaging.

## Architecture References

- [ADR-0001](../../docs/adr/0001-vision-license-and-atome-foundation.md)
- [docs/platforms.md](../../docs/platforms.md)

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `audio-buffers-channels`: Build AudioBuffer and AudioChannelSet
- `midi-messages`: Add MIDI 1.0 messages and UMP types
- `mpe-synthesiser`: Build the Synthesiser and MPESynthesiser
- `sample-interpolators`: Add the resampling interpolators
- `audio-device-manager`: Build AudioDeviceManager on top of atome
- `atome-windows-audio`: Complete the Windows audio backends in atome
- `atome-apple-audio`: Complete the CoreAudio backends in atome
- `atome-linux-audio`: Complete the ALSA and JACK backends in atome
- `atome-android-audio`: Complete the Oboe and OpenSL ES backends in atome
- `duplex-clock-drift`: Add duplex I/O with clock drift correction to atome
- `midi-device-io`: Add MIDI device input and output on every platform
- `windows-midi-services`: Support Windows MIDI Services 2.0
- `osc-messaging`: Add OSC over UDP and TCP
