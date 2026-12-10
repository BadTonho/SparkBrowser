(() => {
  const $ = id => document.getElementById(id);
  const panel = $('settings-panel'), gear = $('widget-settings');
  let labels = {}, language = 'en', snapshot = null, desired = null, saving = false, saveRevision = -1;
  let cities = [], cityPending = false, cityQuery = '', weatherKey = '', gmailKey = '';
  const text = key => labels[`newtab.widgets.${key}`] ?? key;
  const send = (operation, data = {}) => window.dispatchEvent(new CustomEvent('spark-new-tab-action', { detail: { action: 'widgets', operation, data } }));
  const settings = () => desired ?? snapshot?.settings;
  // Same settings whatever the order of their keys: Rust sends them sorted, the page builds some (the background
  // music) in another order. Comparing text made a saved change look unsaved, so the page saved again forever
  // and kept the controls disabled.
  const sameValue = (a, b) => {
    if (a === b) return true;
    if (!a || !b || typeof a !== 'object' || typeof b !== 'object' || Array.isArray(a) !== Array.isArray(b)) return false;
    const keys = Object.keys(a);
    return keys.length === Object.keys(b).length && keys.every(key => Object.hasOwn(b, key) && sameValue(a[key], b[key]));
  };
  const errorText = (code, operation = '') => (operation.startsWith('spotify_') ? labels[`newtab.widgets.error.spotify_${code}`] : null) ?? labels[`newtab.widgets.error.${code}`] ?? text('error');
  const cityName = city => city ? [city.name, city.region, city.country].filter(Boolean).join(', ') : text('noCity');
  const temperature = value => `${Math.round(settings().fahrenheit ? value * 9 / 5 + 32 : value)}°${settings().fahrenheit ? 'F' : 'C'}`;
  const date = (value, options) => new Intl.DateTimeFormat(language, options).format(value);
  function condition(code) {
    if (code === 0) return 'clear';
    if (code <= 3) return 'cloudy';
    if (code <= 48) return 'fog';
    if (code >= 95) return 'storm';
    if ([71,73,75,77,85,86].includes(code)) return 'snow';
    return 'rain';
  }
  function icon(code) {
    const image = document.createElement('img'); image.className = 'weather-symbol';
    const name = condition(code); image.src = `/new-tab/weather/${name}.svg`; image.alt = text(name);
    return image;
  }
  function close() {
    if (panel.open) panel.close();
    showCategory(null);
    gear.setAttribute('aria-expanded', 'false');
    gear.focus();
  }
  gear.addEventListener('click', () => {
    if (panel.open) { close(); return; }
    send('panel');
    if (!currentCategory) showCategory(null);
    panel.showModal();
    gear.setAttribute('aria-expanded', 'true');
    $('settings-close').focus();
  });
  $('settings-close').addEventListener('click', close);
  panel.addEventListener('cancel', event => { event.preventDefault(); close(); });
  panel.addEventListener('click', event => {
    if (event.target !== panel) return;
    const box = panel.getBoundingClientRect();
    if (event.clientX < box.left || event.clientX > box.right || event.clientY < box.top || event.clientY > box.bottom) close();
  });
  panel.addEventListener('close', () => gear.setAttribute('aria-expanded', 'false'));

  const categories = ['weather', 'gmail', 'spotify', 'discord', 'wallpaper', 'clock', 'calendar', 'timer', 'sysusage', 'shortcuts'];
  let currentCategory = null;

  function showCategory(cat, direction = null) {
    const changed = currentCategory !== cat;
    currentCategory = cat;
    const content = $('settings-content');
    const mainView = $('settings-main-view');
    const backBtn = $('settings-back');
    const heading = $('settings-heading');
    if (changed && content) content.scrollTop = 0;
    if (panel) panel.setAttribute('data-panel-motion', direction ?? '');

    if (cat && categories.includes(cat)) {
      if (mainView) mainView.hidden = true;
      if (backBtn) backBtn.hidden = false;
      if (heading) heading.textContent = cat === 'gmail' ? 'Gmail' : cat === 'discord' ? 'Discord' : cat === 'spotify' ? text('mediaCategory') : text(cat);
      for (const c of categories) {
        const sec = $(`${c}-section`);
        if (sec) sec.hidden = c !== cat;
      }
    } else {
      if (mainView) mainView.hidden = false;
      if (backBtn) backBtn.hidden = true;
      if (heading) heading.textContent = text('settings');
      for (const c of categories) {
        const sec = $(`${c}-section`);
        if (sec) sec.hidden = true;
      }
    }
  }

  // Opening a card or going back: the card grows into its page and shrinks back (settings-morph.js); where that
  // cannot run, the plain slide and cascade of widgets.css. `after` runs once the view has changed.
  function moveTo(cat, direction, after) {
    const card = cat ?? currentCategory;
    const update = () => { showCategory(cat, 'morph'); after?.(); };
    if (window.__sparkSettingsMorph?.({ direction, category: card, update })) return;
    showCategory(cat, direction);
    after?.();
  }

  $('settings-back')?.addEventListener('click', () => {
    const prev = currentCategory;
    moveTo(null, 'back', () => {
      if (prev) $(`menu-item-${prev}`)?.focus();
      else $('settings-close')?.focus();
    });
  });

  for (const c of categories) {
    $(`menu-item-${c}`)?.addEventListener('click', () => moveTo(c, 'forward'));
    $(`${c}-section`)?.addEventListener('focusin', () => showCategory(c));
  }

  function flush() {
    if (saving || !desired || !snapshot) return;
    saving = true; saveRevision = snapshot.revision;
    send('save', { revision: saveRevision, settings: { ...desired } });
  }
  function change(patch) {
    if (!snapshot) return;
    desired = { ...settings(), ...patch }; $('settings-status').textContent = '';
    render(); flush();
  }
  window.addEventListener('spark-spotify-setting', event => {
    const patch = {};
    for (const key of ['spotify_enabled', 'spotify_sidebar']) if (typeof event.detail[key] === 'boolean') patch[key] = event.detail[key];
    if (typeof event.detail.spotify_client_id === 'string') patch.spotify_client_id = event.detail.spotify_client_id;
    if (Object.keys(patch).length) change(patch);
  });
  window.addEventListener('spark-youtube-setting', event => {
    const patch = {};
    for (const key of ['youtube_enabled', 'youtube_sidebar', 'youtube_new_tab']) if (typeof event.detail[key] === 'boolean') patch[key] = event.detail[key];
    if (Object.keys(patch).length) change(patch);
  });
  window.addEventListener('spark-discord-setting', event => {
    const patch = {};
    for (const key of ['discord_new_tab', 'discord_sidebar']) if (typeof event.detail[key] === 'boolean') patch[key] = event.detail[key];
    if (Object.keys(patch).length) change(patch);
  });
  window.addEventListener('spark-audio-setting', event => {
    if (!settings()) return;
    change({ audio_background: { ...(settings().audio_background ?? { enabled:false, color:'#1db954', intensity:1, opacity:1, style:'bars' }), ...event.detail } });
  });
  // The audio equalizer and background music as saved (or about to be), for the wallpaper presets; null before the first answer.
  window.__sparkAudioSettings = () => {
    const audio = settings()?.audio_background;
    return audio ? JSON.parse(JSON.stringify(audio)) : null;
  };
  // Turned off from elsewhere (the X of the arrange screen) the closed panel stays on its menu.
  $('weather-enabled').addEventListener('change', event => { if (panel.open) showCategory('weather'); change({ weather_enabled: event.target.checked }); });
  $('gmail-enabled').addEventListener('change', event => { if (panel.open) showCategory('gmail'); change({ gmail_enabled: event.target.checked }); });
  $('temperature-unit').addEventListener('change', event => change({ fahrenheit: event.target.value === 'fahrenheit' }));
  $('location-mode').addEventListener('change', event => change({ automatic_location: event.target.value === 'automatic' }));
  function searchCities() {
    const query = $('city-query').value.trim(); if (query.length < 2) return;
    cityPending = true; cityQuery = query; cities = []; renderCities();
    send('cities', { query });
  }
  $('city-search').addEventListener('click', searchCities);
  $('city-query').addEventListener('keydown', event => { if (event.key === 'Enter') { event.preventDefault(); searchCities(); } });
  $('city-query').addEventListener('input', () => { cities = []; cityPending = false; cityQuery = ''; renderCities(); });
  function renderCities() {
    $('city-results').replaceChildren();
    $('city-status').textContent = cityPending ? text('loading') : cityQuery && !cities.length ? text('noCities') : '';
    for (const city of cities) {
      const button = document.createElement('button'); button.type = 'button'; button.textContent = cityName(city);
      button.addEventListener('click', () => { change({ city, automatic_location: false }); cities = []; cityQuery = ''; renderCities(); $('city-query').focus(); });
      $('city-results').append(button);
    }
  }
  for (const id of ['location-request', 'weather-locate']) $(id).addEventListener('click', () => send('locate'));
  $('weather-configure').addEventListener('click', () => { showCategory('weather'); gear.click(); });
  $('weather-refresh').addEventListener('click', () => send('refresh_weather'));
  $('gmail-refresh').addEventListener('click', () => send('refresh_gmail'));
  for (const id of ['gmail-connect', 'gmail-widget-connect']) $(id).addEventListener('click', () => send('connect'));
  $('gmail-disconnect').addEventListener('click', () => send('disconnect'));
  $('gmail-cancel').addEventListener('click', () => send('cancel_connect'));
  $('gmail-open').addEventListener('click', () => send('open_gmail'));
  $('weather-attribution').addEventListener('click', () => window.dispatchEvent(new CustomEvent('spark-new-tab-action', { detail: { action: 'navigate', input: 'https://open-meteo.com/' } })));

  function renderWeather() {
    const config = settings(), weather = snapshot.weather;
    $('weather-widget').hidden = !config.weather_enabled;
    $('weather-place').textContent = config.automatic_location ? text('currentLocation') : cityName(config.city);
    $('weather-locate').hidden = !config.automatic_location;
    $('weather-locate').disabled = snapshot.location_busy || saving;
    $('weather-configure').hidden = config.automatic_location || Boolean(config.city);
    $('weather-refresh').disabled = weather.busy || (!config.city && !config.automatic_location);
    const data = weather.data;
    $('weather-status').textContent = snapshot.location_busy ? text('locating') : weather.error ? errorText(weather.error) : weather.busy ? text('loading') : data ? `${text('updated')} ${date(new Date(data.updated * 1000), { hour: '2-digit', minute: '2-digit' })}` : config.automatic_location ? text('locationNeeded') : text('chooseCity');
    const key = JSON.stringify([data, config.fahrenheit, language]);
    if (key === weatherKey) return; weatherKey = key;
    $('weather-content').replaceChildren(); if (!data) return;
    const current = document.createElement('div'); current.className = 'weather-temperature';
    const value = document.createElement('span'); value.textContent = temperature(data.temperature); current.append(icon(data.code), value);
    const feels = document.createElement('p'); feels.textContent = `${text('feelsLike')} ${temperature(data.feels_like)}`;
    const days = document.createElement('div'); days.className = 'weather-days';
    for (const item of data.days) {
      const day = document.createElement('div'); day.className = 'weather-day';
      const name = document.createElement('span'); name.textContent = date(new Date(`${item.date}T12:00:00`), { weekday: 'short' });
      const range = document.createElement('span'); range.textContent = `${temperature(item.min)} / ${temperature(item.max)}`;
      day.append(name, icon(item.code), range); days.append(day);
    }
    $('weather-content').append(current, feels, days);
  }
  function renderGmail() {
    const mail = snapshot.gmail, data = mail.data;
    $('gmail-widget').hidden = !settings().gmail_enabled;
    $('gmail-account').textContent = mail.email ?? ''; $('gmail-account').title = mail.email ?? '';
    $('gmail-unread').textContent = data ? text('unread').replace('{count}', data.unread) : '';
    const status = mail.connecting ? text('connecting') : mail.error ? errorText(mail.error) : !mail.configured ? text('notConfigured') : !mail.email ? text('notConnected') : mail.busy ? text('loading') : data?.messages.length === 0 ? text('inboxEmpty') : data ? `${text('updated')} ${date(new Date(data.updated * 1000), {hour:'2-digit',minute:'2-digit'})}` : '';
    $('gmail-status').textContent = status; $('gmail-config-status').textContent = status;
    for (const id of ['gmail-connect', 'gmail-widget-connect']) { $(id).hidden = Boolean(mail.email) && mail.error !== 'reconnect'; $(id).disabled = !mail.configured || mail.connecting || saving; }
    $('gmail-cancel').hidden = !mail.connecting;
    $('gmail-disconnect').hidden = !mail.email;
    $('gmail-open').hidden = !mail.email;
    $('gmail-refresh').disabled = !mail.email || mail.busy || mail.connecting;
    const key = JSON.stringify([data, language]); if (key === gmailKey) return; gmailKey = key;
    $('gmail-messages').replaceChildren();
    for (const item of data?.messages ?? []) {
      const row = document.createElement('li'); row.className = `gmail-message${item.unread ? ' unread' : ''}`;
      const sender = document.createElement('span'); sender.className = 'mail-sender'; sender.textContent = item.sender || text('unknownSender'); sender.title = sender.textContent;
      const subject = document.createElement('span'); subject.textContent = item.subject || text('noSubject'); subject.title = subject.textContent;
      const time = document.createElement('time'); time.dateTime = new Date(item.date * 1000).toISOString(); time.textContent = date(new Date(item.date * 1000), { month: 'short', day: 'numeric', hour:'2-digit', minute:'2-digit' });
      row.setAttribute('aria-label', `${item.unread ? text('unreadMessage') + '. ' : ''}${sender.textContent}. ${subject.textContent}. ${time.textContent}`);
      row.append(sender, subject, time); $('gmail-messages').append(row);
    }
  }
  function syncWidgetsVisibility() {
    const config = settings();
    const weatherOn = Boolean(config?.weather_enabled);
    const gmailOn = Boolean(config?.gmail_enabled);
    const spotifyOn = Boolean(config?.spotify_enabled);
    const youtubeOn = Boolean(config?.youtube_enabled && config?.youtube_new_tab !== false);
    const discordOn = Boolean(config?.discord_new_tab && snapshot?.discord_supported);
    const clockCard = $('clock-card-widget');
    const calendar = $('calendar-widget');
    const timer = $('timer-widget');
    const leftHost = $('widgets-left');
    const rightHost = $('widgets-right');
    const calendarVisible = Boolean(calendar && !calendar.hidden);
    const calendarOnLeft = calendarVisible && leftHost && calendar.parentNode === leftHost;
    const calendarOnRight = calendarVisible && (!leftHost || calendar.parentNode !== leftHost);
    const timerVisible = Boolean(timer && !timer.hidden);
    const timerOnLeft = timerVisible && leftHost && timer.parentNode === leftHost;
    const timerOnRight = timerVisible && (!leftHost || timer.parentNode !== leftHost);
    const sysusage = $('sysusage-widget');
    const sysusageVisible = Boolean(sysusage && !sysusage.hidden);
    const sysusageOnLeft = sysusageVisible && leftHost && sysusage.parentNode === leftHost;
    const sysusageOnRight = sysusageVisible && (!leftHost || sysusage.parentNode !== leftHost);
    if (leftHost) leftHost.hidden = !weatherOn && !spotifyOn && !youtubeOn && !discordOn && !calendarOnLeft && !timerOnLeft && !sysusageOnLeft;
    if (rightHost) rightHost.hidden = !gmailOn && !calendarOnRight && !timerOnRight && !sysusageOnRight;
    $('widgets').hidden = !weatherOn && !gmailOn && !spotifyOn && !youtubeOn && !discordOn && (!clockCard || clockCard.hidden) && !calendarVisible && !timerVisible && !sysusageVisible;
  }
  window.__sparkSyncWidgetsVisibility = syncWidgetsVisibility;

  function render() {
    if (!snapshot) return;
    const config = settings();
    gear.disabled = false;
    syncWidgetsVisibility();
    window.__sparkSpotifyRender?.(config, snapshot.spotify, saving);
    window.__sparkYoutubeRender?.(config, snapshot.youtube, saving);
    window.__sparkDiscordRender?.(config, snapshot.discord, saving, Boolean(snapshot.discord_supported));
    window.__sparkAudioRender?.(config.audio_background, saving);
    $('weather-enabled').checked = config.weather_enabled; $('gmail-enabled').checked = config.gmail_enabled;
    $('weather-options').hidden = !config.weather_enabled; $('gmail-options').hidden = !config.gmail_enabled;
    $('location-mode').value = config.automatic_location ? 'automatic' : 'manual';
    $('manual-location').hidden = config.automatic_location; $('location-request').hidden = !config.automatic_location;
    $('location-request').disabled = snapshot.location_busy || saving;
    $('temperature-unit').value = config.fahrenheit ? 'fahrenheit' : 'celsius';
    $('selected-city').textContent = cityName(config.city);
    renderWeather(); renderGmail();
  }
  window.addEventListener('spark-new-tab', event => {
    labels = event.detail.labels; language = event.detail.preferences.language;
    for (const node of document.querySelectorAll('[data-label]')) {
      const value = text(node.dataset.label);
      if (node.classList.contains('icon-button')) { node.title = value; node.setAttribute('aria-label', value); }
      else node.textContent = value;
    }
    gear.title = text('settings'); gear.setAttribute('aria-label', text('settings'));
    $('city-query').placeholder = text('cityPlaceholder'); $('city-query').setAttribute('aria-label', text('cityPlaceholder'));
    $('weather-heading').textContent = text('weather'); render();
    showCategory(currentCategory);
  });
  window.addEventListener('spark-new-tab-widgets', event => {
    if (event.detail?.staleSnapshot) return;
    // The PC usage widget asks every couple of seconds and draws its own answer (system-usage.js): the rest of the
    // page only keeps the newer snapshot, without drawing everything again or showing its errors here.
    if (event.detail?.operation === 'system_usage_read') { if (!event.detail.action_error) snapshot = event.detail; return; }
    snapshot = event.detail;
    if (snapshot.action_error || snapshot.settings_error) {
      $('settings-status').textContent = errorText(snapshot.action_error ?? snapshot.settings_error, snapshot.operation);
      if (saving && (snapshot.operation === 'save' || snapshot.settings_error)) { saving = false; desired = null; }
      if (cityPending && snapshot.operation === 'cities') { cityPending = false; $('city-status').textContent = errorText(snapshot.action_error); }
    } else if (saving && snapshot.revision > saveRevision) {
      saving = false;
      if (sameValue(desired, snapshot.settings)) desired = null;
      flush();
    }
    if (snapshot.cities && snapshot.city_query?.trim() === $('city-query').value.trim()) {
      cities = snapshot.cities; cityQuery = snapshot.city_query; cityPending = false; renderCities();
    }
    render();
  });
})();
