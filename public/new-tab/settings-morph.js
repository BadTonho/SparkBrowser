// Customize new tab: the category card grows into its page and shrinks back into the card (View Transitions).
// The card and the page share one transition name, and so do the card's label and the panel title, so the browser
// moves and resizes one into the other; the rest of the menu shrinks away. widgets.js calls this when a card is
// clicked or Back is pressed; when it returns false (no View Transitions, reduced motion, an element missing)
// widgets.js switches the view itself with the plain slide and cascade of widgets.css.
(() => {
  'use strict';
  const reduceMotion = matchMedia('(prefers-reduced-motion: reduce)');
  const log = (context, error) =>
    window.__sparkLogIgnored?.(new Error(`Customize new tab card transition, ${context}: ${error?.message ?? error}`, { cause: error }));
  const named = [];
  let running = null;
  let current = null;

  function name(element, value) {
    if (!element) return;
    element.style.viewTransitionName = value;
    named.push(element);
  }
  function clearNames() {
    while (named.length) named.pop().style.viewTransitionName = '';
  }

  window.__sparkSettingsMorph = ({ direction, category, update }) => {
    if (typeof document.startViewTransition !== 'function' || reduceMotion.matches) return false;
    if ((direction !== 'forward' && direction !== 'back') || !category) return false;
    const card = document.getElementById(`menu-item-${category}`);
    const label = card?.querySelector('.menu-item-label');
    const page = document.getElementById(`${category}-section`);
    const menu = document.getElementById('settings-main-view');
    const title = document.getElementById('settings-heading');
    if (!card || !label || !page || !menu || !title) return false;

    // A click during a transition finishes the previous one at once.
    running?.skipTransition();
    const root = document.documentElement;
    const forward = direction === 'forward';
    // The card (with the menu around it) on the menu side, the page and the panel title on the other.
    const mark = menuSide => {
      clearNames();
      if (menuSide) {
        name(card, 'spark-settings-card');
        name(label, 'spark-settings-title');
        name(menu, 'spark-settings-menu');
      } else {
        name(page, 'spark-settings-card');
        name(title, 'spark-settings-title');
      }
    };

    const token = {};
    current = token;
    root.dataset.settingsMorph = direction;
    mark(forward);
    let transition;
    try {
      transition = document.startViewTransition(() => {
        update();
        // An interrupted transition still runs its update; it must not rename the elements of the next one.
        if (current === token) mark(!forward);
      });
    } catch (error) {
      log('start', error);
      clearNames();
      delete root.dataset.settingsMorph;
      update();
      return true;
    }
    running = transition;
    // Skipped transitions reject these promises on purpose; anything else is logged.
    transition.ready.catch(error => { if (error?.name !== 'AbortError') log('ready', error); });
    transition.finished
      .catch(error => log('finish', error))
      .finally(() => {
        if (current !== token) return;
        current = null;
        running = null;
        clearNames();
        delete root.dataset.settingsMorph;
      });
    return true;
  };
})();
