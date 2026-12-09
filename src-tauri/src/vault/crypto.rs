//! Cryptography of the password vault.
//!
//! A random 32-byte data key (DEK) encrypts every entry with AES-256-GCM. The DEK is stored once per
//! unlock method, each copy wrapped by its own key: the master password and the recovery key (shown
//! once at creation) go through Argon2id, and Windows Hello supplies a secret that only the operating
//! system can produce after the user proves who they are. The master password and Windows Hello are
//! optional and independent; the recovery key always exists. Nothing here touches the disk or logs;
//! callers get opaque errors that never contain secret material.
//!
//! The header is signed with an Ed25519 key derived from the data key (see [`sign`]), and a replaced
//! key is endorsed by the key before it, so a computer that receives a copy with a newer key through
//! sync can check that whoever made it held the key it has (see [`endorses`]).
//!
//! Master passwords are turned into Unicode NFC before they are stretched, so the same password typed
//! or pasted in another form (a composed or a decomposed "ç") opens the vault on every system.
//!
//! This code has not been independently audited (see `docs/en/security/account-containers-vault-review.md`).
use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use hmac::{Hmac, Mac};
use ring::signature::{Ed25519KeyPair, KeyPair, UnparsedPublicKey, ED25519};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;
use zeroize::{Zeroize, Zeroizing};

pub const HEADER_VERSION: u32 = 1;
const KEY_LEN: usize = 32;
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;
const RECOVERY_BYTES: usize = 20;
pub const MIN_PASSWORD_CHARS: usize = 8;
/// The shortest master password a vault accepts when one is set or changed. A copy of the vault that
/// leaves the computer can be attacked offline, so it rose from 8 to 12; vaults made before still open
/// with their shorter password (unlocking never checks the length), and are told it is weak.
pub const MIN_MASTER_PASSWORD_CHARS: usize = 12;
pub const MAX_PASSWORD_CHARS: usize = 256;

// Debug and test builds are unoptimized, so the work factor is small there. The parameters travel in
// the header, so release builds still read what a smaller build wrote.
#[cfg(not(test))]
const MEMORY_KIB: u32 = 64 * 1024;
#[cfg(test)]
const MEMORY_KIB: u32 = 256;
#[cfg(not(test))]
const ITERATIONS: u32 = 3;
#[cfg(test)]
const ITERATIONS: u32 = 1;
const PARALLELISM: u32 = 1;
// A tampered header must not be able to demand unbounded work or memory.
const MAX_MEMORY_KIB: u32 = 256 * 1024;
const MAX_ITERATIONS: u32 = 10;
const MAX_PARALLELISM: u32 = 4;
// Nor ask for too little: the header is not authenticated, so someone able to write the database could
// otherwise lower the work factor that the next password change wraps the data key with. This is the
// OWASP minimum for Argon2id (19 MiB, 2 passes); every vault Spark has created uses more (64 MiB, 3).
#[cfg(not(test))]
const MIN_MEMORY_KIB: u32 = 19 * 1024;
#[cfg(test)]
const MIN_MEMORY_KIB: u32 = MEMORY_KIB;
#[cfg(not(test))]
const MIN_ITERATIONS: u32 = 2;
#[cfg(test)]
const MIN_ITERATIONS: u32 = ITERATIONS;
const _: () = assert!(MIN_MEMORY_KIB <= MEMORY_KIB && MIN_ITERATIONS <= ITERATIONS);

/// The data key. It is wiped from memory when dropped.
#[derive(Clone)]
pub struct Key(Zeroizing<[u8; KEY_LEN]>);

// Never prints the key, even by accident in a log line or a failed assertion.
impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Key(<redacted>)")
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Kdf {
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Wrapped {
    pub salt: String,
    pub nonce: String,
    pub ciphertext: String,
}

/// Everything needed to open the vault again, none of it secret on its own.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Header {
    pub version: u32,
    pub kdf: Kdf,
    /// The master password copy. None when the vault is opened with Windows Hello instead.
    #[serde(default)]
    pub password: Option<Wrapped>,
    /// The Windows Hello copy. None when Windows Hello is not used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hello: Option<Wrapped>,
    pub recovery: Wrapped,
    /// Which vault this is across key rotations: the [`identity`] of its first key. Absent until the
    /// key is first replaced (the identity is then derived from the recovery copy).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lineage: Option<String>,
    /// How many times the data key was replaced. A copy with a higher generation of the same vault
    /// replaces an older one when backups are merged, and an older one is never taken back.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub generation: u32,
    /// The public half of the signing key derived from this header's data key (base64). Absent in
    /// headers written before signing existed, until the vault is next opened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signing_key: Option<String>,
    /// One per key replacement: the signing key of that generation, signed by the one before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub endorsements: Vec<Endorsement>,
    /// The signature of everything above by `signing_key` (base64).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
}

/// The signing key of generation `generation`, signed by the signing key of the generation before.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Endorsement {
    pub generation: u32,
    pub signing_key: String,
    pub signature: String,
}

fn is_zero(value: &u32) -> bool {
    *value == 0
}

/// What the header signature covers: every field but the signature itself, in a fixed order.
#[derive(Serialize)]
struct SignedPart<'a> {
    version: u32,
    kdf: &'a Kdf,
    password: &'a Option<Wrapped>,
    hello: &'a Option<Wrapped>,
    recovery: &'a Wrapped,
    lineage: &'a Option<String>,
    generation: u32,
    signing_key: &'a Option<String>,
    endorsements: &'a [Endorsement],
}

