# Tests: browsing and pages

[Português](../../pt-BR/testing/browsing.md) · [Index, marks and environments](README.md)

Each scenario passed, but **what it covers has not been compared with the whole feature**, hence 🟡. Windows: W-native, 2026-12-01, 0.1.9. On Linux, run the same scenarios; their support there has not been checked.

| Feature | Windows | Linux | Scenarios | Commit (Windows) |
|---|---|---|---|---|
| Back, forward and switching the shield without a reload | 🟡 0.1.9 | ⬜ | `navigation` | `6ff76d5` |
| New tab page | 🟡 0.1.9 | ⬜ | `new-tab` | `6ff76d5` |
| Site pop-ups | 🟡 0.1.9 | ⬜ | `site-popup` | `6ff76d5` |
| Forced dark mode | 🟡 0.1.9 | ⬜ | `forced-dark` | `6ff76d5` |
| Autofill | 🟡 0.1.9 | ⬜ | `autofill` | `6ff76d5` |
| Page function buttons below the search bar in the vertical sidebar | ⬜ | ⬜ | — | — |
| Downloads window live backdrop blur and contrast in Glass / Liquid Glass mode | ⬜ | ⬜ | — | — |
| Open file, open file location and copy link buttons in the Downloads list | ⬜ | ⬜ | — | — |
| Cancelling a download no longer logs a missing partial file; interrupted Windows downloads log their reason | 🟡 0.1.9 | ⬜ | `downloads` | — |
| Dangerous file started by a page asks Keep / Discard instead of hanging at 100% | ✅ 0.1.9 | ➖ | `downloads` | — |
| Page-started download watch on Windows (list kept in step with WebView2, stalls logged) | 🟡 0.1.9 | ➖ | `downloads` | — |
| Microwave animated wallpaper | ⬜ | ⬜ | — | — |
| Dragging the window from the vertical sidebar when the toolbar is inside it | ⬜ | ⬜ | — | — |

## Details

- **Page-started download watch (Windows):** 2026-12-02, 0.1.9, uncommitted change on top of `d288c5a`, W-native. The `downloads` scenario passed. Before the Keep / Discard fix, clicking **Download for Windows** on `minecraft.net` left the 32.3 MB installer in progress at 100%, and the watch wrote `native download stalled` to the error log after 30 s, as designed. Still missing: the list catching up after lost events was not observed, hence 🟡. Linux is ➖: native downloads there do not use WebView2.
- **Dangerous file Keep / Discard (Windows):** 2026-12-02, 0.1.9, uncommitted change on top of `d288c5a`, W-native. The `downloads` scenario serves `setup.exe` from a fixture page and checks that the task waits as `AwaitingConfirmation`, that the panel opens by itself with the buttons, that **Keep** completes it byte for byte and that **Discard** cancels it and leaves no partial file. Also checked by hand with the real **Download for Windows** button on `minecraft.net`: Keep completed the installer, Discard cancelled it, and the panel opened while the focus was inside the page. Linux is ➖: this check belongs to WebView2.
- **Missing partial file on cancel / interrupt reason (Windows):** 2026-12-02, 0.1.9, W-native. Discarding and cancelling native downloads in the runs above wrote no `NotFound` warning. Not observed: an interruption by WebView2 with its reason in the log, hence 🟡. Linux not tested.
