# Study: can Spark run filter list scriptlets?

[Português](../../pt-BR/roadmap/scriptlet-feasibility.md)

Done on 1 December 2026, as step 2 of [ad blocking updates independent from app releases](independent-adblock-updates.md). Users get nothing of this yet: only a test prototype of the injection exists.

**Result: technically feasible with the engine in use, as far as tested. The licence has to be decided before uBlock Origin's scriptlets are used. Injection into real pages worked on Windows for a fixed set of sites.**

## 1. Where the code comes from, and its licence

| Source | Contents | Licence |
|---|---|---|
| [uBlock Origin](https://github.com/gorhill/uBlock/tree/master/src/js/resources) | The generic scriptlets | **GPL-3.0**: all 32 `.js` files of the scriptlet folder mention the GPL |
| [brave/adblock-resources](https://github.com/brave/adblock-resources) | 34 prebuilt resources in `dist/resources.json` | Repository under MPL-2.0, with files that name other licences, such as MIT and BSD |

- **Brave's resources are not enough on their own:** five scriptlets the lists use were looked up (`set-constant`, `json-prune`, `abort-on-property-read`, `no-fetch-if`, `trusted-set-local-storage-item`) and none is there.
- [Brave's packager](https://github.com/brave/brave-core-crx-packager/blob/master/lib/adBlockRustUtils.js) joins uBlock Origin's redirect resources, Brave's resources and uBlock Origin's scriptlets.
- uBlock Origin's scriptlets are now JavaScript modules. The packager imports them with Node to turn each function into a resource. The `resource-assembler` feature of `adblock-rust` reads the older line-based scriptlet format.
- Spark is [Apache-2.0](../../../LICENSE), and the [acknowledgements](../legal/acknowledgements.md) state that no dependency requires GPL.

## 2. Does the engine understand the rules?

A throwaway prototype, outside the repository, loaded the real lists into `adblock` 0.13.5. The scriptlets were **empty functions written for the test**, so no downloaded code ran. Names starting with `trusted-` were marked as restricted; the permissions of the real scriptlets may differ.

Calls generated for `www.youtube.com` from uBlock Origin's `quick-fixes`:

| Setup | Calls |
|---|---|
| No resources, as Spark is today | 0 |
| List without special permission | 9 |
| List marked as trusted | **25** |

Yes, in this test: the rules are parsed, matched to the address and gated by permission. It does **not** show that ads are blocked.

Two problems found:

- **`!#if` is ignored:** the engine loaded rules from both sides of a condition. Spark would have to filter these blocks, or it gets rules meant for other environments. `quick-fixes` had 13 of them.
- **`$redirect` without a substitute:** the resource is blocked and nothing is served in its place.

## 3. Can the scripts run before the page's own?

**Yes on Windows, in the injection prototype.** Linux is untested.

The prototype ([`scriptlet_prototype.rs`](../../../src-tauri/src/privacy/scriptlet_prototype.rs)) takes the path a real feature would: rules and a test scriptlet **written by the project** go through `adblock-rust`, each result gets a check of the site, and the whole is registered when a tab is created, in all frames. It is active only in the isolated native-test application; the normal application injects nothing. It does not follow the shield switch or the site exceptions.

Run on 1 December 2026 against the real WebView2, on loopback pages (`npm run test:native -- --case scriptlet-injection`, passed in all four runs with the final site check):

| Case | Result |
|---|---|
| First navigation of a new tab, later navigation, reload | Ran before the page's first script, once |
| Back | In place before the page's first script |
| Navigation inside the page (`history.pushState`) | Stayed in place, not run again |
| Strict content security policy (nonce only) | Ran |
| Frame of the same origin | Ran, after the fix below |
| Frame of a site without rules | Did not run |
| Frame of a site with rules inside a site without them | Ran only in that frame |
| Blank frame read in the same task that creates it | Already covered |

On YouTube, over the network (`node tools/testing/scriptlet-youtube.mjs`): it ran while the document was loading, with no page script in it yet and before the page set its player data. Its change was still in place after the page loaded and after a navigation inside the page, without running again. This does **not** show that ads are blocked.

What the prototype taught:

- **A site check on `location.hostname` misses same-origin frames.** WebView2 ran the scripts only on the frame's first, blank document, which has no host name; the real document kept the same window and the scripts did not run on it again. The check now falls back to the host of the inherited origin (`self.origin`). Sandboxed frames, whose origin is opaque, were not tested.
- **The same gap existed in the product:** the [fingerprinting protection](../features/tracking-protection.md#fingerprinting-protection) gave up when there was no host name. A later test confirmed that frames were left unprotected, and it was fixed with the same inherited-origin check, now [shared](../../../src-tauri/src/privacy/frame_host.rs).
- **Existing protections already change what scriptlets change.** On YouTube, Spark's [own ad removal](../../../src-tauri/src/privacy/youtube_ads.js) runs first, defines `ytInitialPlayerResponse` and wraps `JSON.parse`. Real scriptlets acting on the same things have to be tested together with it, or replace it.
- A click on YouTube's logo made before its app was running loaded a new document; the script ran again there, as expected for a new document.

Still open:

- **Linux:** the same code is compiled there, but nothing was run. WebKitGTK may treat frames differently, and a user script can be limited by address with an [allow list](https://webkitgtk.org/reference/webkit2gtk/stable/ctor.UserScript.new.html).
- **Every site:** the prototype covers a fixed set of sites known when the tab is created. The scripts of all sites cannot be chosen that way, and no other approach was tested.
- **Updates:** new rules would apply to new tabs. Replacing the script of open tabs was not tested.

## 4. How to limit the risk

- Give the `trusted` permission only to chosen sources. The engine sets it per list.
- **Review and pin the version** of the scriptlet code, and ship it in a signed package.
- Rules can update automatically, but trusted rules can also change a page a lot: whoever controls those lists gets that power.

## Open decision: licence

This is not legal advice. Someone who knows software licences should be consulted before option A or B.

| Option | Advantage | Problem |
|---|---|---|
| **A.** Ship uBlock Origin's scriptlets in the app | Reuses their work | Brings GPL obligations, and the distributed app may have to follow GPL-3.0 |
| **B.** Download them from a separate GPL package | Keeps the code out of the installer | Does not guarantee the app is free of the obligations; needs assessment |
| **C.** Write Spark's own scriptlets | Spark chooses the licence, as long as their code is not copied | More maintenance, and every new scriptlet is Spark's work |

For the YouTube rules of `quick-fixes`, option C means **10 scriptlet names in 26 rules**, 17 of them `trusted-*`. Other lists may need more, and reproducing the behaviour may be laborious.

## Next step

Decide the licence (A, B or C) and plan the real feature: it must follow the shield switch and the site exceptions, filter `!#if` blocks and work together with the YouTube removal Spark already has. The two injection checks are [pending on Linux](../testing/ad-blocking.md#scriptlet-injection-prototype), which does not block the work ([Rule 6](../contributing/rules-and-standards.md#rule-6-dual-platform-support-windows--linux)).
