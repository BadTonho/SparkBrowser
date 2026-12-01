// Pages for the scriptlet injection prototype. Each one records, in its very first script, what an
// earlier injected scriptlet had already done.

const NONCE = 'spark-fixture';

// What a page script can observe. `pruned` is true when JSON.parse had already been wrapped.
const OBSERVE = `({
  constant: window.__sparkPrototypeConstant ?? null,
  probe: window.__sparkScriptletProbe ? { ...window.__sparkScriptletProbe } : null,
  pruned: !('sparkPrototypeAd' in JSON.parse('{"sparkPrototypeAd":1,"kept":2}')),
  leaked: typeof window.sparkPrototypeProbe,
})`;

// The first script of the top page. Frames answer with messages, which also works across origins.
// The blank frame is read in the same task that creates it, as a page hiding from a scriptlet would.
const TOP = `window.sparkSeen = ${OBSERVE};
window.sparkFrames = {};
addEventListener('message', event => { if (event.data?.sparkFrame) window.sparkFrames[event.data.sparkFrame] = event.data.seen; });`;

const FRAMES = `const other = location.hostname === '127.0.0.1' ? 'localhost' : '127.0.0.1';
for (const [name, source] of [['same', '/page/scriptlet-frame?name=same'], ['cross', '//' + other + ':' + location.port + '/page/scriptlet-frame?name=cross']]) {
  const frame = document.createElement('iframe'); frame.src = source; document.body.append(frame);
}
const blank = document.createElement('iframe'); document.body.append(blank);
window.sparkFrames.blank = { pruned: !('sparkPrototypeAd' in blank.contentWindow.JSON.parse('{"sparkPrototypeAd":1}')), constant: blank.contentWindow.__sparkPrototypeConstant ?? null };`;

/** Serves the prototype pages; `?csp` adds a policy that only allows the page's own nonce. */
export function handleScriptletPage(url, response) {
  if (url.pathname !== '/page/scriptlet-probe' && url.pathname !== '/page/scriptlet-frame') return false;
  const headers = { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store' };
  if (url.searchParams.has('csp')) headers['Content-Security-Policy'] = `script-src 'nonce-${NONCE}'`;
  const script = code => `<script nonce="${NONCE}">${code}</script>`;
  const body = url.pathname === '/page/scriptlet-frame'
    ? script(`parent.postMessage({ sparkFrame: new URLSearchParams(location.search).get('name'), seen: ${OBSERVE} }, '*');`)
    : `<!doctype html><head><meta charset="utf-8">${script(TOP)}<title>Scriptlet fixture</title></head><body>${script(FRAMES)}</body>`;
  response.writeHead(200, headers).end(body);
  return true;
}
