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

//! Reading a file, folder or app bundle and turning its bytes into "DNA":
//! a hash (the identity, from the chosen algorithm) plus a content profile
//! (the character).

use sha2::Digest;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Number of slices the content is cut into for the profile ring.
pub const PROFILE_LEN: usize = 128;

// ------------------------------------------------------------- algorithms

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Algo {
    Md5,
    Sha1,
    Sha224,
    Sha256,
    Sha384,
    Sha512,
    Sha512_224,
    Sha512_256,
    Sha3_224,
    Sha3_256,
    Sha3_384,
    Sha3_512,
    Blake2s,
    Blake2b,
    Blake3,
}

impl Algo {
    pub const ALL: [Algo; 15] = [
        Algo::Md5,
        Algo::Sha1,
        Algo::Sha224,
        Algo::Sha256,
        Algo::Sha384,
        Algo::Sha512,
        Algo::Sha512_224,
        Algo::Sha512_256,
        Algo::Sha3_224,
        Algo::Sha3_256,
        Algo::Sha3_384,
        Algo::Sha3_512,
        Algo::Blake2s,
        Algo::Blake2b,
        Algo::Blake3,
    ];

    /// Name shown to people and stored inside saved pictures.
    pub fn label(self) -> &'static str {
        match self {
            Algo::Md5 => "MD5",
            Algo::Sha1 => "SHA-1",
            Algo::Sha224 => "SHA-224",
            Algo::Sha256 => "SHA-256",
            Algo::Sha384 => "SHA-384",
            Algo::Sha512 => "SHA-512",
            Algo::Sha512_224 => "SHA-512/224",
            Algo::Sha512_256 => "SHA-512/256",
            Algo::Sha3_224 => "SHA3-224",
            Algo::Sha3_256 => "SHA3-256",
            Algo::Sha3_384 => "SHA3-384",
            Algo::Sha3_512 => "SHA3-512",
            Algo::Blake2s => "BLAKE2s-256",
            Algo::Blake2b => "BLAKE2b-512",
            Algo::Blake3 => "BLAKE3",
        }
    }

    pub fn family(self) -> &'static str {
        match self {
            Algo::Md5 => "MD5",
            Algo::Sha1 => "SHA-1",
            Algo::Sha224 | Algo::Sha256 | Algo::Sha384 | Algo::Sha512 | Algo::Sha512_224 | Algo::Sha512_256 => "SHA-2",
            Algo::Sha3_224 | Algo::Sha3_256 | Algo::Sha3_384 | Algo::Sha3_512 => "SHA-3",
            Algo::Blake2s | Algo::Blake2b | Algo::Blake3 => "BLAKE",
        }
    }

    pub fn from_label(s: &str) -> Option<Algo> {
        let s = s.trim();
        Algo::ALL.iter().copied().find(|a| a.label().eq_ignore_ascii_case(s))
    }

    /// Length of the hash in bytes.
    pub fn len(self) -> usize {
        match self {
            Algo::Md5 => 16,
            Algo::Sha1 => 20,
            Algo::Sha224 | Algo::Sha512_224 | Algo::Sha3_224 => 28,
            Algo::Sha256 | Algo::Sha512_256 | Algo::Sha3_256 | Algo::Blake2s | Algo::Blake3 => 32,
            Algo::Sha384 | Algo::Sha3_384 => 48,
            Algo::Sha512 | Algo::Sha3_512 | Algo::Blake2b => 64,
        }
    }

    pub fn bits(self) -> usize {
        self.len() * 8
    }

    /// A short warning for algorithms that are no longer safe against tampering.
    pub fn warning(self) -> Option<&'static str> {
        match self {
            Algo::Md5 | Algo::Sha1 => Some("Fast and widely used, but no longer safe against deliberate tampering."),
            _ => None,
        }
    }

    /// Every algorithm whose hash has this many bytes.
    pub fn with_len(len: usize) -> Vec<Algo> {
        Algo::ALL.iter().copied().filter(|a| a.len() == len).collect()
    }
}

enum Hasher {
    Md5(md5::Md5),
    Sha1(sha1::Sha1),
    Sha224(sha2::Sha224),
    Sha256(sha2::Sha256),
    Sha384(sha2::Sha384),
    Sha512(sha2::Sha512),
    Sha512_224(sha2::Sha512_224),
    Sha512_256(sha2::Sha512_256),
    Sha3_224(sha3::Sha3_224),
    Sha3_256(sha3::Sha3_256),
    Sha3_384(sha3::Sha3_384),
    Sha3_512(sha3::Sha3_512),
    Blake2s(blake2::Blake2s256),
    Blake2b(blake2::Blake2b512),
    Blake3(Box<blake3::Hasher>),
}

