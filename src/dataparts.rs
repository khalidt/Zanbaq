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

//! Dataprint for files and folders of any size: a numbered set of pictures.
//!
//! Small items go into one picture, all in memory (`dataprint`). Anything
//! bigger than one picture holds is *streamed*: the file (or the folder's
//! archive) is read a piece at a time, compressed on the fly with Zstandard
//! (long-range matching, all cores), and the compressed stream is cut into
//! parts. Each part becomes its own square picture (sides up to 16384
//! pixels, so ordinary viewers open them) as soon as it is full, so memory
//! use stays about one part, however big the input is.
//!
//! Every part carries a header with the set's id, its number and a CRC-32
//! of its data; the last part also carries the total size, the number of
//! parts and the SHA-256 of the whole. Recovering streams the parts back in
//! order through the decompressor straight into the file (or folder), and
//! checks the size and SHA-256 at the end.
//!
//! Part header (version 5): magic "ZNBQ", 5, method, flags (bit 0 folder,
//! bit 1 last part), 0, set id [16], part number u32, part count u32 (last
//! part only), original size u64 (last part only), data length u64,
//! SHA-256 [32] (last part only), CRC-32 u32, name length u16, name.

use crate::dna::Progress;
use crate::dataprint::{self, Effort, Encoded, Method, Mode};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

pub const PART_VERSION: u8 = 5;
pub const KEY_GROUP: &str = "Zanbaq-Dataprint-Set";
pub const KEY_PART: &str = "Zanbaq-Dataprint-Part";
pub const KEY_LAST: &str = "Zanbaq-Dataprint-Last";
const FIXED: usize = 86;

/// Where the pictures of a set go: `base` + ".part001.png" and so on.
#[derive(Clone)]
pub struct PartOut {
    pub base: PathBuf,
    pub svg: bool,
}

impl PartOut {
    pub fn path(&self, index: usize) -> PathBuf {
        let mut name = self.base.file_name().map(|n| n.to_os_string()).unwrap_or_default();
        name.push(format!(".part{:03}.{}", index + 1, if self.svg { "svg" } else { "png" }));
        self.base.with_file_name(name)
    }
}

/// The pictures of a set that was made.
pub struct PartsInfo {
    pub files: Vec<PathBuf>,
    /// A temporary folder holding them (removed when no longer needed).
    pub temp: Option<PathBuf>,
}

impl PartsInfo {
    pub fn count(&self) -> usize {
        self.files.len()
    }
}