fn signed_bytes(header: &Header) -> Vec<u8> {
    let part = SignedPart {
        version: header.version,
        kdf: &header.kdf,
        password: &header.password,
        hello: &header.hello,
        recovery: &header.recovery,
        lineage: &header.lineage,
        generation: header.generation,
        signing_key: &header.signing_key,
        endorsements: &header.endorsements,
    };
    let mut bytes = b"spark-vault-header-v1\0".to_vec();
    // Serializing plain structs, strings and numbers cannot fail.
    bytes.extend(serde_json::to_vec(&part).unwrap_or_default());
    bytes
}

fn rotation_bytes(lineage: &str, generation: u32, signing_key: &[u8]) -> Vec<u8> {
    let mut bytes = b"spark-vault-rotation-v1\0".to_vec();
    bytes.extend_from_slice(lineage.as_bytes());
    bytes.push(0);
    bytes.extend_from_slice(&generation.to_be_bytes());
    bytes.extend_from_slice(signing_key);
    bytes
}

/// The signing key pair of a data key. It is derived, never stored: every computer with the same data
/// key gets the same pair.
fn signing_pair(dek: &Key) -> Result<Ed25519KeyPair, CryptoError> {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(dek.0.as_ref())
        .map_err(|_| CryptoError::Unavailable)?;
    mac.update(b"spark-vault-signing-v1");
    let mut seed: [u8; KEY_LEN] = mac.finalize().into_bytes().into();
    let pair = Ed25519KeyPair::from_seed_unchecked(&seed).map_err(|_| CryptoError::Unavailable);
    seed.zeroize();
    pair
}

fn public_key(text: &str) -> Option<Vec<u8>> {
    B64.decode(text).ok().filter(|bytes| bytes.len() == 32)
}

fn verify(public: &[u8], message: &[u8], signature: &str) -> bool {
    let Ok(signature) = B64.decode(signature) else {
        return false;
    };
    UnparsedPublicKey::new(&ED25519, public)
        .verify(message, &signature)
        .is_ok()
}

/// Signs the header with the signing key of `dek` (setting `signing_key` to it).
fn sign(header: &mut Header, dek: &Key) -> Result<(), CryptoError> {
    let pair = signing_pair(dek)?;
    header.signing_key = Some(B64.encode(pair.public_key().as_ref()));
    header.signature = None;
    header.signature = Some(B64.encode(pair.sign(&signed_bytes(header)).as_ref()));
    Ok(())
}

/// Whether the header carries a valid signature by the signing key of `dek`.
fn signed_by(header: &Header, dek: &Key) -> bool {
    let Ok(pair) = signing_pair(dek) else {
        return false;
    };
    let public = pair.public_key().as_ref();
    header
        .signing_key
        .as_deref()
        .and_then(public_key)
        .as_deref()
        == Some(public)
        && header
            .signature
            .as_deref()
            .is_some_and(|signature| verify(public, &signed_bytes(header), signature))
}

/// A signed copy of a header that is not (yet) signed by its own data key, as written before signing
/// existed; `None` when it already is. Called after the vault opens, so the next sync can tell.
pub fn ensure_signed(header: &Header, dek: &Key) -> Result<Option<Header>, CryptoError> {
    if signed_by(header, dek) {
        return Ok(None);
    }
    let mut signed = header.clone();
    sign(&mut signed, dek)?;
    Ok(Some(signed))
}

/// Whether `there`, a copy of the same vault with a newer key, was made by someone who held the key of
/// `here`: every replacement from `here`'s generation to `there`'s is endorsed by the key before it,
/// and `there` is signed by its own key. `here` is the copy on this computer, so its signing key is
/// trusted; a `here` that was never signed (not opened since signing existed) cannot endorse anything.
pub fn endorses(here: &Header, there: &Header) -> bool {
    if identity(here) != identity(there) || there.generation <= here.generation {
        return false;
    }
    let steps = (there.generation - here.generation) as usize;
    if steps > there.endorsements.len() {
        return false;
    }
    let Some(mut key) = here.signing_key.as_deref().and_then(public_key) else {
        return false;
    };
    let lineage = identity(there);
    for generation in here.generation + 1..=there.generation {
        let Some(endorsement) = there
            .endorsements
            .iter()
            .find(|endorsement| endorsement.generation == generation)
        else {
            return false;
        };
        let Some(next) = public_key(&endorsement.signing_key) else {
            return false;
        };
        if !verify(
            &key,
            &rotation_bytes(&lineage, generation, &next),
            &endorsement.signature,
        ) {
            return false;
        }
        key = next;
    }
    there.signing_key.as_deref().and_then(public_key).as_deref() == Some(key.as_slice())
        && there
            .signature
            .as_deref()
            .is_some_and(|signature| verify(&key, &signed_bytes(there), signature))
}

/// The master password in Unicode NFC, the form every new copy is wrapped with.
fn normalized(password: &str) -> Zeroizing<String> {
    Zeroizing::new(password.nfc().collect())
}

/// A password in the form Spark stretches it (Unicode NFC), for the app lock's own password.
pub fn normalized_password(password: &str) -> Zeroizing<String> {
    normalized(password)
}

/// A rotation can happen this many times; a header claiming more is damaged.
const MAX_GENERATION: u32 = 1_000_000;

