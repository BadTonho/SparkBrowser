import { reducedMotion } from "./motion";

/**
 * The copy of a tab that follows the pointer while the tab is dragged. It is a clone of the real tab
 * element. It snaps to the drop slot on the strip and follows the original grab point elsewhere.
 */
export interface TabGhost {
  move(x: number, y: number, slotLeft?: number): void;
  /** Hidden while the pointer is over the page, where the native preview takes over. */
  setHidden(hidden: boolean): void;
  destroy(): void;
}

export function createTabGhost(source: HTMLElement, container: HTMLElement, pointerX: number, pointerY: number): TabGhost {
  const rect = source.getBoundingClientRect();
  const grabX = pointerX - rect.left;
  const grabY = pointerY - rect.top;
  const node = source.cloneNode(true) as HTMLElement;
  // The copy must never be found as a tab, a target or a form control.
  for (const element of [node, ...node.querySelectorAll<HTMLElement>("[id],[data-tab-id],[tabindex],[data-pane-side],[data-group-id]")]) {
    element.removeAttribute("id");
    element.removeAttribute("data-tab-id");
    element.removeAttribute("tabindex");
    // The copy must not count as a row of the split side or group it was taken from.
    element.removeAttribute("data-pane-side");
    element.removeAttribute("data-group-id");
  }
  node.classList.remove("is-dragging");
  node.classList.add("tab-drag-ghost");
  node.setAttribute("aria-hidden", "true");
  node.removeAttribute("title");
  Object.assign(node.style, {
    position: "fixed", left: "0", top: "0", margin: "0",
    width: `${rect.width}px`, height: `${rect.height}px`, minWidth: "0", maxWidth: "none", flex: "none",
    pointerEvents: "none", zIndex: "2147483000", transition: "none", willChange: "transform",
    transform: `translate3d(${rect.left}px, ${rect.top}px, 0)`,
  });
  container.appendChild(node);
  const slide = reducedMotion() ? "none" : "transform 140ms cubic-bezier(0.22, 1, 0.36, 1)";
  return {
    move(pointerX, pointerY, slotLeft) {
      const attached = slotLeft !== undefined;
      const x = slotLeft ?? Math.round(pointerX - grabX);
      const y = attached ? rect.top : Math.round(pointerY - grabY);
      node.style.transition = attached ? slide : "none";
      node.style.transform = `translate3d(${x}px, ${y}px, 0) scale(${attached ? 1 : 1.04})`;
    },
    setHidden(hidden) { node.style.visibility = hidden ? "hidden" : "visible"; },
    destroy() { node.remove(); },
  };
}
