# Ad blocking updates independent from app releases (planned)

[Português](../../pt-BR/roadmap/independent-adblock-updates.md)

Status: idea under study, recorded on 1 December 2026. In the [suggested order](#suggested-order), step 1 is implemented and the study of step 2 is done.

Goal: fix ad blocking faster than Spark itself is released. The engine ships with the app; the rules should be downloadable at any time.

## Where Spark stands

| Part | Updates without a release? |
|---|---|
| EasyList, EasyPrivacy and NoCoin, including element-hiding rules | **Yes**, each one 24 hours after its last download ([updates.rs](../../../src-tauri/src/privacy/filter_lists/updates.rs)) |
| List addresses and number of lists | No, fixed in the code |
| `youtube_ads.js`, `content_shield.js` and auto skip | No, embedded with `include_str!` |
| `BLOCKED_DOMAINS` | No |
| `adblock-rust` engine | No |

YouTube is likely the most pressing part: it changes often, and today every fix needs a new Spark version. See [tracking protections](../features/tracking-protection.md).

## Proposal: a separate protection package

A repository of its own (for example `spark-adblock`), versioned and published independently, that the app checks every few hours. It can be served by GitHub Releases or Pages, and would hold:

- **A manifest:** package version, minimum app version and the hash of each file.
- **The fixes:** the YouTube script, auto skip, blocked domains and Spark's own rules for urgent fixes.
- **List configuration:** the addresses, so a list can be changed or added without a release.

### Security requirements

Downloading rules is far less risky than **downloading JavaScript** that runs inside users' pages. Whoever takes over the repository could inject code into signed-in sites.

1. **Sign the package** (Ed25519/minisign). The public key ships in the app; the private key stays outside the repository and preferably outside CI. HTTPS and hashes alone do not help if the publisher is compromised.
2. **Refuse downgrades:** never accept a package older than the installed one, even when signed.
3. **Keep a fallback:** validate everything before swapping; on failure keep the last good or the bundled version, as the filter lists already do.
4. **Allow rollback:** publish the old content again under a higher version number.
5. Download and validation failures go to the [error log](../features/error-log.md) and must not take down the rest of the app.

### Alternative: scriptlets

Instead of downloading Spark's own scripts, the app can embed a **scriptlet library** and let `##+js(...)` rules choose which one to run and with which parameters. `adblock-rust` supports this; Spark does not use it yet. This brings in fixes the community publishes in filter lists, but:

- a new or changed scriptlet still needs the library to be updated;
- the licence of uBlock Origin's scriptlets (GPL) has to be checked for compatibility;
- giving third-party lists access to scriptlets means deciding which ones to trust;
- not every uBlock Origin fix would work in the system web views.

## Brave's public repositories

Checked on 1 December 2026. GitHub shows all three as MPL-2.0 (of the licence files, only the one of `adblock-lists` was opened, and it is MPL 2.0).

| Repository | Contents | For Spark |
|---|---|---|
| [adblock-rust](https://github.com/brave/adblock-rust) | The blocking engine | **Already used** (`adblock = "0.13.5"`) |
| [adblock-lists](https://github.com/brave/adblock-lists) | Brave's own lists, such as `brave-unbreak` (mainly fixes for broken sites), `brave-specific` and `brave-firstparty` | Can be downloaded and updated without a release |
| [adblock-resources](https://github.com/brave/adblock-resources) | Scriptlets, engine resources and the [list catalog](https://github.com/brave/adblock-resources/blob/master/filter_lists/list_catalog.json) | The missing piece for scriptlets |

Brave does not rely only on its own lists: the catalog gathers sources such as EasyList, uBlock Origin and AdGuard, and Brave's lists complement them.

### What can be reused

- **The architecture:** a catalog says which lists to download, from where, which are on by default and what permission each has to use scriptlets (`permission_mask`). A good model for the manifest above.
- **The lists:** the simplest to download, with limits described in the [analysis](#analysis-of-the-list-files).
- **The scriptlets:** the README says `pnpm build` writes a `resources.json` in the format `adblock-rust` reads. No published prebuilt file was confirmed.

### Cautions

- **Adding an address is not enough:** Spark accepts exactly three lists and requires an `[Adblock` header and a minimum number of rules (1,000 for the first two, 20 for the third). See the [analysis](#analysis-of-the-list-files).
- **Scriptlets need more than lists:** the app must load the resources into the engine and inject the result into pages before their own scripts, on Windows and Linux. Compatibility with the engine version in use still has to be tested.
- **Licences:** the MPL-2.0 of these repositories does not automatically cover the third-party lists in the catalog. The engine also accepts resources in uBlock Origin's format, and uBlock Origin is GPL-3.0. The resources folder was not opened to see what comes from there; check before distributing.
- **Servers:** Brave packages the lists as components for its own browser. The pages read state no terms allowing or forbidding other apps to use its update servers. Do not depend on them.
- **Control:** downloading straight from Brave's GitHub means a change or mistake there reaches Spark's users. Scriptlets are code, so review each version and ship it in Spark's signed package.
- **YouTube:** the Brave entries about YouTube that were confirmed deal mainly with Shorts, recommendations and distractions. Adding them does not guarantee that ads are blocked.

## Analysis of the list files

Files downloaded and read on 1 December 2026. Counts are approximate, from a text classification of the rules. The lists were **not** loaded into Spark's engine or tried on sites, and they change often.

| List | Rules | Network | Scriptlets | What it is |
|---|---|---|---|---|
| [`brave-unbreak.txt`](https://github.com/brave/adblock-lists/blob/master/brave-unbreak.txt) (root) | 899 | 443 (213 exceptions, 230 blocks) | **306 (34%)** | The main one. Despite its name, it also blocks |
| `brave-lists/brave-specific.txt` | 82 | 65 | 16 | Targeted adjustments |
| `brave-lists/brave-firstparty.txt` | about 4,260 | about 580 | 25 | Mostly element hiding |
| uBlock Origin [`quick-fixes.txt`](https://github.com/uBlockOrigin/uAssets/blob/master/filters/quick-fixes.txt) | about 372 | about 106 | **173 (47%)** | Urgent fixes; declares an 8-hour expiry |

- The `brave-unbreak.txt` with rules is the one at the **root**. The file of the same name under `brave-lists/` holds a single comment.
- Brave's catalog also downloads uBlock Origin's lists, `quick-fixes` among them. Brave's lists were made for that whole set, so some fixes may refer to blocking Spark does not have.
- **Spark would reject them:** among the Brave files analysed, only the root one starts with `[Adblock`. Its 443 network rules would pass the minimum of 20, not that of 1,000.
- **They could break sites:** some rules replace a blocked resource with a substitute (`$redirect`). Spark only asks the engine whether to block and serves no substitute, so a site would likely be left without the resource. Not tested.
- **YouTube:** the 6 YouTube rules in `brave-specific` are all scriptlets, and their names point to theater mode, navigation, playback speed and background play. The YouTube rules sampled in `brave-firstparty` mainly hide notices and surveys. In `quick-fixes`, 39 rules are about YouTube and **26 of them are scriptlets**, some `trusted-*`, which need special permission.

**Conclusion:** adding Brave's lists would bring a limited gain today, and nothing found shows they would help block YouTube ads. Without running scriptlets, Spark cannot use a large part of the YouTube fixes in `quick-fixes`.

## Suggested order

Revised on 1 December 2026, after the analysis above: the scriptlet study now comes before Brave's lists.

1. **Improve the current update (done):** a failed attempt is retried after 5 minutes, 15 minutes, 1 hour and then every 4 hours, and each list is updated on its own, so one unavailable source no longer holds back the others. See [tracking protections](../features/tracking-protection.md).
2. **Study whether scriptlets are feasible (done),** before writing the feature. See the [study and its results](scriptlet-feasibility.md): feasible with the engine as far as tested, and the injection prototype worked on Windows; the licence decision and Linux are still pending. The questions were:
   - where the code of each scriptlet comes from and under which licence, especially since uBlock Origin is GPL;
   - whether the `adblock-rust` version in use understands these rules, `trusted-*` included;
   - whether the scripts can be injected before the page's own, on Windows and Linux. The hard case is preparing the right script for each site on every navigation;
   - how to limit which lists may run code, since this raises the risk if a source is compromised.
3. **Depending on the study:** if feasible, add scriptlet support and then evaluate Brave's and uBlock Origin's lists, testing them on sites first. This includes accepting more than three lists, with their own validation, bundled copies with their notices, and `$redirect` handling. If not feasible, fixes come from Spark's signed package.
4. **Create the signed package with data only:** list configuration, domains and Spark's own fix rules. Low risk.
5. **Move YouTube details out of the binary:** keep the logic in the app and download only its configuration, such as the fields to remove (`adPlacements`, `adSlots`) and the selectors. If YouTube changes its technique, the script still needs an update.
6. **Evaluate remote JavaScript** only if the steps above are not enough.

## To decide

- When a new script version applies. The script is injected when a page is prepared, so applying it to new tabs or after a restart is simpler than replacing it in open pages.
