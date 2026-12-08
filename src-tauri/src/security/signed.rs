//! Files signed by Spark's publishing repositories (spark-tools, spark-filters): a JSON envelope
//! `{"payload": "<JSON text>", "signature": "<base64 Ed25519 signature of the payload bytes>"}`.
//! The payload is a string so its bytes are exactly the ones signed. Each repository has its own
//! key, so a file signed for one can never be taken for the other.
use base64::{engine::general_purpose::STANDARD, Engine};
use ring::signature::{UnparsedPublicKey, ED25519};
use serde::Deserialize;

#[derive(Deserialize)]
struct Envelope {
    payload: String,
    signature: String,
}

/// Returns the payload of `text` when it is no larger than `max_bytes` and its signature matches
/// one of `keys` (raw Ed25519 public keys in base64).
pub fn open(text: &str, keys: &[&str], max_bytes: usize) -> Result<String, String> {
    if text.len() > max_bytes {
        return Err(format!(
            "the signed file is too large ({} bytes)",
            text.len()
        ));
    }
    let envelope: Envelope =
        serde_json::from_str(text).map_err(|e| format!("the signed file is not valid: {e}"))?;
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
    Ok(envelope.payload)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use ring::{
        rand::SystemRandom,
        signature::{Ed25519KeyPair, KeyPair},
    };

    /// A new key pair and its public key in base64, for tests.
    pub fn key() -> (Ed25519KeyPair, String) {
        let document = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        let pair = Ed25519KeyPair::from_pkcs8(document.as_ref()).unwrap();
        let public = STANDARD.encode(pair.public_key().as_ref());
        (pair, public)
    }

    /// `payload` signed by `pair`, as published.
    pub fn sign(pair: &Ed25519KeyPair, payload: &str) -> String {
        serde_json::json!({
            "payload": payload,
            "signature": STANDARD.encode(pair.sign(payload.as_bytes()).as_ref()),
        })
        .to_string()
    }

    #[test]
    fn opens_only_what_a_trusted_key_signed() {
        let (pair, public) = key();
        let (_, other) = key();
        let text = sign(&pair, r#"{"a":1}"#);
        assert_eq!(open(&text, &[&public], 1024).unwrap(), r#"{"a":1}"#);
        assert_eq!(
            open(&text, &[&other, &public], 1024).unwrap(),
            r#"{"a":1}"#,
            "any trusted key may sign"
        );
        assert!(open(&text, &[&other], 1024).is_err());
        assert!(open(&text.replace("1}", "2}"), &[&public], 1024).is_err());
        assert!(open(&text, &[&public], 10).is_err(), "too large");
        assert!(open("not json", &[&public], 1024).is_err());
    }
}
