// Zanbaq
// Copyright (C) 2026 Khalid Alkhaldi
// Email: k.t.alkhaldi@gmail.com
// Source: https://github.com/khalidt/Zanbaq
//
// This file is part of Zanbaq.
//
// Licensed under the PolyForm Noncommercial License 1.0.0.
// See the LICENSE file in the project root for full license terms.
//
// Commercial use is prohibited.

//! Optional encryption of a Dataprint's data.
//!
//! The packed data (header and compressed item) is encrypted before it is
//! laid out in the picture's pixels, so every Dataprint look and Deep
//! Dataprint can carry it.
//!
//! * A random 256-bit file key encrypts the data in 64 KiB chunks with one of
//!   seven AEAD ciphers: XChaCha20-Poly1305 (default), AES-256-GCM,
//!   ChaCha20-Poly1305, AES-256-GCM-SIV, AES-256-OCB3, Deoxys-II-256 or
//!   Ascon-AEAD128. Each chunk has its own
//!   nonce (counter and a last-chunk flag), and every chunk is bound to the
//!   whole header, so any change, reordering or cut is detected.
//! * The file key is wrapped once per way to unlock it:
//!   - a password, stretched with Argon2id (64 MiB, 3 passes);
//!   - a key: hybrid post-quantum key agreement, X25519 together with
//!     ML-KEM-768 (NIST FIPS 203), combined with HKDF-SHA-256, so the key
//!     stays safe unless both are broken.
//!
//! Layout: `ZNBE` · version · cipher · stanza count · 0 · plain length (u64)
//! · nonce prefix (16) · stanzas (kind, length, body) · chunks (ciphertext +
//! 16-byte tag).

use crate::keys::{PublicKey, SecretKey};
use aes_gcm::Aes256Gcm;
use aes_gcm_siv::Aes256GcmSiv;
use ascon_aead::AsconAead128;
use chacha20poly1305::aead::{Aead, AeadCore, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, XChaCha20Poly1305};
use deoxys::DeoxysII256;
use ocb3::Ocb3;
use hkdf::Hkdf;
use sha2::{Digest, Sha256};
use std::io::Read;
use zeroize::{Zeroize, Zeroizing};

pub const MAGIC: &[u8; 4] = b"ZNBE";
const VERSION: u8 = 1;
const CHUNK: usize = 64 * 1024;
const TAG: usize = 16;
const FIXED: usize = 4 + 4 + 8 + 16;

/// Argon2id cost for passwords: 64 MiB of memory, 3 passes, 1 lane.
const ARGON_M: u32 = 64 * 1024;
const ARGON_T: u32 = 3;
const ARGON_P: u8 = 1;

const KIND_PASSWORD: u8 = 1;
const KIND_KEY: u8 = 2;

/// Shown when a picture needs a password and none was given.
pub const NEEDS_PASSWORD: &str = "This Dataprint is encrypted. Enter its password to unlock it.";
/// Shown when no key here can open it and it has no password.
pub const NEEDS_KEY: &str = "This Dataprint is encrypted for a key that isn't on this computer. Import that key under Keys to unlock it.";
pub const WRONG_PASSWORD: &str = "That password doesn't unlock this Dataprint.";
const DAMAGED: &str = "The encrypted data was changed or damaged, so it can't be trusted.";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Cipher {
    #[default]
    XChaCha20Poly1305,
    Aes256Gcm,
    ChaCha20Poly1305,
    Aes256GcmSiv,
    Aes256Ocb3,
    DeoxysII256,
    AsconAead128,
}

