# 🛡️ Project Rules & Engineering Standards

> 🌍 **Language:** **English** | [Português (pt-BR)](../../pt-BR/contributing/rules-and-standards.md)

To maintain a high-quality, secure, and scalable open-source project, all contributors and automated agents must follow these eleven core rules:

---

## Rule 1: Zero Sensitive Data in Version Control
- **Never upload or commit sensitive files** to GitHub (including `.env`, API keys, private keys, certificates, credentials, or local `.db`/`.sqlite` user files).
- **Mandatory End-of-Process Audit:** At the end of every development task and prior to any commit, verify `git status`, `git diff`, and `.gitignore` to ensure zero sensitive data exposure.

## Rule 2: Impeccable Project Organization
- Keep the directory tree clean, modular, and intuitive at all times.
- Create dedicated folders and split files whenever necessary so each module has a single, clear responsibility.

## Rule 3: Modular & Well-Structured Documentation
- Never let documentation become a single cluttered file.
- Organize documentation into logical subdirectories (`architecture/`, `features/`, `roadmap/`, `contributing/`) and keep every topic concise and up to date.

## Rule 4: Bilingual Documentation (English Primary + Portuguese Translation)
- **English (`docs/en/` and root `README.md`)** is the primary documentation language.
- **Portuguese (`docs/pt-BR/`)** must always be maintained in parallel, mirroring the exact folder and file structure of `docs/en/`.

## Rule 5: Strict User Authorization (No Unprompted Actions)
- **Never start coding, modifying files, or taking actions without an explicit request from the user.**
- When the user asks a question, clarify or answer directly. Never preemptively edit codebase files unless explicitly requested.

## Rule 6: Dual Platform Support (Windows & Linux)
- The application must support and run seamlessly on both **Windows** and **Linux**.
- Architecture choices and implementations must preserve cross-platform compatibility across both operating systems (using conditional compilation `#[cfg(...)]` or platform abstractions where appropriate).
- **Platforms never block development:** a feature or fix may be designed, developed, committed and merged without having been built or tested on the other operating system, and may work on one of them first. What is platform-specific must not stop the other one from building or running.
- **Testing Flexibility:** Executing automated/native tests on both operating systems simultaneously is **not mandatory** for each development run or environment.
- **Record what is pending:** whatever has not been verified or is still missing on a platform is recorded in the platform test record ([Rule 10](#rule-10-platform-test-record)). Never present it as tested.

## Rule 7: Changelog for Every Release
- Version **0.1.0** is the initial release and has **no changelog**. Every later version must have one.
- Changelogs live in the root `changelog/` folder, **one subfolder per version** named exactly like the version (for example `changelog/0.2.0/`). Each subfolder contains one file per language: `en.md` (English) and `pt-BR.md` (Portuguese), kept in sync.
- Every changelog is split into three categories, in this order: **New features**, **Improvements** and **Fixes** (`Novas funcionalidades`, `Melhorias` and `Correções` in Portuguese). Omit a category that has no entries.
- **Keep the changelog up to date as you work:** any change a user can notice (new behavior, better behavior or a bug fix) must add an entry to the changelog of the version in progress, in both languages, in the same change. Changelogs of already released versions are never rewritten.
- The format, writing guidelines and an example are in the [changelog guide](./changelog.md).

## Rule 8: Error Log with Four Levels (Nothing Fails Silently)
- Every failure, in Rust and in the interface, must be written to the local error log (`logs/spark-errors.log` in the data directory) with one of four levels: **Critical**, **Error**, **Warning**, **Info**.
- Never discard an error silently: use `crate::error_log::ignored(result)` instead of `let _ = result;` in Rust, and `logIgnored` instead of an empty `.catch(() => {})` in the interface.
- Details are in [error log](../features/error-log.md).

## Rule 9: Failure Isolation (One Feature Must Not Take Down the App)
- A failure in one feature must stay in that feature. Serious failures may still close the application; ordinary ones must not freeze or crash it.
- Everything the interface thread runs goes through `src-tauri/src/isolate.rs`; never call the unprotected versions.
- **Never hold a lock while waiting for the interface thread** (getters of windows and web views, and creating them). Waiting for work sent to that thread always has a time limit.
- `tests/isolation.test.mjs` and `tests/freeze-prevention.test.mjs` enforce these and must not be weakened; a new exception needs a written reason.
- Details are in [failure isolation](../features/failure-isolation.md).

## Rule 10: Platform Test Record
- Every **new feature, improvement and fix** records in the same change, in both languages, where it has been tested: **Windows** and **Linux**, side by side, in [`docs/en/testing/`](../testing/README.md). The record is permanent and organised by feature, not by version: one row per feature, updated over time. Changes that do not affect behaviour need no row.
- Marks: ✅ tested, 🟡 partial (say what is missing), ❌ failed, ⬜ not tested, ➖ not applicable (never for something only still to be done). Next to a mark goes the version of the last test, and each recorded test states the date, version, commit, environment and how it was done.
- **Never mark as tested without an observed result.** Building is not testing, and a simulated or partial test is 🟡 at most.
- When code changes, the mark of an affected system where the change was not tested goes back to ⬜ or 🟡. A test made later updates the mark, even without a code change.

## Rule 11: Lumen Stays Outside Spark
- The secondary **Lumen** web engine (`TonhoStudios/lumen`) is a separate program that Spark downloads from its signed GitHub releases. Never add a `lumen-*` crate to `src-tauri/Cargo.toml` or `Cargo.lock`, and never put Lumen in the installers.
- WebView2 (Windows) and WebKitGTK (Linux) remain the main engines and must work normally without Lumen.
- Details are in [Lumen engine](../features/lumen-engine.md).
