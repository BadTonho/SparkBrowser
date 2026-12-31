# Spark 0.2.5-beta.3

## Improvements

- Spark checks memory less often across windows and refreshes only the site icons that changed.
- Saving a session skips unchanged window records. Browsing long history lists is faster.

## Fixes

- Maximized windows reopen on their saved monitors even if you moved them while maximized.
- On Windows, **Open file location** selects the downloaded file in File Explorer.
- Clearing downloads respects the selected time range and keeps resumable transfers.
- Automatic backup sync waits for the startup check and preserves edits made during uploads. Failed local backups wait 15 minutes before retrying.
- Restoring notes updates open editors. When you quit, Spark waits for notes from every window to finish saving.
- Typing in the address bar clears the previous selection immediately.
- If an optional service fails at startup, other services can still load.
