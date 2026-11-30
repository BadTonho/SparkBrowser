<script lang="ts">
  // The Discord card under the vertical tabs: the shared screen being watched, the current call and
  // the unread counters. Names come from Discord and are only ever shown as text; pictures arrive from
  // the backend as `data:` addresses.
  import { onMount } from "svelte";
  import { t } from "../../i18n";
  import { logIgnored } from "../../services/ignored-error";
  import { controlDiscordWidget, fetchDiscordWidget, onDiscordWidget, type DiscordAction, type DiscordCard } from "../../services/bridge/discord-widget";

  let card = $state<DiscordCard | null>(null);
  let ready = $derived(card?.status === "ready");
  let status = $derived(
    !card || card.status === "loading" ? $t("sidebar.discord_loading")
      : card.status === "signed_out" ? $t("sidebar.discord_signed_out")
      : card.status === "unreadable" ? $t("sidebar.discord_unreadable")
      : !card.call && card.items.length === 0 ? $t(card.unread ? "sidebar.discord_unread_only" : "sidebar.discord_quiet") : "",
  );

  const initial = (name: string) => [...name][0]?.toUpperCase() ?? "?";

  async function run(action: DiscordAction, key?: string) {
    try { await controlDiscordWidget(action, key); } catch (error) { logIgnored(error); }
  }

  onMount(() => {
    let disposed = false;
    let stop: (() => void) | undefined;
    void onDiscordWidget(next => { if (!disposed) card = next; }).then(unlisten => { if (disposed) unlisten(); else stop = unlisten; }).catch(logIgnored);
    void fetchDiscordWidget().then(next => { if (!disposed) card = next; }).catch(logIgnored);
    return () => { disposed = true; stop?.(); };
  });
</script>

