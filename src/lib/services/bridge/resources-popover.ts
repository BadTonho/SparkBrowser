import { createPanelBridge } from "./panel-bridge";
import type { PanelPresentation, PanelViewAction } from "../panel-presentation";

export interface ResourcesPopoverEvent { sessionId: number; sequence: number; action: PanelViewAction }
const bridge = createPanelBridge<PanelPresentation, ResourcesPopoverEvent>("set_resources_popover", "resources-popover-action");
export const setResourcesPopover = (visible: boolean, sessionId: number, presentation?: PanelPresentation, restoreFocus = false): Promise<void> =>
  bridge.set(visible, sessionId, presentation, restoreFocus);
export const onResourcesPopoverAction = bridge.listen;
