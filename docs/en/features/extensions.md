# Extensions (Chrome WebExtensions Support)

On Windows, Spark Browser can load Chrome WebExtensions through WebView2; compatibility depends on the runtime and extension. Extension installation and management are not yet supported on Linux and return an error.

---

## Capabilities

* **Extensions panel:** Use the toolbar button to open the panel above the current page. It follows the window's Liquid Glass background blur setting and closes with Escape, a click outside or the close button.
* **1-Click Chrome Web Store Install:** When browsing any extension on `chromewebstore.google.com`, an interactive **`[🧩 Install in Spark]`** button automatically appears in the Omnibox. Clicking it downloads, extracts, validates, and activates the extension with a single click.
* **"Add to Chrome" on the store:** When a page of the Chrome Web Store (`chromewebstore.google.com`, or `chrome.google.com/webstore`) asks the store's update service for a package, Spark takes the download, checks the package and then asks, as Chrome does, naming the extension and listing what it may access. Nothing is installed until **Add extension** is chosen. Any other `.crx` download, from any other site, stays an ordinary download and is never installed by itself.
* **Chrome Web Store Installer (Manual):** Paste any Chrome Web Store URL or 32-character extension ID into the Extensions panel to download, unpack, and install directly.
* **Archive Installer (.zip / .crx):** Directly install packaged extensions from local `.zip` or `.crx` (CRX3) files.
* **Signed packages only:** Every `.crx` must be a CRX3 package whose signatures are valid and whose ID matches its developer key, the same check Chromium performs. Packages from the Chrome Web Store must also carry the store's own signature (its publisher key, as Chromium requires) and be the extension that was requested, and the installed copy is replaced only after the new package passes the check. Old CRX2 files are refused. A `.zip` has no signature and is treated like an unpacked folder you chose.
* **Packages that fit the engine:** Spark asks the Chrome Web Store for the newest package that supports the Chromium version of the installed WebView2 Runtime, read from the runtime itself (it falls back to 130 if the version cannot be read). An extension whose `minimum_chrome_version` is newer than the runtime is refused before it is installed, with a message naming both versions and saying to update the WebView2 Runtime. Every failed install, toggle or removal is written to the error log with what was asked.
* **Same id as in Chrome:** An extension from the Chrome Web Store, or from a signed `.crx`, keeps the id of its package: Spark writes the developer key from the package signature into the installed `manifest.json` as `key`, replacing any `key` the package carried. Sites that talk to the extension (`externally_connectable`), sign-ins that return to `https://<id>.chromiumapp.org` and code that expects its own id therefore work as in Chrome. A `.zip` or folder without `key` is installed in a folder named after where it came from, so installing it again replaces it and keeps its data instead of adding a copy.
* **Names in your language:** Names, descriptions and action titles written as `__MSG_name__` are read from the extension's `_locales/<locale>/messages.json`, as in Chrome: the language and region of the interface (`pt_BR`) first, then the language (`pt`), then the manifest's `default_locale`. Message names ignore case, and an unknown name is shown as written.
* **Unpacked Extensions:** Load unpacked extension folders directly from your disk. Linked files and folders inside it (symbolic links and junctions) are copied as what they point to; a link to a folder above it is refused.
* **Automatic updates:** As in Chrome, a minute after start-up and then every five hours Spark asks the Chrome Web Store whether each extension installed from it has a newer version for the engine's Chromium version. A newer one is downloaded, verified like a new install and put in place of the installed copy, keeping its data and whether it is on or off. A check or update that fails is logged and the installed copy stays. Spark records where each extension came from: only those installed from the store (from its page, the Extensions panel or a backup) are updated and restored from it. Extensions from a `.zip`, `.crx` file or folder are not updated automatically, even when their manifest has a `key` that gives them a store id: install them again. Extensions installed before Spark recorded this are told apart by their folder name, as before. The checks send the store the ids and versions of those extensions, as Chrome does; **Update extensions automatically**, at the bottom of the Extensions panel (on by default), turns them off.
* **Safe replacement:** Installing an extension that is already installed (an update, or the same `.zip` or folder again) copies the new files next to the installed ones first, then swaps the folders, and puts the old copy back if the swap fails, so a failed update never leaves a half-written extension. Leftovers of an interrupted swap are cleaned up on the next install. Every open profile (default folder, isolated workspaces, account containers, private tabs) that runs the extension then loads the new version, keeping its data, instead of only the profile of the active tab.
* **Persistent Installation:** Installed extensions are preserved in your browser's application data folder and registered in the local SQLite database across restarts.
* **Action popups:** For an extension that declares `action`, `browser_action` or `page_action` with a `default_popup`, the open-popup button in the Extensions panel shows the popup as Chrome does: in a small borderless window under the Extensions toolbar button, loading `chrome-extension://<id>/<popup>` in the profile of the active tab, so the popup has the extension APIs and the same storage as the extension running there. The window takes the size of its content (within Chrome's 25 × 25 to 800 × 600 pixels), follows later size changes, and closes when the page calls `window.close()` or another window comes to the front; dialogs the popup opens keep it open. Links the popup opens go to a new tab. The extension icons are not pinned to the toolbar yet.
* **Options and extension pages in tabs:** An extension with an options page (`options_ui.page` or `options_page`) shows an Options button in the Extensions panel, which opens `chrome-extension://<id>/<options>` as a new tab. Tabs, the address bar and links (including links and `window.open` from extension pages) open pages of installed extensions that are turned on; pages of other extensions stay closed. The list of those extensions is kept in memory and loaded at start-up, so tabs restored on an extension page open it. A tab on an extension page shows and keeps its `chrome-extension://` address. As in Chrome, extension pages are not held back by the pop-up blocker: `chrome.tabs.create` and `window.open` from an extension page open a new tab even without a click, such as a welcome page shown after install. `chrome.tabs.create` does not pass the new tab to its callback yet, because the tab is created by Spark and not by WebView2.
* **Every profile in step:** Each data folder (the default one, isolated workspaces, account containers and private tabs) is a separate WebView2 profile with its own list of extensions. Installing, turning on or off and removing an extension applies to every profile that is open, and a profile is brought in line with the installed list when one of its tabs is created: what is missing is added, what is on or off is switched as recorded and what Spark uninstalled is removed. WebView2's own built-in extensions (such as its PDF viewer) are never touched: only ids Spark took out are removed. A step that fails in one profile is logged with the profile and the step and does not stop the others.
* **Icons:** The panel shows the largest icon in the manifest's `icons` that can be shown, then the action's `default_icon`, whatever sizes the extension lists. The image type comes from the file's content, as in Chromium, so PNG, JPEG, GIF, WebP, ICO, BMP and SVG icons all show, even under another file name. Only files inside the extension folder of 1 MiB or less are read.
* **What does not work yet:** WebView2 gives extensions the Chrome APIs, but some of them act on parts of the browser Spark does not have yet. An extension that asks for one of these shows **Partly works in Spark** in the Extensions panel, with one line for each: entries in the right-click menu (`contextMenus`), keyboard shortcuts (`commands`), a side panel (`sidePanel` or `side_panel`), a toolbar button that reacts to clicks instead of opening a popup (an `action` without `default_popup`), sign-in through the browser (`identity`) and talking to a program installed on the computer (`nativeMessaging`), whose hosts register with Chrome or Edge. The extension still installs and the rest of it works.
* **Enable / Disable / Remove:** Full lifecycle control to toggle extensions on or off without losing your data, or uninstalling them completely. A removed extension leaves the list at once. If the engine still holds its folder, the folder is deleted at the next start, together with any other extension folder no installed extension uses. When turning an extension on or off fails, the panel reloads the list so it shows what is really recorded.
* **Platform availability:** Native integration uses WebView2 on Windows. Linux support remains planned.

---

## How to Install an Extension

### 1. 1-Click from the Chrome Web Store (Recommended)
1. Navigate to any extension page on the Chrome Web Store (e.g., `https://chromewebstore.google.com/detail/...`).
2. An **`[🧩 Install in Spark]`** button will appear directly inside the address bar (Omnibox).
3. Click it once: Spark downloads and activates the extension immediately, and a floating toast confirms the installation.

### 2. From the Extensions Modal
1. Click on the **Extensions** (puzzle piece) icon on the top toolbar.
2. In the input box, paste the Chrome Web Store URL or the 32-character extension ID.
3. Click **Install**. The extension will be downloaded, validated, extracted, and activated automatically.

### 3. From a .zip or .crx Archive
1. Click on **Load .zip / .crx** in the Extensions modal.
2. Select the archive file from your file manager.
3. Spark will extract the package into a managed folder and register the extension.

### 4. Load Unpacked
1. Click **Load Unpacked**.
2. Select the folder containing the extension's `manifest.json`.
3. The extension will appear in your installed list.

---

## Cross-Platform Technical Architecture

* **Windows:** Uses Microsoft Edge WebView2's native `ICoreWebView2Profile7` interface (`AddBrowserExtension`), which executes background workers, handles content script injection, and supports Chromium WebExtension APIs.
* **Linux:** Extension installation and management are unavailable. The interface does not ask for the extension list, and the Extensions panel says so with the install controls disabled. The proposed WebKitGTK integration is described in [linux-extensions-guide.md](../architecture/linux-extensions-guide.md).


Archive imports are limited to 64 MiB compressed, 32 MiB per entry, 128 MiB extracted in total, and 2,048 entries. An archive with an entry that would leave the extension folder (an absolute path, a drive or a `..` folder) is refused as a whole, with the entry named in the error; two dots inside a file name, such as `jquery..min.js`, are kept.
