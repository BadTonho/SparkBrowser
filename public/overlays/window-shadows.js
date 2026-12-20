// Standalone pages do not load the Svelte stores. They share the profile's storage.
(() => {
  const key = 'spark_pip_window_shadow';
  function refresh() {
    let enabled = false;
    try {
      enabled = localStorage.getItem(key) === 'true';
    } catch (error) {
      if (window.__sparkLogIgnored) window.__sparkLogIgnored(error);
      else console.warn('Could not read window shadows in Spark overlay', error);
    }
    document.documentElement.dataset.windowShadows = enabled ? 'on' : 'off';
  }
  window.addEventListener('storage', event => {
    if (event.key === null || event.key === key) refresh();
  });
  refresh();
})();
