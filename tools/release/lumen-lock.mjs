export function checkLumenLock(lock) {
  const lumen = lock.split('[[package]]').filter(entry => /^name = "lumen-/m.test(entry));
  if (!lumen.length || lumen.some(entry => !/^source = "git\+https:\/\/github\.com\/TonhoStudios\/lumen\.git(?:\?[^"]*)?#[0-9a-f]{40}"\r?$/m.test(entry))) {
    throw new Error('Release requires GitHub-pinned Lumen packages. Disable local overrides and refresh Cargo.lock.');
  }
}
