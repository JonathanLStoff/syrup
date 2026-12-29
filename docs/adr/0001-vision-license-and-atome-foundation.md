# ADR-0001: Vision, MITNC-1.0 Licensing, Rust 2024, and `atome`/`vtome` Foundation

- **Status:** Accepted
- **Date:** 2026-12-23
- **Source:** Human-approved during initial architecture grilling session (2026-12-23)

## Context

SYRUP (*Signal Yielding Rust Universal Plugin*) is a full-featured, real-time-safe Rust framework for building cross-platform audio plugins, plugin hosts, and audio applications across desktop and mobile operating systems.

Building an entire multimedia, audio device, codec, video, and plugin-hosting stack from scratch in isolation would duplicate mature, first-party Rust infrastructure already owned and maintained by the project owner:

- **`atome`** — real-time `cpal`-based audio engine with generic sample types (`i8`..`f64`), sample-accurate lock-free output scheduling, capture streams, multi-device routing, VST3/AU/AUv3 hosting, 14 built-in DSP effects, Symphonia + OS-native AAC + Opus import, and pure-Rust FLAC export.
- **`vtome`** — cross-platform video engine with pure-Rust MP4/Matroska demuxing, OS-native H.264 decode/encode (VideoToolbox, Media Foundation, MediaCodec, GStreamer), AV1 encoding, still images, `wgpu` rendering, and `atome`-clock synchronization.

At the same time, SYRUP requires clear licensing terms, a modern Rust toolchain baseline, strict `unsafe` isolation, and independent identity free of third-party framework branding.

## Decision

1. **Purpose & Positioning:** SYRUP is an independent, batteries-included, real-time-safe, cross-platform Rust framework for audio plugins, plugin hosts, and standalone audio applications. No external C++ framework branding or references appear anywhere in the repository.
2. **License (`MITNC-1.0`):** SYRUP is licensed under the **MIT + NO CLAUDE License (MITNC-1.0)** (`SPDX-License-Identifier: LicenseRef-MITNC-1.0`), declared via `license-file = "LICENSE"` in workspace manifests, with zero commercial revenue tiers or copyleft obligations for compliant users. Claude-specific repository configuration files (`CLAUDE.md`, `.claude/`) are excluded from the repository.
3. **`atome` and `vtome` as First-Party Foundations:**
   - **`atome`** is SYRUP's low-level audio I/O, mixer, audio codec, and plugin-hosting foundation. Shared audio device backends (ALSA, JACK, Oboe, DirectSound, OpenSL ES, duplex, clock drift correction), codec additions, and host format expansions are pushed upstream into `atome` and wrapped/extended by `syrup-*` crates.
   - **`vtome`** is the base for `syrup-video`, providing OS-native video decode/encode, `wgpu` surface compositing, and `atome`-clock-synced playback, extended by SYRUP with cross-platform camera capture.
   - Pragmatic, permissively licensed Rust ecosystem crates are used behind SYRUP traits where appropriate; C/C++ FFI is restricted strictly to OS APIs and C-ABI plugin SDKs.
4. **Codec & Third-Party SDK Policy (Inherited from `atome` & `vtome`):**
   - Patent-pooled codecs (AAC, H.264) are delegated exclusively to operating-system decoders/encoders (AudioToolbox/VideoToolbox, Media Foundation, MediaCodec, GStreamer) and never bundled.
   - Proprietary or copyleft third-party SDKs (ASIO, VST2, AAX, ARA, FFTW, Intel MKL) are strictly opt-in behind Cargo feature flags and external SDK path configuration.
5. **Rust Toolchain & `unsafe` Isolation:**
   - SYRUP targets **Rust Edition 2024** with an MSRV policy of latest stable minus 2 (initial floor **1.85+**).
   - High-level crates enforce `#![forbid(unsafe_code)]`; all `unsafe` code is isolated into dedicated FFI, SIMD, and real-time-allocation-free backend crates with `// SAFETY:` invariants on every `unsafe` block.

## Consequences

- **Positive:** Immediate reuse of tested, owner-controlled audio (`atome`) and video (`vtome`) engines accelerates delivery and shares improvements across projects. Clear legal boundaries keep patent-encumbered codecs and proprietary SDKs out of default builds. `#![forbid(unsafe_code)]` keeps application-facing crates memory-safe.
- **Negative:** Using `MITNC-1.0` requires `license-file = "LICENSE"` rather than a standard OSI SPDX string in Cargo manifests, and upstreaming shared features to `atome`/`vtome` requires coordinated versioning (mitigated by local path overrides during co-development).

## Alternatives Considered

- **Standard MIT or Dual AGPLv3/Commercial Licensing:** Rejected in favor of `MITNC-1.0` with zero revenue tiers.
- **Zero-dependency from-scratch reimplementation:** Rejected because reimplementing audio I/O, codecs, video pipelines, and text shaping duplicates `atome`, `vtome`, and mature Rust crates without user benefit.
- **Thin bindings over C/C++ libraries everywhere:** Rejected in favor of idiomatic, real-time-safe Rust APIs with FFI strictly at OS and plugin-ABI boundaries.

## Source Files

- [LICENSE](../../LICENSE)
- [Cargo.toml](../../Cargo.toml)
- [crates/syrup/Cargo.toml](../../crates/syrup/Cargo.toml)
- [AGENTS.md](../../AGENTS.md)
- [docs/architecture.md](../architecture.md)
