// Events from the Rust side, heard only by the browser window they were sent to.
//
// Rust sends every interface event to one browser window (`main` or `window-<n>`), and sends a
// copy to each window when all of them must hear it. Tauri's own `listen` hears events sent to any
// window, so with two windows open a shortcut pressed in one also ran in the other, and each window
// handled every copy of an event meant for all. Import `listen` from here, never from
// `@tauri-apps/api/event` (tests/window-events.test.mjs enforces it).
import { listen as listenToAny, type EventCallback, type Options, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";

export type { UnlistenFn };

/** Same rule as `is_window_label` in src-tauri/src/state/tab_model.rs. */
export function isBrowserWindowLabel(label: string): boolean {
  return label === "main" || /^window-\d+$/.test(label);
}

/**
 * The label of this browser window, or null in the panels (settings, downloads, tools and the
 * like). Panels hear events from any window, as before: they are shared and none is sent to them.
 */
function ownWindowLabel(): string | null {
  try {
    const label = getCurrentWebview().label;
    return isBrowserWindowLabel(label) ? label : null;
  } catch {
    // Outside Tauri (tests, plain browser preview) there is no web view to ask.
    return null;
  }
}

export async function listen<T>(event: string, handler: EventCallback<T>, options?: Options): Promise<UnlistenFn> {
  const label = options?.target === undefined ? ownWindowLabel() : null;
  // A string target means "any web view or window with this label".
  return await listenToAny<T>(event, handler, label ? { ...options, target: label } : options);
}
