(() => {
  // What Wallpaper Engine gives a web wallpaper, enough for it to run in Spark's new tab: its
  // settings (the defaults from project.json), whether it is paused, and the sound as 128 levels.
  const properties = __SPARK_WE_PROPERTIES__;
  const audio = [];
  let paused = false;
  const listener = () => window.wallpaperPropertyListener;
  const call = (name, value) => {
    try { listener()?.[name]?.(value); } catch (error) { console.error(error); }
  };
  window.wallpaperRegisterAudioListener = fn => { if (typeof fn === 'function') audio.push(fn); };
  for (const name of ['wallpaperRegisterMediaStatusListener', 'wallpaperRegisterMediaPropertiesListener', 'wallpaperRegisterMediaThumbnailListener',
    'wallpaperRegisterMediaPlaybackListener', 'wallpaperRegisterMediaTimelineListener', 'wallpaperRequestRandomFileForProperty']) window[name] = () => {};
  // Wallpapers set their listener while their scripts run; Wallpaper Engine calls it after loading.
  const start = () => setTimeout(() => {
    call('applyGeneralProperties', { fps: 30 });
    call('applyUserProperties', properties);
  });
  if (document.readyState === 'complete') start(); else window.addEventListener('load', start, { once: true });
  const pause = value => { if (paused !== value) { paused = value; call('setPaused', value); } };
  document.addEventListener('visibilitychange', () => pause(document.hidden));
  window.addEventListener('message', event => {
    if (event.source !== window.parent) return;
    const data = event.data;
    if (data?.type === 'spark-we-audio' && Array.isArray(data.bands) && data.bands.length === 32) {
      // 64 levels for the left channel, then 64 for the right: Spark's 32 bands, each twice.
      const half = Array.from({ length: 64 }, (_, i) => Math.min(1, Math.max(0, Number(data.bands[i >> 1]) || 0)));
      const values = half.concat(half);
      for (const fn of audio) { try { fn(values); } catch (error) { console.error(error); } }
    } else if (data?.type === 'spark-we-paused') pause(Boolean(data.paused));
  });
})();
