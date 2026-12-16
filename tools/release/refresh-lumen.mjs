import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { resolve } from 'node:path';
import { checkLumenLock } from './lumen-lock.mjs';

export function refreshLumen(root = '.', run = execFileSync) {
  const manifest = resolve(root, 'src-tauri/Cargo.toml');
  const lock = resolve(root, 'src-tauri/Cargo.lock');
  const original = readFileSync(lock);
  try {
    // Cargo discovers local patches from its working directory, even with --manifest-path.
    const options = { cwd: tmpdir(), stdio: 'inherit', windowsHide: true };
    // A path-only lock has no Git package ID for cargo update to select.
    if (!original.includes('git+https://github.com/TonhoStudios/lumen.git')) {
      run('cargo', ['tree', '--manifest-path', manifest, '--depth', '0'], options);
    }
    run('cargo', ['update', '--manifest-path', manifest, '-p', 'lumen-engine'], options);
    checkLumenLock(readFileSync(lock, 'utf8'));
  } catch (error) {
    writeFileSync(lock, original);
    throw error;
  }
}
