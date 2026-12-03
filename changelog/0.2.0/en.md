# Spark 0.2.0

## New features

- Added default browser support on Windows and Linux: Spark now registers for `http` and `https` links (via Windows NSIS hooks / `HKCU` registry and Linux `.desktop` / `xdg-settings`), opens external links passed on the command line in a new tab (including forwarding from the profile picker), and adds a **Default browser** control under *Settings → Search & Navigation*.
- Errors can now be reported without a GitHub account: **Send error** offers an anonymous **Form** that goes to the developer, besides opening a public issue on **GitHub**. Either one opens with the report filled in for you to review before sending.

## Fixes

- The error notification card now appears over the page, in the bottom-right corner. Before, the page was drawn on top of it, so errors could go unnoticed.
- Errors raised while Spark was still opening, such as the notice that it did not close normally, are no longer lost.