/// The same vault across key rotations and computers: the lineage, or for a vault whose key was never
/// replaced a hash of its recovery copy (which is created once, with the key).
pub fn identity(header: &Header) -> String {
    if let Some(lineage) = &header.lineage {
        return lineage.clone();
    }
    let mut hasher = Sha256::new();
    hasher.update(b"spark-vault-identity-v1");
    for part in [
        &header.recovery.salt,
        &header.recovery.nonce,
        &header.recovery.ciphertext,
    ] {
        hasher.update(part.as_bytes());
        hasher.update([0]);
    }
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[derive(Debug, PartialEq, Eq)]
pub enum CryptoError {
    /// The password or recovery key does not open the vault (or the header was altered).
    WrongSecret,
    /// The stored data is damaged, altered or from a format this version cannot read.
    Corrupt,
    /// The system could not provide the randomness or memory needed.
    Unavailable,
    InvalidPassword,
    /// The vault has no copy for this unlock method (it was never turned on, or was turned off).
    MethodUnavailable,
    /// Turning the method off would leave only the recovery key to open the vault.
    LastMethod,
}

impl CryptoError {
    pub fn code(&self) -> &'static str {
        match self {
            CryptoError::WrongSecret => "vault.wrong_secret",
            CryptoError::Corrupt => "vault.corrupt",
            CryptoError::Unavailable => "vault.crypto_failed",
            CryptoError::InvalidPassword => "vault.password_invalid",
            CryptoError::MethodUnavailable => "vault.method_unavailable",
            CryptoError::LastMethod => "vault.last_method",
        }
    }
}

pub fn validate_password(password: &str) -> Result<(), CryptoError> {
    let chars = password.chars().count();
    if (MIN_PASSWORD_CHARS..=MAX_PASSWORD_CHARS).contains(&chars) {
        Ok(())
    } else {
        Err(CryptoError::InvalidPassword)
    }
}

/// A new master password: [`validate_password`], and at least [`MIN_MASTER_PASSWORD_CHARS`].
pub fn validate_master_password(password: &str) -> Result<(), CryptoError> {
    validate_password(password)?;
    if password.chars().count() < MIN_MASTER_PASSWORD_CHARS {
        return Err(CryptoError::InvalidPassword);
    }
    Ok(())
}

fn random<const N: usize>() -> Result<[u8; N], CryptoError> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).map_err(|_| CryptoError::Unavailable)?;
    Ok(bytes)
}

/// The work factor new secrets use (smaller in test builds). It travels with what it protects.
pub fn default_kdf() -> Kdf {
    Kdf {
        memory_kib: MEMORY_KIB,
        iterations: ITERATIONS,
        parallelism: PARALLELISM,
    }
}

/// A fresh random salt.
pub fn random_salt() -> Result<[u8; SALT_LEN], CryptoError> {
    random::<SALT_LEN>()
}

/// Stretches a secret with Argon2id under the given (bounded) work factor. Used by the app lock, which
/// keeps only a hash of the result.
pub fn derive_secret(
    secret: &[u8],
    salt: &[u8],
    kdf: &Kdf,
) -> Result<Zeroizing<[u8; KEY_LEN]>, CryptoError> {
    derive(secret, salt, kdf)
}

fn derive(secret: &[u8], salt: &[u8], kdf: &Kdf) -> Result<Zeroizing<[u8; KEY_LEN]>, CryptoError> {
    if kdf.memory_kib < MIN_MEMORY_KIB
        || kdf.memory_kib > MAX_MEMORY_KIB
        || kdf.iterations < MIN_ITERATIONS
        || kdf.iterations > MAX_ITERATIONS
        || kdf.parallelism == 0
        || kdf.parallelism > MAX_PARALLELISM
        || salt.len() < 8
    {
        return Err(CryptoError::Corrupt);
    }
    let params = Params::new(
        kdf.memory_kib,
        kdf.iterations,
        kdf.parallelism,
        Some(KEY_LEN),
    )
    .map_err(|_| CryptoError::Corrupt)?;
    let mut key = Zeroizing::new([0u8; KEY_LEN]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(secret, salt, key.as_mut())
        .map_err(|_| CryptoError::Unavailable)?;
    Ok(key)
}

fn seal(key: &[u8], aad: &[u8], plain: &[u8]) -> Result<([u8; NONCE_LEN], Vec<u8>), CryptoError> {
    let nonce = random::<NONCE_LEN>()?;
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| CryptoError::Unavailable)?;
    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&nonce), Payload { msg: plain, aad })
        .map_err(|_| CryptoError::Unavailable)?;
    Ok((nonce, ciphertext))
}

fn open(key: &[u8], aad: &[u8], nonce: &[u8], ciphertext: &[u8]) -> Result<Vec<u8>, ()> {
    if nonce.len() != NONCE_LEN {
        return Err(());
    }
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| ())?;
    cipher
        .decrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: ciphertext,
                aad,
            },
        )
        .map_err(|_| ())
}

fn wrap_aad(kind: &str) -> Vec<u8> {
    format!("spark-vault-dek-{kind}:{HEADER_VERSION}").into_bytes()
}

fn wrap(kind: &str, secret: &[u8], dek: &Key, kdf: &Kdf) -> Result<Wrapped, CryptoError> {
    let salt = random::<SALT_LEN>()?;
    let kek = derive(secret, &salt, kdf)?;
    let (nonce, ciphertext) = seal(kek.as_ref(), &wrap_aad(kind), dek.0.as_ref())?;
    Ok(Wrapped {
        salt: B64.encode(salt),
        nonce: B64.encode(nonce),
        ciphertext: B64.encode(ciphertext),
    })
}

