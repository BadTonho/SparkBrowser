import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { invoke, isTauriRuntime } from "./runtime";
import { settleOverlayVisibility } from "./overlays";
import { logIgnored } from "../ignored-error";
import type { PanelPresentation, PanelViewAction } from "../panel-presentation";

export interface ExtensionsPopoverEvent { sessionId: number; sequence: number; action: PanelViewAction }
let queue: Promise<void> = Promise.resolve();
export function setExtensionsPopover(visible: boolean, sessionId: number, presentation?: PanelPresentation, restoreFocus = false): Promise<void> {
  if (!isTauriRuntime()) return Promise.resolve();
  queue = queue.catch(logIgnored).then(async () => {
    if (visible) await settleOverlayVisibility();
    await invoke<void>("set_extensions_popover", { visible, sessionId, presentation: presentation ?? null, restoreFocus });
  });
  return queue;
}
export const onExtensionsPopoverAction = (callback: (event: ExtensionsPopoverEvent) => void): Promise<UnlistenFn> =>
  isTauriRuntime() ? listen<ExtensionsPopoverEvent>("extensions-popover-action", event => callback(event.payload)) : Promise.resolve(() => {});
