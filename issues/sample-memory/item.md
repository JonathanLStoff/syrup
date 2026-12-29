---
created: 2026-12-29
updated: 2026-12-29
type: improvement
status: open
priority: normal
epic: core-events-data
labels: [dsp]
blocked_by: ['@memory-baseline']
---

# Use less memory for sounds and samples

**TLDR:** Instruments with many samples should load each sound once and store it small.

## Scope

Part of `core-events-data`, which holds the full goal and references.

- [ ] Share one decoded sound between all instances in the same process
- [ ] Do not keep a second full copy after a change of the sample rate
- [ ] Compare with the result of `memory-baseline`

## Facts

- `AudioFormatReader::read_all` decodes to 32-bit floating point, which takes twice the memory of a 16-bit file.
- `crates/syrup-audio-utils/src/source.rs` shares one buffer between sources, but makes a second copy for each source when the device runs at another sample rate.
- `example-multisampler-dsp` decided on samples in memory instead of streaming from the disk.

## Design questions

❓ **Q1** - **Sharing**: Should instances share sounds by the content of the file, and free them when the last one is gone?

➡️ Yes. Two copies of one instrument then cost the samples once, even if the files have moved.

---

❓ **Q2** - **16-bit storage**: Should sounds from 16-bit files stay in 16 bits in memory and be converted while they play?

➡️ Yes, if the measurement shows that playback stays fast enough. It halves the memory without a loss.

---

❓ **Q3** - **Streaming**: Should streaming long samples from the disk be a ticket of its own?

➡️ Yes. It needs reading ahead and changes how voices start.

## Decided

- 2026-12-29, Q1: yes. Q2 and Q3 are still open.
