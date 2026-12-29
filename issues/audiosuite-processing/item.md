---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: normal
epic: plugin-format-wrappers
labels: [dsp]
parent: aax-native-bridge-audiosuite
blocked_by: ['@aax-realtime-native']
---

# Add offline processing and AudioSuite

**TLDR:** Processes whole clips offline, including Pro Tools AudioSuite.

## Scope

Part of `aax-native-bridge-audiosuite`, which holds the full goal and references.

- [x] Clip rendering, analysis passes, handles and tails, region selection, progress and cancel
- [x] `AAX_CHostProcessor` callbacks mapped to the Rust trait

## Facts

- `AAX_CHostProcessor.h` exists in the local 2.3.2 SDK, and the `DemoDelay_HostProcessor` example is in the downloaded 2.10.0 SDK.

## Design questions

❓ **Q1** - **Offline processing trait shape across formats**: Should `AudioSuite` share a single unified `OfflineAudioProcessor` trait in `syrup-audio-processors-headless` (reusable by AAX AudioSuite, ARA offline analysis, and standalone batch processing), rather than an AAX-only trait?

➡️ Yes — define a format-agnostic `OfflineAudioProcessor` trait in `syrup-audio-processors-headless` so one implementation powers AAX AudioSuite, ARA analysis, and CLI/batch offline rendering.

---

❓ **Q2** - **AudioSuite dual-mode registration**: Should a SYRUP plugin opt into AudioSuite via `#[derive]` / descriptor flags (`aax_native: true`, `aax_audiosuite: true`, `audiosuite_analyze_pass: bool`) so a single plugin binary can export both Real-Time AAX Native and AudioSuite offline variants together?

➡️ Yes — let `PluginDescriptor` declare Native and/or AudioSuite (plus optional analysis pass) so one binary exports both variants cleanly in Pro Tools.

---

❓ **Q3** - **Separate AudioSuite effect**: A plugin with its own offline processor needs a separate effect in the bundle, because a live effect cannot have one. Should its ID be the plugin ID plus `.offline`?

➡️ Yes. Both share the codes and the parameters.

---

❓ **Q4** - **Longer results**: Should an offline processor be able to start its result before the clip?

➡️ No, it can only change the length. The result starts where the clip starts.

---

❓ **Q5** - **Use outside Pro Tools**: Should the trait also work without a host?

➡️ Yes. `render_offline` runs it with progress and cancel.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q4: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q5: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T17:02:12Z · @claude

Avid's validator loads and describes the offline effect, and render_offline gives the right samples in a throwaway check. Pro Tools has not rendered a clip through it (aax-pro-tools-check).
