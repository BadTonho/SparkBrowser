# Spark 0.2.2

## New features

- **Videos with separate sound can be downloaded.** In *Download video*, qualities whose sound is in a separate track (such as Reddit's) are no longer blocked: Spark saves both tracks and joins them into one `.mp4` with FFmpeg, without re-encoding. FFmpeg is downloaded the first time a video needs it (the button reads **Get FFmpeg and download** and shows the progress), from the spark-tools repository, through a manifest signed with a key built into Spark, and checked against the hashes in it. New FFmpeg builds reach Spark without a Spark update: when its FFmpeg is installed, Spark checks once per run and updates it in the background. It can also be downloaded or removed in *Settings → Downloads → FFmpeg*, and it now draws the video previews in Downloads without installing anything else. On Linux, an FFmpeg already installed on the system is used when Spark's own copy is not there.

- **Ad-blocking fixes no longer wait for a Spark update.** The shield's own rules (the ad and tracking hosts it blocks, the ad boxes it hides, and what YouTube ad removal and *Auto skip ads* look for) are now published separately, signed with a key built into Spark, and Spark checks for newer ones every few hours. When YouTube changes something, the fix reaches Spark within hours. The rules are data only, and a file that fails a check is refused as a whole.

## Improvements

- The Extensions panel opens below its toolbar button, keeps the page visible while you manage extensions, and follows your Liquid Glass blur setting.
- In the Liquid glass window style, the category cards of *Customize new tab*, the bar at its bottom (panel position, music widgets position and arrange screen) and the list of groups on the left of *Wallpaper* and *Music and video* now have the same see-through glass as the switch rows, instead of a dark solid surface; the chosen group keeps the accent edge and the chosen option stays filled.
- In *Customize new tab*, opening a category now makes its card grow into the category page, with its name flying to the title and the other cards shrinking away, and the options coming in one after the other; **Back** shrinks the page back into its card. Where this cannot run, the page now slides in from the right instead of the left.
- The **Spotify** widget on the new tab now works automatically without creating a Spotify Developers app, Client ID, OAuth login, or Spotify Premium: it detects and controls playback from any open `open.spotify.com` tab in Spark as well as the Spotify desktop app (via Windows media controls or Linux MPRIS), can also be shown at the bottom of the vertical-tabs sidebar, and uses visual thumbnail style cards matching the YouTube widget.

## Fixes

- Fixed an issue on Windows where extensions such as PreMiD could open their welcome page repeatedly in ephemeral tabs.
- Fixed, on Windows, the Spark window showing up black in OBS and other screen recorders with the **Automatic** capture method: they now pick the capture that shows its content, without having to choose the modern capture method (WGC) by hand.
- Fixed the new tab background sometimes staying blank when opening a tab until the page was refreshed: concurrent startup loads and transient storage read failures no longer lock the tab blank, and desktop or Wallpaper Engine replies arriving out of order or for background tabs are no longer dropped.
