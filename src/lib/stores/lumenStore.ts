import { get, writable } from "svelte/store";
import { invoke, isTauriRuntime } from "../services/bridge/runtime";
import { setOverlayVisibility } from "../services/bridge/overlays";
import {
  closeLumenPage,
  interactLumenPage,
  openLumenPage,
  type LumenAction,
  type LumenFrame,
} from "../services/bridge/lumen";
import { describeError } from "../services/user-errors.js";
import { logIgnored } from "../services/ignored-error";

export const lumenEnabled = writable<boolean>(false);
export const isLumenOpen = writable<boolean>(false);
export const lumenTabId = writable<string | null>(null);
export const lumenFrame = writable<LumenFrame | null>(null);
export const lumenLoading = writable<boolean>(false);
export const lumenError = writable<string | null>(null);

export async function refreshLumenFlag(): Promise<void> {
  if (!isTauriRuntime()) return;
  try {
    const flags = await invoke<{ compact_feed_cards: boolean; lumen_engine?: boolean }>(
      "get_experimental_flags",
    );
    const enabled = Boolean(flags.lumen_engine);
    lumenEnabled.set(enabled);
    if (!enabled && get(isLumenOpen)) {
      await closeLumenMode();
    }
  } catch (error) {
    logIgnored(error);
  }
}

export function syncLumenFlag(enabled: boolean): void {
  lumenEnabled.set(enabled);
  if (!enabled && get(isLumenOpen)) {
    void closeLumenMode();
  }
}

// One ordered command stream per open viewport. Closing detaches it immediately.
let revision = 0;
let commands = Promise.resolve();
let closing = Promise.resolve();
// Commands sent and not answered yet, so page time never piles up behind a slow page.
let pending = 0;

const SILENT = new Set<LumenAction["kind"]>(["hover", "scroll", "key", "text", "tick", "resize"]);

/** Replies without pixels mean "unchanged": keep the ones already shown. */
function showFrame(frame: LumenFrame): void {
  lumenFrame.update((previous) => ({ ...frame, pixels: frame.pixels ?? previous?.pixels ?? null }));
}

export function openLumenMode(
  tabId: string,
  url: string,
  width = 1024,
  height = 720,
): Promise<void> {
  if (!tabId || !url) return Promise.resolve();
  const request = ++revision;
  lumenTabId.set(tabId);
  lumenLoading.set(true);
  lumenError.set(null);
  isLumenOpen.set(true);
  commands = commands.then(async () => {
    if (request !== revision) return;
    try {
      await closing;
      if (request !== revision) return;
      await setOverlayVisibility(true, "lumen-engine");
      if (request !== revision || !isTauriRuntime()) return;
      const frame = await openLumenPage(tabId, url, Math.round(width), Math.round(height));
      if (request === revision) showFrame(frame);
    } catch (error) {
      if (request === revision) lumenError.set(describeError(error));
      else logIgnored(error);
    } finally {
      if (request === revision) lumenLoading.set(false);
    }
  });
  return commands;
}

export function sendLumenAction(action: LumenAction): Promise<void> {
  const tabId = get(lumenTabId);
  if (!tabId || !get(isLumenOpen) || !isTauriRuntime()) return Promise.resolve();
  const request = revision;
  const silent = SILENT.has(action.kind);
  ++pending;
  commands = commands.then(async () => {
    try {
      if (request !== revision || !get(lumenFrame) || get(lumenError)) return;
      if (!silent) lumenLoading.set(true);
      const frame = await interactLumenPage(tabId, action);
      if (request === revision) showFrame(frame);
    } catch (error) {
      // Losing the content process ends the view, whatever the action was.
      const lost = String(error).includes("lumen.worker_lost");
      if ((lost || !silent) && request === revision) lumenError.set(describeError(error));
      else logIgnored(error);
    } finally {
      --pending;
      if (!silent && request === revision) lumenLoading.set(false);
    }
  });
  return commands;
}

/** Advances page timers and animations, unless the engine is still busy with earlier commands. */
export function tickLumen(elapsedMs: number): Promise<void> {
  if (pending > 0) return Promise.resolve();
  return sendLumenAction({ kind: "tick", elapsed_ms: Math.max(0, Math.round(elapsedMs)) });
}

export async function closeLumenMode(): Promise<void> {
  const tabId = get(lumenTabId);
  if (!tabId) return;
  ++revision;
  commands = Promise.resolve();
  isLumenOpen.set(false);
  lumenTabId.set(null);
  lumenFrame.set(null);
  lumenError.set(null);
  lumenLoading.set(false);
  if (isTauriRuntime()) {
    closing = closing.then(() => closeLumenPage(tabId)).catch(logIgnored);
  }
  await Promise.all([closing, setOverlayVisibility(false, "lumen-engine").catch(logIgnored)]);
}
