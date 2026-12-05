import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
// The sync code: every file of `backup/sync/` together.
const readSync = () => readdirSync(new URL('../src-tauri/src/backup/sync/', import.meta.url)).sort().map(f => read(`src-tauri/src/backup/sync/${f}`)).join('\n');

const read = path => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8').replace(/\r\n/g, '\n');
// The Data & Backup page: the page itself, then its sync cards and their shared styles.
const readBackupPage = () => ['BackupSettings.svelte', 'backup/BackupSyncCard.svelte', 'backup/BackupGitHubCard.svelte', 'backup/SyncSwitchRow.svelte', 'backup/sync-cards.css'].map(f => read(`src/lib/components/settings/${f}`)).join('\n');

test('"What syncs" offers every group and keeps at least one on', () => {
  const page = readBackupPage();
  assert.match(page, /const SYNC_GROUPS: RestoreGroup\[\] = \["workspaces", "bookmarks", "sessions", "notes", "site_search", "privacy", "history", "extensions", "vault", "settings", "shortcuts"\];/);
  assert.match(page, /disabled=\{\$backupBusy \|\| \(on && \$backupSyncState\.options\.groups\.length === 1\) \|\|/, 'the last group cannot be turned off');
  assert.match(page, /if \(next\.length\) void saveSyncOptions\(\{ groups: next \}\);/);
  for (const language of ['en', 'pt-BR']) {
    const catalog = JSON.parse(read(`src/lib/i18n/catalogs/${language}/backup.json`));
    for (const key of ['backup.sync_section_groups', 'backup.sync_groups_hint', 'backup.group_site_search', 'backup.group_shortcuts']) assert.ok(key in catalog, `${key} in ${language}`);
  }
});

test('every sync path filters by the groups of this computer', () => {
  const sync = readSync();
  assert.doesNotMatch(sync, /fingerprint_hex\((&?document|&remote|&local|&synced_doc)\)/, 'no sync path fingerprints unfiltered data');
  assert.equal(sync.match(/sync_restore_options\(&groups\)/g).length, 3, 'the direct pull, the start-up apply and the version review only accept the synced groups');
  assert.match(sync, /crate::backup::sync_filter::filter\(&mut document, &groups\);/, 'only the synced groups leave this computer');
  assert.match(read('src-tauri/src/backup/sync_options.rs'), /groups: RestoreGroup::ALL\.to_vec\(\),/, 'everything syncs by default');
});

test('the vault leaves the computer only when chosen and inside an encrypted backup', () => {
  // Sync: the vault group is not chosen by default and only applies while backups are encrypted.
  const model = read('src-tauri/src/backup/model.rs');
  const syncDefault = model.slice(model.indexOf('pub const SYNC_DEFAULT'), model.indexOf('];', model.indexOf('pub const SYNC_DEFAULT')));
  assert.ok(syncDefault.length > 0 && !syncDefault.includes('Vault'), 'sync does not choose the vault by default');
  const options = read('src-tauri/src/backup/sync_options.rs');
  assert.match(options, /groups: RestoreGroup::SYNC_DEFAULT\.to_vec\(\)/);
  assert.match(options, /super::vault_policy::sync_groups\(conn, load\(conn\)\.groups\)/, 'every sync path reads the groups through the vault rule');
  // Backup files and GitHub drop the vault unless the person included it and encryption is on.
  for (const path of ['src-tauri/src/commands/backup.rs', 'src-tauri/src/backup/github_backup.rs']) {
    const source = read(path);
    assert.match(source, /vault_policy::files_carry_vault\(conn\)/, `${path} asks the vault rule`);
    assert.match(source, /if !with_vault \{\s*document\.data\.vault = None;/, `${path} leaves the vault out`);
  }
  const github = read('src-tauri/src/backup/github_backup.rs');
  assert.ok(github.indexOf('document.data.vault = None') < github.indexOf('fingerprint_hex(&document)'), 'GitHub fingerprints what it sends');
  // The interface cannot turn the vault on for sync while encryption is off.
  const page = readBackupPage();
  assert.match(page, /\(group === "vault" && !on && !\$localBackupState\.encryption_enabled\)/);
  const card = read('src/lib/components/settings/backup/BackupEncryptionCard.svelte');
  assert.match(card, /disabled=\{busy \|\| !enabled\} testid="backup-include-vault-switch"/);
});
