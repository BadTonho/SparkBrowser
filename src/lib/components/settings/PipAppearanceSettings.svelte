<script lang="ts">
  import {t} from "../../i18n";
  import {pipWindowShadow,pipShadowBusy,pipShadowError,setPipWindowShadow,preferNativePip,setPreferNativePip} from "../../stores/pipAppearanceStore";
  import ErrorMessage from "../status/ErrorMessage.svelte";
  import {logIgnored} from "../../services/ignored-error";
</script>

<div class="setting-row" id="setting-pip-window-shadow" tabindex="-1">
  <div class="row-text">
    <span class="row-label">{$t("settings.pip_window_shadow")}</span>
    <span class="row-desc">{$t("settings.pip_window_shadow_description")}</span>
  </div>
  <button class="pill-action" class:active={$pipWindowShadow} data-testid="setting-pip-shadow" aria-label={$t("settings.pip_window_shadow")} aria-pressed={$pipWindowShadow} disabled={$pipShadowBusy} onclick={()=>{void setPipWindowShadow(!$pipWindowShadow).catch(logIgnored);}}>
    {$pipWindowShadow ? $t("settings.on") : $t("settings.off_ca79")}
  </button>
</div>
<ErrorMessage error={$pipShadowError} />

<div class="setting-row" id="setting-pip-player-mode" tabindex="-1">
  <div class="row-text">
    <span class="row-label">{$t("settings.pip_player_mode")}</span>
    <span class="row-desc">{$t("settings.pip_player_mode_description")}</span>
  </div>
  <div class="timer-pills" role="group" aria-label={$t("settings.pip_player_mode")}>
    <button
      class="mini-pill"
      class:selected={!$preferNativePip}
      data-testid="setting-pip-mode-spark"
      aria-pressed={!$preferNativePip}
      onclick={() => setPreferNativePip(false)}
    >
      {$t("settings.pip_mode_spark")}
    </button>
    <button
      class="mini-pill"
      class:selected={$preferNativePip}
      data-testid="setting-pip-mode-native"
      aria-pressed={$preferNativePip}
      onclick={() => setPreferNativePip(true)}
    >
      {$t("settings.pip_mode_native")}
    </button>
  </div>
</div>
