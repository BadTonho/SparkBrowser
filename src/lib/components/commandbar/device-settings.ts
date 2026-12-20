import { get, writable } from "svelte/store";
import { fetchPrivacySettings, type PrivacySettings } from "../../services/bridge/privacy-settings";
import { isTauriRuntime } from "../../services/bridge/runtime";
import { graphicsError, refreshGraphics } from "../../stores/graphicsStore";
import { networkError, refreshNetwork } from "../../stores/networkStore";
import { logIgnored } from "../../services/ignored-error";

// Device settings normally load when their Settings section mounts. Never offer
// an edit based on the preview defaults or an earlier command session.
export const devicePrivacy = writable<PrivacySettings | null>(null);
export const graphicsReady = writable(false);
export const networkReady = writable(false);
export function loadDeviceSettings() {
  if (!isTauriRuntime()) return;
  let active = true;
  devicePrivacy.set(null);
  graphicsReady.set(false);
  networkReady.set(false);
  void fetchPrivacySettings().then(value => {
    if (active) devicePrivacy.set(value);
  }).catch(logIgnored);
  void refreshGraphics().then(() => {
    if (active && !get(graphicsError)) graphicsReady.set(true);
  }).catch(logIgnored);
  void refreshNetwork().then(() => {
    if (active && !get(networkError)) networkReady.set(true);
  }).catch(logIgnored);
  return () => { active = false; };
}
