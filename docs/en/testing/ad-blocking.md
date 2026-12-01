# Tests: ad blocking

[Português](../../pt-BR/testing/ad-blocking.md) · [Index, marks and environments](README.md)

| Feature | Windows | Linux |
|---|---|---|
| [Network blocking by the lists and the shield exception](#network-blocking-by-the-lists-and-the-shield-exception) | ✅ 0.1.9 | ⬜ |
| [List updates, one by one and retried](#list-updates) | 🟡 0.1.9 | ⬜ |
| [YouTube ad removal](#youtube-ad-removal) | 🟡 0.1.9 | ⬜ |
| [Scriptlet injection prototype (test app only)](#scriptlet-injection-prototype) | ✅ 0.1.9 | ⬜ |

## Network blocking by the lists and the shield exception

- **How to test:** the `filter-lists` scenario.
- **Windows:** 2026-12-01, 0.1.9, commit `4e2394b`, W-native. A script covered by EasyList did not reach the test server; with the site exception it loaded, and the exception stayed after a restart.
- **Linux:** there the scenario does not check that the script is blocked, only the exception and its persistence. Check the blocking by hand.

## List updates

Each list falls due and is updated on its own; failures are retried after 5 min, 15 min, 1 h and then every 4 h.

- **How to test:** the Rust `filter_lists` tests; in the app, start offline with the lists due, check in the [error log](../features/error-log.md) which list failed, reconnect and wait for the new attempt.
- **Windows:** 2026-12-01, 0.1.9, commit `67ba5b4`, W-auto: simulated downloads, including one failing list, an invalid list, the old cache and the sequence of waits. The Rust tests passed again on commit `4e2394b`.
- **Missing:** a real network and no connection with the app open.
- **Linux:** besides the above, check that an ad is still blocked in a page opened after the lists update (the WebKit rules are rebuilt).

## YouTube ad removal

- **How to test:** `tests/youtube-ads.test.mjs`; in the app, watch videos with the shield on and off.
- **Windows:** 2026-12-01, 0.1.9, commit `4e2394b`, W-auto: passed on a **simulated** page.
- **Missing:** checking on the real YouTube whether ads are blocked. No test of this date shows that.

## Scriptlet injection prototype

Users do not get it. See the [study](../roadmap/scriptlet-feasibility.md).

- **How to test:** the `scriptlet-injection` scenario and `node tools/testing/scriptlet-youtube.mjs`.
- **Windows:** 2026-12-01, 0.1.9, W-native. `scriptlet-injection` on commit `4e2394b`: before the page's first script, navigations, a strict security policy and frames. YouTube on commit `6ff76d5`: before the page's scripts and kept through in-page navigation. It does not show that ads are blocked.
- **Missing:** sandboxed frames.
- **Linux:** the script expects the same-origin frame to be reached through its blank document (`complete`), a behaviour seen in WebView2.
