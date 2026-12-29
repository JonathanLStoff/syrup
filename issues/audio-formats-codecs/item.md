---
created: 2026-12-23
updated: 2026-12-24
type: epic
status: open
priority: high
labels: [dsp]
---

# Audio File Formats, Codecs & Legacy Media

## Goal

Provide unified audio file reading, writing, sampler playback, and legacy media parity (`syrup-audio-formats` and headless playback/CD utilities in `syrup-audio-utils`), built on `atome`'s Symphonia + OS-native codec pipeline.

## Scope

- **Core Traits & Sampler**: `AudioFormat`, `AudioFormatReader`, `AudioFormatWriter`, `AudioFormatManager`, `SamplerSound`, `SamplerVoice`.
- **Uncompressed**: WAV (`WavAudioFormat`), AIFF (`AiffAudioFormat`).
- **Lossless / Lossy Cross-Platform**: FLAC read/write (`flacenc` + Symphonia / optional bundled codec), Ogg Vorbis read/write, Opus read/write (48 kHz decode + encode via opt-in feature), MP3 read, and external LAME binary encoder (`LAMEEncoderAudioFormat` behind `legacy-lame`).
- **OS-Native (No Patent-Pooled Bundled Codecs)**: `CoreAudioFormat` (macOS/iOS CAF/AAC via AudioToolbox), `WindowsMediaAudioFormat` (Windows Media Foundation), and Android MediaCodec.
- **Playback & Legacy Media (`syrup-audio-utils` headless)**: `AudioSourcePlayer`, `AudioTransportSource`, `AudioProcessorPlayer`, `SoundPlayer`, plus `AudioCDReader` / `AudioCDBurner` behind `legacy-cd`.

## Architecture References

- [ADR-0001](../../docs/adr/0001-vision-license-and-atome-foundation.md)
- [docs/modules.md](../../docs/modules.md)

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `audio-format-traits`: Define the audio format reader, writer and manager
- `wav-aiff-formats`: Write WAV and AIFF files
- `compressed-audio-formats`: Write FLAC, Ogg Vorbis and Opus files
- `lame-mp3-encoder`: Encode MP3 through an external LAME binary
- `os-native-codecs`: Read and write AAC through the operating system
- `sampler-voices`: Add SamplerSound and SamplerVoice
- `transport-playback`: Add transport and player classes
- `legacy-audio-cd`: Read and burn audio CDs behind legacy-cd

## Comments

### 2026-12-24T20:33:42Z · @antigravity

Scope details confirmed from feature audit (2026-12-24): include 32-bit integer WAV export, Opus read/write up to 8 channels, native Android MediaCodec (M4A/AAC) wrapper, MP3 reading enabled by default, and hardened malformed-file parsing (tracked alongside security-hardening-sbom-pluginval).
