import { logIgnored } from "../services/ignored-error";
import { createSharedLifecycle } from "../services/lifecycle.js";
import { get, writable } from "svelte/store";
import { idleShutdown, fetchShutdown, onShutdown, prepareShutdown, confirmShutdown, cancelShutdown } from "../services/bridge/shutdown";
import { setOverlayVisibility } from "../services/bridge/overlays";
import { describeError, UserError } from "../services/user-errors.js";
import { safeStorage } from "../services/storage.js";
import { reviewNeedsAttention, shutdownPresentation, SHUTDOWN_REVEAL_DELAY_MS } from "../services/shutdown-skip.js";
import { cancelPendingBackupTimers, resumeBackupTimers } from "./backupStore";
import { noteWriter } from "./notesStore";
import type { ShutdownState } from "../types/shutdown";

export const shutdownState = writable<ShutdownState>(idleShutdown);
export const shutdownError = writable("");
export const shutdownBusy = writable(false);
/** The dialog is shown for a decision or an error at once, and for saving only when it takes long. */
export const shutdownVisible = writable(false);
let revealTimer: ReturnType<typeof setTimeout> | undefined;
function setVisible(visible: boolean) {
  if (get(shutdownVisible) === visible) return;
  shutdownVisible.set(visible);
  void setOverlayVisibility(visible, "shutdown");
}
function present(state: ShutdownState) {
  const mode = shutdownPresentation(state, get(skipExitReview));
  if (mode !== "working") { clearTimeout(revealTimer); revealTimer = undefined; }
  if (mode === "hidden") setVisible(false);
  else if (mode === "attention") setVisible(true);
  else if (!get(shutdownVisible) && revealTimer === undefined) {
    revealTimer = setTimeout(() => {
      revealTimer = undefined;
      if (shutdownPresentation(get(shutdownState), get(skipExitReview)) === "working") setVisible(true);
    }, SHUTDOWN_REVEAL_DELAY_MS);
  }
}
const SKIP_EXIT_REVIEW_KEY = "spark_skip_exit_review";
/** "Don't show again": skips the exit review unless something would be lost for good. */
export const skipExitReview = writable(safeStorage.getItem(SKIP_EXIT_REVIEW_KEY) === "true");
export function setSkipExitReview(enabled: boolean): boolean {
  skipExitReview.set(enabled);
  return safeStorage.setItem(SKIP_EXIT_REVIEW_KEY, String(enabled));
}
const NOTE_FLUSH_TIMEOUT_MS = 5_000;
const SHUTDOWN_WORK_TIMEOUT_MS = 20_000;
const MAX_AUTO_CONFIRM_RETRIES = 3;

function withTimeout<T>(promise: Promise<T>, ms: number, code: string, message: string): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const timer = setTimeout(() => reject(new UserError(code, message)), ms);
    promise.then(
      value => { clearTimeout(timer); resolve(value); },
      error => { clearTimeout(timer); reject(error); },
    );
  });
}

let flushing: string | null = null;
function apply(state: ShutdownState) {
  if (state.revision < get(shutdownState).revision) return;
  shutdownState.set(state);
  shutdownError.set(state.error ? describeError(new UserError(state.error.split(":")[0], state.error)) : "");
  present(state);
  if (state.phase === "flushing" && state.attempt && flushing !== state.attempt && !get(shutdownBusy)) {
    flushing = state.attempt;
    void retryShutdown();
  }
  if (state.phase === "idle") { if (flushing) resumeBackupTimers(); flushing = null; }
}
export { apply as applyShutdownState };
async function confirmWhileAutoApproved(initial: ShutdownState): Promise<void> {
  let state = initial;
  for (let step = 0; step < MAX_AUTO_CONFIRM_RETRIES; step += 1) {
    if (state.phase !== "review" || !state.attempt || !state.review) return;
    if (reviewNeedsAttention(state, get(skipExitReview))) return;
    state = await withTimeout(
      confirmShutdown(state.attempt, state.review.revision),
      SHUTDOWN_WORK_TIMEOUT_MS,
      "shutdown.save_failed",
      "Saving timed out while closing Spark.",
    );
    apply(state);
  }
  if (state.phase === "review" && !reviewNeedsAttention(state, get(skipExitReview))) {
    shutdownError.set(describeError(new UserError("shutdown.save_failed", "Page activity kept changing while closing Spark.")));
    setVisible(true);
  }
}
export async function retryShutdown() {
  const attempt = get(shutdownState).attempt;
  if (!attempt || get(shutdownBusy)) return;
  flushing = attempt;
  shutdownBusy.set(true); shutdownError.set("");
  try {
    if (get(shutdownState).phase === "error") {
      apply(await prepareShutdown(attempt, true));
      return;
    }
    cancelPendingBackupTimers();
    await withTimeout(
      noteWriter.flushAll(),
      NOTE_FLUSH_TIMEOUT_MS,
      "notes.flush_failed",
      "Saving page notes timed out before closing.",
    );
    const state = await withTimeout(
      prepareShutdown(attempt),
      SHUTDOWN_WORK_TIMEOUT_MS,
      "shutdown.save_failed",
      "Preparing shutdown timed out.",
    );
    apply(state);
    await confirmWhileAutoApproved(state);
  } catch (error) {
    const current = get(shutdownState);
    if (current.attempt !== attempt || current.phase === "idle") return;
    if (current.phase === "flushing") {
      try { apply(await prepareShutdown(attempt, false, true)); }
      catch (failure) { logIgnored(failure); }
    }
    shutdownError.set(describeError(error)); setVisible(true);
  }
  finally {
    shutdownBusy.set(false);
    const current = get(shutdownState);
    if (current.phase === "flushing" && current.attempt && flushing !== current.attempt) {
      flushing = current.attempt;
      void retryShutdown();
    }
  }
}
export async function exitAnyway(dontAskAgain = false) {
  const state = get(shutdownState);
  if (!state.attempt || !state.review || get(shutdownBusy)) return;
  if (dontAskAgain && state.purpose === "exit" && !state.update_version) setSkipExitReview(true);
  shutdownBusy.set(true); shutdownError.set("");
  try {
    const next = await withTimeout(
      confirmShutdown(state.attempt, state.review.revision),
      SHUTDOWN_WORK_TIMEOUT_MS,
      "shutdown.save_failed",
      "Saving timed out while closing Spark.",
    );
    apply(next);
    await confirmWhileAutoApproved(next);
  }
  catch (error) { shutdownError.set(describeError(error)); setVisible(true); }
  finally { shutdownBusy.set(false); }
}
export async function continueBrowsing() {
  const attempt = get(shutdownState).attempt;
  if (!attempt || get(shutdownBusy)) return;
  try { apply(await cancelShutdown(attempt)); }
  catch (error) { shutdownError.set(describeError(error)); setVisible(true); }
}
function startShutdown() {
  let disposed = false;
  let stop: (() => void) | undefined;
  void (async () => {
    stop = await onShutdown(state => { if (!disposed) apply(state); });
    if (disposed) { stop(); return; }
    const state = await fetchShutdown();
    if (!disposed) apply(state);
  })().catch(error => shutdownError.set(describeError(error)));
  return () => { disposed = true; stop?.(); };
}

export const initializeShutdown = createSharedLifecycle(scope => scope.own(startShutdown()));
