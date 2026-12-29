---
created: 2026-12-29
updated: 2026-12-29
type: feature
status: open
priority: normal
---

# Describe native windows to VoiceOver on iOS

## Description

**TLDR:** Lets blind people use Rust-drawn plugin windows on iPhone and iPad.

## Scope

`crates/syrup-gui-basics/src/window_ios.rs` opens a component tree in a `UIView` but gives VoiceOver nothing. Computers get this from `access_bridge.rs` through AccessKit.

- [ ] Every component with a description is an accessibility element with its name, value and place
- [ ] Press, increase, decrease and scroll run `Tree::act`

## Design questions

❓ **Q1** - **Own code**: Should SYRUP make the `UIAccessibilityElement`s itself from `Tree::access_nodes`, if AccessKit has no released iOS adapter?

➡️ Yes. The tree already holds everything VoiceOver needs. Use AccessKit's adapter instead if one is released by then.
