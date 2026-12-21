# Tests: privacy and security

[Português](../../pt-BR/testing/privacy.md) · [Index, marks and environments](README.md)

| Feature | Windows | Linux |
|---|---|---|
| [Fingerprinting protection in frames](#fingerprinting-protection-in-frames) | ✅ 0.1.9 | ❌ 0.2.0 |
| [A protection change in the open tab](#a-protection-change-in-the-open-tab) | ✅ 0.1.9 | ⬜ |
| [A protection change that keeps the other tabs](#a-protection-change-that-keeps-the-other-tabs) | ✅ 0.1.9 | ⬜ |
| [Global Privacy Control](#global-privacy-control) | 🟡 0.1.9 | ⬜ |
| [Tracking parameter cleaning](#regression-scenarios) | 🟡 0.1.9 | ⬜ |
| [Privacy panel](#regression-scenarios) | 🟡 0.1.9 | ⬜ |
| [Security boundaries between pages and the app](#regression-scenarios) | 🟡 0.1.9 | ⬜ |
| [Site permissions](#regression-scenarios) | 🟡 0.1.9 | ⬜ |
| [YouTube Auto skip ads](#youtube-auto-skip-ads) | 🟡 0.2.5 | ⬜ |
| [Password vault & autofill hardening](#password-vault--autofill-hardening) | 🟡 0.1.9 | 🟡 0.1.9 |
| [Autofill list and save question drawn by the browser](#autofill-list-and-save-question-drawn-by-the-browser) | 🟡 0.2.0 | ⬜ |
| [Autofill fills only visible fields](#autofill-fills-only-visible-fields) | 🟡 0.2.0 | ⬜ |
| [Logins by exact host](#logins-by-exact-host) | 🟡 0.2.0 | ⬜ |
| [Vault in backups and sync, master password strength](#vault-in-backups-and-sync-master-password-strength) | 🟡 0.2.0 | ⬜ |
| [Replacing the vault key](#replacing-the-vault-key) | 🟡 0.2.0 | ⬜ |
| [Password export without spreadsheet formulas](#password-export-without-spreadsheet-formulas) | 🟡 0.2.0 | ⬜ |
| [Vault locks with the computer](#vault-locks-with-the-computer) | 🟡 0.2.0 | ⬜ |
| [Vault copies kept out of Linux clipboard history](#vault-copies-kept-out-of-linux-clipboard-history) | ➖ | ⬜ |
| [Password system hardening (0.2.2)](#password-system-hardening-022) | 🟡 0.2.2 | ⬜ |
| [Site permission request: look, tab ownership and waiting requests](#site-permission-request-look-tab-ownership-and-waiting-requests) | 🟡 0.2.2 | ⬜ |
| [Security, isolation, persistence and UI audit fixes (0.2.5)](#security-isolation-persistence-and-ui-audit-fixes-025) | 🟡 0.2.5 | ⬜ |

## Fingerprinting protection in frames

- **How to test:** the `fingerprint-frames` scenario.
- **Windows:** 2026-12-01, 0.1.9, commit `4e2394b`, W-native. The page and frames with a same-origin address, `srcdoc`, `blob:`, blank, of another site, sandboxed and `data:`, with and without an exception. Canvas, WebGL and audio were checked by the functions being replaced, without comparing what they return.
- **Linux:** 2026-12-04, 0.2.0 in development, working tree on `b17ee2c0`, Fedora 45, KDE on Wayland, `fast` native-test build. **Failed** at `protected: every frame measured`: on Linux the tab's navigation check also runs for the frames, and it blocks frames with `data:` and `blob:` addresses, so they never load. Frames with `srcdoc` and blank ones were blocked the same way and are allowed since this change; they were not checked on their own, because the scenario stops at the first missing frame. See [pending on Linux](../roadmap/linux-pending.md).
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
- **Windows:** 2026-12-02, 0.1.9 in development, commit `51d15cc`, Windows 11 build 26300 with WebView2 158.0.4370.45. The `gpc` and `gpc-contexts` scenarios passed. The fixture checked the signal on page, frame and worker requests and its omission for a site exception.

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
- **Windows:** 2026-12-02, 0.1.9 in development, commit `51d15cc`, Windows 11 build 26300 with WebView2 158.0.4370.45. The JavaScript suite and native `privacy` scenario passed. Live YouTube verification with site protections off is pending.
- **Linux:** 2026-12-02, 0.1.9 in development, commit `51d15cc`, Ubuntu 22.04 on GitHub Actions. The JavaScript suite passed, including the Auto skip tests. Native WebKitGTK and live YouTube checks are pending. [CI results](README.md#automated-validation-for-019)
- **Windows, rules:** 2026-12-08, 0.2.2 in development, commit `e1b9b1e` + working tree, Windows 11 build 26300, W-auto. The skip buttons, ad classes and markers now come from the [shield rules](ad-blocking.md#shield-rules); `tests/auto-skip.test.mjs` passed with the rules built into Spark. The native scenario and live YouTube were not run.
- **Windows, native:** 2026-12-10, 0.2.2 in development, working tree on `a4aee95`, W-native (`parallel` build). The `privacy` scenario passed with the script filled in with the shield rules built into Spark, as the app does. Live YouTube was not run.
- **Linux:** not tested since the script reads the shield rules.
- **Windows, independent of protections:** 2026-12-21, 0.2.5 in development, working tree on `150ad823`, Windows 11 build 26300. Auto skip no longer pauses when the shield, site protections or ad blocking are off. `tests/auto-skip.test.mjs`, `tests/privacy-popover.test.mjs` and the Rust unit tests passed. The native scenario, `--shield-off` live check and a real skip with ad blocking off on YouTube were not run.
- **Linux, independent of protections:** not tested.

## Password vault & autofill hardening

- **How to test:** Rust unit tests (`vault::`, `backup::`, `autofill::`, `security::sequence`), JS tests (`password-vault.test.mjs`, `vault-model.test.mjs`, `autofill-hardening.test.mjs`, `autofill-roles.test.mjs`, `isolation.test.mjs`, `freeze-prevention.test.mjs`), `npm run check`, and native `autofill` / `vault-totp` scenarios.
- **Windows:** 2026-12-02, 0.1.9 in development, commit `51d15cc`, Windows 11 build 26300 with WebView2 158.0.4370.45. The Rust and JavaScript suites, Svelte checks, and the `vault-totp` scenario passed. The `autofill` scenario timed out in two runs and passed in a diagnostic run with delayed clicks. [Native regression results](README.md#native-regression-on-windows)
- **Windows rerun:** On the same date and environment, the `autofill` scenario passed after the test was updated to respect the click protection interval. The isolated `fast` build used the working tree on `51d15cc`. Windows Hello remains a separate check.
- **Linux:** 2026-12-02, 0.1.9 in development, commit `51d15cc`, Ubuntu 22.04 on GitHub Actions. The Rust and JavaScript suites and Svelte checks passed, including the vault and autofill regression tests. Native WebKitGTK scenarios are pending. [CI results](README.md#automated-validation-for-019)

## Autofill list and save question drawn by the browser

The suggestion list and the "save this?" question are Spark's own web views over the page, so a page cannot cover, hide, move or click them; a click counts only after 500 ms in place.

- **How to test:** Rust unit tests (`autofill::popup::`: placement, keys, accepted actions, clicks refused before 500 ms), `node --test tests/autofill-hardening.test.mjs`, and the native `autofill` scenario, which clicks the list and the question in their own web views. By hand: a page that covers the field with a decoy, with `pointer-events: none` over the list, must not get a fill from a click on the decoy.
- **Windows:** 2026-12-04, 0.2.0 in development, working tree on `cd26d6e`, W-native. The Rust (687) and JavaScript (699) suites passed, and the native `autofill` scenario passed: login, card and contact filled by clicking Spark's list, nothing drawn inside the page, locked vault, Escape, switch off, and the save, already-saved and Not now questions. **Not tested:** the decoy page by hand, Windows Hello from the list, a split view, page zoom and a screen scaled above 100%.
- **Linux:** not tested. The surfaces are placed with `linux_layout` like the other overlays; run the native `autofill` scenario on WebKitGTK.

## Autofill fills only visible fields

Besides the focused field, a fill writes only into fields of the form that are big enough, inside the window, shown, not transparent (opacity multiplied down the tree) and the element found at the middle of their visible part. These checks and the `value` setter use functions captured before any page script runs.

- **How to test:** `node --test tests/autofill-hardening.test.mjs` (captured primitives, the fill skips covered fields) and the native `autofill` scenario: the probe page has card and contact fields that are off screen, transparent, faded by two half-transparent parents, covered and clipped, and before the pick it replaces `document.elementFromPoint` and `getComputedStyle` to make two of them look visible and puts its own `value` setter on the phone field. Every hidden field must stay empty, the visible ones filled, and the page setter must not run.
- **Windows:** 2026-12-05, 0.2.0 in development, working tree on `304da19`, W-native. The JavaScript suite (701) and the native `autofill` scenario passed. **Not tested:** real sites with long forms (fields outside the window stay empty by design), fields inside a shadow root.
- **Linux:** not tested. Run the native `autofill` scenario on WebKitGTK; `elementFromPoint` and the captured getters have not been checked there.

## Logins by exact host

A login saved for the page's exact host (or its `www.` alias) is listed first; one saved for another host of the same site is listed after it, under its own heading and marked with that host. **Update** is offered only for a login of the exact host; otherwise a changed password is offered as a new login.

- **How to test:** Rust unit tests `autofill::matching::tests::only_the_exact_host_and_its_www_alias_count_as_the_same_host`, `autofill::login_items_tests` and `autofill::save::tests::a_changed_password_updates_only_a_login_of_the_exact_host`; `node --test tests/autofill-hardening.test.mjs` builds the list surface with a minimal DOM and checks the heading and the host mark. By hand: save a login for a site, open a subdomain of it, check the group and the mark, and change the password there.
- **Windows:** 2026-12-05, 0.2.0 in development, working tree on `a7c33e9`, W-native. The `autofill` Rust tests (30), the JavaScript hardening tests and the native `autofill` scenario (which uses one loopback host, so it does not reach the group) passed. **Not tested:** the group seen in the real surface on a subdomain, and the save question on a subdomain, by hand.
- **Linux:** not tested.

## Vault in backups and sync, master password strength

Backup files and GitHub backups carry the vault only with **Include passwords, cards and contacts** on and backup encryption on; sync only with the `vault` group chosen (off by default) and encryption on. New master passwords need 12 characters; a meter estimates their strength and a weak password typed in the session is reported where the vault can be synced.

- **How to test:** Rust unit tests `backup::vault_policy::tests`, `backup::sync_options::tests::the_vault_is_not_synced_by_default_and_a_saved_choice_needs_encryption`, `vault::strength::tests` and `vault::ops::tests::a_new_master_password_needs_twelve_characters_and_a_weak_one_is_reported`; `node --test tests/backup-sync-groups.test.mjs tests/password-strength.test.mjs`; the native `backup` scenario checks the defaults and that including the vault without encryption is refused. By hand: turn encryption on, include the vault, save a backup file and look for `"vault"` in a decrypted copy; sync with and without encryption; type passwords in the create and change dialogs and watch the meter.
- **Windows:** 2026-12-05, 0.2.0 in development, working tree on `612a1bc`, W-native. The Rust library suite, the JavaScript suite, Svelte checks and the native `backup`, `autofill` and `vault-totp` scenarios passed. **Not tested:** a saved file or a sync run with the vault included (by hand), the meter and the warnings seen in Settings.
- **Linux:** not tested.

## Replacing the vault key

**Replace the vault key** makes a new data key, encrypts every entry, card and contact again, sets a new master password and a new recovery key, and wraps Windows Hello again. Backup merges replace a vault with an older key by the one with a newer key and never the other way round.

- **How to test:** Rust unit tests `vault::ops::tests::replacing_the_key_encrypts_everything_again_and_the_old_secrets_stop_working` and `backup::merge::vault_rotation_tests`; `npm run check`. By hand: replace the key with a master password, with Windows Hello and with Windows Hello only; check that the new recovery key is shown, that the old password and recovery key are refused, and that entries, cards and contacts still open; sync to a second computer and import an older backup afterwards.
- **Windows:** 2026-12-05, 0.2.0 in development, working tree on `599e12a`, W-native. The Rust library suite, the JavaScript suite, Svelte checks and the native `backup`, `autofill` and `vault-totp` scenarios passed. **Not tested:** the dialog in Settings, Windows Hello and sync between two computers (by hand).
- **Linux:** not tested.

## Password export without spreadsheet formulas

The CSV export writes a `'` in front of a title, address, user name or note that starts with `=`, `+`, `-`, `@`, a tab or a carriage return; the import removes it. Passwords and 2FA secrets are written exactly.

- **How to test:** the Rust unit test `vault::csv::tests::text_cells_cannot_start_a_formula_but_passwords_stay_exact`. By hand: save a login titled `=1+1`, export it, open the file in a spreadsheet (the title shows as text) and import it back (the title is `=1+1` again).
- **Windows:** 2026-12-05, 0.2.0 in development, working tree on `ea54a42`, W-native. The Rust library suite passed. **Not tested:** the file opened in a spreadsheet (by hand).
- **Linux:** not tested.

## Vault locks with the computer

While the vault is open, every 5 seconds Spark reads whether the session is locked (Windows: `WTSQuerySessionInformationW`; Linux: logind's `LockedHint`, then `org.freedesktop.ScreenSaver.GetActive`) and locks the vault if it is (`vault/system_lock.rs`).

- **How to test:** Rust unit tests `vault::system_lock::tests` (the Windows one is ignored by default: `cargo test --lib vault::system_lock -- --include-ignored` in an unlocked session). By hand: open the vault, lock the computer for 10 seconds, unlock it: Settings asks for the vault again. On Linux, try GNOME and KDE Plasma.
- **Windows:** 2026-12-05, 0.2.0 in development, working tree on `6241c97`, W-native. The Rust library suite and the ignored test passed: an open session reads as not locked. **Not tested:** locking the computer with the vault open (by hand).
- **Linux:** not tested, and not built: the Linux code path (`loginctl`, `gdbus`) has only been compiled in its shared parts.

## Vault copies kept out of Linux clipboard history

On Linux, a vault copy is offered with GTK's text targets plus `x-kde-passwordManagerHint` = `secret` (`vault/clipboard/platform_linux.rs`), so clipboard managers that honour it skip their history. Windows already keeps vault copies out of the clipboard history.

- **How to test:** on KDE Plasma, copy a password from the vault and open Klipper: it must not be listed; paste it into a text field (it pastes); after 30 seconds the clipboard is empty. `wl-paste --list-types` (Wayland) or `xclip -selection clipboard -t TARGETS -o` (X11) lists the hint.
- **Windows:** not applicable (a Linux-only change, made on `494a38d`).
- **Linux:** not tested, and not built yet.

## Password system hardening (0.2.2)

Autofill suggestions and a submitted form read the vault without postponing the idle lock; a vault with a newer key from sync is taken only when the key here endorsed it (signed header, endorsement chain); erasing the vault keeps a local backup first; turning the master password on for a Windows Hello-only vault asks Windows Hello; a password is copied by id only for an entry just shown after a proof; the brake on wrong master passwords is kept on disk and shared with the app lock; master passwords are compared in Unicode NFC; the strength meter knows repeated pieces and common words; fewer plain copies of passwords stay in memory during import and form capture.

- **How to test:** Rust unit tests `vault::crypto::tests` (`a_password_opens_the_vault_in_any_unicode_form`, `a_newer_key_is_accepted_only_when_the_key_here_endorsed_it`), `vault::service::tests` (`work_a_page_starts_never_keeps_the_vault_open`, `copying_without_a_new_proof_is_allowed_only_for_the_entry_just_shown`), `vault::ops::tests` (brake on disk, app lock guesses, copy after a proof, signing on unlock, Windows Hello to turn the password on), `backup::merge::vault_rotation_tests`, `backup::local::tests`, `app_lock::verifier::tests` and `vault::strength::tests`; `node --test tests/password-strength.test.mjs`; `npm run check`. By hand: leave the vault open on a page that calls `focus()` on a login field every 10 seconds and check it still locks after the idle time; erase a vault and restore it from the *Before erasing the vault* backup; turn the master password on for a Windows Hello-only vault; open a login and copy its password, then wait 5 minutes and copy again (refused until it is opened again); type three wrong master passwords, restart Spark and check the wait is still there; sync a rotated vault to a second computer that has opened its vault once since 0.2.2; type a master password with `ç` from different keyboards.
- **Windows:** 🟡 2026-12-09, 0.2.2 in development, working tree on `7db5088`, W-auto. The Rust library suite (742 passed), the JavaScript suite (829 passed), Svelte checks and clippy passed. **Not tested:** everything listed above by hand, and the native scenarios (`autofill`, `vault-totp`, `backup`, `app-lock`).
- **Linux:** ⬜ not tested. The changes are shared code with no platform branch; run the Rust and JavaScript suites and the hand checks above (Windows Hello steps do not apply).

## Site permission request: look, tab ownership and waiting requests

The request card was redesigned (kind icon, site, short sentence, pointer, queue note). Only the active tab's requests are shown and answered; closing the card, Escape, a click outside or another panel leaves the request pending (the site button pulses and shows it again), and the native side tells the interface when it closes the card by itself so the request is offered again.

- **How to test:** Rust tests `window::permission_popover::bridge::tests`; `npm test`; `npm run check`; the `permissions` native scenario. By hand: ask for the microphone from a test page, open the Extensions panel over the card and check the site button pulses and brings the card back; in split view, ask from the side that is not active and check the card waits until that side is chosen; click the tab bar while the card is open and check the site is not blocked; answer with each button.
- **Windows:** 🟡 2026-12-09, 0.2.2 in development, working tree on `5888ca0`, W-auto. The Rust permission tests, the JavaScript suite (829 passed), `svelte-check` and the architecture check passed. The card was rendered in headless Edge with a sample request and the current-site panel, and the screenshots showed whole buttons, the pointer, the queue note and the reload confirmation hidden. The `permissions` native scenario (W-native, `fast` build, isolated Windows 11 build 26300 with WebView2 158.0.4370.61) passed: it closed the request card with ×, found the request still pending, opened it again with the site button and answered it with the card's own **Allow once** button, which granted the fake microphone; the rest of the scenario (settings panel, remembered decisions, navigation, expiry, hibernation, frames) passed too. **Not tested:** another panel opened over the card, a request from the other side of a split view, a click on the tab bar while the card is open, and the light theme.
- **Linux:** ⬜ not tested. The card and the interface are shared; the Linux request path did not change.

## Security, isolation, persistence and UI audit fixes (0.2.5)

Hardened payment card autofill to require secure contexts (`https://`/loopback), required Windows Hello proof in `vault_hello_disable`/`vault_hello_enable`, verified app-lock proof before `ReplaceExisting` enrollment, hardened `instance_link` (`0600`, bounded reads, concurrency cap, constant-time token check), blocked local-network SSRF in RSS feeds, bounded Google Drive sync chunks, zeroized backup KDF keys and `Contact` records with NFC password normalization, propagated `ContentProfile` to site popups and PiP windows, removed duplicate Windows fullscreen handler, fixed Rule 9 lock ordering in shutdown and backup import, cleared `download_jobs` on download clear, added SQLite `journal_size_limit` and `site_icons(updated_at)` index, wrapped native `wnd_proc` and Linux GTK callbacks in `isolate::run`, fixed the `HistoryDrawer`/`siteIconStore` >200 icon loop, and added upward flip for new-tab search suggestions.

- **How to test:** `cargo test --manifest-path src-tauri/Cargo.toml --lib`, `npm test`, `npm run check`, `npm run security:check`, and native scenarios (`autofill`, `backup`, `privacy`, `permissions`, `pip`, `downloads`).
- **Windows:** 🟡 2026-12-21, 0.2.5 in development, working tree on `794d71c3`, W-auto. Verified with Rust library tests, JS unit/static-guard tests (`isolation`, `freeze-prevention`, `app-security`, `documentation`, `architecture`), `svelte-check`, and `security:check`. **Not tested:** live end-to-end native scenarios and manual UI checks.
- **Linux:** ⬜ not tested. Linux-specific paths (`site_popup/linux.rs`, `fullscreen.rs`, `linux_layout.rs`, `process_failure.rs`, `webview_manager.rs` WebKitGTK history, `0600`/`0700` Unix permissions) were updated for parity and panic isolation but have not yet been compiled or run on Linux.
