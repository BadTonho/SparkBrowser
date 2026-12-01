# Tests: tabs, windows and session

[Português](../../pt-BR/testing/tabs-and-windows.md) · [Index, marks and environments](README.md)

Each scenario passed, but **what it covers has not been compared with the whole feature**, hence 🟡. Windows: W-native, 2026-12-01, 0.1.9. On Linux, run the same scenarios; their support there has not been checked.

| Feature | Windows | Linux | Scenarios | Commit (Windows) |
|---|---|---|---|---|
| Repeated creation, switching and disposal of tabs | 🟡 0.1.9 | ⬜ | `tab-churn` | `4e2394b` |
| Tab lists in split view | 🟡 0.1.9 | ⬜ | `split-tab-groups` | `4e2394b` |
| Split view persistence | 🟡 0.1.9 | ⬜ | `persistence-split` | `6ff76d5` |
| Shield persistence | 🟡 0.1.9 | ⬜ | `persistence-shield` | `4e2394b` |
| Protected shutdown | 🟡 0.1.9 | ⬜ | `shutdown` | `4e2394b` |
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
