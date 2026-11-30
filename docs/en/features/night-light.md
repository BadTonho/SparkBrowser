# Night light

**Settings → Appearance & Layout → Night light** darkens the Spark window so the screen is less bright. It is **off by default**.

## What it covers

The veil sits over the whole browser window: websites, videos (including full screen), tabs, bars and menus. Mouse input passes through it, and pages are not modified. Every browser window of the profile gets it.

It does **not** cover the floating video window, site pop-up windows, system dialogs or other programs. Private windows run as a separate process and do not inherit the setting.

## Options

- **Tone:** black, the default, only darkens. Amber, orange, red or any other colour also tints the screen. A colour veil lowers contrast somewhat at high intensities.
- **Intensity:** 0 to 80%. The limit keeps the screen readable.
- **Schedule:** three modes, each keeping its own times and intensities.
  - *Every day:* one start, end and intensity.
  - *By weekday:* one slot per day, which can be turned off.
  - *Time ranges:* up to 8 ranges. Where they overlap, the strongest intensity wins; they do not add up.
- An end earlier than the start goes into the next day, and the slot belongs to the day it starts. Equal times mean 24 hours.
- **Gradual transition:** 0 to 60 minutes (10 by default). The ramp starts at the scheduled time, so full intensity arrives that many minutes later. It also applies at the end and between ranges.
- **Turn on now / Turn off now:** applies at once and lasts until the schedule next changes; with nothing scheduled, until you undo it. Turned on outside the schedule, it uses the *Every day* intensity. Editing the schedule discards this choice.

Moving an intensity slider or choosing a tone shows the result for a few seconds, even outside the scheduled hours.

## How it works

Pages live in native web views that cover the interface, so an HTML filter cannot darken them. The veil is native:

- **Windows:** a layered, click-through popup owned by each browser window ([`windows.rs`](../../../src-tauri/src/window/night_light/windows.rs)). Being owned, it stays above that window only and closes with it. Each update asks Windows which veils the window has, keeps at most one, and destroys them when none is needed. It follows the window through move, resize, scale and focus events.
- **Linux:** a pass-through drawing area on top of the window's GTK overlay ([`linux_layout.rs`](../../../src-tauri/src/window/linux_layout.rs)). Not yet tested on a Linux machine.

The rules live in [`night-light-schedule.js`](../../../src/lib/services/night-light-schedule.js). Only the main window runs the clock; it sends colour and intensity to the native side (`set_night_light`), which keeps them in memory and draws them on every browser window. Other windows change the settings through the shared storage.

## Storage

The settings are saved on this device, per profile, and are not part of backups or sync.
