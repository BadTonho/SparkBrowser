# Failure isolation

A problem in one part of Spark should stay in that part. Serious failures can still close the application; the goal is that an ordinary one does not, and that every one is in the [error log](./error-log.md).

## Internal errors (panics)

A panic that unwinds out of anything the interface thread runs ends the whole application. Every such entry point goes through a barrier in [`isolate.rs`](../../../src-tauri/src/isolate.rs): commands on the interface thread, tasks sent to it, WebView access, web engine callbacks, window events, navigation, new-window and download decisions. The failed action does nothing or is refused, a command answers `internal.error`, and the log records both the panic (Critical) and where it was contained.

New code must use the protected calls (`run_on_main_thread_isolated`, `with_webview_isolated`, `isolate::com::*`, `isolate::navigation` and the others); [`isolation.test.mjs`](../../../tests/isolation.test.mjs) fails otherwise.

Limits:

- A panic in an **asynchronous command** or background thread does not close Spark, but that task is gone: the interface gets no answer to that call, and a background thread that panics stays stopped until restart. Both are logged.
- On Linux, GTK signal handlers are not behind a barrier yet.
- Memory access violations and stack overflows are not panics: they still end the process.

## Frozen interface

An interface can stop answering with all its processes alive, for instance on a script that never ends. Every 5 seconds the native side asks each window's interface a question ([`interface_watch.rs`](../../../src-tauri/src/webview_runtime/interface_watch.rs)); it does not rely on interface timers, which the engine slows down in minimized windows.

| Silence | What happens |
| --- | --- |
| 15 s | A warning with the trail of recent commands. |
| 45 s | The interface is loaded again. On Windows, the stuck process is ended first ([`stuck_renderer.rs`](../../../src-tauri/src/webview_runtime/stuck_renderer.rs)): it does not answer a request to reload or to stop its script. On Linux, only a reload is asked for. |
| 90 s | Spark restarts, within the restart limit below. |

Time counts only while the native interface thread answers (its freezes are reported separately) and is counted in rounds, so sleeping the computer does not count. Development builds (`tauri dev`) only report, because a debugger pause looks like a freeze. Websites are not watched: a frozen site affects only its tab.

## Lost web engine processes

Pages and the interface are drawn by separate processes of the web engine. Every WebView is watched ([`process_failure.rs`](../../../src-tauri/src/webview_runtime/process_failure.rs)), and only what was lost is rebuilt:

| What ended | What happens |
| --- | --- |
| The process drawing a tab | The tab shows the engine's error screen. Its **Refresh** button and Spark's reload button load it again. Other tabs and the interface are not touched. |
| The process drawing a window's interface | The interface of that window is reloaded; open panels are closed. |
| The process drawing a panel or menu | The panel is discarded and created again the next time it is used. |
| The engine behind pages only (a separate data folder, as with workspace isolation) | Those pages are opened again. |
| The engine behind the interface | Spark restarts and the saved tabs come back. |

Recovery cannot loop: after 3 recoveries of the same view in a minute, a page is left closed and an interface escalates to a restart. Spark restarts for this reason at most twice in 10 minutes; after that it closes. The history is kept in the `engine-restarts` file in the data directory.

Without workspace isolation, pages usually share the engine with the interface, so losing that engine restarts Spark.

Log entries have the kind `webview-process` and name the view, never the page address.

On Linux, WebKitGTK reports only the loss of a web process, which is handled as above (tab: error state that can be reloaded; interface: reloaded). Not yet tested on a Linux machine.
