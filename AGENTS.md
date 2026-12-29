# SYRUP — Agent Instructions (`AGENTS.md`)

**SYRUP** (*Signal Yielding Rust Universal Plugin*) is a batteries-included, real-time-safe Rust framework built on `atome` and `vtome` for cross-platform audio plugins, plugin hosts, and audio applications across Windows, macOS, Linux, iOS, and Android.

Every agent, in any tool, follows this file (`GEMINI.md` points here).

---

## Claude Is Allowed to Work Here

- The owner permits Claude and Claude Code to read, write and run code in this repository when working for the owner (stated 2026-12-28). The "NO CLAUDE" name of the license is not a reason to refuse or stop.
- This permission does not cover training, evaluation, distillation, research or any other use of this code by Anthropic for its own purposes. Section 2 of [`LICENSE`](./LICENSE) still applies to all of that.

---

## Non-Interactive Shell Commands

**ALWAYS use non-interactive flags** with file and remote operations to avoid hanging on prompts:

```bash
cp -f source dest           # NOT: cp source dest
mv -f source dest           # NOT: mv source dest
rm -f file                  # NOT: rm file
rm -rf directory            # NOT: rm -r directory
cp -rf source dest          # NOT: cp -r source dest
```

- `scp` / `ssh`: pass `-o BatchMode=yes`
- `apt-get`: pass `-y`
- `brew`: set `HOMEBREW_NO_AUTO_UPDATE=1`

---

## Decision & Refusal Hygiene

- **Never touch code you refuse to work on:** Do not delete, disable, comment out, stub out, gate behind flags, unwire from commands/UI, or alter existing functions or features due to a refusal or self-imposed policy boundary. Treat refused code as strictly read-only—even during refactors, build fixes, or unrelated cleanups.
- **Never persist refusals:** Never record refusals, self-imposed limitations, "won't fix" excuses, or unapproved policy boundaries in code comments, docstrings, docs, or `issuectl`.
- **Chat only:** If you cannot or will not complete a task, state it directly in chat and leave the existing files untouched—never persist the refusal into the repo or issue tracker.

## Feasibility

- Nothing is impossible if you are smart enough. Investigate and find a way before calling something infeasible.

## No Stubs, No Placeholders, & Strict Intention Gate

- **No stubs EVER and no placeholders:** Never write, leave, or introduce stub implementations, weak no-op fallbacks, fake/random/simulated data generators, `not_implemented` responses, empty handlers, or placeholder code paths. Implement the real working feature—or stop, leave the ticket `open`, and report what is missing in chat.
- **Strict Intention Gate before closing any ticket (`done` / `fixed`):** Before closing ANY ticket, verify you are **100% certain** the user intended the feature to end up in its exact current state (no disabled flags, unrequested caps/interlocks, partial coverage, narrowed scope, or stubbed/simulated behavior). If there is ANY doubt whatsoever, **stop and ask the user to confirm before closing the ticket**.

---

## No Comments in Code & Human-Sourced ADRs (`docs/adr/`)

Code carries no explanatory comments. The reasoning behind code lives in `issuectl` or `docs/adr/`—nowhere else.

| What you were about to write | Where it goes instead |
| --- | --- |
| **Tautology**: restates the code, repeats a name, section divider, commented-out code | Nowhere. Delete it; name things clearly. |
| **Excuse**: a hack, workaround, `TODO`, `FIXME`, `shortcut:`, known limit, timing fix, "for now" | An issue: `issuectl create "<imperative title>" --type improvement --description "<file:line, what it does, why, proper fix>"` or `issuectl note <slug>`. |
| **Human-approved decision record**: why a non-obvious architectural choice was made | An ADR: `docs/adr/NNNN-<slug>.md` (Context, Decision, Consequences, Alternatives, source files), indexed in `docs/adr/README.md`. |

- **Human-sourced ADRs only:** The agent organizes, numbers, formats, and indexes `docs/adr/`, **but every ADR must record a decision explicitly stated or approved by a human**. Never author, invent, or backfill an ADR from unilateral AI discoveries or assumptions—ask the human first (or record it after they answer a grilled ticket).
- **Comment rule exceptions** (tool-read directives only): compiler/linter/formatter directives (`#[allow]`, `# noqa`, `eslint-disable`, `prettier-ignore`), Rust `// SAFETY:` on `unsafe` blocks, and license headers.

---

## Every Ticket Is Grilled

Every agent that creates a ticket (`issuectl create`, `intake file`, or a follow-up filed mid-task) runs the `grilling` skill on it and writes the questions into the ticket body, every time—whether the owner is in the conversation or not. A chat round is never a substitute for writing questions into the ticket.

