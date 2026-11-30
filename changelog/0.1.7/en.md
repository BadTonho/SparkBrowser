# Spark 0.1.7

## New features

- Apply the selected window background, including Liquid glass, to the tab, address, bookmarks and action bars in **Appearance & Layout**.
- Move the browser's action buttons from the top toolbar to the right sidebar in **Quick Settings**. Both positions share your enabled buttons and custom order. The sidebar keeps the settings gear at the bottom.
- Expanded the **Protection** popover with per-site controls: shields toggle for the active domain, per-site blocked counter, **Block scripts**, **Block fingerprinting**, **Block third-party / all cookies**, **Forget me when I close this site**, active **Filter lists** status in Settings, and a **Global settings** shortcut.
- Added a **Custom color** swatch alongside the built-in presets in **Settings → Appearance & Layout → Color palette**, allowing any custom accent color across the browser and the New Tab page.

## Improvements

- Address bar suggestions open and close with a short elastic animation.

- The Settings search field stretches open and springs back to its icon when closed.

- Liquid glass outlines the whole browser when the window is restored.

- Liquid glass keeps the outline on exposed browser bar edges and removes the bright lines where the bars meet.
- Switching workspaces now slides the highlight from the old workspace to the new one instead of jumping.
- Improved text, tab, address bar and button contrast on the horizontal browser bars when using Liquid glass.
- The New Tab search bar, shortcut cards, widgets and **Customize New Tab** panel now follow the selected window background style (Matte, Glass, Liquid glass or Ice), opacity and blur.
- Compact mode now also controls the horizontal tab bar size: turning it on keeps the compact tab height (`38 px` bar / `28 px` tabs), while turning it off uses a slightly taller tab bar (`44 px` bar / `34 px` tabs).
- Refreshed the WhatsApp action bar icon, improved the WhatsApp popover (`780 × 700` layout without horizontal clipping, right-aligned below the toolbar with rounded corners), and made the WhatsApp side panel resizable by dragging its left edge (with a wider `520 px` default and saved width).
- Redesigned **Workspaces & Theme** and **Account containers** in Settings with an inline container creator, color-accented workspace cards, live workspace preview, a 1-click icon picker, and compact color swatches with presets.
- History (both in a tab and in the pop-up panel) now automatically loads older entries as you scroll near the bottom instead of requiring clicks on **Load more**, keeping a retry button only if a load fails.
- The History pop-up now slides in from the left edge when opening and slides back out to the left when closing (respecting reduced motion).
- Styled the **Resident tab limit** control in Performance settings as a bordered numeric stepper with `−` and `+` buttons.
- Arranged browser profiles in Settings as vertical cards in a responsive grid (including the **New profile** card), with compact action buttons and inline renaming by clicking the profile name.

## Fixes

- Fixed Quick Settings showing the page sharply through Glass and Ice when window blur was enabled.

- Fixed Adblock and Auto skip ads resetting when you reopened Spark.

- Pressing **Alt+S** (or a split view button) many times in a row no longer opens several splits at once or creates a pile of blank tabs. Presses made while the split is still opening or closing are ignored.
- The volume and Picture-in-Picture controls no longer stop working on pages where one embedded frame (often an ad) is slow to answer. That frame is now skipped instead of failing the whole tab.
- Setting the workspace switcher to **Popup** (floating) now also hides the workspace buttons in the vertical sidebar instead of only in the horizontal bar.
- Fixed the WhatsApp side panel aligning with unwanted right/bottom gaps and clipping horizontally when the content frame is unframed.
- Fixed the Settings category sidebar not scrolling on shorter windows, which made lower categories unreachable.
- Fixed horizontal tabs hiding the new-tab buttons and becoming hard to reach on narrower windows by keeping the new-tab buttons visible and showing left/right scroll buttons whenever tabs overflow.
- Fixed the Protection popover showing the page sharply through it in Liquid glass / Glass modes and updated its option cards, borders, glow and switches to match the active window style and theme.
- Fixed toggling per-workspace isolation logging a normal page reload as an error instead of an informational entry, and clarified late hover-card screenshot messages in the error log.
- Fixed the sticky header on the History tab (`spark://history`) appearing transparent while scrolling in Glass / Liquid glass modes so scrolled entries no longer bleed behind the title, search bar and Clear all button.
- Improved the contrast of the History pop-up surface and its **Clear all** and close (`×`) buttons in Glass / Liquid glass modes so the toolbar behind the pop-up no longer bleeds through.
- Fixed dropdown menus in Settings (such as DNS over HTTPS and History retention) rendering white text on a white background in dark mode.
- Fixed the Settings pop-up showing the active page sharply behind it when **Window blur** (Glass, Liquid glass or Ice) or **Backdrop blur behind dialogs** is enabled.
- Fixed the **QR Code** dialog from the action bar opening behind the active page WebView instead of appearing on top.
- Fixed the **Site permission request** popover showing `undefined` instead of the site domain and locking its buttons and the page behind it when the site changed routes on the same origin (such as Gemini), and allowed dismissing requests via the `×` button or clicking outside.
- Fixed links inside websites that open in a new tab (`target="_blank"`, such as on Gemini, Google and GitHub) being blocked by default by the pop-up blocker; they now open in a new tab while still respecting the ad/tracker shield, keeping sized/positioned pop-up windows gated by **Allow pop-ups**.
- Fixed `Command plugin:dialog|message not allowed by ACL` errors when showing alert or confirmation dialogs (`window.alert` / `window.confirm`) in the UI, and reduced media polling frequency on tabs without active audio or video.
