# Spark 0.2.3

## Improvements

- The **Discord widget** no longer keeps a whole Discord client (a few hundred megabytes) loaded all the time: the hidden Discord page is loaded only while a card is on screen (the vertical-tabs sidebar, or a visible new tab), and closed after 2 minutes out of sight. When a card comes back, it fills in again within a few seconds. A Discord panel you opened yourself stays connected, as before.
- The **zoom, history, media, privacy and site permission popovers**, the **error card**, the **autofill** list and the **tab drag preview** now give their memory back after staying closed for a minute (two for autofill), instead of keeping it until Spark is closed. The next open creates them again.
- The **workspace switcher** and the **bookmark menu** are no longer loaded at start-up for everyone: they load the first time you open them, and are released after a minute closed.
- A **custom (animated) new tab background** releases its graphics memory as soon as you switch to another background, and the hidden canvas that draws the preset pictures is released 10 seconds after the last picture.
- The **Wallpaper Engine** grid in the new tab settings no longer keeps its pictures (often animated) loaded after you choose another source or close the panel.

## Fixes

- Fixed turning the **Discord widget** off leaving the hidden Discord page loaded, using a few hundred megabytes of memory, until Spark was restarted. It is now closed right away.
- Fixed Spark sometimes **freezing** while a new tab was open with the **Spotify widget** turned on: the widget's background check waited for the window while holding what the new tab page needed to answer it.
- Fixed Spark opening again by itself after being ended from **Task Manager** on Windows: it took the stopped web engine for a crash and restarted. It now closes; a real crash of the engine still restarts it.
