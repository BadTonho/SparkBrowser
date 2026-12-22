import { derived, type Readable } from "svelte/store";
import type { MessageKey } from "../../i18n/catalogs";
import { invoke, isTauriRuntime } from "../../services/bridge/runtime";
import { compareVersions } from "../../services/changelog";
import type { PerformanceLevel } from "../../services/performance-mode";
import { openCommandBar } from "../../stores/commandBarStore";
import { lumenEnabled, refreshLumenFlag, syncLumenFlag } from "../../stores/lumenStore";
import { performanceState, setPerformanceLevel } from "../../stores/performanceModeStore";
import {
  initializePipAppearance,
  pipWindowShadow,
  preferNativePip,
  setPipWindowShadow,
  setPreferNativePip,
} from "../../stores/pipAppearanceStore";
import {
  closeSettingsModal,
  loadWorkspaceIsolation,
  requestedSetting,
  setActiveSettingsCategory,
  setWorkspaceIsolationEnabled,
  workspaceIsolation,
  type SettingsCategory,
} from "../../stores/settingsStore";

export type WhatsNewControlSpec =
  | {
      kind: "toggle";
      value: Readable<boolean>;
      set: (enabled: boolean) => void | Promise<void>;
      disabled?: () => boolean;
      onMount?: () => void | Promise<void>;
      errorKey?: MessageKey;
    }
  | {
      kind: "pills";
      value: Readable<string>;
      set: (value: string) => void | Promise<void>;
      options: { value: string; labelKey: MessageKey }[];
      disabled?: () => boolean;
      onMount?: () => void | Promise<void>;
      errorKey?: MessageKey;
    }
  | {
      kind: "action";
      labelKey: MessageKey;
      run: () => void | Promise<void>;
      disabled?: () => boolean;
      errorKey?: MessageKey;
    };

export interface WhatsNewItem {
  id: string;
  /** Release version (e.g. "0.2.5") where this interactive option/feature was introduced. */
  addedIn: string;
  titleKey: MessageKey;
  descriptionKey: MessageKey;
  originCategory: SettingsCategory;
  originLabelKey: MessageKey;
  /** Optional `searchableSettings` id to scroll to and highlight when clicking "Also in ...". */
  originSettingId?: string;
  control: WhatsNewControlSpec;
}

export interface WhatsNewRelease {
  version: string;
  items: WhatsNewItem[];
}

/**
 * Releases from 0.2.3 onward that intentionally shipped with no new interactive controls
 * (for example, bugfix-only releases). Keeps the freshness test passing without fake cards.
 */
export const WHATS_NEW_NO_CONTROLS_RELEASES: string[] = [];

const pipPlayerModeValue = derived(preferNativePip, (native) => (native ? "native" : "spark"));
const performanceLevelValue = derived(performanceState, (state) => state.level);

/**
 * Declarative registry of new interactive controls surfaced in Settings → "What's New".
 * Every entry binds directly to the real live store or command — no duplicated UI logic needed
 * in `WhatsNewSettings.svelte`. Add new options here with `addedIn` set to the release version,
 * and `WHATS_NEW_RELEASES` groups and sorts them newest-first automatically.
 */
