(() => {
  // The autofill list and the "save this?" question. This page belongs to the browser and is drawn
  // over the web page, which can neither see it nor click it. It cannot call commands: it navigates
  // to `spark-internal://autofill-popup/action` with the token it was given, and the browser checks
  // every action (including that the surface stayed visible long enough before a click).
  const root = document.getElementById('root');
  let token = null, sequence = 0;
  const portuguese = /^pt/i.test(navigator.language || '');
  const text = portuguese ? {
    locked: 'O cofre do Spark está bloqueado', hello: 'Desbloquear com o Windows Hello',
    settings: 'Desbloqueie em Configurações › Preenchimento automático e senhas',
    saveLogin: s => `Salvar a senha de ${s}?`, updateLogin: s => `Atualizar a senha de ${s}?`,
    saveCard: s => `Salvar o cartão ${s}?`, saveContact: s => `Salvar estes dados de contato (${s})?`,
    save: 'Salvar', update: 'Atualizar', notNow: 'Agora não', list: 'Sugestões de preenchimento',
    otherHosts: 'Salvos para outros endereços deste site', savedFor: h => `Salvo para ${h}`,
  } : {
    locked: 'The Spark vault is locked', hello: 'Unlock with Windows Hello',
    settings: 'Unlock it in Settings › Autofill & passwords',
    saveLogin: s => `Save the password for ${s}?`, updateLogin: s => `Update the password for ${s}?`,
    saveCard: s => `Save the card ${s}?`, saveContact: s => `Save this contact info (${s})?`,
    save: 'Save', update: 'Update', notNow: 'Not now', list: 'Autofill suggestions',
    otherHosts: 'Saved for other addresses of this site', savedFor: h => `Saved for ${h}`,
  };

  function send(action, value = {}) {
    if (!token) return;
    const url = new URL('spark-internal://autofill-popup/action');
    url.searchParams.set('token', token);
    url.searchParams.set('sequence', String(++sequence));
    url.searchParams.set('payload', JSON.stringify({ action, ...value }));
    location.href = url.toString();
  }

  // Titles come from saved data and page addresses: they only ever enter the page as text.
  function element(tag, className, content) {
    const node = document.createElement(tag);
    if (className) node.className = className;
    if (content !== undefined) node.textContent = String(content);
    return node;
  }

  function button(className, action, value) {
    const node = element('button', className);
    node.type = 'button';
    node.dataset.action = action;
    node.addEventListener('pointerdown', () => send('press'));
    node.addEventListener('click', () => send(action, value));
    return node;
  }

  function list(payload) {
    const box = element('div', 'list');
    box.setAttribute('role', 'listbox');
    box.setAttribute('aria-label', text.list);
    if (payload.state === 'locked') {
      box.append(element('p', '', text.locked));
      if (payload.hello) {
        const unlock = button('', 'unlock');
        unlock.setAttribute('role', 'option');
        unlock.append(element('b', '', text.hello));
        box.append(unlock);
      } else box.append(element('p', '', text.settings));
      return box;
    }
    // Logins saved for another host of the site come last, under their own heading, each marked
    // with the host it was saved for: filling one on this address must be a conscious choice.
    let grouped = false;
    for (const item of payload.items || []) {
      const other = typeof item.savedFor === 'string' && item.savedFor !== '';
      if (other && !grouped) {
        grouped = true;
        box.append(element('div', 'group', text.otherHosts));
      }
      const option = button(other ? 'other' : '', 'choose', { id: String(item.id) });
      option.setAttribute('role', 'option');
      option.append(element('b', '', item.title));
      if (other) option.append(element('small', 'host', text.savedFor(item.savedFor)));
      else if (item.subtitle) option.append(element('small', '', item.subtitle));
      box.append(option);
    }
    return box;
  }

  function question(payload) {
    const kind = String(payload.kind), subject = String(payload.subject), update = payload.mode === 'update';
    const sentence = kind === 'login' ? (update ? text.updateLogin : text.saveLogin)
      : kind === 'card' ? text.saveCard : text.saveContact;
    const bar = element('div', 'bar');
    bar.setAttribute('role', 'alertdialog');
    const row = element('div', 'row');
    const notNow = button('', 'not-now');
    notNow.textContent = text.notNow;
    const save = button('primary', 'save');
    save.textContent = update ? text.update : text.save;
    row.append(notNow, save);
    bar.append(element('div', '', sentence(subject)), row);
    return bar;
  }

  window.__sparkSetAutofillPopup = payload => {
    if (token !== payload.token) sequence = 0;
    token = payload.token;
    document.documentElement.lang = portuguese ? 'pt-BR' : 'en';
    root.replaceChildren(payload.surface === 'prompt' ? question(payload) : list(payload));
    // Measured at once: a hidden view gets no animation frames.
    send('resize', { height: Math.ceil(root.scrollHeight) });
  };

  window.__sparkAutofillHighlight = index => {
    const options = root.querySelectorAll('button[data-action="choose"]');
    options.forEach((option, position) => option.classList.toggle('active', position === index));
    options[index]?.scrollIntoView({ block: 'nearest' });
  };

  document.addEventListener('keydown', event => {
    if (event.key === 'Escape') send('close');
  });

  // Ask for what to show: the browser may have sent it before this script was running.
  location.href = 'spark-internal://autofill-popup/ready';
})();
