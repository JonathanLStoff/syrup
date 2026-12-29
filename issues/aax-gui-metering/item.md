---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: in-progress
priority: normal
epic: plugin-format-wrappers
labels: [gui]
parent: aax-native-bridge-audiosuite
blocked_by: ['@aax-realtime-native', '@webview-plugin-host', '@accessibility-hooks', '@aax-pro-tools-check']
---

# Add AAX editors, metering and control surfaces

**TLDR:** Shows plugin windows, meters and control-surface support inside Pro Tools.

## Scope

Part of `aax-native-bridge-audiosuite`, which holds the full goal and references.

- [ ] WebView and native editors in the Pro Tools window
- [ ] Gain-reduction metering, EUCON page tables, VoiceOver
- [ ] 2.10 features: DPI scaling, `AAX_CTaskAgent`, `AAX_CSessionDocumentClient`, PTSL

## Facts

- DPI scaling and the session APIs need AAX SDK 2.10 or later.

## Design questions

❓ **Q1** - **Page tables**: Should page tables be generated from parameter order by default, with an optional hand-written file?

➡️ Yes. Every plugin works on a control surface without extra effort.

---

❓ **Q2** - **Gain reduction**: How does a plugin report gain reduction?

➡️ `AudioProcessor::gain_reduction` in decibels, and a flag in the descriptor so that Pro Tools knows about the meter.

---

❓ **Q3** - **Getting page tables**: How does the bundler learn the parameters?

➡️ It loads the built plugin and asks it. `aax-page-tables` in `Cargo.toml` names a file to use instead.

---

❓ **Q4** - **Session features**: Should task agents, session documents and PTSL stay in this ticket?

➡️ No. They are now in `aax-session-apis`.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q4: yes, the recommended answer, chosen by the agent under the owner's standing approval.
