---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: gui-widgets-animation
labels: [gui]
parent: declarative-ui-inspector-profiler
blocked_by: ['@declarative-ui-styles']
---

# Add the live inspector and frame/DSP profiler

**TLDR:** Live tool for inspecting interfaces and finding slow parts.

## Scope

Part of `declarative-ui-inspector-profiler`, which holds the full goal and references.

- [ ] Overlay showing hierarchy, bounds, margins and styles, with live resizing
- [ ] p50/p95/p99 frame times split by self, child and framework
- [ ] Optional Perfetto trace export

## Design questions

❓ **Q1** - **Dev inspector & profiler compilation gate**: Should the Live Inspector and Perfetto profiler compile only when `--features dev-tools` (or `debug_assertions`) is active so release plugin binaries pay zero binary size or CPU overhead?

➡️ Yes — gate behind `dev-tools` (auto-enabled in debug builds, stripped cleanly in release builds unless opted in).

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
