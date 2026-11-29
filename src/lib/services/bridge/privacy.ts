import { invoke } from "./runtime";

import type { PrivacyStats } from "../../types/browser";

import { isTauriRuntime } from "./runtime";

export async function fetchPrivacyStats(): Promise<PrivacyStats> {
  if(!isTauriRuntime()) {
    return {
      shield_enabled: true,
      auto_skip_ads_enabled: false,
      blocked_count: 0,
      hibernated_tabs_count: 0, supports_live_policy_updates: false,
    };
  }
  return await invoke<PrivacyStats>("get_privacy_stats");
}

export async function toggleAdblockShield(): Promise<PrivacyStats> {
  if(!isTauriRuntime()) {
    return {
      shield_enabled: true,
      auto_skip_ads_enabled: false,
      blocked_count: 0,
      hibernated_tabs_count: 0, supports_live_policy_updates: false,
    };
  }
  return await invoke<PrivacyStats>("toggle_adblock_shield");
}

export type CookiePolicy = "block_third_party" | "allow_all" | "block_all";

export interface SiteProtection {
  shieldsUp: boolean;
  blockTrackers: boolean;
  blockScripts: boolean;
  blockFingerprinting: boolean;
  cookiePolicy: CookiePolicy;
  forgetOnClose: boolean;
}

export interface SiteProtectionSummary {
  host: string | null;
  protection: SiteProtection;
  siteBlockedCount: number;
}

export interface FilterListInfo {
  name: string;
  source: string;
  ruleCount: number;
  updatedAtMs: number | null;
}

export const DEFAULT_SITE_PROTECTION: SiteProtection = {
  shieldsUp: true,
  blockTrackers: true,
  blockScripts: false,
  blockFingerprinting: true,
  cookiePolicy: "block_third_party",
  forgetOnClose: false,
};

export async function setNativeAutoSkipAds(enabled: boolean, fromLegacyStorage = false): Promise<PrivacyStats> {
  return invoke<PrivacyStats>("set_auto_skip_ads", { enabled, fromLegacyStorage });
}

export async function fetchSiteProtection(url: string): Promise<SiteProtectionSummary> {
  if (!isTauriRuntime()) {
    return { host: null, protection: { ...DEFAULT_SITE_PROTECTION }, siteBlockedCount: 0 };
  }
  return invoke<SiteProtectionSummary>("get_site_protection", { url });
}

export async function updateSiteProtection(url: string, protection: SiteProtection): Promise<SiteProtectionSummary> {
  if (!isTauriRuntime()) {
    return { host: null, protection, siteBlockedCount: 0 };
  }
  return invoke<SiteProtectionSummary>("set_site_protection", { url, protection });
}

export async function fetchFilterListsStatus(): Promise<FilterListInfo[]> {
  if (!isTauriRuntime()) {
    return [
      { name: "EasyList", source: "https://easylist.to/easylist/easylist.txt", ruleCount: 0, updatedAtMs: null },
      { name: "EasyPrivacy", source: "https://easylist.to/easylist/easyprivacy.txt", ruleCount: 0, updatedAtMs: null },
      { name: "NoCoin", source: "https://raw.githubusercontent.com/hoshsadiq/adblock-nocoin-list/master/nocoin.txt", ruleCount: 0, updatedAtMs: null },
    ];
  }
  return invoke<FilterListInfo[]>("get_filter_lists_status");
}
