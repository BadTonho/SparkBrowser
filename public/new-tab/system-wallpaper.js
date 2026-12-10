// Where the background picture or video comes from: a file chosen here (wallpaper.js keeps it), the
// desktop wallpaper, followed as it changes, or one wallpaper installed in Wallpaper Engine.
// Spark finds the files; this page only receives addresses that open them.
(() => {
  const $ = id => (typeof document !== 'undefined' && typeof document.getElementById === 'function' ? document.getElementById(id) : null);
  const SOURCE_KEY = 'spark_wallpaper_source';
  let labels = {};
  let source = 'file';
  // What the background shows when the source is not a file; replaced on every change.
  let external = { media: null };
  let following = false;
  let received = false;
  let engineItems = null;
  let listing = false;
  let statusKey = '';
  let statusTitle = '';
  // The grid of wallpapers is emptied once nobody can see it (another source, or the panel closed), so its
  // pictures (often animated) are not kept decoded for as long as the tab lives. The wait lets the column
  // beside the panel slide away with its pictures still in it.
  const DROP_ITEMS_AFTER_MS = 600;
  let dropTimer = null;

  const text = key => labels[`newtab.widgets.${key}`] ?? key;
  const logFailure = (context, error) => window.__sparkLogIgnored?.(new Error(`${context}: ${error?.message ?? error}`, { cause: error }));
  const read = () => {
    try { return localStorage.getItem(SOURCE_KEY) || 'file'; } catch (error) { logFailure('Wallpaper source: read', error); return 'file'; }
  };
  source = read();
  const write = value => {
    try { localStorage.setItem(SOURCE_KEY, value); } catch (error) { logFailure('Wallpaper source: write', error); }
  };
  const send = (operation, data = {}) => window.dispatchEvent(new CustomEvent('spark-new-tab-action', { detail: { action: 'widgets', operation, data } }));
  const engineId = () => (source.startsWith('we:') ? source.slice(3) : '');
  const mode = () => (source === 'system' ? 'system' : source === 'engine' || source.startsWith('we:') ? 'engine' : 'file');

  // wallpaper.js asks this before its own file: null means "use the file".
  window.__sparkWallpaperExternal = () => (mode() === 'file' ? null : external);

  function changed() { window.dispatchEvent(new CustomEvent('spark-wallpaper-source')); }

  function show(payload) {
    received = true;
    const media = payload?.wallpaper;
    const mediaType = ['video', 'web'].includes(media?.media_type) ? media.media_type : 'image';
    external = { media: media?.url ? { mediaType, url: media.url, preview: media.preview ?? null } : null };
    statusTitle = media?.title ?? '';
    if (payload?.status !== 'ok' || !media) statusKey = {
      none: 'wallpaperSystemNone', unsupported_desktop: 'wallpaperSystemUnsupportedDesktop', not_found: 'wallpaperEngineNotFound',
    }[payload?.status] ?? 'wallpaperSystemError';
    else if (media.note === 'preview') statusKey = 'wallpaperNotePreview';
    else if (media.note === 'unsupported') statusKey = 'wallpaperNoteUnsupported';
    else statusKey = media.source === 'wallpaper_engine' ? 'wallpaperEngineShowing' : 'wallpaperSystemShowing';
    render();
    changed();
  }

  function apply() {
    const wantFollow = mode() === 'system';
    if (wantFollow !== following) {
      following = wantFollow;
      send(wantFollow ? 'system_wallpaper_follow' : 'system_wallpaper_unfollow');
    }
    received = false;
    external = { media: null };
    statusKey = '';
    if (mode() === 'engine') {
      if (engineId()) send('wallpaper_engine_select', { id: engineId() });
      else statusKey = 'wallpaperEngineChoose';
      if (!engineItems && !listing) { listing = true; send('wallpaper_engine_list'); }
    }
    render();
    changed();
  }

  function renderStatus() {
    const node = $('wallpaper-source-status');
    if (!node) return;
    let message = statusKey ? text(statusKey) : '';
    if (statusKey === 'wallpaperEngineShowing') message = message.replace('{title}', statusTitle);
    else if (statusTitle && ['wallpaperNotePreview', 'wallpaperNoteUnsupported'].includes(statusKey)) message = `${statusTitle}: ${message}`;
    node.textContent = message;
  }

  function renderItems() {
    const list = $('wallpaper-engine-items');
    const note = $('wallpaper-engine-message');
    if (!list || !note) return;
    if (!engineItems) {
      note.textContent = text('wallpaperEngineLoading');
      list.replaceChildren();
      return;
    }
    const query = ($('wallpaper-engine-search')?.value ?? '').trim().toLowerCase();
    const items = engineItems.items.filter(item => !query || item.title.toLowerCase().includes(query));
    note.textContent = !engineItems.installed ? text('wallpaperEngineMissing') : items.length ? '' : text('wallpaperEngineEmpty');
    const chosen = engineId();
    list.replaceChildren(...items.map(item => {
      const button = document.createElement('button');
      button.type = 'button';
      button.className = 'wallpaper-engine-item';
      button.dataset.id = item.id;
      button.dataset.kind = item.kind;
      button.disabled = !item.supported;
      button.setAttribute('aria-pressed', String(item.id === chosen));
      button.title = item.title;
      const frame = document.createElement('span');
      frame.className = 'wallpaper-engine-thumb';
      if (item.preview) {
        const image = document.createElement('img');
        image.alt = '';
        image.loading = 'lazy';
        image.decoding = 'async';
        image.src = item.preview;
        frame.append(image);
      }
      const badge = item.previewOnly ? 'wallpaperEnginePreviewBadge' : item.supported ? '' : 'wallpaperEngineUnsupported';
      if (badge) {
        const tag = document.createElement('span');
        tag.className = 'wallpaper-engine-badge';
        tag.textContent = text(badge);
        frame.append(tag);
      }
      const title = document.createElement('span');
      title.className = 'wallpaper-engine-title';
      title.textContent = item.title;
      button.append(frame, title);
      return button;
    }));
  }

  const panelOpen = () => $('settings-panel')?.open !== false;

  function dropItems() {
    dropTimer = null;
    if (mode() === 'engine' && panelOpen()) return;
    $('wallpaper-engine-items')?.replaceChildren();
  }

  function render() {
    const current = mode();
    for (const input of document.querySelectorAll?.('input[name="wallpaper-source"]') ?? []) input.checked = input.value === current;
    const fileActions = $('wallpaper-file-actions');
    if (fileActions) fileActions.hidden = current !== 'file';
    const picker = $('wallpaper-engine-picker');
    // In the column beside the panel the picker stays drawn, so the column can slide away with it after
    // another source is chosen; the stylesheet shows that column only while Wallpaper Engine is chosen.
    if (picker) picker.hidden = current !== 'engine' && !picker.closest?.('#wallpaper-engine-side');
    const search = $('wallpaper-engine-search');
    if (search) search.placeholder = text('wallpaperEngineSearch');
    renderStatus();
    if (dropTimer !== null) clearTimeout(dropTimer);
    dropTimer = null;
    if (current === 'engine' && panelOpen()) renderItems();
    else if ($('wallpaper-engine-items')?.children?.length) dropTimer = setTimeout(dropItems, DROP_ITEMS_AFTER_MS);
  }

  function choose(value) {
    if (value === source) return;
    source = value;
    write(value);
    apply();
  }

  window.addEventListener('spark-new-tab-widgets', event => {
    const detail = event.detail ?? {};
    if (detail.operation === 'system_wallpaper_follow' && mode() === 'system' && detail.system_wallpaper) show(detail.system_wallpaper);
    else if (detail.operation === 'wallpaper_engine_select' && detail.wallpaper_engine_id === engineId() && detail.system_wallpaper) show(detail.system_wallpaper);
    else if (detail.operation === 'wallpaper_engine_list' && detail.wallpaper_engine) {
      listing = false;
      engineItems = detail.wallpaper_engine;
      render();
    } else if (detail.action_error && ['system_wallpaper_follow', 'wallpaper_engine_select', 'wallpaper_engine_list'].includes(detail.operation)) {
      listing = false;
      if (detail.operation === 'wallpaper_engine_list') engineItems = { installed: false, items: [] };
      else { statusKey = 'wallpaperSystemError'; statusTitle = ''; }
      render();
    }
  });
  // The desktop changed while this page follows it.
  window.addEventListener('spark-system-wallpaper', event => { if (mode() === 'system') show(event.detail); });
  // Another tab chose another source.
  window.addEventListener('storage', event => {
    if (event.key !== SOURCE_KEY) return;
    const next = event.newValue || 'file';
    if (next === source) return;
    source = next;
    apply();
  });
  // A page brought back from the back-forward cache lost its subscription when it was left.
  let restored = false;
  window.addEventListener('pageshow', event => { if (event.persisted) restored = true; });
  window.addEventListener('spark-new-tab', event => {
    const first = !Object.keys(labels).length;
    labels = event.detail?.labels || {};
    if (first || restored) {
      restored = false;
      following = false;
      apply();
    } else render();
  });

  function init() {
    source = read();
    for (const input of document.querySelectorAll?.('input[name="wallpaper-source"]') ?? []) {
      input.addEventListener('change', () => { if (input.checked) choose(input.value === 'engine' ? (engineId() ? source : 'engine') : input.value); });
    }
    $('wallpaper-engine-search')?.addEventListener('input', renderItems);
    $('wallpaper-engine-items')?.addEventListener('click', event => {
      const button = event.target?.closest?.('.wallpaper-engine-item');
      if (!button || button.disabled) return;
      try { localStorage.setItem('spark_wallpaper_enabled', 'true'); } catch (error) { logFailure('Wallpaper source: enable', error); }
      choose(`we:${button.dataset.id}`);
    });
    // Opening the panel draws the grid again; closing it lets render() empty it.
    const panel = $('settings-panel');
    if (panel && typeof MutationObserver === 'function') {
      new MutationObserver(render).observe(panel, { attributes: true, attributeFilter: ['open'] });
    }
    render();
  }
  if (typeof document !== 'undefined') {
    document.addEventListener?.('visibilitychange', () => {
      if (document.visibilityState === 'visible' && mode() !== 'file' && !received) {
        following = false;
        apply();
      }
    });
    if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init);
    else init();
  }
})();
