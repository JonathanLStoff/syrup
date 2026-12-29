---
created: 2026-12-23
updated: 2026-12-24
type: epic
status: open
priority: normal
labels: [gui]
---

# Native GUI Widget Hierarchy, Animation & Accessibility

## Goal

Build SYRUP's native Rust retained GUI toolkit, theming engine, animation primitives, accessibility hooks, gesture handling, and audio GUI widgets (`syrup-gui-basics`, `syrup-animation`, `syrup-audio-utils` GUI widgets).

## Scope

- **`syrup-gui-basics`**:
  - Retained `Component` hierarchy, hit-testing, layout managers (FlexBox, Grid), focus traversal, keyboard/mouse/stylus input.
  - Core widgets: buttons, sliders/rotary knobs, labels, combo boxes, tables, trees (`TreeView`), text editors, popup menus (`PopupMenu`), scroll views, viewports, native child windows, and native menu bars.
  - `LookAndFeel` theming system for full visual customization.
  - Native platform **Accessibility** hooks (Windows UIA, macOS/iOS NSAccessibility/UIAccessibility, Linux AT-SPI, Android Accessibility), including `PopupMenu` and `TreeView`.
  - Default touch & trackpad gesture handling across Windows, macOS, Linux, iOS, and Android, with opt-in legacy raw multi-touch-point mode on `TopLevelWindow` / `AudioProcessorEditor`.
- **`syrup-animation`**:
  - `Animator`, `AnimatorSetBuilder`, `Easings`, `SpringEasingOptions`, `VBlankAnimatorUpdater`, `ValueAnimatorBuilder`.
- **`syrup-audio-utils` (GUI widgets)**:
  - Native waveform thumbnail displays, level/GR meters, MIDI keyboard component, and audio device selector component.

## Architecture References

- [ADR-0003](../../docs/adr/0003-graphics-webview-dsp-and-tooling.md)
- [docs/modules.md](../../docs/modules.md)

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `component-tree-input`: Build the Component tree, input and focus
- `flex-grid-layout`: Add FlexBox and Grid layout
- `native-child-windows`: Open native windows standalone and inside DAWs
- `look-and-feel`: Add the LookAndFeel theming system
- `basic-widgets`: Add buttons, sliders, knobs, labels and combo boxes
- `text-editor-widget`: Add the text editor widget
- `list-table-tree`: Add scroll views, lists, tables and trees
- `popup-menus-bars`: Add popup menus and native menu bars
- `file-message-dialogs`: Add file choosers and native message boxes
- `accessibility-hooks`: Make the widgets work with screen readers
- `touch-gestures`: Add touch and trackpad gestures
- `animation-crate`: Build syrup-animation
- `audio-gui-widgets`: Add the audio device selector, keyboard and app components

## Comments

### 2026-12-24T20:33:42Z · @antigravity

Scope details confirmed (2026-12-24): include AudioAppComponent, AudioThumbnail & AudioThumbnailCache, MPEKeyboardComponent, ComponentPaintDiagnostics, FileChooser, NativeMessageBox roles, ListBox, and Linux XInput multitouch.
