(() => {
  if (window.__sparkFingerprintShieldInstalled) return;
  Object.defineProperty(window, "__sparkFingerprintShieldInstalled", { value: true });

  // Deterministic per-document session noise so fingerprinting hashes vary across sessions without breaking rendering.
  const seed = (Math.random() * 0x7fffffff) | 1;
  const jitter = (i) => (((seed ^ (i * 2654435761)) >>> 0) % 3) - 1;

  try {
    const origGetImageData = CanvasRenderingContext2D.prototype.getImageData;
    if (typeof origGetImageData === "function") {
      CanvasRenderingContext2D.prototype.getImageData = function (...args) {
        const data = origGetImageData.apply(this, args);
        const buf = data && data.data;
        if (buf && buf.length >= 16) {
          for (let i = 0; i < Math.min(buf.length, 64); i += 16) {
            buf[i] = Math.max(0, Math.min(255, buf[i] + jitter(i)));
          }
        }
        return data;
      };
    }
  } catch {}

  try {
    const patchWebGL = (proto) => {
      if (!proto || typeof proto.getParameter !== "function") return;
      const orig = proto.getParameter;
      proto.getParameter = function (param) {
        // UNMASKED_VENDOR_WEBGL / UNMASKED_RENDERER_WEBGL
        if (param === 0x9245) return "Generic Vendor";
        if (param === 0x9246) return "Generic Renderer";
        return orig.call(this, param);
      };
    };
    if (typeof WebGLRenderingContext !== "undefined") patchWebGL(WebGLRenderingContext.prototype);
    if (typeof WebGL2RenderingContext !== "undefined") patchWebGL(WebGL2RenderingContext.prototype);
  } catch {}

  try {
    if (typeof AudioBuffer !== "undefined" && typeof AudioBuffer.prototype.getChannelData === "function") {
      const origChannel = AudioBuffer.prototype.getChannelData;
      AudioBuffer.prototype.getChannelData = function (channel) {
        const arr = origChannel.call(this, channel);
        if (arr && arr.length > 0) {
          arr[0] = arr[0] + jitter(channel + 1) * 1e-7;
        }
        return arr;
      };
    }
  } catch {}

  try {
    if ("hardwareConcurrency" in navigator) {
      Object.defineProperty(navigator, "hardwareConcurrency", { get: () => 4, configurable: true });
    }
    if ("deviceMemory" in navigator) {
      Object.defineProperty(navigator, "deviceMemory", { get: () => 8, configurable: true });
    }
  } catch {}
})();
