import { listen } from "@tauri-apps/api/event";
import { isTauriRuntime } from "./runtime";
import { isWebAppId, type WebAppId } from "../web-apps";

/** The browser asks for a panel to be shown (the Discord widget). */
export const onWebAppOpenRequest = (callback: (webApp: WebAppId) => void) =>
  isTauriRuntime() ? listen<string>("web-app-open-request", event => { if (isWebAppId(event.payload)) callback(event.payload); }) : Promise.resolve(() => {});

/** The browser hid the web app panel on its own (a link in the pop-up opened in a tab). */
export const onWebAppHidden = (callback: () => void) =>
  isTauriRuntime() ? listen("web-app-hidden", () => callback()) : Promise.resolve(() => {});
