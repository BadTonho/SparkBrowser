<script lang="ts">
  import { onMount } from "svelte";
  import { t } from "../../i18n";
  import { logIgnored } from "../../services/ignored-error";
  import { isTauriRuntime } from "../../services/bridge/runtime";
  import {
    fetchDownloadSecurityLevel, onDownloadSecurityLevel, saveDownloadSecurityLevel, type DownloadSecurityLevel,
  } from "../../services/bridge/downloads";
  import { askDownloadDestination, setAskDownloadDestination } from "../../stores/settingsStore";
  import {
    downloadLocation, downloadLocationError, loadDownloadLocation, pickDownloadLocation, setShowDownloadsWhenDone,
    showDownloadsWhenDone, useDefaultDownloadLocation,
  } from "../../stores/downloadSettingsStore";
  import {
    formatMegabytes, getFfmpegStatus, installFfmpeg, onFfmpegProgress, progressPercent, removeFfmpeg, type FfmpegStatus,
  } from "../../services/bridge/ffmpeg";

  const securityLevels = ["block", "ask", "allow"] as const;
  let securityLevel = $state<DownloadSecurityLevel | null>(null);
  let confirmAllow = $state(false);
  let savingSecurity = $state(false);
  let securityError = $state(false);
  const appliedSecurityLevel = $derived(securityLevel ?? "ask");
  const appliedSecurityPosition = $derived(securityLevels.indexOf(appliedSecurityLevel));
  let previewSecurityPosition = $state<number | null>(null);
  let ffmpeg = $state<FfmpegStatus | null>(null);
  let ffmpegBusy = $state(false);
  let ffmpegPercent = $state<number | null>(null);
  let ffmpegError = $state(false);

  onMount(() => {
    void loadDownloadLocation();
    if (!isTauriRuntime()) return;
    let active = true;
    let observed = false;
    void getFfmpegStatus().then(status => { if (active) ffmpeg = status; }).catch(logIgnored);
    const progress = onFfmpegProgress(value => { if (active) ffmpegPercent = progressPercent(value); });
    progress.catch(logIgnored);
    const subscription = onDownloadSecurityLevel(level => {
      observed = true;
      if (active) securityLevel = level;
    });
    subscription.catch(logIgnored);
    void fetchDownloadSecurityLevel().then(level => {
      if (active && !observed) securityLevel = level;
    }).catch(error => {
      logIgnored(error);
      if (active) securityError = true;
    });
    return () => {
      active = false;
      void subscription.then(stop => stop(), () => undefined);
      void progress.then(stop => stop(), () => undefined);
    };
  });

  async function setSecurityLevel(level: DownloadSecurityLevel): Promise<void> {
    confirmAllow = false;
    savingSecurity = true;
    securityError = false;
    try { securityLevel = await saveDownloadSecurityLevel(level); }
    catch (error) { logIgnored(error); securityError = true; }
    finally { savingSecurity = false; }
  }

  /** Downloads or removes Spark's own FFmpeg. */
  async function changeFfmpeg(install: boolean): Promise<void> {
    ffmpegBusy = true;
    ffmpegError = false;
    ffmpegPercent = install ? 0 : null;
    try { ffmpeg = await (install ? installFfmpeg() : removeFfmpeg()); }
    catch (error) { logIgnored(error); ffmpegError = true; }
    finally { ffmpegBusy = false; ffmpegPercent = null; }
  }

  function ffmpegDescription(status: FfmpegStatus): string {
    const size = formatMegabytes(status.download_bytes);
    if (status.installed) return $t("settings.ffmpeg_installed", { version: status.version });
    if (status.system) return $t("settings.ffmpeg_system", { size });
    if (status.available) return $t("settings.ffmpeg_missing", { size });
    return $t("settings.ffmpeg_unavailable");
  }

  function selectSecurity(event: Event): void {
    const slider = event.currentTarget as HTMLInputElement;
    const next = securityLevels[slider.valueAsNumber];
    previewSecurityPosition = null;
    slider.valueAsNumber = appliedSecurityPosition;
    if (!next || next === securityLevel) return;
    if (next === "allow") confirmAllow = true;
    else void setSecurityLevel(next);
  }
</script>

