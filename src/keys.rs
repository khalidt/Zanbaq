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

//! Keys for encrypted Dataprints.
//!
//! A key pair is an X25519 key and an ML-KEM-768 key (hybrid, post-quantum).
//! Your own keys (with their secret parts) and your contacts' public keys
//! are kept in the `keys` folder next to the settings. Secret key files are
//! readable only by you (on macOS and Linux); a backup of a key is always
//! protected by a password.

use ml_kem::kem::{Decapsulate, Encapsulate, KeyExport};
use ml_kem::{DecapsulationKey, EncapsulationKey, MlKem768};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use zeroize::Zeroizing;

const PUB_TAG: &str = "zanbaq-public-key-1:";
const BACKUP_TAG: &str = "zanbaq-secret-key-backup-1:";
const KEM_EK: usize = 1184;

fn b64(bytes: &[u8]) -> String {
    crate::svg::base64(bytes)
}

fn unb64(s: &str) -> Option<Vec<u8>> {
    crate::dataprint::base64_decode(s)
}

/// Someone's public key: what others use to encrypt for them.
#[derive(Clone, PartialEq, Eq)]
pub struct PublicKey {
    pub x: [u8; 32],
    pub kem: Vec<u8>,
}

impl PublicKey {
    /// A short, stable identifier (8 bytes of SHA-256 of both keys).
    pub fn id(&self) -> [u8; 8] {
        let mut h = Sha256::new();
        h.update(b"zanbaq-key-id-1");
        h.update(self.x);
        h.update(&self.kem);
        h.finalize()[..8].try_into().unwrap()
    }

    /// The identifier written for people to compare, like "3F9A 1C22 07B4 E9D0".
    pub fn fingerprint(&self) -> String {
        fingerprint_of(&self.id())
    }

    /// The text form to share (copy, paste, send).
    pub fn to_text(&self) -> String {
        let mut b = Vec::with_capacity(32 + KEM_EK);
        b.extend_from_slice(&self.x);
        b.extend_from_slice(&self.kem);
        format!("{PUB_TAG}{}", b64(&b))
    }

    pub fn from_text(s: &str) -> Result<PublicKey, String> {
        let s: String = s.split_whitespace().collect();
        let body = s.strip_prefix(PUB_TAG).ok_or("That isn't a Zanbaq public key (it should start with \"zanbaq-public-key-1:\").")?;
        let b = unb64(body).ok_or("The public key is damaged: copy all of it.")?;
        if b.len() != 32 + KEM_EK {
            return Err("The public key is damaged: copy all of it.".into());
        }
        let pk = PublicKey { x: b[..32].try_into().unwrap(), kem: b[32..].to_vec() };
        pk.ek().ok_or("The public key is damaged.")?;
        Ok(pk)
    }

    fn ek(&self) -> Option<EncapsulationKey<MlKem768>> {
        let key = ml_kem::kem::Key::<EncapsulationKey<MlKem768>>::try_from(self.kem.as_slice()).ok()?;
        EncapsulationKey::<MlKem768>::new(&key).ok()
    }

    /// ML-KEM encapsulation: (ciphertext, shared secret).
    pub(crate) fn encapsulate(&self) -> Result<(Vec<u8>, Zeroizing<Vec<u8>>), String> {
        let ek = self.ek().ok_or("A public key is damaged.")?;
        let (ct, ss) = ek.encapsulate();
        Ok((ct.as_slice().to_vec(), Zeroizing::new(ss.as_slice().to_vec())))
    }
}

pub fn fingerprint_of(id: &[u8; 8]) -> String {
    id.chunks(2).map(|c| format!("{:02X}{:02X}", c[0], c[1])).collect::<Vec<_>>().join(" ")
}

/// One of your own keys, with its secret parts.
pub struct SecretKey {
    pub name: String,
    pub created: String,
    x: Zeroizing<[u8; 32]>,
    seed: Zeroizing<[u8; 64]>,
    pub public: PublicKey,
}

impl SecretKey {
    fn from_parts(name: String, created: String, x: [u8; 32], seed: [u8; 64]) -> SecretKey {
        let xs = x25519_dalek::StaticSecret::from(x);
        let dk = DecapsulationKey::<MlKem768>::from_seed(seed.into());
        let kem = dk.encapsulation_key().to_bytes().as_slice().to_vec();
        let public = PublicKey { x: x25519_dalek::PublicKey::from(&xs).to_bytes(), kem };
        SecretKey { name, created, x: Zeroizing::new(x), seed: Zeroizing::new(seed), public }
    }

    /// A new key pair from the system's secure random source.
    pub fn generate(name: &str) -> SecretKey {
        let mut x = [0u8; 32];
        let mut seed = [0u8; 64];
        getrandom::fill(&mut x).expect("the system's random number source failed");
        getrandom::fill(&mut seed).expect("the system's random number source failed");
        let k = SecretKey::from_parts(name.trim().to_string(), chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(), x, seed);
        let (mut x, mut seed) = (x, seed);
        zeroize::Zeroize::zeroize(&mut x);
        zeroize::Zeroize::zeroize(&mut seed);
        k
    }

