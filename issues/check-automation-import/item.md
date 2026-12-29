---
created: 2026-12-29
updated: 2026-12-29
type: feature
status: open
priority: normal
epic: processors-and-hosting
labels: [host]
---

# Check automation and import it from DAW projects

**TLDR:** Tests how a plugin reacts to automation, and lets it play the automation lanes of a real DAW project.

## Scope

Asked for by the owner on 2026-12-29: "add checking automations and pull them in from DAWs".

- [ ] A check that moves every parameter of a plugin and reports clicks, wrong values, late changes, memory use on the audio thread and state that does not come back
- [ ] The same result for every block size, and for automation inside a block
- [ ] A reader that turns the automation lanes of a DAW project into points of time, value and curve
- [ ] A way to match each lane to a parameter of the plugin, with a list of the lanes that match nothing
- [ ] An offline run of the plugin with those lanes, with the sound written to a file
- [ ] A fuzz target for each new file reader

## Facts

- `cargo syrup validate` runs clap-validator, pluginval and auval (`crates/syrup-cli/src/validate.rs`). None of them listens to what automation does to the sound.
- Plugins already follow automation inside a block: `ParamStore::set_moving` in `crates/syrup-audio-processors-headless/src/params.rs`, and `PluginDescriptor::control_interval` in `plugin.rs`.
- While a plugin runs, a DAW sends it the current values but not the lanes. No plugin format has a call that returns them, so they have to come from a project file or an export, or be recorded while the DAW plays.
- DAWproject is an open format, a ZIP file with XML inside, made for moving projects between DAWs. Its automation lanes hold points with a time and a value. REAPER projects are plain text. Ableton Live sets are XML compressed with gzip, without a published description.
- SYRUP already reads ZIP, gzip and XML with limits against harmful files (`crates/syrup-core/src/archive.rs`, `xml.rs`).
- GarageBand is the only DAW on the owner's Mac. Files from other DAWs have to come from the owner or be written by hand.

## Design questions

❓ **Q1** - **What pulling in means**: Should this read automation lanes from project files, so that a developer can test a plugin with real automation from a real song?

➡️ Yes. The other meaning, a plugin that shows its own lanes while it runs in a DAW, is not possible through the plugin formats. It could only record the values as they are played.

---

❓ **Q2** - **First project format**: Should DAWproject come first, then REAPER, then Ableton Live?

➡️ Yes. DAWproject is open and covers several DAWs with one reader. REAPER is plain text. Live needs reverse engineering, and each new version can change it.

---

❓ **Q3** - **Where the check runs**: Should `cargo syrup validate` always include the automation check, with `--automation <project file>` to add lanes from a DAW?

➡️ Yes. Every plugin then gets the check without more setup.

---

❓ **Q4** - **What fails**: Should wrong values, sound that is not a number, memory use on the audio thread and results that change with the block size be errors, and clicks only a warning?

➡️ Yes. Some plugins jump on purpose, for example when a waveform is switched.

---

❓ **Q5** - **Use inside apps**: Should the reader be a public part of SYRUP, so that hosts and plugins made with it can import automation too?

➡️ Yes. It is the same code, and plugins could offer "import automation" to their users.

---

❓ **Q6** - **Macros**: Should the reader also bring in macro knobs, which are single knobs in a DAW that move several parameters at once, with the parameters and ranges that each one moves?

➡️ Yes, where the project file has them. An automated macro would otherwise look as if nothing moved.

## Decided

- 2026-12-29, Q1, the owner's words: "like if there is macros or anything idk". Taken as: automation should come in, and the macro knobs of a DAW too. Q6 asks whether that is right.
- Q2 to Q6 are open. Work starts when the owner has answered.
