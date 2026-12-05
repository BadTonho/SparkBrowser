// Long frames: the interface ran scripts for so long that it could not draw or answer clicks. They
// are what a freeze of the interface is, so each one past the threshold goes to the error log with
// the scripts that ran, which a freeze report written later can no longer find out.

/** Frames at least this long are logged. Shorter ones are ordinary jank and would flood the log. */
export const LONG_FRAME_MS = 1000;
const MAX_SCRIPTS = 5;

/**
 * Where a script came from. Scripts of the interface keep their path, which is what finds them in the
 * code (the error log cuts addresses after the host); scripts from elsewhere keep only their host.
 * @param {string | undefined} source
 * @param {string} origin
 */
export function scriptSource(source, origin) {
  if (!source) return "an inline script";
  try {
    const url = new URL(source);
    return url.origin === origin ? url.pathname : url.host || url.protocol;
  } catch {
    return "an unknown script";
  }
}

/**
 * The error log entry for a long frame (`long-animation-frame`) or long task (`longtask`).
 * @param {{ duration: number, scripts?: Array<{ duration: number, invoker?: string, invokerType?: string,
 *   sourceURL?: string, sourceFunctionName?: string, sourceCharPosition?: number }> }} entry
 * @param {string} origin
 */
export function describeLongFrame(entry, origin) {
  const scripts = [...(entry.scripts ?? [])]
    .sort((a, b) => b.duration - a.duration)
    .slice(0, MAX_SCRIPTS)
    .map((script) => {
      const what = script.invoker || script.invokerType || "a script";
      const name = script.sourceFunctionName ? ` in ${script.sourceFunctionName}` : "";
      const position = (script.sourceCharPosition ?? -1) >= 0 ? `, character ${script.sourceCharPosition}` : "";
      return `${Math.round(script.duration)} ms: ${what}${name} (${scriptSource(script.sourceURL, origin)}${position})`;
    });
  return {
    summary: `The interface was busy for ${Math.round(entry.duration)} ms without drawing or answering`,
    details: scripts.length
      ? `Scripts that ran in that frame, longest first:\n${scripts.join("\n")}`
      : "The web engine did not say which script ran (it reports long tasks without their scripts).",
  };
}

/**
 * Reports every frame of this page that lasts at least `threshold`, including the ones before this
 * call (the start of the page is when the interface froze in the past). The engine of Linux has
 * neither entry type, so there it does nothing. Returns the function that stops it.
 * @param {(entry: { summary: string, details: string }) => void} report
 */
export function watchLongFrames(report, threshold = LONG_FRAME_MS) {
  const Observer = globalThis.PerformanceObserver;
  const supported = Observer?.supportedEntryTypes ?? [];
  const type = supported.includes("long-animation-frame")
    ? "long-animation-frame"
    : supported.includes("longtask")
      ? "longtask"
      : null;
  if (!type) return () => {};
  const origin = globalThis.location?.origin ?? "";
  const observer = new Observer((list) => {
    for (const entry of list.getEntries()) {
      if (entry.duration >= threshold) report(describeLongFrame(entry, origin));
    }
  });
  observer.observe({ type, buffered: true });
  return () => observer.disconnect();
}
