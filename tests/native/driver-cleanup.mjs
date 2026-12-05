import { spawn } from 'node:child_process';

/** Never let denied process termination hide the scenario's original failure. */
export function stopDriverProcess(driver, {
  platform = process.platform, spawnProcess = spawn,
  killGroup = process.kill, timeoutMs = 10_000,
} = {}) {
  if (!driver?.pid || driver.exitCode !== null || driver.signalCode !== null) return Promise.resolve();
  return new Promise((resolve, reject) => {
    let settled = false;
    const exited = () => finish();
    const timer = setTimeout(() => finish(new Error(`Timed out stopping isolated driver ${driver.pid}`)), timeoutMs);
    function finish(error) {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      driver.off('exit', exited);
      if (error) {
        // Report the surviving process explicitly without keeping Node hung on
        // its child handle or pipes when the OS refuses termination.
        driver.unref();
        driver.stderr?.destroy();
        driver.stdout?.destroy();
        reject(error);
      } else resolve();
    }
    driver.once('exit', exited);
    try {
      if (platform === 'win32') {
        const killer = spawnProcess('taskkill', ['/PID', String(driver.pid), '/T', '/F'], { windowsHide: true, stdio: 'ignore' });
        killer.unref?.();
        killer.once('error', error => finish(error));
        killer.once('close', code => {
          if (code !== 0) finish(new Error(`Cannot stop isolated driver ${driver.pid}: taskkill exited ${code}. Check process permissions.`));
        });
      } else killGroup(-driver.pid, 'SIGKILL');
    } catch (error) { finish(error); }
  });
}

/** Linux: the app the driver started may outlive the driver's process group, and a killed process
 * holds its files for a moment after it stops running. Reopening before then finds the profile still
 * locked and the new app quits, so every process of this run (marked by its run folder in the
 * environment) is stopped, and the profile locks of the run must be free before going on. */
export async function stopRunProcesses(directory, { timeoutMs = 15_000 } = {}) {
  if (process.platform !== 'linux') return;
  const { readdirSync, readFileSync, existsSync } = await import('node:fs');
  const { spawnSync } = await import('node:child_process');
  const { resolve } = await import('node:path');
  const marker = `SPARK_NATIVE_TEST_RUN_DIR=${directory}\0`;
  const marked = () => readdirSync('/proc').filter(pid => /^\d+$/.test(pid) && Number(pid) !== process.pid).filter(pid => {
    try { return (readFileSync(`/proc/${pid}/environ`, 'latin1') + '\0').includes(marker); } catch { return false; }
  });
  const profiles = resolve(directory, 'profile', 'profiles');
  const locks = () => [resolve(directory, 'data', 'profile.lock'),
    ...(existsSync(profiles) ? readdirSync(profiles).map(id => resolve(profiles, id, 'data', 'profile.lock')) : [])]
    .filter(path => existsSync(path));
  const held = () => locks().filter(path => spawnSync('flock', ['-n', path, 'true']).status !== 0);
  const deadline = Date.now() + timeoutMs;
  for (;;) {
    const left = marked();
    const busy = held();
    if (!left.length && !busy.length) return;
    if (Date.now() > deadline) throw new Error(`Run not released: processes ${left.join(', ') || 'none'}, locks ${busy.join(', ') || 'none'}`);
    for (const pid of left) { try { process.kill(Number(pid), 'SIGKILL'); } catch { /* already gone */ } }
    await new Promise(done => setTimeout(done, 100));
  }
}

/** Linux: on a clean close Spark hides its windows and keeps running for a moment, so the pages can
 * finish saving. The driver must not be stopped (which kills it) before the app has ended by itself. */
export async function waitForAppExit(directory, binary, { timeoutMs = 15_000 } = {}) {
  if (process.platform !== 'linux') return;
  const { readdirSync, readFileSync } = await import('node:fs');
  const marker = `SPARK_NATIVE_TEST_RUN_DIR=${directory}\0`;
  const running = () => readdirSync('/proc').filter(pid => /^\d+$/.test(pid)).some(pid => {
    try {
      return readFileSync(`/proc/${pid}/cmdline`, 'utf8').split('\0')[0] === binary
        && (readFileSync(`/proc/${pid}/environ`, 'latin1') + '\0').includes(marker);
    } catch { return false; }
  });
  const deadline = Date.now() + timeoutMs;
  while (running()) {
    if (Date.now() > deadline) throw new Error('Spark did not end by itself after a clean close');
    await new Promise(done => setTimeout(done, 100));
  }
}
