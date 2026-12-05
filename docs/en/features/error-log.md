# Error log and error notifications

[Português](../../pt-BR/features/error-log.md)

Spark tells the user when something goes wrong and keeps a local log, so bugs can be reported with the details already collected. Unless the user turns on [automatic reports](#automatic-reports), Spark uploads nothing by itself: the user chooses to send an error.

## Notification

When an error happens, a card appears in the **bottom-right corner** of the browser window (up to three at a time, the rest wait). It stays until dismissed and has two buttons:

Pages are drawn above the interface, so the card is a small web view of its own, one per browser window, sized to its content: the rest of the page stays clickable. It is hidden while a page is in fullscreen.

- **View error** shows the details inside the card.
- **Send error** shows two choices. Each opens a new Spark tab with the report already filled in (Spark version, system, time, level, type, summary and details, cut to fit the address limit); the user reviews it and submits there. If the page cannot be opened, the card says so.
  - **Form (no account)**: a [Google Forms report form](https://docs.google.com/forms/d/e/1FAIpQLSdObtVRgOG6HM3iXVc5Q9uFnTQlOjRU75Gv6JZzND-BpcPptQ/viewform) that anyone can send anonymously. The first line is the type and summary. Submissions go to the developer, not to the public issue list.
  - **GitHub (account needed)**: the project's **new issue** page (`https://github.com/BadTonho/SparkBrowser/issues/new`). The issue is public.

Errors raised before the interface is listening (up to five) are kept, and the interface asks for them as soon as it starts (`get_unseen_errors`).

The same error is shown at most once a minute and at most five cards appear per minute, so a loop cannot flood the screen.

## Automatic reports

**Settings → Privacy and security → Diagnostics → Send error reports automatically** is **off by default**. While it was never answered, the error card shows an invitation below the errors, with **Turn on** and **Not now**; either answer ends the invitation. Turning it on also sends the errors already shown in that run.

- **What is sent:** every `error` and `critical` notification: type, summary, Spark version, system, time, level and details, posted to the same Google form as the manual report, marked `Sent: automatically`. Warnings are never sent.
- **Redaction:** on top of the log redaction, whole addresses become `[address]` and e-mails `[email]`. File names, paths outside the home folder and domains written without a scheme can remain.
- **Limits:** the same error (digits ignored) once per version, at most 10 reports per day, remembered in `logs/auto-report.json`. The text is cut at 6,000 characters.
- **Failures:** a report that cannot be sent (offline, form unavailable) is logged as a `warning` and not queued for later; the same error is tried again if it happens again. The form submission address is not an official Google API.
- **Never sent from:** private windows, development builds and the native-test application (the last two accept only a local `http://127.0.0.1` address in `SPARK_AUTO_REPORT_URL`).
- The choice belongs to each profile and is not part of backups. The request does not use the DNS over HTTPS setting.

## Levels

Every entry has one of four levels. Only the two serious ones interrupt the user with a card; the other two are only written to the log.

| Level | Meaning | Examples | Card |
| --- | --- | --- | --- |
| `info` | Notable events that are not problems | start, normal close | no |
| `warning` | A failure Spark ignored and recovered from | a discarded `Result` in Rust, an empty `.catch` in the interface, the start of a freeze | no |
| `error` | Something failed and the user may notice | native errors, script errors | yes |
| `critical` | The app itself is in trouble | a panic, a freeze that ended, a run that did not close normally | yes, in a stronger red |

## What counts as an error

| Type | Source |
| --- | --- |
| `panic` | An unexpected internal error in the Rust code (any thread) |
| `hang` | The main thread did not answer a watchdog for 10 seconds; reported when it answers again, with the duration |
| `native` | Any error Spark already showed through the `browser-error` event (downloads, privacy, tab operations, and so on). Blocks by the shield ("Navigation blocked") are intentional and are not reported |
| `interface` | A script error or unhandled rejection in the browser interface (shell, settings, tools, downloads) |
| `new-tab` | A script error or unhandled rejection in the new-tab page (limited to 3 per page load) |
| `shutdown` | Saving or closing Spark failed (save error, installer or restart). The log has the exact failure, the purpose and the phase; the closing dialog shows only a friendly message |
| `unclean-exit` | The previous run left its `session.running` marker behind: a crash, a force-closed freeze or a power loss. Shown a few seconds after start |
| `startup` | A launch Spark refused before opening the profile: the profile is already in use, or a command-line argument (`--profile`, `--erase-profile`, the private window ones) is invalid. Spark logs it and exits instead of crashing |

### Context of a freeze

A freeze has no error message, so its `hang` entry carries a **trail**: the last 40 things the app was asked to do (every interface command and every popover open or close), each with time and thread. The last line is the most likely cause. The trail also holds the phases of start-up (opening the profile database, restoring the session, waiting for the filter lists, opening the page view, becoming ready for commands) and every time the page of an interface starts or finishes loading, because an interface that stops answering right after it loads has sent no command yet. The warning of an interface that stops answering says how long before it its page finished loading, and, when the trail is empty, says so in words: the interface froze before it ran its first command.

**Long frames.** Every interface page (the shell, its panels and Settings) watches its own frames from the moment it opens, earlier frames included. A frame that runs scripts for **1 second or more** without drawing is written as an `interface` warning, *The interface was busy for N ms without drawing or answering*, with up to five of the scripts that ran in it, longest first: what started them, the function, the file of the interface and the position in it. That names the code behind a freeze, which the trail of a `hang` warning cannot. It uses the `long-animation-frame` entries of WebView2, or `longtask` entries (without scripts) on an engine that only has those; WebKitGTK has neither, so on Linux nothing is written. The code is in [`src/lib/services/long-frames.js`](../../../src/lib/services/long-frames.js). On Windows the entry also lists **where every thread is waiting** (its call stack), which shows a deadlock directly: two threads each waiting for something the other holds. Function names appear when the `.pdb` file is next to the executable (development builds); a released build shows module offsets. The code is in [`src-tauri/src/hang_stack.rs`](../../../src-tauri/src/hang_stack.rs).

### Failed commands and the console

Every interface command that fails is logged as a `warning` (`Command "name" failed: …`), even when the caller handles the failure. Anything the interface prints with `console.error` is logged as a `warning` too.

### Failures that were ignored

Code that used to throw an error away now logs it as a `warning` with the place that ignored it:

- In Rust, `let _ = result;` became `crate::error_log::ignored(result);`, which logs the error and the file and line. Use it for every new `Result` that is deliberately ignored.
- In Rust, use `crate::sync::Mutex` and `crate::sync::RwLock` instead of the `std::sync` ones (only `error_log` keeps the `std::sync` locks, because the recovery writes to the log). They never stay poisoned: when a panic poisoned a lock, the next `lock()`, `read()` or `write()` keeps the state the panic left, clears the poison flag and logs a `warning` with the file and line. Before, a poisoned lock made a feature stop silently (`let Ok(..) = lock() else { return }`) or panic on every later call (`.expect()`). `lock()` keeps the `Result` signature of `std::sync` but is always `Ok`; `mutex.guard()` and `crate::error_log::lock(&mutex)` return the guard directly.
- In the interface, an empty `.catch(() => {})` became `.catch(logIgnored)` (`src/lib/services/ignored-error.ts`). Promise queues that only keep a chain alive keep their empty catch, because the error belongs to the caller.

Everything that used to be printed only to the console (`eprintln!`) is now logged as a `warning` too (`crate::error_log::warn`), and the new-tab page logs its ignored failures through `window.__sparkLogIgnored`. Not covered yet: Rust code that only compiles on Linux was converted without being compiled here, the scripts injected into Google Drive pages (`gdrive_bridge.js`) still have best-effort empty catches, and a few Rust places turn an error into a plain "failed" without keeping its text.

## Log file

`logs/spark-errors.log` inside the Spark data directory (on Windows, `%APPDATA%\org.spark.browser\logs`). Every entry, each start and each normal close is appended there, one line per entry with its level (`[INFO]`, `[WARN]`, `[ERROR]`, `[CRITICAL]`). The same entry is written at most once every 10 seconds, except `critical`; the next entry written for it says how many repeats were skipped (`repeated N more times since the last entry`). At 512 KB it is renamed to `spark-errors.log.old`, so it never uses more than about 1 MB. Private windows do not write to it or show these cards.

## Viewing the log in the app

**Settings → Local diagnostics** lists the latest entries of the log (up to 150, newest first, read from the end of `spark-errors.log`), each with its level and time (UTC) and the full text with details. A filter picks one level, **Copy** puts the listed entries on the clipboard so they can be pasted into a report, and the path of the log file is shown at the bottom. This screen sends nothing. The internal performance counters (operation timings and interface commands) are in a collapsed "Internal performance" block below. The `get_recent_errors` command is in [`src-tauri/src/commands/error_report.rs`](../../../src-tauri/src/commands/error_report.rs).

## Privacy

Reports are redacted before they are logged or shown: the user's home folder becomes `~`, and any `http(s)://` address is cut after the host (`https://example.test/…`), so the names of visited sites can remain. Summaries are limited to 300 characters and details to 16,000.

Opening either choice already sends the prefilled text to that site (Google or GitHub), even before it is submitted. Review it before submitting.

## Code

- [`src-tauri/src/error_log.rs`](../../../src-tauri/src/error_log.rs): log, redaction, rate limit, panic hook, hang watchdog, run marker. `install` runs in `run()` before any window opens, `watch` in the application `setup`, `clean_exit` on `RunEvent::Exit`.
- [`src-tauri/src/commands/error_report.rs`](../../../src-tauri/src/commands/error_report.rs): the `report_frontend_error` command used by the interface.
- [`src-tauri/src/window/new_tab/bridge.js`](../../../src-tauri/src/window/new_tab/bridge.js): sends new-tab page errors through the authenticated `/error` bridge path.
- [`src/lib/components/status/ErrorReportToast.svelte`](../../../src/lib/components/status/ErrorReportToast.svelte): decides what the card shows and acts on its buttons.
- [`src-tauri/src/window/error_card/`](../../../src-tauri/src/window/error_card/mod.rs) and [`public/overlays/error-card.js`](../../../public/overlays/error-card.js): the card's native web view and its page.
- [`src/lib/services/error-report.js`](../../../src/lib/services/error-report.js): the issue and form addresses. The form address and field identifier must be updated together if the form is recreated.
- [`src-tauri/src/auto_report.rs`](../../../src-tauri/src/auto_report.rs): automatic sending. It repeats the form address and field of `error-report.js`; a test keeps them equal.