<section class="setting-group" aria-labelledby="downloads-heading">
  <h2 id="downloads-heading" class="group-title">{$t("settings.downloads_category")}</h2>

  <div class="setting-row" id="setting-download-location" tabindex="-1" data-testid="download-location">
    <div class="row-text">
      <span class="row-label">{$t("settings.download_location")}</span>
      <span class="row-desc" data-testid="download-location-path">{$downloadLocation?.path ?? ""}</span>
    </div>
    <div>
      {#if $downloadLocation && !$downloadLocation.is_default}
        <button class="pill-action" type="button" onclick={() => void useDefaultDownloadLocation()} data-testid="download-location-reset">{$t("settings.download_location_reset")}</button>
      {/if}
      <button class="pill-action" type="button" onclick={() => void pickDownloadLocation()} data-testid="download-location-change">{$t("settings.download_location_change")}</button>
    </div>
  </div>
  {#if $downloadLocationError}<p class="row-desc" role="alert" data-testid="download-location-error">{$t("settings.download_location_error")}</p>{/if}

  <div class="setting-row" id="setting-download-destination" tabindex="-1">
    <div class="row-text"><span class="row-label">{$t("settings.ask_download_destination")}</span><span class="row-desc">{$t("settings.ask_download_destination_description")}</span></div>
    <input type="checkbox" checked={$askDownloadDestination} aria-label={$t("settings.ask_download_destination")} onchange={event => void setAskDownloadDestination(event.currentTarget.checked).catch(logIgnored)} />
  </div>

  <div class="setting-row" id="setting-download-security" tabindex="-1">
    <div class="row-text">
      <label for="download-security-level" class="row-label">{$t("settings.download_security")}</label>
      <span id="download-security-description" class="row-desc">{$t(`settings.download_security_${appliedSecurityLevel}_description`)}</span>
    </div>
    <div class="range-control download-security-range">
      <div class="download-security-track" data-position={previewSecurityPosition ?? appliedSecurityPosition}>
        <input id="download-security-level" type="range" min="0" max={securityLevels.length - 1} step="1"
          value={appliedSecurityPosition} aria-label={$t("settings.download_security")}
          aria-valuetext={$t(`settings.download_security_${appliedSecurityLevel}`)} aria-describedby="download-security-description"
          disabled={securityLevel === null || savingSecurity || confirmAllow}
          oninput={event => { previewSecurityPosition = event.currentTarget.valueAsNumber; }}
          onchange={selectSecurity} data-testid="download-security-level" />
      </div>
      <div class="download-security-stops" aria-hidden="true">
        {#each securityLevels as level (level)}
          <span class:current={level === appliedSecurityLevel}>{$t(`settings.download_security_${level}_short`)}</span>
        {/each}
      </div>
    </div>
  </div>
  {#if confirmAllow}
    <div class="setting-row" data-testid="download-security-confirm">
      <p class="row-desc" role="status">{$t("settings.download_security_confirm")}</p>
      <div>
        <button class="pill-action" type="button" onclick={() => { confirmAllow = false; }} data-testid="download-security-cancel">{$t("downloads.cancel_1976")}</button>
        <button class="pill-action" type="button" onclick={() => void setSecurityLevel("allow")} data-testid="download-security-allow">{$t("settings.download_security_allow")}</button>
      </div>
    </div>
  {/if}
  {#if securityError}<p class="row-desc" role="alert">{$t("settings.download_security_error")}</p>{/if}

  <div class="setting-row" id="setting-show-downloads-when-done" tabindex="-1">
    <div class="row-text"><span class="row-label">{$t("settings.show_downloads_when_done")}</span><span class="row-desc">{$t("settings.show_downloads_when_done_description")}</span></div>
    <input type="checkbox" checked={$showDownloadsWhenDone} aria-label={$t("settings.show_downloads_when_done")} onchange={event => setShowDownloadsWhenDone(event.currentTarget.checked)} data-testid="show-downloads-when-done" />
  </div>

  {#if ffmpeg}
    <div class="setting-row" id="setting-ffmpeg" tabindex="-1" data-testid="ffmpeg-setting">
      <div class="row-text">
        <span class="row-label">{$t("settings.ffmpeg")}</span>
        <span class="row-desc" data-testid="ffmpeg-status">{ffmpegDescription(ffmpeg)}</span>
      </div>
      <div>
        {#if ffmpeg.installed}
          <button class="pill-action" type="button" disabled={ffmpegBusy} onclick={() => void changeFfmpeg(false)} data-testid="ffmpeg-remove">{$t("settings.ffmpeg_remove")}</button>
        {:else if ffmpeg.available}
          <button class="pill-action" type="button" disabled={ffmpegBusy} onclick={() => void changeFfmpeg(true)} data-testid="ffmpeg-install">
            {ffmpegPercent === null ? $t("settings.ffmpeg_install") : $t("settings.ffmpeg_installing", { percent: ffmpegPercent })}
          </button>
        {/if}
      </div>
    </div>
    {#if ffmpegError}<p class="row-desc" role="alert">{$t("settings.ffmpeg_error")}</p>{/if}
  {/if}
</section>
