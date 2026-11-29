import { writable, derived } from "svelte/store";
import { safeStorage } from "../services/storage.js";
import { AUTO_SKIP_STORAGE_KEY, readLegacyAutoSkip } from "../services/auto-skip-preference.js";
import { setNativeAutoSkipAds } from "../services/bridge/privacy";
import { logIgnored } from "../services/ignored-error";
import { describeError, UserError } from "../services/user-errors.js";
import type { PrivacyStats } from "../types/browser";
import {
  fetchPrivacyStats,
  toggleAdblockShield,
  isTauriRuntime,
} from "../services/tauri-bridge";

const confirmedPrivacyStats = writable<PrivacyStats>({
  shield_enabled: true,
  auto_skip_ads_enabled: false,
  blocked_count: 0,
  hibernated_tabs_count: 0,
  supports_live_policy_updates: false,
});
export const privacyStats = { subscribe: confirmedPrivacyStats.subscribe };

const autoSkipPending = writable(0);
const shieldBusy = writable(false);
export const privacyBusy = derived([autoSkipPending, shieldBusy], ([pending, shield]) => pending > 0 || shield);
export const privacyError = writable("");

export async function setAutoSkipAds(enabled: boolean): Promise<void> {
  privacyError.set("");
  autoSkipPending.update(pending => pending + 1);
  try {
    if (isTauriRuntime()) {
      applyPrivacyStats(await setNativeAutoSkipAds(enabled));
    } else {
      if (!safeStorage.setItem(AUTO_SKIP_STORAGE_KEY, String(enabled))) {
        throw new UserError("storage.failed", "Could not save Auto skip ads preference");
      }
      confirmedPrivacyStats.update(stats => ({ ...stats, auto_skip_ads_enabled: enabled }));
    }
  }
  catch (error) { privacyError.set(describeError(error)); throw error; }
  finally { autoSkipPending.update(pending => pending - 1); }
}

export async function initializePrivacyStats(): Promise<void> {
  const revision = privacyRevision;
  const initial = await fetchPrivacyStats();
  if (privacyRevision === revision) applyPrivacyStats(initial);
  const legacy = readLegacyAutoSkip(safeStorage);
  if (legacy === undefined) return;
  if (!isTauriRuntime()) {
    confirmedPrivacyStats.update(stats => ({ ...stats, auto_skip_ads_enabled: legacy }));
    return;
  }
  autoSkipPending.update(pending => pending + 1);
  try {
    applyPrivacyStats(await setNativeAutoSkipAds(legacy, true));
    if (!safeStorage.removeItem(AUTO_SKIP_STORAGE_KEY)) {
      logIgnored(new Error("Could not remove the migrated Auto skip ads preference from local storage"));
    }
  } catch (error) { privacyError.set(describeError(error)); }
  finally { autoSkipPending.update(pending => pending - 1); }
}

export async function flipAdblockShield(): Promise<void> {
  shieldBusy.set(true);
  privacyError.set("");
  try {
    if (!isTauriRuntime()) {
      confirmedPrivacyStats.update((s) => ({ ...s, shield_enabled: !s.shield_enabled }));
      return;
    }
    const updated = await toggleAdblockShield();
    applyPrivacyStats(updated);
  } catch (error) { privacyError.set(describeError(error)); throw error; }
  finally { shieldBusy.set(false); }
}


let privacyRevision = 0;
export function applyPrivacyStats(stats: PrivacyStats): void {
  privacyRevision++;
  confirmedPrivacyStats.set(stats);
}
