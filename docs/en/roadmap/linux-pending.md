# Pending on Linux

[Português](../../pt-BR/roadmap/linux-pending.md)

Noted on 2026-12-04, with 0.2.0 in development, on the `fix/linux` branch (commit `b17ee2c0`), on Fedora 45 with GNOME on Wayland.

## Defects

- [ ] **Ask where to save does not open the window.** With the option on (and staying on), a page download is saved directly. Later the window was seen opening, and closing it cancelled the download. Likely cause, to be confirmed: the setting is kept in the interface's own storage, which is separate for the installed app (`tauri://localhost`) and for the development app (`http://localhost:1420`), although both use the same data folder. On 2026-12-04 this machine's profile had it **off** for the installed app and **on** for the development one, so each app follows a different value. The defect below can also undo a change made just before closing.
- [x] **Settings changed just before closing are lost.** On Linux, what the interface saves in its storage (`localStorage`) in the last half second or so before Spark closes is not written to disk: WebKit writes it with a delay and its processes are stopped together with Spark. Seen in the `shutdown` scenario: it fails when the app is closed right after a change, passes with 1 s of waiting and fails with 0.3 s. Fixed on 2026-12-04: on closing, Spark hides its windows and waits 1 s before ending; `shutdown` passed three times in a row. Still to be seen by hand.
- [x] **History shows "New tab" as the title of visited pages.** On Linux the page title arrives after the page has finished loading, when the visit was already recorded. Fixed on 2026-12-04 in shared code (Windows too): a title that arrives later renames the latest visit of that address. Checked by the Rust tests and the `new-tab` scenario.
- [x] **The new tab's Audio equalizer never gets sound.** Spark read a PulseAudio structure with two fields in the wrong order, so it never found where the tab's sound was playing. Fixed on 2026-12-04; `audio-background` now gets past the sound and mute checks.
- [x] **The system wallpaper is not shown on KDE when the user never chose one.** Fixed on 2026-12-04: Spark now reads the default wallpaper of the KDE theme; `system-wallpaper` passes.
- [x] **Downloaded files get the wrong name.** `graphite-v0.1.0-linux-fedora44-x64.rpm` was saved as `download-<64 characters>-download-graphite-v0.1.0-linux-fedora44-x64.rpm`. Fixed on 2026-12-04 in shared code (Windows too): the file keeps the name the server sent, with a number when that name is taken. Checked by the Rust tests only; still to be seen in the app on Linux and Windows.
- [ ] **Workspace switcher cut off in split view:** it shows "Gami" instead of "Gaming", with a scroll bar. Not investigated.
- [ ] **Page rules are applied to frames as if they were the whole tab.** On Linux the navigation check of a tab also runs for every frame inside the page, and WebKitGTK does not say whether a navigation belongs to the page or to a frame. So: frames made from `data:` or `blob:` addresses are blocked (seen in `fingerprint-frames`); with HTTPS-only on, an `http` frame could make the **whole tab** go to the `https` address; and blocking rules meant for whole pages also apply to frames. Frames with `about:srcdoc` and `about:blank` were blocked too and are allowed since 2026-12-04. Fixing the rest needs a choice of approach: (a) let `data:` and `blob:` through this check and refuse them for the whole page in WebKit's `load-changed` signal, where only the page's own navigations arrive; or (b) find another way to tell frames apart. **Waiting for a decision.**
- [ ] **After muting and unmuting a tab, Spark stops seeing its sound.** WebKitGTK stops reporting that the page plays audio after its view is muted and unmuted, although the sound comes back. The tab's sound icon goes away and the new tab's **Audio equalizer** stops. Volume 0 and back to 100 does the same, because volume 0 mutes the view. Seen in `audio-background` on 2026-12-04. Fix options: (a) for volume 0, lower the volume through the page instead of muting the view (does not cover the mute button); (b) when WebKit says nothing plays, use the page's own report as a fallback, with a new field that leaves muted videos out (today `playing` counts them). **Waiting for a decision.**

## Next steps

- [ ] Decide how to fix **Page rules are applied to frames** and **After muting and unmuting a tab** (options above).
- [ ] Make `media-pip-continuity`, `media-pip-fps` and `media-pip-shadow` run on Windows only (the suite has no platform filter yet).
- [ ] Find out why `tab-docking` now stops at `leaving the edge restores full native width`.
- [ ] Change the `dark-mode-probe` test page so it does not need a video made from a canvas stream on Linux.
- [ ] Run the whole native suite again with all the fixes of 2026-12-04.
- [ ] Do the manual checks below.

## Not tested

### Manual

