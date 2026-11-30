/** When a collapsed sidebar that holds the toolbar comes into view and goes away again.
 *  It opens when the pointer reaches it or the address bar is asked for, and closes shortly after the pointer
 *  leaves, unless something still needs it (`held`): then it is checked again until nothing does. */
export const PEEK_CLOSE_DELAY = 300;

/**
 * @param {{ show: () => void, hide: () => void, held: () => boolean, delay?: number,
 *   schedule?: (callback: () => void, delay: number) => unknown, cancel?: (timer: any) => void }} options
 */
export function createSidebarPeek({ show, hide, held, delay = PEEK_CLOSE_DELAY, schedule = setTimeout, cancel = clearTimeout }) {
  /** @type {unknown} */
  let timer;
  let inside = false;
  let open = false;

  const stopTimer = () => {
    if (timer !== undefined) cancel(timer);
    timer = undefined;
  };
  const close = () => {
    stopTimer();
    if (!open) return;
    open = false;
    hide();
  };
  const closeLater = () => {
    stopTimer();
    timer = schedule(() => {
      timer = undefined;
      if (inside) return;
      if (held()) closeLater();
      else close();
    }, delay);
  };
  const reveal = () => {
    stopTimer();
    if (open) return;
    open = true;
    show();
  };

  return {
    isOpen: () => open,
    enter() { inside = true; reveal(); },
    leave() { inside = false; if (open) closeLater(); },
    /** Asked for without the pointer (a shortcut or a panel of one of its buttons). */
    request() { reveal(); if (!inside) closeLater(); },
    /** Forgets everything, for when the sidebar is pinned open again or the toolbar leaves it. */
    reset() { inside = false; close(); },
  };
}
