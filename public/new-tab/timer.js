(() => {
  const $ = id => document.getElementById(id);
  const TABS = ['timer', 'stopwatch', 'alarm'];
  const STATE_KEY = 'spark_timer_state';
  const MAX_ALARMS = 12;
  const MAX_LAPS = 50;

  let labels = {};
  let activeTab = 'timer';
  let tickTimer = null;
  let lastCheckedMinute = '';
  let ringingAlert = null; // { kind: 'timer' | 'alarm', text: string }

  const text = key => labels[`newtab.widgets.${key}`] ?? key;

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
    const enabled = getStorage('spark_timer_enabled', 'false') === 'true';
    const position = getStorage('spark_timer_position', 'left') === 'right' ? 'right' : 'left';
    const sound = getStorage('spark_timer_sound', 'true') !== 'false';
    return { enabled, position, sound };
  }

  function defaultState() {
    return {
      timer: { totalMs: 5 * 60 * 1000, remainingMs: 5 * 60 * 1000, running: false, endAt: null },
      stopwatch: { elapsedMs: 0, running: false, startedAt: null, laps: [] },
      alarms: [],
    };
  }

  function loadState() {
    const base = defaultState();
    try {
      const raw = localStorage.getItem(STATE_KEY);
      if (!raw) return base;
      const parsed = JSON.parse(raw);
      if (!parsed || typeof parsed !== 'object') return base;
      return {
        timer: { ...base.timer, ...(parsed.timer && typeof parsed.timer === 'object' ? parsed.timer : {}) },
        stopwatch: {
          ...base.stopwatch,
          ...(parsed.stopwatch && typeof parsed.stopwatch === 'object' ? parsed.stopwatch : {}),
          laps: Array.isArray(parsed.stopwatch?.laps) ? parsed.stopwatch.laps : [],
        },
        alarms: Array.isArray(parsed.alarms) ? parsed.alarms : [],
      };
    } catch (error) {
      window.__sparkLogIgnored?.(error);
      return base;
    }
  }

  function saveState(state) {
    try {
      localStorage.setItem(STATE_KEY, JSON.stringify(state));
    } catch (error) {
      window.__sparkLogIgnored?.(error);
    }
  }

  function playChime() {
    if (!getConfig().sound) return;
    try {
      const AudioCtx = window.AudioContext || window.webkitAudioContext;
      if (!AudioCtx) return;
      const ctx = new AudioCtx();
      const notes = [880, 1108.73, 1318.51];
      notes.forEach((freq, idx) => {
        const osc = ctx.createOscillator();
        const gain = ctx.createGain();
        const start = ctx.currentTime + idx * 0.14;
        osc.type = 'sine';
        osc.frequency.setValueAtTime(freq, start);
        gain.gain.setValueAtTime(0.0001, start);
        gain.gain.exponentialRampToValueAtTime(0.14, start + 0.02);
        gain.gain.exponentialRampToValueAtTime(0.0001, start + 0.35);
        osc.connect(gain);
        gain.connect(ctx.destination);
        osc.start(start);
        osc.stop(start + 0.38);
      });
      setTimeout(() => { try { ctx.close(); } catch {} }, 1200);
    } catch (error) {
      window.__sparkLogIgnored?.(error);
    }
  }

  function formatCountdown(ms) {
    const clamped = Math.max(0, Math.ceil(ms / 1000));
    const hours = Math.floor(clamped / 3600);
    const minutes = Math.floor((clamped % 3600) / 60);
    const seconds = clamped % 60;
    const mm = String(minutes).padStart(2, '0');
    const ss = String(seconds).padStart(2, '0');
    if (hours > 0) return `${String(hours).padStart(2, '0')}:${mm}:${ss}`;
    return `${mm}:${ss}`;
  }

  function formatStopwatch(ms) {
    const clamped = Math.max(0, Math.floor(ms));
    const hours = Math.floor(clamped / 3600000);
    const minutes = Math.floor((clamped % 3600000) / 60000);
    const seconds = Math.floor((clamped % 60000) / 1000);
    const centis = Math.floor((clamped % 1000) / 10);
    const mm = String(minutes).padStart(2, '0');
    const ss = String(seconds).padStart(2, '0');
    const cc = String(centis).padStart(2, '0');
    if (hours > 0) return `${String(hours).padStart(2, '0')}:${mm}:${ss}.${cc}`;
    return `${mm}:${ss}.${cc}`;
  }

  function getTimerRemaining(t, now = Date.now()) {
    if (t.running && typeof t.endAt === 'number') {
      return Math.max(0, t.endAt - now);
    }
    return Math.max(0, Number(t.remainingMs) || 0);
  }

  function getStopwatchElapsed(s, now = Date.now()) {
    if (s.running && typeof s.startedAt === 'number') {
      return Math.max(0, (Number(s.elapsedMs) || 0) + (now - s.startedAt));
    }
    return Math.max(0, Number(s.elapsedMs) || 0);
  }

  function placeWidget(config) {
    const widget = $('timer-widget');
    const leftHost = $('widgets-left');
    const rightHost = $('widgets-right');
    if (!widget) return;
    if (config.position === 'left' && leftHost && widget.parentNode !== leftHost) {
      leftHost.appendChild(widget);
    } else if (config.position === 'right' && rightHost && widget.parentNode !== rightHost) {
      rightHost.appendChild(widget);
    }
  }

  function syncTabSelection() {
    for (const tab of TABS) {
      const btn = $(`timer-tab-${tab}`);
      const panel = $(`timer-panel-${tab}`);
      const selected = tab === activeTab;
      if (btn) {
        btn.setAttribute('aria-selected', String(selected));
        btn.tabIndex = selected ? 0 : -1;
      }
      if (panel) panel.hidden = !selected;
    }
  }

  function syncTimerInputsFromMs(ms) {
    const totalSec = Math.max(0, Math.round(ms / 1000));
    const h = Math.floor(totalSec / 3600);
    const m = Math.floor((totalSec % 3600) / 60);
    const s = totalSec % 60;
    const hEl = $('timer-input-h');
    const mEl = $('timer-input-m');
    const sEl = $('timer-input-s');
    if (hEl) hEl.value = String(h);
    if (mEl) mEl.value = String(m);
    if (sEl) sEl.value = String(s);
  }

  function renderAlert() {
    const alertBox = $('timer-alert');
    const alertText = $('timer-alert-text');
    if (!alertBox || !alertText) return;
    if (!ringingAlert) {
      alertBox.hidden = true;
      return;
    }
    alertText.textContent = ringingAlert.text;
    alertBox.hidden = false;
  }

  function renderAlarms(state) {
    const listEl = $('alarm-list');
    const emptyEl = $('alarm-empty');
    if (!listEl || !emptyEl) return;
    listEl.replaceChildren();
    emptyEl.hidden = state.alarms.length > 0;

    for (const alarm of state.alarms) {
      const li = document.createElement('li');
      li.className = `alarm-item${alarm.enabled ? '' : ' is-off'}`;

      const info = document.createElement('div');
      info.className = 'alarm-info';
      const timeEl = document.createElement('span');
      timeEl.className = 'alarm-item-time';
      timeEl.textContent = alarm.time;
      info.appendChild(timeEl);
      if (alarm.label) {
        const labelEl = document.createElement('span');
        labelEl.className = 'alarm-item-label';
        labelEl.textContent = alarm.label;
        info.appendChild(labelEl);
      }

      const toggleLabel = document.createElement('label');
      toggleLabel.className = 'toggle alarm-item-toggle';
      const toggle = document.createElement('input');
      toggle.type = 'checkbox';
      toggle.checked = Boolean(alarm.enabled);
      toggle.setAttribute('aria-label', `${alarm.time}${alarm.label ? ` ${alarm.label}` : ''}`);
      toggle.addEventListener('change', () => {
        const next = loadState();
        const target = next.alarms.find(item => item.id === alarm.id);
        if (target) {
          target.enabled = toggle.checked;
          saveState(next);
          renderWidget();
        }
      });
      toggleLabel.appendChild(toggle);

      const del = document.createElement('button');
      del.type = 'button';
      del.className = 'alarm-item-delete';
      del.textContent = '×';
      del.title = text('timerDeleteAlarm');
      del.setAttribute('aria-label', text('timerDeleteAlarm'));
      del.addEventListener('click', () => {
        const next = loadState();
        next.alarms = next.alarms.filter(item => item.id !== alarm.id);
        saveState(next);
        renderWidget();
      });

      li.append(info, toggleLabel, del);
      listEl.appendChild(li);
    }
  }

  function renderLaps(state) {
    const lapsEl = $('stopwatch-laps');
    if (!lapsEl) return;
    lapsEl.replaceChildren();
    const laps = state.stopwatch.laps;
    for (let i = laps.length - 1; i >= 0; i--) {
      const lap = laps[i];
      const li = document.createElement('li');
      li.className = 'stopwatch-lap';
      const num = document.createElement('span');
      num.className = 'stopwatch-lap-num';
      num.textContent = `#${i + 1}`;
      const split = document.createElement('span');
      split.className = 'stopwatch-lap-split';
      split.textContent = `+${formatStopwatch(lap.splitMs)}`;
      const total = document.createElement('span');
      total.textContent = formatStopwatch(lap.totalMs);
      li.append(num, split, total);
      lapsEl.appendChild(li);
    }
  }

  function updateDisplays(state, now = Date.now()) {
    // Timer display + progress
    const remaining = getTimerRemaining(state.timer, now);
    const timerDisplay = $('timer-display');
    if (timerDisplay) timerDisplay.textContent = formatCountdown(remaining);
    const bar = $('timer-progress-bar');
    if (bar && bar.style) {
      const pct = state.timer.totalMs > 0 ? Math.max(0, Math.min(100, (remaining / state.timer.totalMs) * 100)) : 0;
      bar.style.width = `${pct.toFixed(2)}%`;
    }

    // Stopwatch display
    const elapsed = getStopwatchElapsed(state.stopwatch, now);
    const swDisplay = $('stopwatch-display');
    if (swDisplay) swDisplay.textContent = formatStopwatch(elapsed);

    // Tab running/armed dots
    const timerDot = $('timer-dot-timer');
    const swDot = $('timer-dot-stopwatch');
    const alarmDot = $('timer-dot-alarm');
    if (timerDot) timerDot.hidden = !state.timer.running;
    if (swDot) swDot.hidden = !state.stopwatch.running;
    if (alarmDot) alarmDot.hidden = !state.alarms.some(a => a.enabled);
  }

  function renderWidget() {
    const config = getConfig();
    const widget = $('timer-widget');
    if (!widget) return;

    placeWidget(config);
    widget.hidden = !config.enabled;
    window.__sparkSyncWidgetsVisibility?.();

    if (!config.enabled) {
      stopTicker();
      return;
    }

    const state = loadState();
    syncTabSelection();
    updateDisplays(state);
    renderAlert();

    const timerStartBtn = $('timer-start');
    if (timerStartBtn) timerStartBtn.textContent = state.timer.running ? text('timerPause') : text('timerStart');
    const customInputs = $('timer-custom-inputs');
    const presets = $('timer-presets');
    if (customInputs) customInputs.hidden = state.timer.running;
    if (presets) presets.hidden = state.timer.running;

    const swStartBtn = $('stopwatch-start');
    const swLapBtn = $('stopwatch-lap');
    if (swStartBtn) swStartBtn.textContent = state.stopwatch.running ? text('timerPause') : text('timerStart');
    if (swLapBtn) swLapBtn.disabled = !state.stopwatch.running;

    renderLaps(state);
    renderAlarms(state);
    ensureTicker(state);
  }

  function stopTicker() {
    if (tickTimer) {
      clearTimeout(tickTimer);
      tickTimer = null;
    }
  }

  function checkTriggers() {
    const config = getConfig();
    if (!config.enabled) {
      stopTicker();
      return;
    }
    const now = Date.now();
    const state = loadState();
    let changed = false;

    // Timer completion check
    if (state.timer.running && typeof state.timer.endAt === 'number' && now >= state.timer.endAt) {
      state.timer.running = false;
      state.timer.endAt = null;
      state.timer.remainingMs = 0;
      changed = true;
      ringingAlert = { kind: 'timer', text: text('timerFinished') };
      playChime();
    }

    // Alarm check (once per local minute)
    if (state.alarms.some(a => a.enabled)) {
      const date = new Date(now);
      const hhmm = `${String(date.getHours()).padStart(2, '0')}:${String(date.getMinutes()).padStart(2, '0')}`;
      const minuteStamp = `${date.getFullYear()}-${date.getMonth()}-${date.getDate()}-${hhmm}`;
      if (minuteStamp !== lastCheckedMinute) {
        const matched = state.alarms.find(a => a.enabled && a.time === hhmm);
        if (matched) {
          lastCheckedMinute = minuteStamp;
          const labelPart = matched.label ? ` — ${matched.label}` : '';
          ringingAlert = { kind: 'alarm', text: `${text('timerAlarmRinging')} ${matched.time}${labelPart}` };
          playChime();
          renderAlert();
        }
      }
    }

    if (changed) {
      saveState(state);
      renderWidget();
      return;
    }

    updateDisplays(state, now);
    ensureTicker(state);
  }

  function ensureTicker(state) {
    stopTicker();
    const needsFast = state.stopwatch.running && activeTab === 'stopwatch';
    const needsSecond = state.timer.running || state.stopwatch.running || state.alarms.some(a => a.enabled);
    if (!needsFast && !needsSecond) return;
    const delay = needsFast ? 50 : 250;
    tickTimer = setTimeout(checkTriggers, delay);
    if (typeof tickTimer === 'object' && typeof tickTimer?.unref === 'function') {
      tickTimer.unref();
    }
  }

  function syncControls() {
    const config = getConfig();
    const enabledInput = $('timer-enabled');
    const optionsWrap = $('timer-options');
    const positionInput = $('timer-position');
    const soundInput = $('timer-sound');

    if (enabledInput) enabledInput.checked = config.enabled;
    if (optionsWrap) optionsWrap.hidden = !config.enabled;
    if (positionInput) positionInput.value = config.position;
    if (soundInput) soundInput.checked = config.sound;
    window.__sparkChoicePickers?.sync();
  }

  function setTimerDuration(ms) {
    const clamped = Math.max(1000, Math.min(24 * 3600 * 1000 - 1000, ms));
    const state = loadState();
    state.timer = { totalMs: clamped, remainingMs: clamped, running: false, endAt: null };
    saveState(state);
    syncTimerInputsFromMs(clamped);
    renderWidget();
  }

  function readCustomDurationMs() {
    const h = Math.max(0, Math.min(23, parseInt($('timer-input-h')?.value || '0', 10) || 0));
    const m = Math.max(0, Math.min(59, parseInt($('timer-input-m')?.value || '0', 10) || 0));
    const s = Math.max(0, Math.min(59, parseInt($('timer-input-s')?.value || '0', 10) || 0));
    return (h * 3600 + m * 60 + s) * 1000;
  }

  function addAlarm() {
    const timeInput = $('alarm-time-input');
    const labelInput = $('alarm-label-input');
    if (!timeInput) return;
    const time = String(timeInput.value ?? '').trim();
    if (!/^\d{2}:\d{2}$/.test(time)) return;
    const state = loadState();
    if (state.alarms.length >= MAX_ALARMS) return;
    const label = String(labelInput?.value ?? '').trim().slice(0, 60);
    state.alarms.push({
      id: `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`,
      time,
      label,
      enabled: true,
    });
    state.alarms.sort((a, b) => a.time.localeCompare(b.time));
    saveState(state);
    if (labelInput) labelInput.value = '';
    renderWidget();
  }

  function bindEvents() {
    $('timer-enabled')?.addEventListener('change', event => {
      setStorage('spark_timer_enabled', event.target.checked ? 'true' : 'false');
      syncControls();
      renderWidget();
    });

    $('timer-position')?.addEventListener('change', event => {
      setStorage('spark_timer_position', event.target.value);
      renderWidget();
    });

    $('timer-sound')?.addEventListener('change', event => {
      setStorage('spark_timer_sound', event.target.checked ? 'true' : 'false');
    });

    for (const tab of TABS) {
      $(`timer-tab-${tab}`)?.addEventListener('click', () => {
        activeTab = tab;
        renderWidget();
      });
    }

    // Timer presets
    const presetsEl = $('timer-presets');
    if (presetsEl) {
      presetsEl.addEventListener('click', event => {
        const btn = event.target?.closest?.('[data-minutes]');
        if (!btn) return;
        const minutes = Number(btn.dataset.minutes);
        if (Number.isFinite(minutes) && minutes > 0) {
          setTimerDuration(minutes * 60 * 1000);
        }
      });
    }

    for (const id of ['timer-input-h', 'timer-input-m', 'timer-input-s']) {
      $(id)?.addEventListener('input', () => {
        const ms = readCustomDurationMs();
        const display = $('timer-display');
        if (display) display.textContent = formatCountdown(ms);
      });
      $(id)?.addEventListener('change', () => {
        const ms = readCustomDurationMs();
        if (ms > 0) setTimerDuration(ms);
      });
    }

    $('timer-start')?.addEventListener('click', () => {
      const state = loadState();
      const now = Date.now();
      if (state.timer.running) {
        state.timer.remainingMs = getTimerRemaining(state.timer, now);
        state.timer.running = false;
        state.timer.endAt = null;
      } else {
        let remaining = state.timer.remainingMs;
        if (remaining <= 0) {
          remaining = readCustomDurationMs() || state.timer.totalMs || 5 * 60 * 1000;
          state.timer.totalMs = remaining;
        }
        state.timer.remainingMs = remaining;
        state.timer.running = true;
        state.timer.endAt = now + remaining;
      }
      saveState(state);
      renderWidget();
    });

    $('timer-reset')?.addEventListener('click', () => {
      const state = loadState();
      const base = state.timer.totalMs || 5 * 60 * 1000;
      state.timer = { totalMs: base, remainingMs: base, running: false, endAt: null };
      if (ringingAlert?.kind === 'timer') ringingAlert = null;
      saveState(state);
      syncTimerInputsFromMs(base);
      renderWidget();
    });

    // Stopwatch
    $('stopwatch-start')?.addEventListener('click', () => {
      const state = loadState();
      const now = Date.now();
      if (state.stopwatch.running) {
        state.stopwatch.elapsedMs = getStopwatchElapsed(state.stopwatch, now);
        state.stopwatch.running = false;
        state.stopwatch.startedAt = null;
      } else {
        state.stopwatch.running = true;
        state.stopwatch.startedAt = now;
      }
      saveState(state);
      renderWidget();
    });

    $('stopwatch-lap')?.addEventListener('click', () => {
      const state = loadState();
      if (!state.stopwatch.running || state.stopwatch.laps.length >= MAX_LAPS) return;
      const totalMs = getStopwatchElapsed(state.stopwatch, Date.now());
      const prevTotal = state.stopwatch.laps.length ? state.stopwatch.laps[state.stopwatch.laps.length - 1].totalMs : 0;
      state.stopwatch.laps.push({ totalMs, splitMs: Math.max(0, totalMs - prevTotal) });
      saveState(state);
      renderWidget();
    });

    $('stopwatch-reset')?.addEventListener('click', () => {
      const state = loadState();
      state.stopwatch = { elapsedMs: 0, running: false, startedAt: null, laps: [] };
      saveState(state);
      renderWidget();
    });

    // Alarms
    $('alarm-add')?.addEventListener('click', addAlarm);
    $('alarm-label-input')?.addEventListener('keydown', event => {
      if (event.key === 'Enter') {
        event.preventDefault();
        addAlarm();
      }
    });

    $('timer-alert-dismiss')?.addEventListener('click', () => {
      ringingAlert = null;
      renderAlert();
    });

    window.addEventListener('storage', event => {
      if (event.key && event.key.startsWith('spark_timer_')) {
        syncControls();
        renderWidget();
      }
    });

    window.addEventListener('spark-new-tab', event => {
      if (event.detail?.labels) labels = event.detail.labels;
      const labelInput = $('alarm-label-input');
      if (labelInput) {
        labelInput.placeholder = text('timerAlarmLabelPlaceholder');
        labelInput.setAttribute('aria-label', text('timerAlarmLabelPlaceholder'));
      }
      renderWidget();
    });
  }

  function init() {
    bindEvents();
    syncControls();
    const state = loadState();
    syncTimerInputsFromMs(state.timer.totalMs);
    renderWidget();
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
  } else {
    init();
  }

  window.__sparkTimer = { getConfig, loadState, renderWidget, formatCountdown, formatStopwatch, checkTriggers };
})();
