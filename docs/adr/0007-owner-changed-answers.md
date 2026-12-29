# ADR-0007: Decision list and the owner's changed answers

- **Status:** Accepted
- **Date:** 2026-12-28
- **Source:** The owner asked for one master list of the choices the agent makes, with a place to change each one, saved as ADRs (2026-12-28).

## Context

The agent takes the recommended answer to each ticket question so that work can continue. The owner reviews those choices later.

## Decision

- [`DECISIONS.md`](../../DECISIONS.md) lists every choice with its recommendation and an empty place for a new answer.
- `make decisions` moves new answers into their tickets and into the table below, and reopens closed tickets. The agent then changes the code to match.
- An answer below replaces the one in ADR-0005.

## Consequences

- Choices made by the agent are marked that way in their tickets, so they are not mistaken for the owner's own words.

## Alternatives

- Answering in each ticket: 230 files are too many to review.

## Changed answers

| Date | Ticket | Question | Owner's answer |
| --- | --- | --- | --- |