impl Hasher {
    fn new(a: Algo) -> Self {
        match a {
            Algo::Md5 => Hasher::Md5(md5::Md5::new()),
            Algo::Sha1 => Hasher::Sha1(sha1::Sha1::new()),
            Algo::Sha224 => Hasher::Sha224(sha2::Sha224::new()),
            Algo::Sha256 => Hasher::Sha256(sha2::Sha256::new()),
            Algo::Sha384 => Hasher::Sha384(sha2::Sha384::new()),
            Algo::Sha512 => Hasher::Sha512(sha2::Sha512::new()),
            Algo::Sha512_224 => Hasher::Sha512_224(sha2::Sha512_224::new()),
            Algo::Sha512_256 => Hasher::Sha512_256(sha2::Sha512_256::new()),
            Algo::Sha3_224 => Hasher::Sha3_224(sha3::Sha3_224::new()),
            Algo::Sha3_256 => Hasher::Sha3_256(sha3::Sha3_256::new()),
            Algo::Sha3_384 => Hasher::Sha3_384(sha3::Sha3_384::new()),
            Algo::Sha3_512 => Hasher::Sha3_512(sha3::Sha3_512::new()),
            Algo::Blake2s => Hasher::Blake2s(blake2::Blake2s256::new()),
            Algo::Blake2b => Hasher::Blake2b(blake2::Blake2b512::new()),
            Algo::Blake3 => Hasher::Blake3(Box::new(blake3::Hasher::new())),
        }
    }

    fn update(&mut self, b: &[u8]) {
        match self {
            Hasher::Md5(h) => h.update(b),
            Hasher::Sha1(h) => h.update(b),
            Hasher::Sha224(h) => h.update(b),
            Hasher::Sha256(h) => h.update(b),
            Hasher::Sha384(h) => h.update(b),
            Hasher::Sha512(h) => h.update(b),
            Hasher::Sha512_224(h) => h.update(b),
            Hasher::Sha512_256(h) => h.update(b),
            Hasher::Sha3_224(h) => h.update(b),
            Hasher::Sha3_256(h) => h.update(b),
            Hasher::Sha3_384(h) => h.update(b),
            Hasher::Sha3_512(h) => h.update(b),
            Hasher::Blake2s(h) => h.update(b),
            Hasher::Blake2b(h) => h.update(b),
            Hasher::Blake3(h) => {
                h.update(b);
            }
        }
    }

    fn finish(self) -> Vec<u8> {
        match self {
            Hasher::Md5(h) => h.finalize().to_vec(),
            Hasher::Sha1(h) => h.finalize().to_vec(),
            Hasher::Sha224(h) => h.finalize().to_vec(),
            Hasher::Sha256(h) => h.finalize().to_vec(),
            Hasher::Sha384(h) => h.finalize().to_vec(),
            Hasher::Sha512(h) => h.finalize().to_vec(),
            Hasher::Sha512_224(h) => h.finalize().to_vec(),
            Hasher::Sha512_256(h) => h.finalize().to_vec(),
            Hasher::Sha3_224(h) => h.finalize().to_vec(),
            Hasher::Sha3_256(h) => h.finalize().to_vec(),
            Hasher::Sha3_384(h) => h.finalize().to_vec(),
            Hasher::Sha3_512(h) => h.finalize().to_vec(),
            Hasher::Blake2s(h) => h.finalize().to_vec(),
            Hasher::Blake2b(h) => h.finalize().to_vec(),
            Hasher::Blake3(h) => h.finalize().as_bytes().to_vec(),
        }
    }
}

// ------------------------------------------------------------- analysis

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    File,
    Folder,
    App,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::File => "File",
            Kind::Folder => "Folder",
            Kind::App => "App bundle",
        }
    }
}

/// Everything learned about one item.
#[derive(Clone, Debug)]
pub struct Analysis {
    pub name: String,
    pub path: PathBuf,
    pub kind: Kind,
    pub size: u64,
    pub files: u64,
    /// The algorithm the Digitalprint is drawn from.
    pub algo: Algo,
    pub digest: Vec<u8>,
    /// Every hash worked out so far (always includes `algo`).
    pub hashes: Vec<(Algo, Vec<u8>)>,
    /// Shannon entropy of the whole content, 0..=8 bits per byte.
    pub entropy: f32,
    /// Per-slice "texture" of the content, each 0..=1.
    pub profile: Vec<f32>,
    /// How often each byte value occurs, normalised so the biggest is 1.
    pub histogram: Vec<f32>,
}

impl Analysis {
    pub fn hex(&self) -> String {
        to_hex(&self.digest)
    }