impl Drop for PartsInfo {
    fn drop(&mut self) {
        if let Some(dir) = &self.temp {
            // Only ever our own folder inside the system's temporary folder.
            if dir.starts_with(std::env::temp_dir().join("zanbaq-sets")) {
                let _ = std::fs::remove_dir_all(dir);
            }
        }
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn io_err(msg: impl Into<String>) -> std::io::Error {
    std::io::Error::other(msg.into())
}

// ---------------------------------------------------------------- writing

/// Collects compressed bytes and writes a picture each time a part is full.
struct PartWriter {
    mode: Mode,
    name: String,
    folder: Option<crate::folderpack::Summary>,
    group: [u8; 16],
    cap: usize,
    buf: Vec<u8>,
    index: usize,
    out: PartOut,
    files: Vec<PathBuf>,
    picture_bytes: u64,
    payload: u64,
    first: Option<(usize, Vec<u8>, Vec<u8>, Vec<(&'static str, String)>)>,
}

impl PartWriter {
    fn emit(&mut self, last: Option<(u32, u64, [u8; 32])>) -> std::io::Result<()> {
        let take = self.buf.len().min(self.cap);
        let chunk: Vec<u8> = self.buf.drain(..take).collect();
        let name = self.name.as_bytes();
        let name = &name[..name.len().min(1024)];
        let mut h = Vec::with_capacity(FIXED + name.len() + chunk.len());
        h.extend_from_slice(dataprint::MAGIC);
        h.push(PART_VERSION);
        h.push(Method::Packed(crate::filepack::Codec::Zstd, 0).to_u8());
        h.push(self.folder.is_some() as u8 | (last.is_some() as u8) << 1);
        h.push(0);
        h.extend_from_slice(&self.group);
        h.extend_from_slice(&(self.index as u32).to_le_bytes());
        let (count, original, sha) = last.unwrap_or((0, 0, [0; 32]));
        h.extend_from_slice(&count.to_le_bytes());
        h.extend_from_slice(&original.to_le_bytes());
        h.extend_from_slice(&(chunk.len() as u64).to_le_bytes());
        h.extend_from_slice(&sha);
        h.extend_from_slice(&crc32fast::hash(&chunk).to_le_bytes());
        h.extend_from_slice(&(name.len() as u16).to_le_bytes());
        h.extend_from_slice(name);
        h.extend_from_slice(&chunk);
        self.payload += chunk.len() as u64;
        let kind = if self.folder.is_some() { "folder" } else { "file" };
        let text: Vec<(&'static str, String)> = vec![
            (dataprint::KEY_DATAPRINT, PART_VERSION.to_string()),
            (dataprint::KEY_MODE, self.mode.id().to_string()),
            (dataprint::KEY_KIND, kind.to_string()),
            (KEY_GROUP, hex(&self.group)),
            (KEY_PART, (self.index + 1).to_string()),
            (KEY_LAST, if last.is_some() { "1" } else { "0" }.to_string()),
            (crate::export::KEY_CREATED, chrono::Local::now().to_rfc3339()),
            (crate::export::KEY_VERSION, env!("CARGO_PKG_VERSION").to_string()),
            ("Software", format!("Zanbaq v{}", env!("CARGO_PKG_VERSION"))),
        ];
        let label = format!("{} (part {})", self.name, self.index + 1);
        let (w, stream) = dataprint::layout(self.mode, &h).map_err(io_err)?;
        let png = dataprint::write_png(self.mode, w, &stream, h.len(), &text, &label);
        let path = self.out.path(self.index);
        let bytes = if self.out.svg {
            let what = format!("Part {} of a set holding {}", self.index + 1, kind);
            let extra = format!(" set=\"{}\" part=\"{}\" last=\"{}\"", hex(&self.group), self.index + 1, last.is_some() as u8);
            dataprint::svg_wrap(&png, w, 1, &self.name, self.mode, &what, kind, &hex(&sha), &extra).into_bytes()
        } else {
            png.clone()
        };
        std::fs::write(&path, &bytes).map_err(|e| io_err(format!("Couldn't save {}: {e}", path.display())))?;
        self.picture_bytes += bytes.len() as u64;
        self.files.push(path);
        if self.index == 0 {
            self.first = Some((w, stream, png, text));
        }
        self.index += 1;
        Ok(())
    }
}

impl Write for PartWriter {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.buf.extend_from_slice(data);
        while self.buf.len() >= self.cap {
            self.emit(None)?;
        }
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Passes bytes on while hashing and counting them (and reporting progress).
struct Hashing<'a, W: Write> {
    inner: W,
    sha: Sha256,
    count: u64,
    progress: Option<&'a Progress>,
}

impl<W: Write> Write for Hashing<'_, W> {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        if let Some(p) = self.progress {
            if p.cancel.load(Ordering::Relaxed) {
                return Err(io_err("Cancelled."));
            }
        }
        self.inner.write_all(data)?;
        self.sha.update(data);
        self.count += data.len() as u64;
        if let Some(p) = self.progress {
            p.done.store(self.count, Ordering::Relaxed);
        }
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

/// Stream a file or folder of any size into a numbered set of pictures.
pub fn encode_stream(path: &Path, mode: Mode, effort: Effort, progress: Option<&Progress>, out: Option<PartOut>) -> Result<Encoded, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("Can't open it: {e}"))?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
    let plan = if meta.is_dir() { Some(crate::folderpack::Plan::new(path)?) } else { None };
    let total = plan.as_ref().map(|p| p.archive_len()).unwrap_or(meta.len());
    if let Some(p) = progress {
        p.total.store(total.max(1), Ordering::Relaxed);
        p.done.store(0, Ordering::Relaxed);
    }
    // A set id that differs for every set made.
    let mut seed = Sha256::new();
    seed.update(name.as_bytes());
    seed.update(total.to_le_bytes());
    seed.update(chrono::Local::now().to_rfc3339().as_bytes());
    seed.update(std::process::id().to_le_bytes());
    let group: [u8; 16] = seed.finalize()[..16].try_into().unwrap();
    let (out, temp) = match out {
        Some(o) => (o, None),
        None => {
            let dir = std::env::temp_dir().join("zanbaq-sets").join(hex(&group));
            std::fs::create_dir_all(&dir).map_err(|e| format!("Couldn't make a temporary folder: {e}"))?;
            (PartOut { base: dir.join(format!("{name}.dataprint")), svg: false }, Some(dir))
        }
    };
    let writer = PartWriter {
        mode,
        name: name.clone(),
        folder: plan.as_ref().map(|p| p.summary),
        group,
        cap: dataprint::part_cap(mode),
        buf: Vec::new(),
        index: 0,
        out,
        files: Vec::new(),
        picture_bytes: 0,
        payload: 0,
        first: None,
    };
    // If anything fails, don't leave half a set behind in the temporary folder.
    let guard = PartsInfo { files: Vec::new(), temp: temp.clone() };
    let level = match effort {
        Effort::Fast => 6,
        Effort::Smallest => 17,
    };
    let fail = |e: std::io::Error| e.to_string();
    let mut enc = zstd::stream::Encoder::new(writer, level).map_err(fail)?;
    enc.long_distance_matching(true).map_err(fail)?;
    enc.window_log(27).map_err(fail)?;
    enc.include_checksum(false).map_err(fail)?;
    enc.multithread(crate::filepack::cores()).map_err(fail)?;
    // Small work pieces per core, so memory stays modest on huge inputs.
    enc.set_parameter(zstd::stream::raw::CParameter::JobSize(16 << 20)).map_err(fail)?;
    let mut hashing = Hashing { inner: enc, sha: Sha256::new(), count: 0, progress };
    match &plan {
        Some(plan) => plan.write_to(&mut hashing)?,
        None => {
            let mut f = std::fs::File::open(path).map_err(|e| format!("Couldn't read it: {e}"))?;
            let n = std::io::copy(&mut f, &mut hashing).map_err(fail)?;
            if n != meta.len() {
                return Err("The file changed while it was being read; try again.".into());
            }
        }
    }
    let Hashing { inner, sha, count, .. } = hashing;
    let sha: [u8; 32] = sha.finalize().into();
    let mut writer = inner.finish().map_err(fail)?;
    let parts = writer.index as u32 + 1;
    writer.emit(Some((parts, count, sha))).map_err(fail)?;
    let (w, stream, png, text) = writer.first.take().ok_or("Couldn't make the pictures.")?;
    std::mem::forget(guard);
    Ok(Encoded {
        mode,
        width: w,
        height: w,
        stream,
        png,
        method: Method::Packed(crate::filepack::Codec::Zstd, 0),
        effort,
        original: count,
        payload: writer.payload,
        sha256: sha,
        folder: writer.folder,
        picture_bytes: writer.picture_bytes,
        parts: Some(PartsInfo { files: std::mem::take(&mut writer.files), temp }),
        preview_of: None,
        packed: Vec::new(),
        name,
        text,
        encrypted: None,
    })
}

/// Save a set made in the temporary folder to `out` (PNG copies, or SVGs
/// holding each exact PNG shown `k` times bigger).
pub fn save_set(enc: &Encoded, out: &PartOut, k: usize, progress: Option<&Progress>) -> Result<Vec<PathBuf>, String> {
    let parts = enc.parts.as_ref().ok_or("This isn't a picture set.")?;
    if let Some(p) = progress {
        p.total.store(parts.files.len() as u64, Ordering::Relaxed);
    }
    let kind = if enc.folder.is_some() { "folder" } else { "file" };
    let sha = hex(&enc.sha256);
    let mut saved = Vec::new();
    for (i, f) in parts.files.iter().enumerate() {
        let dest = out.path(i);
        if out.svg {
            let png = std::fs::read(f).map_err(|e| format!("Couldn't read {}: {e}", f.display()))?;
            let width = png.get(16..20).map(|b| u32::from_be_bytes(b.try_into().unwrap()) as usize).unwrap_or(1);
            let (set, part, last) = tags(f).ok_or("A picture of the set is damaged.")?;
            let what = format!("Part {} of a set holding {}", part + 1, kind);
            let extra = format!(" set=\"{set}\" part=\"{}\" last=\"{}\"", part + 1, last as u8);
            let svg = dataprint::svg_wrap(&png, width, k, &enc.name, enc.mode, &what, kind, &sha, &extra);
            std::fs::write(&dest, svg).map_err(|e| format!("Couldn't save {}: {e}", dest.display()))?;
        } else {
            std::fs::copy(f, &dest).map_err(|e| format!("Couldn't save {}: {e}", dest.display()))?;
        }
        saved.push(dest);
        if let Some(p) = progress {
            p.done.store(i as u64 + 1, Ordering::Relaxed);
        }
    }
    Ok(saved)
}

// ---------------------------------------------------------------- reading

struct PartHeader {
    group: [u8; 16],
    folder: bool,
    last: bool,
    index: u32,
    count: u32,
    original: u64,
    sha: [u8; 32],
    name: String,
    data: std::ops::Range<usize>,
    crc: u32,
}

fn parse(stream: &[u8]) -> Result<PartHeader, String> {
    let bad = || "This picture of a set is damaged.".to_string();
    if stream.len() < FIXED || &stream[..4] != dataprint::MAGIC || stream[4] != PART_VERSION {
        return Err(bad());
    }
    let u32_at = |i: usize| u32::from_le_bytes(stream[i..i + 4].try_into().unwrap());
    let u64_at = |i: usize| u64::from_le_bytes(stream[i..i + 8].try_into().unwrap());
    let name_len = u16::from_le_bytes(stream[84..86].try_into().unwrap()) as usize;
    let start = FIXED + name_len;
    let len = u64_at(40);
    if len > stream.len() as u64 || start + len as usize > stream.len() {
        return Err(bad());
    }
    Ok(PartHeader {
        group: stream[8..24].try_into().unwrap(),
        folder: stream[6] & 1 == 1,
        last: stream[6] & 2 == 2,
        index: u32_at(24),
        count: u32_at(28),
        original: u64_at(32),
        sha: stream[48..80].try_into().unwrap(),
        name: String::from_utf8_lossy(&stream[FIXED..start]).into_owned(),
        data: start..start + len as usize,
        crc: u32_at(80),
    })
}

/// A whole set, found from one of its pictures.
pub struct PartSet {
    pub name: String,
    pub folder: bool,
    pub original: u64,
    pub sha256: [u8; 32],
    pub count: usize,
    pub mode: Mode,
    pub files: Vec<PathBuf>,
    group: [u8; 16],
}

/// A picture's set id, part number and last-part flag, read quickly.
fn tags(path: &Path) -> Option<(String, usize, bool)> {
    let ext = path.extension()?.to_string_lossy().to_ascii_lowercase();
    if ext == "png" {
        let f = std::fs::File::open(path).ok()?;
        let reader = png::Decoder::new(std::io::BufReader::new(f)).read_info().ok()?;
        let text = |k: &str| reader.info().uncompressed_latin1_text.iter().find(|t| t.keyword == k).map(|t| t.text.clone());
        Some((text(KEY_GROUP)?, text(KEY_PART)?.parse::<usize>().ok()?.checked_sub(1)?, text(KEY_LAST)? == "1"))
    } else if ext == "svg" {
        let mut head = vec![0u8; 4096];
        let n = std::fs::File::open(path).ok()?.read(&mut head).ok()?;
        let text = String::from_utf8_lossy(&head[..n]).into_owned();
        let attr = |k: &str| {
            let key = format!(" {k}=\"");
            let at = text.find(&key)? + key.len();
            Some(text[at..at + text[at..].find('"')?].to_string())
        };
        Some((attr("set")?, attr("part")?.parse::<usize>().ok()?.checked_sub(1)?, attr("last")? == "1"))
    } else {
        None
    }
}

/// Find the rest of the set `stream` (a part's data) belongs to, next to `path`.
pub fn find_set(path: &Path, stream: &[u8], mode: Mode) -> Result<PartSet, String> {
    let me = parse(stream)?;
    let id = hex(&me.group);
    let dir = path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut found: std::collections::BTreeMap<usize, (PathBuf, bool)> = std::collections::BTreeMap::new();
    found.insert(me.index as usize, (path.to_path_buf(), me.last));
    for entry in std::fs::read_dir(dir).map_err(|e| format!("Couldn't look in {}: {e}", dir.display()))?.flatten() {
        let p = entry.path();
        if let Some((g, i, last)) = tags(&p) {
            if g == id {
                found.entry(i).or_insert((p, last));
            }
        }
    }
    let (_, (last_path, _)) = found
        .iter()
        .find(|(_, (_, last))| *last)
        .ok_or_else(|| format!("The last picture of this set is missing. Put all the pictures of {} in the same folder.", me.name))?;
    let (last_stream, _, _) = dataprint::picture_stream(&dataprint::load_picture(last_path)?)?;
    let last = parse(&last_stream)?;
    if last.group != me.group || !last.last || last.count == 0 {
        return Err("This picture set is damaged.".into());
    }
    let count = last.count as usize;
    let missing: Vec<String> = (0..count).filter(|i| !found.contains_key(i)).map(|i| (i + 1).to_string()).collect();
    if !missing.is_empty() {
        return Err(format!(
            "Pictures {} of {count} are missing. Put all the pictures of {} in the same folder.",
            missing.join(", "),
            me.name
        ));
    }
    Ok(PartSet {
        name: std::path::Path::new(&me.name)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| "recovered-file".into()),
        folder: me.folder,
        original: last.original,
        sha256: last.sha,
        count,
        mode,
        files: (0..count).map(|i| found[&i].0.clone()).collect(),
        group: me.group,
    })
}

