# New tab background from the desktop and Wallpaper Engine

[Português](../../pt-BR/features/system-wallpaper.md)

In **Customize new tab → Wallpaper → Background media**, with **Show background media** on, **Background source** chooses where the picture or video behind the new tab comes from:

| Source | What it shows |
|---|---|
| **File** | A picture or video chosen from the computer, as before. Only this source has **Choose image or video…** and **Remove media**. |
| **Follow system wallpaper** | What the desktop shows, and it updates by itself when the desktop changes. |
| **Wallpaper Engine** | One wallpaper installed in Wallpaper Engine, picked from a grid with search. |

Dimming applies to every source. Framing (zoom and position) is kept apart: a file keeps its own, and the desktop and Wallpaper Engine share another that starts filling the whole page, as the desktop does. A background of the time of day and a custom background (**Custom**) still take precedence, as they do over a file.

## Follow system wallpaper

Spark checks the desktop every 3 seconds while a new tab that follows it is visible; hidden new tabs are brought up to date when shown again. It looks at the monitor that shows the Spark window:

1. **Wallpaper Engine**, when it is running (Windows): the wallpaper chosen for that monitor in its `config.json`. Monitors without a choice of their own use the first one's.
2. Otherwise **the system wallpaper**:
   - **Windows:** the wallpaper of that monitor (`IDesktopWallpaper`), or the desktop's. Slideshow and Windows Spotlight pictures are read from the file Windows keeps for them, and every new picture is shown.
   - **Linux:** GNOME, Budgie and Pantheon (`org.gnome.desktop.background`, with the dark-style picture when the dark style is on), Cinnamon, MATE, KDE Plasma (the largest picture of a wallpaper package) and Xfce. Other desktops show a message saying their wallpaper cannot be read yet.

The status line under the source says what is shown, for example *Showing from Wallpaper Engine: Day*.

## Wallpaper Engine

Spark reads the files Wallpaper Engine leaves on disk; it never talks to Wallpaper Engine nor changes anything. It finds Steam (on Windows through the registry, on Linux in `~/.steam/steam`, `~/.local/share/Steam` and the Flatpak folder), every Steam library listed in `libraryfolders.vdf`, and the wallpapers of the Workshop (`steamapps/workshop/content/431960`) and of Wallpaper Engine's `projects/myprojects` and `projects/defaultprojects`.

| Wallpaper type | In the new tab |
|---|---|
| Video | The video itself, muted and looping. |
| Scene | Its preview picture (often an animated GIF, in low resolution): scenes are drawn by Wallpaper Engine's own engine, which Spark cannot run. The grid marks them **Preview**. |
| Web, application | Not supported yet. They are disabled in the grid; when followed from the desktop, their preview is shown with a message. |

Wallpaper Engine does not run natively on Linux, so following it applies to Windows. Choosing an installed wallpaper from the grid works on Linux too when a Steam library (for example under Proton) has them.

## Privacy and security

The page never names a file. Spark finds the files and keeps them in a table of its own; the page receives addresses of the `spark-wallpaper` protocol (`http://spark-wallpaper.localhost/<token>/<number>` on Windows, `spark-wallpaper://localhost/…` on Linux). The token changes every time Spark starts, and Spark answers only a tab that shows the new tab page: a website that learns an address still gets an error. The protocol only serves pictures and videos, in ranges of at most 4 MiB at a time, and the content security policy allows it only as an image and media source.

Failures to read the desktop are written to the error log once, not every 3 seconds, with what could not be read.
