# Tests: tabs, windows and session

[Português](../../pt-BR/testing/tabs-and-windows.md) · [Index, marks and environments](README.md)

Each scenario passed, but **what it covers has not been compared with the whole feature**, hence 🟡. Windows: W-native, 2026-12-01, 0.1.9. On Linux, run the same scenarios; their support there has not been checked.

| Feature | Windows | Linux | Scenarios | Commit (Windows) |
|---|---|---|---|---|
| Repeated creation, switching and disposal of tabs | 🟡 0.1.9 | ⬜ | `tab-churn` | `4e2394b` |
| Tab lists in split view | 🟡 0.1.9 | ⬜ | `split-tab-groups`, `downloads-popover` | Working tree on `a8a2305` |
| Docking a background tab onto its own split pane | ✅ 0.1.9 | ⬜ | `tab-docking`, `tab-drag-lifecycle.test.mjs` | Working tree on `51d15cc` |
| Split view persistence | 🟡 0.1.9 | ⬜ | `persistence-split` | `6ff76d5` |
| Shield persistence | 🟡 0.1.9 | ⬜ | `persistence-shield` | `4e2394b` |
| Protected shutdown | 🟡 0.1.9 | 🟡 0.2.0 | `shutdown` | `4e2394b`; Linux: `b17ee2c0` + working tree |
| Linux: settings changed just before closing are kept | ➖ | 🟡 0.2.0 | `shutdown`, `shutdown-skip.test.mjs` | Linux: `b17ee2c0` + working tree |
| Close review: lost page downloads by name, stale page downloads ignored, "Don't ask again" only when it applies | ⬜ | ⬜ | — | — |
| Session recovery | 🟡 0.1.9 | ⬜ | `recovery` | `4e2394b` |
| Multiple windows | 🟡 0.1.9 | ⬜ | `browser-windows` | `6ff76d5` |
| Window capture in OBS with the Automatic method (window class `SparkBrowserChrome`) | 🟡 0.2.2 | ➖ | `window-class.test.mjs`, manual test | Working tree on `25e6908` |
| Closed tabs | 🟡 0.1.9 | ⬜ | `closed-tabs` | `6ff76d5` |
| Ephemeral tab cleanup | 🟡 0.1.9 | ⬜ | `ephemeral-cleanup` | `6ff76d5` |
| Tab diagnostics | 🟡 0.1.9 | ⬜ | `tab-diagnostics` | `6ff76d5` |
| Workspaces: switcher and persistence | 🟡 0.1.9 | ⬜ | `workspace-switcher`, `persistence-workspaces` | `6ff76d5` |
| Identities in backup | 🟡 0.1.9 | ⬜ | `backup-identities` | `6ff76d5` |
| Backup v8: appearance, wallpaper presets, site privacy rules and recent history | ⬜ | ⬜ | — | — |
| Backup v8: extensions metadata and Chrome Web Store reinstall on restore | ⬜ | ⬜ | — | — |
| Backup v8: encrypted password vault (opt-in export, merge and replace) | ⬜ | ⬜ | — | — |
| Tab hover preview card following active theme and Liquid Glass style | ⬜ | ⬜ | — | — |
| Tab hover card does not picture again for 30 s a tab whose picture failed | 🟡 0.2.1 | ⬜ | Rust `tab_hover_card` tests | `4702cf5` + working tree |
| Linux: hover card next to its tab, and card and drag preview without closing Spark | ➖ | 🟡 0.2.0 | `tab-preview-surfaces.test.mjs` | Linux: working tree on `f63ddfa9` |
| Linux: reordering tabs by dragging | ➖ | ✅ 0.2.0 | Manual test | Linux: `b17ee2c0` + working tree |
| Linux: cancelling a tab drag with Escape | ➖ | ✅ 0.2.0 | Manual test | Linux: `b17ee2c0` + working tree |
| Automatic updates: Linux AppImage, and the Windows installer after the shared exit clean-up | 🟡 0.2.0 | ⬜ | Rust unit tests (`updates::`) | Working tree on `1b68dad` |
| Linux: a restart reopens the AppImage file and waits for the previous process | ➖ | ⬜ | — | — |
| Linux: Spark in software centers (AppStream metadata in the .deb, .rpm and AppImage) | ➖ | ⬜ | `linux-metainfo.test.mjs`; `appstreamcli validate` on Ubuntu 24.04 CI | — |
| Linux: Fedora package from Copr, updated by `dnf upgrade` | ➖ | 🟡 0.1.9 | `copr.test.mjs` | — |
| Linux: the `.deb` adds Spark's APT repository, updated by `apt upgrade` | ➖ | 🟡 0.2.0 | `apt-repo.test.mjs` | — |