/// Reads the compressed stream of a set, one picture at a time.
struct PartReader<'a> {
    set: &'a PartSet,
    next: usize,
    chunk: Vec<u8>,
    pos: usize,
}

impl Read for PartReader<'_> {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        while self.pos == self.chunk.len() {
            if self.next == self.set.count {
                return Ok(0);
            }
            let path = &self.set.files[self.next];
            let which = |e: String| io_err(format!("Picture {} of the set ({}): {e}", self.next + 1, path.display()));
            let png = dataprint::load_picture(path).map_err(which)?;
            let (stream, _, _) = dataprint::picture_stream(&png).map_err(which)?;
            drop(png);
            let h = parse(&stream).map_err(which)?;
            if h.group != self.set.group || h.index as usize != self.next {
                return Err(io_err(format!("{} doesn't belong in this place of the set.", path.display())));
            }
            let data = &stream[h.data.clone()];
            if crc32fast::hash(data) != h.crc {
                return Err(io_err(format!("Picture {} of the set is damaged: its checksum doesn't match.", self.next + 1)));
            }
            self.chunk = data.to_vec();
            self.pos = 0;
            self.next += 1;
        }
        let n = out.len().min(self.chunk.len() - self.pos);
        out[..n].copy_from_slice(&self.chunk[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

/// Passes bytes on while hashing and counting them (and reporting progress).
struct HashRead<'a, R: Read> {
    inner: R,
    sha: Sha256,
    count: u64,
    progress: Option<&'a Progress>,
}

impl<R: Read> Read for HashRead<'_, R> {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if let Some(p) = self.progress {
            if p.cancel.load(Ordering::Relaxed) {
                return Err(io_err("Cancelled."));
            }
        }
        let n = self.inner.read(out)?;
        self.sha.update(&out[..n]);
        self.count += n as u64;
        if let Some(p) = self.progress {
            p.done.store(self.count, Ordering::Relaxed);
        }
        Ok(n)
    }
}

