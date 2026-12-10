import { createPanelBridge } from "./panel-bridge";
import type { PanelPresentation, PanelViewAction } from "../panel-presentation";

export interface SettingsQuickPopoverEvent {
  sessionId: number;
  sequence: number;
  action: PanelViewAction;
}

const bridge = createPanelBridge<PanelPresentation, SettingsQuickPopoverEvent>("set_quick_settings_popover", "quick-settings-popover-action");
export const setSettingsQuickPopover = (visible: boolean, sessionId: number, presentation?: PanelPresentation, restoreFocus = false): Promise<void> =>
  bridge.set(visible, sessionId, presentation, restoreFocus);
export const onSettingsQuickPopoverAction = bridge.listen;
