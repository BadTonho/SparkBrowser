<div align="center">

# Spark

**A fast, private desktop browser built with Rust, Tauri and Svelte.**

Native web views, workspaces, split view and local-first privacy tools, in one customizable interface.

[![CI](https://github.com/BadTonho/SparkBrowser/actions/workflows/ci.yml/badge.svg)](https://github.com/BadTonho/SparkBrowser/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](./LICENSE)
![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20Linux-lightgrey)
![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust&logoColor=white)
![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)
![Svelte](https://img.shields.io/badge/Svelte-5-FF3E00?logo=svelte&logoColor=white)

[Documentation](./docs/en/README.md) · [Português (Brasil)](./docs/pt-BR/README.md) · [Features](./docs/en/features/core-features.md) · [Architecture](./docs/en/architecture/overview.md) · [Contributing](#contributing)

</div>

---

> [!NOTE]
> Spark is in **early development**. Expect rough edges and changes between releases. Windows is the most tested platform. Linux support is described in the [Linux support guide](./docs/en/features/linux-support.md).

## Highlights

### Browsing and workspaces

- **Native web views:** each tab keeps its page and navigation state while you switch between tabs. Spark uses the web view runtime of your operating system by default, and includes an opt-in experimental secondary engine ([Lumen](https://github.com/TonhoStudios/lumen)).
- **Workspaces and layouts:** group tabs into workspaces, arrange them horizontally or vertically (with the option to move the address bar into the sidebar or action buttons to the right edge), use [split view](./docs/en/features/split-view.md) and Zen mode, and customize [window styles](./docs/en/features/window-appearance.md) (Matte, Glass, Liquid Glass and Ice).
- **Command bar:** search, switch tabs and run actions from the [command bar](./docs/en/features/command-search.md), with [keyboard shortcuts](./docs/en/features/keyboard-shortcuts.md) across tabs.
- **Profiles:** separate [profiles](./docs/en/features/profiles.md), each with its own history, bookmarks, logins and settings, opened in their own windows and optionally protected by an [app lock](./docs/en/features/app-lock.md).
- **Tab groups, dividers and previews:** organize the vertical tab list with [named, colored groups and dividers](./docs/en/features/tab-groups.md) and inspect page previews and live RAM usage with [tab hover cards](./docs/en/features/tab-hover-card.md).
- **Tab care and performance:** [hibernation](./docs/en/features/hibernation.md) and automatic suspension for idle tabs, [Performance / Ultra Performance and Game mode](./docs/en/features/resources.md), restore recently closed tabs, and [tab media controls](./docs/en/features/tab-media.md).

### Privacy and security

- **Ad and tracker shield:** a network rule engine with bundled filter lists, [independent signed shield rule updates](./docs/en/features/shield-rules.md), per-site controls (scripts, fingerprinting, cookies and forget-on-close), [Auto skip ads](./docs/en/features/auto-skip-ads.md), and [link cleaning](./docs/en/features/tracking-protection.md) of tracking parameters.
- **Ephemeral tabs:** [disposable tabs](./docs/en/features/ephemeral-tabs.md) with isolated, temporary storage that is deleted when the tab closes.
- **Workspace isolation (opt-in):** [separate cookies and storage per workspace](./docs/en/features/workspace-isolation.md), off by default.
- **Passwords and autofill:** an encrypted [password manager](./docs/en/features/password-manager.md) with [autofill](./docs/en/features/autofill.md) for logins, cards and contact info.
- **You decide:** per-site [permissions](./docs/en/features/site-permissions.md), [HTTPS-only and DNS over HTTPS](./docs/en/features/network-privacy.md), local history and privacy settings.

### Tools and customization

- **New tab page:** an offline-first [new tab page](./docs/en/features/new-tab.md) with drag-and-drop layout arrangement, recent sites or favorites, [clock, weather, Gmail, Spotify, YouTube, Discord and PC usage widgets](./docs/en/features/new-tab-widgets.md), background music, [Wallpaper Engine and desktop wallpaper support](./docs/en/features/system-wallpaper.md), and exportable [wallpaper presets](./docs/en/features/wallpaper-presets.md).
- **Reader view and dark mode:** a distraction-free [reader](./docs/en/features/reader-mode.md) and an optional [dark mode for websites](./docs/en/features/forced-dark-mode.md).
- **Built-in tools:** [downloads manager](./docs/en/features/downloads.md), [video downloader](./docs/en/features/video-download.md) with on-demand [FFmpeg](./docs/en/features/ffmpeg.md) for separate audio tracks, [web app panels](./docs/en/features/web-apps.md), [feed reader](./docs/en/features/feed-reader.md), [page notes](./docs/en/features/page-notes.md), bookmarks with [export](./docs/en/features/bookmark-export.md), and several [search engines](./docs/en/features/search-engines.md).
- **Backup and sync:** [local versioned backups](./docs/en/features/backup.md), encrypted cloud sync (Google Drive, [Nextcloud](./docs/en/features/nextcloud-sync.md), WebDAV or a local folder) and [private GitHub repository backups](./docs/en/features/github-sync.md) with version history and selective restore.
- **Extensions (Windows):** [Chrome WebExtensions support](./docs/en/features/extensions.md) with CRX3 signature verification, popups, options pages and automatic Chrome Web Store updates.
- **Default browser and updates:** [default browser](./docs/en/features/default-browser.md) support on Windows and Linux, and [stable and beta channels](./docs/en/features/updates.md) with signed releases.

See the [feature guide](./docs/en/features/core-features.md) for details and platform notes.

## Platform support

| | Windows | Linux |
| --- | :---: | :---: |
| Web engine | WebView2 (+ experimental Lumen) | WebKitGTK (+ experimental Lumen) |
| Core browsing, workspaces, split view | ✅ | ✅ |
| Extensions | ✅ | Not yet |
| Release packages | Installer (x64) with signed updates | AppImage (signed updates), `.deb` (APT repo), `.rpm` / Copr (Fedora), `.tar.gz` |

Behavior can differ between platforms because each uses its own system web view. Feature pages call out the differences where they matter.

## Get started

### Prerequisites

- [Node.js and npm](https://nodejs.org/)
- [Rust](https://www.rust-lang.org/tools/install) with its platform build tools
- The native web view dependencies required by [Tauri 2](https://v2.tauri.app/start/prerequisites/)

### Run in development

```bash
npm install
npm run tauri dev
```

On Windows PowerShell, use `npm.cmd` if the execution policy prevents `npm` from running:

```powershell
npm.cmd install
npm.cmd run tauri dev
```

## Project stack

| Area | Technology |
| --- | --- |
| Desktop shell and native features | Rust, Tauri 2, Wry |
| Browser interface | Svelte 5, TypeScript, Vite |
| Local persistence | SQLite |
| Web content | OS web view runtime (WebView2 / WebKitGTK) and opt-in experimental Lumen engine |

## Contributing

Bug reports, usability feedback and code contributions are welcome. Before opening a change, read the [project standards](./docs/en/contributing/rules-and-standards.md) and run the checks below. The [project structure guide](./docs/en/architecture/project-structure.md) helps you find the right area to update.

```bash
npm run check      # Svelte and TypeScript checks
npm test           # unit and documentation tests
npm run validate   # broader workflow: frontend and Rust checks
```

See the [validation guide](./docs/en/contributing/validation.md) for platform notes and optional native tests.

Changes that users can notice also need an entry in the [changelog](./changelog/README.md) (following the [changelog guide](./docs/en/contributing/changelog.md)) and an update to the [platform test record](./docs/en/testing/README.md).

## Documentation

The documentation is maintained in English and Brazilian Portuguese.

- [Documentation home](./docs/en/README.md) · [Início da documentação](./docs/pt-BR/README.md)
- [Feature guides](./docs/en/features) · [Guias de funcionalidades](./docs/pt-BR/features)
- [Architecture overview](./docs/en/architecture/overview.md) · [Project structure](./docs/en/architecture/project-structure.md)
- [Security boundaries](./docs/en/security/application-boundaries.md) · [Validation and contribution notes](./docs/en/contributing/validation.md)
- [Platform test record](./docs/en/testing/README.md) · [Registro de testes](./docs/pt-BR/testing/README.md)

## Security

To report a vulnerability, follow the [security policy](./.github/SECURITY.md). Please do not open a public issue for security problems.

## Acknowledgements

Spark stands on the shoulders of excellent open-source projects and services, including [Tauri](https://tauri.app/), [Svelte](https://svelte.dev/), [adblock-rust](https://github.com/brave/adblock-rust), [EasyList](https://easylist.to/), [Open-Meteo](https://open-meteo.com/) and [Simple Icons](https://github.com/simple-icons/simple-icons). See the full list in [Acknowledgements and third-party licenses](./docs/en/legal/acknowledgements.md).

## License

Spark is licensed under the [Apache License 2.0](./LICENSE). The bundled EasyList, EasyPrivacy and NoCoin filter lists are third-party data under their own licenses; see [their notice](./src-tauri/resources/filterlists/README.md).
