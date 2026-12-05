# Passwords and autofill: remaining security work

[Português](../../pt-BR/roadmap/password-autofill-security.md)

Noted on 2026-12-04, with 0.2.0 in development, after a security review of the password vault and autofill. The review found seven problems, ranked from most to least serious. The first is fixed; this page lists everything that is still open, so the work can be picked up in order.

## Done

- [x] **1. The suggestion list and the save question were drawn inside the page** (commit `6a876c3`). A hostile page could cover them, make them invisible or move them under the pointer (clickjacking), and post fake "choose", "unlock", "save" and "not now" messages. They are now Spark's own web views over the page ([autofill](../features/autofill.md#filling-in-pages)): the page script only reports the focused field, where it is and the keys pressed in it, and a click counts only after the surface has been visible in place for 500 ms.
  - Tested on Windows: Rust and JavaScript suites and the native `autofill` scenario ([test record](../testing/privacy.md#autofill-list-and-save-question-drawn-by-the-browser)).
  - [ ] **Linux:** run the native `autofill` scenario on WebKitGTK. The surfaces use `linux_layout` like the other overlays, but their placement over a page has never been seen there.
  - [ ] **By hand, Windows:** a page that covers the field with a decoy and puts `pointer-events: none` over the list must not get a fill; Windows Hello from the list; split view; page zoom; a screen scaled above 100%.

- [x] **6. The fill wrote into fields the person could not see.** Besides the focused field, a fill now writes only into fields of the form that are big enough, inside the window, shown, not transparent (opacity multiplied down the tree) and not covered at the middle of their visible part (`elementFromPoint`). These checks and the `value` setter use functions captured before any page script runs ([autofill](../features/autofill.md#filling-in-pages)).
  - Tested on Windows: JavaScript suite and the native `autofill` scenario, with hidden, covered, clipped and faded fields and a page that fakes `elementFromPoint`, `getComputedStyle` and the field's `value` setter ([test record](../testing/privacy.md#autofill-fills-only-visible-fields)).
  - [ ] **Linux:** run the native `autofill` scenario on WebKitGTK.

- [x] **2. Logins offered on subdomains** and **3. "Update the password?" for a login of another host.** A login saved for the page's exact host (or its `www.` alias) is listed first; one saved for another host of the same site comes after it, under *Saved for other addresses of this site*, each marked with the host it was saved for. **Update** is offered only for a login of the exact host; otherwise a changed password is offered as a new login ([autofill](../features/autofill.md#filling-in-pages)).
  - Tested on Windows: Rust unit tests of matching, list order and the save decision, and the list surface built with a minimal DOM ([test record](../testing/privacy.md#logins-by-exact-host)).
  - [ ] **By hand:** the group in the real surface on a subdomain, and the save question there. The native scenario uses one loopback host and cannot reach it.
  - [ ] **Linux:** not tested.

- [x] **4. The vault left the computer by default, and the documentation said it did not.** Decision (2026-12-05): the vault leaves only when chosen and only inside a backup encrypted with the backup password; sync choices saved before keep the vault group but send nothing until encryption is on, with a notice. Backup files and GitHub carry it with **Include passwords, cards and contacts** (off by default); sync with the `vault` group (off by default); local backups in Spark's data folder keep it (`backup/vault_policy.rs`). New master passwords need 12 characters, a meter estimates their strength (`vault/strength.rs`, mirrored in `services/vault/password-strength.ts`), and a weak password typed in the session is reported in the vault settings and next to the sync group. The security review, password manager, autofill Storage, backup, automatic backups and GitHub pages were corrected ([automatic backups](../features/backup-automation.md#the-password-vault-in-backups)).
  - Tested on Windows: Rust and JavaScript suites and the native `backup` scenario ([test record](../testing/privacy.md#vault-in-backups-and-sync-master-password-strength)).
  - [ ] **By hand:** a saved file and a sync run with the vault included; the meter and the warnings in Settings.
  - [ ] **Linux:** not tested.

- [x] **5. Changing the master password did not change the vault key.** **Replace the vault key** in the vault options makes a new data key, encrypts every entry, card and contact again in one transaction, sets a new master password, shows a new recovery key once and wraps Windows Hello again (`vault::crypto::rotate`, `vault::ops::rotate_key`). The header keeps the vault's identity (`lineage`) and a key counter (`generation`); a backup merge takes a copy with a newer key over an older one, never the reverse, and lists the items only the old copy had (`backup/merge.rs`). The row explains when to use it (a password or recovery key that may have leaked), and the password manager page says that a plain password change keeps the key ([password manager](../features/password-manager.md)).
  - Tested on Windows: Rust unit tests of the rotation and of the merge rule, the JavaScript suite and the native `backup`, `autofill` and `vault-totp` scenarios ([test record](../testing/privacy.md#replacing-the-vault-key)).
  - [ ] **By hand:** the dialog in Settings, with Windows Hello and with Windows Hello only; sync between two computers.
  - [ ] **Linux:** not tested.
  - Known limit: the key counter is not signed; the backup encryption, required for the vault to sync, is what keeps a forged "newer" copy out.

## Open, in the order to do them

### 7. Smaller hardening

- [x] **CSV export**: a title, URL, user name or note starting with `=`, `+`, `-`, `@`, tab or carriage return is written with a `'` in front, and the import removes it; password and TOTP columns stay exact, as the [password manager](../features/password-manager.md) page says ([test record](../testing/privacy.md#password-export-without-spreadsheet-formulas)). Tested on Windows with the Rust unit test; **by hand** (a spreadsheet) and **Linux** not tested.
- [x] **Lock the vault when the system locks**: while the vault is open, the session's lock state is read every 5 seconds (Windows session flags; logind `LockedHint`, then `org.freedesktop.ScreenSaver` on Linux) (`vault/system_lock.rs`, [test record](../testing/privacy.md#vault-locks-with-the-computer)). Tested on Windows with unit tests and a read of an open session; **by hand** (locking the computer) and **Linux** (not even built) pending.
- [x] **Linux clipboard:** `vault/clipboard/platform_linux.rs` now offers the text with the `x-kde-passwordManagerHint: secret` target, so clipboard managers that honour it do not keep the password in their history ([test record](../testing/privacy.md#vault-copies-kept-out-of-linux-clipboard-history)).
  - [ ] **Linux:** build it and check Klipper, pasting and the 30-second clean-up; it was written on Windows and has not been compiled.
- [ ] **Windows Hello:** document that the Hello unlock wraps the key with a signature that is always the same for the same challenge, so it protects against someone without the device, not against code running as the user; recommend the master password for high-risk use.

## How to continue

Each item is one change with its own commit, changelog entry (EN and pt-BR, in the version in progress) and row in the [test record](../testing/README.md), as for item 1. Items 2 and 3 can go together; item 4 needs a decision on the default before code.
