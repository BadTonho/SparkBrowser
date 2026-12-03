# Default Browser Integration

[Português](../../pt-BR/features/default-browser.md)

Spark can be registered and selected as the default web browser on **Windows** and **Linux**, allowing external `http://` and `https://` links clicked in other applications to open directly in Spark.

## Security Boundary

Spark intentionally restricts web tab navigation and external launch arguments (`launch_action::web_url`) to `http://` and `https://` URLs without embedded credentials (`<= 2048` characters). Local `file://` URLs and custom schemes such as `javascript:` or `spark://` are rejected.

Accordingly, Spark registers **`http` and `https` URL associations only** (not local `.html` file associations).

## How External Links Are Handled

1. **Positional URL parsing (`src-tauri/src/launch_action.rs`):** When the operating system invokes Spark with a URL argument (e.g., `Spark.exe "https://example.com"` or `spark https://example.com`), `launch_action::parse` validates the positional argument through `web_url` and produces `LaunchAction::OpenUrl(url)`.
2. **Already-running instance (`src-tauri/src/instance_link.rs`):** If the target profile is already running, the new process forwards `OpenUrl(url)` over the authenticated loopback channel to the running process, which opens the URL in a new tab and brings the main window forward (or queues it until unlocked when App Lock is active).
3. **Profile picker (`src-tauri/src/commands/profiles.rs`):** When "Ask which profile to open when Spark starts" is enabled, the picker keeps the pending `OpenUrl` request and forwards it to the chosen profile once selected.

## Platform Details

### Windows
- **Installer registration (`src-tauri/resources/windows/installer-hooks.nsh`):** The per-user NSIS installer writes `HKCU` entries under `Software\Classes\SparkURL`, `Software\Clients\StartMenuInternet\Spark` (with `Capabilities\URLAssociations` for `http` and `https`), and `Software\RegisteredApplications`, and removes them on uninstall.
- **Runtime registration & Settings (`src-tauri/src/default_browser/windows.rs`):** Clicking **Set as default browser** in *Settings → Search & Navigation* refreshes the `HKCU` registration for the running executable and opens Windows' *Default apps* screen (`ms-settings:defaultapps?registeredAppUser=Spark`, falling back to `ms-settings:defaultapps`), because Windows 10 and 11 require explicit user confirmation.
- **Status detection:** Reads `http` and `https` `UserChoice\ProgId` values under `HKCU` and automatically refreshes when the Spark window regains focus.

### Linux
- **Desktop entry (`src-tauri/resources/linux/spark.desktop`):** `.deb` and `.rpm` packages install a desktop file with `Exec={{exec}} %u`, `Categories=Network;WebBrowser;`, and `MimeType=x-scheme-handler/http;x-scheme-handler/https;`.
- **AppImage / portable runs (`src-tauri/src/default_browser/linux.rs`):** If no installed `.desktop` file is found, Spark writes a user-level entry to `~/.local/share/applications/org.spark.browser.desktop` pointing to `APPIMAGE` (when set) or the current executable.
- **Status & configuration:** Queries and updates the default browser through `xdg-settings` (`default-web-browser`) with `xdg-mime` (`x-scheme-handler/http`, `x-scheme-handler/https`) as reinforcement/fallback.

## Test Isolation

When running under `cfg!(test)` or with the `org.spark.browser.native-tests` identifier, `default_browser::supported` returns `false` so automated tests never read or modify the host operating system's browser associations.
