// The Discord card of the new tab and its settings. Every name that comes from Discord is shown as
// plain text.
(() => {
  const $ = id => document.getElementById(id);
  let labels = {}, privateWindow = false, current = null;
  const text = key => labels[`newtab.widgets.${key}`] ?? key;
  const send = (operation, data = {}) => window.dispatchEvent(new CustomEvent('spark-new-tab-action', { detail: { action: 'widgets', operation, data } }));
  const STATUS = { loading: 'discordLoading', signed_out: 'discordSignedOut', unreadable: 'discordUnreadable' };
  const picture = value => typeof value === 'string' && /^data:image\/(png|jpeg|gif|webp);base64,[A-Za-z0-9+/=]+$/.test(value) ? value : null;
  let peopleKey = '';

  for (const [id, key] of [['discord-new-tab', 'discord_new_tab'], ['discord-sidebar', 'discord_sidebar']]) {
    $(id)?.addEventListener('change', event => {
      window.dispatchEvent(new CustomEvent('spark-discord-setting', { detail: { [key]: event.target.checked } }));
    });
  }
  for (const [id, operation] of [['discord-open', 'discord_open'], ['discord-open-button', 'discord_open'], ['discord-stream', 'discord_open'], ['discord-mute', 'discord_mute'], ['discord-deafen', 'discord_deafen'], ['discord-hangup', 'discord_hangup']]) {
    $(id)?.addEventListener('click', () => send(operation));
  }

  function toggle(id, on, onLabel, offLabel) {
    const button = $(id), label = text(on ? onLabel : offLabel);
    button.hidden = on === null || on === undefined;
    button.setAttribute('aria-pressed', String(Boolean(on)));
    button.title = label; button.setAttribute('aria-label', label);
  }

  function personRow(person) {
    const row = document.createElement('li');
    row.className = person.speaking ? 'dc-person speaking' : 'dc-person';
    const image = picture(person.avatar);
    const avatar = document.createElement(image ? 'img' : 'span');
    avatar.className = 'dc-avatar';
    if (image) { avatar.src = image; avatar.alt = ''; }
    else avatar.textContent = [...person.name][0]?.toUpperCase() ?? '?';
    const name = document.createElement('span'); name.className = 'dc-name'; name.textContent = person.name;
    row.title = person.name;
    row.append(avatar, name);
    return row;
  }

  function renderStream(stream) {
    $('discord-stream').hidden = !stream;
    const image = picture(stream?.image), view = $('discord-stream-image');
    view.hidden = !image;
    if (image && view.src !== image) view.src = image;
    else if (!image) view.removeAttribute('src');
    $('discord-stream-name').textContent = stream?.name ?? '';
    const label = text('discordWatch');
    $('discord-stream').title = label;
    $('discord-stream').setAttribute('aria-label', stream?.name ? `${label}: ${stream.name}` : label);
  }

  function renderCall(call) {
    $('discord-call').hidden = !call;
    if (!call) return;
    $('discord-channel').textContent = call.channel || text('discordCall');
    $('discord-place').textContent = call.place || '';
    // The list is only rebuilt when it changed, so the pictures do not blink while a screen is shown.
    const people = call.participants ?? [];
    const key = JSON.stringify(people);
    if (key !== peopleKey) {
      peopleKey = key;
      $('discord-people').replaceChildren();
      for (const person of people) $('discord-people').append(personRow(person));
    }
    toggle('discord-mute', call.muted, 'discordUnmute', 'discordMute');
    toggle('discord-deafen', call.deafened, 'discordUndeafen', 'discordDeafen');
    const hangup = text('discordHangup');
    $('discord-hangup').title = hangup; $('discord-hangup').setAttribute('aria-label', hangup);
  }

  function renderUnread(items) {
    $('discord-unread').replaceChildren();
    $('discord-unread').hidden = items.length === 0;
    for (const item of items) {
      const row = document.createElement('li');
      const button = document.createElement('button');
      button.type = 'button'; button.className = 'dc-entry';
      const name = document.createElement('span'); name.className = 'dc-name'; name.textContent = item.name;
      const count = document.createElement('span'); count.className = 'dc-count'; count.textContent = String(item.count);
      button.title = item.name;
      button.append(name, count);
      button.addEventListener('click', () => send('discord_item', { key: item.key }));
      row.append(button);
      $('discord-unread').append(row);
    }
  }

  function render(config, card = null, saving = false, supported = false) {
    if (!$('discord-widget')) return;
    current = { config, card, saving, supported };
    const available = supported && !privateWindow;
    const menu = $('menu-item-discord');
    if (menu) menu.hidden = !available;
    for (const [id, key] of [['discord-new-tab', 'discord_new_tab'], ['discord-sidebar', 'discord_sidebar']]) {
      $(id).checked = available && Boolean(config[key]);
      $(id).disabled = saving;
    }
    const shown = available && Boolean(config.discord_new_tab);
    $('discord-widget').hidden = !shown;
    if (!shown) return;
    const status = card?.status ?? 'loading';
    const ready = status === 'ready';
    const mentions = ready ? card.mentions ?? 0 : 0;
    $('discord-total').hidden = mentions === 0;
    $('discord-total').textContent = String(mentions);
    $('discord-total').title = text('discordMentions');
    renderStream(ready ? card.stream : null);
    renderCall(ready ? card.call : null);
    const items = ready ? card.items ?? [] : [];
    renderUnread(items);
    // "Nothing new" only when there really is nothing: a call or an unread dot says otherwise.
    const quiet = ready && !card.call && items.length === 0;
    $('discord-status').textContent = !ready ? text(STATUS[status] ?? 'discordLoading')
      : quiet ? text(card.unread ? 'discordUnreadOnly' : 'discordQuiet') : '';
    $('discord-open-button').hidden = ready;
    $('discord-open-button').textContent = text('discordOpen');
    $('discord-open').title = text('discordOpen');
    $('discord-open').setAttribute('aria-label', `Discord: ${text('discordOpen')}`);
  }
  window.__sparkDiscordRender = render;
  window.addEventListener('spark-new-tab', event => {
    labels = event.detail.labels; privateWindow = Boolean(event.detail.private);
    peopleKey = '';
    if (current) render(current.config, current.card, current.saving, current.supported);
  });
})();
