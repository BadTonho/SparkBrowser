# Spark 0.2.0

## New features

- Added default browser support on Windows and Linux: Spark now registers for `http` and `https` links (via Windows NSIS hooks / `HKCU` registry and Linux `.desktop` / `xdg-settings`), opens external links passed on the command line in a new tab (including forwarding from the profile picker), and adds a **Default browser** control under *Settings → Search & Navigation*.