    pub(crate) fn x_secret(&self) -> x25519_dalek::StaticSecret {
        x25519_dalek::StaticSecret::from(*self.x)
    }

    pub(crate) fn decapsulate(&self, ct: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
        let dk = DecapsulationKey::<MlKem768>::from_seed((*self.seed).into());
        let ct = ml_kem::Ciphertext::<MlKem768>::try_from(ct).ok()?;
        Some(Zeroizing::new(dk.decapsulate(&ct).as_slice().to_vec()))
    }

    fn secret_bytes(&self) -> Zeroizing<Vec<u8>> {
        let mut b = Zeroizing::new(Vec::with_capacity(96));
        b.extend_from_slice(self.x.as_ref());
        b.extend_from_slice(self.seed.as_ref());
        b
    }

    fn from_secret_bytes(name: String, created: String, b: &[u8]) -> Option<SecretKey> {
        if b.len() != 96 {
            return None;
        }
        Some(SecretKey::from_parts(name, created, b[..32].try_into().ok()?, b[32..].try_into().ok()?))
    }

    /// A password-protected backup of this key, as text.
    pub fn backup(&self, password: &str) -> Result<String, String> {
        let mut body = Zeroizing::new(Vec::new());
        body.extend_from_slice(format!("{}\n{}\n", self.name.replace('\n', " "), self.created).as_bytes());
        body.extend_from_slice(&self.secret_bytes());
        let spec = crate::seal::Spec { cipher: crate::seal::Cipher::XChaCha20Poly1305, password: Some(Zeroizing::new(password.to_string())), recipients: vec![] };
        let sealed = crate::seal::seal_bytes(&body, &spec)?;
        Ok(format!("{BACKUP_TAG}{}\n", b64(&sealed)))
    }

    /// Read a backup made by `backup`.
    pub fn restore_backup(text: &str, password: &str) -> Result<SecretKey, String> {
        let s: String = text.split_whitespace().collect();
        let body = s.strip_prefix(BACKUP_TAG).ok_or("That isn't a Zanbaq key backup.")?;
        let sealed = unb64(body).ok_or("The key backup is damaged.")?;
        if password.is_empty() {
            return Err("Enter the backup's password.".into());
        }
        let (plain, _) = crate::seal::open_bytes(&sealed, &crate::seal::Unlock { password: Some(password), keys: &[] }).map_err(|e| {
            if e == crate::seal::WRONG_PASSWORD {
                "That password doesn't open this key backup.".to_string()
            } else {
                e.replace("Dataprint", "key backup")
            }
        })?;
        let plain = Zeroizing::new(plain);
        let mut parts = plain.splitn(3, |b| *b == b'\n');
        let name = String::from_utf8_lossy(parts.next().unwrap_or_default()).into_owned();
        let created = String::from_utf8_lossy(parts.next().unwrap_or_default()).into_owned();
        SecretKey::from_secret_bytes(name, created, parts.next().unwrap_or_default()).ok_or_else(|| "The key backup is damaged.".to_string())
    }
}

/// Someone else's public key, saved under a name.
#[derive(Clone)]
pub struct Contact {
    pub name: String,
    pub added: String,
    pub public: PublicKey,
}

/// Your keys and contacts.
#[derive(Default)]
pub struct Keyring {
    pub mine: Vec<SecretKey>,
    pub contacts: Vec<Contact>,
}

/// Everything that can be encrypted for: one of your keys or a contact.
#[derive(Clone)]
pub struct Recipient {
    pub name: String,
    pub public: PublicKey,
    pub mine: bool,
}

pub fn dir() -> Option<PathBuf> {
    crate::settings::Settings::location().and_then(|p| p.parent().map(|d| d.join("keys")))
}

fn private_write(path: &std::path::Path, text: &str) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path).map_err(|e| e.to_string())?;
        f.write_all(text.as_bytes()).map_err(|e| e.to_string())
    }
    #[cfg(not(unix))]
    {
        std::fs::write(path, text).map_err(|e| e.to_string())
    }
}

fn hex_id(id: &[u8; 8]) -> String {
    id.iter().map(|b| format!("{b:02x}")).collect()
}