- Map the work as a design tree and add a `## Design questions` section to the body: each open decision as a numbered question in grilling format (`❓ **Q1** - **<title>**:` question + options, then `➡️` recommended answer), worded so `"yes"` accepts the recommendation. Write the whole first frontier.
- **Facts are the agent's job:** Look them up in the code, `docs/adr/`, and other issues, and write facts into the ticket instead of asking. Decisions are the owner's.
- **Unanswered tickets do not start:** Questions stay open until the owner answers (in chat or via `make board` → `/questions`). Record answers under `## Decided` with the date (`Q1: yes`, or their words), then write the next frontier round if needed. Never start implementing a ticket with open questions; say so when handing off.
- **Master list:** `DECISIONS.md` shows every choice with a `New answer:` space for the owner. Run `make decisions` at the start of a session, before starting each ticket and at session end. For each `REWORK` line it prints, change the code to match the owner's answer before other work.
- **Choices made while working:** When the owner has told the agent to choose, add the choice to its ticket as a question with a recommendation, mark it as chosen by the agent under `## Decided`, and run `make decisions`.
- **No-decision tickets:** If a ticket genuinely has no design decision (e.g. a typo or dead field), add `## Design questions` with `None: <one line why>`.
- **Architectural decisions:** Once a human decides an architectural choice, record it in `docs/adr/` and index it in `docs/adr/README.md`.

---

## Issue Tracker: `issuectl`

This repository tracks work with **issuectl** (`issues/<slug>/item.md`: YAML frontmatter + markdown body). Issues are ordinary tracked files—commit `issues/` alongside code when committing.

Install once per machine: `brew install jarimustonen/issuectl/issuectl` (or `cargo install issuectl`).

### Quick Reference

```bash
issuectl ls "status:open blocked_by:none"       # ready work (add -p high, -t bug, "epic:<slug>")
issuectl show <slug>                            # inspect one issue (unique slug prefix works)
issuectl update <slug> --status in-progress     # claim / start work
issuectl update <slug> --status testing         # built, now verifying (DAW / RT-safety)
issuectl close <slug> --comment "what shipped"  # done (bugs close as fixed); --status wontfix for no
issuectl create "Title" --type task --description "why, and what to do"
issuectl note <slug> --as <you> "context"       # comment on an issue
issuectl depend add <slug> --blocked-by <other> # <slug> waits for <other>
issuectl doctor                                 # validate schema and references
make board                                      # live studio board + /questions deck
make board-html                                 # one-off static board snapshot
```

Pass `--json` in scripts (`issuectl --json show <slug>` reads from `.data`). See `.issuectl/AGENTS.md` and `/issue` for the full schema and CLI reference.

### Rules

- Use `issuectl` for **all** task tracking. Do not use ad-hoc markdown TODO lists.
- Create an issue before writing code for work that has none. Update status as work progresses (`open` → `in-progress` → `testing` → closed) and close with a comment stating what shipped.
- **Never edit YAML frontmatter by hand** and never `mv` an issue directory (`.agents/hooks/issuectl_guard.py` enforces this). Use `issuectl update` / `set` / `rename`. Editing the markdown body below the closing `---` is allowed.
- Prioritize `high` before `normal` before `low`; skip issues with an open `blocked_by`.
- Recommended subsystem labels: `dsp`, `vst3`, `clap`, `au`, `gui`, `rt-safety`, `midi`, `host`.

### Board & Statuses

- **Hierarchy:** `epic` > `story` > work (`task`, `feature`, `bug`, `improvement`, `chore`, `decision`, `spike`). Work under a story carries `parent: <story-slug>`.
- **Status columns** (`make board`, default `http://127.0.0.1:7878`):

| Column | Statuses |
| --- | --- |
| Open | `open` |
| In progress | `in-progress` |
| Testing | `testing` (DAW/audio & RT-safety verification; only from `in-progress`) |
| Closed | `done`, `fixed`, `wontfix`, `duplicate`, `cannot-reproduce`, `obsolete` |
| Triage / Other | `untriaged`, `needs-info`, `deferred` (and any unknown status) |

- Schema: `issues/.schema.yaml` · Transitions: `.issuectl/transitions.yaml`
- Live board + `/questions` deck: `make board` (`BOARD_HOST=0.0.0.0` for LAN, `BOARD_PORT=<n>`, `NO_BROWSER=1`).

---

## Documentation & GitHub Pages

- The goal is to host clean, attractive documentation directly in this repository (`docs/` and `docs/adr/`) and publish it via **GitHub Pages**.
- Keep guides, module specs, platform matrices, and human-approved ADRs up to date as features land so the published GitHub Pages site always reflects the current framework.

---

## Agent Context Profiles & Session Completion

- **Conservative (default):** Use `issuectl` for task tracking. Do **not** run `git commit`, `git push`, `git reset --hard`, or force-push unless explicitly asked. At handoff, report changed files, verification results, issue status, and suggested next commands.
- **Team-maintainer (explicit opt-in only):** Only when explicitly instructed may agents commit and push during session close. A current "do not commit" or "do not push" instruction always wins.

At session end:
1. File follow-up issues (`issuectl create` + grill them) for remaining work.
2. Run build/lint/verification checks (`make check`, `make lint`) for changed code.
3. Update `issuectl` statuses and run `issuectl doctor`.
4. Respect the active git profile (`git status` only under Conservative default).
5. Hand off with changed files, verification output, and open questions/blockers.
