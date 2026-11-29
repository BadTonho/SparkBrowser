<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { locale, t } from "../../i18n";
  import { tabs } from "../../stores/browserStore";
  import { activeWorkspaceId } from "../../stores/workspaceSelectionStore";
  import { privacyPopover, closePrivacy } from "../../stores/privacyPopoverStore";
  import { mediaPopover } from "../../stores/mediaPopoverStore";
  import { privacyStats, privacyBusy, privacyError, flipAdblockShield, setAutoSkipAds } from "../../stores/privacyStore";
  import {
    colorPalette,
    glassVariant,
    openSettingsModal,
    setActiveSettingsCategory,
    themeMode,
    windowSurfaceOpacity,
    windowSurfaceStyle,
  } from "../../stores/settingsStore";
  import { isTauriRuntime } from "../../services/bridge/runtime";
  import { onOverlayOpening } from "../../services/bridge/overlays";
  import { onPrivacyPopoverAction, setPrivacyPopover, type PrivacyPopoverAction } from "../../services/bridge/privacy-popover";
  import {
    DEFAULT_SITE_PROTECTION,
    fetchSiteProtection,
    updateSiteProtection,
    type CookiePolicy,
    type SiteProtection,
  } from "../../services/bridge/privacy";
  import { describeError } from "../../services/user-errors.js";
  import { panelPosition, readPanelAnchor, samePanelAnchor, type PanelAnchor } from "../../services/panel-presentation";

  const native = isTauriRuntime();
  const active = $derived($tabs.find(tab => tab.is_active));
  let anchor = $state<PanelAnchor>({ left: 0, top: 0, width: 0, height: 0 });
  let viewport = $state({ width: innerWidth, height: innerHeight });
  let panelHeight = $state(0);
  const position = $derived(panelPosition(anchor, viewport.width, viewport.height, { width: 348, maxHeight: panelHeight }));
  let sending = false;
  let siteBusy = $state(false);
  let siteHost = $state<string | null>(null);
  let siteBlockedCount = $state(0);
  let siteProtection = $state<SiteProtection>({ ...DEFAULT_SITE_PROTECTION });

  function measure() {
    const trigger = $privacyPopover?.anchor;
    if (!trigger) return;
    const measured = readPanelAnchor(trigger);
    if (!samePanelAnchor(anchor, measured)) anchor = measured;
  }

  async function refreshSiteProtection(url: string) {
    try {
      const summary = await fetchSiteProtection(url);
      siteHost = summary.host;
      siteBlockedCount = summary.siteBlockedCount;
      siteProtection = summary.protection;
    } catch (error) {
      privacyError.set(describeError(error));
    }
  }

  async function applySiteChange(url: string, patch: Partial<SiteProtection>) {
    if (sending || $privacyBusy || siteBusy) return;
    sending = true;
    siteBusy = true;
    privacyError.set("");
    try {
      const next: SiteProtection = { ...siteProtection, ...patch };
      const summary = await updateSiteProtection(url, next);
      siteHost = summary.host;
      siteBlockedCount = summary.siteBlockedCount;
      siteProtection = summary.protection;
    } catch (error) {
      privacyError.set(describeError(error));
    } finally {
      sending = false;
      siteBusy = false;
    }
  }

  async function change(action: PrivacyPopoverAction["action"], value: boolean | null, reason = "", url = "") {
    if (action === "open-filter-lists" || action === "open-global-settings") {
      await closePrivacy(false);
      setActiveSettingsCategory("privacy_security");
      openSettingsModal();
      if (action === "open-filter-lists") {
        requestAnimationFrame(() => {
          document.getElementById("setting-filter-lists")?.scrollIntoView({ behavior: "smooth", block: "center" });
        });
      }
      return;
    }
    if (action === "site-shields" && typeof value === "boolean") {
      if (!$privacyStats.shield_enabled && value) {
        await flipAdblockShield();
      }
      await applySiteChange(url, { shieldsUp: value });
      return;
    }
    if (action === "site-trackers" && typeof value === "boolean") {
      await applySiteChange(url, { blockTrackers: value });
      return;
    }
    if (action === "site-scripts" && typeof value === "boolean") {
      await applySiteChange(url, { blockScripts: value });
      return;
    }
    if (action === "site-fingerprinting" && typeof value === "boolean") {
      await applySiteChange(url, { blockFingerprinting: value });
      return;
    }
    if (action === "site-cookies" && (reason === "block_third_party" || reason === "allow_all" || reason === "block_all")) {
      await applySiteChange(url, { cookiePolicy: reason as CookiePolicy });
      return;
    }
    if (action === "site-forget" && typeof value === "boolean") {
      await applySiteChange(url, { forgetOnClose: value });
      return;
    }
    if (sending || $privacyBusy || typeof value !== "boolean") return;
    sending = true;
    try {
      if (action === "auto-skip") await setAutoSkipAds(value);
      else if ($privacyStats.shield_enabled !== value) await flipAdblockShield();
    } catch (error) { privacyError.set(describeError(error)); }
    finally { sending = false; }
  }

  $effect(() => {
    const session = $privacyPopover;
    if (session && (active?.id !== session.tabId || active.url !== session.url || $activeWorkspaceId !== session.workspaceId || $mediaPopover)) void closePrivacy();
  });

  $effect(() => {
    const session = $privacyPopover;
    if (!session) return;
    void refreshSiteProtection(session.url);
    untrack(measure);
    let frame = 0;
    const follow = () => {
      if (!session.anchor.isConnected || !session.anchor.getClientRects().length) { void closePrivacy(); return; }
      measure(); frame = requestAnimationFrame(follow);
    };
    frame = requestAnimationFrame(follow);
    return () => cancelAnimationFrame(frame);
  });

  $effect(() => {
    const session = $privacyPopover;
    void $themeMode;
    void $colorPalette;
    void $windowSurfaceStyle;
    void $glassVariant;
    void $windowSurfaceOpacity;
    if (!native || !session || !anchor.width) return;
    const style = getComputedStyle(document.documentElement);
    const translucent = $windowSurfaceStyle !== "solid";
    const background = (translucent
      ? style.getPropertyValue("--suggestions-surface-bg").trim()
      : style.getPropertyValue("--modal-surface-bg").trim())
      || style.getPropertyValue("--bg-downloads-panel").trim()
      || "#1c1c1c";
    void setPrivacyPopover(true, session.id, {
      tabId: session.tabId, url: session.url, anchor,
      shield: $privacyStats.shield_enabled, autoSkip: $privacyStats.auto_skip_ads_enabled,
      busy: $privacyBusy || siteBusy, error: $privacyError,
      label: $t("privacy.controls"), adblockLabel: $t("privacy.adblock"), autoSkipLabel: $t("privacy.auto_skip"),
      blocked: $t("privacy.blocked", { count: $privacyStats.blocked_count }), description: $t("privacy.auto_skip_description"), locale: $locale,
      siteHost,
      siteBlockedCount,
      siteProtection,
      strings: {
        siteUp: $t("privacy.site_protections_up"),
        siteDown: $t("privacy.site_protections_down"),
        globalLabel: $t("privacy.global_protections"),
        blockedSummary: $t("privacy.blocked_summary"),
        advancedControls: $t("privacy.advanced_controls"),
        blockTrackersAds: $t("privacy.block_trackers_ads"),
        blockScripts: $t("privacy.block_scripts"),
        blockFingerprinting: $t("privacy.block_fingerprinting"),
        cookiesBlockThirdParty: $t("privacy.cookies_block_third_party"),
        cookiesAllowAll: $t("privacy.cookies_allow_all"),
        cookiesBlockAll: $t("privacy.cookies_block_all"),
        forgetOnClose: $t("privacy.forget_on_close"),
        filterLists: $t("privacy.filter_lists"),
        globalSettings: $t("privacy.global_settings"),
      },
      theme: {
        background,
        border: style.getPropertyValue("--window-surface-edge").trim() || style.getPropertyValue("--border-subtle").trim(),
        accent: style.getPropertyValue("--accent-primary").trim(),
        shadow: style.getPropertyValue("--modal-surface-shadow").trim(),
        text: style.getPropertyValue("--text-primary").trim(),
        muted: style.getPropertyValue("--text-secondary").trim(),
        accentFg: style.getPropertyValue("--accent-foreground").trim(),
        rowBg: style.getPropertyValue("--settings-row-bg").trim(),
        rowBorder: style.getPropertyValue("--settings-row-border").trim(),
        scheme: style.getPropertyValue("--settings-control-scheme").trim() || ($themeMode === "light" ? "light" : "dark"),
      },
    }).catch(error => { if ($privacyPopover?.id === session.id) { privacyError.set(describeError(error)); void closePrivacy(); } });
  });

  onMount(() => {
    let disposed = false, stopActions: (() => void) | undefined;
    const stopOverlays = onOverlayOpening(() => { void closePrivacy(); });
    void onPrivacyPopoverAction(event => {
      const session = $privacyPopover;
      if (!session || session.id !== event.sessionId || session.tabId !== event.tabId || session.url !== event.url) return;
      if (event.action === "dismiss") void closePrivacy(["escape", "tab", "trigger"].includes(event.reason));
      else void change(event.action, event.value, event.reason, session.url);
    }).then(stop => { if (disposed) stop(); else stopActions = stop; });
    return () => { disposed = true; stopActions?.(); stopOverlays(); void closePrivacy(); };
  });
