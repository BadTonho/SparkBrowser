import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createServer } from 'node:http';
import { resolve } from 'node:path';
import { prepareTabs } from './setup.mjs';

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

/** Ends only the page processes started from the data folder of this run. */
function killContentProcess(tools) {
  if (process.platform === 'win32') {
    const command = `$p = @(Get-CimInstance Win32_Process -Filter "Name='LumenContent.exe'" | Where-Object { $_.ExecutablePath -and $_.ExecutablePath.StartsWith($env:LUMEN_TOOLS, 'OrdinalIgnoreCase') }); $p | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }; $p.Count`;
    return Number(execFileSync('powershell.exe', ['-NoProfile', '-Command', command], { encoding: 'utf8', windowsHide: true, env: { ...process.env, LUMEN_TOOLS: tools } }).trim());
  }
  execFileSync('pkill', ['-KILL', '-f', `${tools}/.*/lumen-content`]);
  return 1;
}

/**
 * Lumen is optional: it starts hidden, is downloaded on demand, works in its own processes, and losing
 * it leaves normal tabs alone. Downloads the published beta from GitHub, so it needs the network.
 */
export async function checkLumenEngine(context) {
  const { invoke, until, script, click, request, sessionId, screenshot, fixture, ownCleanup } = context;
  const address = await servePages(ownCleanup);
  const { a } = await prepareTabs(context);
  assert.equal(await script('return Boolean(document.querySelector(".lumen-mode-btn"))'), false, 'Lumen is off by default');
  await invoke('set_experimental_flag', { name: 'lumen_engine', enabled: true });
  await context.restart();
  assert.deepEqual(await invoke('get_lumen_status'), { available: true, channel: 'stable', version: '', installed: false, installing: false });
  assert.equal((await invoke('set_lumen_channel', { channel: 'beta' })).channel, 'beta');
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
  await until(title, 'Lumen is downloaded and shows the active page', 120_000);
  const installed = await invoke('get_lumen_status');
  assert.match(installed.version, /^\d+\.\d+\.\d+$/);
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

  const data = (await invoke('get_diagnostics')).application_data_directory;
  const tools = resolve(data, 'tools').replace(/^\\\\\?\\/, '');
  assert.ok(killContentProcess(tools) >= 1, 'the page runs in its own process');
  await until(() => script('return Boolean(document.querySelector(".lumen-status.error"))'), 'losing the process shows an error inside Lumen');
  // Another page: the title of the lost one stays until the new one arrives.
  await navigate(`${address}next`);
  await until(async () => (await title()) === 'lumen next', 'Lumen starts again after a crash');
  await click('.lumen-meta .lumen-exit');
  await until(() => script('return !document.querySelector(".lumen-overlay")'), 'back to the default engine');

  // The normal tab was never touched: same page, same document, still usable.
  assert.equal(fixture.loads.get('a'), loads, 'using Lumen does not reload the normal tab');
  await context.withWebview('/page/a/spa', () => until(() => script('return document.visibilityState === "visible"'), 'the normal page is shown again'));

  // Settings shows the engine and can remove it.
  await context.openSettings();
  await context.withWebview('/index.html?surface=settings', async () => {
    await click('[data-testid="settings-diagnostics"]');
    await until(() => script('return document.querySelector("[data-testid=lumen-status]")?.textContent.includes(arguments[0])', installed.version), 'the installed version is shown');
    assert.equal(await script('return document.querySelector("[data-testid=lumen-channel-beta]").getAttribute("aria-pressed")'), 'true');
    await script('document.querySelector("[data-testid=lumen-engine-setting]").scrollIntoView({ block: "center" }); return true');
    await context.wait(300);
    await screenshot('lumen-settings');
    await script('document.querySelector("[data-testid=lumen-remove]").click(); return true');
  });
  await until(async () => !(await invoke('get_lumen_status')).installed, 'the engine is removed');

  // Looking at the settings again does not bring it back; turning the experiment on does.
  await context.withWebview('/index.html?surface=settings', async () => {
    await click('[data-testid="settings-downloads"]');
    await click('[data-testid="settings-diagnostics"]');
    await until(() => script('return Boolean(document.querySelector("[data-testid=lumen-check]:enabled"))'), 'the engine can be downloaded again');
    await context.wait(1500);
  });
  assert.equal((await invoke('get_lumen_status')).installed, false, 'a removed engine stays removed');
  await context.withWebview('/index.html?surface=settings', async () => {
    const toggle = () => script('document.querySelector("[data-testid=lumen-engine-flag]").click(); return true');
    await toggle();
    await until(() => script('return !document.querySelector("[data-testid=lumen-engine-setting]")'), 'the engine settings are hidden');
    await toggle();
    await until(() => script('return Boolean(document.querySelector("[data-testid=lumen-remove]:enabled"))'), 'turning the experiment on downloads the engine', 120_000);
  });
}
