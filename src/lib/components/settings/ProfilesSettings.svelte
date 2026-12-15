<script lang="ts">
  import { onMount } from "svelte";
  import { formatDate, t, type MessageKey } from "../../i18n";
  import {
    askProfileAtStartup, changeAskAtStartup, changeProfileName, changeStartupProfile, loadProfiles, loadStartupPrefs, openProfileWindow, profiles, profilesBusy, profilesFailure, profilesNotice, removeProfile, submitProfile,
  } from "../../stores/profilesStore";
  import { lockState } from "../../stores/appLockStore";
  import type { ProfileInfo } from "../../types/profiles";
  import { isTauriRuntime } from "../../services/bridge/runtime";
  import { newProfileFormKey, openProfileForm } from "../../services/profile/create-form";
  import { logIgnored } from "../../services/ignored-error";
  import CreateProfileDialog from "../profile/CreateProfileDialog.svelte";
  import ProfileAvatar from "../profile/ProfileAvatar.svelte";
  import "../profile/profile-avatar.css";
  import AppLockCard from "./AppLockCard.svelte";

  const projected = isTauriRuntime();
  const formKey = projected ? newProfileFormKey() : undefined;
  let creating = $state(false);
  let reply = $state<{ request: number; error: MessageKey | null }>();
  let handlingRequest = false;
  /** The profile being renamed, with the text typed so far. */
  let renaming = $state<{ id: string; value: string } | null>(null);
  /** The profile about to be deleted, with the name typed to confirm. */
  let deleting = $state<{ id: string; typed: string } | null>(null);

  const list = $derived($profiles);
  const current = $derived(list?.items.find(item => item.id === list.current));

  onMount(() => { void loadProfiles(); void loadStartupPrefs(); });

  const label = (profile: ProfileInfo) => (profile.is_default ? $t("profiles.default_name") : profile.name);
  // The lock card of this profile knows right away when its lock changes; the list is read on load.
  const hasLock = (profile: ProfileInfo) =>
    profile.id === list?.current && $lockState ? $lockState.enabled : !!list?.locked.includes(profile.id);
  const createdOn = (profile: ProfileInfo) =>
    $t("profiles.created_on", { date: $formatDate(profile.created_at * 1000, { dateStyle: "medium" }) });

  function reportPhotoFailure() {
    logIgnored(new Error("Profile photo could not be prepared in Settings"));
  }

  function receiveProfile(button: HTMLButtonElement) {
    const receive = async (event: Event) => {
      if (!formKey) return;
      const { request, packet } = (event as CustomEvent<{ request: number; packet: string }>).detail;
      if (request === 0) {
        if (packet === "photo-invalid") reportPhotoFailure();
        else logIgnored(new Error(`Submitting the profile form in Settings failed (${packet})`));
        return;
      }
      if (handlingRequest) return;
      handlingRequest = true;
      try {
        const form = await openProfileForm(packet, formKey, request);
        try {
          reply = { request, error: await submitProfile(form) };
        } finally {
          form.password = "";
        }
      } catch {
        logIgnored(new Error("The profile form from Settings could not be read"));
        reply = { request, error: "profiles.error_failed" };
      } finally {
        handlingRequest = false;
      }
    };
    button.addEventListener("profilecreate", receive);
    return { destroy: () => button.removeEventListener("profilecreate", receive) };
  }

  async function saveName(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (renaming && await changeProfileName(renaming.id, renaming.value)) renaming = null;
  }

  async function confirmDelete(profile: ProfileInfo): Promise<void> {
    if (!deleting || deleting.typed.trim() !== profile.name) return;
    if (await removeProfile(profile.id)) deleting = null;
  }
</script>

