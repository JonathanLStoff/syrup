---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: processors-and-hosting
labels: [host]
blocked_by: ['@plugin-format-manager']
closed: 2026-12-28
---

# Scan plugins without crashing the host

**TLDR:** Finds installed plugins without crashing the host.

## Scope

Part of `processors-and-hosting`, which holds the full goal and references.

- [x] Discovery with a cached list and blocklist
- [x] Rescan only changed files

## Facts

- `atome` has a helper-process host (`src/plugins/remote.rs`) and a scanner (`scan.rs`) to build on.

## Design questions

❓ **Q1** - **Plugin crash isolation / out-of-process scanning**: Should `AudioPluginFormatManager` run plugin discovery/scanning in a sandboxed child worker process by default so a misbehaving third-party plugin cannot crash the host during scan?

➡️ Yes — default to out-of-process scanning with an opt-in in-process mode for simple tools and mobile targets where subprocess spawning is restricted.

---

❓ **Q2** - **Hung plugins**: Should a plugin that takes longer than 30 seconds to scan be stopped, blocklisted and listed for retry?

➡️ Yes. One hung plugin should not block the whole scan.

---

❓ **Q3** - **Worker processes**: Should a scan use the host program itself as the worker, up to four at a time?

➡️ Yes. There is no second program to ship or sign, and the host adds one line to `main`.

---

❓ **Q4** - **When to try a failed plugin again**: Should a plugin that failed stay out until its files change or the user asks for a retry?

➡️ Yes. Otherwise a plugin that hangs would cost 30 seconds in every scan.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q4: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T20:15:36Z · @issuectl

PluginScanner: worker processes, 30 s limit, saved list, only changed files. Checked on Windows (55 files, 610 plugins) and Linux with plugins that crash, hang and flood the output. Not run on macOS.
