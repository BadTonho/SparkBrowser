# New-tab widgets

Open **Customize new tab** in the bottom-right corner to configure **Weather**, **Gmail**, **Spotify**, **Wallpaper**, **Clock**, **Calendar**, **Timer & alarm** and **PC usage**. By default it opens as a compact popover above the button; the small **Panel position** buttons pinned to the bottom of the menu (Corner or Center, each shown with a small diagram) switch it to a wide panel centered on the screen, without darkening the page behind it, with the categories as a grid of blocks (stored locally on the device, like the clock preferences), with SVG icons and a vertical category menu. The panel keeps a stable responsive size as you switch categories; longer settings scroll inside the panel. Selecting a category makes its card grow into the category page while its name flies to the panel title and the other cards shrink away; the page's parts and its list of groups then come in one after the other. The back button shrinks the page back into its card (`settings-morph.js` and `settings-morph.css`, with the View Transitions API). Where View Transitions are not available, the page slides in from the right, the menu comes back from the left, and the parts still come in one after the other. There is no motion when the operating system asks for reduced motion. The **Music widgets position** buttons next to them move only the Spotify and YouTube cards from the left column to a row centered along the bottom of the page (wrapping onto more rows on narrow windows). Weather, Gmail, Calendar and the clock card stay where they are. Preferences are local to the device, shared across workspaces and restored after restart. Weather sits in the upper-left corner and Gmail in the upper-right; narrow panes stack them above search. The settings dialog supports Tab, Escape and outside clicks, returning focus to its button when closed. Search drafts and recent sites remain intact while widgets update.

Spotify and YouTube share the **Music and video** entry of the customization menu, as a vertical list (Spotify, then YouTube). See [Spotify widget](spotify-widget.md) for setup, playback controls and platform requirements, and [YouTube widget](youtube-widget.md) for the now-playing card of your open YouTube tabs.

## Weather

Choose a city from the search results, including its region and country, or select **Use current location**. Windows obtains a one-time position after system consent; there is no IP-based location or continuous tracking. Automatic coordinates remain in memory. Denied or unavailable location leaves manual city selection available. Other platforms support manual selection.

The widget shows current temperature, conditions, feels-like temperature and three forecast days. Celsius is the default; Fahrenheit converts locally. Forecasts update every 15 minutes while a new-tab page is visible, with one shared in-memory cache. Failed updates retain the last forecast and show an error. **Refresh** retries without reloading the document. No weather requests run with the widget disabled.

