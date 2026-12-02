# Spark 0.1.9

## New features

- Added a three-position slider for download security, with a wide rounded track, position markers and color coding by level (green for Block, yellow for Ask and red for Allow).

- Added buttons on the right side of download items to open the downloaded file, open its file location and copy the download link.
- Added the Microwave animated wallpaper option, showing food (bowl, pizza or popcorn) rotating on the turntable inside a warm-lit microwave with rising steam and door mesh controls.
- Expanded backups (format v8) to include full appearance settings, custom wallpaper presets, per-site privacy rules, recent browsing history (last 90 days, up to 5,000 entries), installed extensions (automatically reinstalling Chrome Web Store extensions on restore) and the encrypted password vault (enabled by default, always keeping entries encrypted with Argon2id + AES-256-GCM).

## Improvements

- Downloads shows embedded program icons for completed `.exe` files and uncropped image previews, now including WebP. When Poppler or FFmpeg is installed, it also shows the first page of PDFs or the first frame of supported videos.

- Ad blocking filter lists that fail to update are now retried within minutes instead of a day later, and one unavailable list no longer holds back the others.
- When the toolbar is in the vertical sidebar, page function buttons (media, picture-in-picture, reader mode, zoom and bookmark) now sit in a separate row just below the search bar instead of inside it.
- Improved readability and contrast in Liquid Glass mode over bright and dark pages, and added real background blur behind the Downloads window following the window blur and opacity settings.
- Tab hover preview cards now follow the active theme and window style (Solid, Glass, Liquid Glass and Frosted, in both dark and light themes).
- Hidden the ChatGPT button from Quick Settings' toolbar buttons list while it is being prepared for a new location, and increased Quick Settings' max height so all options fit without scrolling.

## Fixes

- Fixed a false error notification when resizing the window with horizontal tabs, including split view.

- Fixed dragging a background tab onto its own split-view pane so it replaces the visible page and keeps that page in the tab group.

- Fixed fingerprinting protection not applying inside frames, which let a page read your graphics card, processor and memory details through them.
- On Windows, fixed turning a site's shields, tracker blocking or fingerprinting protection on or off not fully taking effect in a tab that was already open.
- Fixed changing a site's protections discarding what was in other tabs, such as text typed into a form, the next time you switched tabs.
- Fixed not being able to drag the window from empty areas of the vertical sidebar when the toolbar is placed inside it.
- Fixed the open Sync and GitHub configuration panels in Data & Backup letting the cards behind them bleed through in Glass and Liquid Glass modes.
- Fixed cancelling a download writing a false "file not found" warning to the error log, and on Windows, downloads interrupted by the web engine now record the reason (network, server, disk and so on) in the error log.
- On Windows, fixed downloads of programs and other dangerous file types (such as the Minecraft installer) started by a page getting stuck at 100% forever: Spark now asks whether to keep or discard the file, opening the downloads panel with the question.
- On Windows, a page download whose progress stops arriving is now kept in step with the real transfer, and a transfer that receives nothing for 30 seconds is written to the error log.
- Fixed YouTube Auto skip ads not running when site or global protections were disabled, and fixed skippable video ads, blurred ad end-cards and sequential ads ("2 of 2") not skipping by dispatching a trusted native click on Windows.
- Reduced false warnings in the error log: Windows taskbar jump list access-denied notices are now logged once per session, and closing or hibernating a tab while its hover preview is being captured no longer logs a warning.
- Fixed automatic local backups and cloud sync failing with `backup.invalid_preferences` when window surface opacity was stored as a percentage (`30`–`100`).
- Hardened the password vault and autofill across backend and UI: CSV export now respects "Require Windows Hello each time" and preserves 2FA (TOTP) secrets, vault backups preserve `require_hello` and validate headers/IDs strictly, decrypted secrets are zeroized on drop, autofill isolates ports/`www.` subdomains/invisible fields and authenticates host-to-page messages against clickjacking, and locking the vault clears recovery keys, autofill lists and TOTP state immediately.
