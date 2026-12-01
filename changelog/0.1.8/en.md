# Spark 0.1.8

## New features

- A **Discord** widget on Windows for the new tab page and the vertical-tabs sidebar: your call (people with their pictures and who is speaking, mute, deafen, leave), the shared screen you are watching at the top of the card, and your unread messages with counters. Turn it on in **Customize new tab > Discord**; Spark then keeps your Discord connected in the background. It never reads message text. It is not an official Discord feature, so a Discord update can break it.
- **Discord** and **ChatGPT** panels on Windows, like the WhatsApp one: turn their buttons on in the menu of the **Settings** button and use each as a pop-up or a side panel. The login is kept, and a hidden panel stays connected.
- Six new looks in the custom background editor: **Ocean**, **Sunset**, **Black hole**, **Blizzard**, **Rain** and **Ripples**. Each look now keeps its own colors and gradient.
- Right-clicking the Spark icon on the Windows taskbar now offers **New window** and **New private window**, plus your **Most visited** sites and **Recently closed** tabs. With Spark closed, **New private window** opens only the private window. The sites are hidden with an app lock or with history set to Never, and can be turned off in **Settings > Privacy and security**. On Linux (deb and rpm), the icon offers the two window actions.
- **Night light**: darken the Spark window, including websites and videos. Choose the tone (black only darkens) and the intensity, schedule it daily, by weekday or in time ranges with a gradual transition, and turn it on or off at any moment, in **Settings > Appearance & Layout**.
- Native **Windows 11 Snap Layouts** support when hovering over the window maximize button.
- New **Calendar** widget for the New Tab page with monthly navigation, quick jump to **Today**, a live summary of today's date and reminders, click-any-date modal to manage local reminders with completion checkboxes, optional ISO week numbers, weekend highlighting, configurable week start (Sunday/Monday), and left/right column placement.
- New **Timer & alarm** widget for the New Tab page combining a countdown **Timer** (presets, custom duration, progress bar), **Stopwatch** (centisecond precision and lap recording), and local **Alarms** (time, label, toggle, optional Web Audio alert chime), with cross-tab persistence and left/right placement.
- A new **Medallion** clock style: an analog dial inspired by fantasy game meditation clocks. Its outer ring, with the day, sunset, night and dawn medallions, makes one turn every 24 hours, so the current period is always at the top. Turn it on in **Customize new tab > Clock > Style**.
- Choose what the cards below the new tab search show, in **Customize new tab > Shortcuts**: your **History** (as before), your **Favorites** (up to ten), or **Off** to hide them.
- **Arrange the new tab page**: in **Customize new tab > Arrange screen > Move items**, drag the search, the shortcuts, the clock and the widgets anywhere. Hold **Shift** to snap to the center of the screen or line up with other items. **Restore default** brings the original layout back.
- **Background by time of day**: in **Customize new tab > Clock**, the new tab background can change at dawn, day, sunset and night. For each one choose an animated background, a preset of yours or your own photo or video, and set when it starts. Your usual background comes back when you turn it off.
- With vertical tabs, you can move the **address bar, back, forward, reload and the action buttons into the sidebar**, in **Settings > Appearance & Layout** or the quick settings. The top bar goes away and the page gets the full height. With the sidebar collapsed or in Zen mode, point at the left edge to show it. Clicking the search, or pressing **Ctrl+L**, opens a large search bar that slides to the top center of the screen, with the usual suggestions.

## Improvements

- With **Liquid glass**, the buttons of **Customize new tab** are much easier to see over any wallpaper: their own darker (or lighter) surface, stronger edges and icons, and a filled chosen option.
- The **Clock** options are easier to use: a live preview, large style cards, options grouped in blocks that show only what applies to the chosen style, and a selected choice that is clearly visible over any wallpaper.
- **Quick settings** no longer has a title, leaving more room for its options.
- Links in the WhatsApp panel that would open a new window, which did nothing before, now open in a new tab (the same in the Discord and ChatGPT panels).
- The **Galaxy** background looks much more like a real galaxy: broken arms, star clusters, softer dust lanes, a core that glows instead of a flat white shape, a blue palette of its own and a tilted view by default.
- The centered **Customize New Tab** panel no longer darkens the page behind it, so you can see your changes as you make them.
- Removed the redundant bright top glow strip along the top bar in restored (windowed) mode with Liquid glass.
- Increased the New Tab background image and video file size limit from 20 MB / 50 MB to **1 GB**.
- Improved text readability in **Liquid glass** mode (both Dark and Light themes) with stronger primary, secondary, and muted text colors and subtle contrast shadows across settings, panels, and browser bars.

## Fixes

- Fixed toolbar button icons losing their rectangular parts in **Quick settings** (the **Download video** icon appeared incomplete).
- Fixed a possible freeze of all panels if the browser was too busy to close an idle one.
- An internal error in one feature no longer closes the whole browser: the failed action is cancelled and logged, and Spark keeps running.
- An interface that freezes is now detected: Spark reloads it after about 45 seconds, and restarts only if that does not bring it back.
- A failure in the web engine no longer leaves Spark unusable: a crashed tab, panel or window interface is recovered on its own, and Spark restarts, bringing back your tabs, only when the engine behind the interface is gone. Every such failure is written to the error log.
- Fixed the main window not returning to its saved position and size when Spark reopens.
- Fixed the page not getting the keyboard focus back after the workspace switcher closes.
- Fixed the new window opening behind other programs when Spark is started again while already running.
- Fixed the window title keeping the old profile name after the profile is renamed.
- Fixed additional browser windows staying on screen after being closed, which also prevented opening a new window afterwards.
- Fixed sign-in buttons that open a separate window. The provider can now return the result to the site that opened it.

- Fixed a possible freeze when opening the floating video player while the tab is reporting playback changes.
- Fixed `Command plugin:dialog|message not allowed by ACL` errors when showing alert or confirmation dialogs (`window.alert` / `window.confirm`) in the UI, and reduced media polling frequency on tabs without active audio or video.
- Fixed YouTube still detecting adblocking after disabling shields (globally or per-site in the **Protection** popover): content shield scripts, cosmetic hiding, and auto-skip ads now respect per-site shield switches and no longer install `JSON.parse`/`Response.prototype.json`/`fetch`/`XMLHttpRequest` wrappers when adblocking is off.
- Fixed large New Tab background videos looping prematurely after a few seconds by storing videos in the Origin Private File System (OPFS) instead of streaming large blobs directly from IndexedDB, and pausing/unloading the hidden settings video preview while the customization panel is closed.
- Fixed the **"Saving your changes…"** delay when closing the browser even when nothing was edited: startup database hydration and blank New Tabs no longer mark backup data as modified, local automatic backups and cloud sync now save continuously in the background while browsing, and closing no longer waits on backup snapshots or network uploads.
- Fixed a false-positive **"Spark did not close normally"** critical error after installing an update (both automatic background updates on startup and manual **Install and restart** updates) by removing the running-session marker before the updater exits the browser.
- Fixed **F7** (caret browsing) doing nothing on Windows after a WebView2 update. Spark now moves the text caret itself: **F7** turns it on and off right away, with no confirmation prompt, including inside embedded frames.