Forecasts and city search use [Open-Meteo](https://open-meteo.com/). Coordinates are sent to the forecast provider; city names are sent to its geocoding service. The free endpoint is intended here for personal, non-commercial use; [commercial use requires the appropriate plan](https://open-meteo.com/en/pricing). Icons are packaged local SVGs. Attribution opens the provider's website in the current pane.

## Gmail integration

The widget supports two connection modes:

### 1. Direct Browser Session (Default & Recommended)
Spark configures WebViews with a standard desktop browser User-Agent, allowing seamless Google sign-in directly within browser tabs without third-party app warnings. When you are signed into Gmail (`mail.google.com`) in any normal tab, the widget automatically detects the session cookies and displays your unread count and latest messages via the inbox feed. No Google Cloud Console project or credentials are required. Clicking **Connect Gmail** navigates the current tab to `https://mail.google.com/` to sign in.

### 2. Desktop OAuth Setup (Optional / Automated Testing)
For automated native testing fixtures or developer OAuth usage:
1. Create a project in [Google Cloud Console](https://console.cloud.google.com/) and enable the Gmail API.
2. Configure the OAuth consent screen for personal testing and add your Google account as a test user. Add only `https://www.googleapis.com/auth/gmail.metadata`.
3. Create an OAuth client of type **Desktop app** and download its JSON configuration.
4. Place the downloaded file at `<application-config-directory>/oauth/google-desktop.credentials.json`. On Windows the normal application config directory is `%APPDATA%/org.spark.browser`; development and isolated test profiles can use different directories. Restart Spark after adding or changing this file.
5. Enable **Show Gmail** and select **Connect Gmail**. Authorization opens Microsoft Edge outside Spark, then returns through a temporary `127.0.0.1` callback. Finish consent and return to Spark. The connection can be cancelled from settings.

Never put the downloaded configuration, account tokens or exported user data in the repository. The app reads the standard Google `installed` configuration and uses fixed Google authorization/API endpoints. It does not ask for a Google password. Missing configuration or unavailable secure storage produces an explanatory state rather than a simulated connection.

The widget supports one account and shows the inbox's unread-message count and five newest messages, including sender, subject, date and unread indication. Only metadata is requested: bodies, attachments and remote images are not downloaded. **Open Gmail** navigates the originating pane to the account's inbox; Gmail may still require a separate website login. The widget cannot send, delete or mark messages read.

Refresh tokens use Windows Credential Manager, isolated by application/profile. Access tokens and inbox summaries stay in memory. Mail updates every 60 seconds while a new-tab page is visible; pages share requests and failures back off. Turning off the widget stops requests but preserves its connection. **Disconnect** immediately clears local account state, deletes its saved credential and attempts revocation. Expired or revoked access offers reconnection.

Google's testing mode can [expire refresh tokens after seven days](https://developers.google.com/identity/protocols/oauth2). `gmail.metadata` is a [restricted scope](https://developers.google.com/workspace/gmail/api/auth/scopes); public distribution requires a separate verification/readiness process. Other providers and public-release onboarding are outside this first version. Gmail connection currently requires Windows secure storage and Microsoft Edge.

## Wallpaper (Images and Videos)

Enable the optional [audio-reactive background](audio-background.md) in this category to show real frequency bars over the current background, with color and visual-intensity controls.

You can set a custom background image or looping video from your device through the **Customize new tab** panel (`⚙️`).
- **Choose image or video**: Opens the system file picker to select an image (`.png`, `.jpg`, `.jpeg`, `.webp`, `.gif`, `.bmp`, `.avif`) or video (`.mp4`, `.webm`, `.ogg`).
- **Video Playback**: Videos play automatically on loop, muted, and scaled to fill the viewport (`object-fit: cover`) behind the central search area and widgets. Files up to 1 GB are supported.
- **Image Scaling & Optimization**: High-resolution images are scaled and optimized locally via HTML Canvas to preserve smooth rendering performance and minimize memory usage.
- **Background dimming**: A slider adjusts the dark overlay in the preview and on the new tab (0% to 90%, default 40%).
- **Glassmorphism**: When a wallpaper is active, widgets and search cards gain subtle translucency and backdrop blur.
- **Cross-tab sync & Persistence**: The chosen media is stored locally in device storage (IndexedDB Blobs and local preferences) and updates across all open new tabs in real time without entering backups.
- **Remove**: Deleting the wallpaper immediately cleans up object URLs and restores the default solid background.
- **Framing**: The preview matches the proportions of the new tab and includes a rule-of-thirds grid. Scroll over it to zoom from 25% to 300%. At 100% the media fills the background. Drag to position the media or adjust its crop. Media smaller than the frame can be placed against the edges and in the corners. Hover over or focus the **?** icon for mouse and keyboard tips.
- **Saving the framing**: Adjustments appear on the new tab as you make them. Zoom preserves the chosen position, and both settings are saved automatically and synced across new tabs. Choosing another image or video resets the framing to the center at 100%.
- **Center snapping**: Hold Shift while dragging. A guide appears when the media snaps to the horizontal or vertical center. Release the mouse while holding Shift to save the snapped position.

## Arranging the page

**Arrange screen**, in the bar at the bottom of the customization panel, has **Move items** and **Restore default**. **Move items** closes the panel and starts the editing mode: each visible item gets a dashed handle, a toolbar offers **Restore default**, **Cancel** (also `Esc`) and **Done**, and the page itself is inert, so nothing opens or plays by accident.

- **Items**: the search (with its suggestions), the shortcut cards, the big clock (above the search and at the bottom each keep their own position), the clock card, Weather, Spotify, YouTube, Discord, Timer & alarm, PC usage, Gmail and Calendar. Only what is on screen can be moved; an item that is off keeps its position for when it returns.
- **Dragging** is free. Holding **Shift** snaps the item to the horizontal or vertical center of the window, or lines up its edges and center with those of the other items, with guide lines. Items may overlap.
- **Removing**: every item has an **X** on its top right corner (or press `Delete` on its focused handle). It turns the item off through its own switch in *Customize new tab* (for the shortcuts, *Off*; for the search bar, **Show the search bar** in *Shortcuts*, kept per device in `spark_search_enabled`), so it is saved where that switch always saves it. **Cancel** turns back on what was removed during that edit; **Done** keeps it off. Turn it on again from its settings.
- **Keyboard**: `Tab` picks an item and the arrow keys move it by 10 px (`Alt` + arrows by 1 px).
- **Storage**: `localStorage` (`spark_layout_positions`), per device and synchronized between open new tabs. Each item keeps its horizontal center and its top as fractions of the window, so it follows the window size and stays inside it. In windows up to 720 px wide the normal stacked layout is used, without erasing the saved positions, and moving is disabled.
- Items keep their place in the normal layout and are only shifted with the CSS `translate` property (`public/new-tab/arrange.js`), so moving one does not move the others. A failure there is logged and leaves the items in their default places.

## Clock

The customizable clock widget provides local, offline time presentation on the new tab page:
- **Enabled by Default**: Starts active and positioned centered in the lower area of the page below the recent shortcuts.
- **Styles**: **Digital** (default) or **Medallion (24 h)**, an analog dial with hour, minute and optional second hands and a light arc between the hour and minute hands. Its toothed outer ring carries four medallions (day, sunset, night, dawn) and makes one turn every 24 hours: the day medallion is at the top at 12:00, sunset at 18:00, night at 00:00 and dawn at 06:00. The medallion of the current period (the one closest to the top) is lit and the others are dimmed, and all of them stay upright. **Show digital time** adds or removes the written time below the dial. The artwork is original SVG drawn by `public/new-tab/clock-dial.js`; if it cannot be drawn, the digital time is shown and the error is logged.
- **Settings Screen**: A live preview, then the **Style**, **Text**, **Position** and **Show** blocks. Only the options that apply are listed (the font and format are hidden for a medallion without digital time). In the centered panel, when the window leaves room at the panel's right, the preview moves to a floating column there (`clock-preview-side.js`): it slides out from under the panel when the Clock page opens with the clock on, and back under it when the page is left or the clock is turned off. The panel itself stays where it is. In the corner panel, or when there is no room beside the panel, the preview stays above the options.
- **Position Options**: Selectable via the Clock settings category:
  - **Bottom (centered)** (default): Spacious display positioned below recent shortcuts.
  - **Above search**: Center dashboard style prominent time display above the search form.
  - **Widget card**: Rectangular card in the upper widgets grid alongside Weather and Gmail.
- **Font Selection**: Choose between **System default**, **Digital (Monospace)**, **Classic (Serif)**, **Modern rounded**, and **Elegance display**. All fonts render with tabular figures (`font-variant-numeric: tabular-nums`) to prevent digit jitter.
- **Format Options**: Toggle between 24-hour (`14:30`) and 12-hour (`2:30 PM`) format.
- **Seconds & Date**: Toggles to display live seconds and localized date formatting (e.g. `Thursday, November 5`).
- **Dynamic Greeting**: Optional greeting based on the local time of day (*Good morning*, *Good afternoon*, *Good evening*, or *Good night*).
- **Efficiency**: Updates align with the next whole minute when seconds are disabled, eliminating unnecessary timer overhead and conserving battery. Sychronizes in real time across open tabs through local storage events.

### Background by time of day

At the end of the Clock settings, **Background by time of day** (off by default, and independent of **Show clock**) changes the new tab background in four periods: **Dawn** (05:00), **Day** (08:00), **Sunset** (17:00) and **Night** (19:00). Every start time can be changed; the period that started last applies, including across midnight.

- Each period takes **Keep the current background**, one of the animated looks (defaults: Ripples, Ocean, Sunset and Galaxy), a preset saved in the [background editor](wallpaper-editor.md), or **My photo or video** (up to 1 GB).
- The schedule never changes the background chosen elsewhere; it only takes its place. Turning it off, a period without a file, a deleted preset or a file that cannot be shown bring the user's background back.
- Photos and videos use the shared dimming and are centered filling the window, without their own zoom or framing. The change is immediate, with no transition.
- Settings are in `localStorage` (`spark_background_schedule`). Files stay on this computer, in the same IndexedDB store as the background media (videos in OPFS), one per period, and are not part of backups.
- The page checks again at the next start time, at least once a minute (timers drift while the computer sleeps) and when the tab becomes visible. Code: `public/new-tab/background-schedule.js`.

## Calendar

The local, offline calendar widget provides a monthly view and per-day reminders directly on the new tab page:
- **Month navigation**: Switch between months with the previous/next buttons or jump back to the current date with **Today**.
- **Day reminders & Today summary**: The bottom of the card displays today's date and any reminders scheduled for today. Click any date on the calendar to open its reminder dialog and add, check off, or delete local reminders. Days with reminders show an accent dot indicator.
- **Customization**: Choose the **Position** (**Right** or **Left** column), **Week starts on** (**Sunday** or **Monday**), toggle ISO **Week numbers**, and toggle **Highlight weekends**.
- **Local persistence & sync**: Preferences and reminders are stored per device in `localStorage` and sync across open new tabs in real time, updating automatically at midnight.

## Timer, stopwatch and alarm

The offline **Timer & alarm** widget combines three tools in a tabbed card on the new tab page:
- **Timer**: Countdown with a live progress bar, quick presets (`1m`, `5m`, `10m`, `15m`, `25m`), custom hours/minutes/seconds inputs, Start/Pause and Reset. Keeps accurate time across tabs via timestamp persistence.
- **Stopwatch**: High-precision elapsed time (`MM:SS.cc`) with Start/Pause, **Lap** recording (split and total times), and Reset.
- **Alarm**: Add local alarms with time and optional label, toggle them on or off, or delete them. Armed alarms and finished timers show an in-card alert banner and play a gentle Web Audio chime when **Play alert sound** is enabled.
- **Customization**: Choose **Left** or **Right** column placement and toggle alert sound. State and preferences sync across open new tabs via `localStorage`.

## PC usage

The **PC usage** widget shows how busy the whole computer is. It is off by default; turn it on in **Customize new tab → PC usage** and choose the **Left** or **Right** column.
- **Processor** and **Video card** are bars with their percentage. Under the video card bar is its memory in use and in total. When the video card cannot be read, the bar shows "—" and says so.
- **Memory** is a ring with the share in use in the middle and the amount used and in total under it.
- **Disk** (read and write) and **Network** (download and upload) are small graphs of the last minute, with the current speed of each line. The disk graph also shows the free space of the system drive.

The page asks for a new reading every 2 seconds, every 5 seconds at the **Ultra performance** level, and only while the tab is visible and the widget is on. One question is answered before the next is sent. The graphs start over when the tab is shown again. Two tabs asking at once share one reading.

The numbers come from Spark through the authenticated widgets bridge (`system_usage_read`, which carries no data); nothing is sent anywhere. Code: `src-tauri/src/system_usage/` and `public/new-tab/system-usage.js`.
- **Windows**: performance counters (processor, video card engines and memory, disk and network), counters added by their English names so they work on Windows in any language; the video card name and total memory come from DXGI.
- **Linux**: `/proc/stat`, `/proc/meminfo`, `/proc/diskstats`, `/proc/net/dev` and the free space of `/`. AMD video cards are read from `/sys/class/drm`, NVIDIA cards through `nvidia-smi` (with a 1 second limit, tried again after 60 seconds when it is missing). Other video cards show as unavailable.
- A part that cannot be read is written once to the error log as a Warning, not on every reading.

## Data and validation

An idempotent SQLite migration stores only widget preferences and the manually selected city. Backups exclude these settings, OAuth configuration, coordinates, credentials and mail. The local document keeps `connect-src 'none'`: Rust performs remote requests and sends safe display data through the existing authenticated document bridge. Old responses cannot restore disabled widgets or disconnected mail. Opening settings cancels tab-drag previews without hiding or reloading pages.

Run `npm run validate` and the isolated `new-tab`, `keyboard`, `split-tab-groups`, `workspace-switcher` and `backup` scenarios. Widget tests use generated loopback weather/Gmail/OAuth fixtures with artificial accounts, never real authorization or the user's credential vault. Real Windows location consent and authorization with an owner-provided Google test account remain manual checks. See [native tests](../contributing/native-tests.md).
