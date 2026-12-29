---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: high
epic: processors-and-hosting
---

# Host AU and AUv3 plugins through the plugin instance API

**TLDR:** Opens Audio Units through the same two halves as VST3 and CLAP.

## Scope

Part of `processors-and-hosting`. Split from `plugin-format-manager`.

- [ ] AU and AUv3 behind `plugins::instance` in atome
- [ ] `hosting-au` feature in SYRUP
- [ ] Checked on a Mac

## Facts

- atome's effect-chain AU host is `src/plugins/au_host.rs`, and `au3_scan.rs` finds the AUv3 ones. The new API is `src/plugins/instance.rs`, in atome 0.8.23.
- Audio Units are found through the component registry, not as files, so `AudioPluginFormatManager::files` needs an entry that is not a path.

## Design questions

❓ **Q1** - **Where the code goes**: Should Audio Units use the same `Controller` and `Processor` traits in atome as VST3 and CLAP?

➡️ Yes. ADR-0001 puts shared host work in atome, and SYRUP then needs only a new format entry.

## Decided

- 2026-12-28, Q1: yes, the recommended answer, chosen by the agent under the owner's standing approval.
