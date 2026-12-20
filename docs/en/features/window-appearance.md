# 🪟 Window Background & Surface Customization

> 🌍 **Language:** **English** | [Português (pt-BR)](../../pt-BR/features/window-appearance.md)

Spark Browser provides extensive control over the visual surface and transparency of floating windows, dialogs, popovers, drawers, and the New Tab page (such as **Browser Settings**, **Quick Settings**, **Customize New Tab**, the New Tab search bar, shortcut cards and widgets, **Extensions Manager**, and **History/Downloads Drawers**).

---

## 1. Visual Styles

Users can choose between three surface styles in **Settings → Appearance & Layout**:

### ⬛ Matte
- Provides a completely opaque, uniform matte dark or light surface (`#18181b` in dark mode; `#ffffff` in light mode).
- Disables backdrop blur for users who prefer flat, high-contrast surfaces without transparency.

### 💧 Glass
- Floating windows and menus use a translucent black base in dark mode and a translucent white base in light mode. A thin, uniform border defines the edge.
- Settings in a tab uses a flat black or white background depending on the theme. The Spark palette still colors controls and selections.
- Floating surfaces use a gentler blur than Ice.
- **Adjustable:** Follows the opacity and blur sliders below.
- **Glass type:** With Glass selected, a second option picks **Classic** (the look above) or **Liquid glass**: a clearer, lightly tinted surface with a strong blur, boosted color, a bright edge and inner highlights that catch the light. Both follow the opacity and blur sliders.

### ❄️ Ice
A strong blur, close to the frosted look of the COSMIC desktop:
- **Translucent Tint:** Uses a semi-transparent base surface (`rgba(22, 22, 28, var(--modal-surface-opacity))` in dark mode; `rgba(255, 255, 255, var(--modal-surface-opacity))` in light mode).
- **Deep Blur:** Applies hardware-accelerated `backdrop-filter: blur(var(--modal-surface-blur)) saturate(160%)` that diffuses underlying web pages, wallpapers, or desktop windows.
- **Soft Elevation:** A subtle border and deep ambient drop shadows keep the surface legible.

The saved value of Ice is still `frosted`, so a choice made in an earlier version is kept.

---

## 2. Controls & Configuration

Quick Settings uses more pronounced outlines and higher-contrast labels in both themes. Selected options use the current palette’s accent color.

In **Quick Settings**, select **Top toolbar** or **Right sidebar** under **Action bar position**. Spark remembers this selection independently of the tab layout. Use **Toolbar buttons** to choose which actions appear in either position. To reorder them, hold a button for half a second and drag. In the right sidebar, the settings gear stays at the bottom and the other buttons scroll when space is limited.

The window surface controls are available under **Appearance & Layout** in Browser Settings:

1. **Window Background Style (`settings.window_surface_style`)**:
   - Switch between **Matte**, **Glass** and **Ice** (Matte is enabled by default).
   - **Glass type (`settings.glass_variant`)**: shown only with Glass selected; choose **Classic** (default) or **Liquid glass**.
2. **Window Background Opacity (`settings.window_surface_opacity`)**:
   - The slider sets the background opacity from **30%** to **100%**. At 100%, Glass, Liquid glass and Ice completely hide the content behind the panel.
   - Default value: **70%**.
3. **Window Blur (`settings.window_surface_blur`)**:
   - Adjusts the diffusion radius from **0 px** to **32 px** (Glass and Ice only).
   - Default value: **20 px**.
4. **Apply window style to browser bars**:
   - Applies the selected background to the horizontal tab bar, the left sidebar, the address bar and the action bar in either position. Glass and Ice follow the opacity and blur controls. The option is off by default.
   - Liquid glass keeps the outline on exposed edges. The highlights stop where two browser bars touch.
   - In a restored window, Liquid glass also outlines the full browser perimeter.
5. **Dialog Backdrop Blur (`settings.background_blur_c21c`)**:
   - Controls the separate full-window blur applied behind open dialog overlays (0 to 24 px).

---

## 3. Persistence & Platform Compatibility

- **Persistence:** Spark keeps the window background controls and browser bar setting across sessions. Open browser windows in the same profile share these choices.
- **Cross-Platform:** Glass uses CSS for the translucent surface and blur. How much of the background a WebView can blur depends on the rendering engine and which surfaces it composites together.
- **Native panels.** When a translucent panel needs to blur a page in another webview, Spark uses a temporary image of the visible page. This applies to the Command Bar, centered address bar, suggestions, tab search, resources, video downloads, Quick Settings, Settings, extensions, tools and downloads. The image stays in memory for the panel session. The Command Bar clips window blur to the panel and applies Dialog Backdrop Blur separately. At 100% opacity with dialog blur off, these panels skip the capture.

