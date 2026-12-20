import { openSitePermissions } from "../../stores/sitePermissionsStore";
import { restoreClosedTab } from "../../stores/closedTabsStore";
import { openTools } from "../../stores/toolsStore";
import { get } from "svelte/store";
import { privacyStats, flipAdblockShield } from "../../stores/privacyStore";
import { openDownloadsDrawer } from "../../stores/downloadsStore";
import type { CommandItem } from "../../types/browser";
import { tr } from "../../i18n";
import { closeCommandBar } from "../../stores/commandBarStore";
import { shortcutLabel } from "../../stores/shortcutsStore";
import { isSidebarOpen, toggleSidebar, triggerReload, suspendInactiveTabs } from "../../stores/browserStore";
import { openHistoryDrawer } from "../../stores/persistenceStore";
import { openSettingsModal, setActiveSettingsCategory, toggleZenMode, isZenMode } from "../../stores/settingsStore";

type Apply = (title: string, value: string, save: () => Promise<void>) => Promise<void>;

export function browserActions(apply: Apply): CommandItem[] {
  async function toggle(title: string, run: () => unknown, read: () => boolean) {
    const value = !read();
    await apply(title, tr(value ? "settings.on" : "settings.off_ca79"), async () => {
      await run();
      if (read() !== value) throw new Error("Command toggle was not confirmed: " + title);
    });
  }
  return [
      { id: "cmd-tab-diagnostics", title: tr("diagnostics.heading"), subtitle: tr("diagnostics.description"), icon: "◉", badge: tr("commandbar.tools_ea93"), action: async () => { await closeCommandBar(); await openTools("diagnostics"); } },
      { id: "cmd-reopen-tab", title: tr("closed.reopen"), subtitle: tr("closed.reopen_description"), icon: "↶", badge: shortcutLabel("reopen-tab"), action: async () => { await closeCommandBar(); await restoreClosedTab(); } },
      { id: "cmd-closed-tabs", title: tr("closed.heading"), subtitle: tr("closed.description"), icon: "↶", badge: tr("commandbar.tools_ea93"), action: async () => { await closeCommandBar(); await openTools("closed"); } },
      { id: "cmd-site-permissions", title: tr("commandbar.open_site_permissions_a835"), subtitle: tr("commandbar.manage_permissions_for_the_focused_page_adbc"), icon: "\u26BF", badge: tr("commandbar.privacy_54a5"), action: async () => { await closeCommandBar(); await openSitePermissions(); } },
      { id: "cmd-site-search", title: tr("commandbar.configure_site_search_shortcuts_a867"), subtitle: tr("commandbar.add_keyword_searches_5c01"), icon: "\u2315", badge: tr("commandbar.search_49c2"), action: async () => { await closeCommandBar(); setActiveSettingsCategory("search_navigation"); await openSettingsModal(); } },
      { id: "cmd-configure-split-view", title: tr("commandbar.configure_split_view_348c"), subtitle: tr("commandbar.choose_two_workspace_tabs_962a"), icon: "\u25EB", badge: tr("commandbar.tabs_8e5e"), action: async () => { await closeCommandBar(); await openTools("tabs"); } },
      ...(["sessions", "tabs", "notes"] as const).map(section => ({ id: `cmd-tools-${section}`, title: tr(({ sessions: "common.open_sessions", tabs: "common.open_tabs", notes: "common.open_notes" } as const)[section]), subtitle: tr("commandbar.browser_tools_321e"), icon: "\u2637", badge: tr("commandbar.tools_ea93"), action: async () => { await closeCommandBar(); await openTools(section); } })),
      {
        id: "cmd-zen",
        title: tr("commandbar.toggle_zen_focus_mode_eaad"),
        subtitle: tr("commandbar.hide_all_browser_toolbars_for_100_fullscreen_web_p0_ae51", { p0: shortcutLabel("zen") }),
        icon: "leaf",
        badge: shortcutLabel("zen"),
        action: async () => {
          await toggle(tr("commandbar.zen_mode_826b"), toggleZenMode, () => get(isZenMode));
        },
      },
      {
        id: "cmd-downloads",
        title: tr("commandbar.open_download_manager_d563"),
        subtitle: tr("commandbar.view_downloaded_files_or_save_a_url_p0_4a0b", { p0: shortcutLabel("downloads") }),
        icon: "download",
        badge: shortcutLabel("downloads"),
        action: async () => {
          await closeCommandBar();
          await openDownloadsDrawer();
        },
      },
      {
        id: "cmd-settings",
        title: tr("commandbar.open_browser_settings_shortcuts_55cd"),
        subtitle: tr("commandbar.customize_themes_hibernation_timer_view_shortcuts_p0_4bdc", { p0: shortcutLabel("settings") }),
        icon: "settings",
        badge: shortcutLabel("settings"),
        action: async () => {
          await closeCommandBar();
          await openSettingsModal();
        },
      },
      {
        id: "cmd-hibernate",
        title: tr("commandbar.hibernate_inactive_tabs_free_ram_5e90"),
        subtitle: tr("commandbar.suspends_background_webviews_while_keeping_tabs_in_sidebar_16ea"),
        icon: "sleep",
        badge: tr("commandbar.ram_saver_c859"),
        action: async () => {
          await closeCommandBar();
          await suspendInactiveTabs(0);
        },
      },
      {
        id: "cmd-history",
        title: tr("commandbar.open_browsing_history_a45d"),
        subtitle: tr("commandbar.search_or_clear_local_sqlite_history_p0_148b", { p0: shortcutLabel("history") }),
        icon: "clock",
        badge: shortcutLabel("history"),
        action: async () => {
          await closeCommandBar();
          await openHistoryDrawer();
        },
      },
      {
        id: "cmd-adblock",
        title: tr("commandbar.toggle_native_rust_adblock_shield_a0eb"),
        subtitle: tr("commandbar.enable_or_pause_network_cosmetic_tracker_blocking_1652"),
        icon: "shield",
        badge: tr("commandbar.privacy_54a5"),
        action: async () => {
          await toggle(tr("settings.privacy_shield_10ca"), flipAdblockShield, () => get(privacyStats).shield_enabled);
        },
      },
      {
        id: "cmd-toggle-sidebar",
        title: tr("commandbar.toggle_sidebar_1d4c"),
        subtitle: tr("commandbar.collapse_or_expand_the_vertical_tab_bar_p0_b3fc", { p0: shortcutLabel("sidebar") }),
        icon: "ruler",
        badge: shortcutLabel("sidebar"),
        action: async () => {
          await toggle(tr("commandbar.toggle_sidebar_1d4c"), toggleSidebar, () => get(isSidebarOpen));
        },
      },
      {
        id: "cmd-reload",
        title: tr("commandbar.reload_active_tab_89d3"),
        subtitle: tr("commandbar.refresh_the_current_web_page_p0_9ea5", { p0: shortcutLabel("reload-tab") }),
        icon: "refresh",
        badge: shortcutLabel("reload-tab"),
        action: async () => {
          await closeCommandBar();
          await triggerReload();
        },
      },
    ];
}
