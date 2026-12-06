// Customize new tab > Arrange screen: drag the items of the page anywhere. Each item keeps its place in the normal
// layout and is only shifted with `translate`, so moving one never makes the others jump. A position is kept per
// device as the item's horizontal center and top, both as fractions of the window: widgets grow downwards.
// While editing, a layer with one handle per item covers the page and the page itself is inert.
(() => {
  const KEY = 'spark_layout_positions';
  const NARROW = 720;
  const SNAP_DISTANCE = 16;
  const STEP = 10;
  // `name` is a translation key under `newtab.widgets.`; `brand` is shown as it is. `off` is the control in
  // Customize new tab that turns the item off: its X sets that control the way the user would, so each item is
  // turned off by its own code and saved where it always is. A select is set to `value`; a checkbox is unchecked.
  // The search has none: it cannot be removed.
  const ITEMS = [
    { id: 'search-form', name: 'arrangeItemSearch' },
    { id: 'shortcuts-block', name: 'shortcuts', off: { id: 'shortcuts-source', value: 'off' } },
    { id: 'clock-top-widget', name: 'clock', off: { id: 'clock-enabled' } },
    { id: 'clock-bottom-widget', name: 'clock', off: { id: 'clock-enabled' } },
    { id: 'clock-card-widget', name: 'clock', off: { id: 'clock-enabled' } },
    { id: 'weather-widget', name: 'weather', off: { id: 'weather-enabled' } },
    { id: 'spotify-widget', brand: 'Spotify', off: { id: 'spotify-enabled' } },
    { id: 'youtube-widget', brand: 'YouTube', off: { id: 'youtube-new-tab' } },
    { id: 'discord-widget', brand: 'Discord', off: { id: 'discord-new-tab' } },
    { id: 'timer-widget', name: 'timer', off: { id: 'timer-enabled' } },
    { id: 'sysusage-widget', name: 'sysusage', off: { id: 'sysusage-enabled' } },
    { id: 'gmail-widget', brand: 'Gmail', off: { id: 'gmail-enabled' } },
    { id: 'calendar-widget', name: 'calendar', off: { id: 'calendar-enabled' } },
  ];

  const $ = id => document.getElementById(id);
  const log = error => window.__sparkLogIgnored?.(error);
  const between = (value, low, high) => Math.min(Math.max(value, low), Math.max(low, high));

  // Keeps a box inside the window. A box bigger than the window starts at its edge.
  const clamp = (box, view) => ({
    ...box,
    left: between(box.left, 0, view.width - box.width),
    top: between(box.top, 0, view.height - box.height),
  });

  // Where Shift pulls a dragged box: to the center of the window, or in line with an edge or center of another item.
  function snap(box, others, view) {
    const axis = (start, size, screen, otherStart, otherSize) => {
      const anchors = [0, size / 2, size];
      const candidates = [{ line: screen / 2, anchor: size / 2 }];
      for (const other of others) {
        anchors.forEach((anchor, index) => {
          candidates.push({ line: other[otherStart] + [0, other[otherSize] / 2, other[otherSize]][index], anchor });
        });
      }
      let best = null;
      for (const { line, anchor } of candidates) {
        const distance = Math.abs(start + anchor - line);
        // The window center comes first, so it wins a tie.
        if (distance <= SNAP_DISTANCE && (!best || distance < best.distance)) best = { distance, line, start: line - anchor };
      }
      return best;
    };
    const x = axis(box.left, box.width, view.width, 'left', 'width');
    const y = axis(box.top, box.height, view.height, 'top', 'height');
    return { ...box, left: x?.start ?? box.left, top: y?.start ?? box.top, guideX: x?.line ?? null, guideY: y?.line ?? null };
  }

  function parse(raw) {
    const result = {};
    if (!raw) return result;
    try {
      const items = JSON.parse(raw)?.items;
      for (const { id } of ITEMS) {
        const at = items?.[id];
        if (at && [at.x, at.y].every(value => Number.isFinite(value) && value >= 0 && value <= 1)) result[id] = { x: at.x, y: at.y };
      }
    } catch (error) { log(error); }
    return result;
  }

  const load = () => {
    try { return parse(localStorage.getItem(KEY)); } catch (error) { log(error); return {}; }
  };
  const store = positions => {
    try {
      if (Object.keys(positions).length) localStorage.setItem(KEY, JSON.stringify({ version: 1, items: positions }));
      else localStorage.removeItem(KEY);
    } catch (error) { log(error); }
  };

  let saved = load();
  // The positions being edited; null outside the editing mode.
  let draft = null;
  let labels = {};
  let drag = null;
  let frame = 0;
  const offsets = new Map();
  const handles = new Map();
  // What the X buttons turned off while editing, oldest first, so Cancel can turn it back on.
  let removed = [];

  const view = () => ({ width: document.documentElement.clientWidth || window.innerWidth, height: window.innerHeight });
  const narrow = () => view().width <= NARROW;
  const visible = element => {
    const rect = element.getBoundingClientRect();
    return rect.width > 0 && rect.height > 0;
  };

  function shift(element, x, y) {
    offsets.set(element.id, { x, y });
    const moved = x !== 0 || y !== 0;
    element.style.translate = moved ? `${x}px ${y}px` : '';
    if (moved) element.dataset.moved = 'true';
    else delete element.dataset.moved;
  }

  // Puts every item where it was saved, from wherever the normal layout has it now.
  function apply() {
    const positions = draft ?? saved;
    const size = view();
    for (const { id } of ITEMS) {
      const element = $(id);
      if (!element) continue;
      try {
        const at = positions[id];
        if (!at || narrow() || !visible(element)) {
          shift(element, 0, 0);
          continue;
        }
        const rect = element.getBoundingClientRect();
        const offset = offsets.get(id) ?? { x: 0, y: 0 };
        const natural = { left: rect.left + window.scrollX - offset.x, top: rect.top + window.scrollY - offset.y };
        const target = clamp({ left: at.x * size.width - rect.width / 2, top: at.y * size.height, width: rect.width, height: rect.height }, size);
        shift(element, Math.round(target.left - natural.left), Math.round(target.top - natural.top));
      } catch (error) {
        log(error);
        shift(element, 0, 0);
      }
    }
    placeHandles();
    const restore = $('arrange-reset');
    if (restore) restore.disabled = !Object.keys(saved).length;
    const move = $('arrange-start');
    if (move) move.disabled = narrow();
  }

  function schedule() {
    if (frame) return;
    frame = window.requestAnimationFrame(() => { frame = 0; apply(); });
  }

  function placeHandles() {
    for (const [id, handle] of handles) {
      const rect = $(id).getBoundingClientRect();
      const hidden = !(rect.width > 0 && rect.height > 0);
      if (handle.hidden !== hidden) handle.hidden = hidden;
      Object.assign(handle.style, { left: `${rect.left}px`, top: `${rect.top}px`, width: `${rect.width}px`, height: `${rect.height}px` });
    }
  }

  function guides(x, y) {
    const vertical = $('arrange-guide-x');
    const horizontal = $('arrange-guide-y');
    if (vertical) { vertical.hidden = x === null; if (x !== null) vertical.style.left = `${x}px`; }
    if (horizontal) { horizontal.hidden = y === null; if (y !== null) horizontal.style.top = `${y}px`; }
  }

  // `box` is where the item should now be, in window coordinates.
  function moveTo(id, box, snapping) {
    const size = view();
    let next = clamp(box, size);
    if (snapping) {
      const others = [...handles.keys()].filter(other => other !== id && visible($(other))).map(other => $(other).getBoundingClientRect());
      const snapped = snap(next, others, size);
      next = clamp(snapped, size);
      guides(snapped.guideX, snapped.guideY);
    } else guides(null, null);
    draft[id] = {
      x: between((next.left + window.scrollX + next.width / 2) / size.width, 0, 1),
      y: between((next.top + window.scrollY) / size.height, 0, 1),
    };
    apply();
  }

  function dragTo(snapping) {
    if (!drag) return;
    moveTo(drag.id, { ...drag.box, left: drag.box.left + drag.x - drag.startX, top: drag.box.top + drag.y - drag.startY }, snapping);
  }

  function endDrag() {
    drag = null;
    guides(null, null);
    delete document.body.dataset.dragging;
  }

  function boxOf(id) {
    const { left, top, width, height } = $(id).getBoundingClientRect();
    return { left, top, width, height };
  }

  /** Sets a control and lets its own code react, as a change by the user would. */
  function set(control, value) {
    if (control.type === 'checkbox') control.checked = value;
    else control.value = value;
    control.dispatchEvent(new Event('change', { bubbles: true }));
  }

  /** Turns an item off with its X. False when there is no control to do it. */
  function remove(item) {
    const control = item.off && $(item.off.id);
    if (!control) return false;
    try {
      const checkbox = control.type === 'checkbox';
      const before = checkbox ? control.checked : control.value;
      const after = checkbox ? false : item.off.value;
      if (before === after) return false;
      removed.push({ control, before });
      set(control, after);
      schedule();
      return true;
    } catch (error) {
      log(new Error(`Arrange screen: removing ${item.id}: ${error?.message ?? error}`, { cause: error }));
      return false;
    }
  }

  /** Cancel: turns back on, newest first, what the X buttons turned off. */
  function bringBack() {
    for (const { control, before } of removed.reverse()) {
      try { set(control, before); } catch (error) { log(new Error(`Arrange screen: bringing back ${control.id}: ${error?.message ?? error}`, { cause: error })); }
    }
    removed = [];
  }

  function buildHandle(item) {
    const handle = document.createElement('div');
    handle.className = 'arrange-handle';
    handle.tabIndex = 0;
    handle.setAttribute('role', 'button');
    const name = item.brand ?? labels[`newtab.widgets.${item.name}`] ?? item.name;
    handle.setAttribute('aria-label', name);
    const tag = document.createElement('span');
    tag.textContent = name;
    handle.append(tag);
    if (item.off && $(item.off.id)) {
      const close = document.createElement('button');
      close.type = 'button';
      close.className = 'arrange-remove';
      const label = (labels['newtab.widgets.arrangeRemove'] ?? 'Remove {item}').replace('{item}', name);
      close.setAttribute('aria-label', label);
      close.title = label;
      close.innerHTML = '<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18"/></svg>';
      // The X must not start a drag of the item under it.
      close.addEventListener('pointerdown', event => event.stopPropagation());
      close.addEventListener('click', event => {
        event.stopPropagation();
        if (remove(item)) [...handles.values()].find(other => other !== handle && !other.hidden)?.focus();
      });
      handle.append(close);
    }
    handle.addEventListener('pointerdown', event => {
      if (event.button !== 0) return;
      event.preventDefault();
      handle.focus();
      drag = { id: item.id, box: boxOf(item.id), startX: event.clientX, startY: event.clientY, x: event.clientX, y: event.clientY };
      document.body.dataset.dragging = 'true';
      try { handle.setPointerCapture(event.pointerId); } catch (error) { log(error); }
    });
    handle.addEventListener('pointermove', event => {
      if (!drag || drag.id !== item.id) return;
      // A click that did not move must not turn the current place into a saved one.
      if (event.clientX === drag.startX && event.clientY === drag.startY && !drag.moved) return;
      Object.assign(drag, { x: event.clientX, y: event.clientY, moved: true });
      dragTo(event.shiftKey);
    });
    for (const type of ['pointerup', 'pointercancel', 'lostpointercapture']) handle.addEventListener(type, endDrag);
    handle.addEventListener('keydown', event => {
      if ((event.key === 'Delete' || event.key === 'Backspace') && event.target === handle) {
        event.preventDefault();
        if (remove(item)) [...handles.values()].find(other => other !== handle && !other.hidden)?.focus();
        return;
      }
      const direction = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[event.key];
      if (!direction) return;
      event.preventDefault();
      const step = event.altKey ? 1 : STEP;
      const box = boxOf(item.id);
      moveTo(item.id, { ...box, left: box.left + direction[0] * step, top: box.top + direction[1] * step }, false);
    });
    return handle;
  }

  const inertTargets = () => ['main', '#widgets', '#customization'].map(selector => document.querySelector(selector)).filter(Boolean);

  function leave() {
    endDrag();
    draft = null;
    for (const handle of handles.values()) handle.remove();
    handles.clear();
    const layer = $('arrange-layer');
    if (layer) layer.hidden = true;
    for (const element of inertTargets()) element.inert = false;
    delete document.body.dataset.arranging;
  }

  function finish(keep) {
    if (!draft) return;
    if (keep) { saved = draft; store(saved); removed = []; }
    else bringBack();
    leave();
    apply();
    $('widget-settings')?.focus();
  }

  function start() {
    const layer = $('arrange-layer');
    if (draft || !layer || narrow()) return;
    try {
      $('settings-close')?.click();
      draft = { ...saved };
      removed = [];
      layer.hidden = false;
      document.body.dataset.arranging = 'true';
      for (const element of inertTargets()) element.inert = true;
      const present = ITEMS.filter(item => $(item.id));
      // Bigger items first, so a small one stays reachable on top of them.
      const area = item => { const box = boxOf(item.id); return box.width * box.height; };
      for (const item of present.sort((a, b) => area(b) - area(a))) {
        const handle = buildHandle(item);
        handles.set(item.id, handle);
        layer.append(handle);
      }
      apply();
      [...handles.values()].find(handle => !handle.hidden)?.focus();
    } catch (error) {
      // The page must never stay covered or inert.
      log(error);
      leave();
      apply();
    }
  }

  $('arrange-start')?.addEventListener('click', start);
  $('arrange-done')?.addEventListener('click', () => finish(true));
  $('arrange-cancel')?.addEventListener('click', () => finish(false));
  $('arrange-restore')?.addEventListener('click', () => {
    if (!draft) return;
    draft = {};
    apply();
  });
  $('arrange-reset')?.addEventListener('click', () => {
    saved = {};
    store(saved);
    apply();
  });

  document.addEventListener('keydown', event => {
    if (!draft) return;
    if (event.key === 'Escape') { event.preventDefault(); finish(false); }
    else if (event.key === 'Shift') dragTo(true);
  });
  document.addEventListener('keyup', event => { if (draft && event.key === 'Shift') dragTo(false); });

  window.addEventListener('resize', () => {
    if (draft && narrow()) finish(false);
    schedule();
  });
  window.addEventListener('scroll', () => { if (draft) schedule(); }, { passive: true });
  window.addEventListener('load', schedule);
  window.addEventListener('storage', event => {
    if (event.key !== KEY && event.key !== null) return;
    saved = load();
    schedule();
  });
  window.addEventListener('spark-new-tab', event => {
    labels = event.detail?.labels ?? labels;
    schedule();
  });
  for (const type of ['spark-new-tab-widgets', 'spark-shortcuts-updated', 'spark_clock_updated']) window.addEventListener(type, schedule);

  // The normal layout moves items when others appear, disappear or change size.
  try {
    const sizes = new ResizeObserver(schedule);
    for (const element of [document.body, ...ITEMS.map(item => $(item.id))]) if (element) sizes.observe(element);
    const changes = new MutationObserver(records => {
      const layer = $('arrange-layer');
      if (records.some(record => !layer?.contains(record.target))) schedule();
    });
    // Only these attributes: applying a position changes `style` and `data-moved`, which must not start it again.
    changes.observe(document.body, { subtree: true, attributes: true, attributeFilter: ['hidden', 'data-layout'] });
    for (const id of ['widgets-left', 'widgets-right']) if ($(id)) changes.observe($(id), { childList: true });
  } catch (error) { log(error); }

  window.__sparkArrange = { clamp, snap, parse, apply, start, finish };
  apply();
})();
