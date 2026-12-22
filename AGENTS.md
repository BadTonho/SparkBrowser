# Project Rules & Engineering Standards (`AGENTS.md`)

These rules are mandatory for all development, file operations, documentation, and version control tasks in this repository.

---

## 1. Security & Sensitive Files (Zero-Leak Policy)
- **Never commit or upload sensitive files** to Git/GitHub (e.g., `.env`, `.env.*`, API keys, tokens, private keys `*.pem`/`*.key`/`*.p12`/`*.pfx`, credentials, local user databases `*.db`/`*.sqlite`, signing certificates, or build secrets).
- **Mandatory Final Verification:** At the end of every workflow, feature implementation, or before any Git commit/push operation, explicitly verify (`git status`, `git diff`, and `.gitignore` check) that no sensitive data, hardcoded secrets, or temporary credentials are staged or exposed.

## 2. Impeccable Project Organization
- Always maintain a clean, modular, and scalable folder and file structure.
- Proactively create dedicated directories, subdirectories, and separate modules whenever a file grows too large or mixes concerns (e.g., separating UI components, stores, Rust commands, database handlers, and window management).
- Keep the project root clean; only essential configuration files belong at the root level.

## 3. Modular & Impeccable Documentation
- Documentation must always be kept up-to-date, well-formatted, and thoroughly organized alongside code changes.
- **Split files and use subfolders:** Never dump all documentation into a single monolithic file. Organize documentation by domain into clear subdirectories (e.g., `architecture/`, `features/`, `roadmap/`, `contributing/`, `security/`).

## 4. Bilingual Documentation Standard (EN Primary + PT-BR Translation)
- **Primary Language:** All primary documentation (including the root `README.md` and `docs/en/`) must be written in **English**.
- **Portuguese Translation:** Every documentation file in `docs/en/` must have a corresponding, synchronized **Portuguese (`pt-BR`)** translation under `docs/pt-BR/` mirroring the exact same folder and file structure.

## 5. Strict User Authorization (No Unprompted Actions)
- **Never start coding, modifying files, or executing actions without explicit user request.**
- If the user asks a question, seeks clarification, or discusses an idea, **only answer the question or discuss**. Never preemptively edit code or execute changes unless the user explicitly tells you to proceed or make the change.

