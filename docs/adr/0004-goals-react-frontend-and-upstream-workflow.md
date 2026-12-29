# ADR-0004: Replacement Goal, React and Tauri Frontend, and Upstream Workflow

- **Status:** Accepted
- **Date:** 2026-12-28
- **Source:** Stated by the owner in chat (2026-12-28)

## Context

ADR-0001 to ADR-0003 set the architecture. The owner then stated what SYRUP must achieve, how its frontend is built, and how agents may change `atome` and `vtome`.

## Decision

1. **Goal:** SYRUP replaces the established C++ audio plugin framework with a Rust one. It must be faster, better and have more features.
2. **Ease of use:** SYRUP must be easier to use for both humans and AI agents.
3. **Foundation:** SYRUP is built on `atome` and `vtome`.
4. **Frontend and backend:** The frontend is React, or whatever Tauri uses, and the backend is Rust.
5. **Changing `atome` and `vtome`:** Agents may edit both when nothing breaks. Changes go to `main`, then to a `rel-*` branch, and are pushed.
6. **Ticket questions:** Agents use the recommended answer for each open question and their best judgment elsewhere. The answers are listed in [ADR-0005](./0005-accepted-ticket-design-answers.md).

## Consequences

- Tauri runs any web frontend. React is the default for templates, examples and guides, while the `@syrup/ui` elements from ADR-0003 keep working without React.
- Speed claims need measurements before they appear in the docs.
- A release of `atome` or `vtome` must keep existing callers building.

## Alternatives Considered

None were discussed.

## Source Files

- [docs/architecture.md](../architecture.md)
- [AGENTS.md](../../AGENTS.md)
