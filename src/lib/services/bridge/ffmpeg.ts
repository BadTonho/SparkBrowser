import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { invoke, isTauriRuntime } from "./runtime";

/** Spark's own FFmpeg, downloaded on demand (src-tauri/src/tools/ffmpeg). */
export interface FfmpegStatus {
  /** A build exists for this system and can be downloaded. */
  available: boolean;
  /** Spark's own copy is installed and unchanged. */
  installed: boolean;
  /** An `ffmpeg` on PATH can be used instead. */
  system: boolean;
  /** Something can join tracks now: installed or system. */
  ready: boolean;
  installing: boolean;
  version: string;
  /** Size of the download in bytes. */
  download_bytes: number;
}
export interface FfmpegProgress { received: number; total: number }

const absent: FfmpegStatus = { available: false, installed: false, system: false, ready: false, installing: false, version: "", download_bytes: 0 };

export const getFfmpegStatus = (): Promise<FfmpegStatus> =>
  isTauriRuntime() ? invoke<FfmpegStatus>("get_ffmpeg_status") : Promise.resolve(absent);
/** Resolves once FFmpeg is installed; progress arrives through `onFfmpegProgress`. */
export const installFfmpeg = (): Promise<FfmpegStatus> => invoke<FfmpegStatus>("install_ffmpeg");
export const removeFfmpeg = (): Promise<FfmpegStatus> => invoke<FfmpegStatus>("remove_ffmpeg");
export const onFfmpegProgress = (callback: (progress: FfmpegProgress) => void): Promise<UnlistenFn> =>
  isTauriRuntime() ? listen<FfmpegProgress>("ffmpeg-install-progress", event => callback(event.payload)) : Promise.resolve(() => {});

/** Whole percent of a download, 0 when the size is unknown. */
export const progressPercent = ({ received, total }: FfmpegProgress): number =>
  total > 0 ? Math.min(100, Math.floor((received / total) * 100)) : 0;
/** "38 MB": the download size for the interface. */
export const formatMegabytes = (bytes: number): string => `${Math.max(1, Math.round(bytes / 1_000_000))} MB`;
