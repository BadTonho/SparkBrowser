// Customize new tab > Wallpaper > Background media > Wallpaper Engine: in the centered panel, on a window wide
// enough, the search and the grid of wallpapers move to a column beside the panel (#wallpaper-engine-side).
// system-wallpaper.js still drives them: it finds them by id wherever they are. system-wallpaper.css decides
// when the column shows.
(() => {
  // The panel stays centered with the column on its right: below this it would be too narrow (about 780px).
  const MIN_WIDTH = 1540;
  const $ = id => (typeof document !== 'undefined' && typeof document.getElementById === 'function' ? document.getElementById(id) : null);
  let home = null;

  function place() {
    const panel = $('settings-panel'), side = $('wallpaper-engine-side'), picker = $('wallpaper-engine-picker');
    if (!panel || !side || !picker) return;
    if (!home && picker.parentNode !== side) home = { parent: picker.parentNode, next: picker.nextSibling };
    const beside = panel.dataset?.layout === 'center' && (window.innerWidth ?? 0) >= MIN_WIDTH;
    try {
      if (beside && picker.parentNode !== side) side.appendChild(picker);
      else if (!beside && home && picker.parentNode !== home.parent) {
        home.parent.insertBefore(picker, home.next);
        // In the column it was kept drawn whatever the source; back in the panel it shows only for Wallpaper Engine.
        picker.hidden = !document.querySelector?.('input[name="wallpaper-source"][value="engine"]')?.checked;
      }
    } catch (error) {
      window.__sparkLogIgnored?.(new Error(`Wallpaper Engine picker: move ${beside ? 'beside the panel' : 'back into it'}: ${error?.message ?? error}`, { cause: error }));
    }
  }

  function init() {
    place();
    window.addEventListener('resize', place);
    const panel = $('settings-panel');
    if (panel && typeof MutationObserver === 'function') {
      new MutationObserver(place).observe(panel, { attributes: true, attributeFilter: ['data-layout'] });
    }
  }
  if (typeof document !== 'undefined') {
    if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init);
    else init();
  }
})();
