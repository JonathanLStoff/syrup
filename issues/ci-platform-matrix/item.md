---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: in-progress
priority: high
epic: platforms-cli-ci
labels: [infra]
blocked_by: ['@workspace-crate-layout']
---

# Check every crate on all five platforms in CI

**TLDR:** Checks every change on every platform automatically.

## Scope

Part of `platforms-cli-ci`, which holds the full goal and references.

- [ ] GitHub Actions jobs for Windows, macOS, iOS, Linux and Android running the `Makefile` targets
- [ ] Extend `atome`'s Docker/cross-build setup: Debian, Ubuntu, Fedora, Alpine with null ALSA, Windows/Wine, Android NDK, macOS + iOS
- [ ] Check X11 and Wayland builds against `docs/linux-dependencies.md`

## Facts

- `.github/workflows/` holds only `release.yml.disabled`, so no CI runs today.
- Rust targets installed on the owner's PC: Windows x64, four Android targets and Linux musl x64. Apple targets need a Mac or macOS runners.

## Design questions

❓ **Q1** - **When CI runs**: Should pull requests run Windows, macOS and Linux checks, with iOS, Android and the distro containers on pushes to `main` and manual runs?

➡️ Yes. Pull requests stay quick and the full matrix still runs before a release.

---

❓ **Q2** - **Processor support**: Should every desktop and mobile platform support both ARM64 and 64-bit x86, with 32-bit x86 only on Windows, and 64-bit x86 on iOS only in the simulator?

➡️ Yes. You asked for ARM64 and x86 on all platforms. No current Mac, iPhone or major Linux DAW runs 32-bit x86, and Apple ships no x86 iPhone.

---

❓ **Q3** - **Runners**: Should the checks run on real ARM64 machines for Windows, macOS and Linux as well as x86?

➡️ Yes. GitHub offers all three, and a real machine finds more than a cross-build.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T14:36:19Z · @claude

make check-platforms lints 14 targets, ARM64 and x86. It found that SYRUP did not build for iOS, which is fixed. No GitHub workflow exists yet.

### 2026-12-28T14:45:08Z · @claude

Added .github/workflows/checks.yml. Its commands pass locally, but the workflow has not run on GitHub because nothing is pushed. Missing: distro containers and Wine.

### 2026-12-29T03:08:52Z · @claude

First run on GitHub, 2026-12-28. It found and we fixed: a crash on macOS when a native window closes (accesskit_macos kept classes that baseview had destroyed), VST3 hosting that did not compile on ARM Linux (atome 0.8.25), two examples that needed Rust 1.86, dead code on iOS, and a missing unzip on Windows. Native windows on 32-bit Windows are in native-window-win32.
