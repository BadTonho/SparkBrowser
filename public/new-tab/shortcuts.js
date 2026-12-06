// Customize new tab > Shortcuts: whether the search bar shows, kept per device in localStorage like the clock
// preferences. The X of the arrange screen turns it off through this switch.
(() => {
  const KEY = 'spark_search_enabled';
  const form = document.getElementById('search-form'), toggle = document.getElementById('search-enabled');
  if (!form || !toggle) return;
  const read = () => {
    try { return localStorage.getItem(KEY) !== 'false'; } catch (error) { window.__sparkLogIgnored?.(error); return true; }
  };
  const show = () => { const on = read(); toggle.checked = on; form.hidden = !on; };
  toggle.addEventListener('change', () => {
    try { localStorage.setItem(KEY, toggle.checked ? 'true' : 'false'); } catch (error) { window.__sparkLogIgnored?.(error); }
    show();
  });
  // Another new tab changed it.
  window.addEventListener('storage', event => { if (event.key === KEY) show(); });
  show();
})();

// Customize new tab > Shortcuts: what the cards below the search show, kept per device in localStorage like
// the clock preferences. page.js draws the cards and reads the same key.
(() => {
  const KEY = 'spark_shortcuts_source';
  const VALUES = ['history', 'favorites', 'off'];
  const select = document.getElementById('shortcuts-source');
  if (!select) return;
  const read = () => {
    try {
      const saved = localStorage.getItem(KEY);
      return VALUES.includes(saved) ? saved : VALUES[0];
    } catch (error) { window.__sparkLogIgnored?.(error); return VALUES[0]; }
  };
  const show = () => {
    select.value = read();
    window.__sparkChoicePickers?.sync();
  };
  select.addEventListener('change', () => {
    try { localStorage.setItem(KEY, VALUES.includes(select.value) ? select.value : VALUES[0]); } catch (error) { window.__sparkLogIgnored?.(error); }
    window.dispatchEvent(new CustomEvent('spark-shortcuts-updated'));
  });
  // Another new tab changed the choice.
  window.addEventListener('storage', event => { if (event.key === KEY) show(); });
  show();
})();