impl Cipher {
    pub const ALL: [Cipher; 7] = [
        Cipher::XChaCha20Poly1305,
        Cipher::Aes256Gcm,
        Cipher::ChaCha20Poly1305,
        Cipher::Aes256GcmSiv,
        Cipher::Aes256Ocb3,
        Cipher::DeoxysII256,
        Cipher::AsconAead128,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Cipher::XChaCha20Poly1305 => "XChaCha20-Poly1305",
            Cipher::Aes256Gcm => "AES-256-GCM",
            Cipher::ChaCha20Poly1305 => "ChaCha20-Poly1305",
            Cipher::Aes256GcmSiv => "AES-256-GCM-SIV",
            Cipher::Aes256Ocb3 => "AES-256-OCB3",
            Cipher::DeoxysII256 => "Deoxys-II-256",
            Cipher::AsconAead128 => "Ascon-AEAD128",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Cipher::XChaCha20Poly1305 => "xchacha20-poly1305",
            Cipher::Aes256Gcm => "aes-256-gcm",
            Cipher::ChaCha20Poly1305 => "chacha20-poly1305",
            Cipher::Aes256GcmSiv => "aes-256-gcm-siv",
            Cipher::Aes256Ocb3 => "aes-256-ocb3",
            Cipher::DeoxysII256 => "deoxys-ii-256",
            Cipher::AsconAead128 => "ascon-aead128",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Cipher::XChaCha20Poly1305 => "Modern and fast on every computer, with long random nonces. Recommended.",
            Cipher::Aes256Gcm => "The widely used standard, very fast on computers with AES instructions.",
            Cipher::ChaCha20Poly1305 => "The IETF standard (RFC 8439) used by TLS 1.3 and WireGuard; fast on any computer.",
            Cipher::Aes256GcmSiv => "AES that stays safe even if a nonce were ever repeated (RFC 8452).",
            Cipher::Aes256Ocb3 => "A very fast single-pass AES mode (RFC 7253).",
            Cipher::DeoxysII256 => "Deoxys-II, first choice of the CAESAR competition for defence in depth; misuse-resistant.",
            Cipher::AsconAead128 => "NIST's lightweight standard (SP 800-232), built for small devices; a 128-bit key.",
        }
    }

    pub fn from_name(s: &str) -> Option<Cipher> {
        match s.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "xchacha20-poly1305" | "xchacha20" | "xchacha" => Some(Cipher::XChaCha20Poly1305),
            "aes-256-gcm" | "aes256gcm" | "aes-gcm" | "aes" => Some(Cipher::Aes256Gcm),
            "chacha20-poly1305" | "chacha20" | "chacha" => Some(Cipher::ChaCha20Poly1305),
            "aes-256-gcm-siv" | "aes-gcm-siv" | "gcm-siv" | "siv" => Some(Cipher::Aes256GcmSiv),
            "aes-256-ocb3" | "aes-ocb3" | "ocb3" | "ocb" => Some(Cipher::Aes256Ocb3),
            "deoxys-ii-256" | "deoxys-ii" | "deoxys" => Some(Cipher::DeoxysII256),
            "ascon-aead128" | "ascon-128" | "ascon" => Some(Cipher::AsconAead128),
            _ => None,
        }
    }

    /// The names the command line accepts, for help and errors.
    pub fn names() -> String {
        Cipher::ALL.iter().map(|c| c.id()).collect::<Vec<_>>().join(", ")
    }

    fn code(self) -> u8 {
        match self {
            Cipher::XChaCha20Poly1305 => 1,
            Cipher::Aes256Gcm => 2,
            Cipher::ChaCha20Poly1305 => 3,
            Cipher::Aes256GcmSiv => 4,
            Cipher::Aes256Ocb3 => 5,
            Cipher::DeoxysII256 => 6,
            Cipher::AsconAead128 => 7,
        }
    }

    fn from_code(c: u8) -> Option<Cipher> {
        Cipher::ALL.into_iter().find(|x| x.code() == c)
    }
}

/// How to encrypt: the cipher, and the ways it can be unlocked (at least one).
#[derive(Clone, Default)]
pub struct Spec {
    pub cipher: Cipher,
    pub password: Option<Zeroizing<String>>,
    pub recipients: Vec<PublicKey>,
}

impl Spec {
    pub fn is_ready(&self) -> bool {
        self.password.as_ref().map(|p| !p.is_empty()).unwrap_or(false) || !self.recipients.is_empty()
    }

    /// Bytes the envelope adds to `plain` bytes of data.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn overhead(&self, plain: u64) -> u64 {
        let chunks = plain.div_ceil(CHUNK as u64).max(1);
        self.header_len() as u64 + chunks * TAG as u64
    }

    fn header_len(&self) -> usize {
        FIXED + self.password.iter().count() * (3 + PASSWORD_BODY) + self.recipients.len() * (3 + KEY_BODY)
    }
}

