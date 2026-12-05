# Spark 0.2.0

## New features

- Wallpaper Engine **web wallpapers** now run on the new tab background, with their default settings, pausing while the new tab is hidden and reacting to the Audio equalizer's levels. Video wallpapers in **MOV** and **MKV** play too, and **scenes** show their animated preview when they have one instead of a still picture.
- **Background music** on the new tab (*Customize new tab → Wallpaper → Audio equalizer*): play an audio file from your computer, a page in a tab (paste a link, which opens in a background tab, or choose an open tab) or the sound of the background video. It plays only while a new tab is showing or keeps playing, as you choose, with its own volume, and the Audio equalizer follows it.
- New **PC usage** widget on the new tab (*Customize new tab → PC usage*, off by default): the processor and the video card as bars, the memory as a ring, and the disk and the network as small graphs of the last minute, with the free space of the system drive and the video card's memory. It updates every 2 seconds (every 5 at Ultra performance) and only while the tab is visible; nothing leaves the computer.
- The **Resources** panel has a **Performance mode** slider and a **Game mode** switch. **Performance** stops animations and transitions, removes blur, and keeps the new tab background still (videos, animated pictures and the custom background) with its sound effect off. **Ultra performance** also draws every surface solid, shows the new tab without a background, caps the processor at 25% and the memory at 1 GB, and updates the clock, the media progress bars and the panel less often. **Game mode** notices when a game is open (in full screen, or started from Steam, Epic, GOG, Riot or Xbox) and, while it is, raises the level to at least Performance, caps the processor at 25% and the memory at 1 GB, and lowers the browser's priority on Windows; everything goes back when the game closes.
- The new tab background can now follow the desktop: under *Customize new tab → Wallpaper → Background media*, **Follow system wallpaper** shows what the desktop shows (Wallpaper Engine when it is running, otherwise the Windows or Linux wallpaper) and updates by itself when it changes. **Wallpaper Engine** lists the wallpapers installed in it, with search, to pick one. Videos play as they are; scenes show their preview picture, in low resolution.
- Extensions installed from the Chrome Web Store now update themselves, as in Chrome: Spark checks for new versions a minute after it opens and every five hours, and installs them keeping each extension's data and whether it is on or off.
- Extensions with settings now have an **Options** button in the Extensions panel that opens their options page in a new tab. Pages of installed extensions (`chrome-extension://…`) can also be opened from the address bar and from links.
- Added default browser support on Windows and Linux: Spark now registers for `http` and `https` links (via Windows NSIS hooks / `HKCU` registry and Linux `.desktop` / `xdg-settings`), opens external links passed on the command line in a new tab (including forwarding from the profile picker), and adds a **Default browser** control under *Settings → Search & Navigation*.
- Errors can now be reported without a GitHub account: **Send error** offers an anonymous **Form** that goes to the developer, besides opening a public issue on **GitHub**. Either one opens with the report filled in for you to review before sending.
- Optional automatic error reports, off by default: turn them on from the invitation shown with the first error or in *Settings → Privacy and security → Diagnostics*. Addresses and e-mails are removed before sending, and private windows never send.

## Improvements

- A cancelled download now shows a **red X** in Downloads, instead of a gray X that looked like the cancel button.
- The scroll bars of *Customize new tab* are now slim and rounded, without arrow buttons, and follow the light and dark themes.
- Extensions from the Chrome Web Store now come in the newest version that works with Spark's engine, instead of a version made for an older Chrome. An extension that needs a newer engine is refused with a message saying to update the Microsoft Edge WebView2 Runtime, instead of installing and then not working.
- The close confirmation is clearer and more compact: page downloads that would be lost are listed by file name, transfers that only pause are summed up in one short line, and **Don't ask again** sits next to the buttons and only appears when it actually applies.

## Fixes

