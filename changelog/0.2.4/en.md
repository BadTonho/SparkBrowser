# Spark 0.2.4

## New features

- **Command Bar** (Ctrl + K) now lets you browse actions and settings, change simple preferences in place and jump to advanced settings. Try `light theme` or `disable shadows`.

- **Lumen updates without a new Spark:** the optional Lumen engine is now downloaded when you turn it on, and new versions arrive by themselves. Choose the Stable or Beta channel in *Settings → Local Diagnostics*. Lumen has no stable version yet, so choose Beta to try it.

## Improvements

- The horizontal tab you drag slides into place so you can see exactly where it will land. Pull it away from the bar to move it freely, or release it outside the window to open it in a new one.

- Opening the Command Bar, Settings or other pop-ups keeps the page brightness unchanged. Your blur setting still applies.

- **Window shadows** now applies to tab search, settings, history, downloads and other Spark pop-ups and menus. It keeps your previous floating video shadow preference.

- The optional Lumen engine now supports CSS Grid layout and SVG rendering on web pages.
- You can now type in pages opened with the optional Lumen engine, including accents and pasted text. Page timers and animations also run.
- Pages opened with the optional Lumen engine now run in separate processes. If a page crashes, the error stays in the Lumen view and your normal tabs keep working.

- **Choose the startup profile in Settings:** added an **Open at start-up** button on profile cards in *Settings → Profiles* so you can pick any profile (including **Default** or the profile currently in use) to open automatically when Spark starts, without needing to go through the profile picker.

## Fixes

- On Windows, turning off ad blocking for a site now covers embedded content from other domains, including advertising frames on YouTube.
- Turning off ad blocking on YouTube also pauses Auto skip ads. Open tabs on Windows now receive updated site exceptions immediately.
- After a restart, split view selects the pane that was selected before closing, instead of sometimes switching to the other side. Clicking or typing in a pane still selects it.
- The Command Bar and other pop-ups now fully hide the page at 100% opacity, including with Liquid glass. Window blur also works inside the Command Bar when dialog blur is off.

- Fixed local backups and backup sync failing repeatedly (`backup.invalid_selection`) when more than one browser window was open: backup snapshots now normalize active tab selection to a single tab (preferring the main window's active tab).
- Fixed a background panic in the error logger on Windows (`os error 232`) when writing diagnostic warnings to a closed `stderr` console pipe after a restart or terminal exit.
- Fixed the secondary **Lumen** web engine logging a spurious `NO_DOCUMENT_LOADED` warning every time a new Lumen tab opened by avoiding a pre-load resize on empty sessions.
- Fixed false-positive timeout warnings in tab hover preview capture and WebView2 media reporting when a tab stops being visible, closes, or navigates mid-operation.
