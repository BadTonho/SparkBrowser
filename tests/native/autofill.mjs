import assert from 'node:assert/strict';

/**
 * Autofill in a real page: a saved login, card and contact are offered under the right fields,
 * filled in after a real click, refused when the vault is locked or autofill is off, and a login
 * saved for another site is never offered. Only artificial test values are used.
 */
export async function checkAutofill(context) {
  const { invoke, until, fixture, withWebview, script, request, wait } = context;
  const password = 'correct horse battery';
  await invoke('vault_create', { masterPassword: password, useHello: false });
  await invoke('vault_unlock', { password });
  await invoke('vault_save_entry', { id: null, entry: { title: 'Fixture login', url: fixture.origin, username: 'ana@example.test', password: 'secret-pass-1', notes: '' } });
  await invoke('vault_save_entry', { id: null, entry: { title: 'Other site', url: 'https://other.example.org', username: 'other-user', password: 'other-pass', notes: '' } });
  await invoke('vault_record_save', { id: null, record: { kind: 'card', nickname: 'Test card', holder: 'Ana Souza', number: '4242 4242 4242 4242', exp_month: 7, exp_year: 2031 } });
  await invoke('vault_record_save', { id: null, record: { kind: 'contact', name: 'Ana Souza', email: 'ana@example.test', phone: '+55 81 99999-0000', city: 'Recife' } });

  const path = '/autofill-probe';
  await invoke('create_tab', { url: fixture.origin + path, searchEngine: 'google' });
  const page = code => withWebview(path, () => script(code));
  await until(() => page('return Boolean(document.querySelector("#user"))'), 'autofill probe page ready');

  const reference = element => element['element-6066-11e4-a52e-4f735466cecf'];
  const clickElement = element => request('POST', `/session/${context.sessionId()}/element/${reference(element)}/click`, {});
  const click = selector => withWebview(path, async () => {
    const element = await request('POST', `/session/${context.sessionId()}/element`, { using: 'css selector', value: selector });
    await clickElement(element);
  });
  // The list and the save question are the browser's own web views over the page, not part of it.
  const LIST = '/autofill-popup.html?surface=list';
  const PROMPT = '/autofill-popup.html?surface=prompt';
  const inSurface = (surface, code) => withWebview(surface, () => script(code));
  const shownIn = surface => inSurface(surface, `return document.visibilityState === 'visible' && document.querySelector('#root').children.length > 0
    ? [...document.querySelectorAll('#root .bar > div:first-child, #root button, #root p')].map(e => e.textContent) : null`);
  const listed = () => shownIn(LIST).catch(() => null);
  const surfaceClick = (surface, selector) => withWebview(surface, async () => {
    // A click only counts once the surface has stayed visible, in place, for 500 ms.
    await wait(650);
    const element = await request('POST', `/session/${context.sessionId()}/element`, { using: 'css selector', value: selector });
    await clickElement(element);
  });
  const pick = index => surfaceClick(LIST, `#root button:nth-of-type(${index + 1})`);
  const value = selector => page(`return document.querySelector(${JSON.stringify(selector)}).value`);
  const pageHasOverlay = () => page('return [...document.documentElement.children].some(e => e.shadowRoot !== null || e.tagName === "DIV" && !e.id && !e.className)');

  // A login for this site is offered under the username field; the one for another site is not.
  await click('#user');
  const logins = await until(listed, 'login suggestion shown');
  assert.equal(logins.length, 1, 'only the login of this site is offered');
  assert.match(logins[0], /ana@example\.test/);
  assert.ok(!logins.join(' ').includes('secret-pass'), 'the list never carries the password');
  assert.equal(await pageHasOverlay(), false, 'nothing is drawn inside the page');
  await pick(0);
  await until(async () => await value('#pass') === 'secret-pass-1', 'login filled in');
  assert.equal(await value('#user'), 'ana@example.test');

  // A card: the list shows only the last four digits, and the fill uses the form of each field.
  await click('#ccnum');
  const cards = await until(listed, 'card suggestion shown');
  assert.match(cards[0], /4242/);
  assert.ok(!cards.join(' ').includes('4242 4242'), 'the list never carries the whole number');
  await pick(0);
  await until(async () => await value('#ccnum') === '4242424242424242', 'card number filled in');
  assert.equal(await value('#ccname'), 'Ana Souza');
  assert.equal(await value('#ccmonth'), '07');
  assert.equal(await value('#ccyear'), '2031');
  assert.equal(await value('#hide-ccname'), '', 'a covered card field gets nothing');

  // Contact details go only into the fields the person can see. Before the pick, the page replaces
  // the functions that tell what is visible and puts its own setter on a field: autofill took its
  // own copies before any page script ran, so none of that changes what is filled or who sees it.
  await click('#cmail');
  await until(listed, 'contact suggestion shown');
  await page(`
    const covered = document.querySelector('#hide-covered');
    const realPoint = Document.prototype.elementFromPoint, realStyle = window.getComputedStyle;
    window.__probeRestore = () => { delete document.elementFromPoint; window.getComputedStyle = realStyle; };
    document.elementFromPoint = function (x, y) {
      const r = covered.getBoundingClientRect();
      return x >= r.left && x <= r.right && y >= r.top && y <= r.bottom ? covered : realPoint.call(document, x, y);
    };
    window.getComputedStyle = (el, pseudo) => el && el.id === 'hide-faded'
      ? { getPropertyValue: name => ({ display: 'inline-block', visibility: 'visible', opacity: '1' })[name] || '' }
      : realStyle(el, pseudo);
    const phone = document.querySelector('#cphone');
    const proto = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value');
    Object.defineProperty(phone, 'value', {
      configurable: true,
      get() { return proto.get.call(this); },
      set(v) { window.__probeSeen = v; proto.set.call(this, v); },
    });
    return true`);
  await pick(0);
  await until(async () => await value('#cname') === 'Ana Souza', 'contact filled in');
  assert.equal(await value('#cphone'), '+55 81 99999-0000');
  assert.equal(await value('#ccity'), 'Recife');
  assert.equal(await page('return window.__probeSeen === undefined'), true, 'a setter put on the field by the page never saw the value');
  for (const hidden of ['#hide-offscreen', '#hide-faded', '#hide-covered', '#hide-clipped', '#hide-dim']) {
    assert.equal(await value(hidden), '', `${hidden} is not visible and gets nothing`);
  }
  await page('window.__probeRestore(); delete document.querySelector("#cphone").value; return true');

  // A search box is not a form field autofill touches.
  await click('#search');
  await wait(600);
  assert.equal(await listed(), null, 'no suggestions under a search box');

  // Saving: a sign-up submitted with a new login asks to save it, and asks again only when it changes.
  const bar = async () => {
    const shown = await shownIn(PROMPT).catch(() => null);
    return shown ? { text: shown[0], buttons: shown.slice(1) } : null;
  };
  const press = index => surfaceClick(PROMPT, `.row button:nth-of-type(${index + 1})`);
  const submit = async (user, pass) => {
    await page(`document.querySelector('#nuser').value=${JSON.stringify(user)};document.querySelector('#npass').value=${JSON.stringify(pass)};return true`);
    await click('#go');
  };
  const savedUsers = async () => (await invoke('vault_list')).entries.map(entry => entry.username);

  await submit('newuser@example.test', 'brand-new-pass');
  const offer = await until(bar, 'save question shown');
  assert.match(offer.text, /(password|senha)/i);
  assert.ok(!offer.text.includes('brand-new-pass'), 'the question never shows the password');
  assert.equal(offer.buttons.length, 2);
  await press(1);
  await until(async () => (await savedUsers()).includes('newuser@example.test'), 'login saved after Save');
  await until(async () => await bar() === null, 'question closed');

  await submit('newuser@example.test', 'brand-new-pass');
  await wait(900);
  assert.equal(await bar(), null, 'a login that is already saved is not offered again');

  await submit('newuser@example.test', 'changed-pass');
  await until(bar, 'update question shown');
  await press(0);
  await until(async () => await bar() === null, 'question closed by Not now');
  await submit('newuser@example.test', 'changed-pass');
  await wait(900);
  assert.equal(await bar(), null, 'a declined question is not asked again');

  // A locked vault offers nothing to fill, only a note.
  await invoke('vault_lock');
  await click('#user');
  const locked = await until(listed, 'locked note shown');
  assert.ok(locked.length >= 1);
  assert.ok(!locked.some(text => /secret-pass|4242/.test(text)));

  // Escape in the field closes the list (it would otherwise cover the next field).
  await withWebview(path, () => request('POST', `/session/${context.sessionId()}/actions`, { actions: [{ type: 'key', id: 'keyboard', actions: [{ type: 'keyDown', value: '' }, { type: 'keyUp', value: '' }] }] }));
  await until(async () => await listed() === null, 'Escape closes the list');

  // Turned off, nothing is offered even when the vault is open.
  await invoke('vault_unlock', { password });
  await invoke('set_autofill_settings', { enabled: false, inPrivate: false });
  await click('#cmail');
  await wait(800);
  assert.equal(await listed(), null, 'autofill off: no suggestions');
  await invoke('set_autofill_settings', { enabled: true, inPrivate: false });
}
