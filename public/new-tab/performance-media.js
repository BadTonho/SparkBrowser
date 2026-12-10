// Performance mode keeps the new tab background still: a background video is paused on the frame it shows, and a
// background picture (an animated GIF, such as a Wallpaper Engine scene preview) is replaced by a copy of its
// current frame drawn once on a canvas. Both move again when the mode is turned off. The pictures and videos are
// still chosen and framed by wallpaper.js and background-schedule.js; this only stops them from moving.
(() => {
  if (typeof document === 'undefined' || typeof window === 'undefined') return;
  const $ = id => document.getElementById(id);
  const VIDEOS = ['wallpaper-video', 'schedule-wallpaper-video'];
  const IMAGES = ['wallpaper-image', 'schedule-wallpaper-image'];
  const still = () => Boolean(window.__sparkPerformanceMode?.());
  const logFailure = (context, error) => window.__sparkLogIgnored?.(new Error(`${context}: ${error?.message ?? error}`, { cause: error }));
  const canvases = new Map();
  // Only a real change is written: the picture's `style` is observed, and writing the same value again must not
  // start another round.
  const setVisibility = (node, value) => { if (node.style.visibility !== value) node.style.visibility = value; };

  function holdVideo(video) {
    if (!video) return;
    if (still()) { if (!video.paused) video.pause(); return; }
    if (video.paused && !video.hidden && video.getAttribute('src')) {
      try { video.play()?.catch(error => logFailure('Performance mode: resume background video', error)); }
      catch (error) { logFailure('Performance mode: resume background video', error); }
    }
  }

  function canvasFor(image) {
    let canvas = canvases.get(image);
    if (!canvas) {
      canvas = document.createElement('canvas');
      canvas.className = 'performance-still';
      canvas.setAttribute('aria-hidden', 'true');
      canvas.hidden = true;
      image.after(canvas);
      canvases.set(image, canvas);
    }
    return canvas;
  }

  function holdImage(image) {
    if (!image) return;
    const canvas = canvases.get(image);
    const showing = !image.hidden && image.getAttribute('src') && image.complete && image.naturalWidth > 0;
    if (!still() || !showing) {
      if (canvas) {
        canvas.hidden = true;
        canvas.width = 0;
        canvas.height = 0;
        delete canvas.dataset.source;
      }
      setVisibility(image, '');
      return;
    }
    const target = canvasFor(image);
    try {
      if (target.dataset.source !== image.currentSrc || target.width !== image.naturalWidth || target.height !== image.naturalHeight) {
        target.width = image.naturalWidth;
        target.height = image.naturalHeight;
        target.getContext('2d')?.drawImage(image, 0, 0);
        target.dataset.source = image.currentSrc;
      }
      // The copy takes the place and the framing (zoom, position) the picture has.
      target.style.cssText = image.style.cssText;
      target.style.visibility = '';
      target.hidden = false;
      setVisibility(image, 'hidden');
    } catch (error) {
      // The picture keeps moving rather than disappearing.
      target.hidden = true;
      setVisibility(image, '');
      logFailure('Performance mode: hold background picture', error);
    }
  }

  function apply() {
    for (const id of VIDEOS) holdVideo($(id));
    for (const id of IMAGES) holdImage($(id));
  }

  function init() {
    for (const id of VIDEOS) {
      const video = $(id);
      // wallpaper.js and the time-of-day schedule start their videos themselves; in performance mode they stop again.
      video?.addEventListener('play', () => { if (still()) video.pause(); });
    }
    for (const id of IMAGES) {
      const image = $(id);
      if (!image) continue;
      image.addEventListener('load', () => holdImage(image));
      if (typeof MutationObserver === 'function') {
        // A new picture, a new framing or the picture being hidden is followed by the copy. Setting `visibility`
        // here changes `style` too, so the observer only redraws when what it would copy has changed.
        new MutationObserver(() => holdImage(image)).observe(image, { attributes: true, attributeFilter: ['src', 'hidden', 'style'] });
      }
    }
    window.addEventListener('spark-performance-mode', apply);
    apply();
  }

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init);
  else init();
})();
