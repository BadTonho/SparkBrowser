import { derived, get, writable } from "svelte/store";
import { logIgnored } from "../services/ignored-error";
import { safeStorage } from "../services/storage.js";
import { tabLayout } from "./settingsStore";

/** Where the address bar, the navigation buttons and the action buttons are. */
export type ToolbarLocation = "top" | "sidebar";
const storageKey = "spark_toolbar_location";
const parse = (value: string | null): ToolbarLocation => (value === "sidebar" ? "sidebar" : "top");
const location = writable<ToolbarLocation>(parse(safeStorage.getItem(storageKey)));

export const toolbarLocation = { subscribe: location.subscribe };

/** The choice only applies to vertical tabs: the other layouts have no vertical bar to hold the toolbar. */
export const toolbarInSidebar = derived(
  [location, tabLayout],
  ([$location, $layout]) => $location === "sidebar" && $layout === "vertical",
);

export function setToolbarLocation(value: ToolbarLocation): void {
  if (get(location) === value) return;
  location.set(value);
  if (!safeStorage.setItem(storageKey, value)) logIgnored(new Error("Failed to save the toolbar location"));
}

// Another browser window changed the choice.
if (typeof window !== "undefined") {
  window.addEventListener("storage", event => {
    if (event.key === storageKey) location.set(parse(event.newValue));
  });
}
