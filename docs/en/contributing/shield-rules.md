# Shield rules (maintainers)

[Português](../../pt-BR/contributing/shield-rules.md)

How to change the [shield rules](../features/shield-rules.md) and how Spark reads them.

## Where they live

In [TonhoStudios/spark-filters](https://github.com/TonhoStudios/spark-filters), linked here as a git submodule at [`tools/spark-filters`](../../../tools/spark-filters). Its README explains every field and check.

- Clone with `git clone --recurse-submodules`, or run `git submodule update --init`.
- Spark builds without the submodule: CI and the packages do not fetch it.

## Changing a rule

1. Edit `rules/shield.json` in `tools/spark-filters`. Check it with `scripts/check-rules.sh rules/shield.json` (needs `jq`).
2. Commit and push **in spark-filters**, to `main` or through a pull request (pull requests run the check only).
3. The **Publish rules** workflow checks the rules, signs them with the `FILTERS_SIGNING_KEY` secret, raises the serial and commits `published/shield.json`.
4. Spark installations pick it up within 6 hours. Bring the new commit into this repository with `git submodule update --remote tools/spark-filters`.

A rule that needs a newer Spark (because a script learned something new) must raise `min_spark` in the same change. Older versions then keep the rules they have.

## How Spark uses them

The code is in [`src-tauri/src/privacy/shield_rules/`](../../../src-tauri/src/privacy/shield_rules/mod.rs):

- `PUBLIC_KEYS` holds the public half of the spark-filters key. Signatures are checked by `crate::security::signed`, shared with FFmpeg's manifest but with a different key.
- `bundled.json` is a copy of `published/shield.json` built into Spark. Its serial is the lowest Spark accepts.
- `check` repeats every check of `scripts/check-rules.sh`. Keep the two the same.
- `current()` returns the rules in use. `adblock_engine::should_block_url` reads it on every check. `build_content_shield_script_with_exceptions` and `auto_skip::initializer` write it into the page scripts when a web view is created.
- `start_updates` checks `published/shield.json` on GitHub 2 minutes after start-up and every 6 hours.

When a Spark release is prepared, copy the current `published/shield.json` into `src-tauri/src/privacy/shield_rules/bundled.json`. When the submodule is checked out, `tests/shield-rules.test.mjs` fails while the copy is older. The Rust test `the_bundled_rules_are_signed_and_valid` checks the copy, and the ignored `downloads_and_verifies_the_published_rules` checks the published file (`cargo test --lib published_rules -- --ignored`).

## The signing key

- The private key is the `FILTERS_SIGNING_KEY` secret of the `signing` environment of spark-filters, which only workflows running from `main` can read. The workflow checks it against the public key before signing. The maintainer keeps a copy offline, outside every repository.
- It is a different key from spark-tools': a leaked rules key can change what the shield hides or blocks, but can never authorize a program.
- To replace the key, add the new public key to `PUBLIC_KEYS` and release Spark first. Only then change the secret and `keys/signing-key.pub.pem` in spark-filters.
