# Spark 0.2.4

## Improvements

- **Choose the startup profile in Settings:** added an **Open at start-up** button on profile cards in *Settings → Profiles* so you can pick any profile (including **Default** or the profile currently in use) to open automatically when Spark starts, without needing to go through the profile picker.

## Fixes

- Fixed local backups and backup sync failing repeatedly (`backup.invalid_selection`) when more than one browser window was open: backup snapshots now normalize active tab selection to a single tab (preferring the main window's active tab).
- Fixed a background panic in the error logger on Windows (`os error 232`) when writing diagnostic warnings to a closed `stderr` console pipe after a restart or terminal exit.
- Fixed the secondary **Lumen** web engine logging a spurious `NO_DOCUMENT_LOADED` warning every time a new Lumen tab opened by avoiding a pre-load resize on empty sessions.
- Fixed false-positive timeout warnings in tab hover preview capture and WebView2 media reporting when a tab stops being visible, closes, or navigates mid-operation.
