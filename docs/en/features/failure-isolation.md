# Failure isolation

A problem in one part of Spark should stay in that part. Serious failures can still close the application; the goal is that an ordinary one does not, and that every one is in the [error log](./error-log.md).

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
