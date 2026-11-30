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
