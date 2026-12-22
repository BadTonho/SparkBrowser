<script lang="ts">
  import { motionAllowed } from "../../services/motion";
  import { onMount, tick } from "svelte";
  import PanelViewNode from "./PanelViewNode.svelte";
  import { focusDialog } from "../../actions/focusDialog";
  import { syncDownloadFocus } from "../../services/download-panel-focus";
  let { surface }: { surface: "tools" | "downloads" | "extensions" | "settings-quick" | "titlebar-menu" | "suggestions" | "commands" | "resources" | "video-download" | "tab-search" } = $props();
  const extensions = $derived(surface === "extensions");
  const downloads = $derived(surface === "downloads");
  const quickSettings = $derived(surface === "settings-quick");
  const titlebarMenu = $derived(surface === "titlebar-menu");
  // The address bar's suggestions: a list below the address bar that never takes the keyboard.
  const suggestions = $derived(surface === "suggestions");
  // The command bar: a window-wide layer above the page. The transparent backdrop handles outside clicks.
  const commands = $derived(surface === "commands");
  // The resources panel: a popover under its button, like the quick settings.
  const resources = $derived(surface === "resources");
  const video = $derived(surface === "video-download");
  const tabSearch = $derived(surface === "tab-search");
  const tools = $derived(surface === "tools");
  const setter = $derived(extensions ? "__sparkSetExtensionsPopover" : video ? "__sparkSetVideoDownloadPopover" : tabSearch ? "__sparkSetTabSearchPopover" : downloads ? "__sparkSetDownloadsPopover" : quickSettings ? "__sparkSetQuickSettingsPopover" : titlebarMenu ? "__sparkSetTitlebarMenuPopover" : suggestions ? "__sparkSetSuggestionsPopover" : commands ? "__sparkSetCommandsPopover" : resources ? "__sparkSetResourcesPopover" : "__sparkSetToolsPopover");
  import { panelPosition, isPanelTrigger, type PanelPresentation, type PanelViewAction } from "../../services/panel-presentation";
  import "../tools/tools.css";
  import "../downloads/downloads.css";
  import "../extensions/extensions.css";
  import { extensionsPosition } from "../extensions/extensions-position";
  import "../settings/settings-quick.css";
  import "../titlebar/titlebar-menu.css";
  import "../titlebar/suggestions.css";
  import "../commandbar/commandbar.css";
  import "../titlebar/address-launcher.css";
  import "../resources/resources.css";
  import "../video-download/video-download.css";
  import "../tabs/tab-search.css";
  import "./popover-motion.css";
  import "./panel-backdrop.css";

  type Payload = PanelPresentation & { visible: boolean; token: string; sessionId: number; animate?: boolean; quickBackdropRevision?: number; backdropRevision?: number };
  type BackdropTile = { image: string; bounds: { x: number; y: number; width: number; height: number } };
  let presentation = $state<Payload | null>(null);
  let suggestionsExiting = $state(false);
  let tabSearchExiting = $state(false);
  let backdropTiles = $state<BackdropTile[]>([]);
  const sharedBackdrop = $derived(commands || suggestions || tabSearch || resources || video || titlebarMenu);
  const backdropSetter = $derived(extensions ? "__sparkSetExtensionsBackdrop" : quickSettings
    ? "__sparkSetQuickSettingsBackdrop" : downloads ? "__sparkSetDownloadsBackdrop" : tools ? "__sparkSetToolsBackdrop" : "__sparkSetPanelBackdrop");
  const backdropRev = (value: Payload | null | undefined) => quickSettings ? value?.quickBackdropRevision : value?.backdropRevision;
  const panelBlur = $derived(presentation?.backdropRevision !== undefined &&
    presentation.theme["--modal-surface-filter"]?.startsWith("blur(") &&
    parseFloat(presentation.theme["--modal-surface-blur"]) > 0 &&
    Number(presentation.theme["--modal-surface-opacity"]) < 1);
  const dialogBlur = $derived(commands && presentation?.backdropRevision !== undefined &&
    parseFloat(presentation.theme["--overlay-backdrop-blur"]) > 0);
  let root = $state<HTMLDivElement>(null!);
  const pending = new Map<number, number>();
  let sequence = 0;
  let closing = false;
  let closedSession = 0;
  let presentationGeneration = 0;
  let pendingOpeningFocus = false;
  const outbox: PanelViewAction[] = [];
  let inFlight: number | null = null;
  let viewport = $state({ width: innerWidth, height: innerHeight });
  // This web view starts at the bottom of the address bar, so the list is placed from its top edge, at the bar's own width.
  const position = $derived(presentation ? (commands
    ? { left: 0, top: 0, width: viewport.width, maxHeight: viewport.height }
    : suggestions
    ? { left: presentation.anchor.left, top: 4, width: presentation.anchor.width, maxHeight: Math.max(0, viewport.height - 8) }
    : extensions ? extensionsPosition(presentation.anchor, viewport.width, viewport.height)
    : panelPosition(presentation.anchor, viewport.width, viewport.height, downloads ? { width: 480, maxHeight: 560 } : quickSettings ? { width: 300, maxHeight: 640 } : titlebarMenu ? { width: 240, maxHeight: 560 } : resources ? { width: 340, maxHeight: 560 } : video ? { width: 360, maxHeight: 560 } : tabSearch ? { width: 344, maxHeight: 500 } : undefined)) : null);
  function downloadFocus(node: HTMLElement) { return extensions || downloads || quickSettings || titlebarMenu || resources || video || tabSearch ? focusDialog(node, { onEscape: () => send({ kind: "dismiss", reason: "escape" }) }) : undefined; }
  function pump() {
    if (!presentation || inFlight !== null) return;
    const action = outbox.shift();
    if (!action) return;
    const next = ++sequence;
    inFlight = next;
    if ("target" in action && ["input", "change"].includes(action.kind) && !outbox.some(queued => "target" in queued && queued.target === action.target && ["input", "change"].includes(queued.kind))) pending.set(action.target, next);
    const url = new URL(`spark-internal://${surface}-popover/action`);
    url.searchParams.set("token", presentation.token);
    url.searchParams.set("sequence", String(next));
    url.searchParams.set("payload", JSON.stringify(action));
    location.href = url.toString();
  }
  function send(action: PanelViewAction) {
    if (!presentation || closing) return;
    if (action.kind === "dismiss") closing = true;
    const last = outbox.at(-1);
    if ((action.kind === "input" || action.kind === "change")) {
      pending.set(action.target, Infinity);
      if (last?.kind === action.kind && "target" in last && last.target === action.target) outbox.pop();
    }
    outbox.push(action);
    pump();
  }
  onMount(() => {
    const set = async (value: Payload) => {
      if (!value.visible) {
        closedSession = Math.max(closedSession, value.sessionId);
        if (presentation && presentation.sessionId > value.sessionId) return;
        presentationGeneration++;
        pendingOpeningFocus = false;
        backdropTiles = [];
        outbox.length = 0; inFlight = null;
        if (suggestions && value.animate && presentation?.sessionId === value.sessionId &&
            motionAllowed()) {
          closing = true;
          suggestionsExiting = true;
        } else if (tabSearch && value.animate && presentation?.sessionId === value.sessionId &&
            motionAllowed()) {
          closing = true;
          tabSearchExiting = true;
        } else {
          presentation = null;
          suggestionsExiting = false;
          tabSearchExiting = false;
        }
        return;
      }
      if (value.sessionId <= closedSession) return;
      const opening = presentation?.sessionId !== value.sessionId;
      if (!opening && presentation && value.revision < presentation.revision) return;
      if (opening || backdropRev(presentation) !== backdropRev(value)) backdropTiles = [];
      const generation = ++presentationGeneration;
      if (opening) { sequence = 0; pending.clear(); closing = false; suggestionsExiting = false; tabSearchExiting = false; outbox.length = 0; inFlight = null; pendingOpeningFocus = true; }
      const hadForm = !!root?.querySelector('[data-testid="download-url"]');
      presentation = value;
      if (inFlight !== null && value.ack >= inFlight) inFlight = null;
      pump();
      document.documentElement.lang = value.locale;
      for (const [key, color] of Object.entries(value.theme)) document.documentElement.style.setProperty(key, color);
      await tick();
      if (generation !== presentationGeneration || closing) return;
      const focusOpening = pendingOpeningFocus;
      pendingOpeningFocus = false;
      if (downloads) syncDownloadFocus(root, focusOpening, hadForm);
      else if (extensions && focusOpening) root?.querySelector<HTMLElement>('[data-testid="extensions-search"]')?.focus();
      else if (quickSettings && focusOpening) root?.querySelector<HTMLElement>('[data-testid="settings-quick-theme-dark"], [data-testid="settings-quick-theme-light"]')?.focus();
      else if (titlebarMenu && focusOpening) root?.querySelector<HTMLElement>('.titlebar-menu button:not(:disabled)')?.focus();
      else if (video && focusOpening) root?.querySelector<HTMLElement>(".video-download-panel button")?.focus();
      else if (tabSearch && focusOpening) root?.querySelector<HTMLInputElement>(".tab-search-input")?.focus();
      else if (resources && focusOpening) root?.querySelector<HTMLElement>(".resources-panel button")?.focus();
      else if (focusOpening && commands) { const field = root?.querySelector<HTMLInputElement>(".command-input"); field?.focus(); field?.select(); }
      else if (focusOpening && !suggestions) root?.querySelector<HTMLElement>("[role=tab][aria-selected=true]")?.focus();
      // The highlight moves in the shell; this copy only has to keep the highlighted row in view.
      if (commands) {
        if (document.activeElement === document.body) root?.querySelector<HTMLInputElement>(".command-input")?.focus();
        root?.querySelector<HTMLElement>(".command-item.selected")?.scrollIntoView({ block: "nearest" });
      }
      if (tabSearch) root?.querySelector<HTMLElement>(".tab-search-row.selected")?.scrollIntoView({ block: "nearest" });
    };
    (window as unknown as Record<string, typeof set>)[setter] = set;
    const setBackdrop = (sessionId: number, revision: number, tiles: BackdropTile[]) => {
      if (!closing && presentation?.sessionId === sessionId && backdropRev(presentation) === revision) {
        backdropTiles = tiles;
      }
    };
    const bridge = window as unknown as Record<string, typeof setBackdrop>;
    const captureCallback = backdropSetter;
    if (captureCallback) bridge[captureCallback] = setBackdrop;
    const click = (event: MouseEvent) => {
      const element = event.target instanceof Element ? event.target.closest<HTMLElement>("button[data-panel-control],summary[data-panel-control]") : null;
      if (!element || element.matches(":disabled")) return;
      event.preventDefault(); event.stopPropagation();
      send({ kind: "click", target: Number(element.dataset.panelControl) });
    };
    const edit = (event: Event) => {
      const target = event.target;
      if (!(target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement || target instanceof HTMLSelectElement)) return;
      send({ kind: event.type as "input" | "change", target: Number(target.dataset.panelControl), value: target.value, checked: target instanceof HTMLInputElement && target.checked });
    };
    const submit = (event: SubmitEvent) => { event.preventDefault(); const target = event.target as HTMLFormElement; send({ kind: "submit", target: Number(target.dataset.panelControl) }); };
    const keys = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        // A native dismiss permanently closes this session. Inside the catalog
        // use the same projected Back control as a pointer click.
        const back = commands && root?.querySelector<HTMLButtonElement>(".command-path[data-panel-control]");
        if (back) send({ kind: "click", target: Number(back.dataset.panelControl) });
        else send({ kind: "dismiss", reason: "escape" });
        return;
      }
      const target = event.target as HTMLElement;
      // The shortcut that opens the bar also closes it.
      if (commands && (event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") { event.preventDefault(); send({ kind: "dismiss", reason: "escape" }); }
      // So do the address bar shortcuts, for the centered address bar drawn in the same layer.
      if (commands && (event.ctrlKey || event.metaKey) && ["l", "e"].includes(event.key.toLowerCase()) && root?.querySelector(".address-launcher")) { event.preventDefault(); send({ kind: "dismiss", reason: "escape" }); }
      // The bar's own key handling (moving the highlight, running the chosen row) lives in the shell.
      if (commands && target.matches?.(".command-input") && ["ArrowDown", "ArrowUp", "Enter"].includes(event.key)) {
        event.preventDefault();
        send({ kind: "keyboard", target: Number(target.dataset.panelControl), key: event.key, ctrl: event.ctrlKey, alt: event.altKey, shift: event.shiftKey, meta: event.metaKey });
      }
      if (tabSearch && (event.ctrlKey || event.metaKey) && event.shiftKey && event.key.toLowerCase() === "a") {
        event.preventDefault();
        send({ kind: "dismiss", reason: "escape" });
      }
      if (tabSearch && target.matches?.(".tab-search-input") && ["ArrowDown", "ArrowUp", "Enter"].includes(event.key)) {
        event.preventDefault();
        send({ kind: "keyboard", target: Number(target.dataset.panelControl), key: event.key, ctrl: event.ctrlKey, alt: event.altKey, shift: event.shiftKey, meta: event.metaKey });
      }
      if (titlebarMenu && ["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)) {
        const items = [...(root?.querySelectorAll<HTMLButtonElement>(".titlebar-menu button:not(:disabled)") ?? [])];
        if (items.length) {
          event.preventDefault();
          const i = items.indexOf(document.activeElement as HTMLButtonElement);
          const next = event.key === "Home" ? 0 : event.key === "End" ? items.length - 1 : (i + (event.key === "ArrowDown" ? 1 : -1) + items.length) % items.length;
          items[next]?.focus();
        }
        return;
      }
      if (target.getAttribute?.("role") === "tab" && ["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) {
        event.preventDefault();
        const items = [...root.querySelectorAll<HTMLElement>("[role=tab]")];
        const i = items.indexOf(target);
        const next = items[event.key === "Home" ? 0 : event.key === "End" ? items.length - 1 : (i + (event.key === "ArrowRight" ? 1 : -1) + items.length) % items.length];
        next.focus(); send({ kind: "click", target: Number(next.dataset.panelControl) });
      }
    };
    document.addEventListener("click", click, true);
    document.addEventListener("input", edit);
    document.addEventListener("change", edit);
    document.addEventListener("submit", submit);
    document.addEventListener("keydown", keys);
    return () => {
      if (captureCallback) delete bridge[captureCallback];
      document.removeEventListener("click", click, true); document.removeEventListener("input", edit);
      document.removeEventListener("change", edit); document.removeEventListener("submit", submit); document.removeEventListener("keydown", keys);
    };
  });
</script>

<svelte:window onresize={() => {
  if (viewport.width !== innerWidth || viewport.height !== innerHeight) backdropTiles = [];
  viewport = { width: innerWidth, height: innerHeight };
}} />
{#if presentation && position}
  <div class={extensions ? "extensions-dismiss" : downloads ? "downloads-dismiss" : quickSettings ? "settings-quick-dismiss" : titlebarMenu ? "titlebar-menu-dismiss" : resources ? "resources-dismiss" : video ? "video-download-dismiss" : tabSearch ? "tab-search-dismiss" : suggestions ? "suggestions-dismiss" : commands ? "commands-dismiss" : "tools-dismiss"} class:suggestions-exiting={suggestionsExiting} class:tab-search-exiting={tabSearchExiting} inert={suggestionsExiting || tabSearchExiting} role="presentation" onclick={event => {
    if (event.target === event.currentTarget) send({ kind: "dismiss", reason: (extensions || downloads || quickSettings || titlebarMenu || resources || video || tabSearch) && presentation && isPanelTrigger(presentation.anchor, event.clientX, event.clientY) ? "trigger" : "outside" });
  }}>
    {#if dialogBlur}
      <div class="command-page-blur" aria-hidden="true">
        {#each backdropTiles as tile}
          <img src={tile.image} alt="" draggable={false}
            style:left={`${tile.bounds.x}px`} style:top={`${tile.bounds.y}px`}
            style:width={`${tile.bounds.width}px`} style:height={`${tile.bounds.height}px`} />
        {/each}
      </div>
    {/if}
    <div class:captured-panel={sharedBackdrop && panelBlur} class="{commands || suggestions || tabSearch ? "" : "popover-enter "}{extensions ? "extensions-surface" : downloads ? "downloads-surface" : quickSettings ? "settings-quick-surface" : titlebarMenu ? "titlebar-menu-surface" : resources ? "resources-surface" : video ? "video-download-surface" : tabSearch ? "tab-search-surface" : suggestions ? "suggestions-surface" : commands ? "commands-surface" : "tools-surface"}" class:settings-quick-with-backdrop={quickSettings && presentation.quickBackdropRevision !== undefined} class:downloads-with-backdrop={downloads && presentation.backdropRevision !== undefined} class:tools-with-backdrop={tools && presentation.backdropRevision !== undefined} class:extensions-with-backdrop={extensions && backdropTiles.length > 0} bind:this={root} use:downloadFocus style:left={commands ? undefined : `${position.left}px`} style:top={commands || position.top === undefined ? undefined : `${position.top}px`} style:bottom={"bottom" in position && position.bottom !== undefined ? `${position.bottom}px` : undefined} style:width={commands ? undefined : `${position.width}px`} style:max-height={commands ? undefined : `${position.maxHeight}px`} style:--extensions-max-height={extensions ? `${position.maxHeight}px` : undefined} style:height={resources ? `${position.maxHeight}px` : undefined}>
      {#if sharedBackdrop ? panelBlur : backdropRev(presentation) !== undefined && (!extensions || backdropTiles.length > 0)}
        <div class={sharedBackdrop ? "panel-backdrop" : extensions ? "extensions-backdrop" : downloads ? "downloads-backdrop" : tools ? "tools-backdrop" : "settings-quick-backdrop"} aria-hidden="true">
          {#each backdropTiles as tile}
            <img src={tile.image} alt="" draggable={false}
              style:left={commands ? `calc(${tile.bounds.x}px - (100vw - 100%) / 2)` : `${tile.bounds.x - position.left}px`}
              style:top={commands ? `calc(${tile.bounds.y}px - var(--commands-top))`
                : suggestions ? `${tile.bounds.y - presentation.anchor.top - presentation.anchor.height - 4}px`
                : position.top === undefined && "bottom" in position
                ? `calc(100% + ${tile.bounds.y + (position.bottom ?? 0) - viewport.height}px)`
                : `${tile.bounds.y - (position.top ?? 0)}px`}
              style:width={`${tile.bounds.width}px`} style:height={`${tile.bounds.height}px`} />
          {/each}
        </div>
      {/if}
      <PanelViewNode node={presentation.tree} {pending} ack={presentation.ack} />
    </div>
  </div>
{/if}
