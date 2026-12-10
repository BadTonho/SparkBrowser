import { createPanelBridge } from "./panel-bridge";
import type { PanelPresentation, PanelViewAction } from "../panel-presentation";

export interface SuggestionsPopoverEvent { sessionId: number; sequence: number; action: PanelViewAction }
const bridge = createPanelBridge<PanelPresentation, SuggestionsPopoverEvent>("set_suggestions_popover", "suggestions-popover-action");
export const setSuggestionsPopover = (visible: boolean, sessionId: number, presentation?: PanelPresentation, restoreFocus = false, animateClose = false) =>
  bridge.set(visible, sessionId, presentation, restoreFocus, { animateClose });
export const onSuggestionsPopoverAction = bridge.listen;
