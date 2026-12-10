# Spark 0.2.3

## Improvements

- The **Discord widget** no longer keeps a whole Discord client (a few hundred megabytes) loaded all the time: the hidden Discord page is loaded only while a card is on screen (the vertical-tabs sidebar, or a visible new tab), and closed after 2 minutes out of sight. When a card comes back, it fills in again within a few seconds. A Discord panel you opened yourself stays connected, as before.
- The **zoom, history, media, privacy and site permission popovers**, the **error card**, the **autofill** list and the **tab drag preview** now give their memory back after staying closed for a minute (two for autofill), instead of keeping it until Spark is closed. The next open creates them again.
- The **workspace switcher** and the **bookmark menu** are no longer loaded at start-up for everyone: they load the first time you open them, and are released after a minute closed.
- A **custom (animated) new tab background** releases its graphics memory as soon as you switch to another background, and the hidden canvas that draws the preset pictures is released 10 seconds after the last picture.
- The **Wallpaper Engine** grid in the new tab settings no longer keeps its pictures (often animated) loaded after you choose another source or close the panel.
- **Faster start-up and lower memory use for the ad blocker:** the compiled filter engine is now cached on disk and reloaded directly when the filter lists have not changed. On Linux, WebKit content rules are reused from the filter store instead of recompiling on every launch, and the raw filter-list text is no longer kept permanently in memory.
- **Lower idle CPU and smoother interface:** native panels and popovers now track their anchor through resize, scroll and layout observers instead of polling every animation frame; the tab list precomputes split, group and selection lookups and respects Reduced Motion and Performance mode; the command bar, privacy/media/zoom popovers, QR code dialog and shutdown dialog now load lazily on first use; and background YouTube auto-skip checks pause when disabled.
- **Faster browsing history and request filtering:** added a database index for history URL lookups, cached hot SQLite statements, throttled per-visit expiration pruning, moved read-only settings/backup/vault queries to the read pool, reduced per-request allocations and URL re-parsing in the Windows request filter, capped per-host blocked counters, and reduced the maximum executable size read for download icon previews to 32 MB.
- **Lower RAM usage across background tabs, web apps, panels and the new tab page:** hidden tabs and hidden web app panels (WhatsApp, Discord, ChatGPT) now automatically switch to WebView2's low-memory target level on Windows (without reloading or breaking notifications); toolbar hover pre-warming now waits 220 ms and cancels on pointer leave instead of spawning unused panel WebViews when sweeping the cursor (and no longer pre-creates the command bar at start-up); idle new-tab canvases (audio background, performance-mode still frame, festive effects) and hidden custom wallpaper preset previews release their memory when not shown; solid browser bars no longer apply an unnecessary `backdrop-filter` blur; site icon and history drawer caches are bounded/cleared on close; and on Linux, the tab drag preview WebView closes after 60 s idle and hover-card thumbnails use JPEG instead of lossless PNG.

## Fixes

- Fixed a potential lock-order deadlock when moving tabs between workspaces and moved Google Drive account persistence off the WebView UI thread onto the database worker.
- Fixed several errors in the interface and native backend that could be discarded or logged only to the browser console instead of reaching the error log.

- Fixed turning the **Discord widget** off leaving the hidden Discord page loaded, using a few hundred megabytes of memory, until Spark was restarted. It is now closed right away.
- Fixed Spark sometimes **freezing** while a new tab was open with the **Spotify widget** turned on: the widget's background check waited for the window while holding what the new tab page needed to answer it.
- Fixed Spark opening again by itself after being ended from **Task Manager** on Windows: it took the stopped web engine for a crash and restarted. It now closes; a real crash of the engine still restarts it.
