---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: in-progress
priority: normal
epic: processors-and-hosting
labels: [host, gui]
blocked_by: ['@parameters-state', '@basic-widgets']
---

# Add plugin editors and native parameter attachments

**TLDR:** Connects a plugin to its window, with a basic default one.

## Scope

Part of `processors-and-hosting`, which holds the full goal and references.

- [x] `AudioProcessorEditor` with resizing
- [ ] `GenericAudioProcessorEditor` built from the parameters
- [ ] Slider, combo box and button attachments

## Design questions

❓ **Q1** - **Default editor**: Should a plugin with no editor of its own get the generic one automatically?

➡️ Yes. Authors can test DSP in a DAW before any UI exists.

---

❓ **Q2** - **Window size units**: Should developers give window sizes in points, with SYRUP converting them for each screen?

➡️ Yes. One size then looks the same on normal and high-resolution screens.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T14:36:18Z · @claude

Editors work in CLAP and VST3 with resizing, and plugins without one get a WebView editor made from their parameters. Missing: native controls and attachments, which wait for basic-widgets. The VST3 window has only been checked by the validator.
