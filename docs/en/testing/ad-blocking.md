# Tests: ad blocking

[Português](../../pt-BR/testing/ad-blocking.md) · [Index, marks and environments](README.md)

| Feature | Windows | Linux |
|---|---|---|
| [Network blocking by the lists and the shield exception](#network-blocking-by-the-lists-and-the-shield-exception) | ✅ 0.1.9 | ⬜ |
| [List updates, one by one and retried](#list-updates) | 🟡 0.1.9 | 🟡 0.1.9 |
| [YouTube ad removal](#youtube-ad-removal) | 🟡 0.2.2 | ⬜ |
| [Shield rules: signed, checked and updated without a release](#shield-rules) | 🟡 0.2.2 | ⬜ |
| [Scriptlet injection prototype (test app only)](#scriptlet-injection-prototype) | ✅ 0.1.9 | ⬜ |

## Network blocking by the lists and the shield exception

- **How to test:** the `filter-lists` scenario.
- **Windows:** 2026-12-01, 0.1.9, commit `4e2394b`, W-native. A script covered by EasyList did not reach the test server; with the site exception it loaded, and the exception stayed after a restart.
- **Windows rerun:** 2026-12-02, 0.1.9 in development, commit `51d15cc`, Windows 11 build 26300 with WebView2 158.0.4370.45 and the release-profile isolated app. The `filter-lists` scenario passed.
- **Linux:** there the scenario does not check that the script is blocked, only the exception and its persistence. Check the blocking by hand.

## List updates

Each list falls due and is updated on its own; failures are retried after 5 min, 15 min, 1 h and then every 4 h.

- **How to test:** the Rust `filter_lists` tests; in the app, start offline with the lists due, check in the [error log](../features/error-log.md) which list failed, reconnect and wait for the new attempt.
- **Windows:** 2026-12-01, 0.1.9, commit `67ba5b4`, W-auto: simulated downloads, including one failing list, an invalid list, the old cache and the sequence of waits. The Rust tests passed again on commit `4e2394b`.
- **Missing:** a real network and no connection with the app open.
- **Linux:** 2026-12-02, 0.1.9 in development, commit `51d15cc`, Ubuntu 22.04 on GitHub Actions. The Rust suite passed with simulated list updates and retries. Testing remains pending with a real network and with a WebKitGTK page opened after a list update. [CI results](README.md#automated-validation-for-019)

## YouTube ad removal

- **How to test:** `tests/youtube-ads.test.mjs`; in the app, watch videos with the shield on and off.
- **Windows:** 2026-12-01, 0.1.9, commit `4e2394b`, W-auto: passed on a **simulated** page.
- **Linux:** 2026-12-02, 0.1.9 in development, commit `51d15cc`, Ubuntu 22.04 on GitHub Actions. The JavaScript tests passed on a simulated page. [CI results](README.md#automated-validation-for-019)
- **Windows, rules:** On `e1b9b1e` + working tree, 2026-12-08, 0.2.2 in development, Windows 11 build 26300, W-auto: the script now reads its lists from the [shield rules](#shield-rules), and the JavaScript tests passed again with the rules built into Spark on a simulated page.
- **Linux:** not tested since the script reads the shield rules.
- **Missing:** checking on the real YouTube whether ads are blocked. No test of this date shows that.

## Shield rules

The shield's own rules come signed from [spark-filters](https://github.com/TonhoStudios/spark-filters) ([Shield rules](../features/shield-rules.md)).

- **How to test:** the Rust `privacy::shield_rules` and `security::signed` tests, `tests/shield-rules.test.mjs`, and the ignored `downloads_and_verifies_the_published_rules`; in the app, publish a change and wait for the next check.
- **Windows:** 2026-12-08, 0.2.2 in development, commit `e1b9b1e` + working tree, Windows 11 build 26300, W-auto. `cargo clippy --all-targets` (0 warnings), the Rust suite and the JavaScript tests (824) passed. The tests accept signed rules and refuse another key, a changed payload, selectors that could end their CSS rule or import something, a bare top-level domain, names with spaces and rules for a newer Spark. The spark-filters workflow ([run of `9ade086`](https://github.com/TonhoStudios/spark-filters/actions)) checked, signed and committed serial 2, and the ignored test downloaded it from GitHub and verified it. **Not tested:** newer rules arriving while the app is open, a page opened after that, and the real YouTube.
- **Linux:** not tested.

## Scriptlet injection prototype

Users do not get it. See the [study](../roadmap/scriptlet-feasibility.md).

- **How to test:** the `scriptlet-injection` scenario and `node tools/testing/scriptlet-youtube.mjs`.
- **Windows:** 2026-12-01, 0.1.9, W-native. `scriptlet-injection` on commit `4e2394b`: before the page's first script, navigations, a strict security policy and frames. YouTube on commit `6ff76d5`: before the page's scripts and kept through in-page navigation. It does not show that ads are blocked.
- **Missing:** sandboxed frames.
- **Linux:** the script expects the same-origin frame to be reached through its blank document (`complete`), a behaviour seen in WebView2.
