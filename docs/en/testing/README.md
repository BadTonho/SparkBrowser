# Platform test record

[Português](../../pt-BR/testing/README.md)

What has been tested on **Windows** and on **Linux**, organised by feature. It is a permanent record: each feature has one row, updated across versions ([Rule 10](../contributing/rules-and-standards.md#rule-10-platform-test-record)). A feature that is not here has an **unknown** status.

## Areas

- [Ad blocking](ad-blocking.md)
- [Privacy and security](privacy.md)
- [Tabs, windows and session](tabs-and-windows.md)
- [Browsing and pages](browsing.md)
- [Extensions](extensions.md)

Open issues found during testing, until they are fixed: [split view can reopen with the wrong pane focused](open-issues/split-view-focus-after-restart.md).

The Linux checklist of version 0.1.7 is kept as history in [`testes-linux.md`](../../../testes-linux.md) (in Portuguese). What it covers has not been brought into this record yet.

## Marks

| Mark | Meaning |
|---|---|
| ✅ | **Tested:** the behaviour described in the row was verified on that system |
| 🟡 | **Partial:** only part was verified; the details say what is missing |
| ❌ | **Failed:** it was tested and did not work |
| ⬜ | **Not tested** |
| ➖ | **Not applicable:** by its nature the feature does not exist on that system. Something that is only still to be done is not ➖ |

The version next to a mark is that of the last test. For a test made during development, it is the version in progress in the [changelog](../../../changelog/README.md).

## How to update

1. **New feature:** add a row to its area.
2. **Improvement or fix:** update the row of the feature. Add another only if there is none.
3. **In the same change as the code,** in both languages.
4. **Changed code:** on the affected systems where the change was not tested, the mark goes back to ⬜ or 🟡. The earlier result stays in the Git history.
5. **Test made later:** update the mark, even without a code change.
6. **Without an observed result, do not mark as tested.** Building is not testing, and a test that simulates the system or covers only a part is 🟡 at most.

Each test recorded in the details states the **date, version, commit and environment**, and how it was done.

## Environments used

| Name | Description |
|---|---|
| **W-native** | Windows 11 Pro 10.0.26300, the isolated native-test application (`fast` build, less optimised than a release one) on the real WebView2. The runs did not record the WebView2 version; the one installed on the machine on 1 December 2026 was 158.0.4370.45. The installer was not tested. |
| **W-auto** | Rust (`cargo test --lib`) and JavaScript (`npm test`) tests on the same Windows, without opening the application |

Each entry identifies the commit whose code was tested.

## Automated validation for 0.1.9

On 2026-12-02, [GitHub Actions](https://github.com/BadTonho/SparkBrowser/actions/runs/46979175030) passed for commit `51d15cc`. The checkout still reported version 0.1.8.

| Windows | Linux |
|---|---|
| `windows-latest`, Node 22 and stable Rust. JavaScript and Rust tests, Svelte checks, frontend build, rustfmt, architecture and repository security checks, and Clippy passed. | `ubuntu-22.04`, Node 22 and stable Rust. JavaScript and Rust tests, Svelte checks, frontend build, rustfmt, architecture and repository security checks passed. |

On the same date and commit, local Windows 11 build 26300 (Node 24.18.0, Cargo 1.100.1) passed 658 JavaScript and 623 standard Rust tests, the Svelte checks, the frontend build, rustfmt, Clippy, and the architecture and repository security checks. Five opt-in Rust tests also passed, including the signature checks on existing isolated NSIS fixtures. The opt-in test that overwrites the Windows clipboard remains pending.

## Native regression on Windows

On 2026-12-02, for 0.1.9 in development at commit `51d15cc`, `npm run test:native:build` and `npm run test:native` used the release-profile isolated app on Windows 11 build 26300 with WebView2 158.0.4370.45. Of 79 entries in the WebDriver report, 74 passed on Windows, three failed, and the two Linux-only scenarios returned without exercising their feature.

| Scenario | Full run | Isolated rerun |
|---|---|---|
| `autofill` | Timed out waiting for the card number after selecting the suggestion. | Timed out waiting for the login to fill. A diagnostic run passed after adding 180 ms before WebDriver clicks, indicating click timing sensitivity. |
| `downloads-popover` | The test window did not receive foreground focus. | Same focus failure. |
| `tab-docking` | Timed out waiting for the tab to dock on the right. | Same timeout. |

On 2026-12-02, the `fast` test build from the working tree on `51d15cc` ran on the same Windows and WebView2 versions. The full rerun passed 76 Windows scenarios, including `autofill` and `tab-docking`. Two scenarios apply only to Linux. `downloads-popover` hit a foreground focus error after minimization. The final version of that scenario checked the native minimize and restore states and waited for both split panes to report visibility. It passed in two consecutive isolated runs on the same build. The working tree passed 659 JavaScript and 623 standard Rust tests.

## Validation on Linux for 0.2.0

2026-12-05, 0.2.0 in development, Fedora 45 KDE Plasma on Wayland (the version in the files is still 0.1.9).

- `npm run validate` passed on local changes over `6c23732` (the Clippy fixes): 711 JavaScript and 689 Rust tests (6 ignored), Svelte checks, rustfmt, Clippy, frontend build and repository security check.
- On `6c23732`, before those fixes (which only add `cfg` attributes and narrow one visibility), `npm run test:native:build` and `npm run test:native:critical` passed all seven critical scenarios with WebKitWebDriver. The rest of the native suite was not run.
- The Clippy fixes were later compiled on Windows (see [Validation on Windows for 0.2.0](#validation-on-windows-for-020)).

## Validation on Windows for 0.2.0

2026-12-05, 0.2.0 in development (the version in the files is still 0.1.9), local changes over `d865aff` (the unused import below), Windows 11 build 26300, WebView2 158.0.4370.61, Node 24.18.0, Cargo 1.100.1.

- On `d865aff` without changes, Clippy failed on an unused `LogicalSize` import in `tab_hover_card/surface.rs`, a file Linux does not compile. The import was removed.
- `npm run validate -- --native` then passed: 711 JavaScript and 702 Rust tests (10 ignored), Svelte checks, rustfmt, Clippy, frontend build, repository security check, release-profile isolated build and the whole native suite. All 82 scenarios reported success; `media-linux` and `keyboard-linux` apply only to Linux and exercise nothing here.
- `npm run test:native:youtube` passed (about 30 FPS in both samples, no source transitions).
- `npm run test:native:auto-skip:youtube` ran, but no skippable advertisement appeared: a real skip was **not** observed.
- `npm audit` found no vulnerabilities; `cargo audit --no-fetch` finished with four allowed warnings.
- **Missing:** manual checks, the packaged application and installer, and `test:updater:build`. The marks in the area files were not revised from this run.

## Validation on Windows for 0.2.2

2026-12-10, 0.2.2 in development (the version in the files is 0.2.2-beta.1), working tree on `a4aee95`, Windows 11 build 26300, WebView2 158.0.4370.61, Node 24.18.0.

- On `a4aee95` without changes: 836 JavaScript and 751 Rust tests (13 ignored), Svelte checks, rustfmt, Clippy, frontend build, architecture and repository security checks passed. The release-profile isolated build took about 18 minutes; 81 of the 85 native scenarios passed. `new-tab` and `new-tab-widgets` still drove the Spotify Client ID form that was removed, `privacy` did not fill in the shield rules of the Auto skip script, and `window-restore` could not quit with two windows open after closing the first window started closing only it.
- A first full run failed every scenario at once: the harness compared the test binary path with the working folder case-sensitively, and the folder started with `d:\`. This was fixed in `tests/native/test-binary.mjs`.
- Fixed in the same change: the tests above, **Quit Spark** (so that every window can be kept when quitting), the Spotify sidebar switch that was never saved (found by the rewritten `new-tab-widgets`), and a `parallel` isolated build (release optimizations with 16 codegen units, about 7 minutes instead of 18).
- With those changes: 844 JavaScript and 751 Rust tests (13 ignored), Svelte checks, rustfmt and Clippy passed. On the `parallel` build, 83 of the 85 native scenarios passed in the full run; the other two, `new-tab` and `new-tab-widgets`, failed on a step of the new Spotify test and passed in isolated runs on the same binary after the test was corrected. `media-linux` and `keyboard-linux` apply only to Linux and exercise nothing here.
- Intermittent in one full run and passing in isolated reruns on the same binary: `autofill` (timed out waiting for the card number) and `caret-browsing` (the real pointer input did not reach the test window).
- Then on the release-profile build (about 20 minutes to build): 83 of the 85 native scenarios passed in the full run. `error-card` (the first scenario, timed out opening the external report form) passed in an isolated rerun on the same binary. `privacy` timed out closing the quick settings, as it did in the full release-profile run on `a4aee95` before any change; it passed in three isolated reruns on the same binary. It only fails within the whole suite so far, and the cause is not known.
- **Missing:** manual checks, the packaged application and installer, and Linux.

## Pending for a whole platform

### Linux

- [x] `cargo clippy --all-targets` without errors or warnings (2026-12-05, see [Validation on Linux for 0.2.0](#validation-on-linux-for-020)).
- [ ] Run the whole [native suite on Linux](../contributing/native-tests.md). The build and the critical scenarios passed on 2026-12-05. The scenarios of each feature are in the areas; run one with `npm run test:native -- --case <name>`. If one fails only because the script assumes how one engine behaves, record that before concluding that the feature failed.
- [ ] Before releasing 0.2.3, check the fixes and optimizations the changelog does not limit to Windows (including cached WebKit content rules, fingerprinting in frames, and preserved tabs). If they do not hold on Linux, fix them or name the platform in the text.

### Windows

- [ ] Test the packaged 0.2.3 application and its production installer.
