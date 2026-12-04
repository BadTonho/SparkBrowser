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
| Protected shutdown | 🟡 0.1.9 | ⬜ | `shutdown` | `4e2394b` |
| Close review: lost page downloads by name, stale page downloads ignored, "Don't ask again" only when it applies | ⬜ | ⬜ | — | — |
| Session recovery | 🟡 0.1.9 | ⬜ | `recovery` | `4e2394b` |
| Multiple windows | 🟡 0.1.9 | ⬜ | `browser-windows` | `6ff76d5` |
| Closed tabs | 🟡 0.1.9 | ⬜ | `closed-tabs` | `6ff76d5` |
| Ephemeral tab cleanup | 🟡 0.1.9 | ⬜ | `ephemeral-cleanup` | `6ff76d5` |
| Tab diagnostics | 🟡 0.1.9 | ⬜ | `tab-diagnostics` | `6ff76d5` |
| Workspaces: switcher and persistence | 🟡 0.1.9 | ⬜ | `workspace-switcher`, `persistence-workspaces` | `6ff76d5` |
| Identities in backup | 🟡 0.1.9 | ⬜ | `backup-identities` | `6ff76d5` |
| Backup v8: appearance, wallpaper presets, site privacy rules and recent history | ⬜ | ⬜ | — | — |
| Backup v8: extensions metadata and Chrome Web Store reinstall on restore | ⬜ | ⬜ | — | — |
| Backup v8: encrypted password vault (opt-in export, merge and replace) | ⬜ | ⬜ | — | — |
| Tab hover preview card following active theme and Liquid Glass style | ⬜ | ⬜ | — | — |
| Linux: hover card next to its tab, and card and drag preview without closing Spark | ➖ | 🟡 0.2.0 | `tab-preview-surfaces.test.mjs` | Linux: working tree on `f63ddfa9` |

- **Background tab docking on Windows** passed on 2026-12-02 for 0.1.9 in development, in the working tree on `51d15cc`, on Windows 11 build 26300 with WebView2 158.0.4370.45. The isolated `fast` build let the user drag a background tab onto its own pane and verified that the previous page stayed in the same group and the split ratio was preserved. The JavaScript regression also passed. Native Linux verification is pending.

- **Split tab lists on Windows** passed on 2026-12-02 for 0.1.9 in development, in the working tree on `a8a2305`, on Windows 11 build 26300 with WebView2 158.0.4370.45. The isolated `fast` build passed `split-tab-groups` at multiple widths and ratios. The `downloads-popover` regression reproduced the resize-observer error at 780 × 620 on the prior build and passed on the corrected build, with both panes visible after restore. Native Linux verification is pending.

- **Tab hover card on Linux:** 2026-12-04, 0.2.0 in development, working tree on `f63ddfa9`, Fedora 45, GNOME on Wayland, WebKitGTK 2.54.3, manual test of a `debug` build by the user. The card was seen under its tab instead of in the middle of the screen; after the shadow fix the user reported that it worked. Closing tabs and the split drag preview were not reported item by item, and vertical tabs, X11 and other desktops were not tested. The card placement and shadow were not tested on Windows.

- **Split by dragging a tab on Linux:** 2026-12-04, 0.2.0 in development, working tree on `b609d823`, Fedora 45, GNOME on Wayland, manual test of a `debug` build by the user: after the preview moved inside the browser window, dragging a tab created the split. Reordering, cancelling with Escape and the hover card after this change were not reported.
