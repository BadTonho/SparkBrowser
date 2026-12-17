//! The signed update file of a Lumen release (`<system>-update.lup`), published by
//! `TonhoStudios/lumen`: a 64-byte Ed25519 signature, then `LUP1`, the system, the version and the
//! runtime files, each after its length. The signature covers everything after it, so neither the
//! version nor the system can be changed. The format is that of Lumen's `sign_update.py`.
use std::fmt;

/// Raw Ed25519 public keys (hexadecimal) allowed to sign Lumen. A new key is added here, and
/// released, before Lumen starts signing with it.
const PUBLIC_KEYS: &[&str] = &["85c22cc52fb35916928a69af7b3755b4ec1237e46cad414f97d961a553cb08d0"];
/// The limit Lumen's own updater uses.
pub const MAX_BUNDLE_BYTES: u64 = 96 * 1024 * 1024;
const SIGNATURE_BYTES: usize = 64;
/// The only runtime protocol this Spark speaks.
pub const PROTOCOL: u64 = 1;

#[cfg(windows)]
pub const FILES: [&str; 4] = [
    "LumenWebView.exe",
    "LumenContent.exe",
    "LumenWebView.dll",
    "runtime.json",
];
#[cfg(not(windows))]
pub const FILES: [&str; 4] = [
    "lumen-webview",
    "lumen-content",
    "liblumen_webview.so",
    "runtime.json",
];
/// The first two files are programs.
#[cfg(unix)]
pub const PROGRAMS: usize = 2;

const PREFIX: &[u8] = if cfg!(windows) {
    b"LUP1win64"
} else {
    b"LUP1lin64"
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);

impl Version {
    /// Plain `X.Y.Z`, the only form Lumen releases use.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('.').map(|part| part.parse().ok());
        let version = Self(parts.next()??, parts.next()??, parts.next()??);
        // Printing it back refuses signs and leading zeros.
        (parts.next().is_none() && version.to_string() == text).then_some(version)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

#[derive(Debug)]
pub struct Bundle<'a> {
    pub version: Version,
    /// In the order of `FILES`.
    pub files: [&'a [u8]; 4],
}

impl Bundle<'_> {
    /// Whether Spark can talk to this runtime, as its `runtime.json` declares.
    pub fn is_compatible(&self) -> bool {
        serde_json::from_slice::<serde_json::Value>(self.files[3])
            .is_ok_and(|info| info["abi"].as_u64() == Some(PROTOCOL))
    }
}

/// Checks the signature and splits the file. Nothing in it is used before the signature matches.
pub fn open(bytes: &[u8]) -> Result<Bundle<'_>, String> {
    open_with(bytes, PUBLIC_KEYS)
}

fn key_bytes(key: &str) -> Option<Vec<u8>> {
    (0..key.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(key.get(at..at + 2)?, 16).ok())
        .collect()
}

fn open_with<'a>(bytes: &'a [u8], keys: &[&str]) -> Result<Bundle<'a>, String> {
    let (signature, body) = bytes
        .split_at_checked(SIGNATURE_BYTES)
        .ok_or("the file is too short")?;
    let signed = keys.iter().filter_map(|key| key_bytes(key)).any(|key| {
        ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, key)
            .verify(body, signature)
            .is_ok()
    });
    if !signed {
        return Err("the signature does not match".into());
    }
    let mut rest = body
        .strip_prefix(PREFIX)
        .ok_or("the file is for another system")?;
    let version = Version(word(&mut rest)?, word(&mut rest)?, word(&mut rest)?);
    let mut files = [&[][..]; 4];
    for file in &mut files {
        let length = word(&mut rest)? as usize;
        let (data, next) = rest
            .split_at_checked(length)
            .filter(|_| length > 0)
            .ok_or("a file inside is incomplete")?;
        *file = data;
        rest = next;
    }
    if !rest.is_empty() {
        return Err("there is data after the last file".into());
    }
    Ok(Bundle { version, files })
}

fn word(rest: &mut &[u8]) -> Result<u32, String> {
    let (value, next) = rest
        .split_first_chunk::<4>()
        .ok_or("the file is incomplete")?;
    *rest = next;
    Ok(u32::from_le_bytes(*value))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    /// A file signed with a test key, and that key.
    pub fn signed(body: &[u8]) -> (Vec<u8>, String) {
        let pair = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
        let key = pair
            .public_key()
            .as_ref()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        ([pair.sign(body).as_ref(), body].concat(), key)
    }

    fn body(prefix: &[u8], info: &[u8]) -> Vec<u8> {
        let mut body = prefix.to_vec();
        for part in [0u32, 17, 2] {
            body.extend(part.to_le_bytes());
        }
        for file in [b"runtime".as_slice(), b"content", b"library", info] {
            body.extend((file.len() as u32).to_le_bytes());
            body.extend(file);
        }
        body
    }

    #[test]
    fn opens_only_signed_complete_files_for_this_system() {
        let good = body(PREFIX, br#"{"abi":1}"#);
        let (file, key) = signed(&good);
        let keys = [key.as_str()];
        let bundle = open_with(&file, &keys).unwrap();
        assert_eq!(bundle.version, Version(0, 17, 2));
        assert_eq!(bundle.files[1], b"content");
        assert!(bundle.is_compatible());

        assert!(open(&file).is_err(), "only the pinned key is accepted");
        let mut changed = file.clone();
        changed[SIGNATURE_BYTES + PREFIX.len() + 4] = 99;
        assert!(open_with(&changed, &keys).is_err(), "the version is signed");
        for bad in [
            body(b"LUP1mac64", b"{}"),
            good[..good.len() - 1].to_vec(),
            [good.as_slice(), b"x"].concat(),
        ] {
            assert!(open_with(&signed(&bad).0, &keys).is_err());
        }
        assert!(open_with(&[], &keys).is_err());
        let (newer, _) = signed(&body(PREFIX, br#"{"abi":2}"#));
        assert!(!open_with(&newer, &keys).unwrap().is_compatible());
    }

    #[test]
    fn versions_are_plain_numbers_and_compare_as_numbers() {
        assert!(Version::parse("0.10.0") > Version::parse("0.9.9"));
        for bad in [
            "",
            "1.2",
            "1.2.3.4",
            "1.2.3-beta",
            "+1.2.3",
            "01.2.3",
            "1..3",
        ] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
    }
}
