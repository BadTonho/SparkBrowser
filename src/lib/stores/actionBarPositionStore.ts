import { get, writable } from "svelte/store";
import { logIgnored } from "../services/ignored-error";
import { safeStorage } from "../services/storage.js";

export type ActionBarPosition = "top" | "right";
const storageKey = "spark_action_bar_position";
const position = writable<ActionBarPosition>(safeStorage.getItem(storageKey) === "right" ? "right" : "top");

export const actionBarPosition = { subscribe: position.subscribe };

export function setActionBarPosition(value: ActionBarPosition): void {
  if (get(position) === value) return;
  position.set(value);
  if (!safeStorage.setItem(storageKey, value)) logIgnored(new Error("Failed to save the action bar position"));
}
