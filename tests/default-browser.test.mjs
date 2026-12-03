import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

test("default browser commands are registered in ACL manifest and Tauri handler", () => {
  const manifest = readFileSync("src-tauri/src/commands/manifest.rs", "utf8");
  const lib = readFileSync("src-tauri/src/lib.rs", "utf8");
  for (const command of ["get_default_browser_status", "set_default_browser"]) {
    assert.match(manifest, new RegExp(`"${command}"`));
    assert.match(lib, new RegExp(`\\b${command}\\b`));
  }
});

test("Windows NSIS installer hook registers HTTP/HTTPS URL associations under HKCU", () => {
  const tauriConf = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"));
  assert.equal(
    tauriConf.bundle.windows.nsis.installerHooks,
    "resources/windows/installer-hooks.nsh"
  );

  const hooks = readFileSync("src-tauri/resources/windows/installer-hooks.nsh", "utf8");
  assert.match(hooks, /!macro NSIS_HOOK_POSTINSTALL/);
  assert.match(hooks, /!macro NSIS_HOOK_PREUNINSTALL/);
  assert.match(hooks, /Software\\Classes\\SparkURL/);
  assert.match(hooks, /Software\\Clients\\StartMenuInternet\\Spark\\Capabilities\\URLAssociations" "http" "SparkURL"/);
  assert.match(hooks, /Software\\Clients\\StartMenuInternet\\Spark\\Capabilities\\URLAssociations" "https" "SparkURL"/);
  assert.match(hooks, /Software\\RegisteredApplications" "Spark"/);
  assert.doesNotMatch(hooks, /FileAssociations/);
});

test("Linux desktop template advertises WebBrowser category, %u placeholder, and HTTP/HTTPS handlers", () => {
  const desktop = readFileSync("src-tauri/resources/linux/spark.desktop", "utf8");
  assert.match(desktop, /^Categories=Network;WebBrowser;/m);
  assert.match(desktop, /^Exec=\{\{exec\}\} %u$/m);
  assert.match(desktop, /^MimeType=x-scheme-handler\/http;x-scheme-handler\/https;/m);
  assert.doesNotMatch(desktop, /text\/html/);
});

test("Default browser settings entry is searchable and translated in EN and PT-BR", () => {
  const catalog = readFileSync("src/lib/components/settings/settings-catalog.ts", "utf8");
  assert.match(catalog, /id:\s*"default-browser"/);
  assert.match(catalog, /targetId:\s*"setting-default-browser"/);

  const en = JSON.parse(readFileSync("src/lib/i18n/catalogs/en/settings.json", "utf8"));
  const pt = JSON.parse(readFileSync("src/lib/i18n/catalogs/pt-BR/settings.json", "utf8"));
  const keys = [
    "settings.default_browser_title",
    "settings.default_browser_description",
    "settings.default_browser_checking",
    "settings.default_browser_is_default",
    "settings.default_browser_not_default",
    "settings.default_browser_unknown",
    "settings.default_browser_unsupported",
    "settings.default_browser_windows_hint",
    "settings.default_browser_action",
    "settings.default_browser_error_register",
    "settings.default_browser_error_open_settings",
    "settings.default_browser_error_set",
  ];
  for (const key of keys) {
    assert.equal(typeof en[key], "string", `missing EN key ${key}`);
    assert.equal(typeof pt[key], "string", `missing PT-BR key ${key}`);
    assert.ok(en[key].length > 0, `empty EN key ${key}`);
    assert.ok(pt[key].length > 0, `empty PT-BR key ${key}`);
  }
});
