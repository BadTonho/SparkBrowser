import { logIgnored } from "../ignored-error";
import { listen, type UnlistenFn } from "./window-events";
import { invoke, isTauriRuntime } from "./runtime";

export interface PanelBridge<TPresentation, TEvent> {
  set: (
    visible: boolean,
    sessionId: number,
    presentation?: TPresentation,
    restoreFocus?: boolean,
    extra?: Record<string, unknown>,
  ) => Promise<void>;
  listen: (callback: (event: TEvent) => void) => Promise<UnlistenFn>;
}

/**
 * Serializes native panel presentation commands so rapid updates/closes arrive in order
 * without a rejected call poisoning subsequent updates.
 */
export function createPanelBridge<TPresentation, TEvent>(
  command: string,
  eventName: string,
): PanelBridge<TPresentation, TEvent> {
  let queue: Promise<void> = Promise.resolve();
  return {
    set(visible, sessionId, presentation, restoreFocus = false, extra) {
      if (!isTauriRuntime()) return Promise.resolve();
      const args = extra
        ? { visible, sessionId, presentation: presentation ?? null, restoreFocus, ...extra }
        : { visible, sessionId, presentation: presentation ?? null, restoreFocus };
      queue = queue.catch(logIgnored).then(() => invoke<void>(command, args));
      return queue;
    },
    listen(callback) {
      return isTauriRuntime()
        ? listen<TEvent>(eventName, (event) => callback(event.payload))
        : Promise.resolve(() => {});
    },
  };
}
