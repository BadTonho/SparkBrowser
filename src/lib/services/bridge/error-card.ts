import { listen } from "@tauri-apps/api/event";
import type { ErrorReport } from "../../stores/errorReportStore";
import { logIgnored } from "../ignored-error";
import { invoke, isTauriRuntime } from "./runtime";

export interface ErrorCardPresentation {
  locale: string;
  labels: Record<"region" | "dismiss" | "view" | "hide" | "send" | "form" | "github" | "hint" | "failed" | "autoQuestion" | "autoDetail" | "autoEnable" | "autoLater" | "autoOn", string>;
  cards: { id: string; critical: boolean; title: string; summary: string; details: string; expanded: boolean; choosing: boolean; failed: boolean }[];
  more: string;
  /** Ask whether to send reports automatically (never answered yet). */
  invite: boolean;
  /** Reports are being sent automatically. */
  automatic: boolean;
}

export interface ErrorCardAction {
  action: "toggle-details" | "toggle-send" | "form" | "github" | "dismiss" | "auto-enable" | "auto-decline";
  id: string;
}

let queue: Promise<void> = Promise.resolve();

/** Shows the error card of this window, or hides it with `null`. */
export function setErrorCard(presentation: ErrorCardPresentation | null): Promise<void> {
  if (!isTauriRuntime()) return Promise.resolve();
  queue = queue.catch(logIgnored).then(() => invoke<void>("set_error_card", { presentation }));
  return queue;
}

/** Errors raised before the shell was listening, such as the report of an unclean exit. */
export const fetchUnseenErrors = () => invoke<ErrorReport[]>("get_unseen_errors");

export interface AutoErrorReport { supported: boolean; asked: boolean; enabled: boolean }

export const fetchAutoErrorReport = () => invoke<AutoErrorReport>("get_auto_error_report");
export const setAutoErrorReport = (enabled: boolean) => invoke<void>("set_auto_error_report", { enabled });

export const onErrorCardAction = (callback: (action: ErrorCardAction) => void) =>
  isTauriRuntime() ? listen<ErrorCardAction>("error-card-action", (event) => callback(event.payload)) : Promise.resolve(() => {});
