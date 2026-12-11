import { invoke } from "./runtime";

export interface LumenFrame {
  url: string;
  width: number;
  height: number;
  pngBase64: string;
  canGoBack: boolean;
  canGoForward: boolean;
  elapsedMs: number;
  domNodes: number;
  displayItems: number;
  warningCount: number;
  warnings: string[];
}

export type LumenAction =
  | { kind: "click"; x: number; y: number }
  | { kind: "hover"; x: number; y: number }
  | { kind: "scroll"; delta_x: number; delta_y: number }
  | { kind: "resize"; width: number; height: number }
  | { kind: "back" }
  | { kind: "forward" }
  | { kind: "reload" };

export function openLumenPage(
  tabId: string,
  url: string,
  width: number,
  height: number,
): Promise<LumenFrame> {
  return invoke<LumenFrame>("lumen_open", { tabId, url, width, height });
}

export function interactLumenPage(tabId: string, action: LumenAction): Promise<LumenFrame> {
  return invoke<LumenFrame>("lumen_interact", { tabId, action });
}

export function closeLumenPage(tabId: string): Promise<void> {
  return invoke<void>("lumen_close", { tabId });
}
