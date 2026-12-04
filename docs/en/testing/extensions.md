# Tests: extensions

[Português](../../pt-BR/testing/extensions.md) · [Index, marks and environments](README.md)

Extensions run on WebView2 and are only available on Windows. On Linux they are not supported yet ([plan](../architecture/linux-extensions-guide.md)), so every Linux mark stays ⬜ until that work exists.

| Feature | Windows | Linux | Scenarios | Commit (Windows) |
|---|---|---|---|---|
| Chrome Web Store id kept after install (manifest `key` from the package) and a stable folder for archives and picked folders | 🟡 0.2.0 | ⬜ | Rust tests in `extensions::*` | Working tree on `12464b5` |

- **Store id kept on Windows**: 2026-12-03, 0.2.0 in development, working tree on `12464b5`, W-auto. Rust tests checked that the key written into the manifest gives back the package id, that a key already in a package manifest is replaced, and that only store folders are backed up as store extensions. The opt-in network tests downloaded a real store package (`ddkjiahejlhfcafbddmgiahcphecmpfh`), verified it, extracted it and derived its store id from the written key. Missing: observing in the app that WebView2 reports the store id for an installed extension.