- [x] Download with **Ask where to save** on: the window opens, the app keeps responding, and closing the window cancels.
- [x] Middle click on a link opens a tab (checked by hand on 2026-12-04).
- [x] Full screen from a page button (a video on Reddit, checked by hand on 2026-12-04).
- [ ] Hover card and drag with vertical tabs.
- [ ] Dragging a tab to the edge to split the view, including with vertical tabs (`tab-docking` is unstable here).
- [ ] New tab: the background following the system wallpaper (on KDE, also with the theme's default wallpaper).
- [ ] New tab: **Audio equalizer** with music playing in another tab.
- [ ] History: page titles after a visit.
- [ ] Address bar: the suggestion list does not replay its animation while typing (`address-suggestions-motion`).
- [ ] X11 and desktops other than GNOME on Wayland.
- [ ] Automatic updates of the AppImage, **not yet compiled on Linux**: a real update between two beta releases, the restart into the new AppImage, an AppImage in a read-only folder, and the engine restart from an AppImage. See [updates](../features/updates.md#linux-the-appimage).
- [ ] Password vault, written on Windows and **not yet compiled on Linux**: copies marked `x-kde-passwordManagerHint` (Klipper skips them, pasting still works) and the vault locking when the screen locks (`loginctl` `LockedHint`, `org.freedesktop.ScreenSaver`) on GNOME and KDE Plasma. See [passwords and autofill](password-autofill-security.md).
- [ ] On Windows: the hover card (position and shadow), download names and history titles, since shared code changed.

### Native scenarios that failed

Full suite of 2026-12-04: 53 of 82 passed and 29 failed. It ran **before** the drag and download fixes; it needs to be run again.

**Not supported on Linux (expected failure):**

- [ ] `extensions`

**Cause seen or likely in the test script itself (to be confirmed):**

- [x] `profiles`: `pkill` read the pattern `--profile …` as one of its options. Fixed in the script; passes (2026-12-04).
- [x] `vault-totp`: the QR code part drives the file window with Windows tools. It now runs on Windows only, so on Linux the QR code from a picture stays untested; the rest passes (2026-12-04).
- [x] `shutdown`: the cause was in Spark, not in the script (see **Settings changed just before closing are lost** above). Passes after the fix.
- [x] `download-security`: after the forced restart the script reopened the app while the killed one still held the profile lock, and the new app quit. The harness now waits for the lock to be free; passed 3 times in a row (2026-12-04).

**The 24 scenarios that were not investigated:**

Investigated on 2026-12-04 (working tree on `b17ee2c0`, Fedora 45, KDE on Wayland, `fast` build). The harness now shows WebDriver's own error, no longer stops when a view reports an empty address, scrolls an element into view before clicking it, switches between views only when needed and waits for the app to really end before starting it again.

Pass now (20):

- [x] `capture-probe`, `tracking-clicks`, `autofill`, `app-lock`, `new-tab-widgets`, `caret-browsing`, `webview-runtime`, `minimum-font-probe`: fixes in the harness or in the script.
- [x] `scriptlet-injection`: the script expected the frame to be finished; on WebKitGTK it is still loading at that point.
- [x] `system-wallpaper`: fixed in Spark (KDE default wallpaper, see **Defects**).
- [x] `new-tab`: fixed in Spark (history titles, see **Defects**).
- [x] `quick-settings-blur`: the blur works; WebKit writes the radius as `28.799999px` and the script expected the text `28.8px`.
- [x] `privacy`: it checked **Back** after a site's protection changes. On Linux that change rebuilds the page's view, which starts without history; this is a known limit ([test record](../testing/privacy.md#a-protection-change-in-the-open-tab)), so the check now runs on Windows only, as in `site-protection-open-tab`.

Fail because of a defect in Spark:

- [ ] `fingerprint-frames`: frames with `data:` addresses are blocked (see **Page rules are applied to frames**).
- [ ] `audio-background`: the sound now reaches the visualizer; it stops after volume 0 and back to 100 (see **After muting and unmuting a tab**). The test page also had to answer partial requests: without them GStreamer stops a looping sound when it starts over.

Fail because of WebKitWebDriver or the test, with the feature working:

- [ ] `navigation-corrections`, `fullscreen-corrections`: a WebDriver click does not count as the user's, so WebKit refuses full screen, and WebKitWebDriver releases the left button instead of the middle one. Both were checked by hand and work.
- [ ] `split-tab-groups`: the focused pane changes because WebKitWebDriver gives the keyboard focus to the view it inspects.
- [ ] `address-suggestions-motion`: the list animates twice instead of once. Likely the same focus change; **check by hand** that the suggestion list does not replay its animation while typing.
- [ ] `tab-docking`: WebKit has no CSS scroll anchoring, so the script now checks the scroll position on Linux. After that change it stops earlier, at `leaving the edge restores full native width`, a step that had passed in the run before. Dragging with WebDriver depends on the real pointer of the session; **check by hand**.
- [ ] `dark-mode-probe`: the test page shows a video made from a canvas stream, which WebKitGTK cannot show, so the page is never ready.
- [ ] `media-pip-continuity`, `media-pip-fps`, `media-pip-shadow`: they test the floating player of Windows, which shows a stream of the video (`captureStream`). WebKitGTK has no `captureStream` on video elements, and on Linux Spark copies the frames into a canvas instead; that path is tested by `media-linux`. They should run on Windows only.

To run one: `npm run test:native:build:fast`, then `SPARK_NATIVE_DRIVER=/usr/bin/WebKitWebDriver npm run test:native -- --case <name>`. It needs `tauri-driver` 2.1.0 in `.cache/native-tools` ([guide](../contributing/native-tests.md)).

### Code checks

- [ ] `cargo clippy --all-targets -- -D warnings` fails on Linux (33 errors on 2026-12-04).
- [x] `cargo fmt --check` reports `src-tauri/src/lib.rs` (formatted on 2026-12-04).

## Environment, not Spark

On this machine (Fedora KDE with GNOME installed later) Nautilus is not installed, and file dialogs through the GNOME portal fail.
