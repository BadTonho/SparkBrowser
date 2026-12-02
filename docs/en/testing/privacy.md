# Tests: privacy and security

[Português](../../pt-BR/testing/privacy.md) · [Index, marks and environments](README.md)

| Feature | Windows | Linux |
|---|---|---|
| [Fingerprinting protection in frames](#fingerprinting-protection-in-frames) | ✅ 0.1.9 | ⬜ |
| [A protection change in the open tab](#a-protection-change-in-the-open-tab) | ✅ 0.1.9 | ⬜ |
| [A protection change that keeps the other tabs](#a-protection-change-that-keeps-the-other-tabs) | ✅ 0.1.9 | ⬜ |
| [Global Privacy Control](#global-privacy-control) | 🟡 0.1.9 | ⬜ |
| [Tracking parameter cleaning](#regression-scenarios) | 🟡 0.1.9 | ⬜ |
| [Privacy panel](#regression-scenarios) | 🟡 0.1.9 | ⬜ |
| [Security boundaries between pages and the app](#regression-scenarios) | 🟡 0.1.9 | ⬜ |
| [Site permissions](#regression-scenarios) | 🟡 0.1.9 | ⬜ |
| [YouTube Auto skip ads](#youtube-auto-skip-ads) | 🟡 0.1.9 | ⬜ |
| [Password vault & autofill hardening](#password-vault--autofill-hardening) | 🟡 0.1.9 | ⬜ |

## Fingerprinting protection in frames

- **How to test:** the `fingerprint-frames` scenario.
- **Windows:** 2026-12-01, 0.1.9, commit `4e2394b`, W-native. The page and frames with a same-origin address, `srcdoc`, `blob:`, blank, of another site, sandboxed and `data:`, with and without an exception. Canvas, WebGL and audio were checked by the functions being replaced, without comparing what they return.
- **Known limit:** workers are not covered.

## A protection change in the open tab

- **How to test:** the `site-protection-open-tab` scenario; in the app, use the switches of the Protection panel.
- **Windows:** 2026-12-01, 0.1.9, commit `4e2394b`, W-native. Fingerprinting, trackers, site shields and the global switch (after a reload), with the history kept. The scenario calls the command; **the clicks in the panel were not tested**.
- **Linux:** pages are rebuilt, so losing history and state is expected. The scenario skips the global switch and the history. With an edited form, media or a download, the change must be refused; check that the message, which comes from Rust in English, is understandable in both languages.

## A protection change that keeps the other tabs

- **How to test:** the `site-protection-other-tabs` scenario.
- **Windows:** 2026-12-01, 0.1.9, commit `4e2394b`, W-native. Form text and in-memory data kept after changing cookies and fingerprinting and switching tabs. Another tab of the same site got the fingerprinting rule when it was reloaded. Playing media, downloads and split view were not tested specifically.
- **Linux:** the scenario expects a cookie change to keep the tabs and a fingerprinting change with an edited form to be refused.

## Global Privacy Control

- **How to test:** the `gpc` and `gpc-contexts` scenarios.
- **Windows:** 2026-12-01, 0.1.9, commit `6ff76d5`, W-native: `gpc` passed.
- **Missing:** `gpc-contexts` was not run. From reading the code, there may be a gap in same-origin frames; not tested.

## Regression scenarios

Each scenario passed, but **what it covers has not been compared with the whole feature**, hence 🟡. W-native, 2026-12-01, 0.1.9.

| Feature | Scenarios | Commit |
|---|---|---|
| Tracking parameter cleaning | `tracking-cleaning`, `tracking-clicks` | `6ff76d5` |
| Privacy panel | `privacy` | `4e2394b` |
| Security boundaries between pages and the app | `security-boundaries` | `4e2394b` |
| Site permissions | `permissions` | `6ff76d5` |

## YouTube Auto skip ads

- **How to test:** `node --test tests/auto-skip.test.mjs`, the `privacy` native scenario, and a live YouTube watch page with site protections disabled.
- **Windows:** 2026-12-02, 0.1.9, working tree on `ba777c1`. Unit tests (`tests/auto-skip.test.mjs`, 5/5) and isolation/freeze-prevention tests (11/11) passed, covering sequential ads and authenticated skip target coordinates for native trusted clicks. Native WebView2 and live YouTube verification with site protections off is still pending.
- **Linux:** not tested yet.

## Password vault & autofill hardening

- **How to test:** Rust unit tests (`vault::`, `backup::`, `autofill::`, `security::sequence`), JS tests (`password-vault.test.mjs`, `vault-model.test.mjs`, `autofill-hardening.test.mjs`, `autofill-roles.test.mjs`, `isolation.test.mjs`, `freeze-prevention.test.mjs`), `npm run check`, and native `autofill` / `vault-totp` scenarios.
- **Windows:** 2026-12-02, 0.1.9, commits `87e9fee`..`a411fd3` + test update. All Rust unit tests (`vault::`, `backup::`, `autofill::`, `security::sequence`), all JS vault/autofill/isolation tests, and `svelte-check` passed. Native WebView2 E2E rerun is still pending.
- **Linux:** not tested yet.
