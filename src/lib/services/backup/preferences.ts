import { get } from "svelte/store";
import { languagePreference, setLanguage } from "../../i18n";
import { safeStorage } from "../storage.js";
import { UserError } from "../user-errors.js";
import {
  askDownloadDestination, autoHibernateMode, colorPalette, compactToolbar, customPaletteColor,
  defaultSearchEngine, glassVariant, hibernationExemptions, overlayBlurPx, residentTabLimit,
  setAskDownloadDestination, setAutoHibernateMode, setColorPalette, setCompactToolbar,
  setCustomPaletteColor, setDefaultSearchEngine, setGlassVariant, setHibernationExemptions,
  setOverlayBlurPx, setResidentTabLimit, setShowBookmarksBar, setTabLayout, setThemeMode,
  setThemedBrowserBars, setWideAddressBar, setWindowSurfaceBlurPx, setWindowSurfaceOpacity,
  setWindowSurfaceStyle, setWorkspaceSwitcherDisplay, showBookmarksBar, tabLayout, themeMode,
  themedBrowserBars, wideAddressBar, windowSurfaceBlurPx, windowSurfaceOpacity, windowSurfaceStyle,
  workspaceSwitcherDisplay, workspaceIsolation, setWorkspaceIsolationEnabled,
  settingsDisplayMode, restoreSettingsDisplayMode,
} from "../../stores/settingsStore";
import { toolbarLocation, setToolbarLocation } from "../../stores/toolbarLocationStore";
import { shownTitlebarActions, titlebarActionOrder, type TitlebarAction } from "../../stores/titlebarActionsStore";
import { keyboardShortcuts, restoreShortcutMap } from "../../stores/shortcutsStore";
import { setImportedUpdateChannel, updateState } from "../../stores/updatesStore";
import type { BackupAppearance, BackupPreferences } from "../../types/backup";
import { pipWindowShadow, setPipWindowShadow } from "../../stores/pipAppearanceStore";
import { setAutoSkipAds, privacyStats } from "../../stores/privacyStore";
import { PIP_SHADOW_STORAGE_KEY } from "../pip-shadow-preference.js";
import { logIgnored } from "../ignored-error";

const WALLPAPER_PRESETS_KEY = "spark.wallpaperPresets.v1";
const ACTIVE_WALLPAPER_KEY = "spark_custom_background";

function readWallpaperPresets(): unknown[] {
  try {
    const raw = JSON.parse(safeStorage.getItem(WALLPAPER_PRESETS_KEY) ?? "null");
    return raw && Array.isArray(raw.items) ? raw.items.slice(0, 100) : [];
  } catch (error) {
    logIgnored(error);
    return [];
  }
}

function captureAppearance(): BackupAppearance {
  const accent = get(customPaletteColor);
  return {
    theme: get(themeMode),
    palette: get(colorPalette),
    custom_accent: /^#[0-9a-f]{6}$/i.test(accent) ? accent : undefined,
    window_style: get(windowSurfaceStyle),
    glass_variant: get(glassVariant),
    modal_opacity: get(windowSurfaceOpacity),
    modal_blur: get(windowSurfaceBlurPx),
    themed_browser_bars: get(themedBrowserBars),
    toolbar_location: get(toolbarLocation),
    compact_toolbar: get(compactToolbar),
    wide_address_bar: get(wideAddressBar),
    titlebar_action_order: [...get(titlebarActionOrder)],
    shown_titlebar_actions: [...get(shownTitlebarActions)],
  };
}

