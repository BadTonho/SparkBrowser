# Signed Releases & Automated GitHub Actions

Releases are published automatically via **GitHub Actions** upon pushing version tags (e.g. `v1.0.0` or `v1.1.0-beta.1`), or built locally. Public releases live in `BadTonho/SparkBrowser`. Both Windows (NSIS installer and portable .zip) and broad Linux distributions (.AppImage, .deb, .rpm, and portable .tar.gz) packages are supported. Both channels retain identifier `org.spark.browser` and share the existing profile/database.

## 1. Automated Releases (GitHub Actions)

Push engine changes to `TonhoStudios/lumen` on `main` first. Run `npm run release:version -- v0.2.4-beta.1` with the intended tag after local builds. It runs Cargo from the system temporary directory to bypass project patches, updates Lumen and checks that every Lumen package uses the same GitHub revision. If Cargo or verification fails, it restores the previous lockfile. Commit `src-tauri/Cargo.lock` with the version files. Repeat this step if a local build reapplies the patches before tagging.

Lumen pages run in `spark-lumen-content`, a second executable of the same package. Tauri adds it to the installers and Linux packages, and the release workflow copies it into both portable archives. It must stay next to `spark-browser`. `npm run tauri dev` does not build it: run `npm run lumen:build` once, and again after updating Lumen. Without it only Lumen fails to open. Local patches must override `lumen-webview`, not `lumen-engine`.

