---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
priority: normal
epic: gui-widgets-animation
blocked_by: ['@auv3-export']
---

# Open native editors on iOS

**TLDR:** Shows Rust-drawn plugin windows on iPhone and iPad.

## Scope

`ChildWindow` in `crates/syrup-gui-basics/src/window.rs` uses `baseview`, which has no iOS support.

- [x] A child view inside a `UIView`
- [x] Touch and pencil input as `Event`
- [x] Drawing with Metal through `WindowRenderer`

## Design questions

❓ **Q1** - **Own view code**: Should SYRUP make the `UIView` itself with `objc2-ui-kit`, instead of adding iOS to `baseview`?

➡️ Yes. The view is small, and a change to `baseview` would need its owners to accept it.

❓ **Q2** - **Larger controls**: Should a window ask for finger-sized controls itself with `Theme::for_touch`, instead of getting them always?

➡️ Yes. Windows without a phone layout would overflow with larger controls.

❓ **Q3** - **Scrolling**: Should a finger that moves on a button, switch or menu scroll the view, while knobs and sliders keep the finger?

➡️ Yes. Knobs need the movement, and the others only need a tap.

## Decided

- 2026-12-28, Q1: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-29, Q2: yes, chosen by the agent.
- 2026-12-29, Q3: yes, chosen by the agent.

## Comments

### 2026-12-29T17:26:44Z · @claude

Native windows open on iPhone (crates/syrup-gui-basics/src/window_ios.rs). Checked on the iPhone 17 simulator with four examples in portrait and landscape: knobs, menus, typing a value, scrolling and presets. Not checked: pencil, iPad, real devices, screen readers (VoiceOver gets no information from native windows on iOS), and the desktop look after the ScrollView change.

### 2026-12-29T17:31:38Z · @claude

The desktop look is now checked too: the four native examples were drawn into images at their default size, 640 x 360 and 1400 x 900. Adding a point to the crusher's curve by double-tap works on the simulator. All 12 examples passed auval and pluginval on this Mac, before a last change to one layout width in the limiter. clap-validator only failed in its preset-discovery tests, which hang.
