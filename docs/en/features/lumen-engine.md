# Lumen engine (experimental)

[Português](../../pt-BR/features/lumen-engine.md)

[Lumen](https://github.com/TonhoStudios/lumen) is an optional second web engine. WebView2 on Windows and WebKitGTK on Linux remain the main engines: normal tabs always use them, and nothing in this page changes how they work.

## Using it

1. Turn on **Lumen web engine** in **Settings → Local Diagnostics → Experimental features**. It is off by default, and nothing is downloaded while it is off.
2. Choose the **Stable** or **Beta** channel. Spark downloads Lumen, about 9 MB on Windows and 10 MB on Linux. Nothing is included in the Spark installer.
3. Open an HTTP or HTTPS page and press the Lumen button in the title bar.

You can click, type, scroll, follow links and go back and forward. **Back to default engine** returns to the normal tab, which keeps its page as it was. Lumen has its own cookies, so logins made in normal tabs are not available in it. Shift and Ctrl do not yet change the arrow and Tab keys.

## Channels and updates

| Channel | What it installs |
|---|---|
| **Stable** (default) | The newest GitHub release that is not marked *Pre-release* |
| **Beta** | The newest release of all, including the ones marked *Pre-release* |

A new Lumen does not need a new Spark. While the experiment is on and Lumen is installed, Spark looks for a newer version 90 seconds after start-up and then every 6 hours. **Check for updates** does it right away. The new version is used the next time Lumen opens a tab; open views keep theirs.

- **No stable version yet:** Spark says so and suggests Beta.
- **Going from Beta back to Stable:** Spark never installs an older version. It keeps the current one until a newer stable version is out.
- **A version that does not start:** Spark goes back to the previous one, if it is installed, and waits for the next release. **Check for updates** tries the refused version again.
- **A version that needs a newer Spark:** it is not installed, and the current one keeps working.

## Security

Every download is signed with Lumen's Ed25519 key, and Spark has the public half built in. The list of releases on GitHub only says which file to fetch: a file whose signature, system or version does not match is discarded. The signed file stays next to the programs, in `tools/lumen-<version>` in Spark's data folder, and Spark compares the programs with it before their first use in each run. A changed file is never started.

The check contacts `api.github.com` and the download `github.com`. The requests carry no information about the user.

## How it runs

Each open tab has its own `LumenRuntime` process, which handles the network and paints the page, and a second process for the page content. Spark talks to the first one through its standard input and output, away from the interface thread. If either process ends, the error stays in the Lumen view and normal tabs keep working. At most 8 views stay open.

- Download, signature and versions: `src-tauri/src/tools/lumen/`
- Processes and views: `src-tauri/src/lumen/`
- Interface: `src/lib/components/lumen/` and `src/lib/components/settings/LumenEngineSettings.svelte`

## For maintainers

**Publishing:** a tag in the Lumen repository publishes the signed files `windows-x64-update.lup` and `linux-x64-update.lup`. A release marked *Pre-release* reaches only Beta. To promote it to Stable, untick *Pre-release* on GitHub. No Spark release is needed unless the runtime protocol changes: this Spark accepts protocol 1.

**Local Lumen:** development builds of Spark can run a Lumen you compiled. Set `SPARK_LUMEN_RUNTIME` to its `target/release` folder before `npm run tauri dev`. Release builds ignore the variable.

**Signing key:** replacing Lumen's key requires a Spark release with the new public key in `bundle.rs` first. Otherwise installed copies refuse every new Lumen.

Failures are written to the [error log](error-log.md) under `lumen`.
