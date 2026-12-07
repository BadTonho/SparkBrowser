// Customize new tab > Clock: in the centered panel, when the window leaves room at its right, the live preview moves
// to a floating column beside the panel (#clock-preview-side). clock.js still fills it: it finds the preview by id
// wherever it is. clock-settings.css decides when the column shows, and slides it out from under the panel when the
// Clock page opens and back under it when the page is left. The panel itself does not move.
(() => {
  // The centered panel's width (settings-layout.css: min(1200px, 100vw - 48px)) and the room the column needs at its
  // right (320px wide, 16px away, and a little margin to the window's edge).
  const panelWidth = width => Math.min(1200, width - 48);
  const COLUMN_ROOM = 320 + 16 + 4;
  // How long the column takes to slide (clock-settings.css), plus a little margin.
  const MOTION_MS = 380;
  const $ = id => (typeof document !== 'undefined' && typeof document.getElementById === 'function' ? document.getElementById(id) : null);
  const log = (context, error) => window.__sparkLogIgnored?.(new Error(`Clock preview column: ${context}: ${error?.message ?? error}`, { cause: error }));
  let home = null;
  let motionTimer = 0;

  function place() {
    const panel = $('settings-panel'), side = $('clock-preview-side'), pane = $('clock-preview-pane');
    if (!panel || !side || !pane) return;
    if (!home && pane.parentNode !== side) home = { parent: pane.parentNode, next: pane.nextSibling };
    const width = window.innerWidth ?? 0;
    const beside = panel.dataset?.layout === 'center' && (width - panelWidth(width)) / 2 >= COLUMN_ROOM;
    try {
      if (beside && pane.parentNode !== side) side.appendChild(pane);
      else if (!beside && home && pane.parentNode !== home.parent) home.parent.insertBefore(pane, home.next);
    } catch (error) {
      log(`moving the preview ${beside ? 'beside the panel' : 'back into it'}`, error);
    }
  }

  // While the Clock page opens or closes the panel lets the column show outside its box, so it can slide back.
  function moving() {
    const panel = $('settings-panel');
    if (!panel?.dataset) return;
    panel.dataset.sideMotion = 'clock';
    clearTimeout(motionTimer);
    motionTimer = setTimeout(() => { if (panel.dataset.sideMotion === 'clock') delete panel.dataset.sideMotion; }, MOTION_MS);
  }

  function init() {
    place();
    window.addEventListener('resize', place);
    if (typeof MutationObserver !== 'function') return;
    const panel = $('settings-panel');
    if (panel) new MutationObserver(place).observe(panel, { attributes: true, attributeFilter: ['data-layout'] });
    // The page opening or closing, or the clock being turned on or off (its options show or hide).
    const watched = ['clock-section', 'clock-options'].map($).filter(Boolean);
    const observer = new MutationObserver(moving);
    for (const node of watched) observer.observe(node, { attributes: true, attributeFilter: ['hidden'] });
  }
  if (typeof document !== 'undefined') {
    if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init);
    else init();
  }
})();
