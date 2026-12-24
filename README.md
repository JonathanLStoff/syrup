# SYRUP — Signal Yielding Rust Universal Plugin

A Rust framework for building cross-platform audio plugins (VST3, CLAP, AU, standalone, DSP, MIDI, and GUI) in the spirit of JUCE.

## Quick Start

```bash
make check          # cargo check across the workspace
make lint           # cargo clippy (warnings as errors)
make board          # live studio Kanban board + /questions deck (http://127.0.0.1:7878)
make board-html     # one-off static board snapshot
```

## Workflow & Architecture

- **Issues:** Tracked in-repo via [`issuectl`](https://github.com/jarimustonen/issuectl) under `issues/`.
- **Grilled Tickets:** Every new ticket records open design decisions (`❓` / `➡️`) answered in chat or via `make board` → `/questions`.
- **ADRs:** Human-approved architectural decisions live in [`docs/adr/`](./docs/adr/README.md).
- **Agent Rules:** See [`AGENTS.md`](./AGENTS.md) (`CLAUDE.md` and `GEMINI.md` point there).
- **CI / Release Template:** A disabled `rel-*` GitHub Actions template lives at `.github/workflows/release.yml.disabled` — rename it to `.yml` when ready to enable builds and releases.

## License

MIT
