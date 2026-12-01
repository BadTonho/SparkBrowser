# Study: can Spark run filter list scriptlets?

[Português](../../pt-BR/roadmap/scriptlet-feasibility.md)

Done on 1 December 2026, as step 2 of [ad blocking updates independent from app releases](independent-adblock-updates.md). Nothing here is implemented.

**Result: technically feasible with the engine in use, as far as tested. The licence has to be decided before uBlock Origin's scriptlets are used, and injection into real pages is still unproven.**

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

Not tested on a real page.

- **Windows:** WebView2 [documents](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2#addscripttoexecuteondocumentcreated) that the script runs after the global object is created and before the page's own scripts, in top-level documents and child frames. The registration is asynchronous and must be waited for. What was read does not say whether a script added during a navigation applies to that navigation.
- **Linux:** a WebKitGTK [user script](https://webkitgtk.org/reference/webkit2gtk/stable/ctor.UserScript.new.html) can be limited by address with an allow list. It takes the injection time and the frames as parameters; when it runs and how it behaves in frames still have to be confirmed in practice.

**Suggested first version: YouTube only.** Prepare the scripts when the tab is created, with a check of the domain inside them. On Windows, tabs [start blank](../../../src-tauri/src/window/content_factory.rs) before opening the site, which helps. New lists would apply to new tabs. Covering **every site** is the hard part, because the scripts change with the address; no approach for it was tested.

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

Prototype the injection in the app with a test scriptlet written by the project, to check that it runs before the page, including while moving around YouTube and in child frames. This does not depend on the licence decision. It can start on Windows, but the feature must also work on Linux before release.
