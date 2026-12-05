# Passwords and autofill: remaining security work

[Português](../../pt-BR/roadmap/password-autofill-security.md)

Noted on 2026-12-04, with 0.2.0 in development, after a security review of the password vault and autofill. The review found seven problems, ranked from most to least serious. The first is fixed; this page lists everything that is still open, so the work can be picked up in order.

## Done

- [x] **1. The suggestion list and the save question were drawn inside the page** (commit `6a876c3`). A hostile page could cover them, make them invisible or move them under the pointer (clickjacking), and post fake "choose", "unlock", "save" and "not now" messages. They are now Spark's own web views over the page ([autofill](../features/autofill.md#filling-in-pages)): the page script only reports the focused field, where it is and the keys pressed in it, and a click counts only after the surface has been visible in place for 500 ms.
  - Tested on Windows: Rust and JavaScript suites and the native `autofill` scenario ([test record](../testing/privacy.md#autofill-list-and-save-question-drawn-by-the-browser)).
  - [ ] **Linux:** run the native `autofill` scenario on WebKitGTK. The surfaces use `linux_layout` like the other overlays, but their placement over a page has never been seen there.
  - [ ] **By hand, Windows:** a page that covers the field with a decoy and puts `pointer-events: none` over the list must not get a fill; Windows Hello from the list; split view; page zoom; a screen scaled above 100%.

## Open, in the order to do them

### 6. Fill only fields the person can see

The fill writes into every field of the form that has a role, visible or not. A page can add hidden fields (`display: none`, zero size, off screen, `opacity: 0`, behind another element) named like an address or a phone, and receive data the person never saw being filled. This matters most for contact info and cards.

- [ ] In `src-tauri/src/autofill/autofill.js`, fill only the focused field and fields that are visible: non-zero size, inside the page, not `visibility: hidden`/`display: none`, not transparent, and not covered at their centre (`elementFromPoint`).
- [ ] Capture `Element.prototype.getBoundingClientRect`, `getComputedStyle` and `document.elementFromPoint` when the script starts, like the other primitives, so the page cannot replace them to fake visibility.
- [ ] Capture the `value` setter of `HTMLInputElement`/`HTMLSelectElement` from their prototypes at start and use it to fill, so a setter defined later by the page does not see the value first.
- [ ] Tests: a page with hidden contact and card fields in `tests/native/autofill.mjs` (nothing filled there) and a static check in `tests/autofill-hardening.test.mjs` that the captured primitives are used.

### 2. Logins offered on subdomains

`same_site` in `src-tauri/src/autofill/matching.rs` offers a login saved for `example.com` on `login.example.com` and the reverse, and on nested subdomains. If any subdomain of a site is taken over (an old CNAME, a user-content host on the same domain), it gets the site's passwords.

- [ ] Offer by default only logins saved for the **exact host** (and the `www.` alias).
- [ ] Show logins of other hosts of the same site in a separate group of the list, marked with their host ("saved for example.com"), or behind a setting, so filling them is a conscious choice.
- [ ] Update the matching unit tests and the [autofill](../features/autofill.md) page (EN and pt-BR).

### 3. "Update the password?" for a login of another host

`save.rs` already prefers a login with the exact host, but falls back to one of another host of the same site (`family_update`). A subdomain can then offer to overwrite the password of the main site.

- [ ] Offer **Update** only for a login saved for the exact host; otherwise offer **Save** as a new login.
- [ ] Unit test in `autofill::save`.

### 4. The vault leaves the computer by default, and the documentation says it does not

Backups, WebDAV/Nextcloud, GitHub and Drive sync include the vault group by default (`RestoreGroup::ALL`). The vault is encrypted, but then its safety depends only on the strength of the master password against an offline attack on a copy that is outside the computer. The minimum is 8 characters (`MIN_PASSWORD_CHARS` in `vault/crypto.rs`).

- [ ] Leave the vault out of sync and backups by default, or include it only when the backup itself is encrypted with a separate key; say so where the groups are chosen.
- [ ] Raise the master password minimum (for example to 12) and show a strength estimate when it is created or changed; warn when the vault is synced with a weak password.
- [ ] Fix the stale documentation: the [security review](../security/account-containers-vault-review.md) says the vault is excluded from backups, sync and private windows and that there is "no page integration", and the Storage section of [autofill](../features/autofill.md#storage) says cards and contacts are not part of backups or sync. Both are no longer true (EN and pt-BR).

### 5. Changing the master password does not change the vault key

`change_password` in `vault/crypto.rs` wraps the **same** data key with the new password. Someone who copied the vault file or a backup before the change, and knew or cracked the old password, still opens every later copy. The recovery key does not change either.

- [ ] Offer a **rotation**: a new data key, every entry and record encrypted again, a new recovery key shown once, and Windows Hello wrapped again.
- [ ] Decide how sync handles it: `same_vault` in `backup/merge.rs` compares the recovery wrap, so after a rotation two copies count as different vaults and do not merge. The rotated copy must win, and the old one must not come back from another device.
- [ ] Recommend rotation in the interface after a password change made because of a suspected leak.

### 7. Smaller hardening

- [ ] **CSV export:** `push_cell` in `vault/csv.rs` writes cells as they are. A title or URL starting with `=`, `+`, `-`, `@`, tab or carriage return runs as a formula when the file is opened in a spreadsheet. Prefix those cells with `'`, except password and TOTP columns, which must stay exact (document it).
- [ ] **Lock the vault when the system locks** (Windows session lock, `org.freedesktop.login1`/screensaver on Linux), next to the idle lock.
- [ ] **Linux clipboard:** `vault/clipboard/platform_linux.rs` sets plain text. Add the `x-kde-passwordManagerHint: secret` target so clipboard managers do not keep the password in their history (Windows already excludes it from history).
- [ ] **Windows Hello:** document that the Hello unlock wraps the key with a signature that is always the same for the same challenge, so it protects against someone without the device, not against code running as the user; recommend the master password for high-risk use.

## How to continue

Each item is one change with its own commit, changelog entry (EN and pt-BR, in the version in progress) and row in the [test record](../testing/README.md), as for item 1. Items 2 and 3 can go together; item 4 needs a decision on the default before code.
