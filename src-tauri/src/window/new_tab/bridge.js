(() => {
  if (location.href !== __NEW_TAB_URL__ || window.top !== window) return;
  window.__sparkNewTabId = __NEW_TAB_ID__;
  const token = __NEW_TAB_TOKEN__, documentId = crypto.randomUUID();
  let sequence = 0, request = 0;
  let widgetsRequest = 0, widgetsVersion = -1;
  const widgetRequests = new Map();
  let audioSubscribed = false, audioGeneration = -1, audioSequence = -1;
  const send = (action, values = {}) => {
    const params = new URLSearchParams({ token, document: documentId, sequence: String(++sequence), ...values });
    const url = `spark-internal://new-tab/${action}?${params}`;
    if (window.__sparkPostContent) window.__sparkPostContent(url);
    else location.href = url;
  };
  window.__sparkRefreshNewTab = () => send('read', { request: String(++request) });
  // Spark asks to focus the search only in its first reply to a page. A refresh sent before that reply
  // arrives makes the page drop it, so its request for focus is kept for the reply the page waits for.
  let focusPending = false;
  window.__sparkNewTabReply = (id, number, payload) => {
    if (id !== documentId || location.href !== __NEW_TAB_URL__) return;
    if (number !== request) { if (number < request && payload?.autofocus === true) focusPending = true; return; }
    if (focusPending && payload && typeof payload === 'object') { payload.autofocus = true; focusPending = false; }
    window.dispatchEvent(new CustomEvent('spark-new-tab', { detail: payload }));
    if (document.querySelector?.('#widget-settings')) window.__sparkRefreshWidgets();
  };
  const widgets = (operation, data = {}) => {
    if (operation === 'audio_subscribe') audioSubscribed = true;
    if (operation === 'audio_unsubscribe') audioSubscribed = false;
    const number = ++widgetsRequest;
    widgetRequests.set(operation, number);
    send('widgets', { operation, data: JSON.stringify(data), request: String(number) });
  };
  window.__sparkRefreshWidgets = () => widgets('read');
  // Replies carry the page's own request number; the page drops the ones it no longer waits for.
  window.__sparkSuggestReply = (id, payload) => {
    if (id !== documentId || location.href !== __NEW_TAB_URL__) return;
    window.dispatchEvent(new CustomEvent('spark-new-tab-suggestions', { detail: payload }));
  };
  window.__sparkAudioFrame = (id, payload) => {
    if (id !== documentId || location.href !== __NEW_TAB_URL__ || !audioSubscribed) return;
    if (!Number.isSafeInteger(payload.generation) || !Number.isSafeInteger(payload.sequence)
        || payload.generation < audioGeneration || (payload.generation === audioGeneration && payload.sequence <= audioSequence)) return;
    if (!Array.isArray(payload.bands) || payload.bands.length !== 32 || payload.bands.some(v => !Number.isFinite(v) || v < 0 || v > 1)) return;
    audioGeneration = payload.generation; audioSequence = payload.sequence;
    window.dispatchEvent(new CustomEvent('spark-audio-frame', { detail: payload }));
  };
  // Spark tells a page that follows the desktop wallpaper that it changed.
  window.__sparkSystemWallpaper = (id, payload) => {
    if (id !== documentId || location.href !== __NEW_TAB_URL__ || !payload || typeof payload !== 'object') return;
    window.dispatchEvent(new CustomEvent('spark-system-wallpaper', { detail: payload }));
  };
  const WALLPAPER_OPERATIONS = new Set(['system_wallpaper_follow', 'wallpaper_engine_select', 'wallpaper_engine_list']);
  window.__sparkWidgetsReply = (id, number, payload) => {
    if (id !== documentId || location.href !== __NEW_TAB_URL__ || ![...widgetRequests.values()].includes(number)) return;
    if (payload.version < widgetsVersion) {
      if (!WALLPAPER_OPERATIONS.has(payload.operation)) return;
      // An older snapshot must not overwrite newer widget settings, only deliver its own wallpaper reply.
      window.dispatchEvent(new CustomEvent('spark-new-tab-widgets', { detail: {
        operation: payload.operation,
        ...(payload.system_wallpaper !== undefined ? { system_wallpaper: payload.system_wallpaper } : {}),
        ...(payload.wallpaper_engine !== undefined ? { wallpaper_engine: payload.wallpaper_engine } : {}),
        ...(payload.wallpaper_engine_id !== undefined ? { wallpaper_engine_id: payload.wallpaper_engine_id } : {}),
        ...(payload.action_error !== undefined ? { action_error: payload.action_error } : {}),
        staleSnapshot: true,
      } }));
      return;
    }
    widgetsVersion = payload.version;
    window.dispatchEvent(new CustomEvent('spark-new-tab-widgets', { detail: payload }));
  };
  window.addEventListener('spark-new-tab-action', event => {
    const { action, input = '', site_key = '' } = event.detail;
    if (action === 'read') window.__sparkRefreshNewTab();
    else if (action === 'navigate') send('navigate', { input });
    else if (action === 'visit') send('visit', { input, site_key });
    else if (action === 'widgets') widgets(event.detail.operation, event.detail.data);
    else if (action === 'suggest' || action === 'terms') send(action, { input, request: String(event.detail.request) });
  });
  let errorsSent = 0;
  const reportError = (message, details, level) => {
    if (++errorsSent > (level ? 30 : 3)) return;
    send('error', { message: String(message).slice(0, 500), details: String(details ?? '').slice(0, 1500), ...(level ? { level } : {}) });
  };
  // Page scripts call this instead of an empty catch: the failure is ignored but logged as a warning.
  window.__sparkLogIgnored = error => reportError(`Ignored failure: ${error?.message ?? error}`, error?.stack, 'warning');
  window.addEventListener('error', event => reportError(event.message || 'Script error', `${event.filename || ''}:${event.lineno || 0}:${event.colno || 0}
${event.error?.stack ?? ''}`));
  window.addEventListener('unhandledrejection', event => reportError(`Unhandled rejection: ${event.reason?.message ?? event.reason}`, event.reason?.stack));
  document.addEventListener('DOMContentLoaded', () => window.__sparkRefreshNewTab(), { once: true });
  window.addEventListener('pageshow', event => { if (event.persisted) window.__sparkRefreshNewTab(); });
})();
