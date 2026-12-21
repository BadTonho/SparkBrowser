import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { resolve, toNamespacedPath } from 'node:path';
import { writeFileSync } from 'node:fs';
import { createFixture } from './fixture.mjs';
import { cleanRunData, createRunDirectory } from './run-directory.mjs';
import { nativeDriverPath } from './driver-path.mjs';
import { stopDriverProcess, stopRunProcesses, waitForAppExit } from './driver-cleanup.mjs';
import { nativeTestBinary } from './test-binary.mjs';

export async function runScenario(name, scenario, { pageLoadStrategy = 'normal' } = {}) {
  if (!['win32', 'linux'].includes(process.platform)) throw new Error('This direct tauri-driver suite supports Windows/Linux. Use an embedded WebDriver service on macOS.');
  const binary = nativeTestBinary();
  const directory = createRunDirectory(name);
  const port = Number(process.env.SPARK_DRIVER_PORT ?? 4444);
  const endpoint = `http://127.0.0.1:${port}`;
  const driverPath = process.env.SPARK_TAURI_DRIVER ?? resolve('.cache/native-tools/bin', process.platform === 'win32' ? 'tauri-driver.exe' : 'tauri-driver');
  const nativePath = nativeDriverPath(process.platform, process.env.SPARK_NATIVE_DRIVER);
  const args = ['--port', String(port), '--native-port', String(port + 1)];
  if (nativePath) args.push('--native-driver', resolve(nativePath));
  let driver;
  let driverError;
  let driverStderr = '';

  let session;
  let shellWebview;
  let fixture;
  const wait = ms => new Promise(resolve => setTimeout(resolve, ms));
  async function until(check, message, timeout = 20_000) {
    const start = Date.now();
    while (Date.now() - start < timeout) {
      if (driverError) throw driverError;
      const value = await check();
      if (value) return value;
      await wait(100);
    }
    throw new Error(`Timed out: ${message}`);
  }
  // Linux: WebKitWebDriver gives keyboard focus to the view it switches to, so switching to the shell
  // and back (as every helper does) blurs the page, and a page closes its menus and lists on blur. The
  // switch the scenario asks for is therefore only recorded, and made when a command needs that view.
  const lazySwitching = process.platform === 'linux';
  let wantedHandle; let actualHandle; let frameSelected = false; let switchAsked = false;
  async function request(method, path, body) {
    if (lazySwitching && session && path.startsWith(`/session/${session}/`)) {
      const command = path.slice(`/session/${session}`.length);
      if (command === '/window' && method === 'GET' && wantedHandle) return wantedHandle;
      if (command === '/window' && method === 'POST') {
        wantedHandle = body.handle; switchAsked = true;
        return null;
      }
      const global = command === '/window/handles' || command === '/timeouts' || command === '';
      // Switching to a view also leaves any frame chosen in it, as a real switch would.
      if (!global && wantedHandle && (wantedHandle !== actualHandle || (switchAsked && frameSelected))) {
        await send('POST', `/session/${session}/window`, { handle: wantedHandle });
        actualHandle = wantedHandle; frameSelected = false;
      }
      if (!global) switchAsked = false;
      const result = await send(method, path, body);
      if (command === '/frame') frameSelected = body?.id !== null;
      return result;
    }
    return send(method, path, body);
  }
  async function send(method, path, body) {
    const result = await fetch(endpoint + path, { method, headers: { 'Content-Type': 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body), signal: AbortSignal.timeout(60_000) });
    const payload = await result.json();
    if (!result.ok || (typeof payload.value?.error === 'string' && typeof payload.value?.message === 'string')) throw new Error(`WebDriver ${path}: ${payload.value?.message || payload.value?.error || result.status}`);
    return payload.value;
  }
  async function script(code, ...args) { return request('POST', `/session/${session}/execute/sync`, { script: code, args }); }
  async function click(selector) {
    await until(() => script('return Boolean(document.querySelector(arguments[0]))', selector), `control available: ${selector}`);
    const projected = await script('const node=document.querySelector(arguments[0]);return node?.closest(".tools-controller")?"tools":node?.closest(".downloads-controller")?"downloads":node?.closest(".settings-controller")?"settings":null', selector);
    if (projected) return withWebview(`/index.html?surface=${projected}`, async () => {
      await until(() => script('return Boolean(document.querySelector(arguments[0]))', selector), 'projected panel control');
      await reveal(selector);
      const element = await request('POST', `/session/${session}/element`, { using: 'css selector', value: selector });
      await request('POST', `/session/${session}/element/${element['element-6066-11e4-a52e-4f735466cecf']}/click`, {});
    });
    await reveal(selector);
    const element = await request('POST', `/session/${session}/element`, { using: 'css selector', value: selector });
    await request('POST', `/session/${session}/element/${element['element-6066-11e4-a52e-4f735466cecf']}/click`, {});
  }
  // WebKitWebDriver scrolls only the page to reach an element, not a panel that scrolls inside it,
  // and then calls an element below that panel's edge not interactable.
  async function reveal(selector) {
    if (process.platform === 'linux') await script('document.querySelector(arguments[0])?.scrollIntoView({ block: "nearest", inline: "nearest" })', selector);
  }
  const webviewHandles = new Map();
  // `fresh` skips the remembered view: a panel that was closed and opened again can have a new
  // view while the old one is still being released.
  async function withWebview(path, operation, { fresh = false } = {}) {
    const previous = await request('GET', `/session/${session}/window`);
    const started = Date.now();
    let polls = 0;
    try {
      await until(async () => {
        polls++;
        const handles = await request('GET', `/session/${session}/window/handles`);
        const cached = fresh ? undefined : webviewHandles.get(path);
        const ordered = [...new Set([cached, ...handles.slice().reverse()].filter(handle => handle && handles.includes(handle)))];
        for (const handle of ordered) {
          try {
            await request('POST', `/session/${session}/window`, { handle });
            // A view that has not loaded anything yet reports an empty address: it is not the one sought.
            const candidateUrl = URL.parse(await request('GET', `/session/${session}/url`));
            if (candidateUrl && ((path.includes('?') ? candidateUrl.pathname + candidateUrl.search : candidateUrl.pathname) === path)) {
              webviewHandles.set(path, handle);
              return true;
            }
          } catch (error) {
            if (!/no such window|web view not found/i.test(String(error))) throw error;
          }
        }
        await request('POST', `/session/${session}/window`, { handle: previous });
        return false;
      }, `Native WebView ready: ${path} (creation and navigation)`, 10_000);
      if (polls > 1) console.log(`Native WebView ready: ${path}, ${Date.now() - started} ms, ${polls} polls`);
      return await operation();
    } finally {
      await request('POST', `/session/${session}/window`, { handle: previous });
    }
  }
  async function openSettings() {
    await focusWindow();
    if (!await script('return Boolean(document.querySelector("#settings-search-input"))')) {
      if (!await script('return Boolean(document.querySelector("[data-testid=settings-quick-menu]"))')) {
        await click('[data-testid=open-settings]');
      }
      await withWebview('/index.html?surface=settings-quick', () => click('[data-testid=settings-quick-all]'));
    }
    await until(() => script('return Boolean(document.querySelector("#settings-search-input"))'), 'full settings opened');
  }
  async function closeSettings() {
    if (await script('return Boolean(document.querySelector("#settings-search-input"))')) {
      await withWebview('/index.html?surface=settings', () => script('document.querySelector("#settings-search-input").dispatchEvent(new KeyboardEvent("keydown",{key:"Escape",bubbles:true}))'));
      await until(() => script('return !document.querySelector("#settings-search-input")'), 'full settings closed');
    }
    if (await script('return Boolean(document.querySelector("[data-testid=settings-quick-menu]"))')) {
      await withWebview('/index.html?surface=settings-quick', () => until(() => script(`
        const menu = document.querySelector('[data-testid=settings-quick-menu]');
        if (!menu) return false;
        menu.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
        return true;`), 'projected quick settings ready to close'));
      await until(() => script('return !document.querySelector("[data-testid=settings-quick-menu]")'), 'quick settings closed');
    }
  }
  async function windowsWindowAction(args) {
    return new Promise((resolveAction, reject) => {
      const helper = spawn('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', resolve('tests/native/windows-window.ps1'),
        '-Executable', binary, ...args], { windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] });
      let error = '';
      let output = '';
      helper.stdout.on('data', chunk => { output += chunk; });
      helper.stderr.on('data', chunk => { error += chunk; });
      helper.on('error', reject);
      helper.on('exit', code => code === 0 ? resolveAction(output) : reject(new Error(error || 'Native window operation failed')));
    });
  }
  async function resizeWindow(width, height) {
    if (process.platform !== 'win32') return request('POST', `/session/${session}/window/rect`, { width, height });
    await windowsWindowAction(['-Width', String(width), '-Height', String(height)]);
  }
  async function restoreWindow() {
    if (process.platform === 'win32') await windowsWindowAction(['-Restore']);
    else await focusWindow();
  }
  async function focusWindow() {
    if (process.platform === 'win32') {
      const previous = await request('GET', `/session/${session}/window`);
      await request('POST', `/session/${session}/window`, { handle: shellWebview });
      try {
        await invoke('plugin:window|set_focus', { label:'main' });
        await windowsWindowAction(['-Focus']);
      } finally {
        await request('POST', `/session/${session}/window`, { handle: previous });
      }
    } else {
      // No OS helper on Linux: ask the window manager through Tauri so the document receives real focus events.
      const previous = await request('GET', `/session/${session}/window`);
      await request('POST', `/session/${session}/window`, { handle: shellWebview });
      try {
        await invoke('plugin:window|set_focus', { label: 'main' });
        await wait(200);
      } finally {
        await request('POST', `/session/${session}/window`, { handle: previous });
      }
    }
  }
  async function floatingWindow(action='Inspect',name='pip-window') {
    if (['Drag', 'Resize', 'Capture'].includes(action)) {
      // Activate through the privileged shell before the OS gesture. Selecting
      // a WebDriver document alone does not give the native popup foreground focus.
      const previous = await request('GET', `/session/${session}/window`);
      try {
        let label;
        for (const handle of await request('GET', `/session/${session}/window/handles`)) {
          await request('POST', `/session/${session}/window`, { handle });
          const url = await request('GET', `/session/${session}/url`);
          const id = /^about:blank#spark-pip-([a-f0-9]{64})$/.exec(url)?.[1];
          if (id) { label = `floating-video-${id}`; break; }
        }
        assert.ok(label && shellWebview, 'Only the isolated floating player can receive focus');
        await request('POST', `/session/${session}/window`, { handle: shellWebview });
        await invoke('plugin:window|set_focus', { label });
      } finally {
        await request('POST', `/session/${session}/window`, { handle: previous });
      }
    }
    return new Promise((resolveAction,reject)=>{
      const args=['-NoProfile','-ExecutionPolicy','Bypass','-File',resolve('tests/native/floating-window.ps1'),'-Executable',binary,'-Action',action];
      if(action==='Capture'){assert.match(name,/^[a-z0-9-]+$/);args.push('-ScreenshotPath',resolve(directory,'artifacts',name+'.png'));}
      const helper=spawn('powershell.exe',args,{windowsHide:true,stdio:['ignore','pipe','pipe']});
      let output='',error='';
      helper.stdout.on('data',chunk=>{output+=chunk;});helper.stderr.on('data',chunk=>{error+=chunk;});
      helper.on('error',reject);helper.on('exit',code=>{if(code!==0)reject(new Error(error||'Floating window inspection failed'));else {try{resolveAction(JSON.parse(output));}catch(e){reject(e);}}});
    });
  }
  async function invoke(command, args = {}) {
    const result = await request('POST', `/session/${session}/execute/async`, {
      script: `const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(value => done({ value }), error => done({ error: String(error) }));`,
      args: [command, args],
    });
    if (result.error) throw new Error(`${command}: ${result.error}`);
    return result.value;
  }
  // The profile picker has no profile: its WebView data lives in its own folder, which is where the driver must look.
  async function openSession({ launcher = false, lockScreen = false, profileId } = {}) {
    const options = { application: binary };
    if (profileId) assert.match(profileId, /^[0-9a-f]{12}$/);
    const profileRoot = profileId ? resolve(directory, 'profile', 'profiles', profileId) : directory;
    const webviewFolder = launcher ? resolve(directory, 'profile', 'launcher', 'profile') : resolve(profileRoot, 'profile');
    if (process.platform === 'win32') options.webviewOptions = { userDataFolder: webviewFolder, additionalBrowserArguments: ['--use-fake-device-for-media-stream', ...(name.startsWith('media') ? ['--autoplay-policy=no-user-gesture-required'] : [])] };
    const result = await request('POST', '/session', { capabilities: { alwaysMatch: { 'tauri:options': options, pageLoadStrategy } } });
    session = result.sessionId; wantedHandle = undefined; actualHandle = undefined; frameSelected = false; switchAsked = false;
    // A local new-tab child can become WebDriver's initial target. Select the shell explicitly.
    await until(async () => {
      const handles = await request('GET', `/session/${session}/window/handles`);
      for (const handle of handles) {
        try {
          await request('POST', `/session/${session}/window`, { handle });
          if (await script(launcher ? 'return Boolean(window.__TAURI_INTERNALS__) && Boolean(document.querySelector("[data-testid=profile-picker]"))' : lockScreen ? 'return Boolean(window.__TAURI_INTERNALS__) && Boolean(document.querySelector("[data-testid=app-lock-screen]"))' : 'return Boolean(window.__TAURI_INTERNALS__) && Boolean(document.querySelector(".browser-root"))')) { shellWebview = handle; return true; }
        } catch (error) {
          if (!/no such window|web view not found/i.test(String(error))) throw error;
        }
      }
      return false;
    }, 'isolated test shell');
    await request('POST', `/session/${session}/timeouts`, { script: 30_000, implicit: 0, pageLoad: 30_000 });
    // The profile picker is not the browser: it never becomes ready and has no tabs to wait for.
    if (launcher || lockScreen) return;
    // Never operate on the user's production profile if a wrong binary was supplied.
    const diagnostics = await invoke('get_diagnostics');
    assert.equal(diagnostics.application_identifier, 'org.spark.browser.native-tests');
    assert.equal(toNamespacedPath(resolve(diagnostics.application_data_directory)).toLowerCase(), toNamespacedPath(resolve(profileRoot, 'data')).toLowerCase());
    await until(async () => (await invoke('get_diagnostics')).startup_ready, 'native startup completes');
    await until(() => script('return document.querySelectorAll(".h-tab,.tab-row").length > 0'), 'shell initialization');
    // The browser starts with only a few toolbar buttons; the scenarios drive the whole toolbar, so the isolated
    // application starts with the ten they use (a saved choice, as if the user had turned them on) and the shell
    // is reloaded once to read it. The choice persists across the restarts inside a scenario.
    if (name !== 'account-containers' && await script('return localStorage.getItem("spark_titlebar_actions_shown")') === null) {
      await script('localStorage.setItem("spark_titlebar_actions_shown", JSON.stringify(["tools","bookmarks","commands","history","zen","qr","video","extensions","privacy","downloads","settings"])); setTimeout(() => location.reload(), 0); return true;');
      await until(async () => {
        try { return await script('return Boolean(window.__TAURI_INTERNALS__) && Boolean(document.querySelector(".titlebar-actions [data-action=tools]")) && document.querySelectorAll(".h-tab,.tab-row").length > 0'); }
        catch (error) { if (/no such|not found|context|navigat|unloaded|detached/i.test(String(error))) return false; throw error; }
      }, 'toolbar buttons shown after the shell reloads');
    }
    if (name !== 'account-containers') {
      // Database/shell readiness precedes the content document. Scenarios start
      // only after the restored active page has finished its initial navigation.
      const active = (await invoke('get_tabs')).tabs.find(tab => tab.is_active);
      assert.ok(active, 'startup selected a content tab');
      const path = active.url === 'spark://newtab' ? '/new-tab.html' : new URL(active.url).pathname + new URL(active.url).search;
      await withWebview(path, () => until(() => script('return document.readyState === "complete"'), 'initial native document ready'));
    }
  }
  async function closeSession() {
    if (!session) return;
    const id = session; session = undefined;
    await request('DELETE', `/session/${id}`);
  }

  let failure;
  const cleanupErrors = [];
  const resourceCleanups = [];
  const started = new Date().toISOString();
  async function screenshot(name) {
    const png = await request('GET', `/session/${session}/screenshot`);
    writeFileSync(resolve(directory, 'artifacts', `${name}.png`), Buffer.from(png, 'base64'));
  }
  async function startDriver() {
    driverError = undefined;
    driverStderr = '';
    const realProfiles = ['account-containers', 'profiles', 'profile-picker', 'app-lock', 'extension-ephemeral-welcome'].includes(name);
    driver = spawn(driverPath, args, { stdio: ['ignore', 'ignore', 'pipe'], windowsHide: true, env: { ...process.env, SPARK_NATIVE_TEST_RUN_DIR: directory, SPARK_NATIVE_REAL_PROFILES: realProfiles ? '1' : '0' }, detached: process.platform !== 'win32' });
    driver.stderr.on('data', chunk => { driverStderr = (driverStderr + chunk.toString()).slice(-8192); });
    driver.on('error', error => { driverError = error; });
    driver.on('exit', (code, signal) => { const hint = /cannotfindbinarypath|can not find binary/i.test(driverStderr) ? '; native WebDriver not found: install the matching driver or set SPARK_NATIVE_DRIVER' : ''; driverError = new Error(`Scenario driver exited (${code ?? signal})${hint}`); });
    await until(async () => { try { await request('GET', '/status'); return true; } catch { return false; } }, 'driver ready');
  }
  async function stopDriver() {
    const currentDriver = driver;
    driver = undefined;
    if (currentDriver?.pid) {
      await stopDriverProcess(currentDriver);
      await stopRunProcesses(directory);
      // Windows can retain WebView profile/WAL handles briefly after process termination.
      await wait(250);
    }
  }
  // A normal exit closes the first window, which quits when it is the only one. With several
  // windows open, closing one closes only it: `quit` uses Quit Spark, which keeps them all.
  async function restart({ crash = false, quit = false, beforeStart, expectFailure = false, launcher = false, lockScreen = false, profileId } = {}) {
    if (session && !crash) {
      await invoke('get_history', { limit: 10 });
      const exit = quit ? `window.__TAURI_INTERNALS__.invoke('quit_browser')` : `window.__TAURI_INTERNALS__.invoke('plugin:window|close', { label: 'main' })`;
      await script(`${exit}; return null;`).catch(() => {});
      await until(async () => {
        try {
          const state = await invoke('get_shutdown_state');
          if (state.phase === 'review') await invoke('confirm_shutdown', { attempt: state.attempt, revision: state.review.revision });
          if (state.phase === 'error') throw new Error('Protected shutdown failed: ' + state.error);
          return !(await request('GET', `/session/${session}/window/handles`)).length;
        } catch (error) { if (String(error).includes('Protected shutdown failed:')) throw error; return true; }
      }, 'normal native exit');
      await waitForAppExit(directory, binary);
      if (process.platform === 'win32' && name === 'account-containers') {
        await new Promise((resolveExit, reject) => {
          const helper = spawn('powershell.exe', ['-NoProfile', '-File', resolve('tests/native/wait-profile-exit.ps1'), '-Executable', binary, '-RunDirectory', directory], { windowsHide: true, stdio: ['ignore', 'ignore', 'pipe'] });
          let error = '';
          helper.stderr.on('data', chunk => { error += chunk; });
          helper.on('error', reject);
          helper.on('exit', code => code === 0 ? resolveExit() : reject(new Error(error || 'Profile processes did not exit')));
        });
      }
      await closeSession().catch(() => {});
    }
    // Forced restarts kill only our process tree, without sending a clean-close command.
    await stopDriver();
    session = undefined;
    await beforeStart?.(directory);
    await startDriver();
    if (!expectFailure) return openSession({ launcher, lockScreen, profileId });
    let failure;
    try { await openSession(); } catch (error) { failure = error; }
    await stopDriver(); session = undefined;
    assert.ok(failure, 'The injected startup failure must prevent application readiness');
    return failure;
  }
  try {
    fixture = await createFixture();
    await startDriver();
    await openSession();
    await scenario({ invoke, until, fixture, script, click, wait, screenshot, request, withWebview, resizeWindow, restoreWindow, focusWindow, openSettings, closeSettings, floatingWindow, sessionId: () => session, forgetSession: () => { session = undefined; }, restart, directory, ownCleanup: cleanup => resourceCleanups.push(cleanup) });
    if (process.env.SPARK_NATIVE_FAIL_CASE === name) throw new Error('Intentional failure to verify finally cleanup');
  } catch (error) {
    failure = error;
    if (session) await screenshot('failure').catch(() => {});
    if (session) {
      try {
        const snapshot = await invoke('get_tabs');
        const webviews = [];
        const selected = await request('GET', `/session/${session}/window`);
        try {
          for (const handle of await request('GET', `/session/${session}/window/handles`)) {
            await request('POST', `/session/${session}/window`, { handle });
            const dom = await script('const active=document.activeElement;const toggle=document.querySelector("[data-testid=download-add-toggle]");return {focused:document.hasFocus(),activeTag:active?.tagName,activeTestId:active?.getAttribute("data-testid"),downloadForm:!!document.querySelector("[data-testid=download-url]"),downloadToggleDisabled:toggle?.disabled}');
            webviews.push({ handle, url: await request('GET', `/session/${session}/url`), dom });
          }
        } finally {
          await request('POST', `/session/${session}/window`, { handle: selected });
        }
        // Isolated fixtures only. This local diagnostic is never a CI upload target.
        const foreground = process.platform === 'win32' ? JSON.parse(await windowsWindowAction(['-Inspect'])) : undefined;
        writeFileSync(resolve(directory, 'artifacts/diagnostics.json'), JSON.stringify({ snapshot, webviews, foreground }, null, 2));
      } catch { /* Keep the original failure when the crashed application cannot answer. */ }
    }
  } finally {
    for (const cleanup of resourceCleanups.reverse()) {
      try { await cleanup(); } catch (error) { cleanupErrors.push(String(error)); }
    }
    if (session) await request('DELETE', `/session/${session}/actions`).catch(error => cleanupErrors.push(`Input release: ${error}`));
    await closeSession().catch(error => cleanupErrors.push(String(error)));
    await stopDriver().catch(error => cleanupErrors.push(String(error)));
    await fixture?.close().catch(error => cleanupErrors.push(String(error)));
    await cleanRunData(directory).catch(error => cleanupErrors.push(String(error)));
    try {
      writeFileSync(resolve(directory, 'artifacts/report.json'), JSON.stringify({ name, started, finished: new Date().toISOString(), passed: !failure && !cleanupErrors.length, failure: failure?.stack, cleanupErrors }, null, 2));
    } catch (error) { cleanupErrors.push(String(error)); }
  }
  if (failure) {
    if (cleanupErrors.length) console.error(`Additional cleanup errors: ${cleanupErrors.join('; ')}`);
    throw failure;
  }
  if (cleanupErrors.length) throw new Error(`Scenario cleanup failed: ${cleanupErrors.join('; ')}`);
  console.log(`Native scenario passed: ${name} (${directory})`);

}
