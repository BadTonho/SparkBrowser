# Command Bar appearance

[Português](../../pt-BR/features/command-bar.md)

The Command Bar (**Ctrl + K** by default) opens above the page. Its transparent backdrop keeps the configured blur without darkening or lightening the page. The same applies to the centered address bar and the Settings pop-up. What it searches and runs is described in [Notes and sessions in the Command Bar](./command-search.md).

## Actions and settings

Open **All actions** to browse tabs and windows, navigation and media, workspaces or tools. **Settings** lists the same categories and searchable entries as the browser settings, including custom keyboard shortcuts. Use the arrow keys to select a row and Enter to run it. Esc goes back one level and restores the previous search. At the top level it closes the bar.

- Type `shadows` to see the current setting and choose a value, or type `disable shadows` and press Enter. Try `light theme`, `blur 15` or `vertical tabs`. The bar shows the confirmed value and stays open for the next change.
- Numeric editors accept whole numbers in the range shown. Page zoom, for example `zoom 125%`, requires an active HTTP or HTTPS page in the desktop app. Availability depends on the platform and window.
- A setting with an arrow opens its section in the configured pop-up or tab. Manage passwords, backups and history deletion there. Closing a tab or quitting from the command list requires confirmation.
- Matching runs locally. The bar recognizes names and aliases in English and Portuguese. It only applies a value after a click or Enter.

## How it looks

The [window appearance controls](./window-appearance.md) set the background of the bar. Choose 100% opacity to hide page text completely. For a translucent panel with a sharp page around it, lower the opacity, raise **Window Blur** and set **Dialog Backdrop Blur** to zero.

- It uses the same surface, border and shadow as the other browser panels, so it follows the theme (dark or light), the window background style (Matte, Glass, Ice) and the color palette.
- It is clean: a single input row, a list with one quiet tint on the selected row (no outline, glow or sliding), small neutral badges and a one-line footer with the keys.
- The text field fits its placeholder ("Search, go to an address or run a command").

## How it works

- Inside the app the bar is drawn by a native layer above the page. The real bar stays in the browser window, off screen, and keeps all the logic; the layer shows a copy of it and forwards what you type, the arrow keys, **Enter** and clicks to it.
- **Esc**, **Ctrl + K**, a click outside the bar or a switch to another window close it. When it closes the keyboard goes back to the browser window.
- The layer is prepared a few seconds after the browser starts and kept for three minutes after each use, so opening it with the shortcut is quick.
- Outside the app (the interface previewed in a plain browser) there is no native layer, so the bar is drawn in the page as before.
