// Runs inside the Discord panel, only when Spark asks: `read` reports the call and the unread
// counters, `frame` takes one small picture of the shared screen being watched, and any other action
// clicks one of Discord's own buttons because the person clicked the widget. It reads names, numbers
// and the addresses of profile pictures, never message text, and sends nothing anywhere: Spark takes the
// returned value. Discord has no public interface for this, so it relies on the page: stable marks
// (list item ids, switch states, button labels) first, and partial class names where there is nothing else.
(action, key) => {
  const clean = value => String(value ?? '').replace(/\s+/g, ' ').trim().slice(0, 80);
  const textOf = node => clean(node?.textContent);
  const ENTRY = '[data-list-item-id^="guildsnav___"]';
  const LABELS = {
    mute: /^(mute|unmute|silenciar|mutar|desmutar|(des)?ativar (o )?microfone|reativar (o )?microfone)$/i,
    deafen: /^(deafen|undeafen|ensurdecer|desensurdecer|(des|re)?ativar (o )?[áa]udio)$/i,
    hangup: /^(disconnect|desconectar)$/i,
  };
  /** A button of the account and call panels, found by its label. Nothing in the chat is looked at. */
  const button = name => [...document.querySelectorAll('[class*="panels"] button[aria-label]')]
    .find(item => LABELS[name].test(clean(item.getAttribute('aria-label'))));

  /** The shared screen the person is watching, if any: the largest video of a tile marked live (or
   *  any video while Discord offers to stop watching). A camera has neither mark. */
  const watched = () => {
    const videos = [...document.querySelectorAll('video')]
      .filter(video => video.readyState >= 2 && video.videoWidth >= 320 && video.videoHeight >= 180);
    if (!videos.length) return null;
    const tileOf = video => video.closest('[class*="tile"], [class*="Tile"]');
    const live = tile => Boolean(tile) && (Boolean(tile.querySelector('[class*="liveIndicator"], [class*="LiveIndicator"], [class*="liveBadge"]'))
      || [...tile.querySelectorAll('div, span')].some(node => node.childElementCount === 0 && /^(live|ao vivo)$/i.test(textOf(node))));
    let shared = videos.filter(video => live(tileOf(video)));
    if (!shared.length && document.querySelector('button[aria-label="Stop Watching" i], button[aria-label="Parar de assistir" i]')) shared = videos;
    const video = shared.sort((a, b) => b.videoWidth * b.videoHeight - a.videoWidth * a.videoHeight)[0];
    return video ? { video, name: textOf(tileOf(video)?.querySelector('[class*="overlayTitle"], [class*="username"]')) } : null;
  };

  if (action === 'frame') {
    const found = watched();
    if (!found) return { image: null };
    try {
      const canvas = document.createElement('canvas');
      canvas.width = Math.min(480, found.video.videoWidth);
      canvas.height = Math.max(1, Math.round(canvas.width * found.video.videoHeight / found.video.videoWidth));
      canvas.getContext('2d').drawImage(found.video, 0, 0, canvas.width, canvas.height);
      return { image: canvas.toDataURL('image/jpeg', 0.6) };
    } catch {
      return { image: null };
    }
  }

  if (action === 'item') {
    const entry = /^guildsnav___\d{1,25}$/.test(key) ? document.querySelector(`[data-list-item-id="${key}"]`) : null;
    entry?.click();
    return Boolean(entry);
  }
  if (action !== 'read') {
    const target = Object.hasOwn(LABELS, action) ? button(action) : null;
    target?.click();
    return Boolean(target);
  }

  const empty = { page: 'loading', mentions: 0, unread: false, items: [], call: null, stream: null, probes: { nav: false, account: false, call: false } };
  if (/^\/(login|register)/.test(location.pathname)) return { ...empty, page: 'signed_out' };

  const entries = [...document.querySelectorAll(ENTRY)];
  const nameOf = entry => {
    const named = entry.closest('[data-dnd-name]') ?? entry.querySelector('[data-dnd-name]');
    if (named) return clean(named.getAttribute('data-dnd-name'));
    const label = entry.getAttribute('aria-label') ?? entry.querySelector('[aria-label]')?.getAttribute('aria-label') ?? entry.textContent;
    // Labels may start with the counter: "2 mentions, Name" or "unread, Name".
    return clean(String(label ?? '').replace(/^\s*(\d+\s+[^,]+|unread[^,]*|n[ãa]o lid[ao]s?[^,]*),\s*/i, ''));
  };
  const items = [];
  for (const entry of entries) {
    const id = entry.getAttribute('data-list-item-id');
    if (!/^guildsnav___\d{1,25}$/.test(id)) continue;
    const holder = entry.closest('[class*="listItem"]') ?? entry.parentElement?.parentElement;
    // A holder with several entries would give one entry another one's counter.
    if (!holder || holder.querySelectorAll(ENTRY).length > 1) continue;
    const count = Number.parseInt(holder.querySelector('[class*="numberBadge"]')?.textContent ?? '', 10);
    const name = nameOf(entry);
    if (count > 0 && name) items.push({ key: id, name, count: Math.min(count, 9999) });
  }
  items.sort((a, b) => b.count - a.count);

  const status = document.querySelector('[class*="rtcConnectionStatus"]');
  let call = null;
  if (status) {
    const panel = status.closest('section') ?? status.closest('[class*="panels"]') ?? status.parentElement?.parentElement;
    const line = textOf(panel?.querySelector('[class*="subtext"]'));
    const cut = line.indexOf(' / ');
    const channel = cut < 0 ? line : line.slice(0, cut);
    const state = name => { const found = button(name); return found ? found.getAttribute('aria-checked') === 'true' : null; };
    // The people in the call are listed under its channel, when that server is the one on screen.
    const row = channel && [...document.querySelectorAll('[data-list-item-id^="channels___"]')]
      .find(item => textOf(item.querySelector('[class*="name"]') ?? item) === channel);
    // The picture is the background of the avatar, or an image inside it.
    const pictureOf = user => {
      for (const node of user.querySelectorAll('[class*="vatar"], img')) {
        const found = node.tagName === 'IMG' ? node.getAttribute('src') : /url\(["']?([^"')]+)/.exec(node.style?.backgroundImage ?? '')?.[1];
        if (found) {
          try { const url = new URL(found, location.href).href; return url.length <= 300 ? url : null; } catch { return null; }
        }
      }
      return null;
    };
    const people = new Map();
    for (const user of row?.closest('li')?.querySelectorAll('[class*="voiceUser"]') ?? []) {
      const name = textOf(user.querySelector('[class*="username"]'));
      const speaking = Boolean(user.querySelector('[class*="Speaking"]')) || String(user.className).includes('Speaking');
      if (!name) continue;
      const known = people.get(name);
      people.set(name, { speaking: speaking || known?.speaking === true, avatar: known?.avatar ?? pictureOf(user) });
    }
    call = {
      channel, place: cut < 0 ? '' : line.slice(cut + 3),
      muted: state('mute'), deafened: state('deafen'),
      participants: [...people].slice(0, 8).map(([name, person]) => ({ name, ...person })),
    };
  }

  const counted = /^\((\d+)\)/.exec(document.title);
  const mentions = Math.min(counted ? Number(counted[1]) : items.reduce((sum, item) => sum + item.count, 0), 9999);
  const nav = entries.length > 0;
  const sharing = watched();
  return {
    page: nav || location.pathname.startsWith('/channels') ? 'app' : 'loading',
    mentions,
    unread: mentions > 0 || items.length > 0 || document.title.startsWith('•'),
    items: items.slice(0, 5),
    call,
    stream: sharing ? { name: sharing.name } : null,
    probes: { nav, account: Boolean(document.querySelector('[class*="panels"]')), call: Boolean(status) },
  };
}
