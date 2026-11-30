import { listen } from "@tauri-apps/api/event";
import { isTauriRuntime } from "./runtime";

/** The browser hid the web app panel on its own (a link in the pop-up opened in a tab). */
export const onWebAppHidden = (callback: () => void) =>
  isTauriRuntime() ? listen("web-app-hidden", () => callback()) : Promise.resolve(() => {});