/// What can be tried to unlock a picture.
#[derive(Default)]
pub struct Unlock<'a> {
    pub password: Option<&'a str>,
    pub keys: &'a [SecretKey],
}

const PASSWORD_BODY: usize = 4 + 4 + 1 + 16 + 24 + 48;
const KEM_CT: usize = 1088;
const KEY_BODY: usize = 8 + 32 + KEM_CT + 24 + 48;

enum Stanza {
    Password { m: u32, t: u32, p: u8, salt: [u8; 16], nonce: [u8; 24], wrap: [u8; 48] },
    Key { id: [u8; 8], eph: [u8; 32], ct: Vec<u8>, nonce: [u8; 24], wrap: [u8; 48] },
}

/// The envelope's header, as read from (or written into) a picture.
pub struct Header {
    raw: Vec<u8>,
    pub cipher: Cipher,
    stanzas: Vec<Stanza>,
    pub plain_len: u64,
    prefix: [u8; 16],
}

/// What a picture's encryption asks for.
pub struct Needs {
    pub password: bool,
}

/// A file key, wiped from memory when dropped.
pub struct FileKey(Zeroizing<[u8; 32]>);

impl Clone for FileKey {
    fn clone(&self) -> FileKey {
        FileKey(Zeroizing::new(*self.0))
    }
}

fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).expect("the system's random number source failed");
    b
}

fn wrap_cipher(key: &[u8; 32]) -> XChaCha20Poly1305 {
    XChaCha20Poly1305::new_from_slice(key).expect("32-byte key")
}

fn wrap(key: &[u8; 32], kind: u8, file_key: &[u8; 32]) -> ([u8; 24], [u8; 48]) {
    let nonce: [u8; 24] = random();
    let aad = [b"zanbaq-seal-v1-wrap".as_slice(), &[kind]].concat();
    let ct = wrap_cipher(key).encrypt((&nonce).into(), Payload { msg: file_key, aad: &aad }).expect("wrapping a key");
    let mut out = [0u8; 48];
    out.copy_from_slice(&ct);
    (nonce, out)
}

fn unwrap(key: &[u8; 32], kind: u8, nonce: &[u8; 24], wrapped: &[u8; 48]) -> Option<FileKey> {
    let aad = [b"zanbaq-seal-v1-wrap".as_slice(), &[kind]].concat();
    let mut pt = wrap_cipher(key).decrypt(nonce.into(), Payload { msg: wrapped, aad: &aad }).ok()?;
    let mut k = [0u8; 32];
    k.copy_from_slice(&pt);
    pt.zeroize();
    Some(FileKey(Zeroizing::new(k)))
}

fn argon(password: &str, salt: &[u8; 16], m: u32, t: u32, p: u8) -> Result<Zeroizing<[u8; 32]>, String> {
    let params = argon2::Params::new(m, t, p as u32, Some(32)).map_err(|e| e.to_string())?;
    let a = argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
    let mut out = Zeroizing::new([0u8; 32]);
    a.hash_password_into(password.as_bytes(), salt, out.as_mut()).map_err(|e| e.to_string())?;
    Ok(out)
}

/// The wrapping key of a hybrid stanza: both shared secrets, bound to the
/// ephemeral key, the recipient's keys and the ML-KEM ciphertext.
fn hybrid_key(x_ss: &[u8; 32], kem_ss: &[u8], eph: &[u8; 32], to: &PublicKey, ct: &[u8]) -> Zeroizing<[u8; 32]> {
    let mut ikm = Zeroizing::new(Vec::with_capacity(64));
    ikm.extend_from_slice(x_ss);
    ikm.extend_from_slice(kem_ss);
    let mut salt = Vec::with_capacity(64);
    salt.extend_from_slice(eph);
    salt.extend_from_slice(&to.x);
    let mut info = b"zanbaq-seal-v1-hybrid".to_vec();
    info.extend_from_slice(&Sha256::digest(&to.kem));
    info.extend_from_slice(&Sha256::digest(ct));
    let mut out = Zeroizing::new([0u8; 32]);
    Hkdf::<Sha256>::new(Some(&salt), &ikm).expand(&info, out.as_mut()).expect("32 bytes");
    out
}

