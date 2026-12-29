---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: audio-devices-midi
labels: [midi, dsp]
blocked_by: ['@audio-buffers-channels', '@midi-event-buffer']
closed: 2026-12-28
---

# Build the Synthesiser and MPESynthesiser

**TLDR:** Base for polyphonic and MPE instruments.

## Scope

Part of `audio-devices-midi`, which holds the full goal and references.

- [x] Polyphonic voices, voice stealing, sustain
- [x] MPE zone layouts and per-note expression

## Design questions

❓ **Q1** - **Voice stealing**: Should the default steal the oldest released voice first, then the quietest held voice, always protecting the lowest held note?

➡️ Yes. This is the least audible order, and a custom rule can replace it.

---

❓ **Q2** - **Automatic MPE**: Should the synth switch to MPE by itself when a controller sends the MPE setup message?

➡️ Yes. MPE keyboards send it when they connect, so players need no setting.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T14:58:22Z · @issuectl

Shipped syrup::dsp::synth with voice stealing, sustain, MPE zones and MIDI 2.0 note bends. 400,000 random messages ran without a crash or an allocation.
