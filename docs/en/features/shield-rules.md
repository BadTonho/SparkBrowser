# Shield rules

[Português](../../pt-BR/features/shield-rules.md)

The shield's own rules can be fixed without a new Spark release. When YouTube renames an ad field or a button, or an ad network appears, the fix is published as data and reaches Spark within a few hours.

## What the rules contain

| Rules | Used by |
|-------|---------|
| Blocked hosts (ad and tracking networks) | Spark's own checks of navigations and downloads, and the request filter inside pages |
| Elements hidden on every site | The shield's style sheet |
| YouTube: fields removed from the player's data, ad boxes hidden | [YouTube ad removal](../testing/ad-blocking.md#youtube-ad-removal) |
| YouTube: skip buttons, ad classes of the player, ad markers | [Auto skip ads](auto-skip-ads.md) |

The filter lists (EasyList, EasyPrivacy and NoCoin) are separate and already update by themselves every day.

The rules are **data, not code**. The scripts that use them are built into Spark, so a rule can only change what is hidden or blocked, never run anything in a page.

## Where they come from

The rules are published by the [spark-filters](https://github.com/TonhoStudios/spark-filters) repository and signed with its own key, which is not the key that signs [FFmpeg](ffmpeg.md). Spark uses a published file only when:

- its signature matches the key built into Spark;
- every rule passes Spark's checks: host names with at least one dot, selectors that cannot end their CSS rule or start another, plain names for fields and classes;
- its serial is higher than the rules in use, so older rules are never taken back;
- this Spark is at least the version the rules ask for (`min_spark`).

When one check fails, the whole file is refused and the current rules stay.

## When they apply

- Spark starts with the rules built into it, or with newer rules downloaded in an earlier run.
- Two minutes after start-up and then every 6 hours, Spark checks for newer rules (every 30 minutes after a failure).
- New rules apply at once to Spark's own checks. Pages opened afterwards get the new page rules. Pages already open keep the rules they started with until they are reloaded.
- Downloaded rules are kept as `filter-lists/shield-rules.json` in Spark's data folder.

Each selector is its own CSS rule, so a selector the web engine does not understand only drops itself. The skip and marker selectors are tested in the page first, and one the engine rejects is left out.

## Errors

Failures are written to the [error log](error-log.md) under `shield-rules`: a download that failed, a file that was refused and why, or rules that need a newer Spark.

Maintainers: how to change and publish the rules is in [Shield rules (maintainers)](../contributing/shield-rules.md).