When you push a tag matching `v*`, the `.github/workflows/release.yml` workflow triggers automatically:
1. **Windows x64 Build:** Compiles the app, signs the installer using `TAURI_SIGNING_PRIVATE_KEY` stored in repository secrets, and generates `SparkBrowser_<version>_x64-setup.exe`, its `.sig` signature, and the `updater.json` manifest. It also packs `SparkBrowser_<version>_x64-portable.zip` with `spark-browser.exe`, the license and a `portable.txt` marker. The portable copy needs no installation, shares the installed profile and does not update itself: the installer would turn it into an installed copy, so the marker turns automatic updates off. Download a newer zip to update it. It needs the WebView2 Runtime, which Windows 10 and 11 include.
2. **Linux x64 Build:** Compiles the app with WebKitGTK and generates multi-distro packages:
   - **`.AppImage` (Universal):** Runs on virtually all Linux distributions (Fedora, Arch Linux, Manjaro, openSUSE, Pop!_OS, Linux Mint, Debian, Ubuntu, Void, etc.) without requiring root or installation.
   - **`.deb` (Debian / Ubuntu):** Native package for Debian, Ubuntu, Pop!_OS, Linux Mint, Elementary OS, and Zorin OS.
   - **`.rpm` (Red Hat / SUSE):** Native package for Fedora, openSUSE, RHEL, CentOS Stream, AlmaLinux, and Rocky Linux. It is published as `SparkBrowser_<version>_x86_64.rpm`, the name the Copr workflow downloads (see [Fedora: Copr](#fedora-copr)).
   - **`portable.tar.gz` (Standalone Archive):** Standalone portable binary tarball ideal for Arch Linux (AUR packaging) and custom environments.
3. **Publication (Draft Mode):** Creates the GitHub Release as a **Draft**, attaches all compiled installers, signatures, and manifests, and automatically marks `-beta.*` tags as **Pre-release**. Being created in draft mode allows you to review the generated release notes and inspect all attached packages privately before publishing them to the public.

### Linux software centers

`src-tauri/resources/linux/org.spark.browser.metainfo.xml` (AppStream) is what GNOME Software and KDE Discover show about Spark: name, summary, description, category and links, in English and Portuguese. The three Linux packages install it in `/usr/share/metainfo`. `npm run release:version` moves its `<release>` entry to the new version, `tests/linux-metainfo.test.mjs` keeps it tied to the app, and the CI and release workflows check it with `appstreamcli validate` in a job on Ubuntu 24.04, because the validator of Ubuntu 22.04, where the packages are built, is too old for it.

### Linux Installation Commands

- **Universal AppImage** (updates itself; keep it in a folder you can write to):
  ```bash
  chmod +x SparkBrowser_*_amd64.AppImage
  ./SparkBrowser_*_amd64.AppImage
  ```
- **Fedora (Copr repository, updated by `dnf upgrade`):**
  ```bash
  sudo dnf copr enable tonho/SparkBrowser
  sudo dnf install spark-browser
  ```
- **Debian / Ubuntu / Pop!_OS / Mint (`.deb`):**
  ```bash
  sudo apt install ./Spark_*_amd64.deb
  ```
- **RHEL and other rpm distributions (`.rpm`):**
  ```bash
  sudo dnf install ./SparkBrowser_*_x86_64.rpm
  ```
- **openSUSE (`.rpm`):**
  ```bash
  sudo zypper install ./SparkBrowser_*_x86_64.rpm
  ```

### Fedora: Copr

Fedora users get Spark from the Copr project [`tonho/SparkBrowser`](https://copr.fedorainfracloud.org/coprs/tonho/SparkBrowser/), so `dnf upgrade` and GNOME Software bring each new version. Copr builds for the Fedora versions enabled in the project (x86_64 only) and signs the packages with its own key.

- **When:** `.github/workflows/copr.yml` runs when a release is **published** (drafts do not count) and skips pre-releases, so betas never reach Copr.
- **What:** it does not compile Spark. It downloads `SparkBrowser_<version>_x86_64.rpm` from the release, wraps it with `tools/release/copr/spark-browser.spec` in a source package and sends it with `copr-cli`. The `spark-browser` package therefore holds exactly the published files, and it replaces the `spark` package of the GitHub `.rpm`, so whoever installed that by hand moves to the repository at the next `dnf upgrade`.
- **Result:** the job waits for the Copr builds and fails if any fails. Check it in **Actions → Fedora (Copr)** after publishing a release.
- **Run again:** **Actions → Fedora (Copr) → Run workflow** with the tag (for example `v0.2.0`). Releases before 0.2.0 are found by the old rpm name, `Spark-<version>-1.x86_64.rpm`.
- **Token:** the `COPR_CONFIG` repository secret holds the whole `[copr-cli]` block of <https://copr.fedorainfracloud.org/api/>. It expires about every 180 days; when the job says the token is invalid or expired, generate a new block on that page and replace the secret. Never paste it anywhere else.

### Debian and Ubuntu: APT repository

The release itself is a flat APT repository that the `.deb` adds on users' machines (see [updates](../features/updates.md#linux-debian-and-ubuntu-through-apt)). In the publish job, `tools/release/apt-repo.sh` creates `Packages`, `Packages.gz`, `Release`, `InRelease` and `Release.gpg` and signs them. **Every stable release must keep these files**, or `apt update` fails for everyone who has the repository.

The signing key is made once, outside the repository, without a passphrase:

```bash
export GNUPGHOME="$(mktemp -d)"
gpg --batch --passphrase '' --quick-gen-key "Spark Browser APT repository" rsa4096 sign never
gpg --armor --export-secret-keys "Spark Browser APT repository" | gh secret set APT_GPG_PRIVATE_KEY -R BadTonho/SparkBrowser
gpg --armor --export "Spark Browser APT repository" > src-tauri/resources/linux/spark-archive-keyring.asc
```

Keep a backup of the private key somewhere safe and never commit it. Only the public key goes into the repository. Installed copies trust only that key, so losing or replacing the private key stops their updates until they install a new `.deb` by hand. The job fails if the secret is missing or does not match the public key.

### Before creating the tag

The release workflow builds and publishes; it does not run the native regression suite (that suite is a separate, manual workflow, `native.yml`, and has not run successfully on GitHub runners). Validate on your own machine first:

Release tags are not checked by a local hook: validate on your own machine first (the steps above). Both GitHub release jobs run architecture/security checks before packaging, but cannot attest to local native execution, so always review native evidence before publishing the draft.

1. Run `npm run validate` and the critical native scenarios with `npm run test:native:critical` (see [native tests](native-tests.md)).
2. Check that the repository is clean and follows the [Zero-Leak policy](rules-and-standards.md#rule-1-zero-sensitive-data-in-version-control).
3. From version 0.1.1 on, make sure `changelog/<version>/` exists with `en.md` and `pt-BR.md` (see the [changelog guide](changelog.md)). Version 0.1.0 has no changelog.

### Step-by-step to publish an update:

```bash
# 1. Update version numbers across package.json, Cargo.toml, and tauri.conf.json
npm run release:version -- v0.2.0

# 2. Review and commit changes
git add .
git commit -m "chore: release v0.2.0"

# 3. Create tag and push to GitHub
git tag v0.2.0
git push origin main --tags
```

GitHub Actions will build and sign the packages and create the release as a **draft**. Nothing is public until you publish it:

1. Open the draft in **Releases** and check that it has the Windows installer (`.exe`, `.sig`, `updater.json`) and every Linux package (`.AppImage`, `.deb`, `SparkBrowser_<version>_x86_64.rpm`, `.tar.gz`). The AppImage is published as `SparkBrowser_<version>_amd64.AppImage` with its `.sig`, and `updater.json` lists it under `linux-x86_64-appimage` next to `windows-x86_64`: the publish job adds it with `tools/release/add-appimage.mjs` and fails if the AppImage or its signature is missing.
2. Review the generated release notes and edit them if needed.
3. Download and try at least the Windows installer and one Linux package.
4. Click **Publish release**. Beta tags (`-beta.N`) are already marked **Pre-release**.
5. For a stable release, check that **Actions → Fedora (Copr)** finished (see [Fedora: Copr](#fedora-copr)).

## 2. Signing identity

Updater signatures use Minisign Ed25519 keys via Tauri's official updater plugin.
- The **Public Key** is embedded into `src-tauri/tauri.conf.json` under `plugins.updater.pubkey`.
- The **Private Key** must be stored strictly in GitHub Secrets as `TAURI_SIGNING_PRIVATE_KEY` (and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` only if the key has a password; keys created with `npm run release:setup-signing` have none). Never commit or expose private keys in git!

## 3. Local manual builds (Fallback)

1. Run `npm run release:version -- v1.1.0-beta.1` or `npm run release:version -- v1.1.0`. This synchronizes npm metadata, Tauri configuration, Cargo package version and lockfile; it does not create a tag.
2. Run [validation](validation.md), review status/diffs/ignore rules for sensitive content and commit. Create the matching local tag on that commit, for example `git tag v1.1.0-beta.1`.
3. Run `npm run release:build -- v1.1.0-beta.1`. Optional notes: `npm run release:build -- v1.1.0-beta.1 --notes path/to/notes.md`. It requires a clean checkout, matching versions and a tag pointing to HEAD. It runs `validate --native` and checks the checkout again before accessing signing material or packaging; failed checks stop the release. Set up the native drivers and cache Rust dependencies first. Missing Tauri NSIS tools are downloaded on the first build.
   The private signing key is read from `~/.spark-signing/updater.key`, or from the old `~/.veloce-signing/updater.key` when that is where it still lives; `SPARK_SIGNING_KEY_PATH` overrides both (see [Upgrading from the Veloce name](../features/rename-migration.md)).
4. Output is `.cache/release-artifacts/<tag>/`. Upload only `SparkBrowser_<version>_x64-setup.exe`, its `.sig` and `updater.json` to that exact tag's release. A release made only this way has no AppImage, so the Linux AppImage does not update to it. Do not upload `build-config.json`, caches, profiles or private signing files. The manifest also embeds the signature.
5. Push the reviewed commit/tag and publish the GitHub release yourself. Mark `*-beta.N` as **Pre-release**; stable releases must not have that flag. Upload all three assets before publishing. A tag alone is not an update.

Artifacts have fixed names without spaces; manifests reference that tag rather than `/latest`. Missing manifests/installers produce distribution errors; manifests explicitly targeting another architecture are skipped. Lookup scans up to 2,000 releases and fails explicitly if exceeded. GitHub rate-limit retry times are respected. The first updater-enabled version requires manual installation; a newer complete signed release is needed for subsequent updates. These tools never push or publish.

## Isolated validation

`cargo test --manifest-path src-tauri/Cargo.toml` includes an integration test that signs artificial bytes with temporary keys and exercises the official plugin against valid signatures, tampering, version replay and interrupted downloads. It never executes an installer.

```powershell
npm run test:updater:build
cargo test --manifest-path src-tauri/Cargo.toml --test updater_signatures isolated_nsis_fixtures -- --ignored
npm run test:native:build
```

The builder creates beta/stable NSIS packages in `.cache/update-fixtures/`, identifier `org.spark.browser.updater-tests`, with a temporary signing key deleted afterward. The extra Rust check verifies both real installers using the official plugin. This reuses the isolated native target cache: rebuild the normal native executable before its suite. No installer is executed or production key used. Isolated test apps disable live GitHub update checks.

Installer execution, upgrade/restart and installed-profile restoration still require a disposable Windows VM, unavailable on the implementation machine. Building packages and verifying signatures do not count as an installer-execution pass. In the VM, install the beta fixture, create artificial workspaces/notes/tabs, close it, install the newer stable fixture and verify the version/data. Keep production profiles and keys out of the VM. Live GitHub distribution additionally requires actual published signed releases; implementation does not publish them.