- **Background tab docking on Windows** passed on 2026-12-02 for 0.1.9 in development, in the working tree on `51d15cc`, on Windows 11 build 26300 with WebView2 158.0.4370.45. The isolated `fast` build let the user drag a background tab onto its own pane and verified that the previous page stayed in the same group and the split ratio was preserved. The JavaScript regression also passed. Native Linux verification is pending.

- **Split tab lists on Windows** passed on 2026-12-02 for 0.1.9 in development, in the working tree on `a8a2305`, on Windows 11 build 26300 with WebView2 158.0.4370.45. The isolated `fast` build passed `split-tab-groups` at multiple widths and ratios. The `downloads-popover` regression reproduced the resize-observer error at 780 × 620 on the prior build and passed on the corrected build, with both panes visible after restore. Native Linux verification is pending.

- **Protected shutdown and settings kept on close (Linux):** 2026-12-04, 0.2.0 in development, working tree on `b17ee2c0`, Fedora 45, KDE on Wayland, WebKitGTK 2.54.3, `fast` native-test build. Before the fix, `shutdown` failed every time: a value saved in `localStorage` right before closing was gone after reopening; it passed with 1 s of waiting in the script and failed with 0.3 s. After the fix (windows hidden, 1 s wait, new `closing` phase that shows nothing) `shutdown` passed three times in a row with no wait in the script, and `shutdown-skip.test.mjs` passed. Not tested: closing by hand and seeing that a changed setting is kept, and how long closing feels. Windows only gets the `closing` phase (no wait) and was not tested after this change.
- **Tab hover card on Linux:** 2026-12-04, 0.2.0 in development, working tree on `f63ddfa9`, Fedora 45, GNOME on Wayland, WebKitGTK 2.54.3, manual test of a `debug` build by the user. The card was seen under its tab instead of in the middle of the screen; after the shadow fix the user reported that it worked. Closing tabs and the split drag preview were not reported item by item, and vertical tabs, X11 and other desktops were not tested. The card placement and shadow were not tested on Windows.
- **Failed hover pictures (Windows):** 2026-12-05, 0.2.1 in development, working tree on `4702cf5`, W-auto. Rust tests check that a tab whose picture failed is skipped for 30 s, that a tab being pictured is not asked twice and that a recent picture is kept for 1.5 s. Not observed: a real page that does not answer the capture, hovered twice in the app. Linux not tested; the rule is shared.

- **Split by dragging a tab on Linux:** 2026-12-04, 0.2.0 in development, working tree on `b609d823`, Fedora 45, GNOME on Wayland, manual test of a `debug` build by the user: after the preview moved inside the browser window, dragging a tab created the split. Reordering, cancelling with Escape and the hover card after this change were not reported.
- **Reordering tabs on Linux:** 2026-12-04, 0.2.0 in development, working tree on `b17ee2c0`, Fedora 45, GNOME on Wayland, manual test of a `debug` build by the user: tabs were reordered by dragging. Vertical tabs, cancelling with Escape and X11 were not reported.
- **Escape, hover card and closing tabs on Linux:** 2026-12-04, 0.2.0 in development, working tree on `b17ee2c0`, Fedora 45, GNOME on Wayland, manual test of a `debug` build by the user: Escape cancelled a tab drag, the hover card that lets the pointer through worked, and tabs were closed repeatedly without problems. The hover card row stays 🟡: vertical tabs and X11 are missing.

