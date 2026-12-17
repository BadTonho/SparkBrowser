import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createServer } from 'node:http';
import { dirname, join } from 'node:path';
import { prepareTabs } from './setup.mjs';
import { nativeTestBinary } from './test-binary.mjs';

const ELEMENT = 'element-6066-11e4-a52e-4f735466cecf';
const PAGE = `<!doctype html><title>lumen start</title><body style="margin:0">
<input style="display:block;width:300px;height:40px"><a href="/next" style="display:block;width:300px;height:40px">next</a>
<script>setTimeout(function(){document.title="lumen timer"},500)</script>`;

async function servePages(ownCleanup) {
  const server = createServer((request, response) => {
    response.setHeader('Content-Type', 'text/html');
    response.end(request.url === '/next' ? '<!doctype html><title>lumen next</title><p>next' : PAGE);
  });
  await new Promise(done => server.listen(0, '127.0.0.1', done));
  ownCleanup(async () => { server.closeAllConnections(); server.close(); });
  return `http://127.0.0.1:${server.address().port}/`;
}

/** Ends only the content processes of the test build, found by their full path. */
function killContentProcess() {
  const helper = join(dirname(nativeTestBinary()), process.platform === 'win32' ? 'spark-lumen-content.exe' : 'spark-lumen-content');
  if (process.platform === 'win32') {
    const command = `$p = @(Get-CimInstance Win32_Process -Filter "Name='spark-lumen-content.exe'" | Where-Object { $_.ExecutablePath -eq $env:LUMEN_HELPER }); $p | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }; $p.Count`;
    return Number(execFileSync('powershell.exe', ['-NoProfile', '-Command', command], { encoding: 'utf8', windowsHide: true, env: { ...process.env, LUMEN_HELPER: helper } }).trim());
  }
  execFileSync('pkill', ['-KILL', '-f', helper]);
  return 1;
}

/** Lumen is optional: it starts hidden, works in its own process, and losing it leaves normal tabs alone. */
export async function checkLumenEngine(context) {
  const { invoke, until, script, click, request, sessionId, screenshot, fixture, ownCleanup } = context;
  const address = await servePages(ownCleanup);
  const { a } = await prepareTabs(context);
  assert.equal(await script('return Boolean(document.querySelector(".lumen-mode-btn"))'), false, 'Lumen is off by default');
  await invoke('set_experimental_flag', { name: 'lumen_engine', enabled: true });
  await context.restart();
  const tab = (await invoke('get_tabs')).tabs.find(item => item.is_active);
  assert.equal(tab.id, a.id);

  const title = () => script('return document.querySelector(".lumen-keyboard")?.getAttribute("aria-label") ?? null');
  const pixels = () => script(`const c = document.querySelector('canvas.lumen-frame');
    const data = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
    let hash = 0; for (let i = 0; i < data.length; i++) hash = (hash * 31 + data[i]) | 0; return hash;`);
  const keyboard = async () => (await request('GET', `/session/${sessionId()}/element/active`))[ELEMENT];
  const press = async (x, y) => {
    const rect = await script('const r = document.querySelector("canvas.lumen-frame").getBoundingClientRect(); return { x: r.x, y: r.y }');
    await request('POST', `/session/${sessionId()}/actions`, { actions: [{ type: 'pointer', id: 'mouse', parameters: { pointerType: 'mouse' }, actions: [
      { type: 'pointerMove', duration: 0, x: Math.round(rect.x + x), y: Math.round(rect.y + y) }, { type: 'pointerDown', button: 0 }, { type: 'pointerUp', button: 0 }] }] });
  };
  const navigate = url => script(`const i = document.querySelector('.lumen-url'); i.value = arguments[0];
    i.dispatchEvent(new Event('input', { bubbles: true })); i.form.requestSubmit(); return true`, url);

  await click('.lumen-mode-btn');
  await until(title, 'Lumen shows the active page');
  // Counted from here: opening the page in Lumen is a request of its own.
  const loads = fixture.loads.get('a');
  await navigate(address);
  await until(async () => (await title()) === 'lumen timer', 'page timers advance');

  await press(20, 20);
  await context.wait(400);
  const empty = await pixels();
  await request('POST', `/session/${sessionId()}/element/${await keyboard()}/value`, { text: 'olá ção' });
  await until(async () => (await pixels()) !== empty, 'typed text is painted');
  await context.wait(600);
  await screenshot('lumen-typed');
  await press(20, 60);
  await until(async () => (await title()) === 'lumen next', 'a link is followed');
  await click('.lumen-nav .lumen-btn');
  await until(async () => /^lumen (start|timer)$/.test(await title()), 'back returns to the first page');

  assert.ok(killContentProcess() >= 1, 'the page runs in its own process');
  await until(() => script('return Boolean(document.querySelector(".lumen-status.error"))'), 'losing the process shows an error inside Lumen');
  await navigate(address);
  await until(async () => /^lumen/.test(await title() ?? ''), 'Lumen starts again after a crash');
  await click('.lumen-meta .lumen-exit');
  await until(() => script('return !document.querySelector(".lumen-overlay")'), 'back to the default engine');

  // The normal tab was never touched: same page, same document, still usable.
  assert.equal(fixture.loads.get('a'), loads, 'using Lumen does not reload the normal tab');
  await context.withWebview('/page/a/spa', () => until(() => script('return document.visibilityState === "visible"'), 'the normal page is shown again'));
}
