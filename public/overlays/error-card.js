(() => {
  const cards = document.getElementById('cards');
  let token = null, sequence = 0;

  function send(action, value = {}) {
    if (!token) return;
    const url = new URL('spark-internal://error-card/action');
    url.searchParams.set('token', token);
    url.searchParams.set('sequence', String(++sequence));
    url.searchParams.set('payload', JSON.stringify({ action, ...value }));
    location.href = url.toString();
  }

  // Error texts are untrusted: they only ever enter the page as text.
  function element(tag, className, text) {
    const node = document.createElement(tag);
    if (className) node.className = className;
    if (text) node.textContent = text;
    return node;
  }

  function button(text, action, id, className) {
    const node = element('button', className, text);
    node.type = 'button';
    node.dataset.action = action;
    node.addEventListener('click', () => send(action, { id }));
    return node;
  }

  function render(card, labels) {
    const node = element('div', card.critical ? 'card critical' : 'card');
    node.setAttribute('role', 'alert');
    const head = element('div', 'head');
    const close = button('×', 'dismiss', card.id, 'close');
    close.setAttribute('aria-label', labels.dismiss);
    head.append(element('strong', '', card.title), close);
    node.append(head, element('p', 'summary', card.summary));
    if (card.expanded) node.append(element('pre', '', card.details));
    if (card.failed) node.append(element('p', 'failed', labels.failed));
    if (card.choosing) {
      const choices = element('div', 'choices');
      const actions = element('div', 'actions');
      actions.append(button(labels.form, 'form', card.id, 'primary'), button(labels.github, 'github', card.id));
      choices.append(element('p', '', labels.hint), actions);
      node.append(choices);
    }
    const actions = element('div', 'actions');
    const view = button(card.expanded ? labels.hide : labels.view, 'toggle-details', card.id);
    view.setAttribute('aria-expanded', String(card.expanded));
    const report = button(labels.send, 'toggle-send', card.id, 'primary');
    report.setAttribute('aria-expanded', String(card.choosing));
    actions.append(view, report);
    node.append(actions);
    return node;
  }

  function invitation(labels) {
    const node = element('div', 'card invitation');
    const actions = element('div', 'actions');
    actions.append(button(labels.autoLater, 'auto-decline', ''), button(labels.autoEnable, 'auto-enable', '', 'primary'));
    node.append(element('strong', '', labels.autoQuestion), element('p', '', labels.autoDetail), actions);
    return node;
  }

  window.__sparkSetErrorCard = payload => {
    if (token !== payload.token) sequence = 0;
    token = payload.token;
    document.documentElement.lang = payload.locale;
    cards.setAttribute('aria-label', payload.labels.region);
    cards.replaceChildren(...payload.cards.map(card => render(card, payload.labels)));
    if (payload.more) cards.append(element('p', 'more', payload.more));
    if (payload.automatic) cards.append(element('p', 'more', payload.labels.autoOn));
    if (payload.invite) cards.append(invitation(payload.labels));
    // Measured at once: a hidden view gets no animation frames.
    send('resize', { height: Math.ceil(cards.scrollHeight) });
  };

  // A narrower window wraps the text, which changes the height.
  let width = innerWidth;
  window.addEventListener('resize', () => {
    if (innerWidth === width) return;
    width = innerWidth;
    send('resize', { height: Math.ceil(cards.scrollHeight) });
  });
})();
