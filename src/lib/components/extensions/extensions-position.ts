import type { PanelAnchor } from "../../services/panel-presentation";

export function extensionsPosition(anchor: PanelAnchor, viewportWidth: number, viewportHeight: number) {
  const gap = 8;
  const width = Math.max(0, Math.min(480, viewportWidth - 2 * gap));
  const below = Math.max(gap, anchor.top + anchor.height + gap);
  const availableBelow = Math.max(0, viewportHeight - below - gap);
  const availableAbove = Math.max(0, anchor.top - 2 * gap);
  const above = availableBelow < 160 && availableAbove > availableBelow;
  const edge = anchor.leftBar ? anchor.left : anchor.left + anchor.width - width;
  return {
    left: Math.max(gap, Math.min(edge, viewportWidth - width - gap)),
    top: above ? undefined : below,
    bottom: above ? viewportHeight - anchor.top + gap : undefined,
    width,
    maxHeight: Math.min(560, above ? availableAbove : availableBelow),
  };
}