    /// The hash written as DNA bases (2 bits per base).
    pub fn sequence(&self) -> String {
        bases_of(&self.digest).iter().map(|b| BASES[*b as usize]).collect()
    }

    pub fn hash_of(&self, a: Algo) -> Option<&[u8]> {
        self.hashes.iter().find(|(x, _)| *x == a).map(|(_, d)| d.as_slice())
    }

    pub fn merge_hashes(&mut self, more: Vec<(Algo, Vec<u8>)>) {
        for (a, d) in more {
            if self.hash_of(a).is_none() {
                self.hashes.push((a, d));
            }
        }
        self.hashes.sort_by_key(|(a, _)| Algo::ALL.iter().position(|x| x == a));
    }
}

pub const BASES: [char; 4] = ['A', 'C', 'G', 'T'];

pub fn bases_of(hash: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(hash.len() * 4);
    for byte in hash {
        for j in 0..4 {
            out.push((byte >> (6 - 2 * j)) & 0b11);
        }
    }
    out
}

pub fn to_hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn parse_hex(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    if s.is_empty() || s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok())
        .collect()
}

/// Shared progress between the reading thread and the window.
#[derive(Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub total: AtomicU64,
    pub cancel: AtomicBool,
}

impl Progress {
    pub fn fraction(&self) -> f32 {
        let total = self.total.load(Ordering::Relaxed);
        if total == 0 {
            return 0.0;
        }
        (self.done.load(Ordering::Relaxed) as f64 / total as f64).clamp(0.0, 1.0) as f32
    }
}

/// Collects bytes into the hashes and the profile at the same time.
struct Collector {
    hashers: Vec<(Algo, Hasher)>,
    pos: u64,
    counts: [u64; 256],
    slice_counts: [u32; 256],
    slice_len: u64,
    slice_fill: u64,
    profile: Vec<f32>,
}

struct Collected {
    hashes: Vec<(Algo, Vec<u8>)>,
    entropy: f32,
    profile: Vec<f32>,
    histogram: Vec<f32>,
}

impl Collector {
    fn new(total: u64, algos: &[Algo]) -> Self {
        Self {
            hashers: algos.iter().map(|a| (*a, Hasher::new(*a))).collect(),
            pos: 0,
            counts: [0; 256],
            slice_counts: [0; 256],
            slice_len: (total / PROFILE_LEN as u64).max(1),
            slice_fill: 0,
            profile: Vec::with_capacity(PROFILE_LEN),
        }
    }

    /// Bytes that are part of the identity but not of the content profile
    /// (for example the names of files inside a folder).
    fn feed_meta(&mut self, bytes: &[u8]) {
        for (_, h) in &mut self.hashers {
            h.update(bytes);
        }
    }

    fn feed(&mut self, bytes: &[u8]) {
        for (_, h) in &mut self.hashers {
            h.update(bytes);
        }
        for &b in bytes {
            self.counts[b as usize] += 1;
            self.slice_counts[b as usize] += 1;
            self.slice_fill += 1;
            self.pos += 1;
            if self.slice_fill >= self.slice_len && self.profile.len() < PROFILE_LEN - 1 {
                self.close_slice();
            }
        }
    }

    fn close_slice(&mut self) {
        let n = self.slice_fill.max(1) as f32;
        let mut h = 0.0f32;
        for &c in self.slice_counts.iter() {
            if c > 0 {
                let p = c as f32 / n;
                h -= p * p.log2();
            }
        }
        // Normalise by the most entropy this slice could possibly have.
        let max_h = (n.min(256.0)).log2().max(1.0);
        self.profile.push((h / max_h).clamp(0.0, 1.0));
        self.slice_counts = [0; 256];
        self.slice_fill = 0;
    }

    fn finish(mut self) -> Collected {
        if self.slice_fill > 0 || self.profile.is_empty() {
            self.close_slice();
        }
        // Tiny inputs have fewer slices than the ring: stretch them around it.
        let raw = std::mem::take(&mut self.profile);
        let profile: Vec<f32> = (0..PROFILE_LEN).map(|i| raw[i * raw.len() / PROFILE_LEN]).collect();

        let n = self.pos.max(1) as f64;
        let mut entropy = 0.0f64;
        for &c in self.counts.iter() {
            if c > 0 {
                let p = c as f64 / n;
                entropy -= p * p.log2();
            }
        }
        let max = *self.counts.iter().max().unwrap_or(&1) as f32;
        let histogram = self
            .counts
            .iter()
            .map(|&c| if max > 0.0 { (c as f32 / max).sqrt() } else { 0.0 })
            .collect();
        let hashes = self.hashers.into_iter().map(|(a, h)| (a, h.finish())).collect();
        Collected { hashes, entropy: entropy as f32, profile, histogram }
    }
}