impl Header {
    /// A new header for `plain_len` bytes, and the file key it protects.
    pub fn new(spec: &Spec, plain_len: u64) -> Result<(Header, FileKey), String> {
        if !spec.is_ready() {
            return Err("Choose a password or at least one key to encrypt with.".into());
        }
        let file_key = FileKey(Zeroizing::new(random()));
        let mut stanzas = Vec::new();
        if let Some(pw) = spec.password.as_ref().filter(|p| !p.is_empty()) {
            let salt: [u8; 16] = random();
            let k = argon(pw, &salt, ARGON_M, ARGON_T, ARGON_P)?;
            let (nonce, wrap) = wrap(&k, KIND_PASSWORD, &file_key.0);
            stanzas.push(Stanza::Password { m: ARGON_M, t: ARGON_T, p: ARGON_P, salt, nonce, wrap });
        }
        for to in &spec.recipients {
            let eph_secret = x25519_dalek::StaticSecret::from(random::<32>());
            let eph = x25519_dalek::PublicKey::from(&eph_secret).to_bytes();
            let x_ss = Zeroizing::new(eph_secret.diffie_hellman(&x25519_dalek::PublicKey::from(to.x)).to_bytes());
            let (ct, kem_ss) = to.encapsulate()?;
            let k = hybrid_key(&x_ss, &kem_ss, &eph, to, &ct);
            let (nonce, wrap) = wrap(&k, KIND_KEY, &file_key.0);
            stanzas.push(Stanza::Key { id: to.id(), eph, ct, nonce, wrap });
        }
        let prefix: [u8; 16] = random();
        let mut raw = Vec::with_capacity(spec.header_len());
        raw.extend_from_slice(MAGIC);
        raw.extend_from_slice(&[VERSION, spec.cipher.code(), stanzas.len() as u8, 0]);
        raw.extend_from_slice(&plain_len.to_le_bytes());
        raw.extend_from_slice(&prefix);
        for s in &stanzas {
            let mut body = Vec::new();
            let kind = match s {
                Stanza::Password { m, t, p, salt, nonce, wrap } => {
                    body.extend_from_slice(&m.to_le_bytes());
                    body.extend_from_slice(&t.to_le_bytes());
                    body.push(*p);
                    body.extend_from_slice(salt);
                    body.extend_from_slice(nonce);
                    body.extend_from_slice(wrap);
                    KIND_PASSWORD
                }
                Stanza::Key { id, eph, ct, nonce, wrap } => {
                    body.extend_from_slice(id);
                    body.extend_from_slice(eph);
                    body.extend_from_slice(ct);
                    body.extend_from_slice(nonce);
                    body.extend_from_slice(wrap);
                    KIND_KEY
                }
            };
            raw.push(kind);
            raw.extend_from_slice(&(body.len() as u16).to_le_bytes());
            raw.extend_from_slice(&body);
        }
        Ok((Header { raw, cipher: spec.cipher, stanzas, plain_len, prefix }, file_key))
    }

