// Plano de fundo > Presets: the panel that saves the Wallpaper page under a name, shows the saved presets as cards
// with a picture of their background, and opens one in a floating window (apply, rename, export, delete). It also
// imports a `.sparkwallpaper` file. The work is in wallpaper-presets-store.js.
(() => {
  const $ = id => document.getElementById(id);
  const panel = $('config-presets-panel');
  const presets = () => window.__sparkWallpaperPresets;
  if (!panel || !presets()) return;
  const form = $('config-preset-form'), nameInput = $('config-preset-name'), saveButton = $('config-preset-save');
  const listNode = $('config-preset-list'), statusNode = $('config-preset-status'), fileInput = $('config-preset-file');
  const dialog = $('config-preset-dialog');
  const PART_LABELS = { background: 'configPartBackground', custom: 'configPartCustom', schedule: 'configPartSchedule', equalizer: 'configPartEqualizer', music: 'configPartMusic' };
  const AUDIO_PARTS = new Set(['equalizer', 'music']);
  // Size of the drawn pictures: the cards (wide, cut to fit their width) and the floating window (16:10).
  const SIZES = { card: [360, 240], large: [480, 300] };
  const log = (context, error) => window.__sparkLogIgnored?.(new Error(`Wallpaper presets panel, ${context}: ${error?.message ?? error}`, { cause: error }));
  let labels = {}, language = 'en';
  let busy = false;
  // A name waiting for "Replace", the preset being renamed, the preset whose export choices are open, the preset
  // asking to confirm a delete, the preset open in the floating window.
  let replacing = '', renaming = '', exporting = '', confirming = '', openId = '';
  let confirmTimer = 0, closeTimer = 0;
  let opener = null;
  let status = { key: '', params: {}, applyId: '' };
  const text = (key, params = {}) => Object.entries(params).reduce((value, [name, part]) => value.replaceAll(`{${name}}`, part), labels[`newtab.widgets.${key}`] ?? key);
  const isPrivate = () => document.documentElement.dataset.private === 'true';
  const size = bytes => `${Math.max(0.1, Math.round(bytes / 104857.6) / 10).toLocaleString(language)} MB`;
  const reducedMotion = () => typeof window.matchMedia === 'function' && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  // Files are only read while the panel is on screen.
  const visible = () => !panel.hidden && $('settings-panel')?.open !== false;

  function el(tag, props = {}, children = []) {
    const node = document.createElement(tag);
    for (const [key, value] of Object.entries(props)) {
      if (key === 'dataset') Object.assign(node.dataset, value);
      else if (key === 'style') Object.assign(node.style, value);
      else if (key.startsWith('aria-')) node.setAttribute(key, value);
      else node[key] = value;
    }
    for (const child of children) if (child) node.appendChild(child);
    return node;
  }

  // ---- Pictures of the presets.

  /** What a preset shows, in the order the page draws it: the custom background is drawn above the media. */
  function previewOf(preset) {
    const { background, custom } = preset.parts;
    if (custom?.active?.params) return { kind: 'custom', look: typeof custom.active.look === 'string' ? custom.active.look : 'nebula', params: custom.active.params };
    if (background?.enabled) {
      const dim = Math.min(90, Math.max(0, Number(background.dim) || 0));
      const file = preset.media.find(entry => entry.slot === 'current' && (entry.mediaType === 'image' || entry.mediaType === 'video'));
      if (background.source === 'file' && file) return { kind: 'file', mediaType: file.mediaType, dim, key: `${preset.id}:${file.size}:${file.mime}:${preset.created}` };
      if (background.source === 'system') return { kind: 'system', label: 'configPresetPreviewSystem' };
      if (background.source === 'engine' || String(background.source).startsWith('we:')) return { kind: 'engine', label: 'configPresetPreviewEngine' };
    }
    return { kind: 'none', label: 'configPresetPreviewNone' };
  }

  // Pictures of custom backgrounds already drawn, by size, look and settings.
  const drawn = new Map();
  function drawCustom(canvas, preview, sizeName) {
    const nebula = window.__sparkNebula;
    if (!nebula) return;
    const key = `${sizeName}|${preview.look}|${JSON.stringify(preview.params)}`;
    try {
      canvas.style.background = nebula.gradientCss(preview.params);
      const cached = drawn.get(key);
      if (cached) { canvas.getContext?.('2d')?.drawImage(cached, 0, 0); return; }
      if (typeof nebula.preview !== 'function' || !nebula.preview(canvas, preview.params, preview.look, error => log('drawing a custom background', error))) return;
      const copy = el('canvas', { width: canvas.width, height: canvas.height });
      copy.getContext?.('2d')?.drawImage(canvas, 0, 0);
      drawn.set(key, copy);
    } catch (error) { log(`drawing the custom background ${preview.look}`, error); }
  }

  // The files of the presets, read once: preset id -> { key, url, promise }.
  const files = new Map();
  function release(id) {
    const file = files.get(id);
    if (!file) return;
    files.delete(id);
    if (file.url) URL.revokeObjectURL(file.url);
  }
  function fileOf(id, preview) {
    const known = files.get(id);
    if (known?.key === preview.key) return known.promise;
    release(id);
    const file = { key: preview.key, url: null, promise: null };
    file.promise = (async () => {
      const media = await window.__sparkWallpaperMedia.load(`preset:${id}:current`);
      if (!media?.blob || files.get(id) !== file) return null;
      file.url = URL.createObjectURL(media.blob);
      return { url: file.url, mediaType: media.mediaType === 'video' ? 'video' : 'image' };
    })().catch(error => { log(`reading the background of preset ${id}`, error); return null; });
    files.set(id, file);
    return file.promise;
  }

  // The copies of the page (its clock, search bar and widgets) shown over each picture, by preset and size. They
  // are made again from a new copy each time the panel shows, and dropped when it is left.
  const pages = new Map();
  let shown = false;
  function pageOver(box, preset, sizeName) {
    const snapshot = window.__sparkPageSnapshot;
    if (!snapshot || !visible()) return;
    const key = `${preset.id}|${sizeName}`;
    let host = pages.get(key);
    if (!host) {
      host = snapshot.mount(el('div', { className: 'config-preset-page' }));
      if (!host) return;
      pages.set(key, host);
    }
    box.appendChild(host);
  }

  /** The picture of a preset: a drawn custom background, its image or video, or a tile saying what it shows, with
   *  the page's own content over it. */
  function art(preset, sizeName) {
    const box = background(preset, sizeName);
    pageOver(box, preset, sizeName);
    return box;
  }
  function background(preset, sizeName) {
    const preview = previewOf(preset);
    const box = el('div', { className: `config-preset-art config-preset-art-${preview.kind}`, 'aria-hidden': 'true' });
    if (preview.kind === 'custom') {
      if (!visible()) return box;
      const [width, height] = SIZES[sizeName];
      const canvas = el('canvas', { width, height });
      box.appendChild(canvas);
      drawCustom(canvas, preview, sizeName);
      return box;
    }
    if (preview.kind === 'file') {
      box.style.setProperty('--preset-dim', String(preview.dim / 100));
      if (!visible()) return box;
      fileOf(preset.id, preview).then(found => {
        if (!found) return;
        // The time after the start makes the video show its first picture instead of a blank frame.
        const media = found.mediaType === 'video'
          ? el('video', { muted: true, preload: 'metadata', playsInline: true, src: `${found.url}#t=0.1` })
          : el('img', { alt: '', decoding: 'async', src: found.url });
        box.prepend(media);
      }).catch(error => log(`showing the background of preset ${preset.id}`, error));
      return box;
    }
    box.appendChild(el('span', { className: 'config-preset-art-label', textContent: text(preview.label) }));
    return box;
  }

  // ---- Messages and actions.

  function say(key, params = {}, applyId = '') {
    status = { key, params, applyId };
    renderStatus();
  }
  function fillStatus(node) {
    if (!node) return;
    node.replaceChildren();
    if (!status.key) return;
    node.appendChild(el('span', { textContent: text(status.key, status.params) }));
    if (status.applyId) {
      node.appendChild(el('button', { type: 'button', className: 'config-preset-apply-now', textContent: text('configPresetApplyNow'), disabled: busy, onclick: () => apply(status.applyId) }));
    }
  }
  function renderStatus() {
    fillStatus(statusNode);
    fillStatus(dialog?.querySelector('.config-preset-dialog-status'));
  }
  const sayError = error => say(error?.code && labels[`newtab.widgets.${error.code}`] ? error.code : 'configPresetError');

  // Runs one action at a time; the buttons are off meanwhile.
  async function run(task) {
    if (busy) return;
    busy = true;
    render();
    try { await task(); }
    finally { busy = false; render(); }
  }

  function partsOf(preset) {
    return Object.keys(preset.parts).filter(part => !(isPrivate() && AUDIO_PARTS.has(part)));
  }

  function save() {
    const name = nameInput.value;
    const replace = Boolean(replacing) && replacing === window.__sparkWallpaperPresetFile.cleanName(name).toLocaleLowerCase();
    return run(async () => {
      say('configPresetSaving');
      try {
        const { preset, failed } = await presets().save(name, { replace });
        replacing = '';
        nameInput.value = '';
        // A preset saved again under the same name has a new picture.
        release(preset.id);
        say(failed ? 'configPresetSavedPartly' : 'configPresetSaved', { name: preset.name });
      } catch (error) {
        if (error?.code === 'configPresetExists') {
          replacing = window.__sparkWallpaperPresetFile.cleanName(name).toLocaleLowerCase();
          say('configPresetExists', { name: window.__sparkWallpaperPresetFile.cleanName(name) });
          return;
        }
        if (!error?.code) log('saving', error);
        sayError(error);
      }
    });
  }

  function apply(id) {
    return run(async () => {
      const preset = presets().list().find(item => item.id === id);
      say('configPresetApplying', { name: preset?.name ?? '' });
      try {
        const result = await presets().apply(id);
        say(result.failed ? 'configPresetAppliedPartly' : 'configPresetApplied', { name: result.preset.name });
      } catch (error) {
        if (!error?.code) log('applying', error);
        sayError(error);
      }
    });
  }

  function remove(id) {
    if (confirming !== id) {
      confirming = id;
      clearTimeout(confirmTimer);
      // The question goes away by itself, so a stray click later does not delete.
      confirmTimer = setTimeout(() => { confirming = ''; render(); }, 5000);
      render();
      return;
    }
    confirming = '';
    clearTimeout(confirmTimer);
    return run(async () => {
      const name = presets().list().find(item => item.id === id)?.name ?? '';
      try {
        await presets().remove(id);
        release(id);
        if (openId === id) closeDialog();
        say('configPresetDeleted', { name });
      } catch (error) { log('deleting', error); sayError(error); }
    });
  }

  function rename(id, value) {
    try {
      presets().rename(id, value);
      renaming = '';
      say('');
    } catch (error) {
      if (error?.code === 'configPresetExists') say('configPresetNameTaken', { name: window.__sparkWallpaperPresetFile.cleanName(value) });
      else { if (!error?.code) log('renaming', error); sayError(error); }
    }
    render();
  }

  function download(blob, fileName) {
    const url = URL.createObjectURL(blob);
    const link = el('a', { href: url, download: fileName, hidden: true });
    document.body.appendChild(link);
    link.click();
    link.remove();
    // Spark has read the address by then; a large file may take a while, so it is kept for a minute.
    setTimeout(() => URL.revokeObjectURL(url), 60_000);
  }

  function exportPreset(id, box) {
    const parts = [...box.querySelectorAll('input[name="config-preset-part"]:checked')].map(input => input.value);
    const withMedia = Boolean(box.querySelector('.config-preset-media input')?.checked);
    if (!parts.length) { say('configPresetNoParts'); return; }
    return run(async () => {
      say('configPresetExporting');
      try {
        const { blob, fileName } = await presets().exportFile(id, parts, withMedia);
        download(blob, fileName);
        exporting = '';
        say('configPresetExported', { file: fileName });
      } catch (error) {
        if (!error?.code) log('exporting', error);
        sayError(error);
      }
    });
  }

  async function importPreset(file) {
    if (!file) return;
    await run(async () => {
      say('configPresetImporting');
      try {
        const { preset, failed } = await presets().importFile(file);
        say(failed ? 'configPresetImportedPartly' : 'configPresetImported', { name: preset.name }, preset.id);
      } catch (error) {
        // A file that is not a preset is the user's mistake, but the log still says what was wrong with it.
        log(`importing ${String(file.name ?? '').slice(0, 120)}`, error);
        sayError(error);
      }
    });
  }

  // The choices of what goes into the exported file.
  function exportBox(preset) {
    const box = el('div', { className: 'config-preset-export' });
    box.appendChild(el('p', { className: 'config-preset-export-title', textContent: text('configPresetExportTitle') }));
    const update = () => {
      const chosen = [...box.querySelectorAll('input[name="config-preset-part"]:checked')].map(input => input.value);
      const bytes = presets().mediaOf(preset.id, chosen).reduce((sum, entry) => sum + entry.size, 0);
      const mediaInput = box.querySelector('.config-preset-media input'), caption = box.querySelector('.config-preset-media span');
      mediaInput.disabled = busy || !bytes;
      caption.textContent = bytes ? text('configPresetMedia', { size: size(bytes) }) : text('configPresetNoMedia');
      box.querySelector('.config-preset-export-start').disabled = busy || !chosen.length;
    };
    for (const part of partsOf(preset)) {
      box.appendChild(el('label', { className: 'config-preset-check' }, [
        el('input', { type: 'checkbox', name: 'config-preset-part', value: part, checked: true, disabled: busy, onchange: update }),
        el('span', { textContent: text(PART_LABELS[part]) }),
      ]));
    }
    box.appendChild(el('label', { className: 'config-preset-check config-preset-media' }, [el('input', { type: 'checkbox', checked: true, onchange: update }), el('span')]));
    box.appendChild(el('div', { className: 'config-preset-buttons' }, [
      el('button', { type: 'button', className: 'config-preset-export-start', textContent: text('configPresetExportStart'), onclick: () => exportPreset(preset.id, box) }),
      el('button', { type: 'button', textContent: text('configPresetCancel'), disabled: busy, onclick: () => { exporting = ''; render(); } }),
    ]));
    update();
    return box;
  }

  // ---- The floating window.

  function openDialog(id, card) {
    if (!dialog) return;
    clearTimeout(closeTimer);
    dialog.classList.remove('is-closing', 'is-opening');
    openId = id;
    opener = card;
    renaming = exporting = '';
    if (confirming !== id) confirming = '';
    renderDialog(true);
    try {
      if (!dialog.open) dialog.showModal();
    } catch (error) { log(`opening preset ${id}`, error); openId = ''; return; }
    // The window grows out of the card that was clicked.
    const box = dialog.getBoundingClientRect(), from = card?.getBoundingClientRect?.();
    if (from) {
      dialog.style.setProperty('--preset-origin-x', `${Math.round(from.left + from.width / 2 - box.left)}px`);
      dialog.style.setProperty('--preset-origin-y', `${Math.round(from.top + from.height / 2 - box.top)}px`);
    }
    void dialog.offsetWidth;
    dialog.classList.add('is-opening');
    dialog.querySelector('.config-preset-apply')?.focus();
  }

  function finishClose() {
    clearTimeout(closeTimer);
    dialog.classList.remove('is-closing', 'is-opening');
    if (dialog.open) dialog.close();
  }
  function closeDialog(immediate = false) {
    if (!dialog || !openId) return;
    const card = opener;
    openId = renaming = exporting = '';
    opener = null;
    if (!dialog.open) return;
    if (immediate || reducedMotion()) finishClose();
    else {
      dialog.classList.remove('is-opening');
      dialog.classList.add('is-closing');
      clearTimeout(closeTimer);
      closeTimer = setTimeout(finishClose, 150);
    }
    // The card is drawn again on each change, so the one with the same preset gets the focus back.
    const id = card?.dataset?.id;
    const again = id && [...listNode.querySelectorAll('.config-preset-card')].find(node => node.dataset.id === id);
    (again || card)?.focus?.({ preventScroll: true });
  }

  let dialogArt = '';
  function renderDialog(fresh = false) {
    if (!dialog || !openId) return;
    const preset = presets().list().find(item => item.id === openId);
    // Another new tab deleted it.
    if (!preset) { closeDialog(true); return; }
    const artNode = dialog.querySelector('.config-preset-dialog-art'), body = dialog.querySelector('.config-preset-dialog-body');
    const artKey = `${preset.id}|${preset.created}|${JSON.stringify(previewOf(preset))}`;
    if (fresh || artKey !== dialogArt) {
      dialogArt = artKey;
      artNode.replaceChildren(art(preset, 'large'));
    }
    const date = preset.created ? new Date(preset.created).toLocaleDateString(language, { day: 'numeric', month: 'long', year: 'numeric' }) : '';
    const summary = partsOf(preset).map(part => text(PART_LABELS[part])).join(' · ');
    let title;
    if (renaming === preset.id) {
      const input = el('input', { type: 'text', className: 'config-preset-rename', value: preset.name, maxLength: 40, autocomplete: 'off', spellcheck: false, 'aria-label': text('configPresetRenameLabel', { name: preset.name }) });
      input.addEventListener('keydown', event => {
        if (event.key === 'Enter') { event.preventDefault(); rename(preset.id, input.value); }
        // Esc only leaves the name; the window stays open.
        else if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); renaming = ''; render(); }
      });
      title = el('div', { className: 'config-preset-rename-line' }, [
        input,
        el('button', { type: 'button', textContent: text('configPresetRenameDone'), onclick: () => rename(preset.id, input.value) }),
        el('button', { type: 'button', textContent: text('configPresetCancel'), onclick: () => { renaming = ''; render(); } }),
      ]);
      setTimeout(() => { input.focus(); input.select?.(); });
    } else {
      // The name is renamed in place: clicking it or the pen beside it turns it into a text box.
      const startRenaming = () => { if (busy) return; renaming = preset.id; exporting = ''; render(); };
      const name = el('span', { id: 'config-preset-dialog-title', className: 'config-preset-dialog-name', textContent: preset.name, title: text('configPresetRename') });
      name.addEventListener('click', startRenaming);
      const pen = el('button', { type: 'button', className: 'config-preset-rename-pen', title: text('configPresetRename'), 'aria-label': text('configPresetRenameLabel', { name: preset.name }), disabled: busy, onclick: startRenaming });
      pen.innerHTML = '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 20h9"/><path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z"/></svg>';
      title = el('h3', { className: 'config-preset-dialog-title' }, [name, pen]);
    }
    body.replaceChildren(
      el('div', { className: 'config-preset-dialog-head' }, [
        title,
        el('button', { type: 'button', className: 'config-preset-dialog-close', textContent: '✕', title: text('configPresetClose'), 'aria-label': text('configPresetClose'), onclick: () => closeDialog() }),
      ]),
      el('p', { className: 'config-preset-dialog-meta', textContent: [date, summary].filter(Boolean).join(' — ') }),
      el('p', { className: 'config-preset-dialog-status', role: 'status' }),
      el('div', { className: 'config-preset-buttons' }, [
        el('button', { type: 'button', className: 'config-preset-apply', textContent: text('configPresetApply'), disabled: busy, onclick: () => apply(preset.id) }),
        el('button', { type: 'button', textContent: text('configPresetExport'), disabled: busy, 'aria-expanded': String(exporting === preset.id), onclick: () => { exporting = exporting === preset.id ? '' : preset.id; render(); } }),
        el('button', { type: 'button', className: confirming === preset.id ? 'config-preset-delete config-preset-confirm' : 'config-preset-delete', textContent: text(confirming === preset.id ? 'configPresetDeleteConfirm' : 'configPresetDelete'), disabled: busy, onclick: () => remove(preset.id) }),
      ]),
      // `replaceChildren` would write a missing box as the text "null".
      ...(exporting === preset.id ? [exportBox(preset)] : []),
    );
    // While the name is being edited there is no title to point at.
    if (renaming === preset.id) { dialog.removeAttribute('aria-labelledby'); dialog.setAttribute('aria-label', preset.name); }
    else { dialog.setAttribute('aria-labelledby', 'config-preset-dialog-title'); dialog.removeAttribute('aria-label'); }
  }

  // ---- The list of cards.

  function card(preset) {
    const date = preset.created ? new Date(preset.created).toLocaleDateString(language, { day: 'numeric', month: 'short', year: 'numeric' }) : '';
    // The picture opens the preset's window; Apply, between the picture and the name, applies it right away. The
    // name opens the window too, for the mouse (the picture is the keyboard's way in).
    const open = el('button', { type: 'button', className: 'config-preset-card', dataset: { id: preset.id }, title: preset.name, 'aria-label': text('configPresetOpen', { name: preset.name }), 'aria-haspopup': 'dialog' }, [
      art(preset, 'card'),
    ]);
    open.addEventListener('click', () => openDialog(preset.id, open));
    const name = el('div', { className: 'config-preset-card-text' }, [
      el('strong', { textContent: preset.name }),
      date ? el('span', { textContent: date }) : null,
    ]);
    name.addEventListener('click', () => openDialog(preset.id, open));
    const applyButton = el('button', { type: 'button', className: 'config-preset-card-apply', textContent: text('configPresetApply'), title: `${text('configPresetApply')}: ${preset.name}`, disabled: busy, onclick: () => apply(preset.id) });
    return el('li', { className: 'config-preset', dataset: { id: preset.id } }, [open, el('div', { className: 'config-preset-card-actions' }, [applyButton]), name]);
  }

  function render() {
    let items = [];
    try { items = presets().list(); } catch (error) { log('reading the list', error); }
    saveButton.textContent = text(replacing ? 'configPresetReplace' : 'configPresetSave');
    saveButton.disabled = busy;
    $('config-preset-import').disabled = busy;
    if (exporting && !items.some(item => item.id === exporting)) exporting = '';
    // The files of presets that are gone, or of every preset while the panel is not on screen, are let go.
    const keep = visible() ? new Set(items.map(item => item.id)) : new Set();
    for (const id of [...files.keys()]) if (!keep.has(id)) release(id);
    // A new copy of the page each time the panel shows, so the pictures follow the widgets as they are now.
    if (visible() !== shown) {
      shown = visible();
      pages.clear();
      if (shown) window.__sparkPageSnapshot?.take();
    }
    for (const key of [...pages.keys()]) if (!keep.has(key.split('|')[0])) pages.delete(key);
    if (!visible() || drawn.size > 200) drawn.clear();
    listNode.replaceChildren(...(items.length ? items.map(card) : [el('li', { className: 'config-preset-empty', textContent: text('configPresetEmpty') })]));
    renderDialog();
    renderStatus();
  }

  form.addEventListener('submit', event => { event.preventDefault(); save(); });
  nameInput.addEventListener('input', () => {
    if (replacing && replacing !== window.__sparkWallpaperPresetFile.cleanName(nameInput.value).toLocaleLowerCase()) { replacing = ''; say(''); render(); }
  });
  $('config-preset-import').addEventListener('click', () => fileInput.click());
  fileInput.addEventListener('change', () => {
    const file = fileInput.files?.[0];
    fileInput.value = '';
    importPreset(file);
  });
  if (dialog) {
    // Esc and a click outside the window close it with its animation.
    dialog.addEventListener('cancel', event => { event.preventDefault(); closeDialog(); });
    dialog.addEventListener('click', event => {
      if (event.target !== dialog) return;
      const box = dialog.getBoundingClientRect();
      if (event.clientX < box.left || event.clientX > box.right || event.clientY < box.top || event.clientY > box.bottom) closeDialog();
    });
    // Closed some other way (the settings closed under it).
    dialog.addEventListener('close', () => { if (openId) { openId = renaming = exporting = ''; opener = null; } });
  }
  const settings = $('settings-panel');
  settings?.addEventListener('close', () => closeDialog(true));
  // Another new tab saved, renamed or deleted a preset.
  window.addEventListener('storage', event => { if (event.key === presets().KEY || event.key === null) render(); });
  window.addEventListener('spark-new-tab', event => {
    labels = event.detail?.labels ?? labels;
    language = event.detail?.preferences?.language ?? language;
    render();
  });
  new MutationObserver(render).observe(document.documentElement, { attributes: true, attributeFilter: ['data-private'] });
  // Shown or left: the pictures are read when it shows and let go when it does not.
  new MutationObserver(() => { if (panel.hidden) closeDialog(true); render(); }).observe(panel, { attributes: true, attributeFilter: ['hidden'] });
  if (settings) new MutationObserver(render).observe(settings, { attributes: true, attributeFilter: ['open'] });
  render();
})();