fn unwrap(kind: &str, secret: &[u8], wrapped: &Wrapped, kdf: &Kdf) -> Result<Key, CryptoError> {
    let decode = |text: &str| B64.decode(text).map_err(|_| CryptoError::Corrupt);
    let (salt, nonce, ciphertext) = (
        decode(&wrapped.salt)?,
        decode(&wrapped.nonce)?,
        decode(&wrapped.ciphertext)?,
    );
    let kek = derive(secret, &salt, kdf)?;
    let plain = Zeroizing::new(
        open(kek.as_ref(), &wrap_aad(kind), &nonce, &ciphertext)
            .map_err(|_| CryptoError::WrongSecret)?,
    );
    let mut bytes: [u8; KEY_LEN] = plain
        .as_slice()
        .try_into()
        .map_err(|_| CryptoError::Corrupt)?;
    let key = Key(Zeroizing::new(bytes));
    bytes.zeroize();
    Ok(key)
}

/// The wrapping key of the Windows Hello copy. The secret is a signature only the operating system can
/// produce (after Windows Hello), already high entropy, so a hash with a label is enough: no slow KDF.
fn hello_kek(secret: &[u8]) -> Result<Zeroizing<[u8; KEY_LEN]>, CryptoError> {
    if secret.len() < 16 {
        return Err(CryptoError::Unavailable);
    }
    let mut hasher = Sha256::new();
    hasher.update(b"spark-vault-hello-kek-v1");
    hasher.update(secret);
    Ok(Zeroizing::new(hasher.finalize().into()))
}

fn wrap_hello(secret: &[u8], dek: &Key) -> Result<Wrapped, CryptoError> {
    let kek = hello_kek(secret)?;
    let (nonce, ciphertext) = seal(kek.as_ref(), &wrap_aad("hello"), dek.0.as_ref())?;
    Ok(Wrapped {
        salt: String::new(),
        nonce: B64.encode(nonce),
        ciphertext: B64.encode(ciphertext),
    })
}

fn unwrap_hello(secret: &[u8], wrapped: &Wrapped) -> Result<Key, CryptoError> {
    let decode = |text: &str| B64.decode(text).map_err(|_| CryptoError::Corrupt);
    let (nonce, ciphertext) = (decode(&wrapped.nonce)?, decode(&wrapped.ciphertext)?);
    let kek = hello_kek(secret)?;
    let plain = Zeroizing::new(
        open(kek.as_ref(), &wrap_aad("hello"), &nonce, &ciphertext)
            .map_err(|_| CryptoError::WrongSecret)?,
    );
    let mut bytes: [u8; KEY_LEN] = plain
        .as_slice()
        .try_into()
        .map_err(|_| CryptoError::Corrupt)?;
    let key = Key(Zeroizing::new(bytes));
    bytes.zeroize();
    Ok(key)
}

// RFC 4648 base32 without padding, in groups of four, so the recovery key is easy to copy by hand.
const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

fn encode_recovery(bytes: &[u8; RECOVERY_BYTES]) -> String {
    let mut out = String::new();
    let (mut buffer, mut bits) = (0u32, 0u32);
    for byte in bytes {
        buffer = (buffer << 8) | u32::from(*byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ALPHABET[((buffer >> bits) & 31) as usize] as char);
        }
        buffer &= (1 << bits) - 1;
    }
    out.as_bytes()
        .chunks(4)
        .map(|chunk| std::str::from_utf8(chunk).unwrap_or_default())
        .collect::<Vec<_>>()
        .join("-")
}

fn decode_recovery(text: &str) -> Option<Zeroizing<Vec<u8>>> {
    let cleaned = Zeroizing::new(
        text.chars()
            .filter(|c| !c.is_whitespace() && *c != '-')
            .map(|c| c.to_ascii_uppercase())
            .collect::<String>(),
    );
    if cleaned.len() != RECOVERY_BYTES * 8 / 5 {
        return None;
    }
    let mut out = Zeroizing::new(Vec::with_capacity(RECOVERY_BYTES));
    let (mut buffer, mut bits) = (0u32, 0u32);
    for c in cleaned.bytes() {
        let value = ALPHABET.iter().position(|a| *a == c)? as u32;
        buffer = (buffer << 5) | value;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((buffer >> bits) & 255) as u8);
        }
        buffer &= (1 << bits) - 1;
    }
    (out.len() == RECOVERY_BYTES).then_some(out)
}

/// True when the text has the shape of a recovery key this vault could have issued. It says nothing
/// about whether the key opens a vault; it only keeps other text from being written as one.
pub fn is_recovery_key_shape(text: &str) -> bool {
    decode_recovery(text).is_some()
}