    /// Read a header from the start of a stream (which begins with `MAGIC`).
    pub fn read(r: &mut impl Read) -> Result<Header, String> {
        let bad = || "This picture's encryption header is damaged.".to_string();
        let mut fixed = [0u8; FIXED];
        r.read_exact(&mut fixed).map_err(|_| bad())?;
        if &fixed[..4] != MAGIC {
            return Err(bad());
        }
        if fixed[4] != VERSION {
            return Err("This Dataprint was encrypted by a newer Zanbaq.".into());
        }
        let cipher = Cipher::from_code(fixed[5]).ok_or_else(bad)?;
        let count = fixed[6] as usize;
        let plain_len = u64::from_le_bytes(fixed[8..16].try_into().unwrap());
        let mut prefix = [0u8; 16];
        prefix.copy_from_slice(&fixed[16..32]);
        let mut raw = fixed.to_vec();
        let mut stanzas = Vec::new();
        for _ in 0..count {
            let mut head = [0u8; 3];
            r.read_exact(&mut head).map_err(|_| bad())?;
            let len = u16::from_le_bytes([head[1], head[2]]) as usize;
            let mut body = vec![0u8; len];
            r.read_exact(&mut body).map_err(|_| bad())?;
            raw.extend_from_slice(&head);
            raw.extend_from_slice(&body);
            let arr = |b: &[u8], n: usize| -> Vec<u8> { b[..n].to_vec() };
            match head[0] {
                KIND_PASSWORD if len == PASSWORD_BODY => {
                    let m = u32::from_le_bytes(body[0..4].try_into().unwrap());
                    let t = u32::from_le_bytes(body[4..8].try_into().unwrap());
                    let p = body[8];
                    // Refuse absurd costs (a crafted picture could try to exhaust memory).
                    if m > 4 * 1024 * 1024 || t > 64 || p == 0 || p > 16 {
                        return Err(bad());
                    }
                    stanzas.push(Stanza::Password {
                        m,
                        t,
                        p,
                        salt: arr(&body[9..], 16).try_into().unwrap(),
                        nonce: arr(&body[25..], 24).try_into().unwrap(),
                        wrap: arr(&body[49..], 48).try_into().unwrap(),
                    });
                }
                KIND_KEY if len == KEY_BODY => {
                    stanzas.push(Stanza::Key {
                        id: arr(&body, 8).try_into().unwrap(),
                        eph: arr(&body[8..], 32).try_into().unwrap(),
                        ct: arr(&body[40..], KEM_CT),
                        nonce: arr(&body[40 + KEM_CT..], 24).try_into().unwrap(),
                        wrap: arr(&body[64 + KEM_CT..], 48).try_into().unwrap(),
                    });
                }
                // Unknown kinds are skipped: a newer Zanbaq may add more.
                _ => {}
            }
        }
        Ok(Header { raw, cipher, stanzas, plain_len, prefix })
    }

    /// All bytes the envelope takes: header and encrypted chunks.
    pub fn sealed_len(&self) -> u64 {
        self.raw.len() as u64 + self.plain_len + self.plain_len.div_ceil(CHUNK as u64).max(1) * TAG as u64
    }

    pub fn needs(&self) -> Needs {
        Needs { password: self.stanzas.iter().any(|s| matches!(s, Stanza::Password { .. })) }
    }

    /// The file key, from a matching key on this computer or the password.
    pub fn unlock(&self, with: &Unlock) -> Result<FileKey, String> {
        for s in &self.stanzas {
            if let Stanza::Key { id, eph, ct, nonce, wrap } = s {
                for sk in with.keys.iter().filter(|k| &k.public.id() == id) {
                    let x_ss = Zeroizing::new(sk.x_secret().diffie_hellman(&x25519_dalek::PublicKey::from(*eph)).to_bytes());
                    let Some(kem_ss) = sk.decapsulate(ct) else { continue };
                    let k = hybrid_key(&x_ss, &kem_ss, eph, &sk.public, ct);
                    if let Some(fk) = unwrap(&k, KIND_KEY, nonce, wrap) {
                        return Ok(fk);
                    }
                }
            }
        }
        let needs = self.needs();
        if !needs.password {
            return Err(NEEDS_KEY.into());
        }
        let Some(pw) = with.password.filter(|p| !p.is_empty()) else {
            return Err(NEEDS_PASSWORD.into());
        };
        for s in &self.stanzas {
            if let Stanza::Password { m, t, p, salt, nonce, wrap } = s {
                let k = argon(pw, salt, *m, *t, *p)?;
                if let Some(fk) = unwrap(&k, KIND_PASSWORD, nonce, wrap) {
                    return Ok(fk);
                }
            }
        }
        Err(WRONG_PASSWORD.into())
    }

