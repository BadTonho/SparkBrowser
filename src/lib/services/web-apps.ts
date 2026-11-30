/** The web apps with a toolbar button of their own. The toolbar, the quick menu and Settings all read
 *  this list, so adding one here (and in `commands/web_apps.rs`) is enough for them. */
export const WEB_APPS = [
  { id: "whatsapp", name: "WhatsApp" },
  { id: "discord", name: "Discord" },
  { id: "chatgpt", name: "ChatGPT" },
] as const;

export type WebAppId = (typeof WEB_APPS)[number]["id"];

export const isWebAppId = (id: string): id is WebAppId => WEB_APPS.some(app => app.id === id);

// The panels ship on Windows first; elsewhere their buttons and settings stay hidden.
export const supportsWebApps = typeof navigator !== "undefined" && navigator.userAgent.includes("Windows");
