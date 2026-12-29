---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: normal
epic: platforms-cli-ci
related: ['@docs-site-generator', '@docs-pages-deploy']
labels: [docs, gui]
---

# Build the Syrup website from the reviewed design

## Goal

Build the public Syrup website from the design the owner reviewed on 2026-12-28 ("Other than that looks good!"). It is the demo app for the project: a page where people can take a plugin apart, turn its knobs and hear Syrup's own Rust code.

## Facts

- Live prototype: https://claude.ai/artifact/5guoLWJRGfNMBEyVa6VVTk
- Design canvas (home, phone, docs and not-found pages): https://claude.ai/artifact/RAEFjw2jVFxd2DFeQswmij
- Design system: https://claude.ai/artifact/CzacpYV3Qj1hrNXmeHvkLx
- These pages are private to the owner. The working files are in `X:/oss-sweep/syrup-site/`, outside this repository.
- `docs-site-generator` already chose Astro Starlight, and `docs-pages-deploy` already chose https://jonathanlstoff.github.io/syrup/.
- GitHub Pages cannot send the headers that shared memory needs, so the sound runs as single-threaded WebAssembly in an AudioWorklet. The prototype does this with a 70 KB file built on `syrup-dsp`.
- The links to the examples work only after the examples are pushed to GitHub.

## Scope

- **Home page**: the 3D plugin that comes apart on scroll, the playable tape saturator with live code, the example drawings, Get started, and the lists of what works, is half done and is planned.
- **Docs and not-found pages**: the same colours and type applied to Starlight.
- **Sound**: the Rust demo moves into the repository and is built by the same command as the site.
- **Access**: works with a keyboard and on phones, and respects the reduced motion setting.

## Design questions

❓ **Q1** - **One site or two**: do the home page and the docs live in one Astro project, or separate ones?

➡️ One project in `website/`, with the home page at `/` and the docs from `docs-site-generator` beside it.

---

❓ **Q2** - **Demo sound**: should the demo have its own small synth and saturator, as the prototype does, or run the engine from `examples/plugins/tape-saturator`?

➡️ Run the real example's engine, so the site plays the plugin people can build. Keep the small synth only to feed it notes.

---

❓ **Q3** - **3D library**: load three.js from a public CDN or ship it with the site?

➡️ Ship it with the site, so nothing depends on another server.

---

❓ **Q4** - **When to go live**: publish as soon as it is built, or wait until the examples are on GitHub?

➡️ Wait for the examples, so no link is broken.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
- 2026-12-28, Q3: yes, the recommended answer.
- 2026-12-28, Q4: yes, the recommended answer.
- 2026-12-28, hosting: "Work and make sure we get this hosted!"

## Acceptance Criteria

- [ ] The site matches the design at desktop and phone sizes.
- [ ] Play, the knobs, the presets and the keyboard notes work in Chrome, Firefox and Safari.
- [ ] Text never slides under the 3D plugin while scrolling.
- [ ] No page scrolls sideways at 390 px.
- [ ] With reduced motion on, nothing moves by itself.
- [ ] `make docs` builds the whole site, including the sound.

## Comments

### 2026-12-29T02:13:07Z · @claude

Live at https://jonathanlstoff.github.io/syrup/ since 2026-12-28, from the gh-pages branch, which holds only the built site (built with PUBLIC_SOURCE_PENDING=1). That setting turns the example links into plain cards, says the source is not on GitHub yet and leaves the decision pages out. The source of the site and of Syrup is not pushed. When it is: build without the setting, and let docs-pages-deploy switch Pages to GitHub Actions. The demo runs controls.rs and engine.rs of examples/plugins/tape-saturator. For that, syrup-core now compiles for wasm32 (threads.rs, diagnostics.rs) and the example's controls moved to controls.rs. Checked in Chrome and Firefox: play, knob, presets, keys. Safari sound is not checked, because its engine on Windows has no Web Audio.
