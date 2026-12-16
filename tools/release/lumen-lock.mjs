export function checkLumenLock(lock) {
  const lumen = lock.split('[[package]]').filter(entry => /^name = "lumen-/m.test(entry));
  const revisions = lumen.map(entry => entry.match(/^source = "git\+https:\/\/github\.com\/TonhoStudios\/lumen\.git\?branch=main#([0-9a-f]{40})"\r?$/m)?.[1]);
  if (!lumen.some(entry => /^name = "lumen-engine"/m.test(entry)) || revisions.includes(undefined) || new Set(revisions).size !== 1) {
    throw new Error('Release requires GitHub-pinned Lumen packages. Disable local overrides and refresh Cargo.lock.');
  }
}
