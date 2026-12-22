import { createPanelBridge } from "./panel-bridge";
import type { PanelPresentation, PanelViewAction } from "../panel-presentation";

export interface TitlebarMenuPopoverEvent {
  sessionId: number;
  sequence: number;
  action: PanelViewAction;
}

const bridge = createPanelBridge<PanelPresentation, TitlebarMenuPopoverEvent>("set_titlebar_menu_popover", "titlebar-menu-popover-action");
export const setTitlebarMenuPopover = (visible: boolean, sessionId: number, presentation?: PanelPresentation, restoreFocus = false): Promise<void> =>
  bridge.set(visible, sessionId, presentation, restoreFocus);
export const onTitlebarMenuPopoverAction = bridge.listen;
