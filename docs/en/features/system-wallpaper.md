# New tab background from the desktop and Wallpaper Engine

[Português](../../pt-BR/features/system-wallpaper.md)

In **Customize new tab → Wallpaper → Background media**, with **Show background media** on, **Background source** chooses where the picture or video behind the new tab comes from:

| Source | What it shows |
|---|---|
| **File** | A picture or video chosen from the computer, as before. Only this source has **Choose image or video…** and **Remove media**. |
| **Follow system wallpaper** | What the desktop shows, and it updates by itself when the desktop changes. |
| **Wallpaper Engine** | One wallpaper installed in Wallpaper Engine, picked from a grid with search. In the centered panel, on a window at least 1040 px wide, the search and the grid open in a column that slides out from under the panel and back under it when another source or group is chosen (`wallpaper-engine-side.js`; no movement with reduced motion or Performance mode); in the corner panel or a narrower window they stay inside it. |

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
| Video | The video itself, looping and muted unless [Background music](audio-background.md#background-music) is set to its sound. MP4, M4V, WebM, OGV, MOV and MKV play when they hold what the web engine decodes (H.264, VP8/VP9, AV1). AVI, WMV and other formats show the preview with a message. |
| Web | The wallpaper's own page runs behind the new tab, in a frame (see below). It gets its default settings from `project.json`, is paused when the new tab is hidden or Performance mode is on, and hears the Audio equalizer's levels when the equalizer is on. |
| Scene | Drawn by Spark's own scene player (see [Scenes](#scenes)): its pictures, with their effects, animated sprites and mouse parallax, its particles, its text and its 3D models, lights, camera and bloom. What the player cannot draw yet is left out, and a scene it cannot draw at all shows its preview, animated when the folder has one (`preview.gif`, `.webp`, `.mp4` or `.webm`, chosen before a still picture). The grid marks **Preview** only the scenes whose scene file cannot be found. |
| Application | Not supported: a program cannot run inside a page. It is disabled in the grid; when followed from the desktop, its preview is shown with a message. |

Wallpaper Engine does not run natively on Linux, so following it applies to Windows. Choosing an installed wallpaper from the grid works on Linux too when a Steam library (for example under Proton) has them.

## Scenes

Wallpaper Engine draws scenes with its own engine. Spark plays them with a scene player of its own, written for WebGL 2 (`src-tauri/src/window/new_tab/system_wallpaper/scene_player/`), that runs as the wallpaper's page in the same frame as a web wallpaper. Old scenes whose `project.json` has no type but names a `.json` scene file are scenes too.

A scene names its files by paths such as `materials/sky.tex` or `shaders/effects/waterwaves.frag`. Like Wallpaper Engine, Spark looks for each one in the scene's folder, then in its `scene.pkg` package, then in Wallpaper Engine's own `assets` folder (its effects and shaders). The package's index is read once and kept while the file stays the same.

Textures (`.tex`) are decoded in Rust before they reach the page: plain RGBA, one and two channel ones, DXT1, DXT3 and DXT5, LZ4-compressed ones, and those that carry a JPEG, PNG, GIF or MP4 file, which reach the page as that file. Sprite sheets keep their frames, and one and two channel textures keep their format, so the shaders read them as Wallpaper Engine's do (a one channel texture is a white picture with that channel as its opacity).

| Drawn | Not drawn yet |
|---|---|
| Pictures (image layers) with their position, size, rotation, scale, parent, opacity, color and visibility, including settings tied to a user property of the project | Rope particles (drawn as sprites or trails), particle refraction and lighting, and particle shaders other than Wallpaper Engine's generic one |
| Their effects, with Wallpaper Engine's own shaders rewritten as GLSL ES 3.00: several at once, with several passes, masks, their own render targets and the copy and swap commands | Scripts that create, remove or reorder layers, or answer the pointer or media (they stop, and their value stays as it last was) |
| Animated sprite sheets and video textures | Reflections (`_rt_Reflection`), shadows, HDR, and lighting on pictures and particles |
| Full-screen and compose layers, which draw over what is below them, and layer blend modes (multiply, screen, add...) with Wallpaper Engine's own blending functions | Camera shake and fade, and sounds |
| Mouse parallax and effects that follow the pointer, the time of day and the Audio equalizer's levels | The physics of puppet bones (hair or cloth that a puppet's bones swing by themselves) |
| Particles (see below) | |
| Scene scripts and timeline animations of values (see below) | |
| Puppets: pictures whose bones move them (see below) | |
| 3D scenes and 3D models (see below), with the scene's lights and bloom | |
| Text layers with their font (a system font or the scene's own font file), size, alignment, background, effects and blend mode, and text written by a script such as a clock or a date | |

**Particles** (`particles/*.json`: sparks, fire, embers, rain, snow, dust, fog...) are simulated by the player (`particles.js`) and drawn as one textured quad each, with the material's texture, blending (additive or translucent) and overbright. It knows the sphere and box emitters (rate, bursts, duration, directions, speed), the initializers of lifetime, size, color, opacity, speed, turbulent speed, rotation and spin, and the operators movement (gravity, drag), spin, fade, size, color and opacity changes, oscillating opacity, size and position, turbulence, vortex and control point attraction, including control points that follow the pointer. Sprite renderers draw each particle turned by its rotation, trail renderers stretch it along its path, and sprite sheet textures play their frames over each particle's life or show a random one. Child systems are drawn too: fixed ones in their own place, and those that follow, are born with or die with their parent's particles. A scene object can change the count, rate, lifetime, size, speed, opacity and color of its system, and a system starts as far into its life as its file says, so it opens already going. Each scene opens with the same particles, and no system holds more than 6000.

**3D scenes** (those without a flat projection) are seen through a camera with perspective: the scene's `camera` (eye, center, up) and its field of view, near and far, which follows the scene's camera paths (`scripts/camera_*.json`) one after another, eased between their keys, with their zoom. A 3D scene takes the window's shape, so the camera sees more or less to the sides. **Models** (`.mdl`, versions 0004 to 0026) are read by the player (`models.js`): each mesh names its material and holds its vertices (position, normal, tangent and one or two sets of texture coordinates) and triangles, and is drawn with its material's shader, depth test and face culling. Solid models are drawn in the scene's order, and see-through ones after them, from the farthest to the nearest. A flat scene draws its models too, straight on, or with perspective when the object asks for it. Models are lit by up to four of the scene's lights (point, spot and directional), with the ambient and sky light colors, through the lighting function Wallpaper Engine writes for its shaders, which the player writes from Wallpaper Engine's own light functions. Particles in a 3D scene face the camera. **Bloom**, when the scene turns it on, is drawn as Wallpaper Engine draws it without HDR: the bright parts of the scene, past its threshold, a quarter of its size, blurred and added back with its strength and tint.

**Puppets** are image layers cut into triangles that bones move (Wallpaper Engine's puppet warp). Their `_puppet.mdl` file holds the mesh, the skeleton (`MDLS`: each bone's parent and resting place) and the animations (`MDLA`: frames per second, length, and for each bone a position, angles and scale per frame). Each frame the player (`models.js`) works out where the layer's animation layers put each bone, at their rate and blend (an additive one adds its movement to those before it), moves every vertex with the bones it follows, and draws the picture on the moved triangles before the layer's effects. A puppet that cannot be read is drawn still, and the problem is logged.

**Text layers** are drawn into a picture with the browser's text drawing (`text.js`), which then takes the same steps as an image layer: effects, blend mode, color, opacity and place. The font is a system font (`systemfont_arial` is Arial) or the scene's own font file. Wallpaper Engine's point size is larger than a browser's, so a point is 3.4 pixels of the scene. The box grows when the text no longer fits, away from the side the text is aligned to, and the object's anchor says which point of the box sits at its origin. A text written by a script (a clock, a date) runs that script, with its own settings and the user's, a few times a second, and the picture is drawn again only when the text changes. A script that cannot run here (one that imports a module Spark does not have, or fails) leaves the text as the scene saved it, and that goes to the error log.

**Scene scripts** (SceneScript) are small JavaScript programs a scene ties to a value: a text, a place, a size, an angle, an opacity, a color, a visibility, an effect's setting or a general one such as bloom. The player runs them (`scripts.js`) with what Wallpaper Engine gives them: its `WEMath` and `WEColor` modules, `Vec2`, `Vec3` and `Vec4`, `engine` (time, time of day, frame time, canvas size, the user's settings, timers), `thisLayer` and `thisObject` (the layer's values, its parent, its place in the scene), `thisScene.getLayer` (any layer by name), `input` (the pointer), `shared` (one object every script of the scene shares), `localStorage` (kept only while the scene plays) and the script's own settings, which may be tied to user settings. `init(value)` runs once when the scene opens, `applyUserProperties` once with the user's settings, and `update(value)` every frame; what they give becomes the value. Scripts run inside the scene player's page, in its sandboxed frame, so they cannot reach the new tab or Spark. A script that creates, removes or reorders layers, one that fails, and one that takes over 100 ms in a frame stop: the value stays as it last was, and that goes to the error log. **Timeline animations** (`timeline.js`) move a value along its keys, one curve per component with the handles of each key, at their frames per second; they loop, play once and stay at the end, or wait for a script to start them, and a relative one adds to the value. A value with both is first animated, then given to its script.

The new tab tells the player where the pointer is (the frame itself lets the pointer through to the page) and pauses it like a web wallpaper. The scene's preview shows while it loads (a large scene takes a few seconds) and gives way to the scene at its first frame. The player draws at most 30 frames a second and no larger than needed to cover the window. When something cannot be drawn (a layer or an effect whose shader does not compile, a missing texture, reflections), the scene plays without it and the new tab writes a warning to the error log with what was left out. When nothing can be drawn (no WebGL 2, no layer that works, the graphics context lost), the scene's preview shows instead and the reason goes to the error log as a warning.

## Privacy and security

The page never names a file. Spark finds the files and keeps them in a table of its own; the page receives addresses of the `spark-wallpaper` protocol (`http://spark-wallpaper.localhost/<token>/<number>` on Windows, `spark-wallpaper://localhost/…` on Linux). The token changes every time Spark starts, and Spark answers only a tab that shows the new tab page: a website that learns an address still gets an error. For a single file the protocol serves only pictures and videos, in ranges of at most 4 MiB at a time. For a web wallpaper or a scene the table holds its folder (the one with its `project.json`), and the rest of the address names a file inside it (for a scene, also a file of its package, of Wallpaper Engine's `assets` folder or of the scene player, under `__spark_scene/`): names that leave the folder, through `..`, encoded separators or links, get an error. Its pages get, first in their `<head>`, a small script that gives them what Wallpaper Engine would (`wallpaperPropertyListener` with the default settings, `wallpaperRegisterAudioListener` with 128 levels, pausing). The page runs in a frame with `sandbox="allow-scripts allow-same-origin"`: its origin is the protocol's, not the new tab's, so it cannot reach the new tab page, its bridge or Spark, open windows, submit forms or navigate the tab, and the pointer passes through it to the page controls. The content security policy allows the protocol as an image, media and frame source only.

Failures to read the desktop are written to the error log once, not every 3 seconds, with what could not be read.
