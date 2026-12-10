import { createPanelBridge } from "./panel-bridge";
import type { ToolsPresentation, ToolsViewAction } from "../tools-presentation";

export interface ToolsPopoverEvent { sessionId: number; sequence: number; action: ToolsViewAction }
const bridge = createPanelBridge<ToolsPresentation, ToolsPopoverEvent>("set_tools_popover", "tools-popover-action");
export const setToolsPopover = (visible: boolean, sessionId: number, presentation?: ToolsPresentation, restoreFocus = false) =>
  bridge.set(visible, sessionId, presentation, restoreFocus);
export const onToolsPopoverAction = bridge.listen;
