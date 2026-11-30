# Reorder quick actions

Hold the left mouse button on a quick action at the right of the top bar for half a second, then drag horizontally. The highlighted button follows the pointer and a vertical marker shows the insertion position. Release inside the strip to save the order automatically for future launches.

A quick click still opens the action. Press **Esc**, switch away from the window, or release outside the strip to cancel. Moving more than 6 pixels before the half-second hold cancels the gesture and prevents an accidental click.

The order is shared between horizontal and vertical tab layouts. The bookmarks action keeps its saved position while hidden in vertical layout. The compact **More** menu keeps its existing order. Window controls stay fixed.

The preference is saved locally on this device and is not included in backup exports. If storage is unavailable, the new order remains usable for the current session.

## Toolbar in the vertical sidebar

With vertical tabs, **Settings > Appearance & Layout > Address bar and buttons** (also in the quick settings) chooses **At the top** (default) or **In the sidebar**. In the sidebar the top bar goes away and the sidebar holds, from the top: the sidebar button, name, workspace icon (its name shows on hover), private window badge and window controls; back, forward and reload; the full-width address bar, whose hint is just **Search**, with the page buttons (media, floating video, store, reader, zoom, bookmark) on a second line; and the action buttons in a grid that wraps, which can be reordered across rows. Empty space in the first row drags the window. **Action bar position** is ignored and disabled meanwhile, and its saved value is kept.

- **Centered address bar**: the sidebar field only opens it (by click, or by **Enter** or typing while it has the keyboard focus), as do **Ctrl+L** / **Ctrl+E**, which do not need the sidebar on screen. It slides from the sidebar to the top center and back when it closes (no motion when reduced motion is requested; replacing it by the command bar or switching tabs closes it at once), starts with the current address selected and the recent sites, and lists the same suggestions as the address bar. Arrows choose, **Enter** opens in the current tab, and **Esc**, a click outside, the shortcut again or switching tabs close it. The page is dimmed behind it: it uses the native layer of the command bar (`titlebar/AddressLauncher.svelte`), and only one of the two is open.
- **Collapsed sidebar or Zen mode**: the page fills the window except for a 6 px strip at the left edge. Pointing at the strip or opening one of the toolbar panels by shortcut shows the sidebar. It hides about 0.3 s after the pointer leaves, unless a field in it is being typed in, one of its panels is open or something is being dragged. The sidebar button pins it again.
- **Engine limits**: the page is a native view drawn above the interface, so the sidebar that appears pushes the page instead of floating over it. Windows opens the snap layouts at the top right corner of the window, so hovering the maximize button in the sidebar does not open them (**Win+Z** still does).
- The WhatsApp, Discord and ChatGPT pop-ups open beside their button. The error, HTTPS-only and media notices take a row above the page.
- The choice is stored locally (`spark_toolbar_location`), followed by the other open windows and not included in backups. It is the same title bar component placed in the sidebar and stacked by `sidebar/sidebar-toolbar.css`, so there is only one address bar.

## Choosing which buttons show

Only **Settings**, **Downloads**, **Protection** and **Extensions** are in the top bar by default. Every other button (Tools, Bookmarks bar, Commands, History, Zen mode, QR code, [Download video](video-download.md) and, on Windows, WhatsApp) is off until you turn it on. Open **Settings** (the gear) and use **Toolbar buttons** in the quick settings: each button is a toggle with its icon. A button you turn off keeps its slot, so it returns to the same place when turned on again. The Settings button cannot be hidden, because it opens this menu. From left to right the default order is Extensions, Protection, Downloads and Settings; buttons you turn on appear to the left of them, and you can still drag them anywhere. The choice is saved locally on this device and is not part of backups.

## Icon appearance

All quick actions use decorative outline SVGs, sized at 16 × 16 pixels with a consistent 1.8-unit stroke. Tools uses a wrench, bookmarks a star, commands a lightning bolt, history a clock, downloads a downward arrow, privacy a shield, settings a gear, and focus four framing corners.

The icons inherit the button's CSS `color` through `stroke="currentColor"`. Change the button's `color` or the existing theme variables (`--text-secondary`, `--text-primary` for hover, and `--accent-primary` for active bookmarks) to recolor them. The green privacy status indicator remains separate. Icon colors do not have a settings picker.


## QR Code

The QR Code quick action opens a local panel for the active HTTP(S) page. It generates a PNG without a network service and lets you copy the image or save it through the native file dialog. If image copying fails, the panel reports the error and keeps the save action available. Internal pages and URLs beyond QR capacity show an explanation. The action participates in the saved, reorderable titlebar strip.