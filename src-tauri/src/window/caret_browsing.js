(() => {
  // Spark's caret browsing on Windows: WebView2 no longer acts on F7 and offers no way to switch its
  // own mode on, so this script moves the selection with the keyboard and draws the caret. Linux uses
  // WebKitGTK's native setting and never receives it.
  //
  // It runs in every frame. Only the top frame can be switched by the browser, with the channel token;
  // it passes the state down, one frame level at a time. Those messages carry no secret: the most a
  // page can do by faking one is turn the caret on or off inside its own frames.
  const secret = __CARET_TOKEN__;

  const apply = Reflect.apply;
  const describe = Object.getOwnPropertyDescriptor;
  const define = Object.defineProperty;
  const listen = EventTarget.prototype.addEventListener;
  const on = (target, type, handler, options) => apply(listen, target, [type, handler, options]);
  const read = (proto, name) => { const get = describe(proto, name).get; return value => apply(get, value, []); };
  const keyOf = read(KeyboardEvent.prototype, 'key');
  const ctrlOf = read(KeyboardEvent.prototype, 'ctrlKey');
  const altOf = read(KeyboardEvent.prototype, 'altKey');
  const shiftOf = read(KeyboardEvent.prototype, 'shiftKey');
  const metaOf = read(KeyboardEvent.prototype, 'metaKey');
  const prevented = read(Event.prototype, 'defaultPrevented');
  const sourceOf = read(MessageEvent.prototype, 'source');
  const dataOf = read(MessageEvent.prototype, 'data');
  const buttonOf = read(MouseEvent.prototype, 'button');
  const xOf = read(MouseEvent.prototype, 'clientX');
  const yOf = read(MouseEvent.prototype, 'clientY');
  const later = window.setTimeout;
  const preventDefault = Event.prototype.preventDefault;
  const stopImmediate = Event.prototype.stopImmediatePropagation;
  const frameCount = describe(window, 'length')?.get;
  const isTop = window.top === window;
  const parentWindow = window.parent;

  const MESSAGE = 'sparkCaretBrowsing';
  // Controls that use the arrow keys themselves keep them.
  const OWN_KEYS = 'input,textarea,select,audio,video,iframe,frame,[role=application],[role=combobox],' +
    '[role=grid],[role=listbox],[role=menu],[role=menubar],[role=radiogroup],[role=slider],' +
    '[role=spinbutton],[role=tablist],[role=textbox],[role=tree]';
  const MOVES = {
    ArrowLeft: ['left', 'character', 'word'],
    ArrowRight: ['right', 'character', 'word'],
    ArrowUp: ['backward', 'line', 'paragraph'],
    ArrowDown: ['forward', 'line', 'paragraph'],
    Home: ['backward', 'lineboundary', 'documentboundary'],
    End: ['forward', 'lineboundary', 'documentboundary'],
  };
  // A very large page must not stall while looking for somewhere to put the first caret.
  const SEARCH_LIMIT = 4000;

  let enabled = false;
  let mark = null;
  let blink = null;
  let frameRequested = false;
  let focusedLink = null;

  const elementOf = node => (node && node.nodeType === Node.ELEMENT_NODE ? node : node?.parentElement ?? null);

  function deepActiveElement() {
    let active = document.activeElement;
    while (active?.shadowRoot?.activeElement) active = active.shadowRoot.activeElement;
    return active;
  }

  function isEditable(node) {
    const element = elementOf(node);
    return document.designMode === 'on' || !!element?.isContentEditable;
  }

  function keepsKeys(element) {
    return !!element && (isEditable(element) || !!element.closest?.(OWN_KEYS));
  }

  /** Only the frame the person is working in shows a caret. */
  function isActiveFrame() {
    const tag = document.activeElement?.localName;
    return document.hasFocus() && tag !== 'iframe' && tag !== 'frame';
  }

  /** Puts the caret at the start of the first text in view. */
  function placeCaret() {
    const selection = window.getSelection();
    if (!selection || !document.body) return false;
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    const range = document.createRange();
    for (let seen = 0, node = walker.nextNode(); node && seen < SEARCH_LIMIT; seen += 1, node = walker.nextNode()) {
      const start = node.data.search(/\S/);
      const parent = node.parentElement;
      if (start < 0 || !parent || parent.closest('script,style,noscript') || keepsKeys(parent)) continue;
      range.setStart(node, start);
      range.setEnd(node, start + 1);
      const rect = range.getClientRects()[0];
      if (!rect || !rect.width || rect.bottom <= 0 || rect.top >= window.innerHeight) continue;
      if (getComputedStyle(parent).visibility !== 'visible') continue;
      selection.collapse(node, start);
      return true;
    }
    return false;
  }

  /** Where the moving end of the selection is, in viewport coordinates. */
  function caretRect() {
    const selection = window.getSelection();
    const node = selection?.focusNode;
    if (!node?.isConnected) return null;
    const offset = selection.focusOffset;
    const range = document.createRange();
    range.setStart(node, offset);
    range.collapse(true);
    const collapsed = range.getClientRects()[0];
    if (collapsed?.height) return { left: collapsed.left, top: collapsed.top, height: collapsed.height };
    // Some positions have no box of their own: take the edge of the neighbouring character or element.
    if (node.nodeType === Node.TEXT_NODE && node.length) {
      const after = offset < node.length;
      range.setStart(node, after ? offset : offset - 1);
      range.setEnd(node, after ? offset + 1 : offset);
      const rect = range.getClientRects()[0];
      return rect?.height ? { left: after ? rect.left : rect.right, top: rect.top, height: rect.height } : null;
    }
    return node.nodeType === Node.ELEMENT_NODE ? boundaryRect(range, node, offset) : null;
  }

  /** Between two blocks: the start of what comes next, else the end of what came before. */
  function boundaryRect(range, node, offset) {
    const edge = (child, after) => {
      range.selectNode(child);
      const rects = range.getClientRects();
      const rect = rects[after ? rects.length - 1 : 0];
      return rect?.height
        ? { left: after ? rect.right : rect.left, top: rect.top, height: Math.min(rect.height, 24) } : null;
    };
    const children = node.childNodes;
    const drawn = child => child !== mark;
    for (let i = offset; i < children.length; i++) {
      const found = drawn(children[i]) && edge(children[i], false);
      if (found) return found;
    }
    for (let i = offset - 1; i >= 0; i--) {
      const found = drawn(children[i]) && edge(children[i], true);
      if (found) return found;
    }
    const box = node.getBoundingClientRect();
    return box.height ? { left: box.left, top: box.top, height: Math.min(box.height, 24) } : null;
  }

  function removeMark() {
    blink?.cancel();
    mark?.remove();
    blink = null;
    mark = null;
  }

  // Styles go through the style object, which a page's content security policy does not block.
  const style = (name, value) => mark.style.setProperty(name, value, 'important');

  function draw() {
    frameRequested = false;
    const focusNode = enabled ? window.getSelection()?.focusNode : null;
    // Editable fields show the engine's own caret.
    const rect = focusNode && isActiveFrame() && !keepsKeys(deepActiveElement()) && !isEditable(focusNode)
      ? caretRect() : null;
    if (!rect || !(document.documentElement instanceof HTMLElement)) { removeMark(); return; }
    if (!mark?.isConnected) {
      removeMark();
      mark = document.createElement('spark-caret');
      mark.setAttribute('aria-hidden', 'true');
      for (const [name, value] of [
        ['all', 'initial'], ['position', 'fixed'], ['display', 'block'], ['width', '2px'],
        ['pointer-events', 'none'], ['user-select', 'none'], ['z-index', '2147483647'],
      ]) style(name, value);
      document.documentElement.append(mark);
      if (!window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
        blink = mark.animate(
          [{ opacity: 1 }, { opacity: 1, offset: 0.5 }, { opacity: 0, offset: 0.5 }, { opacity: 0 }],
          { duration: 1060, iterations: Infinity },
        );
      }
    }
    style('left', `${rect.left - 1}px`);
    style('top', `${rect.top}px`);
    style('height', `${rect.height}px`);
    // The colour of the text around it stays visible on light and dark pages.
    style('background-color', getComputedStyle(elementOf(focusNode) ?? document.documentElement).color);
  }

  function schedule() {
    if ((!enabled && !mark) || frameRequested) return;
    frameRequested = true;
    window.requestAnimationFrame(draw);
  }

  function reveal() {
    const outside = rect => rect && (rect.top < 0 || rect.top + rect.height > window.innerHeight ||
      rect.left < 0 || rect.left > window.innerWidth);
    if (!outside(caretRect())) return;
    // First through the scrolling boxes around the text, then the page for what is still out of view.
    elementOf(window.getSelection().focusNode)?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    const rect = caretRect();
    if (!outside(rect)) return;
    window.scrollBy({
      left: rect.left < 0 || rect.left > window.innerWidth ? rect.left - window.innerWidth / 2 : 0,
      top: rect.top < 0 || rect.top + rect.height > window.innerHeight ? rect.top - window.innerHeight / 2 : 0,
      behavior: 'instant',
    });
  }

  /** A link the caret enters takes the focus, so Enter opens it. */
  function followLink() {
    const link = elementOf(window.getSelection()?.focusNode)?.closest('a[href]') ?? null;
    if (link) {
      if (document.activeElement !== link) link.focus({ preventScroll: true });
    } else if (focusedLink && document.activeElement === focusedLink) {
      focusedLink.blur();
    }
    focusedLink = link;
  }

  function broadcast() {
    const count = frameCount ? apply(frameCount, window, []) : 0;
    for (let i = 0; i < count; i++) window[i]?.postMessage({ [MESSAGE]: 'state', enabled }, '*');
  }

  function setEnabled(value) {
    const turningOn = value && !enabled;
    enabled = value;
    broadcast();
    if (turningOn && isActiveFrame() && !keepsKeys(deepActiveElement()) && !window.getSelection()?.rangeCount) {
      placeCaret();
    }
    if (enabled) schedule();
    else removeMark();
  }

  function isChildFrame(source) {
    const count = frameCount ? apply(frameCount, window, []) : 0;
    for (let i = 0; i < count; i++) if (window[i] === source) return true;
    return false;
  }

  on(window, 'message', (event) => {
    const data = dataOf(event);
    const kind = data && typeof data === 'object' ? data[MESSAGE] : undefined;
    if (kind !== 'state' && kind !== 'hello') return;
    const source = sourceOf(event);
    if (kind === 'state' && !isTop && source === parentWindow) {
      apply(stopImmediate, event, []);
      setEnabled(data.enabled === true);
    } else if (kind === 'hello' && source && isChildFrame(source)) {
      apply(stopImmediate, event, []);
      source.postMessage({ [MESSAGE]: 'state', enabled }, '*');
    }
  }, true);

  // After the page's own handlers on the way up: a page that takes a key for itself keeps it.
  on(window, 'keydown', (event) => {
    if (!enabled || event.isTrusted !== true || prevented(event) || altOf(event) || metaOf(event)) return;
    const move = MOVES[keyOf(event)];
    if (!move || keepsKeys(deepActiveElement())) return;
    const selection = window.getSelection();
    if (!selection) return;
    if (!selection.rangeCount) {
      if (placeCaret()) apply(preventDefault, event, []);
      return;
    }
    apply(preventDefault, event, []);
    const extend = shiftOf(event);
    const from = selection.focusNode;
    const fromOffset = selection.focusOffset;
    selection.modify(extend ? 'extend' : 'move', move[0], ctrlOf(event) ? move[2] : move[1]);
    // Past the last line the engine can step outside the page's content: stay where the caret was.
    if (!extend && (selection.focusNode === document.documentElement || selection.focusNode === mark)) {
      selection.collapse(from, fromOffset);
    }
    reveal();
    if (!extend) followLink();
    if (blink) blink.currentTime = 0;
    schedule();
  });

  // A click on text that was already selected leaves no caret behind outside the engine's own caret
  // mode: put it where the person clicked, once the engine has finished with the click.
  on(window, 'mouseup', (event) => {
    if (!enabled || event.isTrusted !== true || buttonOf(event) !== 0) return;
    const x = xOf(event), y = yOf(event);
    apply(later, window, [() => {
      const selection = window.getSelection();
      if (!selection || selection.rangeCount || keepsKeys(deepActiveElement())) return;
      const at = document.caretRangeFromPoint(x, y);
      const element = elementOf(at?.startContainer);
      if (element && !keepsKeys(element) && !element.closest('button')) selection.collapse(at.startContainer, at.startOffset);
    }, 0]);
  }, true);

  on(document, 'selectionchange', schedule);
  for (const type of ['focus', 'blur', 'resize']) on(window, type, schedule, true);
  on(document, 'scroll', schedule, { capture: true, passive: true });

  if (isTop) {
    define(window, '__sparkSetCaretBrowsing', {
      configurable: false,
      enumerable: false,
      writable: false,
      value: (token, value) => { if (token === secret) setEnabled(value === true); },
    });
  } else {
    const hello = () => parentWindow.postMessage({ [MESSAGE]: 'hello' }, '*');
    on(window, 'pageshow', hello);
    hello();
  }
})();
