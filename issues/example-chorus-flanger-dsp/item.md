---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: normal
epic: example-plugins-showcase
labels: [dsp, rt-safety]
parent: example-chorus-flanger
blocked_by: ['@example-workspace-scaffold', '@dsp-dynamics-delay', '@dsp-oscillators-phaser']
---

# Build the Stereo Chorus & Flanger audio engine

**TLDR:** The sound part of the Stereo Chorus & Flanger example plugin.

## Scope

Part of `example-chorus-flanger`, which holds the full goal and references.

- [x] **DSP**: Multi-voice modulated delay engine supporting 2/4/6-voice stereo chorus and through-zero/classic flanger modes, LFO rate (Hz or tempo-synced), depth, stereo phase spread, positive/negative feedback, high-pass dry protection, and mix.
- [x] State save and restore, smoothed parameters, and no allocation or locks while processing
- [ ] Runs in a DAW with the generic editor

## Design questions

❓ **Q1** - **Through-zero flanging support**: Should the flanger mode include true through-zero delay offset (with small reported latency) in addition to classic zero-latency flanging?

➡️ Yes — provide classic zero-latency flanging by default plus a Through-Zero toggle that reports its fixed delay offset to the host.

---

❓ **Q2** - **Tempo-synced LFO**: Should a synced LFO lock its phase to the song position, so every playback sounds the same?

➡️ Yes. Bounces then match what was heard.

---

❓ **Q3** - **Voices and stereo**: Should the voice count be shared between left and right, so 4 voices means 2 on each side?

➡️ Yes. The voices then stay evenly spread at every stereo setting.

---

❓ **Q4** - **Through-zero delay**: Should through-zero mode hold the dry signal back by a fixed 5 ms?

➡️ Yes. It is long enough for a deep sweep and short enough to play along with.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q4: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-29T02:33:14Z · @claude

Built and measured with a test program: synced playback repeats exactly, bypass is exact, changes do not click, and processing does not allocate. The CLAP, VST3 and AAX validators pass. Not run in a real DAW yet.
