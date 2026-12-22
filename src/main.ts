import { mount } from "svelte";
import "./styles/theme.css";
import "./styles/performance.css";
// Marks every surface (windows, panels, popovers) with `data-performance` while performance mode is on.
import "./lib/stores/performanceModeStore";
import "./lib/stores/pipAppearanceStore";
import { invoke, isTauriRuntime } from "./lib/services/bridge/runtime";
import { translationsReady } from "./lib/i18n";
import { watchLongFrames } from "./lib/services/long-frames.js";

// Script errors in any browser interface (shell, settings, tools, downloads) go to the error log
// and to the notification in the bottom-right corner.
let reported = 0;
function reportScriptError(summary: string, details = "", level?: "warning"): void {
  if (!isTauriRuntime() || ++reported > 50) return;
  void invoke("report_frontend_error", { summary, details, level }).catch(error => console.warn("Spark could not write to the error log", error));
}
// Errors the interface prints to the console (including framework warnings) are logged too.
const consoleError = console.error.bind(console);
console.error = (...args: unknown[]) => {
  consoleError(...args);
  reportScriptError(`console.error: ${args.map((a) => (a instanceof Error ? a.message : String(a))).join(" ").slice(0, 300)}`,
    args.find((a): a is Error => a instanceof Error)?.stack ?? "", "warning");
};
window.addEventListener("error", (event) => {
  reportScriptError(event.message || "Script error", `${event.filename}:${event.lineno}:${event.colno}\n${event.error?.stack ?? ""}`);
});
// A frame that runs scripts for a second or more is a freeze of this interface: log which scripts ran.
watchLongFrames(({ summary, details }) => reportScriptError(summary, details, "warning"));
window.addEventListener("unhandledrejection", (event) => {
  const reason = event.reason as { message?: string; stack?: string } | undefined;
  reportScriptError(`Unhandled rejection: ${reason?.message ?? String(event.reason)}`, reason?.stack ?? "");
});

if (
  typeof navigator !== "undefined" &&
  (navigator.userAgent.includes("Linux") || navigator.platform.includes("Linux"))
) {
  document.documentElement.dataset.platform = "linux";
}

const surface = new URLSearchParams(location.search).get("surface") ?? "";
const surfaceComponents: Record<string, () => Promise<{ default: import("svelte").Component }>> = {
  "tools": () => import("./lib/components/tools/ToolsSurface.svelte"),
  "downloads": () => import("./lib/components/downloads/DownloadsSurface.svelte"),
  "settings-quick": () => import("./lib/components/settings/SettingsQuickSurface.svelte"),
  "titlebar-menu": () => import("./lib/components/titlebar/TitlebarMenuSurface.svelte"),
  "video-download": () => import("./lib/components/video-download/VideoDownloadSurface.svelte"),
  "tab-search": () => import("./lib/components/tabs/TabSearchSurface.svelte"),
  "extensions": () => import("./lib/components/extensions/ExtensionsSurface.svelte"),
  "resources": () => import("./lib/components/resources/ResourcesSurface.svelte"),
  "commands": () => import("./lib/components/commandbar/CommandsSurface.svelte"),
  "suggestions": () => import("./lib/components/titlebar/SuggestionsSurface.svelte"),
  "wallpaper-editor": () => import("./lib/components/wallpaper/WallpaperEditorSurface.svelte"),
  "settings": () => import("./lib/components/settings/SettingsSurface.svelte"),
  "settings-tab": () => import("./lib/components/settings/SettingsSurface.svelte"),
};
const component = (surfaceComponents[surface] ?? (() => import("./LaunchGate.svelte")))();
// The window opens in its language: the Portuguese text is a separate file read in parallel.
void Promise.all([component, translationsReady()]).then(([{ default: view }]) => mount(view, { target: document.getElementById("app")! }));
