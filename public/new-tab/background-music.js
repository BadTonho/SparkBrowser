// The new tab's background music: a file the user chose, a page playing in a tab, or the sound of
// the background video. Settings are saved by Rust with the Audio equalizer's (`audio_background.music`).
// For a file or the background video the page measures the sound itself and feeds the equalizer;
// for a tab, Spark's native capture follows that tab.
(() => {
  const $ = id => document.getElementById(id);
  const log = (context, error) => window.__sparkLogIgnored?.(new Error(`Background music, ${context}: ${error?.message ?? error}`, { cause: error }));
  const defaults = { source: 'none', playback: 'new_tab', volume: 70, link: null, tab_id: null };
  const SLOT = 'music';
  const UPDATED_KEY = 'spark_music_updated';
  const player = $('background-music');
  if (!player || !$('music-settings')) return;
  let music = { ...defaults }, labels = {}, privateWindow = false, saving = false;
  let fileUrl = null, fileName = '', fileState = 'unknown', fileLoading = null;
  let userPaused = false, tabPlaying = false, tabStarted = false, tabsList = null, statusKey = '';
  const text = key => labels[`newtab.widgets.${key}`] ?? key;
  const send = (operation, data = {}) => window.dispatchEvent(new CustomEvent('spark-new-tab-action', { detail: { action: 'widgets', operation, data } }));
  const change = patch => window.dispatchEvent(new CustomEvent('spark-audio-setting', { detail: { music: { ...music, ...patch } } }));
  const status = key => { statusKey = key; const node = $('music-status'); const value = key ? text(key) : ''; if (node.textContent !== value) node.textContent = value; };

  // ---- Which background video is on screen (the time-of-day one wins over the chosen one).
  const shown = el => Boolean(el && (el.currentSrc || el.src) && !el.hidden && !el.closest('[hidden]'));
  const backgroundVideos = () => [...document.querySelectorAll('#schedule-wallpaper video, #wallpaper-container video')];
  const shownVideo = () => backgroundVideos().find(shown) ?? null;

  // ---- Should the music play right now?
  const wanted = () => !privateWindow && music.source !== 'none' && !userPaused
    && (music.playback === 'continuous' || !document.hidden);

  // ---- File source.
  async function loadFile() {
    if (fileLoading) return fileLoading;
    fileLoading = (async () => {
      try {
        const media = await window.__sparkWallpaperMedia?.load(SLOT);
        if (fileUrl) { URL.revokeObjectURL(fileUrl); fileUrl = null; }
        if (media?.mediaType === 'audio' && media.blob) {
          fileUrl = URL.createObjectURL(media.blob);
          fileName = media.name || '';
          fileState = 'ready';
          player.src = fileUrl;
        } else {
          fileName = ''; fileState = 'none';
          player.removeAttribute('src');
          player.load();
        }
      } catch (error) {
        fileState = 'none';
        log('load the saved music file', error);
      } finally {
        fileLoading = null;
        render();
      }
    })();
    return fileLoading;
  }
  async function chooseFile(file) {
    if (!file) return;
    status('musicSaving');
    try {
      await window.__sparkWallpaperMedia.save(SLOT, file, { audio: true });
      try { localStorage.setItem(UPDATED_KEY, Date.now().toString()); } catch (error) { log('tell other new tabs about the file', error); }
      userPaused = false;
      await loadFile();
      status('');
      if (music.source !== 'file') change({ source: 'file' });
    } catch (error) {
      status(error?.code ?? 'musicFileError');
      log('save the chosen music file', error);
    }
  }
  async function removeFile() {
    try {
      await window.__sparkWallpaperMedia.remove(SLOT);
      try { localStorage.setItem(UPDATED_KEY, Date.now().toString()); } catch (error) { log('tell other new tabs about the removal', error); }
    } catch (error) { log('remove the music file', error); }
    await loadFile();
    if (music.source === 'file') change({ source: 'none' });
  }

  // ---- Equalizer: measure the file or the background video on the page.
  let audioContext = null, analyser = null, bins = null, timer = 0, analysed = null, streamSource = null;
  const elementSources = new WeakMap();
  // WebAudio may only read media of this page; reading anything else would silence it.
  function readable(el) {
    try { const url = new URL(el.currentSrc || el.src, location.href); return url.protocol === 'blob:' || url.origin === location.origin; }
    catch { return false; }
  }
  function local(active) {
    if (Boolean(window.__sparkAudioLocal) === active) return;
    window.__sparkAudioLocal = active;
    window.dispatchEvent(new CustomEvent('spark-audio-local', { detail: { active } }));
  }
  function stopAnalysis() {
    if (timer) window.clearInterval(timer);
    timer = 0;
    try { streamSource?.disconnect(); } catch (error) { log('disconnect the captured sound', error); }
    streamSource = null;
    const node = analysed && elementSources.get(analysed);
    if (node && analyser) { try { node.disconnect(analyser); } catch { /* not connected to the analyser */ } }
    analysed = null;
    local(false);
  }
  async function startAnalysis(el) {
    if (analysed === el && timer) return;
    stopAnalysis();
    if (typeof AudioContext !== 'function' || !readable(el) || el.paused) return;
    try {
      audioContext ??= new AudioContext();
      if (audioContext.state !== 'running') await Promise.race([audioContext.resume(), new Promise(resolve => setTimeout(resolve, 400))]);
      analyser ??= Object.assign(audioContext.createAnalyser(), { fftSize: 2048, smoothingTimeConstant: 0 });
      bins = new Float32Array(analyser.frequencyBinCount);
      if (typeof el.captureStream === 'function') {
        const stream = el.captureStream();
        if (!stream.getAudioTracks().length) return; // Tried again when the element plays.
        streamSource = audioContext.createMediaStreamSource(stream);
        streamSource.connect(analyser);
      } else {
        // WebKit cannot capture an element: route it through WebAudio, which then plays it. A context
        // that is not running would silence it, so only a running one is used.
        if (audioContext.state !== 'running') return;
        let node = elementSources.get(el);
        if (!node) { node = audioContext.createMediaElementSource(el); node.connect(audioContext.destination); elementSources.set(el, node); }
        node.connect(analyser);
      }
    } catch (error) {
      log('start measuring the music for the equalizer', error);
      return;
    }
    analysed = el;
    local(true);
    timer = window.setInterval(frame, 50);
  }
  // 32 bands from 20 Hz to 16 kHz, as the native equalizer measures them.
  function frame() {
    if (!analyser || !analysed) return;
    analyser.getFloatFrequencyData(bins);
    const rate = audioContext.sampleRate, size = analyser.fftSize, bands = new Array(32);
    for (let band = 0; band < 32; band++) {
      const low = 20 * 800 ** (band / 32), high = 20 * 800 ** ((band + 1) / 32);
      const first = Math.max(1, Math.floor(low * size / rate)), last = Math.min(size / 2, Math.ceil(high * size / rate));
      let power = 0;
      for (let i = first; i < Math.max(last, first + 1); i++) if (Number.isFinite(bins[i])) power += 10 ** (bins[i] / 10);
      bands[band] = Math.min(1, Math.max(0, (10 * Math.log10(Math.max(power, 1e-12)) + 60) / 60));
    }
    window.dispatchEvent(new CustomEvent('spark-audio-frame', { detail: { status: 'ready', bands, local: true } }));
  }

  // ---- Apply what should be playing.
  function sync() {
    const play = wanted();
    const volume = Math.min(1, Math.max(0, music.volume / 100));
    // File.
    if (music.source === 'file' && play && fileState === 'ready') {
      player.volume = volume;
      if (player.paused) player.play().then(() => { if (statusKey === 'musicBlocked') status(''); }).catch(error => {
        if (error?.name === 'NotAllowedError') status('musicBlocked');
        else if (error?.name !== 'AbortError') log('play the music file', error);
      });
    } else if (!player.paused) player.pause();
    // Background video: only the one on screen has sound, and only for this source.
    const video = music.source === 'video' ? shownVideo() : null;
    for (const el of backgroundVideos()) {
      const audible = el === video && play;
      if (audible) el.volume = volume;
      if (el.muted === audible) el.muted = !audible;
    }
    // Equalizer.
    const measured = music.source === 'file' && play ? player : video && play ? video : null;
    if (measured) void startAnalysis(measured); else stopAnalysis();
    renderToggle();
  }

  // ---- Tab source.
  function openLink() {
    const url = $('music-link').value.trim();
    try { const parsed = new URL(url); if (!['http:', 'https:'].includes(parsed.protocol)) throw new Error('scheme'); }
    catch { status('musicLinkInvalid'); return; }
    status('musicOpening');
    send('music_open', { url });
  }
  function renderTabs() {
    const list = $('music-tabs');
    list.replaceChildren();
    if (!tabsList) return;
    if (!tabsList.length) { const empty = document.createElement('p'); empty.textContent = text('musicTabsNone'); list.append(empty); return; }
    for (const tab of tabsList) {
      const button = document.createElement('button');
      button.type = 'button'; button.className = 'music-tab'; button.setAttribute('role', 'option');
      button.setAttribute('aria-selected', String(tab.id === music.tab_id));
      const title = document.createElement('span'); title.className = 'music-tab-title'; title.textContent = tab.title || tab.url;
      const host = document.createElement('span'); host.className = 'music-tab-host';
      try { host.textContent = new URL(tab.url).host; } catch { host.textContent = ''; }
      button.append(title, host);
      if (tab.audible) { const badge = document.createElement('span'); badge.className = 'music-tab-playing'; badge.textContent = text('musicTabPlaying'); button.append(badge); }
      button.addEventListener('click', () => {
        userPaused = false; tabStarted = true; tabPlaying = true;
        change({ source: 'tab', link: tab.url, tab_id: tab.id });
        send('music_play');
      });
      list.append(button);
    }
  }
  window.addEventListener('spark-new-tab-widgets', event => {
    const detail = event.detail ?? {};
    if (!String(detail.operation ?? '').startsWith('music_')) return;
    if (detail.operation === 'music_tabs') { tabsList = Array.isArray(detail.music_tabs) ? detail.music_tabs : []; renderTabs(); return; }
    if (detail.action_error) {
      if (detail.action_error !== 'cancelled') status(detail.action_error === 'invalid_link' ? 'musicLinkInvalid' : detail.action_error === 'music_tab_gone' ? 'musicTabGone' : 'musicNotPlaying');
      if (detail.operation === 'music_play') tabPlaying = false;
      renderToggle();
      return;
    }
    if (detail.music_tab?.id) {
      tabPlaying = detail.music_started !== false;
      status(tabPlaying ? '' : 'musicNotPlaying');
      change({ source: 'tab', link: detail.music_tab.url, tab_id: detail.music_tab.id });
    } else if (detail.operation === 'music_open' || detail.operation === 'music_play') status('');
    renderToggle();
  });

  // ---- Play/pause button.
  function playing() {
    if (music.source === 'tab') return tabPlaying;
    return wanted();
  }
  function renderToggle() {
    const button = $('music-toggle');
    const value = text(playing() ? 'musicPause' : 'musicPlay');
    if (button.textContent !== value) button.textContent = value;
    button.disabled = saving || music.source === 'none' || (music.source === 'tab' && !music.link && !music.tab_id) || (music.source === 'file' && fileState !== 'ready');
  }
  $('music-toggle').addEventListener('click', () => {
    if (music.source === 'tab') {
      tabPlaying = !tabPlaying;
      send(tabPlaying ? 'music_play' : 'music_pause');
      renderToggle();
      return;
    }
    userPaused = !userPaused;
    if (!userPaused && audioContext?.state === 'suspended') audioContext.resume().catch(error => log('resume the audio analysis', error));
    sync();
  });

  // ---- Settings panel.
  function render() {
    $('music-settings').hidden = privateWindow;
    for (const radio of document.querySelectorAll('input[name="music-source"]')) { radio.checked = radio.value === music.source; radio.disabled = saving; }
    for (const radio of document.querySelectorAll('input[name="music-playback"]')) { radio.checked = radio.value === music.playback; radio.disabled = saving; }
    $('music-options').hidden = music.source === 'none';
    $('music-volume').value = String(music.volume);
    $('music-volume-value').textContent = `${music.volume}%`;
    $('music-file').hidden = music.source !== 'file';
    $('music-file-name').textContent = fileState === 'ready' ? (fileName || text('musicFileChosen')) : text('musicFileNone');
    $('music-file-remove').disabled = fileState !== 'ready';
    $('music-tab').hidden = music.source !== 'tab';
    if (document.activeElement !== $('music-link')) $('music-link').value = music.link ?? '';
    $('music-link').placeholder = text('musicLinkPlaceholder');
    $('music-video-hint').hidden = music.source !== 'video';
    $('music-continuous-hint').hidden = music.playback !== 'continuous' || !['file', 'video'].includes(music.source);
    if (music.source === 'video' && !shownVideo()) status('musicNoVideo');
    else if (statusKey === 'musicNoVideo') status('');
    renderTabs();
    sync();
  }
  function apply(value, isSaving = false) {
    const previous = music;
    music = { ...defaults, ...(value?.music ?? {}) };
    saving = Boolean(isSaving);
    if (previous.source !== music.source) { userPaused = false; if (music.source !== 'tab') { tabPlaying = false; tabStarted = false; } }
    if (music.source === 'file' && fileState === 'unknown') void loadFile();
    // "Only on the new tab": the page asks once; Spark then plays it while a new tab shows (and
    // opens the saved link again if its tab was closed).
    if (!privateWindow && music.source === 'tab' && music.playback === 'new_tab' && !tabStarted && !document.hidden && (music.link || music.tab_id)) {
      tabStarted = true; tabPlaying = true; send('music_play');
    }
    render();
  }
  const previousRender = window.__sparkAudioRender;
  window.__sparkAudioRender = (value, isSaving = false) => {
    const result = previousRender?.(value, isSaving);
    apply(value, isSaving);
    return result;
  };
  for (const radio of document.querySelectorAll('input[name="music-source"]')) radio.addEventListener('change', event => {
    const source = event.target.value;
    if (source === 'tab') { tabsList = null; send('music_tabs'); }
    change({ source });
  });
  for (const radio of document.querySelectorAll('input[name="music-playback"]')) radio.addEventListener('change', event => change({ playback: event.target.value }));
  $('music-volume').addEventListener('input', event => { music = { ...music, volume: Number(event.target.value) }; $('music-volume-value').textContent = `${music.volume}%`; sync(); });
  $('music-volume').addEventListener('change', event => change({ volume: Number(event.target.value) }));
  $('music-file-choose').addEventListener('click', () => $('music-file-input').click());
  $('music-file-input').addEventListener('change', event => { const file = event.target.files?.[0]; event.target.value = ''; void chooseFile(file); });
  $('music-file-remove').addEventListener('click', () => void removeFile());
  $('music-link-open').addEventListener('click', openLink);
  $('music-link').addEventListener('keydown', event => { if (event.key === 'Enter') { event.preventDefault(); openLink(); } });
  $('music-tabs-refresh').addEventListener('click', () => { tabsList = null; renderTabs(); send('music_tabs'); });

  window.addEventListener('spark-new-tab', event => {
    labels = event.detail.labels ?? labels;
    privateWindow = Boolean(event.detail.private);
    render();
  });
  // Another new tab chose or removed the file.
  window.addEventListener('storage', event => { if (event.key === UPDATED_KEY) { fileState = 'unknown'; void loadFile(); } });
  document.addEventListener('visibilitychange', sync);
  // The background changes (another video, the time of day, Wallpaper Engine): follow the one shown.
  for (const name of ['loadeddata', 'playing', 'emptied']) document.addEventListener(name, event => { if (event.target instanceof HTMLMediaElement) sync(); }, true);
  window.addEventListener('pagehide', () => { stopAnalysis(); player.pause(); });
  // Autoplay may need a gesture: the next click on the page starts what is waiting.
  document.addEventListener('pointerdown', () => {
    if (audioContext?.state === 'suspended') audioContext.resume().catch(error => log('resume the audio analysis', error));
    if (statusKey === 'musicBlocked') sync();
  }, true);
})();
