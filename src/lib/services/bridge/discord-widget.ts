import { listen } from "@tauri-apps/api/event";
import { invoke, isTauriRuntime } from "./runtime";

/** What the Discord panel reports: the current call and the unread counters. */
export interface DiscordCard {
  status: "loading" | "signed_out" | "ready" | "unreadable";
  mentions: number;
  unread: boolean;
  items: { key: string; name: string; count: number }[];
  call: {
    channel: string;
    place: string;
    muted: boolean | null;
    deafened: boolean | null;
    /** `avatar` is a `data:image/…` picture the backend fetched, or null. */
    participants: { name: string; speaking: boolean; avatar: string | null }[];
  } | null;
  /** The shared screen being watched; `image` is its latest `data:image/jpeg` picture. */
  stream: { name: string; image: string | null } | null;
}
export type DiscordAction = "open" | "item" | "mute" | "deafen" | "hangup";

export const fetchDiscordWidget = () => isTauriRuntime() ? invoke<DiscordCard | null>("get_discord_widget") : Promise.resolve(null);
export const onDiscordWidget = (callback: (card: DiscordCard | null) => void) => isTauriRuntime() ? listen<DiscordCard | null>("discord-widget", event => callback(event.payload)) : Promise.resolve(() => {});
export const controlDiscordWidget = (action: DiscordAction, key?: string) => invoke<void>("control_discord_widget", { action, key: key ?? null });
