// A still copy of what the new tab shows over its background (the clock, the search bar, the shortcuts and the
// widgets), drawn small inside another element: the pictures of the wallpaper presets put it over their background,
// so a preset shows how the whole page would look.
//
// The copy lives in a shadow root with the page's own style sheets, so the page's ids and rules apply to it without
// clashing with the real page. `html` and `body` stand-ins carry the page's attributes (theme, window style), and
// `:root` rules are read as `html` rules. Nothing in it runs or loads: scripts, sound, video, frames and hidden parts
// are left out, canvases are copied as pictures, and the whole copy is inert.
(() => {
  const LAYERS = ['#widgets', 'body > main'];
  const LEFT_OUT = 'script, audio, video, iframe, object, embed, template, dialog, [hidden]';
  const log = (context, error) => window.__sparkLogIgnored?.(new Error(`Page snapshot, ${context}: ${error?.message ?? error}`, { cause: error }));
  const constructable = typeof CSSStyleSheet === 'function' && typeof ShadowRoot === 'function' && 'adoptedStyleSheets' in ShadowRoot.prototype;
  let snapshot = null;
  let version = 0;

  // Copies the pictures of the canvases of `from` into the same canvases of `to` (same tree, same order).
  function copyCanvases(from, to) {
    const sources = from.querySelectorAll('canvas'), targets = to.querySelectorAll('canvas');
    sources.forEach((source, index) => {
      const target = targets[index];
      if (!target || !source.width || !source.height) return;
      try {
        target.width = source.width;
        target.height = source.height;
        target.getContext('2d')?.drawImage(source, 0, 0);
      } catch (error) { log(`copying the canvas ${source.id || source.className || index}`, error); }
    });
  }

  function styleSheets() {
    const list = [];
    for (const sheet of document.styleSheets) {
      let text;
      try { text = [...sheet.cssRules].map(rule => rule.cssText).join('\n'); }
      catch (error) { log(`reading the style sheet ${sheet.href ?? 'inline'}`, error); continue; }
      // The page's variables and base colors are set on `:root`; in the copy they belong to the `html` stand-in.
      list.push({ text: text.replace(/:root\b/g, 'html'), base: sheet.href || location.href });
    }
    const own = ':host { position:absolute; inset:0; overflow:hidden; pointer-events:none; contain:strict; }'
      + ' .snapshot-frame { position:absolute; left:50%; top:50%; overflow:hidden; transform-origin:center; }'
      + ' .snapshot-frame > html { display:block; width:100%; height:100%; overflow:hidden; }';
    list.push({ text: own, base: location.href });
    if (!constructable) return { texts: list.map(item => item.text) };
    return {
      sheets: list.flatMap(item => {
        try { const sheet = new CSSStyleSheet({ baseURL: item.base }); sheet.replaceSync(item.text); return [sheet]; }
        catch (error) { log(`preparing the style sheet ${item.base}`, error); return []; }
      }),
    };
  }

  /** Takes a new copy of the page as it is now. Old copies already shown keep what they had. */
  function take() {
    try {
      const layers = [];
      for (const selector of LAYERS) {
        const original = document.querySelector(selector);
        if (!original || original.hidden) continue;
        const copy = original.cloneNode(true);
        copyCanvases(original, copy);
        copy.querySelectorAll(LEFT_OUT).forEach(node => node.remove());
        copy.querySelectorAll('[autofocus]').forEach(node => node.removeAttribute('autofocus'));
        // The search box shows what is typed in the real one.
        const search = copy.querySelector('#search');
        if (search) search.setAttribute('value', '');
        layers.push(copy);
      }
      snapshot = { layers, styles: styleSheets(), width: Math.max(1, window.innerWidth), height: Math.max(1, window.innerHeight) };
      version++;
    } catch (error) {
      log('copying the page', error);
      snapshot = null;
    }
    return snapshot;
  }

  const attributesOf = node => [...(node?.attributes ?? [])].filter(attribute => attribute.name !== 'id' && attribute.name !== 'hidden');

  /** Puts a copy of the page into `host`, scaled to cover it. Returns `host`, or null when there is nothing to show. */
  function mount(host) {
    const current = snapshot ?? take();
    if (!current || !current.layers.length) return null;
    try {
      const root = host.shadowRoot ?? host.attachShadow({ mode: 'open' });
      if (current.styles.sheets) root.adoptedStyleSheets = current.styles.sheets;
      const parts = current.styles.texts ? current.styles.texts.map(text => Object.assign(document.createElement('style'), { textContent: text })) : [];
      const frame = document.createElement('div');
      frame.className = 'snapshot-frame';
      frame.style.width = `${current.width}px`;
      frame.style.height = `${current.height}px`;
      const html = document.createElement('html'), body = document.createElement('body');
      for (const attribute of attributesOf(document.documentElement)) html.setAttribute(attribute.name, attribute.value);
      for (const attribute of attributesOf(document.body)) body.setAttribute(attribute.name, attribute.value);
      // The page's own background is the preset's picture under the copy.
      html.style.setProperty('background', 'transparent', 'important');
      body.style.setProperty('background', 'transparent', 'important');
      for (const layer of current.layers) {
        const copy = layer.cloneNode(true);
        copyCanvases(layer, copy);
        body.appendChild(copy);
      }
      html.appendChild(body);
      frame.appendChild(html);
      root.replaceChildren(...parts, frame);
      host.inert = true;
      host.setAttribute('aria-hidden', 'true');
      // Scaled to cover the box, centered, like the background under it.
      const fit = () => {
        const width = host.clientWidth, height = host.clientHeight;
        if (!width || !height) return;
        frame.style.transform = `translate(-50%, -50%) scale(${Math.max(width / current.width, height / current.height)})`;
      };
      if (typeof ResizeObserver === 'function') new ResizeObserver(fit).observe(host);
      fit();
      return host;
    } catch (error) {
      log('showing the copy of the page', error);
      return null;
    }
  }

  window.__sparkPageSnapshot = { take, mount, version: () => version };
})();
