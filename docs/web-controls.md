# Web Controls

SYRUP puts these controls into every plugin window. Load them with one line, without npm:

```html
<script src="/syrup-ui.js"></script>
<syrup-knob param="gain"></syrup-knob>
```

A React project from `cargo syrup new` has the controls already, with types and hooks:

```tsx
<syrup-knob param="gain" />
```

They are in `ui/src/syrup-ui.js`, so they also work with the development server. Other Svelte, Vue and React projects can copy that file or import `@syrup/ui` from `packages/syrup-ui`. It is not on npm.

## Controls

| Element | Shows | Attributes |
| --- | --- | --- |
| `<syrup-knob>` | A dial with an editable value | `param`, `label` |
| `<syrup-slider>` | A fader | `param`, `label`, `vertical` |
| `<syrup-toggle>` | A switch | `param`, `label` |
| `<syrup-select>` | A list of choices | `param`, `label` |
| `<syrup-xy-pad>` | Two parameters on one surface | `x`, `y`, `label` |
| `<syrup-adsr>` | An envelope with three handles | `attack`, `decay`, `sustain`, `release`, `label` |
| `<syrup-keyboard>` | Keys that play the plugin | `low`, `high` (MIDI notes), `channel` (1 to 16) |
| `<syrup-preset-bar>` | Presets, saving, undo and A/B | |
| `<syrup-meter>`, `<syrup-scope>`, `<syrup-spectrum>` | Live levels and waveforms | `source` |

`param`, `x`, `y` and the envelope attributes take the `id` of a parameter.

## Using them

- Drag to change a value. Hold Shift to move ten times slower
- Double-click to go back to the default
- Arrow keys work on the control that has the focus
- `<syrup-keyboard>` plays from the computer keys `A` to `;` while it has the focus. `Z` and `X` change the octave

## Colors and sizes

Set CSS variables on any element around the controls:

```css
body {
  --syrup-accent: #22d3ee;
  --syrup-surface: #1e293b;
  --syrup-knob-size: 72px;
}
```

The colors are `--syrup-accent`, `--syrup-track`, `--syrup-surface`, `--syrup-text` and `--syrup-muted`. The sizes are `--syrup-knob-size`, `--syrup-slider-length`, `--syrup-pad-width`, `--syrup-pad-height` and `--syrup-adsr-width`. For anything else, style the parts, for example `syrup-knob::part(label)`.

The controls are larger on touch screens. The page itself needs a [phone layout](./platforms.md#phones-and-tablets).

## Your own controls

`window.syrup` is the connection to the plugin:

```js
const gain = syrup.param("gain");
gain.subscribe((param) => (label.textContent = param.text));
gain.set(0.5);          // from 0 to 1
syrup.note(60, 0.8);    // plays a note, and velocity 0 ends it
```

Call `begin()` before a drag and `end()` after it, so that the host records one movement.

## When the window closes

A DAW destroys the page each time the user closes the plugin window. Keep what the user should find again, such as the open tab:

```js
syrup.keep("tab", "eq");
const tab = syrup.kept("tab", "main");   // "main" if nothing was kept
```

React pages can call `const [tab, setTab] = useKept("tab", "main")`. The values last while the plugin is loaded. Put anything that belongs in the saved project in a parameter or in the plugin's state.

## Computers without WebView2

Windows 11 includes WebView2, but some Windows 10 computers lack it. There, the plugin window shows a message, a download button and a plain slider for every parameter.

All plugins of one vendor share one WebView2 process, which saves memory. `WebEditor::isolated()` gives a plugin its own.
