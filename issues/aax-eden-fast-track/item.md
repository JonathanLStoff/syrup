---
created: 2026-12-23
updated: 2026-12-28
type: story
status: open
priority: normal
epic: plugin-format-wrappers
related: ['@platforms-cli-ci']
labels: [infra, docs]
---

# Add Avid AAX and PACE Eden fast-track onboarding, doctor, and signing workflow

## Goal

Make it fast and painless for SYRUP plugin developers to get onboarded, configured, wrapped, and signed for **Avid AAX** and **PACE Eden** (Pro Tools signing & certification) without fighting manual C++ build scripts or undocumented `wraptool` flags.

## Scope

- **Fast-Track Onboarding Guide (`docs/aax-eden-guide.md`)**:
  - End-to-end checklist covering Avid Audio Developer registration (`https://developer.avid.com/audio`), AAX SDK 2.10+ & Pro Tools Developer Build downloads (`https://my.avid.com/products/cppsdk`), Pro Tools iLok dev auth (`devauth@avid.com`), PACE signing access (`audiosdk@avid.com`), PACE Code Signing for AAX SDK v6 / Fusion SDK 6.0.3+ (requires `"PACE Tools"` or `"Fusion SDK"` license activated to a Gen 2+ iLok USB, or paid AAX Cloud Signing for headless CI/CD), platform signing certificates (`--signid`: Apple Developer ID / Windows Authenticode), and Avid certification requirements.
  - Documents the fast local dev testing tip (placing a `Plug-Ins` folder next to the Pro Tools Developer executable) and the distinction between Pro Tools signing vs. full iLok/Fusion anti-piracy protection.
- **Interactive Setup & Preflight CLI (`cargo syrup aax-setup` & `cargo syrup aax-doctor`)**:
  - Verifies local environment: `SYRUP_AAX_SDK_PATH` version (`AAX_SDK_VERSION` / `AAX_SDK_CURRENT_REVISION`), warns on deeply nested Windows SDK paths, detects PACE `wraptool` v6 (`/Applications/PACEAntiPiracy/Eden/Fusion/Versions/6/bin/wraptool` on macOS, `C:\Program Files\PACEAntiPiracy\Eden\Fusion\Versions\6\bin\wraptool` on Windows, with v5 fallback detection), checks platform signing certificates (`--signid`), and checks Pro Tools Dev plugin folder paths.
  - Emits exact remediation steps (including synchronizing iLok USB in iLok License Manager if licenses appear expired) and generates a gitignored local config template.
- **One-Command Wrapping & Signing (`cargo syrup bundle --format aax --sign`)**:
  - Supports **both** PACE v6 `wraptool sign` modes:
    1. Direct company credentials: `--customernumber`, `--customername`, `--signid`, `--in`, `--out`, plus automatic `--productname "<Product>"` whenever the output bundle filename differs from the product name (e.g., suffixed or temp paths).
    2. Wrap Config mode: `--wcguid <guid>` (omitting `--customernumber`, `--customername`, and `--productname`).
  - Leverages iLok License Manager (ILM) auto-discovered session credentials by default (no `--account`/`--password` required when signed into ILM), with optional env/keychain credential flags for CI (`--account`/`--password` cached in OS secure storage or AAX Cloud Signing in GitHub Actions).
  - Runs `wraptool sign` + `wraptool verify` automatically for release builds, with an example GitHub Actions secrets template.
- **Strict Legal Hygiene**:
  - Never bundles Avid AAX SDK files (dual commercial / GPL v3, incompatible with `MITNC-1.0`) or PACE binaries in the repository; all SDK and signing tool paths are user-supplied opt-in inputs.

## Architecture References

- [ADR-0001](../../docs/adr/0001-vision-license-and-atome-foundation.md)
- [ADR-0002](../../docs/adr/0002-modular-crates-platforms-and-formats.md)
- [docs/plugin-formats.md](../../docs/plugin-formats.md)

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `aax-setup-doctor`: Add cargo syrup aax-setup and aax-doctor
- `aax-sign-bundle`: Build and sign AAX bundles in one command
- `aax-onboarding-guide`: Write the AAX and PACE onboarding guide

## Comments

### 2026-12-24T03:34:38Z · @antigravity

Human decision (2026-12-23): AAX build path uses Option 2B (build.rs/cc thin C++ bridge + SYRUP_AAX_SDK_PATH) to enable AudioSuite offline processing (see aax-native-bridge-audiosuite and ADR-0002).
