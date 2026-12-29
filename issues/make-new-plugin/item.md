---
created: 2026-12-29
updated: 2026-12-29
type: improvement
status: testing
priority: high
epic: platforms-cli-ci
---

# Make a new plugin need almost no setup

**TLDR:** A new plugin builds for every format at once, and its author writes only parameters, sound and window.

## Scope

The owner on 2026-12-29: "make the framework easy to setup and easy to compile without a bunch of work. we have an engine and the user provides the changes to the samples, automations and ui."

- [x] New projects get Audio Unit codes, so Logic and GarageBand see them
- [x] Parameters through `#[derive(Params)]`, and a loop over the samples that follows automation
- [x] A project without Node.js: `cargo syrup new --ui none`
- [x] A clear message when Node.js is missing
- [x] A template for instruments: `cargo syrup new --kind instrument`
- [x] New React projects have the ready-made controls, with types, also with the development server
- [x] New windows fill the screen of a phone
- [x] `make check-new` builds a project of every kind, and CI runs it

## Facts

- `cargo syrup new` and `cargo syrup bundle` took about 25 seconds from nothing on the owner's Mac, in a debug build.
- Without `--syrup-path`, a new project uses the SYRUP on GitHub, so it gets these changes only after they are pushed.

## Design questions

❓ **Q1** - **Audio Unit codes**: Should the manufacturer code come from the vendor's name and the plugin code from the plugin's id?

➡️ Yes. The same project always gets the same codes, and two plugins of one vendor get different ones.

---

❓ **Q2** - **Window**: Should React stay the default, with `--ui none` for a window made from the parameters?

➡️ Yes. ADR-0004 makes React the default.

---

❓ **Q3** - **Instruments**: Should `cargo syrup new --kind instrument` create a small synth with voices?

➡️ Yes. Effects and instruments start very differently, and `syrup::dsp::synth` already does the hard part.

---

❓ **Q4** - **The synth**: Should the instrument template be one oscillator with an envelope and 16 voices, and leave filters and effects to the author?

➡️ Yes. It stays short enough to read in a few minutes, and the poly synth example shows a full one.

## Decided

- 2026-12-29, Q1 and Q2: yes, chosen by the agent.
- 2026-12-29, Q3: yes, by the owner.
- 2026-12-29, Q4: yes, chosen by the agent.

## Comments

### 2026-12-29T18:35:25Z · @claude

The template and the CLI are in crates/syrup-cli/templates/react and crates/syrup-cli/src/new.rs. Both kinds of project passed clap-validator, pluginval at level 10 and auval. Waiting for Q3 before the instrument template.

### 2026-12-29T18:55:23Z · @claude

The instrument template is done: crates/syrup-cli/templates/instrument. With and without React it passed clap-validator (38 passed, 0 failed), pluginval at level 10 and auval; the sound has the right pitch at 44.1, 48 and 96 kHz, ends after the release, and is the same at block sizes 37 and 512. The React version also runs as an iPhone app in the simulator: a key makes sound and moves the meter. auval ran before the last changes to the window. Not checked: a DAW, a real iPhone, Windows and Linux, and make check-new in CI.
