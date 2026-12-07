# Wallpaper presets

[Português](../../pt-BR/features/wallpaper-presets.md)

**Customize new tab → Wallpaper → Presets** saves everything the Wallpaper page sets under a name. You can bring a
preset back later, or move it to another computer as a `.sparkwallpaper` file.

Do not confuse these with the presets of the [background editor](wallpaper-editor.md), which keep the settings of
one animated look. A wallpaper preset can include one of those, but it also keeps the rest of the page.

## What a preset keeps

| Part | What it holds |
|---|---|
| **Background media** | Whether the background is shown, where it comes from (a file, the desktop, Wallpaper Engine and the chosen wallpaper), the dimming, the framing (position and zoom, for a file and for the desktop or Wallpaper Engine) and the picture or video file |
| **Custom background** | The animated background chosen in **Custom**, with its settings, or none |
| **Background by time of day** | The schedule set under *Clock*: whether it is on, each period's start and background, the pictures and videos of the periods, and the background editor presets the periods use |
| **Audio equalizer** | On or off, color, intensity, opacity and style |
| **Background music** | Source, playback, volume, the link and the music file |

When you save, every part is kept, together with a copy of every file. Saving a preset under a name that already
exists asks for **Replace**, which overwrites it.

The music's tab is not kept, because it only exists while Spark runs. A preset that plays from a tab keeps the link
instead, and Spark opens it again when the tab is gone.

## Using the list

The saved presets are cards in a grid, newest first. Each card shows a picture of its background, an **Apply**
button that applies the preset right away, and the name and the date it was saved. The picture is what the page would show:

- the **custom background**, drawn as a still frame, when the preset has one (on the page it is drawn above the media);
- otherwise the **picture or video** of the background media, with the preset's dimming (a video shows its first
  frame);
- otherwise a tile that says **System wallpaper**, **Wallpaper Engine** or **No background**, since those files are
  not kept in the preset.

Over the background, the picture also shows the page's own content as it is now (the clock, the search bar, the
shortcuts and the widgets), so it looks like the new tab would after applying the preset. Presets do not keep the
widgets, so this part is the same on every card. It is copied each time the Presets group shows.

The files are read only while the Presets group is on screen, once per preset, and let go when it is left or the
preset is deleted.

Clicking a card opens the preset in a floating window that grows out of the card. It shows a larger picture, the name,
the date and the parts, and the actions below. **Esc**, **✕** or a click outside close it, and the focus goes back to
the card. If another new tab deletes the preset, the window closes.

- **Apply** puts every part back right away, without reloading. Other open new tabs follow too. The equalizer and the
  music are saved by Spark like any change made on the page.
  - A private window has neither the equalizer nor the music, so there a preset applies without them.
  - A part whose file is missing still applies; a period of the time of day without its file keeps your own
    background.
  - If the preset uses a Wallpaper Engine wallpaper that is not installed, choose another one.
- To rename, click the name in the window or the pen beside it: it becomes a text box (**Enter** or **OK** keeps the
  new name, **Esc** or **Cancel** leaves it). Names stay unique.
- **Delete** asks you to confirm, then removes the preset and its copies of the files.

There can be up to 50 presets.

## Export and import

**Export**, in the preset's window, opens a box where you choose what goes into the file:

- one box for each part the preset has, all checked at first;
- **Include the media files**, which shows how much they add. It is off when the chosen parts have no files.

**Export file** sends the file to your downloads, named after the preset (`Night.sparkwallpaper`). It goes through
Spark's downloads like any other download, so it appears in the downloads list. When Spark is set to ask where to
save, it asks.

**Import** reads a `.sparkwallpaper` file and adds its preset to the list, with " (2)" added to its name when the name
is taken. It does not apply the preset by itself: **Apply now** appears beside the message. Only the parts in the file
are applied, and the rest of the page is left as it is.

The background editor presets used by the time-of-day schedule are added to the editor when the preset is applied:
- one that is already there is reused;
- one whose id is taken by a different preset gets a new id, and the schedule is updated to match;
- if the editor already has 100 presets, none is added and the error log says so.

## The file

A `.sparkwallpaper` file is one binary container, so large videos are never converted to text:

1. the 8 bytes `SPARKWP1`;
2. the length of the manifest, as an unsigned 32-bit number, little endian;
3. the manifest, UTF-8 JSON:
   `{format: "spark-wallpaper-preset", version: 1, name, exported, parts, media: [{slot, mediaType, mime, name?, offset, size}]}`;
4. the bytes of each file, one after another. Each `offset` is counted from the first byte after the manifest.

Import checks the file before anything is kept, and refuses it when:
- the start is not `SPARKWP1`;
- the version is newer than this Spark knows;
- the manifest is over 1 MB or is not valid JSON;
- a file lies outside the container, is over 1 GB, or has a type that does not fit its place.

The place decides the type allowed: pictures (JPEG, PNG, GIF, WebP, AVIF, BMP) or videos (MP4, WebM, Ogg) for the
backgrounds, and audio for the music.

Unknown parts are dropped, and each value is brought back into the range the page accepts. The audio settings are
checked again by Spark when they are saved. A file that is refused adds nothing, says so on the page, and writes the
reason to the [error log](error-log.md).

## How it works

- The list is kept in `localStorage` (`spark_wallpaper_config_presets`). The files go in their own media slots,
  `preset:<id>:<slot>`, through `window.__sparkWallpaperMedia` (`public/new-tab/wallpaper.js`). Its `store` method
  keeps a file as it is, without scaling pictures again.
- Applying a preset:
  1. copies the files to the live slots;
  2. writes the same keys the page's own controls write;
  3. tells the page's scripts through `storage` events, which they already follow for changes made in another new tab;
  4. sends the audio settings through `spark-audio-setting`.

  `window.__sparkAudioSettings()` (`widgets.js`) reads them when a preset is saved.
- The scripts:
  - `public/new-tab/wallpaper-presets-file.js`: the parts, the checks and the file format;
  - `wallpaper-presets-store.js`: save, apply, rename, delete, export, import;
  - `wallpaper-presets.js`: the panel, the cards, their pictures and the floating window.
- The page over the pictures comes from `public/new-tab/page-snapshot.js` (`window.__sparkPageSnapshot`): it copies
  `#widgets` and `main`, leaves out scripts, sound, video, frames and hidden parts, copies canvases as pictures, and
  shows the copy in an inert shadow root with the page's style sheets (`:root` rules read as rules of an `html`
  stand-in that carries the page's attributes), scaled to cover the picture.
- The picture of a custom background is drawn by `window.__sparkNebula.preview` (`nebula-background.js`), cached by
  size and settings; the background file is read from the preset's own slot `preset:<id>:current`.
- The download of the exported file:
  - **Windows:** a `blob:` address has no file name of its own (its last part is a random id), so Spark uses the name
    the page suggests (`transfer::engine_name`). It still goes through the usual checks.
  - **Linux:** WebKitGTK already gives Spark the suggested name. Downloading from the new tab there has not been
    tested yet.
- Tests: `tests/new-tab-wallpaper-presets-file.test.mjs`, `tests/new-tab-wallpaper-presets.test.mjs`,
  `tests/new-tab-wallpaper-presets-panel.test.mjs` (cards, pictures and the window) and the media
  slot tests in `tests/new-tab-wallpaper.test.mjs`.