/// Creates a vault: returns its header, the open data key and the recovery key (shown to the user once).
/// At least one of the master password and the Windows Hello secret is required.
pub fn create(
    master_password: Option<&str>,
    hello_secret: Option<&[u8]>,
) -> Result<(Header, Key, String), CryptoError> {
    if master_password.is_none() && hello_secret.is_none() {
        return Err(CryptoError::LastMethod);
    }
    if let Some(password) = master_password {
        validate_master_password(password)?;
    }
    let dek = Key(Zeroizing::new(random::<KEY_LEN>()?));
    let recovery = Zeroizing::new(random::<RECOVERY_BYTES>()?);
    let kdf = Kdf {
        memory_kib: MEMORY_KIB,
        iterations: ITERATIONS,
        parallelism: PARALLELISM,
    };
    let mut header = Header {
        version: HEADER_VERSION,
        password: master_password
            .map(|password| wrap("password", normalized(password).as_bytes(), &dek, &kdf))
            .transpose()?,
        hello: hello_secret
            .map(|secret| wrap_hello(secret, &dek))
            .transpose()?,
        recovery: wrap("recovery", recovery.as_ref(), &dek, &kdf)?,
        kdf,
        lineage: None,
        generation: 0,
        signing_key: None,
        endorsements: Vec::new(),
        signature: None,
    };
    sign(&mut header, &dek)?;
    Ok((header, dek, encode_recovery(&recovery)))
}

/// Replaces the data key: a new key, a new recovery key and new copies for the ways in the vault has
/// (the master password becomes `new_password`; Windows Hello is wrapped again with `hello_secret`).
/// Whoever kept an old copy of the vault and knows the old password or recovery key cannot open
/// anything written after this. The old key (`old_dek`) endorses the new one, so other computers of
/// the person can tell the new copy is theirs. Returns the new header, the new key and the new
/// recovery key; the caller must encrypt every entry again with the key before saving the header.
pub fn rotate(
    header: &Header,
    old_dek: &Key,
    new_password: Option<&str>,
    hello_secret: Option<&[u8]>,
) -> Result<(Header, Key, String), CryptoError> {
    check(header)?;
    if header.password.is_some() != new_password.is_some()
        || header.hello.is_some() != hello_secret.is_some()
    {
        return Err(CryptoError::MethodUnavailable);
    }
    if let Some(password) = new_password {
        validate_master_password(password)?;
    }
    let generation = header
        .generation
        .checked_add(1)
        .filter(|next| *next <= MAX_GENERATION)
        .ok_or(CryptoError::Corrupt)?;
    let lineage = identity(header);
    let (mut rotated, dek, recovery) = create(new_password, hello_secret)?;
    let new_public = signing_pair(&dek)?.public_key().as_ref().to_vec();
    let endorsement = Endorsement {
        generation,
        signing_key: B64.encode(&new_public),
        signature: B64.encode(
            signing_pair(old_dek)?
                .sign(&rotation_bytes(&lineage, generation, &new_public))
                .as_ref(),
        ),
    };
    rotated.endorsements = header.endorsements.clone();
    rotated.endorsements.push(endorsement);
    rotated.lineage = Some(lineage);
    rotated.generation = generation;
    sign(&mut rotated, &dek)?;
    Ok((rotated, dek, recovery))
}

pub fn validate_header(header: &Header) -> Result<(), CryptoError> {
    if header.version != HEADER_VERSION
        || (header.password.is_none() && header.hello.is_none())
        || header.kdf.memory_kib < MIN_MEMORY_KIB
        || header.kdf.memory_kib > MAX_MEMORY_KIB
        || header.kdf.iterations < MIN_ITERATIONS
        || header.kdf.iterations > MAX_ITERATIONS
        || header.kdf.parallelism == 0
        || header.kdf.parallelism > MAX_PARALLELISM
        || header.generation > MAX_GENERATION
        || header.lineage.as_ref().is_some_and(|lineage| {
            lineage.len() != 64 || !lineage.bytes().all(|b| b.is_ascii_hexdigit())
        })
        || (header.generation == 0) != header.lineage.is_none()
    {
        return Err(CryptoError::Corrupt);
    }
    Ok(())
}

fn check(header: &Header) -> Result<(), CryptoError> {
    validate_header(header)
}

pub fn unlock_with_password(header: &Header, password: &str) -> Result<Key, CryptoError> {
    check(header)?;
    let wrapped = header
        .password
        .as_ref()
        .ok_or(CryptoError::MethodUnavailable)?;
    let form = normalized(password);
    match unwrap("password", form.as_bytes(), wrapped, &header.kdf) {
        // A copy wrapped before passwords were normalized holds the password exactly as typed then.
        Err(CryptoError::WrongSecret) if form.as_str() != password => {
            unwrap("password", password.as_bytes(), wrapped, &header.kdf)
        }
        result => result,
    }
}

pub fn unlock_with_hello(header: &Header, secret: &[u8]) -> Result<Key, CryptoError> {
    check(header)?;
    let wrapped = header
        .hello
        .as_ref()
        .ok_or(CryptoError::MethodUnavailable)?;
    unwrap_hello(secret, wrapped)
}

pub fn unlock_with_recovery(header: &Header, recovery_key: &str) -> Result<Key, CryptoError> {
    check(header)?;
    let bytes = decode_recovery(recovery_key).ok_or(CryptoError::WrongSecret)?;
    unwrap("recovery", bytes.as_ref(), &header.recovery, &header.kdf)
}

/// A new header whose password copy opens with `new_password` (adding the copy if there was none).
/// The data key, the other copies and therefore every stored entry stay the same.
pub fn change_password(
    header: &Header,
    dek: &Key,
    new_password: &str,
) -> Result<Header, CryptoError> {
    check(header)?;
    validate_master_password(new_password)?;
    let mut updated = header.clone();
    updated.password = Some(wrap(
        "password",
        normalized(new_password).as_bytes(),
        dek,
        &header.kdf,
    )?);
    sign(&mut updated, dek)?;
    Ok(updated)
}

