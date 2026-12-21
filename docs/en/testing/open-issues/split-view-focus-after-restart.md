# Open issue: split view can reopen with the wrong pane focused

[Português](../../../pt-BR/testing/open-issues/split-view-focus-after-restart.md)

**Status:** open, cause not found. Not yet reproduced by hand.
**Found:** 2026-12-21, while validating the release after `0.2.4-beta.2`, on Windows.
**Affects:** Windows confirmed by the native test. Linux not tested.

## What happens

1. A workspace has three tabs: A, B and C.
2. Tab C is docked to the right, so A is on the left and C is on the right.
3. C, in the right pane, is the selected tab.
4. Spark is closed normally and opened again.

**Expected:** the split view comes back with C selected.
**Observed, intermittently:** the split view comes back, but A, in the left pane, is selected.

No tab, page or split layout is lost. Only which side has focus is restored wrongly.

## How it shows up

The native scenario `tab-docking` fails when it compares the split layout before and after the restart ([`tests/native/tab-docking.mjs`](../../../../tests/native/tab-docking.mjs), the `restart()` check after the vertical docking step):

```text
tab-docking: AssertionError [ERR_ASSERTION]: Expected values to be strictly deep-equal:
+   focused_tab_id: 'tab-1',
-   focused_tab_id: 'tab-3',
```

To run it: `node tools/testing/build-native.mjs`, then `node tools/testing/native-smoke.mjs --case tab-docking`.

## Evidence that it is a regression

The scenario file did not change between `v0.2.4-beta.2` and `99a4f892`. The application did.

| Build | `tab-docking` runs | Result |
|---|---|---|
| `v0.2.4-beta.2` (released) | 4 | 4 passed |
| `11537939` | 3 | 1 failed, 2 passed |
| `99a4f892` (main at the time) | 4 | 3 failed, 1 passed |

The tab-drag commits `6aa5b407` and `53422e57` came after `11537939`, so they are not the cause. The change came in with one of these commits:

- `7ac6e779` fix(deps): update Vite to 6.4.6
- `f2d13717` window shadows for pop-ups and menus
- `67ea791a` command bar and backdrop transparency and blur
- `7325807a` command bar actions and context menus
- `11537939` command bar and window opacity and blur controls

## Open question: real bug or test timing

The test closes Spark a fraction of a second after docking the tab. A person rarely does that. Two explanations fit the evidence:

1. **Real bug:** focus is restored wrongly in normal use too.
2. **Timing:** a change made saving the selected tab slightly slower, so only a very quick close after docking loses it. Users would rarely see it, but the shutdown should still wait for that save.

## Next steps

1. Check by hand: dock a tab to the right, select it, wait a few seconds, close and reopen Spark. Repeat several times.
2. Find the commit: build `7325807a` and `f2d13717` and run `tab-docking` at least three times on each, because the failure is intermittent.
3. Fix the cause. Record the result in [Tabs, windows and session](../tabs-and-windows.md) and close this page.
