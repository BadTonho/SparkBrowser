import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { generatePassword, GENERATED_LENGTH } from '../src/lib/services/vault/password-generator.js';
import { vaultError } from '../src/lib/services/vault/errors.js';
import { avatarHue, groupEntries, siteOf } from '../src/lib/services/vault/groups.js';
import { isIdle, REVEAL_IDLE_MS, watchIdle } from '../src/lib/services/vault/idle.js';

const read = path => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');

// A deterministic random source: counts upward, so every character choice is predictable.
const counter = () => { let n = 0; return array => { array[0] = n++ * 2654435761 % 0x100000000; return array; }; };

test('a generated password has every kind of character, the requested length and no look-alikes', () => {
  for (let run = 0; run < 50; run++) {
    const password = generatePassword();
    assert.equal(password.length, GENERATED_LENGTH);
    assert.match(password, /[a-z]/);
    assert.match(password, /[A-Z]/);
    assert.match(password, /[0-9]/);
    assert.match(password, /[^a-zA-Z0-9]/);
    assert.doesNotMatch(password, /[0OlI1]/);
  }
  assert.notEqual(generatePassword(), generatePassword());
});

test('the length is bounded and the random source is used without bias', () => {
  assert.equal(generatePassword(2).length, 4, 'room for one of each kind');
  assert.equal(generatePassword(500).length, 128);
  assert.equal(generatePassword(24, counter()).length, 24);
  // A value in the biased tail is thrown away and the source asked again.
  let calls = 0;
  const biased = array => { array[0] = calls++ === 0 ? 0xffffffff : 5; return array; };
  assert.ok(generatePassword(8, biased).length === 8 && calls > 8);
});

