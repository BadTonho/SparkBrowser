// The "PC usage" widget: how busy the whole computer is. The processor and the video card are bars, the memory is a
// ring, and the disk and the network are small graphs of the last minute. The numbers come from Spark (the page
// only asks, through the widgets bridge, while it is visible and the widget is on); nothing leaves the computer.
(() => {
  if (typeof document === 'undefined' || typeof window === 'undefined') return;
  const $ = id => document.getElementById(id);
  const ENABLED_KEY = 'spark_sysusage_enabled';
  const POSITION_KEY = 'spark_sysusage_position';
  /** Readings kept for the graphs: one minute at the usual pace. */
  const HISTORY = 30;
  const EVERY_MS = 2000;
  /** At the ultra performance level the widget asks less often. */
  const ULTRA_EVERY_MS = 5000;

  let labels = {};
  let timer = 0;
  let waiting = false;
  let history = { diskRead: [], diskWrite: [], netDown: [], netUp: [] };
  let failed = false;

  const text = (key, values = {}) => {
    let value = labels[`newtab.widgets.${key}`] ?? key;
    for (const [name, replacement] of Object.entries(values)) value = value.replace(`{${name}}`, replacement);
    return value;
  };
  const getStorage = (key, fallback) => {
    try { return localStorage.getItem(key) ?? fallback; } catch (error) { window.__sparkLogIgnored?.(error); return fallback; }
  };
  const setStorage = (key, value) => {
    try { localStorage.setItem(key, value); } catch (error) { window.__sparkLogIgnored?.(error); }
  };
  const config = () => ({
    enabled: getStorage(ENABLED_KEY, 'false') === 'true',
    position: getStorage(POSITION_KEY, 'right') === 'left' ? 'left' : 'right',
  });

  // ---- numbers as people read them ----
  const locale = () => (document.documentElement?.lang || undefined);
  const number = (value, digits) => new Intl.NumberFormat(locale(), { maximumFractionDigits: digits, minimumFractionDigits: digits }).format(value);
  function bytes(value) {
    const units = ['B', 'KB', 'MB', 'GB', 'TB'];
    let size = Math.max(0, Number(value) || 0), unit = 0;
    while (size >= 1024 && unit < units.length - 1) { size /= 1024; unit += 1; }
    return `${number(size, unit === 0 || size >= 100 ? 0 : 1)} ${units[unit]}`;
  }
  const speed = value => `${bytes(value)}/s`;
  const percent = value => `${Math.round(Math.min(100, Math.max(0, Number(value) || 0)))}%`;
  window.__sparkSystemUsageFormat = { bytes, speed, percent };

  // ---- drawing ----
  function setBar(id, value) {
    const bar = $(`sysusage-${id}-bar`), fill = $(`sysusage-${id}-fill`), shown = $(`sysusage-${id}-value`);
    const known = typeof value === 'number' && Number.isFinite(value);
    if (shown) shown.textContent = known ? percent(value) : '—';
    if (fill?.style) fill.style.width = known ? percent(value) : '0%';
    if (bar) {
      if (known) bar.setAttribute('aria-valuenow', String(Math.round(value)));
      else bar.removeAttribute?.('aria-valuenow');
      bar.setAttribute('aria-label', text(id === 'cpu' ? 'sysusageCpu' : 'sysusageGpu'));
    }
  }
  /** Points of a graph line, scaled to the highest value of both lines so they can be compared. */
  function points(values, top) {
    if (!values.length) return '';
    const step = 100 / (HISTORY - 1);
    const start = HISTORY - values.length;
    return values.map((value, index) => `${((start + index) * step).toFixed(1)},${(32 - (top > 0 ? value / top : 0) * 30 - 1).toFixed(1)}`).join(' ');
  }
  function drawGraph(id, a, b, listA, listB) {
    const top = Math.max(1, ...listA, ...listB);
    $(`sysusage-${id}-${a}-line`)?.setAttribute('points', points(listA, top));
    $(`sysusage-${id}-${b}-line`)?.setAttribute('points', points(listB, top));
    const last = list => (list.length ? speed(list[list.length - 1]) : '—');
    const first = $(`sysusage-${id}-${a}`), second = $(`sysusage-${id}-${b}`);
    if (first) first.textContent = last(listA);
    if (second) second.textContent = last(listB);
  }
  function remember(list, value) {
    list.push(Math.max(0, Number(value) || 0));
    if (list.length > HISTORY) list.splice(0, list.length - HISTORY);
  }

  function draw(usage) {
    const message = $('sysusage-message');
    if (message) { message.hidden = true; message.textContent = ''; }
    setBar('cpu', usage.cpu_percent);
    setBar('gpu', usage.gpu_percent ?? null);
    const gpuNote = $('sysusage-gpu-note');
    if (gpuNote) {
      gpuNote.textContent = usage.gpu_percent == null
        ? text('sysusageUnavailable')
        : usage.gpu_memory_used != null && usage.gpu_memory_total
          ? text('sysusageVram', { used: bytes(usage.gpu_memory_used), total: bytes(usage.gpu_memory_total) })
          : usage.gpu_name ?? '';
      gpuNote.title = usage.gpu_name ?? '';
    }
    const total = Number(usage.memory_total) || 0;
    const share = total > 0 ? Math.min(100, (Number(usage.memory_used) || 0) / total * 100) : 0;
    $('sysusage-memory-arc')?.setAttribute('stroke-dasharray', `${share.toFixed(1)} 100`);
    const memoryValue = $('sysusage-memory-value');
    if (memoryValue) memoryValue.textContent = total > 0 ? percent(share) : '—';
    const memoryNote = $('sysusage-memory-note');
    if (memoryNote) memoryNote.textContent = total > 0 ? `${bytes(usage.memory_used)} / ${bytes(total)}` : '';
    $('sysusage-memory')?.setAttribute('aria-label', `${text('sysusageMemory')}: ${memoryValue?.textContent ?? ''}`);
    remember(history.diskRead, usage.disk_read_bps);
    remember(history.diskWrite, usage.disk_write_bps);
    remember(history.netDown, usage.net_down_bps);
    remember(history.netUp, usage.net_up_bps);
    drawGraph('disk', 'read', 'write', history.diskRead, history.diskWrite);
    drawGraph('net', 'down', 'up', history.netDown, history.netUp);
    const diskNote = $('sysusage-disk-note');
    if (diskNote) diskNote.textContent = usage.disk_free != null && usage.disk_total
      ? text('sysusageFree', { free: bytes(usage.disk_free), total: bytes(usage.disk_total) })
      : '';
  }

  function showError() {
    const message = $('sysusage-message');
    if (message) { message.hidden = false; message.textContent = text('sysusageError'); }
  }

  // ---- asking ----
  const active = () => config().enabled && document.visibilityState !== 'hidden';
  const pace = () => (window.__sparkPerformanceLevel?.() === 'ultra' ? ULTRA_EVERY_MS : EVERY_MS);
  function ask() {
    timer = 0;
    if (!active()) return;
    // One question at a time: a slow answer is waited for instead of piling up more.
    if (!waiting) {
      waiting = true;
      window.dispatchEvent(new CustomEvent('spark-new-tab-action', { detail: { action: 'widgets', operation: 'system_usage_read', data: {} } }));
    }
    timer = window.setTimeout(ask, pace());
  }
  function restart() {
    if (timer) window.clearTimeout(timer);
    timer = 0;
    if (active()) ask();
  }

  function place({ position }) {
    const widget = $('sysusage-widget');
    const host = $(position === 'left' ? 'widgets-left' : 'widgets-right');
    if (widget && host && widget.parentNode !== host) host.appendChild(widget);
  }
  function syncControls() {
    const current = config();
    const enabled = $('sysusage-enabled'), options = $('sysusage-options'), position = $('sysusage-position');
    if (enabled) enabled.checked = current.enabled;
    if (options) options.hidden = !current.enabled;
    if (position) position.value = current.position;
  }
  function render() {
    const current = config();
    const widget = $('sysusage-widget');
    if (!widget) return;
    place(current);
    widget.hidden = !current.enabled;
    window.__sparkSyncWidgetsVisibility?.();
    restart();
  }

  window.addEventListener('spark-new-tab-widgets', event => {
    const detail = event.detail ?? {};
    if (detail.operation !== 'system_usage_read') return;
    waiting = false;
    if (detail.system_usage && typeof detail.system_usage === 'object') { failed = false; draw(detail.system_usage); }
    else if (detail.action_error) { failed = true; showError(); }
  });
  window.addEventListener('spark-new-tab', event => {
    labels = event.detail?.labels || labels;
    render();
  });
  // A hidden page asks nothing; the graphs start over when it is shown again, so they never join two moments.
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'hidden') {
      history = { diskRead: [], diskWrite: [], netDown: [], netUp: [] };
      waiting = false;
    }
    restart();
  });
  window.addEventListener('spark-performance-mode', restart);
  window.addEventListener('storage', event => {
    if (event.key === ENABLED_KEY || event.key === POSITION_KEY) { syncControls(); render(); }
  });

  function init() {
    $('sysusage-enabled')?.addEventListener('change', event => {
      setStorage(ENABLED_KEY, event.target.checked ? 'true' : 'false');
      syncControls();
      render();
    });
    $('sysusage-position')?.addEventListener('change', event => {
      setStorage(POSITION_KEY, event.target.value === 'left' ? 'left' : 'right');
      render();
    });
    syncControls();
    render();
  }
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init);
  else init();
})();
