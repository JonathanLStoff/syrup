# ADR-0006: ARM64 and x86 on every platform

- **Status:** Accepted
- **Date:** 2026-12-28
- **Source:** Owner in chat (2026-12-28): "the goal is arm64, x86 on all platforms."

## Context

ADR-0002 lists processors for each platform. The owner restated the goal as one rule for all of them.

## Decision

SYRUP, `atome` and `vtome` support ARM64 and x86 on every platform. A feature is not finished until it builds for both.

## Consequences

- Code that uses processor-specific instructions needs an ARM64 and an x86 version.
- CI builds both. A platform that only one processor can run on, such as an iPhone, uses the other in its simulator.
- The meaning of "x86" on each platform is a question in `ci-platform-matrix`, listed in [`DECISIONS.md`](../../DECISIONS.md).

## Alternatives

- 64-bit x86 only: rejected by the owner's goal.