export function capturePreferences(): BackupPreferences {
  const activeWallpaper = safeStorage.getItem(ACTIVE_WALLPAPER_KEY);
  return {
    auto_skip_ads_enabled: get(privacyStats).auto_skip_ads_enabled,
    pip_window_shadow: get(pipWindowShadow),
    workspace_isolation: get(workspaceIsolation),
    settings_display: get(settingsDisplayMode),
    tab_layout: get(tabLayout),
    show_bookmarks_bar: get(showBookmarksBar),
    overlay_blur_px: get(overlayBlurPx),
    workspace_switcher_display: get(workspaceSwitcherDisplay),
    default_search_engine: get(defaultSearchEngine),
    auto_hibernate_mode: get(autoHibernateMode),
    resident_limit: get(residentTabLimit),
    hibernation_exemptions: get(hibernationExemptions),
    ask_download_destination: get(askDownloadDestination),
    language: get(languagePreference),
    keyboard_shortcuts: get(keyboardShortcuts),
    update_channel: get(updateState).channel,
    appearance: captureAppearance(),
    wallpaper_presets: readWallpaperPresets(),
    active_wallpaper: activeWallpaper ? activeWallpaper.slice(0, 128) : undefined,
  };
}
export async function applyBackupPreferences(p: BackupPreferences): Promise<void> {
  // Verify durable writes explicitly; existing setters intentionally tolerate storage failures.
  const entries: [string, string][] = [
    ["spark_tab_layout", p.tab_layout], ["spark_show_bookmarks_bar", String(p.show_bookmarks_bar)], ["spark_overlay_blur_px", String(p.overlay_blur_px)],
    ["spark_workspace_switcher_display", p.workspace_switcher_display], ["spark_default_search_engine", p.default_search_engine],
    ["spark_auto_hibernate_mode", String(p.auto_hibernate_mode)], ["spark_resident_limit", String(p.resident_limit)],
    ["spark_hibernation_exemptions", JSON.stringify(p.hibernation_exemptions ?? [])], ["spark_ask_download_destination", String(p.ask_download_destination ?? true)],
    ["spark_language", p.language], ["spark_keyboard_shortcuts", JSON.stringify(p.keyboard_shortcuts)],
    ["spark_settings_display", p.settings_display ?? "popup"],
  ];
  for (const [key, value] of entries) if (!safeStorage.setItem(key, value)) throw new UserError("storage.failed", "Backup preference writes remain pending");
  restoreSettingsDisplayMode(p.settings_display ?? "popup");
  setTabLayout(p.tab_layout); setShowBookmarksBar(p.show_bookmarks_bar); setOverlayBlurPx(p.overlay_blur_px);
  setWorkspaceSwitcherDisplay(p.workspace_switcher_display); setDefaultSearchEngine(p.default_search_engine); setAutoHibernateMode(p.auto_hibernate_mode);
  await setHibernationExemptions(p.hibernation_exemptions ?? []); await setAskDownloadDestination(p.ask_download_destination ?? true);
  await setAutoSkipAds(p.auto_skip_ads_enabled??false);
  await setPipWindowShadow(p.pip_window_shadow??false);
  if (safeStorage.getItem(PIP_SHADOW_STORAGE_KEY)!==String(p.pip_window_shadow??false)) throw new UserError("storage.failed", "Floating window preference remains pending");
  await setWorkspaceIsolationEnabled(p.workspace_isolation??false);
  if (!setLanguage(p.language)) throw new UserError("storage.failed", "Language preference remains pending");
  await restoreShortcutMap(p.keyboard_shortcuts);
  await setResidentTabLimit(p.resident_limit);
  await setImportedUpdateChannel(p.update_channel);
  if (p.appearance) {
    const a = p.appearance;
    if (a.theme === "dark" || a.theme === "light") setThemeMode(a.theme);
    setColorPalette(a.palette as Parameters<typeof setColorPalette>[0]);
    if (a.custom_accent && /^#[0-9a-f]{6}$/i.test(a.custom_accent)) setCustomPaletteColor(a.custom_accent);
    if (a.window_style === "solid" || a.window_style === "glass" || a.window_style === "frosted") setWindowSurfaceStyle(a.window_style);
    if (a.glass_variant === "classic" || a.glass_variant === "liquid") setGlassVariant(a.glass_variant);
    setWindowSurfaceOpacity(a.modal_opacity > 0 && a.modal_opacity <= 1 ? a.modal_opacity * 100 : a.modal_opacity);
    setWindowSurfaceBlurPx(a.modal_blur);
    setThemedBrowserBars(a.themed_browser_bars);
    if (a.toolbar_location === "top" || a.toolbar_location === "sidebar") setToolbarLocation(a.toolbar_location);
    setCompactToolbar(a.compact_toolbar);
    setWideAddressBar(a.wide_address_bar);
    if (a.titlebar_action_order?.length) {
      safeStorage.setItem("spark_titlebar_action_order_v2", JSON.stringify(a.titlebar_action_order));
      titlebarActionOrder.set(a.titlebar_action_order as TitlebarAction[]);
    }
    if (a.shown_titlebar_actions?.length) {
      safeStorage.setItem("spark_titlebar_actions_shown", JSON.stringify(a.shown_titlebar_actions));
      shownTitlebarActions.set(a.shown_titlebar_actions as TitlebarAction[]);
    }
  }
  if (p.wallpaper_presets?.length) {
    const existing = readWallpaperPresets();
    const seen = new Set(existing.map((item) => (item as { id?: string })?.id).filter(Boolean));
    const merged = [...existing];
    for (const item of p.wallpaper_presets) {
      const id = (item as { id?: string })?.id;
      if (id && !seen.has(id) && merged.length < 100) {
        seen.add(id);
        merged.push(item);
      }
    }
    safeStorage.setItem(WALLPAPER_PRESETS_KEY, JSON.stringify({ version: 1, items: merged }));
  }
  if (p.active_wallpaper) {
    safeStorage.setItem(ACTIVE_WALLPAPER_KEY, p.active_wallpaper);
  }
}
