//! The signed manifest that says which FFmpeg build to download. It is published by the
//! `TonhoStudios/spark-tools` repository (docs/en/contributing/ffmpeg-tools.md) and signed with its
//! Ed25519 key, so a new FFmpeg build reaches Spark without a new Spark release. A copy of the
//! manifest current when Spark was built ships inside it, for when the repository cannot be reached.
//! Nothing is downloaded or run unless the signature matches one of `PUBLIC_KEYS`.
use base64::{engine::general_purpose::STANDARD, Engine};
use ring::signature::{UnparsedPublicKey, ED25519};
use serde::Deserialize;
use std::collections::HashMap;

/// Where Spark looks for a newer manifest.
pub const MANIFEST_URL: &str =
    "https://raw.githubusercontent.com/TonhoStudios/spark-tools/main/manifests/ffmpeg.json";
/// Downloads may only come from the releases of the tools repository.
const DOWNLOAD_PREFIX: &str = "https://github.com/TonhoStudios/spark-tools/releases/download/";
/// Raw Ed25519 public keys (base64) allowed to sign manifests. A new key is added here, and
/// released, before the tools repository starts signing with it.
const PUBLIC_KEYS: &[&str] = &["DDxz55VxEIX1Qn3uIMtFCZ/2Mdvp/4OV5csEBzystNY="];
/// The manifest current when this Spark was built (a copy of `manifests/ffmpeg.json`).
pub const BUNDLED: &str = include_str!("manifest.json");
/// A manifest is a few hundred bytes; anything far larger is refused unread.
pub const MAX_MANIFEST_BYTES: usize = 64 * 1024;
/// The largest download a manifest may announce.
const MAX_DOWNLOAD_BYTES: u64 = 256 * 1024 * 1024;

/// The name of this system in the manifest's `assets`.
#[cfg(all(windows, target_arch = "x86_64"))]
pub const TARGET: Option<&str> = Some("windows-x86_64");
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub const TARGET: Option<&str> = Some("linux-x86_64");
#[cfg(not(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64")
)))]
pub const TARGET: Option<&str> = None;