<section class="setting-group" aria-labelledby="profiles-heading">
  <h2 id="profiles-heading" class="group-title">{$t("profiles.category")}</h2>
  <p class="row-desc" data-testid="profiles-intro">{$t("profiles.intro")}</p>
  {#if current && !current.is_default}<p class="row-desc" data-testid="profiles-updates-note">{$t("profiles.updates_note")}</p>{/if}
  {#if $profilesFailure}<p class="row-desc" role="alert" data-testid="profiles-error">{$t($profilesFailure)}</p>{/if}
  {#if $profilesNotice}<p class="row-desc" role="status" data-testid="profiles-notice">{$t("profiles.opened")}</p>{/if}

  {#if list}
    <div class="setting-subgroup" role="group" aria-labelledby="profiles-list-heading">
      <h3 class="subgroup-title" id="profiles-list-heading">{$t("profiles.group_list")}</h3>
      <div class="profile-list" data-testid="profiles-list">
        {#each list.items as profile (profile.id)}
          {@const isCurrent = profile.id === list.current}
          <div class="setting-row profile-row" class:current={isCurrent} id={`setting-profile-${profile.id}`} tabindex="-1" data-testid="profile-row"
            data-profile-id={profile.id} aria-current={isCurrent ? "true" : undefined}>
            {#if renaming?.id === profile.id}
              <form class="row-text" onsubmit={saveName}>
                <label class="row-label" for={`profile-name-${profile.id}`}>{$t("profiles.name_label")}</label>
                <input id={`profile-name-${profile.id}`} type="text" maxlength="40" autocomplete="off" spellcheck="false" bind:value={renaming.value}
                  disabled={$profilesBusy} data-testid="profile-rename-input" />
                <div>
                  <button class="pill-action" type="submit" disabled={$profilesBusy || !renaming.value.trim()} data-testid="profile-rename-save">{$t("profiles.save")}</button>
                  <button class="pill-action" type="button" onclick={() => (renaming = null)}>{$t("profiles.cancel")}</button>
                </div>
              </form>
            {:else}
              <div class="profile-identity">
                <ProfileAvatar name={label(profile)} avatar={profile.avatar} />
                <div class="row-text profile-text">
                  <div class="profile-title">
                    {#if !profile.is_default}
                      <button
                        class="profile-name-btn"
                        type="button"
                        disabled={$profilesBusy}
                        title={$t("profiles.rename")}
                        aria-label={`${label(profile)} — ${$t("profiles.rename")}`}
                        onclick={() => { deleting = null; renaming = { id: profile.id, value: profile.name }; }}
                        data-testid="profile-rename"
                      >
                        <span class="row-label" data-testid="profile-name">{label(profile)}</span>
                        <svg class="profile-edit-icon" viewBox="0 0 16 16" fill="none" aria-hidden="true">
                          <path d="M11.333 2a1.886 1.886 0 0 1 2.667 2.667L5.667 13 2 14l1-3.667L11.333 2Z" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" />
                        </svg>
                      </button>
                    {:else}
                      <span class="row-label" data-testid="profile-name">{label(profile)}</span>
                    {/if}
                    <span class="profile-badges">
                      {#if isCurrent}<span class="profile-badge current" data-testid="profile-current">{$t("profiles.current_badge")}</span>{/if}
                      {#if profile.is_default}<span class="profile-badge" data-testid="profile-default">{$t("profiles.badge_default")}</span>{/if}
                      {#if list.startup === profile.id}<span class="profile-badge" data-testid="profile-startup">{$t("profiles.badge_startup")}</span>{/if}
                      {#if hasLock(profile)}<span class="profile-badge" data-testid="profile-locked">{$t("profiles.badge_locked")}</span>{/if}
                    </span>
                  </div>
                  <span class="row-desc" data-testid="profile-meta">{profile.is_default ? $t("profiles.default_meta") : createdOn(profile)}</span>
                </div>
              </div>
              <div class="profile-actions">
                {#if !isCurrent}
                  <button class="pill-action" type="button" disabled={$profilesBusy} onclick={() => void openProfileWindow(profile.id)} data-testid="profile-open">{$t("profiles.open")}</button>
                {/if}
                {#if list.items.length > 1 && list.startup !== profile.id}
                  <button class="pill-action" type="button" disabled={$profilesBusy} onclick={() => void changeStartupProfile(profile.id)} data-testid="profile-set-startup">{$t("profiles.set_startup")}</button>
                {/if}
                {#if !profile.is_default && !isCurrent}
                  <button class="pill-action" type="button" disabled={$profilesBusy} onclick={() => { renaming = null; deleting = { id: profile.id, typed: "" }; }} data-testid="profile-delete">{$t("profiles.delete")}</button>
                {/if}
              </div>
            {/if}
          </div>
          {#if deleting?.id === profile.id}
            <div class="setting-row profile-delete-row" data-testid="profile-delete-confirm">
              <div class="row-text">
                <span class="row-label">{$t("profiles.delete_title", { name: profile.name })}</span>
                <span class="row-desc">{$t("profiles.delete_warning")}</span>
                <label class="row-desc" for={`profile-delete-${profile.id}`}>{$t("profiles.delete_type")}</label>
                <input id={`profile-delete-${profile.id}`} type="text" maxlength="40" autocomplete="off" spellcheck="false" bind:value={deleting.typed}
                  disabled={$profilesBusy} data-testid="profile-delete-input" />
                <div class="confirm-buttons">
                  <button class="pill-action" type="button" disabled={$profilesBusy || deleting.typed.trim() !== profile.name} onclick={() => void confirmDelete(profile)} data-testid="profile-delete-submit">{$t("profiles.delete_confirm")}</button>
                  <button class="pill-action" type="button" onclick={() => (deleting = null)}>{$t("profiles.cancel")}</button>
                </div>
              </div>
            </div>
          {/if}
        {/each}

        <div class="setting-row profile-new-card" id="setting-profile-new" tabindex="-1" data-testid="profile-new">
          <div class="new-profile-icon" aria-hidden="true">+</div>
          <div class="row-text profile-text">
            <span class="row-label">{$t("profiles.new_label")}</span>
            <span class="row-desc">{$t("profiles.new_description", { count: list.items.length, max: list.max })}</span>
          </div>
          <div class="profile-actions">
            <button class="pill-action" type="button" disabled={$profilesBusy || list.items.length >= list.max} data-testid="profile-create"
              aria-haspopup="dialog" data-profile-create-key={formKey} data-profile-create-request={reply?.request}
              data-profile-create-error={reply?.error ?? undefined} use:receiveProfile onclick={() => { if (!projected) creating = true; }}>
              {$t("profiles.create")}
            </button>
          </div>
        </div>
      </div>
    </div>

    <div class="setting-subgroup" role="group" aria-labelledby="profiles-startup-heading">
      <h3 class="subgroup-title" id="profiles-startup-heading">{$t("profiles.group_startup")}</h3>
      <div class="setting-row" id="setting-profile-startup" tabindex="-1">
        <div class="row-text">
          <span class="row-label">{$t("profiles.startup_label")}</span>
          <span class="row-desc">{$t("profiles.startup_description")}</span>
        </div>
        <input type="checkbox" checked={$askProfileAtStartup} disabled={$profilesBusy} aria-label={$t("profiles.startup_label")}
          onchange={event => void changeAskAtStartup(event.currentTarget.checked)} data-testid="profile-ask-startup" />
      </div>
    </div>
  {/if}

  <div class="setting-subgroup" role="group" aria-labelledby="profiles-security-heading">
    <h3 class="subgroup-title" id="profiles-security-heading" data-testid="profiles-security-heading">
      {current ? $t("profiles.group_security", { name: label(current) }) : $t("profiles.group_security_plain")}
    </h3>
    <AppLockCard />
  </div>
</section>

{#if creating}
  <CreateProfileDialog onclose={() => (creating = false)} oncreate={submitProfile} onphotofailure={reportPhotoFailure} />
{/if}

<style>
  input[type="text"] { min-width: 0; width: min(320px, 100%); padding: 7px 9px; border-radius: 7px; border: 1px solid var(--border-subtle); background: var(--bg-glass-elevated); color: var(--text-primary); font-size: 12px; font-family: inherit; }
  input[type="text"]:disabled { opacity: 0.6; }
  form.row-text, .row-text { display: flex; flex-direction: column; gap: 6px; align-items: flex-start; }
  .profile-list { display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 12px; align-items: stretch; }
  .profile-row, .profile-new-card {
    flex-direction: column; align-items: center; justify-content: space-between; text-align: center;
    gap: 12px; padding: 20px 16px 14px; min-height: 224px; border-radius: 14px;
    transition: border-color 0.16s ease, transform 0.14s ease, background 0.16s ease;
  }
  .profile-row:hover, .profile-new-card:hover { transform: translateY(-1px); }
  .profile-row :global(.profile-avatar) { width: 68px; height: 68px; font-size: 24px; }
  .profile-identity { display: flex; flex-direction: column; align-items: center; gap: 10px; width: 100%; min-width: 0; }
  .profile-text { align-items: center; text-align: center; gap: 6px; width: 100%; min-width: 0; }
  .profile-title { display: flex; flex-direction: column; align-items: center; gap: 6px; width: 100%; }
  .profile-title :global(.row-label), .profile-new-card :global(.row-label) { font-size: 16px; }
  .profile-name-btn {
    display: inline-flex; align-items: center; justify-content: center; gap: 6px;
    max-width: 100%; padding: 2px 7px; border: 1px solid transparent; border-radius: 7px;
    background: transparent; color: var(--text-primary); cursor: pointer;
    transition: background 0.14s ease, border-color 0.14s ease;
  }
  .profile-name-btn:hover:not(:disabled) { background: rgba(255, 255, 255, 0.06); border-color: var(--border-subtle); }
  .profile-name-btn:disabled { opacity: 0.6; cursor: default; }
  .profile-edit-icon { width: 13px; height: 13px; flex-shrink: 0; color: var(--text-muted); opacity: 0.75; transition: color 0.14s ease, opacity 0.14s ease; }
  .profile-name-btn:hover:not(:disabled) .profile-edit-icon { color: var(--text-primary); opacity: 1; }
  .profile-badges { display: inline-flex; flex-wrap: wrap; justify-content: center; gap: 5px; }
  .profile-badge { padding: 2px 8px; border-radius: 99px; border: 1px solid var(--border-subtle); background: var(--bg-glass-elevated); color: var(--text-secondary); font-size: 10.5px; font-weight: 600; line-height: 1.5; white-space: nowrap; }
  .profile-badge.current { border-color: transparent; background: var(--accent-primary); color: var(--accent-foreground); }
  .profile-row.current { border-color: color-mix(in srgb, var(--accent-primary) 45%, transparent); background: color-mix(in srgb, var(--accent-primary) 6%, var(--settings-row-bg)); }
  .profile-actions { display: flex; flex-wrap: wrap; justify-content: center; gap: 6px; width: 100%; margin-top: auto; padding-top: 10px; border-top: 1px solid var(--border-subtle); }
  .profile-actions:empty { display: none; }
  .profile-actions :global(.pill-action),
  .profile-row form :global(.pill-action) { min-height: 26px; padding: 0 11px; font-size: 11.5px; }
  .profile-row form.row-text { align-items: center; width: 100%; }
  .profile-row form.row-text > div, .confirm-buttons { display: flex; gap: 6px; flex-wrap: wrap; justify-content: center; }
  .profile-delete-row { grid-column: 1 / -1; }
  .profile-new-card { border-style: dashed; background: rgba(255, 255, 255, 0.015); }
  .new-profile-icon {
    width: 68px; height: 68px; border-radius: 50%; display: grid; place-items: center;
    border: 1px dashed var(--border-subtle); background: rgba(255, 255, 255, 0.04);
    color: var(--text-secondary); font-size: 28px; font-weight: 500; line-height: 1;
  }
</style>
