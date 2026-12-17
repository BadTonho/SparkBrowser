import { decodeLumenFrame } from "../lumen-input.js";
import { invoke } from "./runtime";

export interface LumenFrame {
  url: string;
  title: string;
  width: number;
  height: number;
  canGoBack: boolean;
  canGoForward: boolean;
  pointer: boolean;
  elapsedMs: number;
  /** RGBA8, or null when the page did not change since the previous reply. */
  pixels: Uint8ClampedArray<ArrayBuffer> | null;
}

export type LumenAction =
  | { kind: "click"; x: number; y: number }
  | { kind: "hover"; x: number; y: number }
  | { kind: "scroll"; delta_x: number; delta_y: number }
  | { kind: "resize"; width: number; height: number }
  | { kind: "key"; key: string; shift: boolean; control: boolean }
  | { kind: "text"; text: string }
  | { kind: "tick"; elapsed_ms: number }
  | { kind: "back" }
  | { kind: "forward" }
  | { kind: "reload" };

export async function openLumenPage(
  tabId: string,
  url: string,
  width: number,
  height: number,
): Promise<LumenFrame> {
  return decodeLumenFrame(await invoke<ArrayBuffer>("lumen_open", { tabId, url, width, height }));
}

export async function interactLumenPage(tabId: string, action: LumenAction): Promise<LumenFrame> {
  return decodeLumenFrame(await invoke<ArrayBuffer>("lumen_interact", { tabId, action }));
}

export function closeLumenPage(tabId: string): Promise<void> {
  return invoke<void>("lumen_close", { tabId });
}
