# Spark 0.2.5

## Improvements

- Reduced repeated memory checks and background work across windows. Spark now refreshes only the site icons that changed.
- Reduced database writes when saving unchanged windows and improved history pagination for large profiles.
- **Safer payment card autofill:** payment cards are now suggested, filled, and offered to save only on encrypted `https://` pages (or local development addresses), protecting card numbers from unencrypted connections.
- **Stronger Windows Hello and vault protection:** turning off or re-enrolling Windows Hello for the vault now requires confirmation when "ask every time" is active, and adding Windows Hello to the app lock verifies the current credential before replacing the system key.
- **Cross-platform encrypted backups:** backup encryption now normalizes passwords in Unicode NFC so passwords with accented characters unlock reliably across operating systems, wipes derived keys and saved contact records from memory when dropped, and enforces stronger minimum key derivation parameters.
- **Faster startup and leaner SQLite storage:** ad-block filter loading now starts in parallel with profile cleanup, site favicon writes use an index, SQLite WAL file size is bounded, and the PiP player script is cached once instead of rebuilt for every tab.
- **New tab search suggestions stay inside the screen:** when the search bar is placed near the bottom of the new tab page, the suggestion list flips upward and scrolls within the visible viewport.
- **Links open next to the current tab:** opening links in a new tab (middle-click, Ctrl+click, `target="_blank"`, or context menu) now inserts them right after the current tab in Chrome-style order (`current → link 1 → link 2`), resetting when you switch tabs. Opening a blank new tab (`Ctrl+T` / `+`) still appends at the end.
- **Floating video (Picture-in-Picture) ergonomics & native engine option:** the floating video window now opens in the bottom-right corner of the browser window (and monitor) where the video is playing and can be dragged from anywhere on the video surface, not only the top header. **Settings → Appearance & Layout → Floating video player** also lets you optionally switch from Spark's default player to the browser engine's native Picture-in-Picture for maximum sharpness.
- **Drag tabs between windows:** dragging a tab out of a window and dropping it over another Spark window's tab bar (horizontal or vertical, including across monitors with different DPI scales) now moves the tab directly into that window and focuses it, leaving a new-tab page behind if it was the source window's last tab.
- **Smoother multi-window tab updates:** tab snapshots across multiple open windows now build in a single pass instead of duplicating tab state per window, and diagnostics metrics precompute percentiles once per refresh.
- **Updated Settings → What's New with automatic freshness checks:** the **What's New** section now uses a declarative registry of live controls, includes the new controls from `0.2.4` and `0.2.5` (Floating video player, Command Bar, Window shadows and Startup profile), and is checked automatically by tests so new releases never go out of date.

## Fixes

- Fixed windows reopening on the same monitor after you moved a maximized window to another screen and quit Spark.
- Clearing downloads now removes finished entries and their history together, respects the chosen age and keeps resumable transfers.
- Automatic sync waits for the startup check, keeps edits made during an upload and stops when a conflict needs review. Failed local backups wait 15 minutes before retrying.
- Restored notes refresh in open editors. Closing Spark waits for notes from every window and isolates timed-out save attempts.
- Typing in the address bar clears the previous selection immediately. An optional service failing at startup no longer prevents unrelated services from loading.
- Fixed intermittent low framerate and soft resolution in the floating video (Picture-in-Picture) window by keeping the source tab at normal memory priority, avoiding `visibility: hidden` throttling, recapturing and updating window aspect ratio on video `resize` events, and refreshing DPI scaling when moving across monitors.
- Fixed Auto skip ads becoming disabled and unclickable on YouTube when ad blocking or site protections were turned off for it. It now works independently, so ads can be allowed (avoiding YouTube's ad blocker warning) and still skipped.
- Fixed split-view docking and divider resizing in secondary browser windows when they use a different layout from the main window, and skipped pane slide animations during fullscreen transitions.
- Fixed the titlebar overflow menu (`...`) hiding the content WebViews (including Split View panes) when opened on narrow windows by rendering it in a native popover above the page.
- Fixed the horizontal workspace switcher showing a scrollbar on narrow windows: it now switches to icons-only when full labels do not fit, and collapses to a single active-workspace icon button with a native dropdown menu below it when all icons do not fit.
- Fixed downloads from GitHub Releases and other redirected/signed URLs (such as S3/Azure UUID links) being saved with a random extensionless UUID on Windows instead of the real filename from `Content-Disposition` / engine suggestion.
- Fixed "Open file location" in the Downloads panel opening the Documents folder instead of selecting the downloaded file on Windows (handles `\\?\` verbatim paths, spaces and commas via `SHOpenFolderAndSelectItems` and properly quoted Explorer `/select`).

- Fixed login popups and floating Picture-in-Picture windows failing or losing profile isolation when opened from isolated workspaces or account containers.
- Fixed links inside site popups doing nothing instead of opening as a tab in the parent window, and added a notification event when a popup is blocked.
- Fixed fullscreen conflicts on Windows and allowed videos in an unfocused split-view pane to enter fullscreen normally.
- Fixed deadlock and premature download-shutdown edge cases during browser shutdown and backup import, and isolated native window/GTK callbacks against unexpected panics.
- Fixed cleared downloads reappearing after a restart by removing finished entries from the resumable download queue as well, and pruned failed download jobs at startup.
- Fixed a continuous CPU and IPC loop in the History panel when more than 200 unique sites were loaded.
- Fixed an error when reverting the forced dark pages switch on failure, a listener leak when toggling the titlebar layout, and accidental middle-click tab closure on mouse release.
- Fixed native Back/Forward history navigation on Linux using WebKitGTK directly instead of injected page scripts, and blocked local-network redirects in RSS feeds and oversized payloads in Google Drive backup sync.
- Fixed silent error drops in self-update downloads and several interface bridges so failures are always recorded in the error log.
