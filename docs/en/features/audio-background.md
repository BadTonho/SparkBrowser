# Audio-reactive background

[Português](../../pt-BR/features/audio-background.md)

Open **Customize new tab → Wallpaper → Audio equalizer** and enable **Show audio-reactive visualizer**. The effect starts disabled. Choose a visual style, a color and a visual intensity from 0.25 to 4.0, which scales how strongly the effect reacts and how big its shapes grow (the effect follows the slider while you drag it), and an effect opacity from 0.1 to 1.0 for how transparent it is; these controls never change playback volume.

The visualizer appears over your current solid color, image or video background, behind the page controls. Band styles stay within the lower quarter of the new tab; full-screen styles use the whole page. It reacts to the actual audio spectrum, including Web Audio, from normal browser tabs across windows and workspaces in the same profile. The visual fades out in roughly half a second of silence. Reduced-motion mode uses discrete, less frequent updates instead of smooth transitions.

## Visual styles

All styles are drawn from the same 32 real frequency levels and use the chosen color. **Bars** is the default.

| Group | Styles |
|---|---|
| Lines and waves | Bars, Wave, Mountain area, Stacked lines, Heartbeat line |
| Circular | Radial bars, Pulsing ring, Concentric rings, Spiral, Vinyl record |
| Dots and particles | LED dots, Particles, Bubbles, Fireflies |
| Ambient | Edge glow, Orbs, Spectrogram, Aurora |
| Geometric | Polygons, 3D terrain |

Bars, Wave, Mountain area, Stacked lines, Heartbeat line, LED dots and Spectrogram use the lower quarter of the page. Every other style uses the full page. The drawing code lives in `public/new-tab/audio-styles.js`; Bars is built into `audio-background.js`. The accepted style names are validated by the backend, and an unknown name is rejected.

## Background music

**Customize new tab → Wallpaper → Background music**, a group of its own next to the equalizer, plays your own music on the new tab. Choose what plays:

- **A file on this computer:** an audio file (MP3, M4A, AAC, FLAC, WAV, OGG, Opus; up to 1 GB). It is kept by the new tab page itself, like a background video, and never copied anywhere else. All normal new tabs share it.
- **A page in a tab:** paste a link (YouTube, a radio, any page) and **Open in a tab** opens it in a background tab, without switching to it, and starts it. **Or choose an open tab** lists the open pages to pick one. If that tab is closed, the saved link is opened again the next time the music is needed.
- **The background video's sound:** the video shown as the background (chosen in *Background media*, from the desktop or by time of day) plays with sound. Every other video stays muted.

**When** sets how long it plays:

- **Only while a new tab is showing** (default): it pauses when you switch tabs, minimize or close the new tab, and resumes where it stopped. For a page in a tab, Spark pauses and resumes that page itself.
- **Keep playing:** once started it keeps playing. A file or the background video plays while that new tab stays open, also behind other tabs, and stops when it is closed; a page in a tab plays until you pause it.

**Music volume** goes from 0 to 100% and **Play**/**Pause** stops or resumes it. If the engine refuses to start sound without a click, the panel asks for one click on the page.

With music chosen, the equalizer follows it. A file or a background video from the page is measured on the page itself with Web Audio (32 bands, the same layout as the native analyzer), so no native capture runs. For a page in a tab, native capture runs only while that tab is playing. On Windows, capture still covers the whole browser process of the profile, so other tabs playing at the same time also move the equalizer. On Linux, every Spark stream is still measured as before. A video served from the desktop or Wallpaper Engine cannot be measured on the page, so it falls back to native capture.

The music settings are saved with the equalizer's, on this device only. Private windows hide them and play nothing.

## Platforms and capture

- **Windows:** requires build 20348 or later and a compatible WebView2 runtime. WASAPI Application Loopback captures only the relevant normal WebView2 browser-process trees, deduplicated across tabs. It never monitors the entire desktop or the Spark application's full process tree.
- **Linux:** requires `libpulse.so.0` and a running PulseAudio server or PipeWire's PulseAudio compatibility server. Debian-family packages recommend `libpulse0`; RPM packages recommend `pulseaudio-libs`. The library is loaded on demand, so its absence does not prevent Spark from starting. Each eligible playback stream is monitored individually. Its process ID and WebKit ancestry must match the normal Spark process; ambiguous streams are excluded.

The settings panel explains unavailable capture. Protected content may return silence. There is no simulated spectrum or attempt to bypass content protection. Audio playing in the Spotify desktop app, on a phone, or in another browser does not drive this effect; Spotify playing in a Spark tab can participate when the system provides capturable audio.

## Lifecycle and privacy

One native service shares capture and FFT analysis between visible new-tab pages. Capture starts only when the effect is enabled, a new tab is visible in a non-minimized window and a normal browser tab is audibly playing at nonzero volume. Capture stops when these conditions end. New audio streams and output-device changes are detected and retried automatically. Closing, navigating away from, hiding or disabling a consumer removes its rendering subscription.

The analyzer does not open a microphone, record a file, transmit audio, change playback routing or adjust volume. PCM exists only in bounded transient native buffers. The local new-tab document receives 32 normalized levels at no more than 20 updates per second through its authenticated, document-bound bridge. Old or malformed frames are ignored. The canvas stops animating once the levels have settled into silence and clears stale levels if updates stop. With the audio background off, or no new tab listening, the analyzer thread sleeps until a new tab subscribes or the setting changes, instead of checking several times a second.

Preferences are local to the device, synchronized across normal new tabs and restored after restart. Backups exclude them. Private windows start with the effect disabled and default preferences; their audio-process trees are not included in normal-profile capture.

## Validation

Unit tests cover silence, frequency ordering, amplitude changes, mixed tones, preference validation, Linux ABI layout/process filtering, consumer lifecycle, reduced motion and stale/replayed bridge messages. Linux capture sources also compile in Windows unit-test builds, without loading libpulse there. Run the isolated native `audio-background` scenario for actual process-loopback capture, the 440 Hz frequency peak, mute, zero volume, visibility, persistence and unchanged playback. Native Linux audio-server and protected-player checks require the corresponding environment.
