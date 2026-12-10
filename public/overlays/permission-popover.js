(() => {
  const panel = document.getElementById('permission-popover');
  const $ = id => document.getElementById(id);
  // Outline icons (24 × 24) for each kind of request; the lock stands for the site's settings.
  const ICONS = {
    camera: '<path d="m16 13 5.2 3.5a.5.5 0 0 0 .8-.4V7.9a.5.5 0 0 0-.8-.4L16 10.5"/><rect x="2" y="6" width="14" height="12" rx="2"/>',
    microphone: '<path d="M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z"/><path d="M19 10v2a7 7 0 0 1-14 0v-2"/><path d="M12 19v3"/>',
    location: '<path d="M20 10c0 5-5.5 10.2-7.4 11.8a1 1 0 0 1-1.2 0C9.5 20.2 4 15 4 10a8 8 0 0 1 16 0"/><circle cx="12" cy="10" r="3"/>',
    notifications: '<path d="M10.3 21a2 2 0 0 0 3.4 0"/><path d="M3.3 15.3A1 1 0 0 0 4 17h16a1 1 0 0 0 .7-1.7C19.4 14 18 12.5 18 8A6 6 0 0 0 6 8c0 4.5-1.4 6-2.7 7.3"/>',
    settings: '<rect x="3" y="11" width="18" height="11" rx="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>',
  };
  let state = null, sequence = 0, closing = false, pending = false;
  function position() {
    if (!state) return;
    const a = state.anchor, width = panel.offsetWidth, height = panel.offsetHeight;
    const left = Math.max(8, Math.min(a.left, innerWidth - width - 8));
    const below = a.top + a.height + 10;
    const top = Math.max(8, Math.min(below, innerHeight - height - 8));
    panel.style.left = `${left}px`;
    panel.style.top = `${top}px`;
    // The caret points at the site button while the panel sits right under it. It lives outside the
    // panel, whose scrolling would clip it, and its outer half is covered by the panel's border.
    const caret = $('caret');
    caret.hidden = panel.hidden || top < below;
    caret.style.left = `${left + Math.max(12, Math.min(a.left + a.width / 2 - left - 6, width - 24))}px`;
    caret.style.top = `${top - 6}px`;
  }
  function send(action, value = {}, reason = '') {
    if (!state || closing || (pending && action !== 'dismiss')) return;
    const url = new URL('spark-internal://permission-popover/action');
    url.searchParams.set('token', state.token);
    url.searchParams.set('sequence', String(++sequence));
    url.searchParams.set('payload', JSON.stringify({ action, ...value, reason }));
    if (action === 'dismiss' || action === 'respond') closing = action === 'dismiss';
    else { pending = true; panel.querySelectorAll('button,select,input').forEach(control => control.disabled = true); }
    location.href = url.toString();
  }
  function setText(id, value) { $(id).textContent = value || ''; }
  function setIcon(kind) { $('kind-icon').innerHTML = ICONS[kind] ? `<svg viewBox="0 0 24 24">${ICONS[kind]}</svg>` : ''; }
  function renderSettings(payload) {
    const labels = payload.labels, settings = payload.settings || {};
    setText('note', labels.note); setText('refresh', labels.refresh); setText('reload', labels.reload);
    setText('confirm-reload', labels.confirmReload); setText('cancel-reload', labels.cancel);
    $('note').hidden = !labels.note;
    const rows = $('permission-rows'); rows.replaceChildren();
    for (const kind of ['camera', 'microphone', 'location', 'notifications']) {
      const row = document.createElement('label'); row.className = 'permission-row';
      const name = document.createElement('span'); name.textContent = labels.kinds[kind];
      name.style.textTransform = 'capitalize';
      const select = document.createElement('select'); select.setAttribute('aria-label', labels.kinds[kind]);
      for (const state of ['ask', 'allow', 'block']) {
        const option = document.createElement('option'); option.value = state; option.textContent = labels.states[state]; select.append(option);
      }
      select.value = settings[kind] || 'ask'; select.disabled = !!payload.busy;
      select.addEventListener('change', () => send('set-permission', { origin: payload.origin, kind, value: select.value }));
      row.append(name, select); rows.append(row);
    }
    $('refresh').disabled = !!payload.busy; $('reload').disabled = !!payload.busy;
    $('reload').hidden = !!payload.confirmingReload;
    $('reload-warning').hidden = !payload.confirmingReload; setText('reload-warning', labels.reloadWarning);
    $('reload-actions').hidden = !payload.confirmingReload;
  }
  function renderRequest(payload, opening) {
    const request = payload.request, labels = payload.labels;
    const site = request.displayOrigin || request.origin;
    const asks = labels.asks?.[request.kind] || `${labels.wantsToUse} ${labels.kinds[request.kind]}`;
    setText('description', `${site} ${labels.wantsToUse} ${labels.kinds[request.kind]}.`);
    setText('details-label', labels.moreDetails); setText('remember-label', labels.rememberBlock);
    setText('block', labels.block); setText('allow-once', labels.allowOnce); setText('allow-always', labels.allowAlways);
    setText('queued', labels.queued); $('queued').hidden = !labels.queued;
    const details = $('details-content'); details.replaceChildren();
    for (const detail of request.details || []) { const p = document.createElement('p'); p.textContent = detail; details.append(p); }
    const pendingLabel = document.createElement('p'); pendingLabel.textContent = `${labels.expiry} ${labels.pending}`; details.append(pendingLabel);
    if (opening) { $('remember').checked = false; $('details').open = false; }
    ['block','allow-once','allow-always','remember','close'].forEach(id => $(id).disabled = !!payload.busy);
    setText('eyebrow', labels.requestTitle); setText('title', site); setText('origin', asks);
    panel.setAttribute('aria-describedby', 'origin');
  }
  window.__sparkSetPermissionPopover = payload => {
    if (!payload.visible) { state = null; panel.hidden = true; $('caret').hidden = true; closing = pending = false; return; }
    if (state && state.token !== payload.token && closing) return;
    const opening = state?.token !== payload.token;
    state = payload; if (opening) { sequence = 0; closing = false; }
    pending = false; panel.querySelectorAll('button,select,input').forEach(control => control.disabled = false);
    panel.dataset.mode = payload.mode;
    document.documentElement.lang = payload.locale; document.title = payload.labels.title;
    panel.style.setProperty('--surface', payload.theme.surface); panel.style.setProperty('--border', payload.theme.border);
    panel.style.setProperty('--surface-border', payload.theme.surfaceBorder ?? '');
    panel.style.setProperty('--surface-filter', payload.theme.surfaceFilter ?? '');
    panel.style.setProperty('--surface-shadow', payload.theme.surfaceShadow ?? '');
    panel.style.setProperty('--text', payload.theme.text); panel.style.setProperty('--muted', payload.theme.muted);
    panel.style.setProperty('--accent', payload.theme.accent); panel.style.setProperty('--accent-text', payload.theme.accentText);
    panel.style.setProperty('--control', payload.theme.control);
    setIcon(payload.mode === 'settings' ? 'settings' : payload.request.kind);
    setText('error', payload.error); $('error').hidden = !payload.error;
    $('description').hidden = true; $('settings').hidden = payload.mode !== 'settings'; $('request').hidden = payload.mode !== 'request';
    $('close').hidden = false; $('close').setAttribute('aria-label', payload.labels.close); $('close').title = payload.labels.close;
    if (payload.mode === 'settings') {
      setText('eyebrow', ''); setText('title', payload.labels.currentSite); setText('origin', payload.origin);
      panel.removeAttribute('aria-describedby');
      renderSettings(payload);
    } else renderRequest(payload, opening);
    panel.hidden = false; position();
    if (opening) {
      for (const node of [panel, $('caret')]) { node.classList.remove('enter'); void node.offsetWidth; node.classList.add('enter'); }
      // Focus lands on the safe choice without drawing a keyboard ring on a mouse-opened panel.
      (payload.mode === 'settings' ? $('close') : $('block')).focus({ preventScroll: true, focusVisible: false });
    }
  };
  // Closing without choosing leaves a request waiting (the site button shows it again); only
  // "Block" blocks it.
  $('close').addEventListener('click', () => send('dismiss', {}, 'trigger'));
  $('refresh').addEventListener('click', () => send('refresh'));
  $('reload').addEventListener('click', () => send('reload'));
  $('confirm-reload').addEventListener('click', () => send('confirm-reload'));
  $('cancel-reload').addEventListener('click', () => send('cancel-reload'));
  $('block').addEventListener('click', () => send('respond', { decision: $('remember').checked ? 'block_always' : 'block' }));
  $('allow-once').addEventListener('click', () => send('respond', { decision: 'allow_once' }));
  $('allow-always').addEventListener('click', () => send('respond', { decision: 'allow_always' }));
  $('details').addEventListener('toggle', position);
  document.addEventListener('pointerdown', event => {
    if (!state || panel.contains(event.target)) return;
    const a = state.anchor, trigger = event.clientX >= a.left && event.clientX <= a.left + a.width && event.clientY >= a.top && event.clientY <= a.top + a.height;
    send('dismiss', {}, trigger ? 'trigger' : 'outside');
  }, true);
  window.addEventListener('keydown', event => {
    if (!state) return;
    if (event.key === 'Escape') { event.preventDefault(); event.stopImmediatePropagation(); send('dismiss', {}, 'escape'); }
    if (event.key === 'Tab' && state.mode === 'settings' && event.shiftKey && document.activeElement === $('close')) { event.preventDefault(); $('reload').focus(); }
  }, true);
  window.addEventListener('resize', position);
})();
