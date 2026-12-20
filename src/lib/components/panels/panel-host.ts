import { get } from "svelte/store";
import { tick } from "svelte";
import { createPanelProjection, readPanelAnchor, type PanelAnchor, type PanelPresentation } from "../../services/panel-presentation";
import type { Readable } from "svelte/store";
import type { PanelViewAction } from "../../services/panel-presentation";
import { onOverlayOpening } from "../../services/bridge/overlays";
import { logIgnored } from "../../services/ignored-error";

import { locale } from "../../i18n";

export interface PanelSession { id: number; anchor: HTMLElement }
interface HostOptions { id: "tools" | "downloads" | "extensions" | "settings-quick" | "settings" | "suggestions" | "commands" | "resources" | "video-download" | "tab-search"; sessionStore: Readable<PanelSession | null>; independent?: boolean; onTrigger?: () => void; onEscape?: () => boolean; close: (restore?: boolean, immediate?: boolean) => Promise<unknown>; set: (visible: boolean, session: number, presentation?: PanelPresentation, focus?: boolean) => Promise<unknown>; listen: (callback: (event: {sessionId: number; sequence: number; action: PanelViewAction}) => void) => Promise<() => void> }

function sameAnchor(a: PanelAnchor | null, b: PanelAnchor): boolean {
  return !!a && a.left === b.left && a.top === b.top && a.width === b.width && a.height === b.height;
}

/**
 * Schedules `onChange` on the next animation frame whenever layout, scroll, resize,
 * or root layout attributes change, instead of polling at 60-144Hz continuously.
 */
export function observeAnchor(anchor: HTMLElement | null, onChange: () => void): () => void {
  let disposed = false;
  let frame = 0;
  const schedule = () => {
    if (disposed || frame) return;
    frame = requestAnimationFrame(() => {
      frame = 0;
      if (!disposed) onChange();
    });
  };
  const resizeObserver = typeof ResizeObserver === "function" ? new ResizeObserver(schedule) : null;
  if (resizeObserver) {
    resizeObserver.observe(document.documentElement);
    if (anchor) resizeObserver.observe(anchor);
  }
  const layoutObserver = new MutationObserver(schedule);
  layoutObserver.observe(document.documentElement, { attributes: true, attributeFilter: ["class", "style", "data-window-style", "data-performance"] });
  window.addEventListener("resize", schedule, { passive: true });
  window.addEventListener("scroll", schedule, { capture: true, passive: true });
  document.addEventListener("transitionend", schedule, { capture: true, passive: true });
  document.addEventListener("animationend", schedule, { capture: true, passive: true });
  schedule();
  return () => {
    disposed = true;
    cancelAnimationFrame(frame);
    resizeObserver?.disconnect();
    layoutObserver.disconnect();
    window.removeEventListener("resize", schedule);
    window.removeEventListener("scroll", schedule, true);
    document.removeEventListener("transitionend", schedule, true);
    document.removeEventListener("animationend", schedule, true);
  };
}

export function observePanelTheme(onChange: () => void): () => void {
  const themeObserver = new MutationObserver(onChange);
  themeObserver.observe(document.documentElement, { attributes: true, attributeFilter: ["style", "class", "data-theme", "data-palette", "data-window-style", "data-glass-variant", "data-window-shadows", "data-performance", "data-season"] });
  const colorScheme = window.matchMedia("(prefers-color-scheme: dark)");
  colorScheme.addEventListener("change", onChange);
  return () => { themeObserver.disconnect(); colorScheme.removeEventListener("change", onChange); };
}

export function readGlassFrame(style: CSSStyleDeclaration): Record<string, string> {
  if (document.documentElement.dataset.windowStyle !== "glass") return {};
  return {
    surfaceBorder: style.getPropertyValue("--modal-surface-border").trim(),
    surfaceFilter: style.getPropertyValue("--modal-surface-filter").trim(),
    surfaceShadow: style.getPropertyValue("--modal-surface-shadow").trim(),
  };
}

