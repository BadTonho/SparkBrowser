# Tests: extensions

[Português](../../pt-BR/testing/extensions.md) · [Index, marks and environments](README.md)

Extensions run on WebView2 and are only available on Windows. On Linux they are not supported yet ([plan](../architecture/linux-extensions-guide.md)), so every Linux mark stays ⬜ until that work exists.

| Feature | Windows | Linux | Scenarios | Commit (Windows) |
|---|---|---|---|---|
| Chrome Web Store id kept after install (manifest `key` from the package) and a stable folder for archives and picked folders | ✅ 0.2.0 | ⬜ | `extensions`, Rust tests in `extensions::*` | Working tree on `46c0fb9` |
| Action popup in its own window: `chrome-extension://` page with the extension APIs and storage, sized to its content | 🟡 0.2.0 | ⬜ | `extensions` | Working tree on `46c0fb9` |

- **Store id kept on Windows**: 2026-12-03, 0.2.0 in development, working tree on `12464b5`, W-auto. Rust tests checked that the key written into the manifest gives back the package id, that a key already in a package manifest is replaced, and that only store folders are backed up as store extensions. The opt-in network tests downloaded a real store package (`ddkjiahejlhfcafbddmgiahcphecmpfh`), verified it, extracted it and derived its store id from the written key. On the same date, the native `extensions` scenario (W-native, `fast` build, working tree on `46c0fb9`) installed an unpacked extension whose manifest has a `key` and observed that WebView2 gave it the id derived from that key.
- **Action popup on Windows**: 2026-12-03, 0.2.0 in development, working tree on `46c0fb9`, W-native. The `extensions` scenario opened the popup of a test extension; the popup page read and wrote `chrome.storage`, reported `chrome.runtime.id`, and its window took the size of its content (300 × 220). Rust tests covered the extension page addresses, the placement under the button and the size limits. Missing: closing when another window comes to the front or when the page calls `window.close()`, and links from the popup opening as tabs, which were not observed.
