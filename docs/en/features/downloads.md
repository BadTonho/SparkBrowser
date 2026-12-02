# Resumable local downloads

The manager opens below its toolbar button and shows combined progress on the button border; see [the floating panel](downloads-popover.md).

The download manager supports Pause, Resume, Restart, Cancel and optional SHA-256 verification. URL transfers and their partial files persist locally. Restarting the application restores their state without opening connections; resume is always explicit. Up to two operations run simultaneously, with at most 64 unfinished tasks including paused transfers. **Settings → Downloads → Ask where to save each download** opens the native save dialog before each page or URL-panel download (see [Settings → Downloads](#settings--downloads)). It defaults on when no saved value exists; canceling the dialog creates no task or partial file.

## Settings → Downloads

- **Location** shows the folder downloads are saved to when Spark does not ask each time, and **Change** opens a folder picker. The folder must exist and accept a new file (Spark checks with a short temporary file that it removes). **Use the default folder** goes back to the system Downloads folder. If the chosen folder disappears or stops being writable, downloads fall back to the system folder and the error log says why. The save dialog of **Ask where to save** also opens in this folder. The choice is stored on this computer only and is not part of backups, since a path means nothing on another machine. Downloads already finished stay where they are.
- **Ask where to save each download** (on by default) is described above. It moved here from Performance.
- **Show downloads when they finish** (on by default) opens the downloads panel when a download you watched running completes. It only acts in the window you are using, and does not open for old downloads that merely load again.

URL transfers use asynchronous HTTP, a 20-second connection timeout and a 30-second read inactivity timeout, without an overall duration limit while data progresses. Resumption requires a strong ETag, the same final URL and a matching `206 Content-Range`. Weak/missing validators, changed representations, ignored ranges and inconsistent responses require an explicit restart. Current shield and redirect restrictions apply to each new request.

Partials live in `.spark-partials` under the selected destination directory. Durable checkpoints store the confirmed byte count and SHA-256 of that prefix. Before resuming, Spark rehashes the prefix, rejects damaged/missing data and truncates any unconfirmed tail. Completed files publish without overwriting existing paths. If a selected name is taken, the manager adds a numbered suffix such as `report (1).pdf`; it repeats the check at publish time to handle races. The finalization journal recovers interruptions between publishing the file and recording completion; the task ID prevents duplicate history records. Partials remain until completion or explicit cancellation/restart. Clearing history does not delete files or paused tasks.

An optional expected SHA-256 is checked before a URL transfer is marked complete. Completed downloads can also be checked again against an expected hash. Verification runs outside the UI thread; a mismatch never deletes a completed file. Hashes are integrity checks, not malware scanning.

Windows page downloads use WebView2 operations directly for progress, pause, conditional resume and cancellation. The save dialog uses a WebView2 deferral before the operation is assigned a partial path. Linux uses the engine download event and the same selected-destination policy, and follows the WebKitGTK download object to report progress and to cancel it; WebKitGTK cannot pause or resume a transfer, so those actions are not offered there. COM objects stay on the UI thread and commands validate WebView generation. Paused native transfers keep their originating WebView protected. An engine operation cannot be recovered after restarting the application; interrupted native tasks provide their source page rather than replaying authenticated, POST or blob requests through the URL downloader. Completed native files remain verifiable.

### Dangerous files started by a page (Windows)

When a page starts a download of a type that can run code or change the system when opened (`.exe`, `.msi`, `.bat`, `.ps1`, `.vbs`, `.jar`, `.lnk`, `.reg` and the rest of the list in `src-tauri/src/downloads/native_windows/confirm.rs`), WebView2 runs a save security check that waits for an answer in its own download interface. Spark hides that interface, so without an answer the download stayed at 100% forever. Spark now holds that check with a deferral and asks instead:

- The download shows **Waiting for your confirmation** with the warning *This type of file can harm your computer. Keep it only if you trust the site it came from.* and the buttons **Keep** and **Discard**. The question comes when the download starts; the transfer goes on meanwhile.
- The downloads panel opens by itself in the window of the tab that started the download, whatever **Show downloads when they finish** says, since only the panel can answer.
- **Keep** lets WebView2 finish saving the file. **Discard** cancels the save and removes the partial file. Cancelling, closing the tab or quitting Spark also discards it.
- Other types are saved without asking: WebView2 sees only Spark's `.part` name, so Spark judges the real type and tells WebView2 to skip its own policy for them.
- The error log records, at **Info**, when a download waits and when it is kept.

Every page download is also checked straight from WebView2 every 5 seconds. If progress or state events stop arriving, the list is brought back in step with the real transfer. A transfer that receives nothing for 30 seconds is written to the error log as `native download stalled`.

New commands and events are local-shell only. Transfer journals use the named `resumable-downloads-v1` migration, remain outside backups and never sync to a server. Tests redirect Downloads only for the isolated native-test identifier, inside the scenario's data directory.

Run `npm run test:native -- --case downloads` to exercise restart, byte-for-byte equality, invalid ranges/validators, local corruption, checksums and native Windows controls. Rust tests cover range parsing, journal rollback, idempotent completion, path validation and collision-safe publishing.