/// A new header without the password copy. Refused unless Windows Hello still opens the vault.
pub fn remove_password(header: &Header, dek: &Key) -> Result<Header, CryptoError> {
    if header.hello.is_none() {
        return Err(CryptoError::LastMethod);
    }
    let mut updated = header.clone();
    updated.password = None;
    sign(&mut updated, dek)?;
    Ok(updated)
}

/// A new header with a Windows Hello copy of the data key (replacing any earlier one).
pub fn set_hello(header: &Header, dek: &Key, secret: &[u8]) -> Result<Header, CryptoError> {
    let mut updated = header.clone();
    updated.hello = Some(wrap_hello(secret, dek)?);
    sign(&mut updated, dek)?;
    Ok(updated)
}

/// A new header without the Windows Hello copy. Refused unless the master password still opens the vault.
pub fn remove_hello(header: &Header, dek: &Key) -> Result<Header, CryptoError> {
    if header.password.is_none() {
        return Err(CryptoError::LastMethod);
    }
    let mut updated = header.clone();
    updated.hello = None;
    sign(&mut updated, dek)?;
    Ok(updated)
}

fn entry_aad(id: &str) -> Vec<u8> {
    format!("spark-vault-entry:{HEADER_VERSION}:{id}").into_bytes()
}

/// Encrypts one entry. The id is bound to the ciphertext so a blob cannot be moved to another entry.
pub fn seal_entry(dek: &Key, id: &str, plain: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let (nonce, ciphertext) = seal(dek.0.as_ref(), &entry_aad(id), plain)?;
    let mut blob = nonce.to_vec();
    blob.extend_from_slice(&ciphertext);
    Ok(blob)
}

pub fn open_entry(dek: &Key, id: &str, blob: &[u8]) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
    if blob.len() <= NONCE_LEN {
        return Err(CryptoError::Corrupt);
    }
    let (nonce, ciphertext) = blob.split_at(NONCE_LEN);
    open(dek.0.as_ref(), &entry_aad(id), nonce, ciphertext)
        .map(Zeroizing::new)
        .map_err(|_| CryptoError::Corrupt)
}

#[cfg(test)]
mod tests {
    use super::*;
    const PASSWORD: &str = "correct horse battery";

    #[test]
    fn a_new_vault_opens_with_the_password_and_with_the_recovery_key() {
        let (header, dek, recovery) = create(Some(PASSWORD), None).unwrap();
        assert_eq!(
            unlock_with_password(&header, PASSWORD).unwrap().0.as_ref(),
            dek.0.as_ref()
        );
        assert_eq!(
            unlock_with_recovery(&header, &recovery).unwrap().0.as_ref(),
            dek.0.as_ref()
        );
        // Spaces, case and dashes do not matter when the user types the recovery key back.
        let typed = recovery.replace('-', " ").to_lowercase();
        assert!(unlock_with_recovery(&header, &typed).is_ok());
    }

    #[test]
    fn wrong_secrets_never_open_the_vault() {
        let (header, _, recovery) = create(Some(PASSWORD), None).unwrap();
        assert_eq!(
            unlock_with_password(&header, "not the password").unwrap_err(),
            CryptoError::WrongSecret
        );
        assert_eq!(
            unlock_with_recovery(&header, "AAAA-AAAA-AAAA-AAAA-AAAA-AAAA-AAAA-AAAA").unwrap_err(),
            CryptoError::WrongSecret
        );
        assert_eq!(
            unlock_with_recovery(&header, "short").unwrap_err(),
            CryptoError::WrongSecret
        );
        // The password is not accepted as the recovery key, nor the other way around.
        assert!(unlock_with_recovery(&header, PASSWORD).is_err());
        assert!(unlock_with_password(&header, &recovery).is_err());
    }

    #[test]
    fn only_text_shaped_like_a_recovery_key_passes_the_shape_check() {
        let (_, _, recovery) = create(Some(PASSWORD), None).unwrap();
        assert!(is_recovery_key_shape(&recovery));
        for bad in [
            "",
            "short",
            PASSWORD,
            "AAAA-AAAA-AAAA-AAAA-AAAA-AAAA-AAAA-AAA1",
            &format!("{recovery}\nextra"),
        ] {
            assert!(!is_recovery_key_shape(bad), "{bad:?}");
        }
    }

    #[test]
    fn the_recovery_key_has_the_expected_shape_and_is_random() {
        let (_, _, one) = create(Some(PASSWORD), None).unwrap();
        let (_, _, two) = create(Some(PASSWORD), None).unwrap();
        assert_eq!(one.len(), 32 + 7);
        assert!(one.split('-').all(|group| group.len() == 4));
        assert_ne!(one, two);
    }

    #[test]
    fn password_length_is_bounded() {
        assert_eq!(
            create(Some("short"), None).err(),
            Some(CryptoError::InvalidPassword)
        );
        assert_eq!(
            create(Some(&"a".repeat(MAX_PASSWORD_CHARS + 1)), None).err(),
            Some(CryptoError::InvalidPassword)
        );
        assert!(create(Some(&"a".repeat(MAX_PASSWORD_CHARS)), None).is_ok());
    }