{#if card}
  <section class="discord-card" aria-label={$t("sidebar.discord_region")}>
    {#if ready && card.stream}
      <button type="button" class="stream" onclick={() => run("open")} title={$t("sidebar.discord_watch")} aria-label={card.stream.name ? `${$t("sidebar.discord_watch")}: ${card.stream.name}` : $t("sidebar.discord_watch")}>
        {#if card.stream.image}<img src={card.stream.image} alt="" />{/if}
        <span class="live">{$t("sidebar.discord_live")}</span>
        {#if card.stream.name}<span class="streamer">{card.stream.name}</span>{/if}
      </button>
    {/if}
    <div class="head">
      <button type="button" class="logo" onclick={() => run("open")} title={$t("sidebar.discord_open")} aria-label={`Discord: ${$t("sidebar.discord_open")}`}>
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M8.5 6.8c2.3-.6 4.7-.6 7 0L16.6 5c1.5.3 2.7.8 3.6 1.4 1.5 3 2.2 6.3 2 9.9-1.3 1.2-2.8 2.1-4.6 2.7l-1.3-2.1c-2.8.8-5.8.8-8.6 0L6.4 19c-1.8-.6-3.3-1.5-4.6-2.7-.2-3.6.5-6.9 2-9.9.9-.6 2.1-1.1 3.6-1.4Z" /><circle cx="9" cy="12.2" r="1.1" /><circle cx="15" cy="12.2" r="1.1" /></svg>
        Discord
      </button>
      {#if ready && card.mentions > 0}<span class="badge" title={$t("sidebar.discord_mentions")}>{card.mentions}</span>{/if}
    </div>
    {#if ready && card.call}
      <div class="room">
        <p class="channel">{card.call.channel || $t("sidebar.discord_call")}</p>
        {#if card.call.place}<p class="place">{card.call.place}</p>{/if}
      </div>
      {#if card.call.participants.length > 0}
        <ul class="people">
          {#each card.call.participants as person, index (`${index}-${person.name}`)}
            <li class:speaking={person.speaking} title={person.name}>
              {#if person.avatar}<img class="avatar" src={person.avatar} alt="" />{:else}<span class="avatar" aria-hidden="true">{initial(person.name)}</span>{/if}
              <span class="who">{person.name}</span>
            </li>
          {/each}
        </ul>
      {/if}
      <div class="controls">
        {#if card.call.muted !== null}
          <button type="button" class:off={card.call.muted} aria-pressed={card.call.muted} onclick={() => run("mute")} title={$t(card.call.muted ? "sidebar.discord_unmute" : "sidebar.discord_mute")} aria-label={$t(card.call.muted ? "sidebar.discord_unmute" : "sidebar.discord_mute")}>
            <svg viewBox="0 0 24 24" aria-hidden="true"><rect x="9" y="3" width="6" height="11" rx="3" /><path d="M5 11a7 7 0 0 0 14 0M12 18v3" />{#if card.call.muted}<path d="M4 4l16 16" />{/if}</svg>
          </button>
        {/if}
        {#if card.call.deafened !== null}
          <button type="button" class:off={card.call.deafened} aria-pressed={card.call.deafened} onclick={() => run("deafen")} title={$t(card.call.deafened ? "sidebar.discord_undeafen" : "sidebar.discord_deafen")} aria-label={$t(card.call.deafened ? "sidebar.discord_undeafen" : "sidebar.discord_deafen")}>
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 15v-3a8 8 0 0 1 16 0v3" /><rect x="3" y="14" width="4" height="6" rx="1.5" /><rect x="17" y="14" width="4" height="6" rx="1.5" />{#if card.call.deafened}<path d="M4 4l16 16" />{/if}</svg>
          </button>
        {/if}
        <button type="button" class="hangup" onclick={() => run("hangup")} title={$t("sidebar.discord_hangup")} aria-label={$t("sidebar.discord_hangup")}>
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 14.5c5-5 13-5 18 0l-2.4 2.4-3.1-1.5v-2.6a12 12 0 0 0-7 0v2.6l-3.1 1.5Z" /></svg>
        </button>
      </div>
    {/if}
    {#if ready && card.items.length > 0}
      <ul class="unread">
        {#each card.items as item (item.key)}
          <li><button type="button" onclick={() => run("item", item.key)} title={item.name}><span>{item.name}</span><b>{item.count}</b></button></li>
        {/each}
      </ul>
    {/if}
    {#if status}<p class="status" role="status">{status}</p>{/if}
  </section>
{/if}

<style>
  .discord-card { flex-shrink: 0; display: flex; flex-direction: column; gap: 8px; max-height: 60%; overflow-y: auto; padding: 9px 10px 10px; border: 1px solid var(--border-subtle); border-radius: var(--radius-md); background: rgba(255, 255, 255, 0.035); color: var(--text-primary); font-size: 12px; scrollbar-width: thin; }
  .discord-card > * { flex-shrink: 0; }
  p, ul { margin: 0; padding: 0; list-style: none; }
  .stream { position: relative; display: block; width: 100%; aspect-ratio: 16 / 9; padding: 0; overflow: hidden; border: 1px solid var(--border-subtle); border-radius: 8px; background: #000; }
  .stream img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: contain; }
  .stream:hover { filter: brightness(1.1); }
  .live { position: absolute; top: 6px; left: 6px; padding: 0 6px; border-radius: 4px; background: #f23f43; color: #fff; font-size: 9px; font-weight: 800; letter-spacing: 0.4px; line-height: 15px; }
  .streamer { position: absolute; right: 0; bottom: 0; left: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; padding: 12px 8px 5px; background: linear-gradient(transparent, rgba(0, 0, 0, 0.75)); color: #fff; font-size: 10px; font-weight: 600; text-align: left; }
  .head { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .logo { display: flex; align-items: center; gap: 6px; padding: 0; color: #8891f2; font-size: 12px; font-weight: 800; }
  .logo svg { width: 16px; height: 16px; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linejoin: round; }
  .logo:hover { filter: brightness(1.2); }
  .badge, .unread b { flex: none; min-width: 18px; padding: 0 6px; border-radius: 999px; background: #f23f43; color: #fff; font-size: 10px; font-weight: 700; line-height: 16px; text-align: center; }
  .room { padding: 6px 9px; border: 1px solid rgba(35, 165, 90, 0.35); border-radius: 8px; background: rgba(35, 165, 90, 0.12); }
  .channel { display: flex; align-items: center; gap: 7px; overflow: hidden; white-space: nowrap; color: #3ddc84; font-weight: 700; }
  .channel::before { content: ""; flex: none; width: 7px; height: 7px; border-radius: 50%; background: #23a55a; box-shadow: 0 0 0 3px rgba(35, 165, 90, 0.25); }
  .place { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--text-muted); font-size: 10px; }
  .people { display: flex; flex-direction: column; gap: 1px; }
  .people li { display: flex; align-items: center; gap: 8px; min-width: 0; padding: 3px 4px; border-radius: 7px; }
  .people li:hover { background: rgba(255, 255, 255, 0.05); }
  .avatar { flex: none; display: grid; place-items: center; width: 24px; height: 24px; border-radius: 50%; background: #5865f2; color: #fff; font-size: 11px; font-weight: 700; object-fit: cover; box-shadow: 0 0 0 2px transparent; transition: box-shadow 0.12s ease; }
  .speaking .avatar { box-shadow: 0 0 0 2px #23a55a, 0 0 8px rgba(35, 165, 90, 0.6); }
  .who { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .speaking .who { font-weight: 700; }
  .controls { display: flex; justify-content: center; gap: 8px; padding-top: 8px; border-top: 1px solid var(--border-subtle); }
  .controls button { width: 32px; height: 32px; display: grid; place-items: center; border: 1px solid var(--border-subtle); border-radius: 50%; background: rgba(255, 255, 255, 0.05); color: inherit; }
  .controls button:hover { background: var(--bg-glass-hover); }
  .controls button.off { border-color: #f23f43; background: rgba(242, 63, 67, 0.18); color: #f23f43; }
  .controls button.hangup { width: 46px; border-color: #da373c; border-radius: 999px; background: #da373c; color: #fff; }
  .controls button.hangup:hover { filter: brightness(1.12); }
  .controls svg { width: 15px; height: 15px; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
  .unread { display: flex; flex-direction: column; gap: 3px; }
  .unread button { display: flex; align-items: center; justify-content: space-between; gap: 8px; width: 100%; padding: 4px 8px; border-radius: 7px; background: rgba(255, 255, 255, 0.05); color: inherit; text-align: left; }
  .unread button:hover { background: var(--bg-glass-hover); }
  .unread span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .status { color: var(--text-muted); font-size: 11px; }
  button:focus-visible { outline: 2px solid var(--accent-primary); outline-offset: 2px; }
  @media (prefers-reduced-motion: reduce) { .avatar { transition: none; } }
</style>