- **Automatic updates (AppImage):** 2026-12-05, 0.2.0 in development, working tree on `1b68dad`, Windows 11 build 26300. The Rust suite (which decides when an AppImage may update itself and checks that an AppImage update belongs to its release and has its signature), `updater_signatures` and the native `webview-runtime` and `shutdown` scenarios (the engine restart now starts `current_binary`) passed. **Not tested:** a real update on Windows after the exit clean-up was moved into a shared function, and everything on Linux, where this code has not been compiled. On Linux: publish two beta releases with an AppImage, run the older one from `~/Applications`, let it find, download and install the newer one with **Restart to update** and again at the next start, and check the version, the restored session and that no "unclean exit" is reported. Also try an AppImage in a read-only folder (it must fail with a message) and the engine restart from an AppImage.

- **Spark in software centers (Linux):** 2026-12-05, 0.2.0 in development, working tree on `0a22d27`. `src-tauri/resources/linux/org.spark.browser.metainfo.xml` is installed in `/usr/share/metainfo` by the three Linux packages; `linux-metainfo.test.mjs` passed on Windows (the id, desktop file, binary, version and both languages match the app). On the same day, on `cdf1839`, `appstreamcli validate --no-net` passed in the Ubuntu 24.04 job of [this CI run](https://github.com/BadTonho/SparkBrowser/actions/runs/47545380065); the Ubuntu 22.04 validator had rejected `vcs-browser` and `developer` on `3b11b94`. **Not tested:** how GNOME Software and Discover show it.

- **Fedora package from Copr (Linux):** 2026-12-05, 0.2.0 in development, `91da1f0`. `copr.test.mjs` passed on Windows (the workflow runs only for published stable releases, fills in every placeholder of the spec and keeps the token out of scripts; the spec replaces the `spark` package; the release publishes the rpm under the name the workflow downloads). **Not tested:** the workflow itself, the source package build and the Copr build (no `rpmbuild` here), and installing and upgrading on Fedora. To test: run **Actions → Fedora (Copr)** with `v0.1.9`, then on Fedora `sudo dnf copr enable tonho/SparkBrowser`, `sudo dnf install spark-browser`, open Spark, and after the next stable release check that `sudo dnf upgrade` brings it; also install the GitHub `.rpm` first and check that `spark-browser` replaces it.
- **Fedora package from Copr, install (Linux):** 2026-12-05, released package `spark-browser` 0.1.9-1.fc45 (release 0.1.9, `2462bd8`), Fedora 45 KDE Plasma on Wayland, by hand. `sudo dnf copr enable tonho/SparkBrowser` and `sudo dnf install spark-browser` worked, the signing key was imported, `spark-browser` replaced the previously installed `spark` 0.1.9 package, and Spark opened afterwards. **Missing:** receiving a newer stable release through `sudo dnf upgrade` and GNOME Software.
- **APT repository of the `.deb` (Linux):** 2026-12-05, 0.2.0 in development, local changes on `5df27a8`, simulated in `podman` containers (Debian stable, Ubuntu 24.04 and 22.04) on Fedora 45. The published 0.1.9 `.deb` was repackaged with the new scripts as 0.2.0 and 0.2.1, signed with a throwaway key and served over local HTTP. The package added the sources file, `apt upgrade` moved 0.2.0 to 0.2.1, a reinstall kept `Enabled: no`, removing deleted the file, and a missing or different key was refused. No other `spark` package showed up in those distributions. The same day, a `.deb` built by Tauri on Fedora with the real public key was installed and removed in a Debian stable container: the scripts and key matched the repository files, the sources file was added and then removed (Spark was not opened). **Missing:** the release workflow, downloading from the GitHub address, a desktop system with its software updater, and opening Spark after the update.

- **Window capture in OBS (Windows):** 2026-12-08, 0.2.2 in development, working tree on `25e6908`, Windows 11 build 26300, OBS 33.0.1. Before the change, *Window capture* of Spark with the **Automatic** method was black; switching by hand to **Modern (WGC)** showed the page (observed by the user). The fix gives every browser window the class `SparkBrowserChrome`, and OBS chooses WGC by itself for classes containing "Chrome" (OBS `window-capture.c`, `choose_method`). `window-class.test.mjs` and `cargo check` passed. With the fix, the user chose **Automatic** again in OBS and the page showed (observed). **Not tested:** a second window and a detached tab. Linux does not use window classes: ➖.
