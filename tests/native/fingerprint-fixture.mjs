// Pages and measurements for the fingerprinting protection in frames.

/**
 * What a script sees in the window `w`. A function that is no longer native was replaced by the
 * protection. It is sent into pages as source text, so it must not use anything outside itself.
 */
export function measure(w) {
  const patched = fn => !/\[native code\]/.test(Function.prototype.toString.call(fn));
  return {
    canvas: patched(w.CanvasRenderingContext2D.prototype.getImageData),
    webgl: patched(w.WebGLRenderingContext.prototype.getParameter),
    // Absent outside secure contexts.
    audio: w.AudioBuffer ? patched(w.AudioBuffer.prototype.getChannelData) : null,
    cores: w.navigator.hardwareConcurrency,
  };
}

/** A script that measures its own window and tells the page that made the frame. */
export const reporter = name => `parent.postMessage({ sparkMeasure: '${name}', seen: (${measure})(window) }, '*');`;

/** Serves the page that loads the frames, and a frame that reports on itself. */
export function handleFingerprintPage(url, response) {
  const frame = url.pathname === '/page/fingerprint-frame';
  if (!frame && url.pathname !== '/page/fingerprint') return false;
  response.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store' }).end(frame
    ? `<!doctype html><script>${reporter('cross')}</script>`
    : '<!doctype html><title>Fingerprint fixture</title><body></body>');
  return true;
}
