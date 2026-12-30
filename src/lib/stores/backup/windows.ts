import { currentWindowId } from "../../services/bridge/windows";
import { safeStorage } from "../../services/storage.js";

// Only the main shell owns timers. Signals carry no backup contents or account details.
const prefix = "spark_backup_signal_";
export type Signal = "edit" | "config" | "options" | "drive-sent" | "local" | "restored" | "github";
export const ownsSchedule = () => currentWindowId() === "main";
export function signal(kind: Signal) {
  safeStorage.setItem(prefix + kind, String(Date.now()) + "-" + String(performance.now()));
}
export function onSignal(receive: (kind: Signal) => void) {
  const handler = (event: StorageEvent) => {
    if (event.key?.startsWith(prefix)) receive(event.key.slice(prefix.length) as Signal);
  };
  window.addEventListener("storage", handler);
  return () => window.removeEventListener("storage", handler);
}