export function mountPanelHost(root: HTMLElement, native: boolean, options: HostOptions) {
  const { id, sessionStore, close, set, listen } = options;
  const projection = createPanelProjection(root);
  const session = get(sessionStore)!;
  let disposed = false, frame = 0, revision = 0, ack = 0, dirty = true;
  let lastAnchor: PanelAnchor | null = null;
  let lastThemeVersion = -1, lastLocale = "", lastAck = -1;
  let stopActions: (() => void) | undefined;
  let listening = !native;
  const schedule = () => {
    if (disposed || frame) return;
    frame = requestAnimationFrame(() => {
      frame = 0;
      if (!disposed) publish();
    });
  };
  const observer = new MutationObserver(() => { dirty = true; schedule(); });
  observer.observe(root, { subtree: true, attributes: true, childList: true, characterData: true });
  const stopOverlay = onOverlayOpening(opening => { if (!options.independent && opening !== id) void close(false, true); });
  const keys = (event: KeyboardEvent) => {
    if (id !== "settings" && event.key === "Escape") { event.preventDefault(); event.stopImmediatePropagation(); if (!options.onEscape?.()) void close(true); }
  };
  window.addEventListener("keydown", keys, true);
  const themeKeys = [
    "--text-primary", "--text-secondary", "--text-muted", "--status-on", "--status-on-bg", "--status-on-border",
    "--accent-primary", "--accent-secondary", "--accent-gradient", "--accent-foreground", "--border-subtle",
    "--bg-glass-elevated", "--warning-border", "--warning-fill", "--warning-ink", "--bg-glass-hover", "--bg-downloads-panel", "--bg-permission-popover",
    "--modal-surface-bg", "--suggestions-surface-bg", "--modal-surface-filter", "--modal-surface-border", "--modal-surface-shadow", "--modal-text-shadow",
    "--settings-tab-bg", "--settings-row-bg", "--settings-row-border",
    "--settings-control-scheme",
    "--overlay-backdrop-blur",
  ];
  if (id === "extensions" || id === "settings-quick" || id === "settings" || id === "downloads" || id === "tools") themeKeys.push("--modal-surface-blur", "--settings-quick-backdrop-base");
  // getComputedStyle forces a style recalculation, so theme values are re-read only
  // after the root element's style, classes or theme attributes change.
  let themeChanged = true, themeVersion = 0, theme: Record<string, string> = {};
  const stopTheme = observePanelTheme(() => { themeChanged = true; schedule(); });
  const stopLocale = locale.subscribe(() => { schedule(); });
  const readTheme = () => {
    if (themeChanged) {
      const style = getComputedStyle(document.documentElement);
      let changed = false;
      const next: Record<string, string> = {};
      for (const key of themeKeys) {
        const value = style.getPropertyValue(key).trim();
        next[key] = value;
        if (theme[key] !== value) changed = true;
      }
      if (changed || themeVersion === 0) {
        theme = next;
        themeVersion += 1;
      }
      themeChanged = false;
    }
    return theme;
  };
  const publish = () => {
    if (disposed || !listening || get(sessionStore) !== session) return;
    if (!session.anchor.isConnected || !session.anchor.getClientRects().length) { void close(); return; }
    const anchor = readPanelAnchor(session.anchor);
    const currentTheme = readTheme();
    const currentLocale = get(locale);
    if (
      !dirty &&
      sameAnchor(lastAnchor, anchor) &&
      lastThemeVersion === themeVersion &&
      lastLocale === currentLocale &&
      lastAck === ack
    ) {
      return;
    }
    dirty = false;
    lastAnchor = anchor;
    lastThemeVersion = themeVersion;
    lastLocale = currentLocale;
    lastAck = ack;
    const payload: Omit<PanelPresentation, "revision"> = {
      anchor,
      theme: currentTheme,
      locale: currentLocale,
      ack,
      tree: projection.snapshot(),
    };
    if (native) void set(true, session.id, { ...payload, revision: ++revision }).catch(error => {
      logIgnored(new Error(`Failed to present ${id} panel: ${String(error)}`));
      if (!options.independent && get(sessionStore) === session) void close(true).catch(logIgnored);
    });
  };
  const stopAnchor = observeAnchor(session.anchor, publish);
  if (native) void listen(async event => {
    if (disposed || get(sessionStore) !== session || event.sessionId !== session.id || event.sequence <= ack) return;
    ack = event.sequence;
    if (event.action.kind === "dismiss") {
      if (event.action.reason === "trigger") options.onTrigger?.();
      await close(["escape", "trigger"].includes(event.action.reason), event.action.reason === "blur"); return;
    }
    projection.dispatch(event.action);
    dirty = true;
    await tick(); publish();
  }).then(stop => {
    if (disposed) stop();
    else { stopActions = stop; listening = true; schedule(); }
  }).catch(error => {
    logIgnored(new Error(`Failed to listen for ${id} panel actions: ${String(error)}`));
    if (get(sessionStore) === session) void close(true).catch(logIgnored);
  });
  schedule();
  return () => {
    disposed = true;
    observer.disconnect();
    stopTheme();
    stopLocale();
    stopAnchor();
    cancelAnimationFrame(frame);
    stopActions?.();
    stopOverlay();
    window.removeEventListener("keydown", keys, true);
  };
}