impl Keyring {
    pub fn load() -> Keyring {
        let mut k = Keyring::default();
        let Some(d) = dir() else { return k };
        if let Ok(rd) = std::fs::read_dir(&d) {
            let mut files: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().map(|x| x == "key").unwrap_or(false)).collect();
            files.sort();
            for p in files {
                let Ok(text) = std::fs::read_to_string(&p) else { continue };
                let get = |k: &str| text.lines().find_map(|l| l.strip_prefix(&format!("{k}="))).unwrap_or("").to_string();
                let Some(secret) = unb64(&get("secret")).map(Zeroizing::new) else { continue };
                if let Some(sk) = SecretKey::from_secret_bytes(get("name"), get("created"), &secret) {
                    k.mine.push(sk);
                }
            }
        }
        if let Ok(text) = std::fs::read_to_string(d.join("contacts.txt")) {
            for line in text.lines() {
                let f: Vec<&str> = line.split('\t').collect();
                if f.len() == 3 {
                    if let Ok(public) = PublicKey::from_text(f[2]) {
                        k.contacts.push(Contact { name: f[0].to_string(), added: f[1].to_string(), public });
                    }
                }
            }
        }
        k.mine.sort_by(|a, b| a.created.cmp(&b.created));
        k
    }

    fn save_contacts(&self) -> Result<(), String> {
        let d = dir().ok_or("There is no settings folder on this computer.")?;
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        let text: String = self.contacts.iter().map(|c| format!("{}\t{}\t{}\n", c.name.replace(['\t', '\n'], " "), c.added, c.public.to_text())).collect();
        std::fs::write(d.join("contacts.txt"), text).map_err(|e| e.to_string())
    }

    fn save_key(k: &SecretKey) -> Result<(), String> {
        let d = dir().ok_or("There is no settings folder on this computer.")?;
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        let text = format!(
            "# A Zanbaq secret key. Keep it private: anyone with this file can open Dataprints encrypted for it.\nname={}\ncreated={}\npublic={}\nsecret={}\n",
            k.name.replace('\n', " "),
            k.created,
            k.public.to_text(),
            b64(&k.secret_bytes())
        );
        private_write(&d.join(format!("{}.key", hex_id(&k.public.id()))), &text)
    }

    /// Make and save a new key pair.
    pub fn create(&mut self, name: &str) -> Result<&SecretKey, String> {
        let name = if name.trim().is_empty() { "My key" } else { name.trim() };
        let k = SecretKey::generate(name);
        Keyring::save_key(&k)?;
        self.mine.push(k);
        Ok(self.mine.last().unwrap())
    }

    /// Add a key from a backup (or replace the same key).
    pub fn import_backup(&mut self, text: &str, password: &str) -> Result<String, String> {
        let k = SecretKey::restore_backup(text, password)?;
        let name = k.name.clone();
        Keyring::save_key(&k)?;
        self.mine.retain(|m| m.public.id() != k.public.id());
        self.mine.push(k);
        Ok(name)
    }

    pub fn remove_mine(&mut self, id: &[u8; 8]) -> Result<(), String> {
        if let Some(d) = dir() {
            let p = d.join(format!("{}.key", hex_id(id)));
            if p.exists() {
                std::fs::remove_file(&p).map_err(|e| e.to_string())?;
            }
        }
        self.mine.retain(|k| &k.public.id() != id);
        Ok(())
    }

    pub fn add_contact(&mut self, name: &str, public_text: &str) -> Result<String, String> {
        let public = PublicKey::from_text(public_text)?;
        let name = if name.trim().is_empty() { format!("Contact {}", &public.fingerprint()[..9]) } else { name.trim().to_string() };
        self.contacts.retain(|c| c.public != public);
        self.contacts.push(Contact { name: name.clone(), added: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(), public });
        self.save_contacts()?;
        Ok(name)
    }

    pub fn remove_contact(&mut self, id: &[u8; 8]) -> Result<(), String> {
        self.contacts.retain(|c| &c.public.id() != id);
        self.save_contacts()
    }

    /// Your keys and contacts, to encrypt for.
    pub fn recipients(&self) -> Vec<Recipient> {
        self.mine
            .iter()
            .map(|k| Recipient { name: k.name.clone(), public: k.public.clone(), mine: true })
            .chain(self.contacts.iter().map(|c| Recipient { name: c.name.clone(), public: c.public.clone(), mine: false }))
            .collect()
    }

    /// Find a recipient by name, fingerprint or hex id.
    pub fn find(&self, what: &str) -> Option<Recipient> {
        let w = what.trim().to_ascii_lowercase().replace([' ', '-'], "");
        self.recipients().into_iter().find(|r| {
            r.name.to_ascii_lowercase() == what.trim().to_ascii_lowercase() || hex_id(&r.public.id()).starts_with(&w) && w.len() >= 4
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_text_and_backup_round_trip() {
        let k = SecretKey::generate("Test");
        let text = k.public.to_text();
        assert!(text.starts_with(PUB_TAG));
        assert!(PublicKey::from_text(&text).unwrap() == k.public);
        assert!(PublicKey::from_text(&text[..text.len() - 10]).is_err());
        let backup = k.backup("backup password").unwrap();
        let back = SecretKey::restore_backup(&backup, "backup password").unwrap();
        assert!(back.public == k.public);
        assert_eq!(back.name, "Test");
        assert!(SecretKey::restore_backup(&backup, "nope").is_err());
    }
}
