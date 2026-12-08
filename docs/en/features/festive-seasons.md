# Festive seasons

[Português](../../pt-BR/features/festive-seasons.md)

> **Not released yet.** The festive seasons are hidden and off in every build until `FESTIVE_RELEASED` in [`festive-season.js`](../../../src/lib/services/festive-season.js) (and `RELEASED` in its new tab copy) is set to `true`. To try them before that, set `localStorage.spark_festive_preview` to `"true"` in the browser's interface; the new tab page also accepts `?season=`.

During Christmas, New Year, Halloween and Easter, Spark dresses up on its own: the accent colors change, the new tab gets a festive background and an animated decoration, and a small seasonal icon shows in a few places. It is **on by default** and can be turned off in **Settings → Appearance & Layout → Festive seasons**.

## Dates

Every date is the computer's local date. The windows never overlap.

| Season | From | To | Colors | New tab background | Decoration | Icon |
|---|---|---|---|---|---|---|
| Christmas | Dec 1 | Dec 26 | red and green | *Blizzard* in night blue, pine green and red | falling snow | bauble |
| New Year | Dec 27 | Jan 2 | gold and champagne | *Galaxy* in gold and navy | fireworks and confetti | spark |
| Halloween | Oct 24 | Oct 31 | orange and purple | *Nebula* in orange and purple | bats and pumpkins | pumpkin |
| Easter | Palm Sunday | Easter Monday | lilac and mint | *Sunset* in pastels | petals and eggs | egg |

Easter moves every year. Spark computes it with the Gregorian computus, and the Settings page shows this year's dates next to each season. The change happens at midnight, and also when the window comes back into view after the computer slept.

## What changes

- **App colors:** the accent of the whole browser (selected tab, active buttons and switches, highlights and focus rings), in every window and in the panels that open as separate layers, with a lighter version for the dark theme and a deeper one for the light theme. While a season is on it takes the place of the [color palette](color-palettes.md) and of the workspace colors; your choice is not changed and comes back when the season ends or the mode is turned off.
- **New tab background:** a seasonal version of one of the built-in animated backgrounds. Without a background of your own it shows straight away. If you chose one (a picture or video, the desktop wallpaper, Wallpaper Engine, a custom background or the background by time of day), yours stays and a card at the bottom of the new tab asks: **Use festive background** or **Keep mine**. The answer counts for that season of that year, in every new tab, and can be changed in Settings; closing the card with its X asks again on the next new tab. Your background comes back by itself when the season ends.
- **New tab decoration:** a light animation drawn over the background and under the clock, search bar and widgets. It never takes clicks.
- **Icons:** a seasonal icon next to the new tab clock, in the horizontal tab strip next to the new tab button and beside the *Appearance & Layout* title in Settings.

Colors with a meaning stay as they are: the purple of private windows and ephemeral tabs, the download and backup states, and errors.

## Switches

- **Festive themes:** turns everything off. The line under it says which season is on now, if any.
- **One switch per season**, to skip only that season.
- **Decoration on the new tab:** turns off only the animation.
- **Festive new tab background:** turns the festive background off, and with it the question.
- **Use the … background instead of mine:** shows only during a season, when you have a background of your own. It is the answer to the new tab's question, and changes it whenever you like; every open new tab follows.

## Performance and accessibility

The decoration does not run, and costs nothing, when:

- any Performance level is on (Resources panel);
- the system asks for reduced motion;
- the new tab is hidden.

It draws at most 30 frames per second, with a number of shapes scaled to the window. A failure in it is written to the [error log](error-log.md) and only the decoration stops.

## How it works

- The rules live in [`festive-season.js`](../../../src/lib/services/festive-season.js); the new tab page has its own copy in [`public/new-tab/festive-season.js`](../../../public/new-tab/festive-season.js), and a test checks that both agree for every day from 2024 to 2032.
- Each window computes the season from the date and marks it on the page as `data-season`; the colors are blocks in [`theme.css`](../../../src/styles/theme.css) and [`palette.css`](../../../public/new-tab/palette.css). Panels copy the attribute from the browser.
- The question is [`festive-prompt.js`](../../../public/new-tab/festive-prompt.js); the answers are saved as `spark_festive_background_answers`, one per season and year (the last 8 are kept).
- The decoration is [`festive-decor.js`](../../../public/new-tab/festive-decor.js), a 2D canvas.
- The festive background is answered first by the background schedule ([`background-schedule.js`](../../../public/new-tab/background-schedule.js)), the same path the background by time of day uses.
- For testing, the new tab page accepts `?season=christmas`, `newyear`, `halloween` or `easter` in its address.
- The switches are saved on this device as `spark_festive_seasons` and are not part of backups or sync. Nothing changes on the native side, so Windows and Linux behave the same.