#[derive(Deserialize)]
struct Envelope {
    payload: String,
    signature: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Manifest {
    schema: u32,
    tool: String,
    /// Grows with every manifest; a lower one than Spark has seen is never used.
    pub serial: u64,
    pub version: String,
    pub build: String,
    #[serde(default)]
    assets: HashMap<String, Asset>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Asset {
    /// The gzip of the program, in a release of the tools repository.
    pub url: String,
    /// SHA-256 of the download, checked before it is unpacked.
    pub sha256: String,
    /// Size of the download in bytes.
    pub bytes: u64,
    /// SHA-256 of the program, checked when it is installed and before Spark first runs it.
    pub program_sha256: String,
}

impl Manifest {
    /// The build for this system, when the manifest has one.
    pub fn asset(&self) -> Option<&Asset> {
        TARGET.and_then(|target| self.assets.get(target))
    }

    /// The folder the build is kept in, so an update never mixes two builds.
    pub fn folder_name(&self) -> String {
        format!("ffmpeg-{}-{}", self.version, self.build)
    }
}

/// Checks the signature and the contents of a manifest file.
pub fn verify(text: &str) -> Result<Manifest, String> {
    verify_with(text, PUBLIC_KEYS)
}

fn verify_with(text: &str, keys: &[&str]) -> Result<Manifest, String> {
    if text.len() > MAX_MANIFEST_BYTES {
        return Err(format!("the manifest is too large ({} bytes)", text.len()));
    }
    let envelope: Envelope =
        serde_json::from_str(text).map_err(|e| format!("the manifest is not valid: {e}"))?;
    let signature = STANDARD
        .decode(envelope.signature.trim())
        .map_err(|e| format!("the signature is not valid base64: {e}"))?;
    let signed = keys.iter().any(|key| {
        STANDARD.decode(key).is_ok_and(|key| {
            UnparsedPublicKey::new(&ED25519, key)
                .verify(envelope.payload.as_bytes(), &signature)
                .is_ok()
        })
    });
    if !signed {
        return Err("the signature does not match Spark's key".into());
    }
    let manifest: Manifest = serde_json::from_str(&envelope.payload)
        .map_err(|e| format!("the signed payload is not valid: {e}"))?;
    check(&manifest)?;
    Ok(manifest)
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// Used in a folder name, so only plain characters.
fn is_plain(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 32
        && !value.starts_with('.')
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
}

fn check(manifest: &Manifest) -> Result<(), String> {
    if manifest.schema != 1 {
        return Err(format!("unknown manifest schema {}", manifest.schema));
    }
    if manifest.tool != "ffmpeg" {
        return Err(format!("the manifest is for {}", manifest.tool));
    }
    if !is_plain(&manifest.version) || !is_plain(&manifest.build) {
        return Err("the manifest's version or build is not valid".into());
    }
    for (target, asset) in &manifest.assets {
        let url_ok = asset.url.starts_with(DOWNLOAD_PREFIX)
            && !asset.url.contains("..")
            && !asset.url.contains(['?', '#']);
        if !url_ok {
            return Err(format!("{target}: the download is not from the tools repository"));
        }
        if !is_sha256(&asset.sha256) || !is_sha256(&asset.program_sha256) {
            return Err(format!("{target}: a hash is not valid"));
        }
        if asset.bytes == 0 || asset.bytes > MAX_DOWNLOAD_BYTES {
            return Err(format!("{target}: the size is not valid"));
        }
    }
    Ok(())
}

/// The manifest built into Spark. It is checked by the tests, so failing here means the binary
/// itself was changed.
pub fn bundled() -> Option<Manifest> {
    static BUNDLED_MANIFEST: std::sync::OnceLock<Option<Manifest>> = std::sync::OnceLock::new();
    BUNDLED_MANIFEST
        .get_or_init(|| match verify(BUNDLED) {
            Ok(manifest) => Some(manifest),
            Err(error) => {
                crate::error_log::report(
                    crate::error_log::Level::Critical,
                    "ffmpeg",
                    "The FFmpeg manifest built into Spark is not valid",
                    &error,
                );
                None
            }
        })
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::{
        rand::SystemRandom,
        signature::{Ed25519KeyPair, KeyPair},
    };

    const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn key() -> (Ed25519KeyPair, String) {
        let document = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        let pair = Ed25519KeyPair::from_pkcs8(document.as_ref()).unwrap();
        let public = STANDARD.encode(pair.public_key().as_ref());
        (pair, public)
    }

    fn payload(url: &str, version: &str) -> String {
        serde_json::json!({
            "schema": 1, "tool": "ffmpeg", "serial": 7, "version": version, "build": "1",
            "published": "2026-12-08T00:00:00Z",
            "assets": {
                "windows-x86_64": {"url": url, "sha256": HASH, "bytes": 10, "program_sha256": HASH},
                "linux-x86_64": {"url": url, "sha256": HASH, "bytes": 10, "program_sha256": HASH}
            }
        })
        .to_string()
    }

    fn sign(pair: &Ed25519KeyPair, payload: &str) -> String {
        serde_json::json!({
            "payload": payload,
            "signature": STANDARD.encode(pair.sign(payload.as_bytes()).as_ref()),
        })
        .to_string()
    }

    const URL: &str = "https://github.com/TonhoStudios/spark-tools/releases/download/ffmpeg-9.1-1/ffmpeg-9.1-linux-x86_64.gz";

    #[test]
    fn accepts_a_manifest_signed_by_a_trusted_key() {
        let (pair, public) = key();
        let manifest = verify_with(&sign(&pair, &payload(URL, "9.1")), &[&public]).unwrap();
        assert_eq!(manifest.serial, 7);
        assert_eq!(manifest.folder_name(), "ffmpeg-9.1-1");
        if TARGET.is_some() {
            assert_eq!(manifest.asset().unwrap().url, URL);
        }
    }

    #[test]
    fn refuses_other_keys_and_changed_payloads() {
        let (pair, _) = key();
        let (_, other) = key();
        let text = sign(&pair, &payload(URL, "9.1"));
        assert!(verify_with(&text, &[&other]).is_err());
        assert!(verify(&text).is_err(), "only Spark's own key is trusted");

        let (pair, public) = key();
        let text = sign(&pair, &payload(URL, "9.1")).replace("9.1", "9.2");
        assert_eq!(
            verify_with(&text, &[&public]),
            Err("the signature does not match Spark's key".into())
        );
    }

    #[test]
    fn refuses_signed_manifests_that_point_elsewhere() {
        let (pair, public) = key();
        for (url, version) in [
            ("https://example.com/ffmpeg.gz", "9.1"),
            ("http://github.com/TonhoStudios/spark-tools/releases/download/a/b", "9.1"),
            ("https://github.com/TonhoStudios/spark-tools/releases/download/../../x", "9.1"),
            (URL, "../9.1"),
            (URL, ""),
        ] {
            assert!(
                verify_with(&sign(&pair, &payload(url, version)), &[&public]).is_err(),
                "{url} {version}"
            );
        }
    }

    #[test]
    fn the_bundled_manifest_is_signed_and_has_every_system() {
        let manifest = verify(BUNDLED).expect("the bundled manifest is signed by Spark's key");
        for target in ["windows-x86_64", "linux-x86_64"] {
            let asset = manifest.assets.get(target).expect(target);
            assert!(asset.url.ends_with(".gz"));
        }
    }
}
