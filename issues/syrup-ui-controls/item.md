---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
priority: high
epic: tauri-webview-ui-kit
labels: [gui]
blocked_by: ['@web-parameter-attachments']
---

# Build the @syrup/ui control components

**TLDR:** Ready-made web knobs, sliders and buttons.

## Scope

Part of `tauri-webview-ui-kit`, which holds the full goal and references.

- [x] `<syrup-knob>`, `<syrup-slider>`, `<syrup-toggle>`, `<syrup-select>`, `<syrup-xy-pad>`, `<syrup-adsr>`, `<syrup-keyboard>`, `<syrup-preset-bar>`
- [x] `param="..."` binding, drag, reset and fine adjustment, keyboard and ARIA support
- [x] Live previews in the docs site

## Design questions

❓ **Q1** - **Distribution of `@syrup/ui`**: Should `@syrup/ui` live in-repo under `packages/syrup-ui/` (TypeScript + bundled ESM/IIFE output embedded directly by `syrup-gui-extra` so pure-Rust users need zero Node/npm toolchain for stock plug-and-play UIs, while web devs can also install it via npm)?

➡️ Yes — author in `packages/syrup-ui/` and ship a pre-built bundle embedded in `syrup-gui-extra` so Rust-only projects work with zero Node setup, while JS/TS projects can import `@syrup/ui` directly.

---

❓ **Q2** - **Styling**: Should components be styled through CSS variables and `::part()`, using shadow DOM?

➡️ Yes. Styles stay isolated in any framework and can still be themed.

---

❓ **Q3** - **Fine adjustment**: Should dragging with Shift held move a control ten times slower?

➡️ Yes. Most plugins do this.

---

❓ **Q4** - **Notes from the page**: Should notes that a page plays reach the processor through the parameter store, so that they work the same in every plugin format?

➡️ Yes. Nothing has to be added for each format.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q4: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T14:36:18Z · @claude

Shipped knob, slider, toggle and select with keyboard and screen reader support. Missing: xy-pad, adsr, keyboard, preset-bar and docs previews.

### 2026-12-28T14:49:03Z · @claude

preset-bar shipped with preset-browser-ui. Missing: xy-pad, adsr, keyboard and docs previews.

### 2026-12-28T18:37:17Z · @claude

xy-pad, adsr and keyboard shipped, with docs/web-controls.md. Left: live previews, which need docs-site-generator.

### 2026-12-29T06:45:37Z · @claude

Live previews are on the Web Controls page of the docs site: preset bar, knobs, slider, toggle, select, xy-pad, adsr, meter, scope, spectrum and keyboard. Knob keys, typed values and presets were tried in a browser. The new page is not published.
