import type { MessageKey } from "../../i18n/catalogs";
import type { SettingsCategory } from "../../stores/settingsStore";

export type WhatsNewControl =
  | "lumen_engine"
  | "performance_level"
  | "workspace_isolation";

export interface WhatsNewItem {
  id: string;
  titleKey: MessageKey;
  descriptionKey: MessageKey;
  originCategory: SettingsCategory;
  originLabelKey: MessageKey;
  control: WhatsNewControl;
}

export interface WhatsNewRelease {
  version: string;
  items: WhatsNewItem[];
}

/**
 * Versioned registry of new interactive settings surfaced in the "What's New" sidebar section.
 * Every control listed here stays in its normal section too and shares the exact same live store.
 * When shipping a new release, prepend a new entry here so its new options appear automatically.
 */
export const WHATS_NEW_RELEASES: WhatsNewRelease[] = [
  {
    version: "0.2.3",
    items: [
      {
        id: "whats-new-lumen-engine",
        titleKey: "settings.whats_new_lumen_title",
        descriptionKey: "settings.whats_new_lumen_desc",
        originCategory: "diagnostics",
        originLabelKey: "settings.local_diagnostics_271b",
        control: "lumen_engine",
      },
      {
        id: "whats-new-performance-level",
        titleKey: "settings.whats_new_ultra_title",
        descriptionKey: "settings.whats_new_ultra_desc",
        originCategory: "performance_privacy",
        originLabelKey: "settings.performance_privacy_41ef",
        control: "performance_level",
      },
      {
        id: "whats-new-workspace-isolation",
        titleKey: "settings.whats_new_isolation_title",
        descriptionKey: "settings.whats_new_isolation_desc",
        originCategory: "workspaces",
        originLabelKey: "settings.workspaces_theme_0497",
        control: "workspace_isolation",
      },
    ],
  },
];
