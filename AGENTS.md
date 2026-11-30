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
- **Testing Flexibility:** Executing automated/native tests on both operating systems simultaneously is **not mandatory** for each development run or environment.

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
