# Spark 0.1.9

## New features

- Added buttons on the right side of download items to open the downloaded file, open its file location and copy the download link.
- Added the Microwave animated wallpaper option, showing food (bowl, pizza or popcorn) rotating on the turntable inside a warm-lit microwave with rising steam and door mesh controls.
- Expanded backups (format v8) to include full appearance settings, custom wallpaper presets, per-site privacy rules, recent browsing history (last 90 days, up to 5,000 entries), installed extensions (automatically reinstalling Chrome Web Store extensions on restore) and the encrypted password vault (enabled by default, always keeping entries encrypted with Argon2id + AES-256-GCM).

## Improvements

- Ad blocking filter lists that fail to update are now retried within minutes instead of a day later, and one unavailable list no longer holds back the others.
- When the toolbar is in the vertical sidebar, page function buttons (media, picture-in-picture, reader mode, zoom and bookmark) now sit in a separate row just below the search bar instead of inside it.
- Improved readability and contrast in Liquid Glass mode over bright and dark pages, and added real background blur behind the Downloads window following the window blur and opacity settings.
- Tab hover preview cards now follow the active theme and window style (Solid, Glass, Liquid Glass and Frosted, in both dark and light themes).

## Fixes

- Fixed fingerprinting protection not applying inside frames, which let a page read your graphics card, processor and memory details through them.
- On Windows, fixed turning a site's shields, tracker blocking or fingerprinting protection on or off not fully taking effect in a tab that was already open.
- Fixed changing a site's protections discarding what was in other tabs, such as text typed into a form, the next time you switched tabs.
- Fixed not being able to drag the window from empty areas of the vertical sidebar when the toolbar is placed inside it.
- Fixed the open Sync and GitHub configuration panels in Data & Backup letting the cards behind them bleed through in Glass and Liquid Glass modes.
