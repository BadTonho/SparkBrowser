# Spark 0.2.1

## New features

- In *Customize new tab → Arrange screen → Move items*, every item has an **X** that removes it from the new tab; **Cancel** brings back what was removed.
- The search bar of the new tab can be hidden: **Show the search bar** in *Customize new tab → Shortcuts*, or its X in *Arrange screen*.

- **Wallpaper presets:** *Customize new tab → Wallpaper → Presets* saves everything the Wallpaper page sets under a name: the background media and its file, the custom background, the background by time of day, the audio equalizer and the background music. The saved presets show as cards with a picture of their background and of the page over it (the clock, the search bar and the widgets) and an **Apply** button; clicking one opens it in a floating window that grows out of the card, where it can be applied, exported and deleted, and renamed by clicking its name or the pen beside it. **Export** makes a `.sparkwallpaper` file where you choose which parts go in and whether the media files go too, and **Import** adds such a file to the list.

## Improvements

- **Wallpaper Engine scenes now play on the new tab** instead of showing only their preview: Spark draws them with a scene player of its own, with their pictures, effects (water waves, color key, tint, blur, shake, sway and many others, with Wallpaper Engine's own shaders), animated sprites, video textures and mouse parallax, following the Audio equalizer's levels, and with their particles (fire, embers, rain, snow, dust, fog and the like, including those that follow the pointer), their text, including clocks and dates written by the scene's scripts, and their 3D models, lit by the scene's lights and seen through its moving camera, with bloom. 3D scenes play too, and so do the scenes' scripts (including those that use Wallpaper Engine's math and color modules) and timeline animations, which move, fade, recolor and change their layers and effects as in Wallpaper Engine. Reflections and puppet animations are not drawn yet: the scene plays without them, and a scene that cannot be drawn at all still shows its preview. Old scenes saved without a type are now recognised as scenes too.
- The background presets in *Customize new tab → Wallpaper → Custom* now show a picture of how each one looks, instead of only its colors.
- In *Customize new tab → Wallpaper → Background media*, the Wallpaper Engine wallpapers now open in a column of their own that slides out from under the centered panel, and back under it when another source is chosen, with more room for the grid, instead of a small scrolling area inside it. In the Glass, Liquid glass and Ice window styles the column has the same see-through glass as the panel.
- In *Customize new tab → Clock*, the live preview now sits in a floating window at the right of the centered panel when the window has room for it; it slides out from under the panel when you open the Clock page and back under it when you leave, and the options get the whole panel.
- In the Liquid glass window style, the buttons inside *Customize new tab* (the groups of Wallpaper and Music and video, the action buttons, the open tabs to play from, the background music choices, and in *Background media* the source switch, its status line, the help button and the Wallpaper Engine search and wallpapers) now have a solid surface of their own, so they stay readable over any wallpaper. The notes and the descriptions under switches in *Customize new tab* (such as Discord's) are drawn at full strength there too. The new tab search bar keeps its glass there, with stronger text, hint text and search button, so it can be read over a bright wallpaper.
- In *Customize new tab → Wallpaper*, **Background music** now has a group of its own in the list on the left instead of sitting below the audio equalizer.
- The history, bookmarks, address and new tab suggestions, notes and feeds no longer wait for a long save to finish, such as a backup or clearing the history: they are read alongside it.
- The tab hover card and the video download panel no longer retry right away a picture that has just failed: hovering a busy tab again no longer waits for it, and broken poster pictures are no longer downloaded each time the panel opens.
- Spark's own connections (updates, sync, extensions, filter lists, feeds and widgets) now trust the certificates installed in the operating system, as pages do, so they also work on networks whose certificates were added by an organization.
- On Windows, when the browser interface freezes for a second or more, the error log now names the code that was running, which makes freezes possible to track down.

## Fixes

- Fixed, on Windows, the name of files that a page makes itself and offers for download (such as an export made in the browser): they were saved under a random id with no extension, and now keep the name the page gives them.
- Fixed the audio equalizer and the other *Customize new tab* settings that could no longer be changed after the background music was set: the page kept saving the same settings again and left their controls disabled.
- Fixed the choices of **Background music** in *Customize new tab → Wallpaper*: each round button now sits right beside its text instead of floating in the middle of the row, and the link field has a visible box.
- Fixed Spark closing without any trace when started with an invalid `--profile`, `--erase-profile` or private window argument: it now writes the reason to the error log and exits.
- Fixed freeze warnings in the error log that said nothing about what the app was doing when the interface stopped answering right after start-up: they now list the steps of start-up and the loading of the interface, and say so when it froze before its first command.
