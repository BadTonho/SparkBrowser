import { invoke, isTauriRuntime } from "./runtime";

export type DefaultBrowserState = "default" | "not_default" | "unknown" | "unsupported";

export type DefaultBrowserStatus = {
  state: DefaultBrowserState;
  supported: boolean;
  can_set_directly: boolean;
  platform: "windows" | "linux" | "other";
};

export const unsupportedDefaultBrowser: DefaultBrowserStatus = {
  state: "unsupported",
  supported: false,
  can_set_directly: false,
  platform: "other",
};

export const fetchDefaultBrowserStatus = (): Promise<DefaultBrowserStatus> =>
  isTauriRuntime()
    ? invoke<DefaultBrowserStatus>("get_default_browser_status")
    : Promise.resolve(unsupportedDefaultBrowser);

export const requestSetDefaultBrowser = (): Promise<DefaultBrowserStatus> =>
  invoke<DefaultBrowserStatus>("set_default_browser");