fn walk(dir: &Path, out: &mut Vec<(PathBuf, bool)>) {
    let Ok(read) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = read.filter_map(|e| e.ok().map(|e| e.path())).collect();
    entries.sort();
    for p in entries {
        let Ok(meta) = std::fs::symlink_metadata(&p) else { continue };
        if meta.is_dir() {
            out.push((p.clone(), true));
            walk(&p, out);
        } else {
            out.push((p, false));
        }
    }
}

fn rel_name(p: &Path, base: &Path) -> String {
    p.strip_prefix(base)
        .unwrap_or(p)
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

fn read_into(path: &Path, c: &mut Collector, progress: &Progress) -> std::io::Result<()> {
    let mut f = File::open(path)?;
    let mut buf = vec![0u8; 1 << 20];
    loop {
        if progress.cancel.load(Ordering::Relaxed) {
            return Err(std::io::Error::other("cancelled"));
        }
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        c.feed(&buf[..n]);
        progress.done.fetch_add(n as u64, Ordering::Relaxed);
    }
    Ok(())
}

/// Read a file, folder or app bundle and work out its DNA with the given
/// algorithms; the first one is the one the Digitalprint is drawn from.
///
/// * A single file's identity is the hash of its exact bytes, so it matches
///   tools like `shasum` / `md5` and two copies of the same file share the same DNA.
/// * A folder or app's identity covers every file's relative path, size and
///   bytes, in a fixed order, so renaming, adding or editing anything inside
///   changes the DNA.
pub fn analyze(path: &Path, algos: &[Algo], progress: &Progress) -> Result<Analysis, String> {
    assert!(!algos.is_empty());
    let meta = std::fs::metadata(path).map_err(|e| format!("Can't open it: {e}"))?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());

    let (kind, size, files, collected) = if meta.is_file() {
        let size = meta.len();
        progress.total.store(size, Ordering::Relaxed);
        let mut c = Collector::new(size, algos);
        read_into(path, &mut c, progress).map_err(|e| {
            if progress.cancel.load(Ordering::Relaxed) {
                "cancelled".to_string()
            } else {
                format!("Couldn't read it: {e}")
            }
        })?;
        (Kind::File, size, 1, c.finish())
    } else if meta.is_dir() {
        let is_app = path.extension().map(|e| e.eq_ignore_ascii_case("app")).unwrap_or(false);
        let mut entries = Vec::new();
        walk(path, &mut entries);
        let mut size = 0u64;
        let mut files = 0u64;
        for (p, is_dir) in &entries {
            if !is_dir {
                if let Ok(m) = std::fs::symlink_metadata(p) {
                    if m.is_file() {
                        size += m.len();
                        files += 1;
                    }
                }
            }
        }
        progress.total.store(size, Ordering::Relaxed);

        let mut c = Collector::new(size, algos);
        c.feed_meta(b"zanbaq/folder/v1\0");
        for (p, is_dir) in &entries {
            let rel = rel_name(p, path);
            let Ok(m) = std::fs::symlink_metadata(p) else { continue };
            if *is_dir {
                c.feed_meta(b"D\0");
                c.feed_meta(rel.as_bytes());
                c.feed_meta(b"\0");
            } else if m.file_type().is_symlink() {
                let target = std::fs::read_link(p).map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
                c.feed_meta(b"L\0");
                c.feed_meta(rel.as_bytes());
                c.feed_meta(b"\0");
                c.feed_meta(target.as_bytes());
                c.feed_meta(b"\0");
            } else if m.is_file() {
                c.feed_meta(b"F\0");
                c.feed_meta(rel.as_bytes());
                c.feed_meta(b"\0");
                c.feed_meta(&m.len().to_le_bytes());
                match read_into(p, &mut c, progress) {
                    Ok(()) => {}
                    Err(_) if progress.cancel.load(Ordering::Relaxed) => return Err("cancelled".into()),
                    Err(_) => c.feed_meta(b"<unreadable>"),
                }
            }
        }
        (if is_app { Kind::App } else { Kind::Folder }, size, files, c.finish())
    } else {
        return Err("This isn't a regular file or folder.".into());
    };

    let algo = algos[0];
    let digest = collected.hashes[0].1.clone();
    let mut a = Analysis {
        name,
        path: path.to_path_buf(),
        kind,
        size,
        files,
        algo,
        digest,
        hashes: Vec::new(),
        entropy: collected.entropy,
        profile: collected.profile,
        histogram: collected.histogram,
    };
    a.merge_hashes(collected.hashes);
    Ok(a)
}

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["bytes", "KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} bytes");
    }
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    format!("{v:.1} {} ({bytes} bytes)", UNITS[u])
}
