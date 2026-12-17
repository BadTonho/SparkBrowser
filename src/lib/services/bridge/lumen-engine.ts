import { invoke, isTauriRuntime } from "./runtime";
import { listen, type UnlistenFn } from "./window-events";

/** Stable skips what Lumen publishes as a pre-release. */
export type LumenChannel = "stable" | "beta";

/** The Lumen engine, downloaded apart from Spark (src-tauri/src/tools/lumen). */
export interface LumenStatus {
  /** Lumen is published for this system. */
  available: boolean;
  channel: LumenChannel;
  /** Empty when nothing is installed. */
  version: string;
  installed: boolean;
  installing: boolean;
}
export interface LumenProgress { received: number; total: number }

export const getLumenStatus = (): Promise<LumenStatus> => invoke<LumenStatus>("get_lumen_status");
/** Downloads the newest version of the channel, if it is not installed yet. */
export const installLumen = (): Promise<LumenStatus> => invoke<LumenStatus>("install_lumen");
export const setLumenChannel = (channel: LumenChannel): Promise<LumenStatus> =>
  invoke<LumenStatus>("set_lumen_channel", { channel });
export const removeLumen = (): Promise<LumenStatus> => invoke<LumenStatus>("remove_lumen");
export const onLumenProgress = (callback: (progress: LumenProgress) => void): Promise<UnlistenFn> =>
  isTauriRuntime()
    ? listen<LumenProgress>("lumen-install-progress", (event) => callback(event.payload))
    : Promise.resolve(() => {});