    fn engine(&self, key: &FileKey) -> Engine {
        let mut pk = Zeroizing::new([0u8; 32]);
        Hkdf::<Sha256>::new(Some(&self.prefix), key.0.as_ref()).expand(b"zanbaq-seal-v1-payload", pk.as_mut()).expect("32 bytes");
        let aad: [u8; 32] = Sha256::digest(&self.raw).into();
        let k: &[u8] = pk.as_ref();
        let cipher = match self.cipher {
            Cipher::XChaCha20Poly1305 => Aead2::XChaCha(Box::new(XChaCha20Poly1305::new_from_slice(k).expect("key"))),
            Cipher::Aes256Gcm => Aead2::Gcm(Box::new(Aes256Gcm::new_from_slice(k).expect("key"))),
            Cipher::ChaCha20Poly1305 => Aead2::ChaCha(Box::new(ChaCha20Poly1305::new_from_slice(k).expect("key"))),
            Cipher::Aes256GcmSiv => Aead2::Siv(Box::new(Aes256GcmSiv::new_from_slice(k).expect("key"))),
            Cipher::Aes256Ocb3 => Aead2::Ocb(Box::new(Ocb3::<aes::Aes256>::new_from_slice(k).expect("key"))),
            Cipher::DeoxysII256 => Aead2::Deoxys(Box::new(DeoxysII256::new_from_slice(k).expect("key"))),
            // Ascon-AEAD128 takes a 128-bit key: the first half of the derived key.
            Cipher::AsconAead128 => Aead2::Ascon(Box::new(AsconAead128::new_from_slice(&k[..16]).expect("key"))),
        };
        Engine { cipher, prefix: self.prefix, aad }
    }
}

enum Aead2 {
    XChaCha(Box<XChaCha20Poly1305>),
    Gcm(Box<Aes256Gcm>),
    ChaCha(Box<ChaCha20Poly1305>),
    Siv(Box<Aes256GcmSiv>),
    Ocb(Box<Ocb3<aes::Aes256>>),
    Deoxys(Box<DeoxysII256>),
    Ascon(Box<AsconAead128>),
}

fn seal_with<C: Aead + AeadCore>(c: &C, nonce: &[u8], p: Payload) -> Option<Vec<u8>> {
    let n = chacha20poly1305::aead::Nonce::<C>::try_from(nonce).ok()?;
    c.encrypt(&n, p).ok()
}

fn open_with<C: Aead + AeadCore>(c: &C, nonce: &[u8], p: Payload) -> Option<Vec<u8>> {
    let n = chacha20poly1305::aead::Nonce::<C>::try_from(nonce).ok()?;
    c.decrypt(&n, p).ok()
}

struct Engine {
    cipher: Aead2,
    prefix: [u8; 16],
    aad: [u8; 32],
}

impl Engine {
    fn seal(&self, counter: u32, last: bool, msg: &[u8]) -> Vec<u8> {
        let p = Payload { msg, aad: &self.aad };
        let n = self.nonce(counter, last);
        match &self.cipher {
            Aead2::XChaCha(c) => seal_with(&**c, &n, p),
            Aead2::Gcm(c) => seal_with(&**c, &n, p),
            Aead2::ChaCha(c) => seal_with(&**c, &n, p),
            Aead2::Siv(c) => seal_with(&**c, &n, p),
            Aead2::Ocb(c) => seal_with(&**c, &n, p),
            Aead2::Deoxys(c) => seal_with(&**c, &n, p),
            Aead2::Ascon(c) => seal_with(&**c, &n, p),
        }
        .expect("encrypting a chunk")
    }

    fn open(&self, counter: u32, last: bool, msg: &[u8]) -> Option<Vec<u8>> {
        let p = Payload { msg, aad: &self.aad };
        let n = self.nonce(counter, last);
        match &self.cipher {
            Aead2::XChaCha(c) => open_with(&**c, &n, p),
            Aead2::Gcm(c) => open_with(&**c, &n, p),
            Aead2::ChaCha(c) => open_with(&**c, &n, p),
            Aead2::Siv(c) => open_with(&**c, &n, p),
            Aead2::Ocb(c) => open_with(&**c, &n, p),
            Aead2::Deoxys(c) => open_with(&**c, &n, p),
            Aead2::Ascon(c) => open_with(&**c, &n, p),
        }
    }

    fn nonce_len(&self) -> usize {
        match &self.cipher {
            Aead2::XChaCha(_) => 24,
            Aead2::Ascon(_) => 16,
            Aead2::Deoxys(_) => 15,
            Aead2::Gcm(_) | Aead2::ChaCha(_) | Aead2::Siv(_) | Aead2::Ocb(_) => 12,
        }
    }

