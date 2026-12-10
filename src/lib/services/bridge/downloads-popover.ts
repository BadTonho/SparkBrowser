import { createPanelBridge } from "./panel-bridge";
import type { PanelPresentation, PanelViewAction } from "../panel-presentation";

export interface DownloadsPopoverEvent { sessionId: number; sequence: number; action: PanelViewAction }
const bridge = createPanelBridge<PanelPresentation, DownloadsPopoverEvent>("set_downloads_popover", "downloads-popover-action");
export const setDownloadsPopover = (visible: boolean, sessionId: number, presentation?: PanelPresentation, restoreFocus = false) =>
  bridge.set(visible, sessionId, presentation, restoreFocus);
export const onDownloadsPopoverAction = bridge.listen;