</script>

<svelte:window onresize={() => { viewport = { width: innerWidth, height: innerHeight }; measure(); }} onkeydown={event => { if (event.key === "Escape") void closePrivacy(true); }} />

{#if !native && $privacyPopover}
  <div class="preview-dismiss" role="presentation" onclick={() => closePrivacy()}>
    <div class="privacy-preview" role="dialog" aria-label={$t("privacy.controls")} tabindex="-1" bind:offsetHeight={panelHeight}
      style:left={`${position.left}px`} style:width={`${position.width}px`}
      style:top={`${anchor.rightRail ? position.top : anchor.top + anchor.height + 6}px`} onclick={event => event.stopPropagation()} onkeydown={event => { if (event.key === "Escape") void closePrivacy(true); }}>
      <strong>{siteHost ?? $t("privacy.controls")}</strong>
      <label>{$t("privacy.block_trackers_ads")}<input type="checkbox" role="switch" checked={$privacyStats.shield_enabled} disabled={$privacyBusy} onchange={event => change("shield", event.currentTarget.checked)} /></label>
      <small>{$t("privacy.blocked", { count: $privacyStats.blocked_count })}</small>
      <label>{$t("privacy.auto_skip")}<input type="checkbox" role="switch" checked={$privacyStats.auto_skip_ads_enabled} disabled={$privacyBusy} onchange={event => change("auto-skip", event.currentTarget.checked)} /></label>
      <small>{$t("privacy.auto_skip_description")}</small>
      {#if $privacyError}<p role="alert">{$privacyError}</p>{/if}
    </div>
  </div>
{/if}

<style>
  .preview-dismiss { position:fixed;inset:0;z-index:2000; }
  .privacy-preview { position:absolute;box-sizing:border-box;width:348px;max-width:calc(100vw - 16px);padding:16px;background:var(--modal-surface-bg, var(--bg-downloads-panel, #1c1c1c));backdrop-filter:var(--modal-surface-filter);-webkit-backdrop-filter:var(--modal-surface-filter);border:var(--modal-surface-border, 1px solid var(--border-subtle));border-radius:16px;box-shadow:var(--modal-surface-shadow, 0 4px 16px #0005); }
  label { display:flex;align-items:center;justify-content:space-between;margin-top:14px; }
  small { display:block;color:var(--text-secondary);font-size:12px; }
  input { accent-color:var(--accent-primary); }
  p { color:#fca5a5; }
</style>
