# Spark 0.2.2

## New features

- **Videos with separate sound can be downloaded.** In *Download video*, qualities whose sound is in a separate track (such as Reddit's) are no longer blocked: Spark saves both tracks and joins them into one `.mp4` with FFmpeg, without re-encoding. FFmpeg is downloaded the first time a video needs it (the button reads **Get FFmpeg and download** and shows the progress), from the spark-tools repository, through a manifest signed with a key built into Spark, and checked against the hashes in it. New FFmpeg builds reach Spark without a Spark update: when its FFmpeg is installed, Spark checks once per run and updates it in the background. It can also be downloaded or removed in *Settings → Downloads → FFmpeg*, and it now draws the video previews in Downloads without installing anything else. On Linux, an FFmpeg already installed on the system is used when Spark's own copy is not there.

- **Ad-blocking fixes no longer wait for a Spark update.** The shield's own rules (the ad and tracking hosts it blocks, the ad boxes it hides, and what YouTube ad removal and *Auto skip ads* look for) are now published separately, signed with a key built into Spark, and Spark checks for newer ones every few hours. When YouTube changes something, the fix reaches Spark within hours. The rules are data only, and a file that fails a check is refused as a whole.

## Improvements

- The Extensions panel has a switch, **Update extensions automatically**, to stop Spark from asking the Chrome Web Store for newer versions of the extensions installed from it. It is on by default.
- Packages downloaded from the Chrome Web Store must now also carry the store's own signature, as Chrome requires, besides the developer's.
- The Extensions panel opens below its toolbar button, keeps the page visible while you manage extensions, and follows your Liquid Glass blur setting.
- In the Liquid glass window style, the category cards of *Customize new tab*, the bar at its bottom (panel position, music widgets position and arrange screen) and the list of groups on the left of *Wallpaper* and *Music and video* now have the same see-through glass as the switch rows, instead of a dark solid surface; the chosen group keeps the accent edge and the chosen option stays filled.
- In *Customize new tab*, opening a category now makes its card grow into the category page, with its name flying to the title and the other cards shrinking away, and the options coming in one after the other; **Back** shrinks the page back into its card. Where this cannot run, the page now slides in from the right instead of the left.
- The **Spotify** widget on the new tab now works automatically without creating a Spotify Developers app, Client ID, OAuth login, or Spotify Premium: it detects and controls playback from any open `open.spotify.com` tab in Spark as well as the Spotify desktop app (via Windows media controls or Linux MPRIS), can also be shown at the bottom of the vertical-tabs sidebar, and uses visual thumbnail style cards matching the YouTube widget.
- The master password meter now recognises a password made of one piece repeated (`passwordpassword`) and common passwords and words, also with digits for letters (`p4ssw0rd`, `senha`, team and first names), and calls them weak.
- Erasing the password vault (when both the master password and the recovery key are lost) now first keeps a local backup with the encrypted vault in *Settings → Backup*, marked *Before erasing the vault*, so the erase can be undone.
- The brake on wrong master passwords is now kept when Spark is closed, and wrong vault master passwords typed at the app lock count toward it too.
- Turning the master password on for a vault that opens with Windows Hello only now asks for Windows Hello first.

## Fixes

- Fixed, on Windows, any site being able to install a Chrome Web Store extension without asking, by starting the download of a `.crx` file whose address held the extension's id. Only "Add to Chrome" on a page of the Chrome Web Store is now taken, and Spark asks before installing, naming the extension and what it may access; other `.crx` files are ordinary downloads.
- Fixed an extension loaded from a folder or archive whose manifest has a `key` (common while developing an extension) being treated as a Chrome Web Store extension: it was replaced by the store's version when that was newer, and a backup restored the store's version instead. Spark now records where each extension came from.
- Fixed removing an extension on Windows sometimes showing an error and keeping it in the Extensions panel although it was already uninstalled, and leaving its folder on disk for good: the removal now completes, and a folder the engine still holds is deleted at the next start.
- Fixed an updated extension on Windows running the new version only in the profile of the active tab, while isolated workspaces, account containers and private tabs kept running the old one until Spark was restarted.
- Fixed files whose name has two dots in a row (such as `jquery..min.js`) being left out, without any message, of extensions installed from the Chrome Web Store, a `.crx` or a `.zip`, which could break them. An archive with a path that leaves the extension folder is now refused with the path named.
- Fixed loading an unpacked extension that contains a linked folder (a symbolic link or a junction) failing: the folder it points to is now copied.
- Fixed an issue on Windows where extensions such as PreMiD could open their welcome page repeatedly in ephemeral tabs.
- Fixed, on Windows, the Spark window showing up black in OBS and other screen recorders with the **Automatic** capture method: they now pick the capture that shows its content, without having to choose the modern capture method (WGC) by hand.
- Fixed the new tab background sometimes staying blank when opening a tab until the page was refreshed: concurrent startup loads and transient storage read failures no longer lock the tab blank, and desktop or Wallpaper Engine replies arriving out of order or for background tabs are no longer dropped.
- Fixed a web page being able to keep the password vault open past its idle time by focusing login fields by itself: preparing autofill suggestions and looking at a submitted form no longer count as using the vault.
- Fixed a forged copy of the password vault with a "newer key", made by someone who knew only the backup password, being able to replace the vault on another computer through sync: a newer key is now taken only when the key on that computer endorsed it.
- Fixed the password of any saved login being copyable by id without confirming who you are: it can now be copied only for a login just opened after a proof (or with Windows Hello, when it is asked each time).
- Fixed a master password with accented letters failing to open the vault when typed or pasted in another Unicode form (for example a decomposed `ç`); the app lock password too.
