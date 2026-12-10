import { spawn } from 'node:child_process';
import { resolve } from 'node:path';
import { nativeTestBinary } from './test-binary.mjs';

export function createNativeKeySender() {
  const executable = nativeTestBinary();
  const send = (code, up = false, stroke = false) => new Promise((resolveKey, reject) => {
    const child = spawn('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', resolve('tests/native/windows-input.ps1'), '-Executable', executable, '-Key', String(code), ...(up ? ['-Up'] : []), ...(stroke ? ['-Stroke'] : [])], { windowsHide: true, stdio: ['ignore', 'ignore', 'pipe'] });
    let error = '';
    child.stderr.on('data', data => { error += data; });
    child.on('error', reject);
    child.on('exit', code => code === 0 ? resolveKey() : reject(new Error(error || 'Native key helper failed')));
  });
  send.press = code => send(code, false, true);
  return send;
}
