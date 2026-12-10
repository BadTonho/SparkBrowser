import { preparePanel, type PanelName } from "../services/bridge/panels";

/** Wait briefly on hover so sweeping the pointer across the toolbar never spawns unused WebViews. */
const HOVER_DWELL_MS = 220;
/** Panels after the first are only needed on a later click, so they must not compete with the one being opened now. */
const FOLLOW_UP_DELAY_MS = 800;

/**
 * Prepares a panel when the user intentionally hovers its button (after a short dwell),
 * focuses it or presses it. Leaving the button cancels any pending hover or follow-up warm-up.
 */
export function prepares(node: HTMLElement, panels: PanelName | PanelName[]) {
  let list = Array.isArray(panels) ? panels : [panels];
  const timers = new Set<ReturnType<typeof setTimeout>>();
  const cancelPending = () => {
    timers.forEach(clearTimeout);
    timers.clear();
  };
  const schedule = (fn: () => void, delayMs: number) => {
    const timer = setTimeout(() => {
      timers.delete(timer);
      fn();
    }, delayMs);
    timers.add(timer);
  };
  const prepareNow = () => {
    cancelPending();
    const [first, ...followUps] = list;
    if (first) preparePanel(first);
    for (const panel of followUps) {
      schedule(() => preparePanel(panel), FOLLOW_UP_DELAY_MS);
    }
  };
  const onHover = () => {
    cancelPending();
    schedule(prepareNow, HOVER_DWELL_MS);
  };
  node.addEventListener("pointerenter", onHover, { passive: true });
  node.addEventListener("pointerleave", cancelPending, { passive: true });
  node.addEventListener("focus", prepareNow, { passive: true });
  node.addEventListener("blur", cancelPending, { passive: true });
  node.addEventListener("pointerdown", prepareNow, { passive: true });
  return {
    update(next: PanelName | PanelName[]) { list = Array.isArray(next) ? next : [next]; },
    destroy() {
      node.removeEventListener("pointerenter", onHover);
      node.removeEventListener("pointerleave", cancelPending);
      node.removeEventListener("focus", prepareNow);
      node.removeEventListener("blur", cancelPending);
      node.removeEventListener("pointerdown", prepareNow);
      cancelPending();
    },
  };
}
