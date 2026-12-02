use crate::database::preferences_repo;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU8, Ordering};

pub const AWAITING: &str = "AwaitingConfirmation";
pub const BLOCKED: &str = "downloads.risk_blocked";
pub const DISCARDED: &str = "downloads.risk_discarded";
pub const CONFIRMATION_REQUIRED: &str = "downloads.confirmation_required";
const KEY: &str = "download_security_level";

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    #[default]
    Ask = 0,
    Block = 1,
    Allow = 2,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct DownloadRisk {
    pub named: bool,
    pub native_kept: bool,
    pub approved_hash: Option<String>,
    pub publication_authorized: bool,
}

#[derive(Default)]
pub struct Policy(AtomicU8);

impl Policy {
    pub fn get(&self) -> Level {
        match self.0.load(Ordering::Acquire) {
            1 => Level::Block,
            2 => Level::Allow,
            _ => Level::Ask,
        }
    }

    pub fn load(&self, conn: &rusqlite::Connection) {
        match preferences_repo::load(conn, KEY) {
            Ok(None) => {}
            Ok(Some(value)) => match value.as_str() {
                "ask" => self.apply(Level::Ask),
                "block" => self.apply(Level::Block),
                "allow" => self.apply(Level::Allow),
                _ => crate::error_log::warn(
                    "Downloads: invalid security level in profile preferences",
                ),
            },
            Err(_) => {
                crate::error_log::warn("Downloads: could not read the profile security level")
            }
        }
    }

    pub fn save(&self, conn: &rusqlite::Connection, level: Level) -> Result<(), String> {
        let value = match level {
            Level::Ask => "ask",
            Level::Block => "block",
            Level::Allow => "allow",
        };
        preferences_repo::store(conn, KEY, value)?;
        self.apply(level);
        Ok(())
    }

    fn apply(&self, level: Level) {
        self.0.store(level as u8, Ordering::Release);
    }
}

const DANGEROUS: &[&str] = &[
    "appimage",
    "bash",
    "deb",
    "desktop",
    "fish",
    "rpm",
    "run",
    "sh",
    "zsh",
    "ade",
    "adp",
    "app",
    "application",
    "appref-ms",
    "appx",
    "appxbundle",
    "bas",
    "bat",
    "chm",
    "cmd",
    "com",
    "cpl",
    "crt",
    "dll",
    "drv",
    "gadget",
    "hta",
    "inf",
    "ins",
    "isp",
    "jar",
    "js",
    "jse",
    "lnk",
    "mad",
    "maf",
    "mag",
    "mam",
    "maq",
    "mar",
    "mas",
    "mat",
    "mau",
    "mav",
    "maw",
    "mda",
    "mdb",
    "mde",
    "mdt",
    "mdw",
    "mdz",
    "msc",
    "msh",
    "msh1",
    "msh2",
    "mshxml",
    "msh1xml",
    "msh2xml",
    "msi",
    "msix",
    "msixbundle",
    "msp",
    "mst",
    "ocx",
    "pcd",
    "pif",
    "plg",
    "prf",
    "prg",
    "ps1",
    "ps1xml",
    "ps2",
    "ps2xml",
    "psc1",
    "psc2",
    "psd1",
    "psm1",
    "reg",
    "scf",
    "scr",
    "sct",
    "shb",
    "shs",
    "sys",
    "url",
    "vb",
    "vbe",
    "vbs",
    "vsix",
    "ws",
    "wsc",
    "wsf",
    "wsh",
    "xbap",
    "exe",
];

pub fn risky_name(name: &str) -> bool {
    fn classified(name: &str) -> bool {
        let name = name.rsplit(['/', '\\']).next().unwrap_or_default();
        let has_risky_extension = |name: &str| {
            name.trim_end_matches(['.', ' '])
                .rsplit_once('.')
                .is_some_and(|(_, extension)| {
                    DANGEROUS
                        .iter()
                        .any(|item| item.eq_ignore_ascii_case(extension))
                })
        };
        has_risky_extension(name)
            || name
                .split_once(':')
                .is_some_and(|(base, _)| has_risky_extension(base))
    }
    if classified(name) {
        return true;
    }
    if !name.contains('%') {
        return false;
    }
    let mut bytes = Vec::with_capacity(name.len());
    let mut source = name.as_bytes();
    while let Some((&byte, rest)) = source.split_first() {
        if byte == b'%' && rest.len() >= 2 {
            let high = char::from(rest[0]).to_digit(16);
            let low = char::from(rest[1]).to_digit(16);
            if let (Some(high), Some(low)) = (high, low) {
                bytes.push((high * 16 + low) as u8);
                source = &rest[2..];
                continue;
            }
        }
        bytes.push(byte);
        source = rest;
    }
    classified(&String::from_utf8_lossy(&bytes))
}

pub fn risky_url(url: &str) -> bool {
    tauri::Url::parse(url)
        .ok()
        .and_then(|url| url.path_segments()?.next_back().map(risky_name))
        .unwrap_or(false)
}

/// Check both filename parameters, including RFC 5987's charset'language'value form.
pub fn risky_disposition(header: &str) -> bool {
    let mut quoted = false;
    let mut escaped = false;
    header
        .split(|ch| {
            if escaped {
                escaped = false;
            } else if quoted && ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                quoted = !quoted;
            } else if !quoted && ch == ';' {
                return true;
            }
            false
        })
        .skip(1)
        .any(|parameter| {
            let Some((key, value)) = parameter.split_once('=') else {
                return false;
            };
            let value = value.trim().trim_matches('"');
            let key = key.trim();
            if key.eq_ignore_ascii_case("filename*") {
                value.splitn(3, '\'').nth(2).is_some_and(risky_name)
            } else {
                key.eq_ignore_ascii_case("filename") && risky_name(value)
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn risk_uses_names_independently_of_case_or_encoding() {
        assert!(risky_name("C:\\Users\\A\\SETUP.ExE. "));
        assert!(risky_name("multi.part.PS1"));
        assert!(risky_name("release:setup.sh"));
        assert!(risky_name("setup.exe:stream"));
        assert!(risky_url("https://test.invalid/setup%2Eexe?file=photo.png"));
        assert!(risky_disposition(
            "attachment; filename=\"with; semicolon.JAR\""
        ));
        assert!(risky_disposition(
            "attachment; filename=photo.png; filename*=UTF-8''l%2EMSI"
        ));
        assert!(!risky_name("setup.exe.zip"));
        assert!(!risky_disposition(
            "attachment; filename=photo.png; other=setup.exe"
        ));
    }

    #[test]
    fn setting_is_profile_local_with_ask_as_fallback() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        preferences_repo::initialize_preferences_table(&conn).unwrap();
        let policy = Policy::default();
        policy.load(&conn);
        assert_eq!(policy.get(), Level::Ask);
        policy.save(&conn, Level::Block).unwrap();
        let restarted = Policy::default();
        restarted.load(&conn);
        assert_eq!(restarted.get(), Level::Block);
        preferences_repo::store(&conn, KEY, "unknown").unwrap();
        let fallback = Policy::default();
        fallback.load(&conn);
        assert_eq!(fallback.get(), Level::Ask);
    }
}