export const WHATS_NEW_ITEMS: WhatsNewItem[] = [
  // 0.2.5
  {
    id: "whats-new-pip-player-mode",
    addedIn: "0.2.5",
    titleKey: "settings.pip_player_mode",
    descriptionKey: "settings.pip_player_mode_description",
    originCategory: "appearance_layout",
    originLabelKey: "settings.appearance_layout_a2b1",
    originSettingId: "pip-player-mode",
    control: {
      kind: "pills",
      value: pipPlayerModeValue,
      set: (value) => setPreferNativePip(value === "native"),
      options: [
        { value: "spark", labelKey: "settings.pip_mode_spark" },
        { value: "native", labelKey: "settings.pip_mode_native" },
      ],
    },
  },

  // 0.2.4
  {
    id: "whats-new-command-bar",
    addedIn: "0.2.4",
    titleKey: "settings.whats_new_command_bar_title",
    descriptionKey: "settings.whats_new_command_bar_desc",
    originCategory: "shortcuts",
    originLabelKey: "settings.keyboard_shortcuts_4e09",
    control: {
      kind: "action",
      labelKey: "settings.whats_new_command_bar_action",
      run: async () => {
        await closeSettingsModal(true);
        await openCommandBar();
      },
    },
  },
  {
    id: "whats-new-window-shadows",
    addedIn: "0.2.4",
    titleKey: "settings.pip_window_shadow",
    descriptionKey: "settings.pip_window_shadow_description",
    originCategory: "appearance_layout",
    originLabelKey: "settings.appearance_layout_a2b1",
    originSettingId: "pip-window-shadow",
    control: {
      kind: "toggle",
      value: pipWindowShadow,
      set: (enabled) => setPipWindowShadow(enabled),
      disabled: () => !isTauriRuntime(),
      onMount: () => initializePipAppearance(),
    },
  },
  {
    id: "whats-new-startup-profile",
    addedIn: "0.2.4",
    titleKey: "settings.whats_new_startup_profile_title",
    descriptionKey: "settings.whats_new_startup_profile_desc",
    originCategory: "profiles",
    originLabelKey: "profiles.category",
    originSettingId: "profiles",
    control: {
      kind: "action",
      labelKey: "settings.whats_new_startup_profile_action",
      run: () => {
        requestedSetting.set("profiles");
        setActiveSettingsCategory("profiles");
      },
    },
  },

  // 0.2.3
  {
    id: "whats-new-lumen-engine",
    addedIn: "0.2.3",
    titleKey: "settings.whats_new_lumen_title",
    descriptionKey: "settings.whats_new_lumen_desc",
    originCategory: "diagnostics",
    originLabelKey: "settings.local_diagnostics_271b",
    control: {
      kind: "toggle",
      value: lumenEnabled,
      disabled: () => !isTauriRuntime(),
      onMount: () => refreshLumenFlag(),
      errorKey: "settings.experiments_error",
      set: async (enabled) => {
        if (!isTauriRuntime()) return;
        await invoke("set_experimental_flag", { name: "lumen_engine", enabled });
        syncLumenFlag(enabled);
      },
    },
  },
  {
    id: "whats-new-performance-level",
    addedIn: "0.2.3",
    titleKey: "settings.whats_new_ultra_title",
    descriptionKey: "settings.whats_new_ultra_desc",
    originCategory: "performance_privacy",
    originLabelKey: "settings.performance_privacy_41ef",
    control: {
      kind: "pills",
      value: performanceLevelValue,
      set: (value) => setPerformanceLevel(value as PerformanceLevel),
      options: [
        { value: "off", labelKey: "settings.whats_new_perf_off" },
        { value: "performance", labelKey: "settings.whats_new_perf_on" },
        { value: "ultra", labelKey: "settings.whats_new_perf_ultra" },
      ],
    },
  },
  {
    id: "whats-new-workspace-isolation",
    addedIn: "0.2.3",
    titleKey: "settings.whats_new_isolation_title",
    descriptionKey: "settings.whats_new_isolation_desc",
    originCategory: "workspaces",
    originLabelKey: "settings.workspaces_theme_0497",
    control: {
      kind: "toggle",
      value: workspaceIsolation,
      set: (enabled) => setWorkspaceIsolationEnabled(enabled),
      onMount: () => loadWorkspaceIsolation(),
    },
  },
];

function groupByRelease(items: WhatsNewItem[]): WhatsNewRelease[] {
  const byVersion = new Map<string, WhatsNewItem[]>();
  for (const item of items) {
    const list = byVersion.get(item.addedIn);
    if (list) list.push(item);
    else byVersion.set(item.addedIn, [item]);
  }
  return [...byVersion.entries()]
    .sort(([a], [b]) => compareVersions(b, a))
    .map(([version, releaseItems]) => ({ version, items: releaseItems }));
}

export const WHATS_NEW_RELEASES: WhatsNewRelease[] = groupByRelease(WHATS_NEW_ITEMS);
