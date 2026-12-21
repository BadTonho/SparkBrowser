import { listen } from "./window-events";
import { invoke, isTauriRuntime } from "./runtime";
import { logIgnored } from "../ignored-error";

export interface MediaPopoverPresentation {
  tabId: string;
  documentKey: string;
  anchor: { left: number; top: number; width: number; height: number };
  volume: number;
  disabled: boolean;
  label: string;
  locale: string;
  theme: { background: string; border: string; accent: string };
}

export interface MediaPopoverAction {
  sessionId: number;
  tabId: string;
  documentKey: string;
  action: "volume" | "dismiss";
  value: number | null;
  reason: string;
}

let syncQueue: Promise<void> = Promise.resolve();
export function setMediaPopover(visible: boolean, sessionId: number, presentation?: MediaPopoverPresentation, restoreFocus = false): Promise<void> {
  if (!isTauriRuntime()) return Promise.resolve();
  syncQueue = syncQueue.catch(logIgnored).then(() =>
    invoke<void>("set_media_popover", { visible, sessionId, presentation: presentation ?? null, restoreFocus })
  );
  return syncQueue;
}

export const onMediaPopoverAction = (callback: (action: MediaPopoverAction) => void) =>
  isTauriRuntime() ? listen<MediaPopoverAction>("media-popover-action", event => callback(event.payload)) : Promise.resolve(() => {});
