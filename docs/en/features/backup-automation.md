# Automatic backups, history and encryption

Settings → Data & Backup includes an **Automatic backups** panel built on top of the reviewed import described in [Local backup and reviewed import](backup.md). Desktop builds only.

## Scheduled backups

- **Back up automatically** keeps a rolling history in the application data directory (`backups/`). Frequency is every 6 hours, daily or weekly. It is **on by default**, daily, so a new profile gets its first backup shortly after the first start. Turning it off is remembered; only a profile that never touched the schedule gets the default.
- While Spark is open, persistent edits automatically update the newest scheduled snapshot in the background after 5 seconds of quiet without overwriting older interval checkpoints, so closing the browser never needs to build a snapshot or wait.
- Local backups are not encrypted unless you turn on encryption below. They contain bookmarks, notes, sessions, tabs, preferences and the password vault (still encrypted with its master password, since these files stay in Spark's own data folder), but never cookies or site permissions.
- **Back up now** creates a snapshot on demand and always writes one.
- The interface checks the schedule once a minute and shortly after startup, so a backup that came due while the browser was closed is taken on the next launch. Scheduled snapshots compare the streamed SHA-256 fingerprint of data and preferences with the previous snapshot and skip identical content, only refreshing the schedule clock. Initial database hydration and blank New Tabs are ignored so opening Spark without editing anything never triggers unnecessary writes. After a failure the next attempt is delayed by 15 minutes.
- Snapshots are captured through the same flush, session lock and consistency rules as manual export.

## History and restore

- Each snapshot is named `backup-<epoch>-<manual|scheduled|exit>.spark-backup.json`. The panel lists date, origin, size and whether it is encrypted, newest first.
- **Versions to keep** (1–100, default 10) prunes the oldest snapshots after every backup. Lowering the value prunes immediately.
- **Delete backups older than (days)** (1–3650, empty = never) adds an age limit on top of the count. Both limits apply together, and the newest backup is always kept so retention can never empty the history. Limits run after every backup (including a scheduled run that finds nothing changed), when the schedule is saved and when the history is first read after startup, so an age limit works even while no backup is due.
- **“Before replace” safety copies** (see [Selective restore and replace mode](selective-restore.md)) do not count toward the version limit or the age setting. They keep their own policy: the 5 newest, for at most 30 days.
- Retention covers only the local history. Sync targets (Google Drive, synced folder, WebDAV) hold a single `browser.spark-backup.json` that is overwritten on each sync, so there are no old versions there to clean up.
- **Closing is immediate.** With automatic sync and local backups running in the background while Spark is open—1 second after each change for a synced folder, 4 seconds of quiet for Google Drive and WebDAV, and 5 seconds for local snapshots—closing the browser never builds a backup or waits on network sync.
- **Status** sits at the top of the Automatic backups panel: a chip (**Backups are working**, **Last backup failed** or **No backups yet**), the time of the last backup, the next scheduled time, and the number and total size of stored backups. "Last backup" is the newest regular history entry; "Before replace" copies are not counted.
- A failed attempt (manual, scheduled, on close or the safety copy before a replace) is remembered across restarts until a later attempt succeeds, with the time and a translated reason. Only a stable error code is stored, never the native message, so file paths do not end up in the settings database. When the schedule is on, the panel says that Spark will retry automatically. A scheduled run that finds nothing changed counts as success.
- **Restore…** loads the snapshot into the existing review flow: counts, additions, skipped conflicts, optional preferences and stale-preview protection all apply. Nothing changes until **Confirm import**. Restoring is still a merge: current values win on conflicts.
- **Delete** needs a second click on the same button to confirm.
- Snapshot identifiers are validated against the generated name pattern, so a file name from the interface can never reach outside the backup directory. Foreign files and temporary exports in that directory are ignored.

## Password protection

- **Protect backups with a password** encrypts every backup this application writes: manual exports, history snapshots and the sync target (Google Drive, synced folder and WebDAV). The file keeps the `.spark-backup.json` extension.
- Format `spark-backup-encrypted` (envelope version 1): the key is derived with Argon2id (64 MiB, 3 iterations, 1 lane, random 16-byte salt) and the document is sealed with AES-256-GCM using a random 12-byte nonce. Cost parameters are stored in the envelope and bounded when reading, so a hostile file cannot demand unbounded memory or time. A wrong password and a modified file are indistinguishable by design.
- The password is stored only in the system credential store (Windows Credential Manager, or Linux Secret Service through `secret-tool`), under a key separate from the WebDAV secret. It never enters SQLite, backups, logs or the private-profile copy. Passwords have 8 to 256 characters.
- If encryption is on but the password cannot be read, writing fails with an explicit error instead of producing an unencrypted file.
- **Choose backup…**, **Restore…** and sync pulls try the stored password first. When it is missing or does not match (for example an older backup created with a previous password), the interface asks for the password; a wrong attempt keeps the file selected so the user can retry, and **Cancel** releases it. Plaintext backups remain readable with or without a password.
- Changing the password only affects new backups: older ones keep the password they were created with. **Losing the password makes encrypted backups unrecoverable.**
- Encrypted files may be about a third larger than the 32 MiB plaintext limit because of base64; the plaintext limit itself is unchanged.

## The password vault in backups

The vault is encrypted with its master password, but a copy that leaves the computer can be attacked offline for as long as anyone likes. So it leaves only when you choose it, and only inside a backup encrypted with the backup password, which locks it a second time:

- **Include passwords, cards and contacts** (in the **Encryption** card, off by default) puts the vault in backups you save as a file and in [GitHub backups](github-sync.md). It can only be turned on while encryption is on; turning encryption off leaves the vault out again (the choice is kept for when encryption comes back).
- **Sync** (Google Drive, folder, Nextcloud or WebDAV) sends and accepts the vault only while the **Passwords and vault** group is on under **What syncs** (off by default) and encryption is on. A choice saved before 0.2.0, when the vault synced by default, is kept but sends nothing until encryption is on, and the row says so. With a weak master password the row also warns to change it.
- **Local backups** in this history keep the vault: they never leave the computer, and the copy made before a restore must be able to bring the vault back.
- Copies made before the vault was left out (older versions in the cloud, earlier files) still contain it until they are deleted.
- After **Replace the vault key** ([password manager](password-manager.md)), the vault with the new key replaces the copy with the old key when sync or an import brings it in, and a copy with an older key is never taken back over a newer one; both are told apart by the vault's identity and a key counter kept in its header. Logins, cards and contacts that only the old copy had are lost and listed in the import review. Two copies of one vault whose keys were replaced apart are both kept as they are (the one here stays). The header is signed with a key derived from the vault key, and each new key is endorsed by the one before it: a vault with a newer key comes in only when the key on this computer endorsed it, so a forged "newer" vault, even from someone who knows the backup password, is kept out and listed in the review as not approved. A computer whose vault was last opened before 0.2.2 takes a new key only after its vault is opened there once.

## Verification

Rust tests cover envelope roundtrip, wrong password, tampering, hostile KDF parameters, fresh salt and nonce per file, encrypted file and sync roundtrips, stored-password behavior, schedule validation and persistence, snapshot naming, traversal rejection, ordering, uniqueness within one second and retention. `npm test` checks command ACL coverage and mirrored catalogs.

## Background work across windows

The main window runs the timers. Other windows signal edits without copying backup contents into notifications. An upload acknowledges only the revision it started with. Later edits stay queued. Both the schedule and the edit timer respect the 15-minute retry delay after a failed local write. Manual saves remain available.

With startup download enabled, a failed or skipped read keeps automatic uploads on hold. Spark retries the read on a later tick. An empty destination allows the first upload. A conflict requires a decision. Dismissing the preview does not authorize an overwrite. Confirm the review or use an explicit send or apply operation. Restoring a backup refreshes saved notes in open windows and keeps pending drafts.
