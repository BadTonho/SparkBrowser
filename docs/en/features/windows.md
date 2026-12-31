# Several browser windows

Open another window with **Ctrl+N** or from the **⋯ More** menu → **New window**. Each window has its own tab bar, address bar, selected tab, selected workspace and split view, so one can sit on each monitor. Cookies, logins, favorites, history, downloads, settings and workspaces are shared by every window.

Starting Spark again (from the shortcut, the taskbar or the executable) while it is already running does not start a second browser: the running one opens a new window and brings it to the front. Only one process can use the profile, so this is how a window on every monitor is opened from outside the browser.

This is different from a [private window](./private-window.md): it is a separate process that keeps nothing. Normal windows share one profile.

## Moving tabs between windows

Drag a horizontal tab along the bar to change its position. The preview snaps to the drop position and stays there through small pointer movements. Pull the tab away from the bar to move it freely, or bring it back to resume snapping. Press **Esc** to cancel.

Drag a tab out of its window and release it over **another Spark window's tab bar** (horizontal or vertical, including on another monitor) to move the tab into that window and focus it. If it was the only tab in the source window, the source window stays open with a new-tab page. Release it anywhere else outside the window to open it in a **new window** placed at the drop point (a window's only tab stays where it is when dropped outside every tab bar). Or right-click a tab and choose **Move to window N** or **Move to a new window**. The tab becomes the selected one in the destination; the window it left selects a neighbour (or a new-tab page when that was its last tab). The page reloads in its new window.

On **Wayland**, compositors do not expose global window positions, so dropping onto another window's tab bar falls back to opening a new window; use the tab's right-click menu (**Move to window N**) there.

## Closing

- Closing a window while others are open closes **only that window**. Its tabs are never deleted: they go to [recently closed tabs](./closed-tabs.md), where they can be reopened.
- Closing the **last window** closes the browser, with the usual [protected shutdown](./shutdown.md) review.
- To quit with **every window still open**, use **⋯ More** → **Quit Spark** or **Ctrl+Shift+Q**. It closes the whole browser, with the same review, and all windows come back on the next launch. The tabs of a window closed earlier are in recently closed tabs, not in the restored session. A private window has no *Quit Spark*: it is a browser of its own, closed with its close button.
- Much of Spark lives in the first window, so it never really goes away: closed while another window is open, it takes the place, size, tabs and selection of the newest other window, and that window disappears. The pages taken over reload.
- Closing the last tab of a window leaves a new-tab page, as in the first window.

## What comes back on the next launch

Spark saves every window with its tabs, the tab and workspace it had selected, and where it was on screen (size, position, maximized and monitor). On the next launch **all windows reopen**, also after a crash or a forced kill. This protects tabs that live in a window other than the first one.

- On Windows and Linux with X11, each window returns to its saved monitor. Spark keeps its previous position when possible. If you moved a maximized window and its normal position still points to another screen, Spark centers it on the saved monitor before maximizing it.
- If the monitor is disconnected or cannot be identified, Spark uses the saved position only if it is still visible. On **Wayland**, the compositor chooses the screen and position. Spark restores the tabs, size and maximized state.
- If a window cannot reopen, its tabs go to recently closed tabs and the browser reports the error. Nothing is dropped silently.

## Panels and menus

Popovers (tools, downloads, settings, history, privacy, permissions, zoom, media), the workspace picker and the bookmark menu open inside the window that asked for them. Fullscreen video fills only its own window.

## Tests

```
node tools/testing/native-smoke.mjs --case browser-windows
node tools/testing/native-smoke.mjs --case window-restore
cargo test --manifest-path src-tauri/Cargo.toml --test window_restore -- --ignored
```

The Rust test opens two temporary native windows on Windows with two extended displays. It checks that they maximize on separate screens even when their saved normal positions are identical.

`browser-windows` opens a second window, checks that tabs stay separate, moves a tab, prepares panels in both windows and closes the window. `window-restore` restarts the app, first by killing it and then with **Quit Spark**, and checks that both windows return with their tabs. `close-first-window` closes the first window while another is open and checks that only it closes.
