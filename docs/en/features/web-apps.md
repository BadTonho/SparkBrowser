# Web app panels: WhatsApp, Discord and ChatGPT

[Português](../../pt-BR/features/web-apps.md)

The titlebar can show a monochrome button for **WhatsApp**, **Discord** and **ChatGPT**, available on Windows. Each one opens the app's website (WhatsApp Web, Discord on the web and ChatGPT) inside the browser window. The buttons are off by default: turn them on in the menu of the **Settings** button. Choose how each one is displayed in **Settings → Appearance & Layout** (**WhatsApp display**, **Discord display** and **ChatGPT display**); the choices are saved across restarts.

## Behavior

* **Compact popover** is the default. It opens below the toolbar along the right edge with rounded corners, at up to 780 × 700 CSS pixels, shrinking cleanly to fit smaller browser windows without overlapping the titlebar.
* **Side panel** opens below the titlebar along the right edge, aligned flush with the content area. The page area, including split panes, resizes to make room and returns to its prior size when the panel closes. Drag the divider on the panel's left edge (or use the Left/Right/Home keys when focused) to resize it; the chosen width is shared by the three apps and remembered across restarts.
* Click a button to show or hide its app. The three share one place, so opening one hides the one on screen.
* Sign in once. The login is kept in the browser's default profile and survives restarts.
* Hiding a panel keeps its connection and notifications active. An app starts only when you open it for the first time after Spark starts.
* A link that would open a new window opens in a new browser tab. From the popover, the panel then hides to show the page; the side panel stays beside it.
* The panels are not listed in tabs, history or saved sessions, and they cannot run browser commands.

## Security

Each panel is a website in a child WebView with no access to browser commands. A site never gets a window of its own. A link becomes a tab only if it is an `http` or `https` address without credentials and comes from the app on screen, so a hidden app cannot open tabs.

## Limits

* Clicking elsewhere in the browser does not hide a panel; use its button.
* Available on Windows only. The buttons and their settings are hidden on other systems.
* The panel opens in the main browser window.
* Microphone, camera and notification requests from a panel are handled by the web engine, not by Spark's [site permissions](./site-permissions.md) dialog.
* Screen sharing, calls and file downloads in Discord depend on the web engine and are not guaranteed.
* A sign-in method that needs a pop-up window does not work, because the address opens in a tab instead. Use e-mail, a QR code or a method that stays on the same page.
* WhatsApp Web requires a phone with WhatsApp linked to the account.

## Implementation

`window/web_apps.rs` manages the child WebViews and their position, `commands/web_apps.rs` exposes `toggle_web_app`, and `src/lib/services/web-apps.ts` lists the apps the interface shows. Memory use grows with each app opened, since hidden apps stay loaded.
