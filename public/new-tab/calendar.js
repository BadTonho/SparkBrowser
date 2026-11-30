(() => {
  const $ = id => document.getElementById(id);
  const EVENTS_KEY = 'spark_calendar_events';
  const MAX_EVENT_LENGTH = 160;
  const MAX_EVENTS_PER_DAY = 30;

  let labels = {};
  let language = 'en';
  let viewYear = new Date().getFullYear();
  let viewMonth = new Date().getMonth();
  let activeDialogKey = null;
  let closeAnimTimer = null;
  let midnightTimer = null;

  const text = key => labels[`newtab.widgets.${key}`] ?? key;

  function capitalizeFirst(value) {
    if (!value) return '';
    return value.charAt(0).toUpperCase() + value.slice(1);
  }

  function dateKey(date) {
    const y = date.getFullYear();
    const m = String(date.getMonth() + 1).padStart(2, '0');
    const d = String(date.getDate()).padStart(2, '0');
    return `${y}-${m}-${d}`;
  }

  function parseDateKey(key) {
    const parts = String(key).split('-').map(Number);
    if (parts.length !== 3 || parts.some(Number.isNaN)) return new Date();
    return new Date(parts[0], parts[1] - 1, parts[2]);
  }

  function getStorage(key, fallback) {
    try {
      const value = localStorage.getItem(key);
      return value !== null ? value : fallback;
    } catch {
      return fallback;
    }
  }

  function setStorage(key, value) {
    try {
      localStorage.setItem(key, value);
    } catch (error) {
      window.__sparkLogIgnored?.(error);
    }
  }

  function getConfig() {
    const enabled = getStorage('spark_calendar_enabled', 'false') === 'true';
    const weekStart = getStorage('spark_calendar_week_start', 'sunday') === 'monday' ? 'monday' : 'sunday';
    const position = getStorage('spark_calendar_position', 'right') === 'left' ? 'left' : 'right';
    const weekNumbers = getStorage('spark_calendar_week_numbers', 'false') === 'true';
    const weekends = getStorage('spark_calendar_weekends', 'true') !== 'false';
    return { enabled, weekStart, position, weekNumbers, weekends };
  }

  function loadEvents() {
    try {
      const raw = localStorage.getItem(EVENTS_KEY);
      if (!raw) return {};
      const parsed = JSON.parse(raw);
      if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return {};
      return parsed;
    } catch (error) {
      window.__sparkLogIgnored?.(error);
      return {};
    }
  }

  function saveEvents(events) {
    try {
      const cleaned = {};
      for (const [key, list] of Object.entries(events)) {
        if (Array.isArray(list) && list.length > 0) cleaned[key] = list;
      }
      localStorage.setItem(EVENTS_KEY, JSON.stringify(cleaned));
    } catch (error) {
      window.__sparkLogIgnored?.(error);
    }
  }

  function isoWeekNumber(date) {
    const copy = new Date(Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()));
    const day = copy.getUTCDay() || 7;
    copy.setUTCDate(copy.getUTCDate() + 4 - day);
    const yearStart = new Date(Date.UTC(copy.getUTCFullYear(), 0, 1));
    return Math.ceil((((copy - yearStart) / 86400000) + 1) / 7);
  }

  function formatMonthYear(year, month) {
    try {
      return capitalizeFirst(
        new Intl.DateTimeFormat(language, { month: 'long', year: 'numeric' }).format(new Date(year, month, 1))
      );
    } catch {
      return `${month + 1}/${year}`;
    }
  }

  function formatDayTitle(key, includeYear = false) {
    const date = parseDateKey(key);
    try {
      const options = includeYear
        ? { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' }
        : { weekday: 'long', day: 'numeric', month: 'long' };
      return capitalizeFirst(new Intl.DateTimeFormat(language, options).format(date));
    } catch {
      return date.toLocaleDateString(language);
    }
  }

  function weekdayLabels(weekStart) {
    // 2026-11-01 is a Sunday.
    const startOffset = weekStart === 'monday' ? 1 : 0;
    const out = [];
    for (let i = 0; i < 7; i++) {
      const sample = new Date(2026, 10, 1 + ((startOffset + i) % 7));
      try {
        out.push(new Intl.DateTimeFormat(language, { weekday: 'narrow' }).format(sample));
      } catch {
        out.push(String(i + 1));
      }
    }
    return out;
  }

  function placeWidget(config) {
    const widget = $('calendar-widget');
    const leftHost = $('widgets-left');
    const rightHost = $('widgets-right');
    if (!widget) return;
    if (config.position === 'left' && leftHost && widget.parentNode !== leftHost) {
      leftHost.appendChild(widget);
    } else if (config.position === 'right' && rightHost && widget.parentNode !== rightHost) {
      rightHost.appendChild(widget);
    }
  }

  function renderEventList(listEl, emptyEl, targetKey, eventsMap) {
    if (!listEl || !emptyEl) return;
    const items = Array.isArray(eventsMap[targetKey]) ? eventsMap[targetKey] : [];
    listEl.replaceChildren();
    emptyEl.hidden = items.length > 0;

    for (const item of items) {
      const li = document.createElement('li');
      li.className = `calendar-event${item.done ? ' is-done' : ''}`;

      const checkbox = document.createElement('input');
      checkbox.type = 'checkbox';
      checkbox.className = 'calendar-event-check';
      checkbox.checked = Boolean(item.done);
      checkbox.setAttribute('aria-label', item.title);
      checkbox.addEventListener('change', () => {
        const all = loadEvents();
        const dayItems = Array.isArray(all[targetKey]) ? all[targetKey] : [];
        const target = dayItems.find(entry => entry.id === item.id);
        if (target) {
          target.done = checkbox.checked;
          saveEvents(all);
          renderCalendar();
        }
      });

      const span = document.createElement('span');
      span.className = 'calendar-event-text';
      span.textContent = item.title;

      const del = document.createElement('button');
      del.type = 'button';
      del.className = 'calendar-event-delete';
      del.textContent = '×';
      del.title = text('calendarDeleteEvent');
      del.setAttribute('aria-label', text('calendarDeleteEvent'));
      del.addEventListener('click', () => {
        const all = loadEvents();
        const dayItems = Array.isArray(all[targetKey]) ? all[targetKey] : [];
        all[targetKey] = dayItems.filter(entry => entry.id !== item.id);
        saveEvents(all);
        renderCalendar();
      });

      li.append(checkbox, span, del);
      listEl.appendChild(li);
    }
  }

  function renderTodaySummary(todayKey, eventsMap) {
    const dateEl = $('calendar-agenda-date');
    if (dateEl) dateEl.textContent = formatDayTitle(todayKey, false);
    renderEventList($('calendar-events'), $('calendar-empty'), todayKey, eventsMap);
  }

  function renderDayDialog(eventsMap) {
    const dialog = $('calendar-day-dialog');
    if (!dialog || !activeDialogKey) return;
    const titleEl = $('calendar-day-dialog-title');
    if (titleEl) titleEl.textContent = formatDayTitle(activeDialogKey, true);
    renderEventList(
      $('calendar-day-dialog-events'),
      $('calendar-day-dialog-empty'),
      activeDialogKey,
      eventsMap
    );
  }

  function positionDayDialog(dialog, anchorEl) {
    if (!dialog || !dialog.style) return;
    const vw = window.innerWidth || 1280;
    const vh = window.innerHeight || 720;
    const margin = 12;
    const gap = 12;
    const dialogRect = dialog.getBoundingClientRect?.() ?? { width: 320, height: 180 };
    const width = dialogRect.width || 320;
    const height = dialogRect.height || 180;
    const anchorRect = anchorEl?.getBoundingClientRect?.();

    if (!anchorRect || (!anchorRect.width && !anchorRect.height)) {
      const left = Math.max(margin, Math.round((vw - width) / 2));
      const top = Math.max(margin, Math.round((vh - height) / 2));
      dialog.style.left = `${left}px`;
      dialog.style.top = `${top}px`;
      dialog.style.setProperty?.('--cal-origin-x', '50%');
      dialog.style.setProperty?.('--cal-origin-y', '50%');
      return;
    }

    const cardRect = $('calendar-widget')?.getBoundingClientRect?.() ?? anchorRect;
    const anchorCenterX = anchorRect.left + anchorRect.width / 2;
    const anchorCenterY = anchorRect.top + anchorRect.height / 2;

    let left;
    let top;
    const preferLeft = anchorCenterX > vw / 2;
    const leftSideX = cardRect.left - width - gap;
    const rightSideX = cardRect.right + gap;

    if (preferLeft && leftSideX >= margin) {
      left = leftSideX;
      top = anchorCenterY - 44;
    } else if (!preferLeft && rightSideX + width <= vw - margin) {
      left = rightSideX;
      top = anchorCenterY - 44;
    } else if (leftSideX >= margin) {
      left = leftSideX;
      top = anchorCenterY - 44;
    } else if (rightSideX + width <= vw - margin) {
      left = rightSideX;
      top = anchorCenterY - 44;
    } else {
      left = anchorCenterX - width / 2;
      top = anchorRect.bottom + 8;
      if (top + height > vh - margin) top = anchorRect.top - height - 8;
    }

    left = Math.max(margin, Math.min(vw - width - margin, Math.round(left)));
    top = Math.max(margin, Math.min(vh - height - margin, Math.round(top)));

    dialog.style.left = `${left}px`;
    dialog.style.top = `${top}px`;
    dialog.style.setProperty?.('--cal-origin-x', `${Math.round(anchorCenterX - left)}px`);
    dialog.style.setProperty?.('--cal-origin-y', `${Math.round(anchorCenterY - top)}px`);
  }

  function openDayDialog(key, anchorEl = null) {
    const dialog = $('calendar-day-dialog');
    if (!dialog) return;
    if (closeAnimTimer) {
      clearTimeout(closeAnimTimer);
      closeAnimTimer = null;
    }
    dialog.classList?.remove('is-closing');
    activeDialogKey = key;
    renderDayDialog(loadEvents());
    if (!dialog.open && typeof dialog.showModal === 'function') {
      dialog.showModal();
    } else {
      dialog.open = true;
    }
    const resolvedAnchor = anchorEl ?? document.querySelector?.(`#calendar-days .calendar-day[data-date="${key}"]`);
    positionDayDialog(dialog, resolvedAnchor);
    // Restart pop-in animation cleanly when switching directly between dates.
    dialog.classList?.remove('is-opening');
    void dialog.offsetWidth;
    dialog.classList?.add('is-opening');
    const input = $('calendar-event-input');
    if (input) {
      input.value = '';
      input.focus();
    }
  }

  function finishCloseDayDialog() {
    if (closeAnimTimer) {
      clearTimeout(closeAnimTimer);
      closeAnimTimer = null;
    }
    const dialog = $('calendar-day-dialog');
    if (dialog) {
      dialog.classList?.remove('is-closing', 'is-opening');
      if (dialog.open) {
        if (typeof dialog.close === 'function') dialog.close();
        else dialog.open = false;
      }
    }
    activeDialogKey = null;
  }

  function closeDayDialog(immediate = false) {
    const dialog = $('calendar-day-dialog');
    if (!dialog || !dialog.open) {
      activeDialogKey = null;
      return;
    }
    const reduced = typeof window.matchMedia === 'function'
      && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    if (immediate || reduced || !dialog.style) {
      finishCloseDayDialog();
      return;
    }
    dialog.classList?.remove('is-opening');
    dialog.classList?.add('is-closing');
    if (closeAnimTimer) clearTimeout(closeAnimTimer);
    closeAnimTimer = setTimeout(finishCloseDayDialog, 145);
    if (typeof closeAnimTimer === 'object' && typeof closeAnimTimer?.unref === 'function') {
      closeAnimTimer.unref();
    }
  }

  function renderCalendar() {
    const config = getConfig();
    const widget = $('calendar-widget');
    if (!widget) return;

    placeWidget(config);
    widget.hidden = !config.enabled;
    widget.dataset.weekNumbers = String(config.weekNumbers);
    widget.dataset.weekends = String(config.weekends);

    window.__sparkSyncWidgetsVisibility?.();

    if (!config.enabled) {
      closeDayDialog(true);
      return;
    }

    const now = new Date();
    const todayKey = dateKey(now);
    const eventsMap = loadEvents();

    const titleEl = $('calendar-month-title');
    if (titleEl) titleEl.textContent = formatMonthYear(viewYear, viewMonth);

    const todayBtn = $('calendar-today');
    if (todayBtn) {
      const viewingCurrentMonth = viewYear === now.getFullYear() && viewMonth === now.getMonth();
      todayBtn.hidden = viewingCurrentMonth;
    }

    const weekdaysEl = $('calendar-weekdays');
    if (weekdaysEl) {
      weekdaysEl.replaceChildren();
      if (config.weekNumbers) {
        const corner = document.createElement('span');
        corner.className = 'calendar-weekday';
        corner.textContent = '#';
        corner.setAttribute('aria-hidden', 'true');
        weekdaysEl.appendChild(corner);
      }
      for (const label of weekdayLabels(config.weekStart)) {
        const span = document.createElement('span');
        span.className = 'calendar-weekday';
        span.textContent = label;
        weekdaysEl.appendChild(span);
      }
    }

    const daysEl = $('calendar-days');
    if (daysEl) {
      daysEl.replaceChildren();
      const firstOfMonth = new Date(viewYear, viewMonth, 1);
      const startDay = config.weekStart === 'monday' ? (firstOfMonth.getDay() + 6) % 7 : firstOfMonth.getDay();
      const gridStart = new Date(viewYear, viewMonth, 1 - startDay);

      for (let week = 0; week < 6; week++) {
        if (config.weekNumbers) {
          const weekDate = new Date(gridStart.getFullYear(), gridStart.getMonth(), gridStart.getDate() + week * 7);
          const wk = document.createElement('span');
          wk.className = 'calendar-week-num';
          wk.textContent = String(isoWeekNumber(weekDate));
          daysEl.appendChild(wk);
        }
        for (let col = 0; col < 7; col++) {
          const cellDate = new Date(gridStart.getFullYear(), gridStart.getMonth(), gridStart.getDate() + week * 7 + col);
          const key = dateKey(cellDate);
          const inMonth = cellDate.getMonth() === viewMonth;
          const isToday = key === todayKey;
          const dayOfWeek = cellDate.getDay();
          const isWeekend = dayOfWeek === 0 || dayOfWeek === 6;
          const hasEvents = Array.isArray(eventsMap[key]) && eventsMap[key].length > 0;

          const btn = document.createElement('button');
          btn.type = 'button';
          btn.className = 'calendar-day';
          if (!inMonth) btn.classList.add('is-outside');
          if (isWeekend) btn.classList.add('is-weekend');
          if (isToday) {
            btn.classList.add('is-today');
            btn.setAttribute('aria-current', 'date');
          }
          btn.dataset.date = key;
          btn.title = formatDayTitle(key, true);
          btn.textContent = String(cellDate.getDate());

          if (hasEvents) {
            const dot = document.createElement('span');
            dot.className = 'calendar-day-dot';
            dot.setAttribute('aria-hidden', 'true');
            btn.appendChild(dot);
          }

          btn.addEventListener('click', () => {
            viewYear = cellDate.getFullYear();
            viewMonth = cellDate.getMonth();
            renderCalendar();
            const targetBtn = document.querySelector?.(`#calendar-days .calendar-day[data-date="${key}"]`) ?? btn;
            openDayDialog(key, targetBtn);
          });
          daysEl.appendChild(btn);
        }
      }
    }

    renderTodaySummary(todayKey, eventsMap);
    if (activeDialogKey) renderDayDialog(eventsMap);
  }

  function scheduleMidnightRefresh() {
    if (midnightTimer) {
      clearTimeout(midnightTimer);
      midnightTimer = null;
    }
    const now = new Date();
    const nextMidnight = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1, 0, 0, 1);
    const delay = Math.max(1000, nextMidnight.getTime() - now.getTime());
    midnightTimer = setTimeout(() => {
      renderCalendar();
      scheduleMidnightRefresh();
    }, delay);
    if (typeof midnightTimer === 'object' && typeof midnightTimer?.unref === 'function') {
      midnightTimer.unref();
    }
  }

  function syncControls() {
    const config = getConfig();
    const enabledInput = $('calendar-enabled');
    const optionsWrap = $('calendar-options');
    const weekStartInput = $('calendar-week-start');
    const positionInput = $('calendar-position');
    const weekNumbersInput = $('calendar-week-numbers');
    const weekendsInput = $('calendar-weekends');

    if (enabledInput) enabledInput.checked = config.enabled;
    if (optionsWrap) optionsWrap.hidden = !config.enabled;
    if (weekStartInput) weekStartInput.value = config.weekStart;
    if (positionInput) positionInput.value = config.position;
    if (weekNumbersInput) weekNumbersInput.checked = config.weekNumbers;
    if (weekendsInput) weekendsInput.checked = config.weekends;
    window.__sparkChoicePickers?.sync();
  }

  function notifyUpdated() {
    try {
      window.dispatchEvent(new CustomEvent('spark_calendar_updated', { detail: getConfig() }));
    } catch (error) {
      window.__sparkLogIgnored?.(error);
    }
  }

  function addEventForActiveDay() {
    if (!activeDialogKey) return;
    const input = $('calendar-event-input');
    if (!input) return;
    const title = String(input.value ?? '').trim().slice(0, MAX_EVENT_LENGTH);
    if (!title) return;
    const all = loadEvents();
    const list = Array.isArray(all[activeDialogKey]) ? all[activeDialogKey] : [];
    if (list.length >= MAX_EVENTS_PER_DAY) return;
    list.push({ id: `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`, title, done: false });
    all[activeDialogKey] = list;
    saveEvents(all);
    input.value = '';
    renderCalendar();
    input.focus();
  }

  function bindEvents() {
    $('calendar-enabled')?.addEventListener('change', event => {
      setStorage('spark_calendar_enabled', event.target.checked ? 'true' : 'false');
      syncControls();
      renderCalendar();
      notifyUpdated();
    });

    $('calendar-week-start')?.addEventListener('change', event => {
      setStorage('spark_calendar_week_start', event.target.value);
      renderCalendar();
      notifyUpdated();
    });

    $('calendar-position')?.addEventListener('change', event => {
      setStorage('spark_calendar_position', event.target.value);
      renderCalendar();
      notifyUpdated();
    });

    $('calendar-week-numbers')?.addEventListener('change', event => {
      setStorage('spark_calendar_week_numbers', event.target.checked ? 'true' : 'false');
      renderCalendar();
      notifyUpdated();
    });

    $('calendar-weekends')?.addEventListener('change', event => {
      setStorage('spark_calendar_weekends', event.target.checked ? 'true' : 'false');
      renderCalendar();
      notifyUpdated();
    });

    $('calendar-prev')?.addEventListener('click', () => {
      viewMonth -= 1;
      if (viewMonth < 0) {
        viewMonth = 11;
        viewYear -= 1;
      }
      renderCalendar();
    });

    $('calendar-next')?.addEventListener('click', () => {
      viewMonth += 1;
      if (viewMonth > 11) {
        viewMonth = 0;
        viewYear += 1;
      }
      renderCalendar();
    });

    $('calendar-today')?.addEventListener('click', () => {
      const now = new Date();
      viewYear = now.getFullYear();
      viewMonth = now.getMonth();
      renderCalendar();
    });

    $('calendar-event-add')?.addEventListener('click', addEventForActiveDay);
    $('calendar-event-input')?.addEventListener('keydown', event => {
      if (event.key === 'Enter') {
        event.preventDefault();
        addEventForActiveDay();
      }
    });

    $('calendar-day-dialog-close')?.addEventListener('click', () => closeDayDialog());
    const dialog = $('calendar-day-dialog');
    dialog?.addEventListener('cancel', event => {
      event.preventDefault();
      closeDayDialog();
    });
    dialog?.addEventListener('click', event => {
      if (event.target !== dialog) return;
      const box = dialog.getBoundingClientRect?.();
      if (!box || event.clientX < box.left || event.clientX > box.right || event.clientY < box.top || event.clientY > box.bottom) {
        closeDayDialog();
      }
    });
    window.addEventListener('resize', () => {
      if (activeDialogKey && dialog?.open) {
        const anchor = document.querySelector?.(`#calendar-days .calendar-day[data-date="${activeDialogKey}"]`);
        positionDayDialog(dialog, anchor);
      }
    });

    window.addEventListener('storage', event => {
      if (event.key && event.key.startsWith('spark_calendar_')) {
        syncControls();
        renderCalendar();
      }
    });

    window.addEventListener('spark-new-tab', event => {
      if (event.detail?.labels) labels = event.detail.labels;
      if (event.detail?.preferences?.language) language = event.detail.preferences.language;
      const input = $('calendar-event-input');
      if (input) {
        input.placeholder = text('calendarEventPlaceholder');
        input.setAttribute('aria-label', text('calendarEventPlaceholder'));
      }
      renderCalendar();
    });
  }

  function init() {
    bindEvents();
    syncControls();
    renderCalendar();
    scheduleMidnightRefresh();
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
  } else {
    init();
  }

  window.__sparkCalendar = { getConfig, renderCalendar, isoWeekNumber, openDayDialog, closeDayDialog };
})();
