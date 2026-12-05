(() => {
  // Autofill for the top frame of a page. It finds login, card and contact fields and tells the
  // browser when one is focused, where it is and which keys are pressed in it. It draws nothing: the
  // list and the "save this?" question are the browser's own surfaces over the page, where the page
  // can neither cover them nor click them. What is filled in comes from the browser after the person
  // picks an item there: this script never holds saved data beforehand.
  //
  // This script shares its JavaScript world with the page, which can replace any global or prototype
  // method. Everything that touches the channel token or decides what the browser is told is
  // therefore taken now, before any page script runs, and called through `apply`: a page that later
  // replaces `URLSearchParams`, `addEventListener` or an event getter gains nothing (it can neither
  // read the token nor call a handler itself). The same goes for what decides whether a field is
  // visible and how a value is written into it: a page that later replaces `getBoundingClientRect`,
  // `getComputedStyle`, `elementFromPoint` or the `value` setter cannot make a hidden field look
  // visible, nor see a value before it reaches the field.
  if (window.top !== window) return;
  const token = __AUTOFILL_TOKEN__;
  const entry = __AUTOFILL_FN__;
  const roles = __AUTOFILL_ROLES__;

  const apply = Reflect.apply;
  const describe = Object.getOwnPropertyDescriptor;
  const define = Object.defineProperty;
  const ownKeys = Object.keys;
  const stringify = JSON.stringify;
  const encode = encodeURIComponent;
  const send = window.__sparkPostContent;
  const getter = (proto, name) => describe(proto, name).get;
  const listen = EventTarget.prototype.addEventListener;
  const eventTarget = getter(Event.prototype, 'target');
  const eventKey = getter(KeyboardEvent.prototype, 'key');
  const preventDefault = Event.prototype.preventDefault;
  const activeElement = getter(Document.prototype, 'activeElement');
  const isConnected = getter(Node.prototype, 'isConnected');
  const parentOf = getter(Node.prototype, 'parentElement');
  const rectOf = Element.prototype.getBoundingClientRect;
  const rectLeft = getter(DOMRectReadOnly.prototype, 'left');
  const rectTop = getter(DOMRectReadOnly.prototype, 'top');
  const rectWidth = getter(DOMRectReadOnly.prototype, 'width');
  const rectHeight = getter(DOMRectReadOnly.prototype, 'height');
  const computedStyle = window.getComputedStyle;
  const styleValue = CSSStyleDeclaration.prototype.getPropertyValue;
  const pointHit = Document.prototype.elementFromPoint;
  const setInputValue = describe(HTMLInputElement.prototype, 'value').set;
  const setSelectValue = describe(HTMLSelectElement.prototype, 'value').set;
  const dispatch = EventTarget.prototype.dispatchEvent;
  const PageEvent = Event;
  /** A getter of the window itself, taken now; `fallback` if the engine has none. */
  function windowGetter(name, fallback) {
    const property = describe(window, name) || describe(Window.prototype, name);
    return property && typeof property.get === 'function' ? property.get : fallback;
  }
  const pixelRatio = windowGetter('devicePixelRatio', () => 1);
  const viewWidth = windowGetter('innerWidth', () => document.documentElement.clientWidth);
  const viewHeight = windowGetter('innerHeight', () => document.documentElement.clientHeight);

  const on = (target, type, handler, options) => apply(listen, target, [type, handler, options]);
  /** Only an event the browser created for a real action of the person. */
  function trusted(event) {
    try { apply(eventTarget, event, []); } catch { return false; }
    return event.isTrusted === true;
  }
  const targetOf = event => apply(eventTarget, event, []);
  const keyOf = event => apply(eventKey, event, []);
  const cancel = event => apply(preventDefault, event, []);

  const nonce = new Uint32Array(4); crypto.getRandomValues(nonce);
  const documentId = Array.from(nonce, n => n.toString(16).padStart(8, '0')).join('');
  let sequence = 0;
  let current = null;
  // What the browser said about its list: open, and whether an item is chosen with the arrow keys.
  let listOpen = false, listActive = false;

  /** The query is built by hand: only captured functions and string concatenation touch the token. */
  function post(path, params) {
    if (typeof send !== 'function') return;
    sequence += 1;
    let query = 'token=' + encode(token) + '&document=' + encode(documentId) + '&sequence=' + sequence;
    const names = ownKeys(params);
    for (let i = 0; i < names.length; i++) query += '&' + encode(names[i]) + '=' + encode('' + params[names[i]]);
    send('spark-internal://autofill/' + path + '?' + query);
  }

  /** Where an element is, in CSS pixels of the viewport, read only through captured functions. */
  function box(el) {
    const rect = apply(rectOf, el, []);
    const left = apply(rectLeft, rect, []), top = apply(rectTop, rect, []);
    const width = apply(rectWidth, rect, []), height = apply(rectHeight, rect, []);
    return { left, top, width, height, right: left + width, bottom: top + height };
  }
  const styleOf = (node, name) => apply(styleValue, apply(computedStyle, window, [node]), [name]);
  /** A field of a kind autofill handles that the person can see: big enough, inside the window, shown and opaque. */
  function usable(el) {
    if (!(el instanceof HTMLInputElement || el instanceof HTMLSelectElement) || el.disabled || el.readOnly) return false;
    const rect = box(el);
    if (!(rect.width >= 8 && rect.height >= 8)) return false;
    if (rect.right <= 0 || rect.bottom <= 0 || rect.left >= apply(viewWidth, window, []) || rect.top >= apply(viewHeight, window, [])) return false;
    if (styleOf(el, 'visibility') !== 'visible') return false;
    // Opacity multiplies down the tree: several half-transparent parents hide a field as well as one.
    let opacity = 1;
    for (let node = el; node && node.nodeType === 1; node = apply(parentOf, node, [])) {
      if (styleOf(node, 'display') === 'none') return false;
      const own = Number(styleOf(node, 'opacity'));
      opacity *= own >= 0 ? own : 1;
      if (opacity <= 0.1) return false;
    }
    return true;
  }
  /**
   * Whether the field itself is what shows at the middle of its visible part. Another element over
   * it (a cover, a field moved behind a picture) or a clip that cuts it away means the person does
   * not see it, so it must not receive data.
   */
  function uncovered(el) {
    const rect = box(el);
    const left = rect.left > 0 ? rect.left : 0, top = rect.top > 0 ? rect.top : 0;
    const width = apply(viewWidth, window, []), height = apply(viewHeight, window, []);
    const right = rect.right < width ? rect.right : width, bottom = rect.bottom < height ? rect.bottom : height;
    if (right <= left || bottom <= top) return false;
    return apply(pointHit, document, [(left + right) / 2, (top + bottom) / 2]) === el;
  }
  function info(el) {
    const label = el.labels && el.labels[0] ? el.labels[0].textContent : '';
    return {
      type: el instanceof HTMLSelectElement ? 'select' : el.type,
      autocomplete: el.getAttribute('autocomplete') || '',
      text: [el.name, el.id, el.placeholder, el.getAttribute('aria-label'), label].filter(Boolean).join(' '),
    };
  }
  const container = el => el.form || document;
  function passwordIn(root) {
    return [...root.querySelectorAll('input[type=password]')].find(usable) || null;
  }
  /** { role, kind } for a field, or null when it is not one autofill handles. */
  function analyze(el) {
    if (!usable(el)) return null;
    const root = container(el);
    const password = passwordIn(root);
    let role = roles.roleFor(info(el));
    if (!role && password && el instanceof HTMLInputElement && ['text', 'email', 'tel', ''].includes(el.type)) {
      // The field just before a password field is the username, whatever it is called.
      const inputs = [...root.querySelectorAll('input')].filter(usable);
      const before = inputs.slice(0, inputs.indexOf(password)).reverse().find(i => ['text', 'email', 'tel', ''].includes(i.type));
      if (before === el) role = 'username';
    }
    if (!role) return null;
    if (role === 'email' && password) role = 'username';
    const kind = roles.kindOf(role, Boolean(password));
    return kind ? { role, kind } : null;
  }

  /** Asks the browser to close its list, if it said one is open. */
  function hide() {
    if (!listOpen) return;
    listOpen = false; listActive = false;
    post('hide', { kind: current ? current.kind : 'login' });
  }
  const focused = () => current && apply(isConnected, current.el, []) && apply(activeElement, document, []) === current.el;

  /** Where the field is (CSS pixels) and the page's pixel ratio, so the browser can place its list. */
  function request() {
    if (!focused()) return;
    const rect = box(current.el);
    post('request', {
      kind: current.kind, role: current.role,
      x: rect.left, y: rect.top, w: rect.width, h: rect.height, ratio: apply(pixelRatio, window, []),
    });
  }

  function field(event) {
    const el = targetOf(event);
    return el instanceof HTMLInputElement || el instanceof HTMLSelectElement ? el : null;
  }
  on(document, 'focusin', event => {
    if (!trusted(event)) return;
    const el = field(event);
    const found = el && analyze(el);
    if (!found) { hide(); current = null; return; }
    current = { el, role: found.role, kind: found.kind };
    request();
  }, true);
  on(document, 'click', event => {
    if (!trusted(event)) return;
    const el = field(event);
    if (!el || listOpen || !current || current.el !== el) return;
    request();
  }, true);
  on(document, 'input', event => { if (trusted(event) && current && targetOf(event) === current.el) hide(); }, true);
  on(document, 'keydown', event => {
    if (!trusted(event) || !current || targetOf(event) !== current.el) return;
    const key = keyOf(event);
    if (key === 'Escape') { if (listOpen) { cancel(event); post('key', { kind: current.kind, key: 'escape' }); } return; }
    if (key === 'ArrowDown' && !listOpen) { request(); cancel(event); return; }
    if (!listOpen) return;
    if (key === 'ArrowDown' || key === 'ArrowUp') {
      cancel(event);
      post('key', { kind: current.kind, key: key === 'ArrowDown' ? 'down' : 'up' });
    } else if (key === 'Enter' && listActive) {
      cancel(event);
      post('key', { kind: current.kind, key: 'enter' });
    }
  }, true);
  // A press anywhere in the page leaves the list; the list itself is not part of the page.
  on(document, 'pointerdown', event => { if (trusted(event)) hide(); }, true);
  on(window, 'blur', () => { if (listOpen && current) post('blur', { kind: current.kind }); });
  on(window, 'resize', hide);
  on(window, 'scroll', hide, true);

  /** Writes through the setter taken at start: a `value` setter the page put on the field never runs. */
  function setValue(el, value) {
    apply(el instanceof HTMLSelectElement ? setSelectValue : setInputValue, el, [value]);
    apply(dispatch, el, [new PageEvent('input', { bubbles: true })]);
    apply(dispatch, el, [new PageEvent('change', { bubbles: true })]);
  }
  function choose(select, wanted) {
    const options = [...select.options];
    const match = options.find(o => wanted.includes(o.value.trim())) || options.find(o => wanted.includes(o.textContent.trim()));
    if (match) setValue(select, match.value);
  }
  /**
   * Fills the focused field and the other fields of its form that the person can see. A field that is
   * hidden, outside the window or covered by something else gets nothing: a page could otherwise add
   * invisible fields named like an address or a phone and receive data no one saw being filled.
   */
  function fill(kind, values) {
    if (!current || !apply(isConnected, current.el, [])) return;
    const root = container(current.el);
    for (const el of root.querySelectorAll('input,select')) {
      if (el !== current.el && !uncovered(el)) continue;
      const found = analyze(el);
      if (!found || found.kind !== kind) continue;
      const role = found.role;
      if (el instanceof HTMLSelectElement) {
        if (role === 'cc-exp-month') choose(el, [values['cc-exp-month'], String(Number(values['cc-exp-month']))]);
        else if (role === 'cc-exp-year') choose(el, [values['cc-exp-year'], values['cc-exp-year'].slice(-2)]);
        else if (values[role] !== undefined) choose(el, [values[role]]);
        continue;
      }
      let value = values[role];
      if (role === 'cc-exp') value = roles.expiry(values['cc-exp-month'], values['cc-exp-year'], { placeholder: el.placeholder, maxLength: el.maxLength });
      if (typeof value === 'string' && value !== '') setValue(el, value);
    }
  }

  // --- Saving what the person typed -------------------------------------------------------------
  const filled = el => (el.value || '').trim();
  const rawPassword = el => el.value || '';
  /** Month and year from a "MM/YY", "MM / YYYY" or "MMYY" field. */
  function parseExpiry(value) {
    const match = /^(\d{1,2})\s*[\/\-.]?\s*(\d{2}|\d{4})$/.exec(value.trim());
    if (!match) return null;
    const year = match[2].length === 2 ? 2000 + Number(match[2]) : Number(match[2]);
    return { month: String(Number(match[1])), year: String(year) };
  }
  /** What a submitted form holds, as { kind, values } for the browser to compare with the vault. */
  function capture(form) {
    const found = {};
    for (const el of form.querySelectorAll('input,select')) {
      const info = analyze(el);
      if (!info) continue;
      const val = info.role === 'password' ? rawPassword(el) : filled(el);
      if (!val) continue;
      if (info.role === 'password' && found.password && !/new-password/.test(el.getAttribute('autocomplete') || '')) continue;
      found[info.role] = val;
    }
    if (found['cc-exp'] && !found['cc-exp-month']) {
      const expiry = parseExpiry(found['cc-exp']);
      if (expiry) { found['cc-exp-month'] = expiry.month; found['cc-exp-year'] = expiry.year; }
    }
    if (found['cc-number']) {
      const values = { 'cc-number': found['cc-number'], 'cc-name': found['cc-name'] || '', 'cc-exp-month': found['cc-exp-month'] || '', 'cc-exp-year': found['cc-exp-year'] || '' };
      return { kind: 'card', values };
    }
    if (found.password) return { kind: 'login', values: { username: found.username || found.email || '', password: found.password } };
    const contact = {};
    for (const [role, value] of Object.entries(found)) if (!role.startsWith('cc-') && role !== 'username') contact[role] = value;
    return Object.keys(contact).length >= 3 ? { kind: 'contact', values: contact } : null;
  }
  on(document, 'submit', event => {
    if (!trusted(event)) return;
    const form = targetOf(event);
    if (!(form instanceof HTMLFormElement)) return;
    const found = capture(form);
    if (found) post('capture', { kind: found.kind, data: stringify(found.values) });
  }, true);

  // A page that follows a submit (the login redirects) tells the browser it is there, so a pending
  // "save this?" can be asked over it, or a question left from another site closed.
  const announce = () => post('ready', { kind: 'login' });
  if (document.readyState === 'loading') on(document, 'DOMContentLoaded', announce, { once: true }); else announce();

  // The browser reaches the page only through this one name, authenticated with the channel token.
  define(window, entry, {
    value(secret, message) {
      if (secret !== token || !message) return;
      if (message.op === 'fill') fill(message.kind, message.values);
      else if (message.op === 'list') { listOpen = message.open === true; listActive = message.active === true; }
    },
  });
})();