impl PartSet {
    /// Rebuild the file (or folder) at `dest`, streaming, and check its size
    /// and SHA-256. On failure nothing half-made is left behind.
    pub fn restore(&self, dest: &Path, merge: bool, progress: Option<&Progress>) -> Result<Option<crate::folderpack::Summary>, String> {
        if let Some(p) = progress {
            p.total.store(self.original.max(1), Ordering::Relaxed);
            p.done.store(0, Ordering::Relaxed);
        }
        let reader = PartReader { set: self, next: 0, chunk: Vec::new(), pos: 0 };
        let mut dec = zstd::stream::Decoder::new(reader).map_err(|e| e.to_string())?;
        dec.window_log_max(31).map_err(|e| e.to_string())?;
        let mut hr = HashRead { inner: dec, sha: Sha256::new(), count: 0, progress };
        let fresh = !dest.exists();
        let result = if self.folder {
            crate::folderpack::restore_from(&mut hr, dest, merge).map(Some)
        } else if dest.exists() && !merge {
            return Err(format!("{} already exists.", dest.display()));
        } else {
            let mut copy = || -> Result<(), String> {
                let mut f = std::fs::File::create(dest).map_err(|e| format!("Couldn't write {}: {e}", dest.display()))?;
                std::io::copy(&mut hr, &mut f).map_err(|e| e.to_string())?;
                Ok(())
            };
            copy().map(|_| None)
        };
        let check = result.and_then(|r| {
            let digest: [u8; 32] = hr.sha.clone().finalize().into();
            if hr.count != self.original {
                Err("The recovered data has the wrong size, so it was refused.".to_string())
            } else if digest != self.sha256 {
                Err("The recovered data's SHA-256 doesn't match, so it was refused.".to_string())
            } else {
                Ok(r)
            }
        });
        if check.is_err() && fresh {
            if self.folder {
                let _ = std::fs::remove_dir_all(dest);
            } else {
                let _ = std::fs::remove_file(dest);
            }
        }
        check
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sets_round_trip() {
        let base = std::env::temp_dir().join(format!("zanbaq-parts-test-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        // Random data larger than one Mint duo picture (1 bit a pixel, 32 MB).
        let mut x = 0x2545_F491_4F6C_DD1Du64;
        let data: Vec<u8> = (0..40_000_000u64)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x >> 24) as u8
            })
            .collect();
        let src = base.join("big.bin");
        std::fs::write(&src, &data).unwrap();
        for (mode, svg) in [(Mode::Mint, false), (Mode::Binary, true)] {
            let out = PartOut { base: base.join(format!("pics-{}", mode.id())), svg };
            let enc = dataprint::encode_to(&src, mode, Effort::Fast, None, Some(out)).unwrap();
            let files = enc.parts.as_ref().unwrap().files.clone();
            assert!(files.len() >= 2, "{mode:?} should need several pictures");
            // Open from a middle picture: the set is found.
            let dataprint::Opened::Parts(set) = dataprint::open(&files[files.len() / 2]).unwrap() else { panic!("not a set") };
            assert_eq!(set.count, files.len());
            let back = base.join(format!("back-{}", mode.id()));
            set.restore(&back, false, None).unwrap();
            assert_eq!(std::fs::read(&back).unwrap(), data);
            // A missing picture is reported.
            let moved = files[1].with_extension("hidden");
            std::fs::rename(&files[1], &moved).unwrap();
            assert!(dataprint::open(&files[0]).is_err());
            std::fs::rename(&moved, &files[1]).unwrap();
        }
        std::fs::remove_dir_all(&base).ok();
    }
}
