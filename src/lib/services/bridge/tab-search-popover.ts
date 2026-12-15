import { invoke, isTauriRuntime } from "./runtime";
import { listen, type UnlistenFn } from "./window-events";
import type { PanelPresentation, PanelViewAction } from "../panel-presentation";
import { logIgnored } from "../ignored-error";

export interface TabSearchPopoverEvent {
  sessionId: number;
  sequence: number;
  action: PanelViewAction;
}

let queue: Promise<void> = Promise.resolve();

export function setTabSearchPopover(
  visible: boolean,
  sessionId: number,
  presentation?: PanelPresentation,
  restoreFocus = false,
  animateClose = false,
): Promise<void> {
  if (!isTauriRuntime()) return Promise.resolve();
  queue = queue
    .catch(logIgnored)
    .then(() =>
      invoke<void>("set_tab_search_popover", {
        visible,
        sessionId,
        presentation: presentation ?? null,
        restoreFocus,
        animateClose,
      }),
    );
  return queue;
}

export const onTabSearchPopoverAction = (
  callback: (event: TabSearchPopoverEvent) => void,
): Promise<UnlistenFn> =>
  isTauriRuntime()
    ? listen<TabSearchPopoverEvent>("tab-search-popover-action", event => callback(event.payload))
    : Promise.resolve(() => {});