- **Passwords saved for one address of a site are no longer offered as if they belonged to its other addresses.** On `login.example.com`, a login saved for `example.com` now appears apart, at the end of the list, under *Saved for other addresses of this site* and marked with the address it was saved for, so a subdomain taken over by someone else cannot get it unnoticed. A password changed on one address is offered as a new login there instead of overwriting the one saved for another address of the site.
- **Autofill now fills only fields you can see.** Besides the field you clicked, a card or contact details go only into fields of the form that are on screen and not hidden, transparent or covered by something else, so a site can no longer collect your phone, address or card holder through invisible fields. The page can no longer fool this check by replacing its own functions.
- **Autofill is safer against deceptive pages.** The suggestion list and the "Save the password?" question are now drawn by Spark over the page instead of inside it, so a site can no longer cover them with something else, make them invisible or move them under the pointer to trick you into filling a card, contact details or a password, or into saving one. A click on them only counts once they have been visible, in place, for half a second.
- On Linux, a setting changed just before closing Spark is no longer lost. Spark now hides its windows and waits a second for the pages to finish saving before it ends.
- History now shows the real title of the pages you visit. On Linux it often showed "New tab", because the title arrived after the visit had been recorded.
- On Linux, the new tab's **Audio equalizer** now reacts to the sound playing in a tab. Before, it stayed blank.
- On Linux with KDE, **Follow system wallpaper** now shows the theme's default wallpaper when no wallpaper was ever chosen, instead of nothing.
- On Linux, frames that pages build from their own content (`srcdoc`) or leave blank are no longer blocked, so pages that use them for comments, players or embedded content load whole.
- Downloaded files keep the name the site gave them, spaces and accented letters included, with a number added when a file of that name already exists. Before, they were saved with names like `download-<long code>-download-file.rpm`.
- A new download now appears at the top of the Downloads list, instead of at a random position in the middle.
- On Linux, files downloaded from a page now appear in Downloads and follow the download settings and safety checks, including **Ask where to save each download**. Before, they were saved straight into the Downloads folder, unrecorded and unchecked.
- Extensions whose name is translated now show their real name and description, in the interface language when the extension has it, instead of codes like `__MSG_extName__`.
- Extension icons in JPEG, WebP, GIF, ICO or BMP, or in sizes such as 38 or 96 pixels, now show in the Extensions panel, sharp and at their largest size, instead of a broken image or the generic puzzle piece.
- Turning an extension on or off, or removing it, now applies to every open profile (isolated workspaces, account containers and private tabs), not only to the tab you were on. New tabs no longer load extensions that were turned off or removed.
- Extension popups now work: they open in their own window under the Extensions button, with access to the extension and its saved data, at the size of their content, and close when you click elsewhere. Before, the popup was loaded as a plain file without the extension features, so most popups showed nothing or did not work.
- Extensions installed from the Chrome Web Store now keep their store id. Sites and sign-ins that talk to an extension, such as password managers and extensions that log in with Google, work as in Chrome. An extension installed before this change gets its store id when it is installed again, which may reset its settings once.
- Installing a `.zip` or a folder of an extension again now replaces it and keeps its data, instead of adding a second copy.
- The Extensions panel now says when an extension only partly works in Spark, and what will not work: right-click menu entries, keyboard shortcuts, a side panel, a toolbar button that reacts to clicks, browser sign-in or a companion program on your computer.
- Extension pages can now open tabs on their own, as in Chrome: welcome pages after install, links that an extension opens with `chrome.tabs.create` or `window.open`, and similar, are no longer stopped by the pop-up blocker.
- A tab on an extension page now shows the extension page's address, instead of the address of the page before it, and reopens on it after a restart.
- Replacing an installed extension (an update or installing it again) no longer risks leaving it broken: the new files are put in place only once they are complete, and the old copy comes back if the swap fails.
- Closing the browser no longer asks about page downloads left over from an earlier session. They had already stopped, so nothing was lost, but they kept the close confirmation coming back even with **Don't ask again** turned on.
- The **Tools** panel is readable in Glass and Liquid Glass: the page behind it is now blurred, as in the Downloads panel, instead of its text showing through sharp. Fields, buttons and cards in the panel also stand out more from the glass.

- The error notification card now appears over the page, in the bottom-right corner. Before, the page was drawn on top of it, so errors could go unnoticed.
- Errors raised while Spark was still opening, such as the notice that it did not close normally, are no longer lost.
- On Linux, a slow start is no longer mistaken for a frozen interface, which logged a false warning and could reload an interface that was working.
- On Linux, opening Spark no longer logs a warning about extensions, and the Extensions panel explains that they are not available yet, with the install controls disabled, instead of showing an error.
- On Linux with Wayland, dragging a tab now works: the split preview no longer takes the focus and cancels the drag.
- On Linux, Spark no longer closes by itself when the pointer rests on a tab, such as on the way to closing it, or when a tab is dragged to split the view.
- On Linux with Wayland, the tab preview card now appears next to its tab instead of in the middle of the screen.
- The tab preview card no longer has a box-like edge around it, caused by its shadow being cut off.