test('the backend copies secrets and clears the clipboard only if it still holds them', () => {
  const clipboard = read('src-tauri/src/vault/clipboard/mod.rs');
  assert.match(clipboard, /CLEAR_AFTER: Duration = Duration::from_secs\(30\)/);
  assert.match(clipboard, /clear_if_unchanged/);
  assert.match(read('src-tauri/src/vault/clipboard/platform_windows.rs'), /GetClipboardSequenceNumber[\s\S]*CanIncludeInClipboardHistory/);
  assert.match(read('src-tauri/src/vault/clipboard/platform_linux.rs'), /wait_for_text\(\)[\s\S]*digest/);
  assert.match(read('src-tauri/src/lib.rs'), /RunEvent::Exit => \{\s*vault::clipboard::clear_on_exit\(app\);/);
  // The password is copied by id: the interface never receives it to copy it.
  const detail = read('src/lib/components/settings/passwords/VaultDetail.svelte');
  assert.match(detail, /copyEntryPassword\(entry\.id\)/);
  assert.ok(!/navigator\.clipboard/.test(detail + read('src/lib/components/settings/passwords/VaultList.svelte') + read('src/lib/components/settings/passwords/RecoveryKeyDialog.svelte')));
});

test('a refresh after an action keeps the error of that action visible', () => {
  const store = read('src/lib/stores/vaultStore.ts');
  assert.match(store, /if \(!keepFailure\) vaultFailure\.set\(null\);/);
  assert.match(store, /run\(getVaultStatus, true\)/);
  assert.match(store, /run\(listVaultEntries, true\)/);
  assert.equal(vaultError('vault.clipboard_failed').key, 'passwords.copy_failed');
});

test('backend error codes become stable messages and never echo unknown text', () => {
  assert.deepEqual(vaultError('vault.wrong_secret'), { key: 'passwords.error_wrong_secret', values: {}, code: 'vault.wrong_secret' });
  assert.deepEqual(vaultError(new Error('vault.throttled:12')).values, { seconds: 12 });
  assert.equal(vaultError('vault.locked').key, 'passwords.error_locked');
  assert.equal(vaultError('vault.private_window').key, 'passwords.private_unavailable');
  const unknown = vaultError('something with a secret: hunter2');
  assert.equal(unknown.key, 'passwords.error_generic');
  assert.equal(unknown.code, 'vault.failed');
  assert.ok(!JSON.stringify(unknown).includes('hunter2'));
});

test('every message the vault screens use exists in both catalogs', () => {
  const en = JSON.parse(read('src/lib/i18n/catalogs/en/passwords.json'));
  const pt = JSON.parse(read('src/lib/i18n/catalogs/pt-BR/passwords.json'));
  assert.deepEqual(Object.keys(pt), Object.keys(en));
  const files = [
    ...readdirSync(new URL('../src/lib/components/settings/passwords/', import.meta.url)).map(f => `src/lib/components/settings/passwords/${f}`),
    'src/lib/services/vault/errors.js',
  ];
  for (const file of files) {
    for (const [, key] of read(file).matchAll(/["'](passwords\.[a-z_]+)["']/g)) assert.ok(key in en, `${key} in ${file}`);
  }
  assert.match(read('src/lib/i18n/catalogs.ts'), /passwordsEn/);
  assert.match(read('src/lib/i18n/catalogs-pt.ts'), /passwordsPt/);
});

test('Settings has a Passwords category with search entries and the not-audited warning', () => {
  assert.match(read('src/lib/stores/settingsStore.ts'), /\| "passwords"/);
  assert.match(read('src/lib/stores/settingsStore.ts'), /"passwords",\r?\n\s*"downloads",\r?\n\s*"shortcuts"/);
  const catalog = read('src/lib/components/settings/settings-catalog.ts');
  assert.match(catalog, /id: "passwords", icon: "lock", label: "Autofill & Passwords"/);
  assert.match(catalog, /category: "passwords", targetId: "passwords-heading"/);
  assert.match(read('src/lib/components/settings/settings-sections.ts'), /passwords: \(\) => import\("\.\/passwords\/PasswordSettings\.svelte"\)/);
  const screen = read('src/lib/components/settings/passwords/PasswordSettings.svelte');
  assert.match(screen, /id="passwords-heading"/);
  assert.match(screen, /passwords\.warning_title/);
  assert.ok(!/\{#if[^}]*warning/.test(screen), 'the warning is not conditional');
});

test('the vault screens never keep secrets around after use', () => {
  assert.match(read('src/lib/components/settings/passwords/VaultSetup.svelte'), /password = "";\s*confirmation = "";/);
  assert.match(read('src/lib/components/settings/passwords/VaultUnlock.svelte'), /secret = "";\s*if \(!value\) return;/);
  assert.match(read('src/lib/components/settings/passwords/EntryEditor.svelte'), /password = "";\s*notes = "";/);
  // The list only ever holds summaries; passwords are fetched one at a time on request.
  const types = read('src/lib/types/vault.ts');
  assert.match(types, /interface VaultSummary \{[^}]*\}/);
  assert.ok(!/interface VaultSummary \{[^}]*password/.test(types));
  const store = read('src/lib/stores/vaultStore.ts');
  assert.ok(!/localStorage|sessionStorage|safeStorage/.test(store), 'nothing is persisted by the interface');
});

test('every vault command is registered end to end', () => {
  const commands = ['vault_status', 'vault_create', 'vault_unlock', 'vault_unlock_recovery', 'vault_unlock_hello', 'vault_hello_enable', 'vault_hello_disable', 'vault_password_enable', 'vault_password_disable', 'vault_set_require_hello', 'vault_import_csv', 'vault_export_csv', 'vault_save_recovery_file', 'vault_dev_seed', 'vault_dev_remove', 'vault_lock', 'vault_list', 'vault_reveal', 'vault_save_entry', 'vault_delete_entry', 'vault_change_master_password', 'vault_rotate_key', 'vault_set_auto_lock', 'vault_reset', 'vault_copy_password', 'vault_copy_text'];
  const manifest = read('src-tauri/src/commands/manifest.rs');
  const capabilities = read('src-tauri/capabilities/default.json');
  const lib = read('src-tauri/src/lib.rs');
  const bridge = read('src/lib/services/bridge/vault.ts');
  const source = read('src-tauri/src/commands/vault.rs');
  for (const command of commands) {
    assert.ok(manifest.includes(`"${command}"`), `${command} in the manifest`);
    assert.ok(capabilities.includes(`"allow-${command.replaceAll('_', '-')}"`), `${command} in the capabilities`);
    assert.match(lib, new RegExp(`\\b${command},`), `${command} in lib.rs`);
    assert.ok(bridge.includes(`"${command}"`), `${command} in the bridge`);
    assert.ok(source.includes(`pub async fn ${command}(`) || source.includes(`pub fn ${command}(`), `${command} implemented`);
  }
  // Every command refuses private windows first.
  const bodies = source.split('#[tauri::command]').slice(1);
  assert.equal(bodies.length, commands.length);
  // Only reading and unlocking may work in a private window (and only with "autofill in private windows" on);
  // everything that changes the vault refuses it.
  const readOnly = new Set(['vault_status', 'vault_unlock', 'vault_unlock_recovery', 'vault_unlock_hello', 'vault_lock', 'vault_list', 'vault_reveal']);
  for (const body of bodies) {
    const name = /fn (vault_\w+)\(/.exec(body)[1];
    assert.match(body, readOnly.has(name) ? /allowed_read\(&app\)\?;/ : /allowed\(&app\)\?;/, name);
  }
  assert.match(lib, /manage\(vault::service::VaultService::default\(\)\)/);
});

test('vault backups carry only encrypted blobs and private windows stay isolated by default', () => {
  const validation = read('src-tauri/src/backup/validation.rs');
  assert.match(validation, /validate_header/);
  assert.match(validation, /valid_id/);
  assert.match(validation, /AUTO_LOCK_CHOICES/);
  const privateSession = read('src-tauri/src/private_session.rs');
  const copied = privateSession.slice(privateSession.indexOf('const COPIED_TABLES'), privateSession.indexOf('];', privateSession.indexOf('const COPIED_TABLES')));
  assert.ok(!/vault/.test(copied));
  // The vault is copied only when the person turned on autofill in private windows.
  assert.match(privateSession, /private_autofill_on\(conn\)/);
});

test('nothing in the vault code logs or prints a secret', () => {
  const ops = readdirSync(new URL('../src-tauri/src/vault/ops/', import.meta.url)).filter(f => f !== 'tests.rs').map(f => `src-tauri/src/vault/ops/${f}`);
  assert.ok(ops.length >= 5, 'the vault operations are all checked');
  for (const file of [...ops, 'src-tauri/src/vault/crypto.rs', 'src-tauri/src/vault/service.rs', 'src-tauri/src/commands/vault.rs', 'src-tauri/src/vault/clipboard/mod.rs', 'src-tauri/src/vault/clipboard/platform_windows.rs', 'src-tauri/src/vault/clipboard/platform_linux.rs']) {
    const code = read(file).split('#[cfg(test)]')[0];
    assert.ok(!/println!|eprintln!|dbg!/.test(code), `${file} prints nothing`);
    for (const [line] of code.matchAll(/error_log::[a-z_]+\([^;]*;/gs)) {
      assert.ok(!/password|recovery_key|master|secret_value|\bkey\b/i.test(line.replace(/"[^"]*"/g, '')), `${file} logs only fixed text: ${line.slice(0, 80)}`);
    }
  }
});

test('the unlock methods are independent: password, Windows Hello or both, never none', () => {
  const store = read('src/lib/stores/vaultStore.ts');
  assert.match(store, /createNewVault\(masterPassword: string \| null, useHello: boolean\)/);
  const setup = read('src/lib/components/settings/passwords/VaultSetup.svelte');
  assert.match(setup, /noMethod/);
  assert.match(setup, /hello_available/);
  const options = read('src/lib/components/settings/passwords/VaultSettings.svelte');
  assert.match(options, /disabled=\{\$vaultBusy \|\| !hasHello\}[^>]*vault-password-off/);
  assert.match(options, /disabled=\{\$vaultBusy \|\| !hasPassword\}[^>]*vault-hello-off/);
  for (const code of ['hello_cancelled', 'hello_failed', 'hello_unavailable', 'method_unavailable', 'method_already_on', 'last_method']) {
    assert.equal(vaultError(`vault.${code}`).key, `passwords.error_${code}`);
  }
});

test('Windows Hello is Windows-only, asks Windows off the database thread and keeps no secret of its own', () => {
  const hello = read('src-tauri/src/vault/hello/mod.rs');
  assert.match(hello, /#\[cfg\(windows\)\][\s\S]*platform_windows\.rs[\s\S]*#\[cfg\(not\(windows\)\)\][\s\S]*platform_other\.rs/);
  assert.match(read('src-tauri/src/vault/hello/platform_other.rs'), /Err\(HelloError::Unavailable\)/);
  assert.match(read('src-tauri/src/vault/hello/platform_windows.rs'), /KeyCredentialManager[\s\S]*RequestSignAsync/);
  const commands = read('src-tauri/src/commands/vault.rs');
  assert.match(commands, /spawn_blocking\(work\)/);
  // A failed Windows Hello unlock is not a wrong guess: it must not feed the brake.
  const helloOps = read('src-tauri/src/vault/ops/hello.rs');
  const helloUnlock = helloOps.slice(helloOps.indexOf('pub fn unlock_with_hello'), helloOps.indexOf('pub fn requires_hello'));
  assert.ok(helloUnlock.includes('crypto::unlock_with_hello'), 'the Windows Hello unlock is the part checked');
  assert.ok(!/service\.failure/.test(helloUnlock));
});

test('the list is grouped by site, like other browsers password pages', () => {
  const entry = (title, url, username) => ({ id: title + username, title, url, username });
  assert.equal(siteOf(entry('x', 'https://www.Discord.com/login', 'a')), 'discord.com');
  assert.equal(siteOf(entry('x', 'roblox.com/home', 'a')), 'roblox.com');
  assert.equal(siteOf(entry('My Wifi', '', 'a')), 'my wifi');
  assert.equal(siteOf(entry('', '', '')), '—');
  const groups = groupEntries([
    entry('Supabase', 'https://supabase.com', 'zed'),
    entry('Supabase', 'https://app.supabase.com', 'amy'),
    entry('Supabase', 'https://supabase.com/x', 'bob'),
    entry('Discord', 'https://discord.com', 'me'),
  ]);
  assert.deepEqual(groups.map(g => [g.site, g.entries.length]), [['app.supabase.com', 1], ['discord.com', 1], ['supabase.com', 2]]);
  assert.deepEqual(groups[2].entries.map(e => e.username), ['bob', 'zed']);
  assert.deepEqual(groupEntries([entry('A', 'https://a.test', 'u'), entry('B', 'https://b.test', 'v')], 'V').map(g => g.site), ['b.test']);
  assert.equal(avatarHue('discord.com'), avatarHue('discord.com'));
  assert.ok(avatarHue('x') >= 0 && avatarHue('x') < 360);
});

test('settings rows: Windows Hello each time, import, export and delete, all through the backend', () => {
  const settings = read('src/lib/components/settings/passwords/VaultSettings.svelte');
  assert.match(settings, /role="switch"[\s\S]*!hasHello/);
  assert.match(settings, /importPasswords\(\)/);
  assert.match(settings, /exportPasswords\(null\)/);
  assert.match(settings, /eraseVault\(\)/);
  const bridge = read('src/lib/services/bridge/vault.ts');
  // The file is chosen and read by the backend: its contents never travel through the interface.
  assert.ok(!/FileReader|<input[^>]*type="file"/.test(settings + read('src/lib/stores/vaultStore.ts')));
  assert.match(bridge, /importVaultCsv = \(\) => invoke<VaultImportResult \| null>\("vault_import_csv"\)/);
  const commands = read('src-tauri/src/commands/vault.rs');
  // Showing or copying a password is guarded by the Windows Hello requirement; exporting always asks.
  assert.match(commands, /vault_reveal[\s\S]*?reveal_confirmed[\s\S]*?Proof::Password[\s\S]*?hello_step[\s\S]*?Proof::Hello/);
  assert.match(commands, /vault_copy_password[\s\S]*?confirm_if_required[\s\S]*?ops::password/);
  assert.match(commands, /vault_export_csv[\s\S]*?confirm_reveal[\s\S]*?Proof::Password[\s\S]*?hello_step[\s\S]*?Proof::Hello[\s\S]*?export_entries/);
  for (const code of ['hello_required', 'import_invalid', 'import_too_large', 'import_failed', 'export_failed']) {
    assert.equal(vaultError(`vault.${code}`).key, `passwords.error_${code}`);
  }
});

test('the recovery key can be saved to a file, only when the text is shaped like a key', () => {
  const dialog = read('src/lib/components/settings/passwords/RecoveryKeyDialog.svelte');
  assert.match(dialog, /vault-recovery-download/);
  assert.match(dialog, /saveRecoveryKeyFile\(\$vaultRecoveryKey\)/);
  const commands = read('src-tauri/src/commands/vault.rs');
  assert.match(commands, /vault_save_recovery_file[\s\S]*?is_recovery_key_shape[\s\S]*?blocking_save_file/);
  assert.equal(vaultError('vault.save_failed').key, 'passwords.error_save_failed');
});

test('forms that ask for a secret open in a centered modal dialog, not inline under the row', () => {
  const dialog = read('src/lib/components/settings/passwords/VaultDialog.svelte');
  // Plain elements: a native <dialog> is not projected into the Settings tab, where it would simply vanish.
  assert.match(dialog, /class="vault-dialog-layer"/);
  assert.match(dialog, /role="dialog" aria-modal="true"/);
  assert.ok(!/<dialog[\s>]/.test(dialog.replace(/<!--[\s\S]*?-->/g, '').replace(/<script[\s\S]*?<\/script>/g, '')));
  const settings = read('src/lib/components/settings/passwords/VaultSettings.svelte');
  for (const form of ['vault-password-form', 'vault-change-password', 'vault-export-form', 'vault-delete-panel']) {
    assert.match(settings, new RegExp(`<VaultDialog[^>]*testid="${form}"`), form);
  }
  // Whatever was typed is dropped when the dialog closes.
  assert.match(settings, /function closePanel\(\)[\s\S]*formSecret = "";[\s\S]*current = "";[\s\S]*next = "";/);
});

test('the test-data buttons exist only in development: the interface checks DEV and the backend is debug-only', () => {
  const workspace = read('src/lib/components/settings/passwords/VaultWorkspace.svelte');
  assert.match(workspace, /\{#if import\.meta\.env\.DEV[^}]*\}[\s\S]*vault-dev-seed[\s\S]*vault-dev-remove/);
  assert.match(read('src-tauri/src/vault/mod.rs'), /#\[cfg\(debug_assertions\)\]\s*pub mod dev;/);
  const commands = read('src-tauri/src/commands/vault.rs');
  assert.match(commands, /vault_dev_seed[\s\S]*?#\[cfg\(debug_assertions\)\][\s\S]*?#\[cfg\(not\(debug_assertions\)\)\][\s\S]*?vault\.dev_only/);
  // Only entries marked as test data are ever removed.
  assert.match(read('src-tauri/src/vault/dev.rs'), /starts_with\(MARKER\)/);
});

test('five minutes away counts as idle, including a hidden tab or a sleeping computer', () => {
  assert.equal(REVEAL_IDLE_MS, 5 * 60 * 1000);
  assert.equal(isIdle(0, REVEAL_IDLE_MS - 1), false);
  assert.equal(isIdle(0, REVEAL_IDLE_MS), true);
  assert.equal(isIdle(1000, 1000 + 10 * 60 * 1000), true);
  assert.equal(isIdle(0, 5000, 1000), true);
});

test('the idle watcher expires once, after the limit, and activity postpones it', () => {
  const listeners = new Map();
  const target = { addEventListener: (name, fn) => listeners.set(name, fn), removeEventListener: name => listeners.delete(name) };
  const doc = { addEventListener: (name, fn) => listeners.set(name, fn), removeEventListener: name => listeners.delete(name) };
  let clock = 0;
  let expired = 0;
  const stop = watchIdle(() => expired++, { target, doc, now: () => clock, limit: 1000, every: 100000 });
  clock = 900;
  listeners.get('pointermove')();
  clock = 1800; // 900 ms after the last activity: still fine
  listeners.get('keydown')();
  assert.equal(expired, 0);
  // Away for longer than the limit, then back: it expires at the first sign of life, and only once.
  clock = 3000;
  listeners.get('visibilitychange')();
  listeners.get('pointerdown')();
  assert.equal(expired, 1);
  stop();
  assert.equal(listeners.size, 0, 'every listener is removed');
});

test('a password is only shown after a proof, in a page laid out like other browsers, and closed when away', () => {
  const list = read('src/lib/components/settings/passwords/VaultList.svelte');
  // Clicking a login asks first; only a confirmed reveal reaches the detail page.
  assert.match(list, /VaultConfirmDialog/);
  assert.match(list, /function confirmed\(revealed: VaultRevealed\)[\s\S]*detail = revealed/);
  assert.match(list, /watchIdle\(/);
  assert.match(list, /detail = null;\s*editing = null;\s*expired = true;/);
  const confirm = read('src/lib/components/settings/passwords/VaultConfirmDialog.svelte');
  assert.match(confirm, /reveal\(value\)/);
  assert.match(confirm, /reveal\(null\)/);
  assert.match(read('src/lib/components/settings/passwords/VaultList.svelte'), /revealEntry\(confirming!\.id, secret\)/);
  const detail = read('src/lib/components/settings/passwords/VaultDetail.svelte');
  for (const part of ['vault-detail-username', 'vault-detail-password', 'vault-detail-eye', 'vault-detail-copy', 'vault-edit', 'vault-delete']) {
    assert.ok(detail.includes(part), part);
  }
  // The password is masked with a fixed number of dots, so its length is not given away.
  assert.match(detail, /visible \? entry\.password : "•+"/);
  const bridge = read('src/lib/services/bridge/vault.ts');
  assert.match(bridge, /revealVaultEntry = \(id: string, currentPassword: string \| null\)/);
});

test('the password screens only use what the Settings tab projects (allowed tags, no inline styles)', () => {
  // The Settings tab shows a projection of the interface: tags and attributes outside this list are
  // dropped, so an element that is not in it simply does not appear there.
  const projection = read('src/lib/services/panel-presentation.ts');
  const allowed = new Set(projection.match(/const tags = new Set\(\[([^\]]*)\]\)/)[1].replaceAll('"', '').split(',').map(tag => tag.trim()));
  assert.ok(allowed.has('div') && allowed.has('button') && !allowed.has('dialog'), 'read the allowed list');
  const folders = ['src/lib/components/settings/passwords/', 'src/lib/components/settings/autofill/', 'src/lib/components/settings/'];
  for (const [folder, file] of folders.flatMap(folder => readdirSync(new URL(`../${folder}`, import.meta.url)).filter(name => name.endsWith('.svelte') && (folder.endsWith('settings/') ? name === 'DownloadSettings.svelte' : true)).map(name => [folder, name]))) {
    const markup = read(folder + file)
      .replace(/<script[\s\S]*?<\/script>/g, '')
      .replace(/<style[\s\S]*?<\/style>/g, '')
      .replace(/<!--[\s\S]*?-->/g, '');
    const used = new Set([...markup.matchAll(/<([a-z][a-z0-9]*)[\s>/]/g)].map(match => match[1]));
    const dropped = [...used].filter(tag => !allowed.has(tag));
    assert.deepEqual(dropped, [], `${file} uses tags the Settings tab does not show`);
    assert.ok(!/\sstyle=/.test(markup), `${file} has an inline style, which the Settings tab drops`);
  }
});

test('the password page has no containment that would pin its fixed dialogs to a section', () => {
  const css = read('src/lib/components/settings/passwords/passwords.css');
  assert.ok(!/container-type|contain\s*:/.test(css));
});

test('the optional 2FA code is computed by the backend, only with an open vault, and the secret is never logged', () => {
  const command = read('src-tauri/src/commands/vault_totp.rs');
  assert.match(command, /allowed_read\(&app\)\?;/);
  assert.match(command, /service\.key\(Instant::now\(\)\)\?;/);
  for (const [file, text] of [['src-tauri/src/commands/manifest.rs', '"vault_totp_code"'], ['src-tauri/capabilities/default.json', '"allow-vault-totp-code"'], ['src/lib/services/bridge/vault.ts', '"vault_totp_code"'], ['src-tauri/src/commands/manifest.rs', '"vault_scan_qr"'], ['src-tauri/capabilities/default.json', '"allow-vault-scan-qr"'], ['src/lib/services/bridge/vault.ts', '"vault_scan_qr"']]) {
    assert.ok(read(file).includes(text), `${text} in ${file}`);
  }
  assert.match(read('src-tauri/src/lib.rs'), /\bvault_totp_code,/);
  assert.match(read('src-tauri/src/lib.rs'), /\bvault_scan_qr,/);
  // Reading a QR picture changes nothing in the vault but still refuses private windows and a locked vault.
  const qrCommand = command.slice(command.indexOf('pub async fn vault_scan_qr'));
  assert.match(qrCommand, /super::vault::allowed\(&app\)\?;\s*service\.key\(Instant::now\(\)\)\?;/);
  assert.doesNotMatch(qrCommand.replace(/"[^"]*"/g, '""'), /report\([^;]*image/, 'the picture is never logged');
  // Only the stable error code reaches the log, never the secret that was typed.
  const logged = /error_log::report\(([^;]*)\);/.exec(command)[1];
  assert.match(logged, /^\s*Level::Warning,\s*"vault",\s*"[^"]*",\s*code,\s*$/, 'only the error code is logged');
  assert.match(read('src-tauri/src/vault/model.rs'), /pub totp: String/);
});

test('regression guards: NaN generator length, lock cleanup hooks, and TOTP trim/lock handling', () => {
  assert.equal(generatePassword(Number.NaN).length, GENERATED_LENGTH);
  const totp = read('src/lib/components/settings/passwords/TotpCode.svelte');
  assert.match(totp, /text !== secret\.trim\(\)/);
  assert.match(totp, /syncVaultLock\(\)/);
  assert.match(read('src/lib/stores/autofillStore.ts'), /onVaultLock\(forgetAutofill\)/);
  const store = read('src/lib/stores/vaultStore.ts');
  assert.match(store, /vaultRecoveryKey\.set\(null\)/);
  assert.match(store, /clearVaultViewState/);
});
