import type { MemoryTab } from "../services/resource-limits";
import { logIgnored } from "../services/ignored-error";
import { writable } from "svelte/store";
import { invoke, isTauriRuntime } from "../services/tauri-bridge";

export const tabsMemory = writable<Record<string, number>>({});

const lastKnownMemory: Record<string, number> = {};
const DEFAULT_SAVINGS_BYTES = 95 * 1024 * 1024; // ~95 MB typical WebView2 footprint

let lastFetch = 0;
interface Sample { memory: Record<string, number>; tabs: MemoryTab[] }
let current: Promise<Sample | null> | undefined;

async function readSample(): Promise<Sample | null> {
  try {
    const sample = await invoke<Sample>("get_tabs_memory", { policy: true });
    const { memory } = sample;
    for (const id of Object.keys(lastKnownMemory)) if (!Object.hasOwn(memory, id)) delete lastKnownMemory[id];
    for (const [id, bytes] of Object.entries(memory)) if (bytes > 0) lastKnownMemory[id] = bytes;
    tabsMemory.set(memory);
    lastFetch = Date.now();
    return sample;
  } catch (error) {
    logIgnored(error);
    return null;
  }
}

export async function refreshTabsMemory(force = false): Promise<Sample | null> {
  if (!isTauriRuntime() || (!force && Date.now() - lastFetch < 2000)) return null;
  current ??= readSample().finally(() => { current = undefined; });
  return current;
}

export function formatTabMemory(bytes?: number, unavailable = "—"): string {
  if (bytes == null || bytes === 0) return unavailable;
  const mb = Math.round(bytes / (1024 * 1024));
  if (mb < 1) return "< 1 MB";
  return `${mb} MB`;
}

export function getTabSavingsBytes(tabId: string): number {
  return lastKnownMemory[tabId] ?? DEFAULT_SAVINGS_BYTES;
}

export function formatTabSavings(tabId: string): string {
  const bytes = getTabSavingsBytes(tabId);
  const mb = Math.round(bytes / (1024 * 1024));
  return `~${mb} MB`;
}