    /// A chunk's nonce: as much of the random prefix as fits (at most 16
    /// bytes), the chunk counter, then the last-chunk flag.
    fn nonce(&self, counter: u32, last: bool) -> Vec<u8> {
        let len = self.nonce_len();
        let p = (len - 5).min(16);
        let mut n = vec![0u8; len];
        n[..p].copy_from_slice(&self.prefix[..p]);
        n[p..p + 4].copy_from_slice(&counter.to_be_bytes());
        n[p + 4] = last as u8;
        n
    }
}

fn io_err(msg: &str) -> std::io::Error {
    std::io::Error::other(msg.to_string())
}

/// Encrypts a stream of exactly `header.plain_len` bytes: the header first,
/// then the chunks.
pub struct Sealer<R: Read> {
    inner: R,
    engine: Engine,
    left: u64,
    counter: u32,
    out: Vec<u8>,
    pos: usize,
    done: bool,
}

impl<R: Read> Sealer<R> {
    pub fn new(inner: R, header: &Header, key: &FileKey) -> Sealer<R> {
        Sealer { inner, engine: header.engine(key), left: header.plain_len, counter: 0, out: header.raw.clone(), pos: 0, done: false }
    }

    fn refill(&mut self) -> std::io::Result<()> {
        let n = (self.left as usize).min(CHUNK);
        let mut buf = Zeroizing::new(vec![0u8; n]);
        let mut got = 0;
        while got < n {
            let k = self.inner.read(&mut buf[got..])?;
            if k == 0 {
                return Err(io_err("The data ended too early while encrypting."));
            }
            got += k;
        }
        self.left -= n as u64;
        let last = self.left == 0;
        self.out = self.engine.seal(self.counter, last, &buf);
        self.counter += 1;
        self.pos = 0;
        self.done = last;
        Ok(())
    }
}

