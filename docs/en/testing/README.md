# Platform test record

[Português](../../pt-BR/testing/README.md)

What has been tested on **Windows** and on **Linux**, organised by feature. It is a permanent record: each feature has one row, updated across versions ([Rule 10](../contributing/rules-and-standards.md#rule-10-platform-test-record)). A feature that is not here has an **unknown** status.

## Areas

- [Ad blocking](ad-blocking.md)
- [Privacy and security](privacy.md)
- [Tabs, windows and session](tabs-and-windows.md)
- [Browsing and pages](browsing.md)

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

The commit given is the one whose code was tested; the run was made just before it was created.

## Pending for a whole platform

### Linux

**Nothing on the branch `feat/adblock-independent-updates` has been compiled on Linux** (recorded on 2026-12-01).

- [ ] In `src-tauri`, `cargo clippy --all-targets` without errors or warnings. Code Windows does not compile that changed or depends on the changes: `commands/privacy.rs` (the refusal and page rebuild in `set_site_protection`), `window/content_factory.rs` (registration of the shield and fingerprinting scripts), `window/shield_policy.rs` (an empty module outside Windows) and `privacy/filter_lists.rs` (an import used only on Linux, the WebKit rules and the hook after a list update).
- [ ] `cargo test --lib` and, at the root, `npm test`.
- [ ] Build the test application with `npm run test:native:build`. Running the [native suite on Linux](../contributing/native-tests.md) has not been validated yet. The scenarios of each feature are in the areas; run one with `npm run test:native -- --case <name>`. If one fails only because the script assumes how one engine behaves, record that before concluding that the feature failed.
- [ ] Before releasing 0.1.9, check the fixes the changelog does not limit to Windows (fingerprinting in frames and other tabs kept). If they do not hold on Linux, fix them or name the platform in the text.

### Windows

- [ ] The 0.1.9 work has not been tested on a release build or the installer.