    #[test]
    fn entries_round_trip_and_use_a_new_nonce_each_time() {
        let (_, dek, _) = create(Some(PASSWORD), None).unwrap();
        let a = seal_entry(&dek, "id1", b"secret").unwrap();
        let b = seal_entry(&dek, "id1", b"secret").unwrap();
        assert_ne!(a, b);
        assert_ne!(&a[..NONCE_LEN], &b[..NONCE_LEN]);
        assert!(!a.windows(6).any(|w| w == b"secret"));
        assert_eq!(open_entry(&dek, "id1", &a).unwrap().as_slice(), b"secret");
    }

    #[test]
    fn tampering_or_moving_an_entry_is_detected() {
        let (_, dek, _) = create(Some(PASSWORD), None).unwrap();
        let blob = seal_entry(&dek, "id1", b"secret").unwrap();
        assert_eq!(
            open_entry(&dek, "id2", &blob).unwrap_err(),
            CryptoError::Corrupt
        );
        let mut altered = blob.clone();
        *altered.last_mut().unwrap() ^= 1;
        assert_eq!(
            open_entry(&dek, "id1", &altered).unwrap_err(),
            CryptoError::Corrupt
        );
        assert_eq!(
            open_entry(&dek, "id1", &blob[..5]).unwrap_err(),
            CryptoError::Corrupt
        );
        let (_, other, _) = create(Some(PASSWORD), None).unwrap();
        assert!(open_entry(&other, "id1", &blob).is_err());
    }

    #[test]
    fn changing_the_password_keeps_the_key_the_recovery_and_the_entries() {
        let (header, dek, recovery) = create(Some(PASSWORD), None).unwrap();
        let blob = seal_entry(&dek, "id1", b"secret").unwrap();
        let changed = change_password(&header, &dek, "a brand new password").unwrap();
        assert!(unlock_with_password(&changed, PASSWORD).is_err());
        let reopened = unlock_with_password(&changed, "a brand new password").unwrap();
        assert_eq!(
            open_entry(&reopened, "id1", &blob).unwrap().as_slice(),
            b"secret"
        );
        assert!(unlock_with_recovery(&changed, &recovery).is_ok());
        assert_eq!(
            change_password(&header, &dek, "short").unwrap_err(),
            CryptoError::InvalidPassword
        );
    }

    #[test]
    fn a_header_cannot_demand_unbounded_work() {
        let (mut header, _, _) = create(Some(PASSWORD), None).unwrap();
        header.kdf.memory_kib = MAX_MEMORY_KIB + 1;
        assert_eq!(
            unlock_with_password(&header, PASSWORD).unwrap_err(),
            CryptoError::Corrupt
        );
        header.kdf.memory_kib = MEMORY_KIB;
        header.kdf.iterations = MAX_ITERATIONS + 1;
        assert_eq!(
            unlock_with_password(&header, PASSWORD).unwrap_err(),
            CryptoError::Corrupt
        );
        header.kdf.iterations = ITERATIONS;
        header.version = 99;
        assert_eq!(
            unlock_with_password(&header, PASSWORD).unwrap_err(),
            CryptoError::Corrupt
        );
    }

    #[test]
    fn a_header_with_a_lowered_work_factor_is_refused_and_never_used_to_wrap() {
        let (header, dek, _) = create(Some(PASSWORD), None).unwrap();
        for (memory_kib, iterations) in [(MIN_MEMORY_KIB - 1, ITERATIONS), (MEMORY_KIB, 0)] {
            let mut lowered = header.clone();
            lowered.kdf.memory_kib = memory_kib;
            lowered.kdf.iterations = iterations;
            assert_eq!(
                unlock_with_password(&lowered, PASSWORD).unwrap_err(),
                CryptoError::Corrupt
            );
            assert_eq!(
                change_password(&lowered, &dek, "another long password").unwrap_err(),
                CryptoError::Corrupt
            );
        }
    }

    #[test]
    fn the_two_wrapped_copies_are_bound_to_their_kind() {
        let (mut header, _, _) = create(Some(PASSWORD), None).unwrap();
        // Swapping the two wrapped copies must not let the password open the recovery slot.
        let password = header.password.take().unwrap();
        header.password = Some(std::mem::replace(&mut header.recovery, password));
        assert!(unlock_with_password(&header, PASSWORD).is_err());
    }

    const HELLO: &[u8] =
        b"a signature produced by windows hello after the user proved who they are";

    #[test]
    fn the_vault_can_open_with_windows_hello_alone_or_next_to_the_password() {
        let (only_hello, dek, recovery) = create(None, Some(HELLO)).unwrap();
        assert!(only_hello.password.is_none());
        assert_eq!(
            unlock_with_hello(&only_hello, HELLO).unwrap().0.as_ref(),
            dek.0.as_ref()
        );
        assert_eq!(
            unlock_with_password(&only_hello, PASSWORD).unwrap_err(),
            CryptoError::MethodUnavailable
        );
        assert!(unlock_with_recovery(&only_hello, &recovery).is_ok());
        let (both, dek, _) = create(Some(PASSWORD), Some(HELLO)).unwrap();
        assert_eq!(
            unlock_with_hello(&both, HELLO).unwrap().0.as_ref(),
            dek.0.as_ref()
        );
        assert_eq!(
            unlock_with_password(&both, PASSWORD).unwrap().0.as_ref(),
            dek.0.as_ref()
        );
        let (only_password, _, _) = create(Some(PASSWORD), None).unwrap();
        assert_eq!(
            unlock_with_hello(&only_password, HELLO).unwrap_err(),
            CryptoError::MethodUnavailable
        );
        assert_eq!(create(None, None).err(), Some(CryptoError::LastMethod));
    }

