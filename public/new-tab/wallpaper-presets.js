// Plano de fundo > Presets: the panel that saves the Wallpaper page under a name, lists the saved presets
// (apply, rename, export, delete) and imports a `.sparkwallpaper` file. The work is in wallpaper-presets-store.js.
(() => {
  const $ = id => document.getElementById(id);
  const panel = $('config-presets-panel');
  const presets = () => window.__sparkWallpaperPresets;
  if (!panel || !presets()) return;
  const form = $('config-preset-form'), nameInput = $('config-preset-name'), saveButton = $('config-preset-save');
  const listNode = $('config-preset-list'), statusNode = $('config-preset-status'), fileInput = $('config-preset-file');
  const PART_LABELS = { background: 'configPartBackground', custom: 'configPartCustom', schedule: 'configPartSchedule', equalizer: 'configPartEqualizer', music: 'configPartMusic' };
  const AUDIO_PARTS = new Set(['equalizer', 'music']);
  const log = (context, error) => window.__sparkLogIgnored?.(new Error(`Wallpaper presets panel, ${context}: ${error?.message ?? error}`, { cause: error }));
  let labels = {}, language = 'en';
  let busy = false;
  // A name waiting for "Replace", the row being renamed, the row whose export box is open, the row asking to confirm a delete.
  let replacing = '', renaming = '', exporting = '', confirming = '';
  let confirmTimer = 0;
  let status = { key: '', params: {}, applyId: '' };
  const text = (key, params = {}) => Object.entries(params).reduce((value, [name, part]) => value.replaceAll(`{${name}}`, part), labels[`newtab.widgets.${key}`] ?? key);
  const isPrivate = () => document.documentElement.dataset.private === 'true';
  const size = bytes => `${Math.max(0.1, Math.round(bytes / 104857.6) / 10).toLocaleString(language)} MB`;

  function el(tag, props = {}, children = []) {
    const node = document.createElement(tag);
    for (const [key, value] of Object.entries(props)) {
      if (key === 'dataset') Object.assign(node.dataset, value);
      else if (key.startsWith('aria-')) node.setAttribute(key, value);
      else node[key] = value;
    }
    for (const child of children) if (child) node.appendChild(child);
    return node;
  }

  function say(key, params = {}, applyId = '') {
    status = { key, params, applyId };
    renderStatus();
  }
  function renderStatus() {
    statusNode.replaceChildren();
    if (!status.key) return;
    statusNode.appendChild(el('span', { textContent: text(status.key, status.params) }));
    if (status.applyId) {
      statusNode.appendChild(el('button', { type: 'button', className: 'config-preset-apply-now', textContent: text('configPresetApplyNow'), disabled: busy, onclick: () => apply(status.applyId) }));
    }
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
      try { await presets().remove(id); say('configPresetDeleted', { name }); }
      catch (error) { log('deleting', error); sayError(error); }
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

  // The box under a row that chooses what goes into the exported file.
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

  function row(preset) {
    const item = el('li', { className: 'config-preset', dataset: { id: preset.id } });
    if (renaming === preset.id) {
      const input = el('input', { type: 'text', className: 'config-preset-rename', value: preset.name, maxLength: 40, autocomplete: 'off', spellcheck: false, 'aria-label': text('configPresetRenameLabel', { name: preset.name }) });
      input.addEventListener('keydown', event => {
        if (event.key === 'Enter') { event.preventDefault(); rename(preset.id, input.value); }
        else if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); renaming = ''; render(); }
      });
      item.appendChild(el('div', { className: 'config-preset-line' }, [
        input,
        el('div', { className: 'config-preset-buttons' }, [
          el('button', { type: 'button', textContent: text('configPresetRenameDone'), onclick: () => rename(preset.id, input.value) }),
          el('button', { type: 'button', textContent: text('configPresetCancel'), onclick: () => { renaming = ''; render(); } }),
        ]),
      ]));
      setTimeout(() => { input.focus(); input.select?.(); });
      return item;
    }
    const date = preset.created ? new Date(preset.created).toLocaleDateString(language, { day: 'numeric', month: 'short', year: 'numeric' }) : '';
    const summary = partsOf(preset).map(part => text(PART_LABELS[part])).join(' · ');
    item.appendChild(el('div', { className: 'config-preset-line' }, [
      el('div', { className: 'config-preset-info' }, [
        el('strong', { textContent: preset.name }),
        el('span', { textContent: [date, summary].filter(Boolean).join(' — ') }),
      ]),
      el('div', { className: 'config-preset-buttons' }, [
        el('button', { type: 'button', className: 'config-preset-apply', textContent: text('configPresetApply'), disabled: busy, onclick: () => apply(preset.id) }),
        el('button', { type: 'button', textContent: text('configPresetRename'), disabled: busy, onclick: () => { renaming = preset.id; exporting = ''; render(); } }),
        el('button', { type: 'button', textContent: text('configPresetExport'), disabled: busy, 'aria-expanded': String(exporting === preset.id), onclick: () => { exporting = exporting === preset.id ? '' : preset.id; render(); } }),
        el('button', { type: 'button', className: confirming === preset.id ? 'config-preset-delete config-preset-confirm' : 'config-preset-delete', textContent: text(confirming === preset.id ? 'configPresetDeleteConfirm' : 'configPresetDelete'), disabled: busy, onclick: () => remove(preset.id) }),
      ]),
    ]));
    if (exporting === preset.id) item.appendChild(exportBox(preset));
    return item;
  }

  function render() {
    let items = [];
    try { items = presets().list(); } catch (error) { log('reading the list', error); }
    saveButton.textContent = text(replacing ? 'configPresetReplace' : 'configPresetSave');
    saveButton.disabled = busy;
    $('config-preset-import').disabled = busy;
    if (exporting && !items.some(item => item.id === exporting)) exporting = '';
    listNode.replaceChildren(...(items.length ? items.map(row) : [el('li', { className: 'config-preset-empty', textContent: text('configPresetEmpty') })]));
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
  // Another new tab saved, renamed or deleted a preset.
  window.addEventListener('storage', event => { if (event.key === presets().KEY || event.key === null) render(); });
  window.addEventListener('spark-new-tab', event => {
    labels = event.detail?.labels ?? labels;
    language = event.detail?.preferences?.language ?? language;
    render();
  });
  new MutationObserver(render).observe(document.documentElement, { attributes: true, attributeFilter: ['data-private'] });
  render();
})();