impl<R: Read> Read for Sealer<R> {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if self.pos == self.out.len() {
            if self.done {
                return Ok(0);
            }
            self.refill()?;
        }
        let n = out.len().min(self.out.len() - self.pos);
        out[..n].copy_from_slice(&self.out[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

/// Decrypts the chunks that follow a header, checking every one.
pub struct Opener<R: Read> {
    inner: R,
    engine: Engine,
    left: u64,
    counter: u32,
    out: Zeroizing<Vec<u8>>,
    pos: usize,
    done: bool,
}

impl<R: Read> Opener<R> {
    /// `inner` is positioned just after the header.
    pub fn new(inner: R, header: &Header, key: &FileKey) -> Opener<R> {
        Opener { inner, engine: header.engine(key), left: header.plain_len, counter: 0, out: Zeroizing::new(Vec::new()), pos: 0, done: false }
    }

    fn refill(&mut self) -> std::io::Result<()> {
        let n = (self.left as usize).min(CHUNK);
        let mut buf = vec![0u8; n + TAG];
        self.inner.read_exact(&mut buf).map_err(|_| io_err(DAMAGED))?;
        self.left -= n as u64;
        let last = self.left == 0;
        let pt = self.engine.open(self.counter, last, &buf).ok_or_else(|| io_err(DAMAGED))?;
        self.out = Zeroizing::new(pt);
        self.counter += 1;
        self.pos = 0;
        self.done = last;
        Ok(())
    }
}

impl<R: Read> Read for Opener<R> {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        while self.pos == self.out.len() {
            if self.done {
                return Ok(0);
            }
            self.refill()?;
        }
        let n = out.len().min(self.out.len() - self.pos);
        out[..n].copy_from_slice(&self.out[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

/// Encrypt bytes in memory.
pub fn seal_bytes(plain: &[u8], spec: &Spec) -> Result<Vec<u8>, String> {
    let (header, key) = Header::new(spec, plain.len() as u64)?;
    let mut out = Vec::with_capacity(header.sealed_len() as usize);
    Sealer::new(plain, &header, &key).read_to_end(&mut out).map_err(|e| e.to_string())?;
    Ok(out)
}

/// Is this (the start of) an encrypted envelope?
pub fn is_sealed(bytes: &[u8]) -> bool {
    bytes.len() >= 4 && &bytes[..4] == MAGIC
}

/// Decrypt bytes in memory (anything after the envelope is ignored).
pub fn open_bytes(sealed: &[u8], with: &Unlock) -> Result<(Vec<u8>, Cipher), String> {
    let mut r = sealed;
    let header = Header::read(&mut r)?;
    if header.sealed_len() > sealed.len() as u64 {
        return Err(DAMAGED.into());
    }
    let key = header.unlock(with)?;
    let mut out = Vec::with_capacity(header.plain_len as usize);
    Opener::new(r, &header, &key).read_to_end(&mut out).map_err(|e| e.to_string())?;
    Ok((out, header.cipher))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(n: usize) -> Vec<u8> {
        (0..n).map(|i| (i * 31 % 251) as u8).collect()
    }

    #[test]
    fn password_round_trip_both_ciphers() {
        for cipher in Cipher::ALL {
            for n in [0, 1, CHUNK - 1, CHUNK, CHUNK + 1, 3 * CHUNK + 17] {
                let spec = Spec { cipher, password: Some(Zeroizing::new("correct horse".into())), recipients: vec![] };
                let sealed = seal_bytes(&data(n), &spec).unwrap();
                assert!(is_sealed(&sealed));
                assert_eq!(sealed.len() as u64, n as u64 + spec.overhead(n as u64));
                let mut padded = sealed.clone();
                padded.extend_from_slice(&[7u8; 100]);
                let (back, c) = open_bytes(&padded, &Unlock { password: Some("correct horse"), keys: &[] }).unwrap();
                assert_eq!(back, data(n));
                assert_eq!(c, cipher);
                assert_eq!(open_bytes(&sealed, &Unlock { password: Some("wrong"), keys: &[] }).unwrap_err(), WRONG_PASSWORD);
                assert_eq!(open_bytes(&sealed, &Unlock::default()).unwrap_err(), NEEDS_PASSWORD);
            }
        }
    }

    #[test]
    fn every_cipher_round_trips() {
        for cipher in Cipher::ALL {
            assert_eq!(Cipher::from_name(cipher.id()), Some(cipher));
            let spec = Spec { cipher, password: Some(Zeroizing::new("correct horse".into())), recipients: vec![] };
            for n in [0, 5, CHUNK + 3, 2 * CHUNK] {
                let sealed = seal_bytes(&data(n), &spec).unwrap();
                assert_eq!(sealed.len() as u64, n as u64 + spec.overhead(n as u64), "{cipher:?}");
                let (back, c) = open_bytes(&sealed, &Unlock { password: Some("correct horse"), keys: &[] }).unwrap();
                assert_eq!(back, data(n), "{cipher:?}");
                assert_eq!(c, cipher);
                let mut bad = sealed.clone();
                let last = bad.len() - 1;
                bad[last] ^= 1;
                assert!(open_bytes(&bad, &Unlock { password: Some("correct horse"), keys: &[] }).is_err(), "{cipher:?}");
            }
        }
    }

    #[test]
    fn keys_and_tampering() {
        let me = SecretKey::generate("Me");
        let friend = SecretKey::generate("Friend");
        let other = SecretKey::generate("Other");
        let spec = Spec { cipher: Cipher::XChaCha20Poly1305, password: None, recipients: vec![me.public.clone(), friend.public.clone()] };
        let plain = data(200_000);
        let sealed = seal_bytes(&plain, &spec).unwrap();
        assert_eq!(sealed.len() as u64, plain.len() as u64 + spec.overhead(plain.len() as u64));
        for k in [&me, &friend] {
            let (back, _) = open_bytes(&sealed, &Unlock { password: None, keys: std::slice::from_ref(k) }).unwrap();
            assert_eq!(back, plain);
        }
        assert_eq!(open_bytes(&sealed, &Unlock { password: None, keys: std::slice::from_ref(&other) }).unwrap_err(), NEEDS_KEY);
        // Any changed byte, in the header or the data, is refused.
        for at in [10, 40, sealed.len() / 2, sealed.len() - 1] {
            let mut bad = sealed.clone();
            bad[at] ^= 1;
            assert!(open_bytes(&bad, &Unlock { password: None, keys: std::slice::from_ref(&me) }).is_err());
        }
        // A cut-off envelope is refused.
        assert!(open_bytes(&sealed[..sealed.len() - 20], &Unlock { password: None, keys: std::slice::from_ref(&me) }).is_err());
    }
}
