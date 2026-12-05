# Release channels and updates

Open **Settings → About & Updates** to see the running version, choose **Stable** or **Beta**, check for updates and read release notes. The installed Windows x64 release and the Linux x64 AppImage check once when opened. Startup failures appear in this panel without interrupting browsing. Development and isolated native builds, the portable copies (the Windows zip and the Linux archive), Spark installed from a `.deb` or `.rpm` package and other platforms can save a channel preference, but cannot check or install updates. Browser preview cannot save the preference.

Open **Settings → Changelog** to read the release notes of every version, newest first, in the interface language (English if a version has no translation). The newest version starts expanded and the running version is marked. The notes ship inside the app from the root `changelog/` folder, so they work offline and need no network request, and they are shown as plain text. Each file is a separate small piece of the interface that is read only when the section opens, in the interface language alone, so the settings window does not grow with every release. The category is also found by searching the settings for "changelog", "release notes" or "novidades".

Stable accepts published tags such as `v1.0.0`. Beta also accepts `v1.1.0-beta.1`, marked as a GitHub pre-release, and newer stable versions. SemVer ordering places `beta.10` after `beta.2`, and `1.1.0` after `1.1.0-beta.10`. Drafts, unsupported tags and inconsistent pre-release flags are excluded. Pagination errors and rate limits are reported instead of claiming the installation is current.

Both channels share the installation and local data. The first launch defaults to the installed build's channel; later launches retain the preference. Switching from a newer beta to Stable waits for a newer stable release and never downgrades the application or database. No cloud synchronization or GitHub login is used.

## Automatic updates

**Settings → About & Updates → Update automatically** is **on by default** (also for existing profiles). When the check at startup finds an update, Spark downloads and verifies it in the background without asking. Once it is ready, the notice at the top of the window and the settings show **Restart to update**. Press it to install now; the usual close review still appears if a page has an edited form, playing media or a download. If nobody presses it, the update installs the next time Spark opens.

To make that possible, the verified installer is also saved in the profile folder (`updates/staged`) together with the release manifest. At the next start, before the previous session is restored, Spark checks that the file is still newer than the running version, belongs to the current channel and has a valid signature, deletes it, and runs the installer, which restarts Spark on the new version. The files are deleted before the installer runs, so an installer that fails is never retried at every start, and a signature mismatch or an older version is ignored. Private windows never install. Because the run marker is not touched yet, the restart is not treated as a crash and the session is restored normally.

Turning the option **off** returns to the manual flow described below and deletes a saved update. Changing the channel also deletes it. The checkbox is a local preference, not part of backups. Updates are still checked when Spark opens (and with **Check for updates**), so a browser kept open for days finds the next update at its next start.

An available update shows a dismissible notice. **Download update** downloads and verifies without installing. **Install and restart** requires confirmation. Edited forms and playing media require an additional confirmation; queued or active downloads must finish or be cancelled. Pending notes must save successfully, navigation writes are drained and the session is committed before installation. Errors retain the running installation and allow retry. Forms, scroll and media state are lost on restart.

Rust reads public releases from `BadTonho/SparkBrowser`, validates the tag, manifest and installer URL, and uses the official Tauri updater. Packages need a valid signature bound to the announced version. With automatic updates off, installer bytes remain in memory until installation, channel change or exit; restarting requires downloading again. With them on, the verified installer is also kept on disk as described above. Only the local `main` WebView can invoke application update commands and receive update-state events. Direct updater-plugin IPC permissions are not granted.

## Linux: the AppImage

On Linux only the **AppImage** updates itself, with the same flow as on Windows: check at start, download and verify in the background, **Restart to update** or install at the next start. Spark knows it runs as an AppImage from its own package type and the `APPIMAGE` variable the AppImage sets, which names the file to replace. The update must be an `.AppImage` of the same GitHub release, listed under `linux-x86_64-appimage` in `updater.json`, with its published `.sig` and a signature bound to the version.

Installing writes the new AppImage over the old file (the old one is kept aside until the new one is written, and put back if writing fails). The file must therefore be in a folder you can write to, such as `~/Applications`; an AppImage in a system folder fails to update and says so. Replacing the file neither closes nor reopens Spark, as the Windows installer does, so Spark does it: it runs the same exit clean-up, starts the AppImage file again and ends. The new process waits until the old one has ended before it opens the profile.

A `.deb` or `.rpm` belongs to the system's package manager, so Spark does not replace it: the manager updates it (see the sections below), or download the new package from the releases page. The portable archive does not update itself either.

## Linux: Debian and Ubuntu through APT

Installing the `.deb` (from 0.2.0 on) also adds Spark's APT repository, so later stable releases arrive with `sudo apt update && sudo apt upgrade` or the system's software updater. The repository is the files of the latest GitHub release, signed with a key the package installs:

- `/etc/apt/sources.list.d/spark-browser.sources`
- `/usr/share/keyrings/spark-archive-keyring.asc`

To turn it off, add the line `Enabled: no` to the first file; upgrades keep it. Do not just delete the file, because the next upgrade creates it again. Removing Spark removes it.

Limitations:

- A `.deb` older than 0.2.0 does not add the repository: install a newer one by hand once.
- Betas do not arrive through APT. A beta `.deb` installed by hand may not move to the stable release of the same version, because APT considers `0.2.0-beta.1` newer than `0.2.0`; it moves at the next version.
- Until a stable release carries the repository files (0.2.0 is the first), `apt update` reports an error for this repository. This affects whoever installs a 0.2.0 beta before the stable release.
- An `apt update` made while a release is being published may fail once.

## Linux: Fedora through Copr

On Fedora, install Spark from its Copr repository and the system keeps it up to date:

```bash
sudo dnf copr enable tonho/SparkBrowser
sudo dnf install spark-browser
```

Each stable release reaches the repository shortly after it is published (betas do not), and arrives with `dnf upgrade` or GNOME Software like any other program. The package holds the same files as the `.rpm` of the release and replaces it if it was installed by hand. Inside Spark this copy is still a system package, so **Check for updates** says it cannot update itself. See [Fedora: Copr](../contributing/releases.md#fedora-copr).

See [local signed releases](../contributing/releases.md). Versions without this updater need one initial manual installation; on Linux that means every version before 0.2.0.
