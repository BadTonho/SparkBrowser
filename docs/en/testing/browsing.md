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
| Embedded executable icons and expanded file previews in Downloads | 🟡 0.1.9 | ⬜ | `downloads-list`, Rust visual tests | `beb7557` + working tree |
| Download security levels for risky file types | 🟡 0.1.9 | ⬜ | `download-security`, Rust download tests, Edge visual check | `ba777c1` + working tree |
| Cancelling a download no longer logs a missing partial file; interrupted Windows downloads log their reason | 🟡 0.1.9 | ⬜ | `downloads` | — |
| Dangerous file started by a page asks Keep / Discard instead of hanging at 100% | ✅ 0.1.9 | ➖ | `downloads` | — |
| Page-started download watch on Windows (list kept in step with WebView2, stalls logged) | 🟡 0.1.9 | ➖ | `downloads` | — |
| Microwave animated wallpaper | ⬜ | ⬜ | — | — |
| Dragging the window from the vertical sidebar when the toolbar is inside it | ⬜ | ⬜ | — | — |
| Default browser registration and opening external HTTP/HTTPS links | 🟡 0.2.0 | ⬜ | `default-browser.test.mjs`, Rust `launch_action` & `default_browser` tests | working tree |
| Error card over the page, reporting by form (no account) or by GitHub issue | 🟡 0.2.0 | ⬜ | `error-card`, `error-report.test.mjs` | working tree |

## Details

- **Download security slider appearance (Windows):** 2026-12-02, 0.1.9, working tree on `ba777c1`. The slider track was updated to show green for Block, yellow for Ask and red for Allow. Visual verification of the updated per-level colors is still pending on Windows (WebView2) and Linux (WebKitGTK).

- **Download security levels (Windows):** 2026-12-02, 0.1.9, working tree on `ba777c1`, W-native. The `download-security` scenario passed all three levels for ordinary and risky files from a page and a direct URL, including an extensionless URL with an executable name in the response. It checked the three slider positions, mouse dragging, arrow keys, and confirmation or cancellation when choosing Allow. It also checked Keep and Discard, partial cleanup, a partial changed after verification, checksum failure in Allow mode, and persistence and disposal of unanswered tasks after a forced restart. Three downloads reached the confirmation state without holding the two transfer slots. Rust tests covered the profile preference and extension classification. Linux native validation is pending.

- **Download previews (Windows):** 2026-12-02, 0.1.9, uncommitted change on top of `beb7557`, W-native. The `downloads-list` scenario passed with Poppler 26.09 and FFmpeg 9.0.2 on `PATH` and passed again without either tool. It checked the type icon during transfer, the embedded PE icon after completion, the same icon in history for a 34 MiB file, uncropped previews in 40 × 40 px rows, and fallback for missing or invalid files. With the tools installed it rendered the first PDF page and the first frame of an MP4 whose metadata follows its media. The Rust visual tests also passed, including WebP decoding. Still pending on Windows are MOV, WebM and MKV fixtures and the converter timeout. Linux is pending native testing.

- **Page-started download watch (Windows):** 2026-12-02, 0.1.9, uncommitted change on top of `d288c5a`, W-native. The `downloads` scenario passed. Before the Keep / Discard fix, clicking **Download for Windows** on `minecraft.net` left the 32.3 MB installer in progress at 100%, and the watch wrote `native download stalled` to the error log after 30 s, as designed. Still missing: the list catching up after lost events was not observed, hence 🟡. Linux is ➖: native downloads there do not use WebView2.
- **Dangerous file Keep / Discard (Windows):** 2026-12-02, 0.1.9, uncommitted change on top of `d288c5a`, W-native. The `downloads` scenario serves `setup.exe` from a fixture page and checks that the task waits as `AwaitingConfirmation`, that the panel opens by itself with the buttons, that **Keep** completes it byte for byte and that **Discard** cancels it and leaves no partial file. Also checked by hand with the real **Download for Windows** button on `minecraft.net`: Keep completed the installer, Discard cancelled it, and the panel opened while the focus was inside the page. Linux is ➖: this check belongs to WebView2.
- **Missing partial file on cancel / interrupt reason (Windows):** 2026-12-02, 0.1.9, W-native. Discarding and cancelling native downloads in the runs above wrote no `NotFound` warning. Not observed: an interruption by WebView2 with its reason in the log, hence 🟡. Linux not tested.
- **Error card and reporting (Windows):** 2026-12-03, 0.2.0, working tree on `7cc5267`, W-auto and W-native (`fast` build). JavaScript tests, Rust tests (630 passed, 5 ignored), Clippy, Svelte check, frontend build, architecture and security checks passed. The `error-card` scenario passed: an error reported by the shell showed the card in its own view over a page, in the bottom-right corner (checked in a capture of the test window); details and both choices opened, and **Form** opened the filled form in a new tab. A prefilled address of 6,106 characters was accepted by Google without sign-in. Not covered by the scenario: the **GitHub** button, a submission, dismissing, several windows, fullscreen and resizing. The scenario also killed the app and found the unclean-exit card after reopening, and passed again with the startup delay temporarily set to zero, so that the notice was raised before the interface was listening. Also on 2026-12-03, on the same working tree, in a development build (`npm run tauri dev`) on the developer's Windows 11 with their own profile: after ending the process and reopening, the unclean-exit card appeared, **Form** opened the filled report, and the submission became an issue in the private reports repository. Still not tested: the **GitHub** button, dismissing, several windows, fullscreen and resizing.
- **Default browser registration and opening external HTTP/HTTPS links (Windows):** 2026-12-03, 0.2.0, working tree, W-auto. Passed Rust unit tests (`default_browser` 4/4, `launch_action` 3/3), full JavaScript test suite including `tests/default-browser.test.mjs`, `svelte-check`, frontend build, `architecture:check`, `security:check`, `cargo fmt`, and `cargo clippy --all-targets -- -D warnings`. Still pending: manual verification of the packaged NSIS installer hooks, Windows Default Apps confirmation, and real external link launch on Windows and Linux.