    #[test]
    fn a_wrong_hello_secret_or_a_swapped_copy_never_opens_the_vault() {
        let (mut header, _, _) = create(Some(PASSWORD), Some(HELLO)).unwrap();
        assert_eq!(
            unlock_with_hello(&header, b"another signature that is long enough").unwrap_err(),
            CryptoError::WrongSecret
        );
        assert_eq!(
            unlock_with_hello(&header, b"short").unwrap_err(),
            CryptoError::Unavailable
        );
        // The hello copy is bound to its kind: it cannot stand in for the recovery copy.
        header.recovery = header.hello.clone().unwrap();
        assert!(unlock_with_recovery(&header, "AAAA-AAAA-AAAA-AAAA-AAAA-AAAA-AAAA-AAAA").is_err());
    }

    #[test]
    fn each_method_can_be_added_and_removed_but_one_always_remains() {
        let (header, dek, _) = create(Some(PASSWORD), None).unwrap();
        assert_eq!(
            remove_password(&header, &dek).unwrap_err(),
            CryptoError::LastMethod
        );
        let with_hello = set_hello(&header, &dek, HELLO).unwrap();
        assert!(unlock_with_hello(&with_hello, HELLO).is_ok());
        assert!(unlock_with_password(&with_hello, PASSWORD).is_ok());
        let without_password = remove_password(&with_hello, &dek).unwrap();
        assert!(unlock_with_password(&without_password, PASSWORD).is_err());
        assert!(unlock_with_hello(&without_password, HELLO).is_ok());
        assert_eq!(
            remove_hello(&without_password, &dek).unwrap_err(),
            CryptoError::LastMethod
        );
        // A password can be added back to a vault that only had Windows Hello.
        let again = change_password(&without_password, &dek, "a brand new password").unwrap();
        assert!(unlock_with_password(&again, "a brand new password").is_ok());
        let without_hello = remove_hello(&again, &dek).unwrap();
        // Every change keeps the header signed by its own key.
        for changed in [&with_hello, &without_password, &again, &without_hello] {
            assert!(signed_by(changed, &dek));
        }
        assert_eq!(
            unlock_with_hello(&without_hello, HELLO).unwrap_err(),
            CryptoError::MethodUnavailable
        );
    }

    #[test]
    fn a_header_written_before_windows_hello_still_reads() {
        let (header, _, _) = create(Some(PASSWORD), None).unwrap();
        let text = serde_json::to_string(&header).unwrap();
        assert!(!text.contains("hello"), "an unused method leaves no trace");
        let read: Header = serde_json::from_str(&text).unwrap();
        assert_eq!(read, header);
        assert!(unlock_with_password(&read, PASSWORD).is_ok());
    }

    #[test]
    fn a_password_opens_the_vault_in_any_unicode_form() {
        let composed = "senha forte com \u{e7}\u{e3}o";
        let decomposed = "senha forte com c\u{327}a\u{303}o";
        assert_ne!(composed, decomposed);
        let (header, _, _) = create(Some(decomposed), None).unwrap();
        assert!(unlock_with_password(&header, composed).is_ok());
        assert!(unlock_with_password(&header, decomposed).is_ok());
        // A copy wrapped before normalization (the bytes exactly as typed) still opens.
        let (mut old, dek, _) = create(Some(PASSWORD), None).unwrap();
        old.password = Some(wrap("password", decomposed.as_bytes(), &dek, &old.kdf).unwrap());
        assert!(unlock_with_password(&old, decomposed).is_ok());
        assert_eq!(
            unlock_with_password(&old, "not the password").unwrap_err(),
            CryptoError::WrongSecret
        );
    }

    fn unsigned(header: &Header) -> Header {
        let mut old = header.clone();
        old.signing_key = None;
        old.signature = None;
        old.endorsements.clear();
        old
    }

    #[test]
    fn a_newer_key_is_accepted_only_when_the_key_here_endorsed_it() {
        let (old, old_dek, _) = create(Some(PASSWORD), None).unwrap();
        assert!(signed_by(&old, &old_dek));
        let (new, new_dek, _) = rotate(&old, &old_dek, Some("a brand new password"), None).unwrap();
        assert!(endorses(&old, &new));
        // Two replacements in a row, seen from a computer that missed the first.
        let (newer, _, _) = rotate(&new, &new_dek, Some("another long password"), None).unwrap();
        assert!(endorses(&old, &newer));
        assert!(endorses(&new, &newer));
        assert!(!endorses(&newer, &new), "never backwards");
        // A copy forged without the key here: same lineage, higher generation, its own key.
        let (mut forged, forged_dek, _) = create(Some("attacker password!"), None).unwrap();
        forged.lineage = Some(identity(&old));
        forged.generation = 1;
        sign(&mut forged, &forged_dek).unwrap();
        assert!(!endorses(&old, &forged));
        // A real rotation whose copies were swapped after signing.
        let mut swapped = new.clone();
        swapped.password = forged.password.clone();
        assert!(!endorses(&old, &swapped));
        // A copy here that was never signed cannot endorse anything until it is.
        let legacy = unsigned(&old);
        assert!(!endorses(&legacy, &new));
        let upgraded = ensure_signed(&legacy, &old_dek).unwrap().unwrap();
        assert!(endorses(&upgraded, &new));
        assert!(ensure_signed(&upgraded, &old_dek).unwrap().is_none());
    }
}