## 6. Dual Platform Support (Windows & Linux)
- The application must support and run seamlessly on both **Windows** and **Linux**.
- Architecture choices and implementations must preserve cross-platform compatibility across both operating systems (using conditional compilation `#[cfg(...)]` or platform abstractions where appropriate).
- **Platforms never block development:** a feature or fix may be designed, developed, committed and merged without having been built or tested on the other operating system, and may work on one of them first. What is platform-specific must not stop the other one from building or running.
- **Testing Flexibility:** Executing automated/native tests on both operating systems simultaneously is **not mandatory** for each development run or environment.
- **Record what is pending:** whatever has not been verified or is still missing on a platform is recorded in the platform test record ([Rule 10](#10-platform-test-record-windows--linux)). Never present it as tested.

## 7. Changelog for Every Release
- Version **0.1.0** is the initial release and has **no changelog**. Every later version must have one.
- Changelogs live in the root `changelog/` folder, **one subfolder per version** named exactly like the version (for example `changelog/0.2.0/`). Each subfolder contains one file per language: `en.md` (English) and `pt-BR.md` (Portuguese), kept in sync.
- Every changelog is split into three categories, in this order: **New features**, **Improvements** and **Fixes** (`Novas funcionalidades`, `Melhorias` and `Correções` in Portuguese). Omit a category that has no entries.
- **Keep the changelog up to date as you work:** any change a user can notice (new behavior, better behavior or a bug fix) must add an entry to the changelog of the version in progress, in both languages, in the same change. Changelogs of already released versions are never rewritten.
- The format, writing guidelines and an example are in [`docs/en/contributing/changelog.md`](docs/en/contributing/changelog.md).

## 8. Error Log with Four Levels (Nothing Fails Silently)
- Every failure, in Rust and in the interface, must be written to the local error log (`logs/spark-errors.log` in the data directory) with one of four levels, from most to least severe: **Critical**, **Error**, **Warning**, **Info**. The log must say **what failed and where**, never only that something happened.
- Never discard an error silently: use `crate::error_log::ignored(result)` instead of `let _ = result;` in Rust, and `logIgnored` instead of an empty `.catch(() => {})` in the interface. New code paths that can fail must report through `error_log`.
- A freeze or any problem without an error message must still log the context that explains it (the log keeps a trail of the latest commands and panel actions).
- Details are in [`docs/en/features/error-log.md`](docs/en/features/error-log.md).

## 9. Failure Isolation (One Feature Must Not Take Down the App)
- A failure in one feature must stay in that feature. Serious failures may still close the application; ordinary ones must not freeze or crash it.
- Everything the interface thread runs goes through `src-tauri/src/isolate.rs`: use `run_on_main_thread_isolated`, `with_webview_isolated`, `isolate::com::*` for web engine callbacks and `isolate::navigation`/`refusal`/`new_window`/`run` for the other callbacks. Never call the unprotected versions.
- **Never hold a lock while waiting for the interface thread.** Getters of windows and web views (size, position, URL, focus and the like) and creating them wait for it: copy what is needed, drop the lock, then call. Waiting for work sent to that thread always has a time limit.
- `tests/isolation.test.mjs` and `tests/freeze-prevention.test.mjs` enforce these. Never weaken them to make code pass; a new exception needs a written reason why the interface thread cannot be waiting.
- Details are in [`docs/en/features/failure-isolation.md`](docs/en/features/failure-isolation.md).

## 10. Platform Test Record (Windows & Linux)
- Every **new feature, improvement and fix** records in the same change, in both languages, where it has been tested: **Windows** and **Linux**, side by side, in [`docs/en/testing/`](docs/en/testing/README.md). The record is permanent and organised by feature, not by version: one row per feature, updated over time. Changes that do not affect behaviour need no row.
- Marks: ✅ tested, 🟡 partial (say what is missing), ❌ failed, ⬜ not tested, ➖ not applicable (never for something only still to be done). Next to a mark goes the version of the last test, and each recorded test states the date, version, commit, environment and how it was done.
- **Never mark as tested without an observed result.** Building is not testing, and a simulated or partial test is 🟡 at most.
- When code changes, the mark of an affected system where the change was not tested goes back to ⬜ or 🟡. A test made later updates the mark, even without a code change.

## 11. Lumen Stays Outside Spark
- The secondary **Lumen** web engine (`TonhoStudios/lumen`) is a separate program that Spark downloads from its signed GitHub releases. Never add a `lumen-*` crate to `src-tauri/Cargo.toml` or `Cargo.lock`, and never put Lumen in the installers.
- WebView2 (Windows) and WebKitGTK (Linux) remain the main engines and must work normally without Lumen.
- To run a local Lumen in a development build, set `SPARK_LUMEN_RUNTIME` to its `target/release` folder. Release builds ignore it.
- Details are in [`docs/en/features/lumen-engine.md`](docs/en/features/lumen-engine.md).

## 12. Keep Settings "What's New" Up to Date
- Settings → **What's New** (`src/lib/components/settings/whats-new-registry.ts`) surfaces live interactive buttons/controls for new features so users discover them.
- Whenever a new user-facing setting or interactive feature is added, register an entry in `WHATS_NEW_ITEMS` with `addedIn` set to the release version (reusing the real live store/command and existing i18n keys whenever possible) in the same change.
- If a release intentionally ships with no new interactive controls (e.g. a bugfix-only release), add its base version to `WHATS_NEW_NO_CONTROLS_RELEASES`.
- `tests/whats-new-settings.test.mjs` enforces that the current version and every release in `changelog/` since `0.2.3` are covered.
