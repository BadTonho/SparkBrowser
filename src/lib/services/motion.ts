/**
 * Whether movement should be cut: the system asks for less motion, or performance mode is on (the page is
 * marked `data-performance="on"` by `performanceModeStore`). Scripts that animate ask this instead of the media
 * query alone, so both are honored the same way.
 */
export function reducedMotion(): boolean {
  if (typeof document !== "undefined" && document.documentElement.dataset.performance === "on") return true;
  return typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
}

/** The opposite of `reducedMotion`: animations may run. */
export const motionAllowed = (): boolean => !reducedMotion();
