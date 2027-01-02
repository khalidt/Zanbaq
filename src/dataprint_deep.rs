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

//! Deep Dataprint: Zanbaq's multi-channel encoding for big files, folders
//! and apps, in ONE picture.
//!
//! A standard PNG with four 16-bit channels (red, green, blue, alpha), so
//! every pixel holds 8 bytes of the packed file: 2.7× fewer pixels than an
//! 8-bit colour picture and 32× fewer than a 2-bit one. One 16384 × 16384
//! picture (a size ordinary viewers open) holds 2 GB.
//!
//! How it is made, with memory use that doesn't grow with the file:
//! 1. Stream the file (or the folder's archive) through Zstandard with
//!    long-range matching on all cores into a temporary file, hashing the
//!    original (SHA-256) and the packed data (CRC-32) on the way.
//! 2. Normalise: the picture is square with sides in steps of 64 pixels;
//!    after the data comes a smooth gradient band that compresses to
//!    almost nothing.
//! 3. Write the PNG straight to disk, row by row: data rows are stored as
//!    they are (they can't shrink further), only the band is compressed.
//!
//! Recovering reads the picture row by row and streams it back through the
//! decompressor into the file or folder, then checks size, CRC and SHA-256.
//!
//! Header in the first pixels (version 6): "ZNBQ", 6, method, flags (bit 0
//! folder), 0, original size u64, packed size u64, SHA-256 [32], CRC-32 u32,
//! name length u16, name.

use crate::dna::Progress;
use crate::dataprint::{Effort, MAGIC};
use crate::filepack::{Codec, Method};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

pub const DEEP_VERSION: u8 = 6;
const BYTES_PER_PIXEL: usize = 8;
const STEP: usize = 64;

/// What was made.
pub struct DeepInfo {
    pub side: usize,
    pub original: u64,
    pub packed: u64,
    pub picture_bytes: u64,
    pub folder: Option<crate::folderpack::Summary>,
}

fn io_err(msg: impl Into<String>) -> std::io::Error {
    std::io::Error::other(msg.into())
}

fn adler(state: &mut (u32, u32), data: &[u8]) {
    let (mut a, mut b) = *state;
    for chunk in data.chunks(5552) {
        for &x in chunk {
            a += x as u32;
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    *state = (a, b);
}

/// Counts and CRCs what passes through.
struct Counting<W: Write> {
    inner: W,
    count: u64,
    crc: crc32fast::Hasher,
}

impl<W: Write> Write for Counting<W> {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.inner.write_all(data)?;
        self.crc.update(data);
        self.count += data.len() as u64;
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

/// Hashes the original as it is read, reporting progress (first half).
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
            p.done.store(self.count, Ordering::Relaxed);
        }
        self.inner.write_all(data)?;
        self.sha.update(data);
        self.count += data.len() as u64;
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

/// Writes IDAT chunks of about 1 MB as the zlib stream is produced.
struct Idat<W: Write> {
    out: W,
    buf: Vec<u8>,
    written: u64,
}

impl<W: Write> Idat<W> {
    fn push(&mut self, data: &[u8]) -> std::io::Result<()> {
        self.buf.extend_from_slice(data);
        if self.buf.len() >= 1 << 20 {
            self.flush_chunk()?;
        }
        Ok(())
    }

    fn flush_chunk(&mut self) -> std::io::Result<()> {
        if self.buf.is_empty() {
            return Ok(());
        }
        chunk(&mut self.out, b"IDAT", &self.buf)?;
        self.written += self.buf.len() as u64 + 12;
        self.buf.clear();
        Ok(())
    }
}

fn chunk(out: &mut impl Write, kind: &[u8; 4], body: &[u8]) -> std::io::Result<()> {
    out.write_all(&(body.len() as u32).to_be_bytes())?;
    let mut crc = crc32fast::Hasher::new();
    crc.update(kind);
    crc.update(body);
    out.write_all(kind)?;
    out.write_all(body)?;
    out.write_all(&crc.finalize().to_be_bytes())
}

/// Stored deflate blocks for the data rows (they can't shrink further).
struct Stored<'a, W: Write> {
    idat: &'a mut Idat<W>,
    block: Vec<u8>,
    adler: (u32, u32),
}

impl<W: Write> Stored<'_, W> {
    fn push(&mut self, mut data: &[u8]) -> std::io::Result<()> {
        adler(&mut self.adler, data);
        while !data.is_empty() {
            let n = (65535 - self.block.len()).min(data.len());
            self.block.extend_from_slice(&data[..n]);
            data = &data[n..];
            if self.block.len() == 65535 {
                self.emit()?;
            }
        }
        Ok(())
    }

    fn emit(&mut self) -> std::io::Result<()> {
        if self.block.is_empty() {
            return Ok(());
        }
        let n = self.block.len() as u16;
        let mut head = vec![0u8];
        head.extend_from_slice(&n.to_le_bytes());
        head.extend_from_slice(&(!n).to_le_bytes());
        self.idat.push(&head)?;
        let block = std::mem::take(&mut self.block);
        self.idat.push(&block)?;
        self.block = block;
        self.block.clear();
        Ok(())
    }
}

/// The smooth band after the data: one row, the same for every row.
fn band_row(side: usize) -> Vec<u8> {
    let mut row = Vec::with_capacity(side * BYTES_PER_PIXEL);
    for x in 0..side {
        let t = (x * 65535 / (side - 1).max(1)) as u16;
        for v in [t / 2 + 16384, 24576u16, 65535 - t / 2 - 8192, 65535] {
            row.extend_from_slice(&v.to_be_bytes());
        }
    }
    row
}

fn side_for(bytes: u64) -> usize {
    let px = bytes.div_ceil(BYTES_PER_PIXEL as u64).max(1);
    ((px as f64).sqrt().ceil() as usize).max(1).div_ceil(STEP) * STEP
}

/// The picture Deep Dataprint shows: drawn into the top `bits` of each 16-bit
/// channel (1-8; 4 looks clean, 3 a little grainy), with the data below.
pub struct Visual {
    pub bits: u32,
    pub art: crate::render::Art,
}

pub const KEY_BITS: &str = "Zanbaq-Deep-Dataprint-Bits";

/// How Deep Dataprint looks: how many top bits of each channel draw the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DeepLook {
    /// The Digitalprint drawn cleanly (4 bits): about a third bigger.
    #[default]
    Sharp,
    /// The Digitalprint with a little grain (3 bits): about a quarter bigger.
    Light,
    /// Data only: the smallest picture, which looks like fine static.
    Data,
}

impl DeepLook {
    pub const ALL: [DeepLook; 3] = [DeepLook::Sharp, DeepLook::Light, DeepLook::Data];

    pub fn bits(self) -> u32 {
        match self {
            DeepLook::Sharp => 4,
            DeepLook::Light => 3,
            DeepLook::Data => 0,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            DeepLook::Sharp => "sharp",
            DeepLook::Light => "light",
            DeepLook::Data => "data",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            DeepLook::Sharp => "Digitalprint, sharp",
            DeepLook::Light => "Digitalprint, light",
            DeepLook::Data => "Data only",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            DeepLook::Sharp => "Shows the item's Digitalprint clearly; about a third bigger than data only.",
            DeepLook::Light => "Shows the Digitalprint with a fine grain; about a quarter bigger than data only.",
            DeepLook::Data => "The smallest picture; it looks like fine static.",
        }
    }

    pub fn from_name(s: &str) -> Option<DeepLook> {
        match s.trim().to_ascii_lowercase().as_str() {
            "sharp" | "vivid" | "digitalprint" => Some(DeepLook::Sharp),
            "light" | "balanced" | "grain" => Some(DeepLook::Light),
            "data" | "none" | "static" | "plain" => Some(DeepLook::Data),
            _ => None,
        }
    }
}

/// A ready picture (e.g. a Dataprint look) as what Deep Dataprint shows.
pub fn image_visual(art: crate::render::Art, look: DeepLook) -> Option<Visual> {
    (look != DeepLook::Data).then_some(Visual { bits: look.bits(), art })
}

/// The picture for a Deep Dataprint file: the item's Digitalprint in `style`.
pub fn digitalprint_visual(a: &crate::dna::Analysis, style: crate::styles::Style, look: DeepLook) -> Option<Visual> {
    if look == DeepLook::Data {
        return None;
    }
    let art = crate::looks::draw(a, 2048, style, crate::looks::Backdrop::Original, crate::looks::Tone::Color, None);
    Some(Visual { bits: look.bits(), art })
}

/// Hands out the packed data `n` bits at a time (zeros after the end).
struct BitSource {
    acc: u64,
    n: u32,
    buf: Vec<u8>,
    pos: usize,
    len: usize,
    eof: bool,
}

impl BitSource {
    fn take(&mut self, n: u32, src: &mut impl Read) -> std::io::Result<u32> {
        while self.n < n {
            if self.pos == self.len {
                if self.eof {
                    break;
                }
                self.len = src.read(&mut self.buf)?;
                self.pos = 0;
                if self.len == 0 {
                    self.eof = true;
                    break;
                }
            }
            self.acc = (self.acc << 8) | self.buf[self.pos] as u64;
            self.pos += 1;
            self.n += 8;
        }
        if self.n >= n {
            self.n -= n;
            Ok(((self.acc >> self.n) & ((1u64 << n) - 1)) as u32)
        } else {
            // The last few bits, padded with zeros.
            let v = ((self.acc << (n - self.n)) & ((1u64 << n) - 1)) as u32;
            self.n = 0;
            Ok(v)
        }
    }
}

/// A 4 × 4 ordered-dither pattern, values in [0, 1).
const BAYER: [f32; 16] = [
    0.5 / 16.0, 8.5 / 16.0, 2.5 / 16.0, 10.5 / 16.0,
    12.5 / 16.0, 4.5 / 16.0, 14.5 / 16.0, 6.5 / 16.0,
    3.5 / 16.0, 11.5 / 16.0, 1.5 / 16.0, 9.5 / 16.0,
    15.5 / 16.0, 7.5 / 16.0, 13.5 / 16.0, 5.5 / 16.0,
];

/// Draws rows of the picture (scaled smoothly to the picture's size).
struct Painter<'a> {
    art: &'a crate::render::Art,
    xs: Vec<(usize, usize, f32)>,
    side: usize,
}

impl<'a> Painter<'a> {
    fn new(v: &'a Visual, side: usize) -> Painter<'a> {
        let s = v.art.size.max(1);
        let xs = (0..side)
            .map(|x| {
                let f = ((x as f32 + 0.5) * s as f32 / side as f32 - 0.5).clamp(0.0, (s - 1) as f32);
                let x0 = f as usize;
                (x0, (x0 + 1).min(s - 1), f - x0 as f32)
            })
            .collect();
        Painter { art: &v.art, xs, side }
    }

    /// One row: picture in the top `vb` bits, data (if any) below.
    fn row(&self, y: usize, vb: u32, line: &mut [u8], mut data: Option<(&mut BitSource, &mut dyn Read)>) -> std::io::Result<()> {
        let s = self.art.size.max(1);
        let f = ((y as f32 + 0.5) * s as f32 / self.side as f32 - 0.5).clamp(0.0, (s - 1) as f32);
        let (y0, y1, wy) = (f as usize, (f as usize + 1).min(s - 1), f - (f as usize) as f32);
        let px = &self.art.rgba;
        let n = 16 - vb;
        let top_max = (1u32 << vb) - 1;
        for (x, &(x0, x1, wx)) in self.xs.iter().enumerate() {
            let at = |xx: usize, yy: usize, c: usize| px[(yy * s + xx) * 4 + c] as f32;
            for c in 0..4 {
                let top = if c == 3 {
                    top_max
                } else {
                    let v = (at(x0, y0, c) * (1.0 - wx) + at(x1, y0, c) * wx) * (1.0 - wy) + (at(x0, y1, c) * (1.0 - wx) + at(x1, y1, c) * wx) * wy;
                    // Ordered dithering between neighbouring levels hides the
                    // steps of the few levels; the data below adds half a
                    // level on average, so aim half a level lower.
                    let t = v / 255.0 * top_max as f32;
                    let d = BAYER[(y % 4) * 4 + (x % 4)];
                    ((t - 0.5 + d).floor().max(0.0) as u32).min(top_max)
                };
                let d = match &mut data {
                    Some((bits, src)) => bits.take(n, src)?,
                    None => 0,
                };
                let sample = ((top << n) | d) as u16;
                line[x * 8 + c * 2..x * 8 + c * 2 + 2].copy_from_slice(&sample.to_be_bytes());
            }
        }
        Ok(())
    }
}

/// Removes a temporary file when dropped.
struct TempFile(PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Pack a file, folder or app of any size into one Deep Dataprint picture at `out`.
/// With `seal`, the data (header and packed item) is encrypted, streaming.
pub fn encode(path: &Path, effort: Effort, out: &Path, progress: Option<&Progress>, visual: Option<&Visual>, seal: Option<&crate::seal::Spec>) -> Result<DeepInfo, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("Can't open it: {e}"))?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
    let plan = if meta.is_dir() { Some(crate::folderpack::Plan::new(path)?) } else { None };
    let total = plan.as_ref().map(|p| p.archive_len()).unwrap_or(meta.len());
    if let Some(p) = progress {
        p.total.store((total * 2).max(1), Ordering::Relaxed);
        p.done.store(0, Ordering::Relaxed);
    }
    let dir = out.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let stem = out.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let packed_tmp = TempFile(dir.join(format!(".{stem}.packing")));
    let png_tmp = TempFile(dir.join(format!(".{stem}.writing")));
    let fail = |e: std::io::Error| e.to_string();

    // 1. Pack into a temporary file, hashing on the way.
    let file = File::create(&packed_tmp.0).map_err(|e| format!("Couldn't write next to {}: {e}", out.display()))?;
    let counting = Counting { inner: BufWriter::with_capacity(1 << 20, file), count: 0, crc: crc32fast::Hasher::new() };
    let level = match effort {
        Effort::Fast => 6,
        Effort::Smallest => 17,
    };
    let mut enc = zstd::stream::Encoder::new(counting, level).map_err(fail)?;
    enc.long_distance_matching(true).map_err(fail)?;
    enc.window_log(27).map_err(fail)?;
    enc.include_checksum(false).map_err(fail)?;
    enc.multithread(crate::filepack::cores()).map_err(fail)?;
    enc.set_parameter(zstd::stream::raw::CParameter::JobSize(16 << 20)).map_err(fail)?;
    let mut hashing = Hashing { inner: enc, sha: Sha256::new(), count: 0, progress };
    match &plan {
        Some(plan) => plan.write_to(&mut hashing)?,
        None => {
            let mut f = File::open(path).map_err(|e| format!("Couldn't read it: {e}"))?;
            let n = std::io::copy(&mut f, &mut hashing).map_err(fail)?;
            if n != meta.len() {
                return Err("The file changed while it was being read; try again.".into());
            }
        }
    }
    let Hashing { inner, sha, count: original, .. } = hashing;
    let sha: [u8; 32] = sha.finalize().into();
    let mut counting = inner.finish().map_err(fail)?;
    counting.flush().map_err(fail)?;
    let (packed, crc) = (counting.count, counting.crc.clone().finalize());
    drop(counting);

    // 2. The header, and the picture's size.
    let name_b = name.as_bytes();
    let name_b = &name_b[..name_b.len().min(1024)];
    let mut header = Vec::with_capacity(64 + name_b.len());
    header.extend_from_slice(MAGIC);
    header.push(DEEP_VERSION);
    header.push(Method::Packed(Codec::Zstd, 0).to_u8());
    header.push(plan.is_some() as u8);
    header.push(0);
    header.extend_from_slice(&original.to_le_bytes());
    header.extend_from_slice(&packed.to_le_bytes());
    header.extend_from_slice(&sha);
    header.extend_from_slice(&crc.to_le_bytes());
    header.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
    header.extend_from_slice(name_b);
    let plain_len = header.len() as u64 + packed;
    let sealing = match seal {
        Some(spec) => Some(crate::seal::Header::new(spec, plain_len)?),
        None => None,
    };
    let data_len = sealing.as_ref().map(|(h, _)| h.sealed_len()).unwrap_or(plain_len);
    // With a picture, the top `vb` bits of every 16-bit sample show it and the
    // other 16 − vb bits hold data.
    let vb = visual.map(|v| v.bits).unwrap_or(0).min(8);
    let data_bits_px = 4 * (16 - vb) as u64;
    let side = side_for((data_len * 8).div_ceil(data_bits_px) * BYTES_PER_PIXEL as u64);
    // A picture needs some room to be seen, even for a small file.
    let side = if vb > 0 { side.max(512) } else { side };
    let row = side * BYTES_PER_PIXEL;

    // 3. Write the PNG, row by row.
    let file = File::create(&png_tmp.0).map_err(|e| format!("Couldn't write {}: {e}", out.display()))?;
    let mut w = BufWriter::with_capacity(1 << 20, file);
    w.write_all(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]).map_err(fail)?;
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(side as u32).to_be_bytes());
    ihdr.extend_from_slice(&(side as u32).to_be_bytes());
    ihdr.extend_from_slice(&[16, 6, 0, 0, 0]);
    chunk(&mut w, b"IHDR", &ihdr).map_err(fail)?;
    let hex: String = sha.iter().map(|b| format!("{b:02x}")).collect();
    let kind = if plan.is_some() { "folder" } else { "file" };
    // An encrypted picture says nothing about the item on the outside.
    let text: Vec<(&str, String)> = match (&sealing, seal) {
        (Some(_), Some(spec)) => vec![
            (crate::dataprint::KEY_DATAPRINT, DEEP_VERSION.to_string()),
            (crate::dataprint::KEY_MODE, "deep".to_string()),
            (crate::dataprint::KEY_KIND, "encrypted".to_string()),
            (crate::dataprint::KEY_ENCRYPTED, spec.cipher.id().to_string()),
            (crate::export::KEY_CREATED, chrono::Local::now().to_rfc3339()),
            (crate::export::KEY_VERSION, env!("CARGO_PKG_VERSION").to_string()),
            ("Software", format!("Zanbaq v{} · Deep Dataprint", env!("CARGO_PKG_VERSION"))),
            (KEY_BITS, vb.to_string()),
        ],
        _ => vec![
            (crate::dataprint::KEY_DATAPRINT, DEEP_VERSION.to_string()),
            (crate::dataprint::KEY_MODE, "deep".to_string()),
            (crate::dataprint::KEY_KIND, kind.to_string()),
            (crate::export::KEY_ALGO, "SHA-256".to_string()),
            (crate::export::KEY_HASH, hex.clone()),
            (crate::export::KEY_SHA256, hex),
            (crate::export::KEY_CREATED, chrono::Local::now().to_rfc3339()),
            (crate::export::KEY_VERSION, env!("CARGO_PKG_VERSION").to_string()),
            ("Software", format!("Zanbaq v{} · Deep Dataprint", env!("CARGO_PKG_VERSION"))),
            (KEY_BITS, vb.to_string()),
        ],
    };
    for (k, v) in text {
        let mut body = k.as_bytes().to_vec();
        body.push(0);
        body.extend(v.bytes());
        chunk(&mut w, b"tEXt", &body).map_err(fail)?;
    }
    let mut itxt = crate::export::KEY_NAME.as_bytes().to_vec();
    itxt.extend_from_slice(&[0, 0, 0, 0, 0]);
    itxt.extend_from_slice(if sealing.is_some() { crate::dataprint::SEALED_NAME.as_bytes() } else { name.as_bytes() });
    chunk(&mut w, b"iTXt", &itxt).map_err(fail)?;

    let mut idat = Idat { out: w, buf: Vec::with_capacity(1 << 20), written: 0 };
    idat.push(&[0x78, 0x01]).map_err(fail)?;
    let band = band_row(side);
    let data_rows = if vb == 0 {
        (data_len as usize).div_ceil(row)
    } else {
        ((data_len * 8).div_ceil(side as u64 * data_bits_px) as usize).min(side)
    };
    let painter = visual.map(|v| Painter::new(v, side));
    let mut stored = Stored { idat: &mut idat, block: Vec::with_capacity(65535), adler: (1, 0) };
    let plain = std::io::Read::chain(&header[..], BufReader::with_capacity(1 << 20, File::open(&packed_tmp.0).map_err(fail)?));
    let mut source: Box<dyn Read + '_> = match &sealing {
        Some((h, key)) => Box::new(crate::seal::Sealer::new(plain, h, key)),
        None => Box::new(plain),
    };
    let mut bits = BitSource { acc: 0, n: 0, buf: vec![0u8; 1 << 16], pos: 0, len: 0, eof: false };
    let mut line = vec![0u8; row];
    for y in 0..data_rows {
        if let Some(p) = &painter {
            p.row(y, vb, &mut line, Some((&mut bits, &mut source))).map_err(fail)?;
        } else {
            let mut got = 0;
            while got < row {
                let n = source.read(&mut line[got..]).map_err(fail)?;
                if n == 0 {
                    break;
                }
                got += n;
            }
            // The rest of the last data row: the band's colours.
            line[got..].copy_from_slice(&band[got..]);
        }
        stored.push(&[0]).map_err(fail)?;
        stored.push(&line).map_err(fail)?;
        if let Some(p) = progress {
            if p.cancel.load(Ordering::Relaxed) {
                return Err("Cancelled.".into());
            }
            p.done.store(original + original * (y as u64 + 1) / data_rows as u64, Ordering::Relaxed);
        }
    }
    stored.emit().map_err(fail)?;
    // The band: first row as it is, the rest "same as above" (all zeros).
    let band_rows = side - data_rows;
    let mut adl = stored.adler;
    if band_rows > 0 {
        let mut raw = Vec::with_capacity(band_rows * (row + 1));
        if let Some(p) = &painter {
            // The rest of the picture: just the drawing ("Up" filtered, so
            // its smooth rows compress well).
            let mut prev = vec![0u8; row];
            let mut cur = vec![0u8; row];
            for (i, y) in (data_rows..side).enumerate() {
                p.row(y, vb, &mut cur, None).map_err(fail)?;
                if i == 0 {
                    raw.push(0);
                    raw.extend_from_slice(&cur);
                } else {
                    raw.push(2);
                    raw.extend(cur.iter().zip(&prev).map(|(c, p)| c.wrapping_sub(*p)));
                }
                std::mem::swap(&mut prev, &mut cur);
            }
        } else {
            raw.push(0);
            raw.extend_from_slice(&band);
            for _ in 1..band_rows {
                raw.push(2);
                raw.resize(raw.len() + row, 0);
            }
        }
        adler(&mut adl, &raw);
        idat.push(&miniz_oxide::deflate::compress_to_vec(&raw, 6)).map_err(fail)?;
    } else {
        idat.push(&[1, 0, 0, 0xFF, 0xFF]).map_err(fail)?;
    }
    idat.push(&((adl.1 << 16) | adl.0).to_be_bytes()).map_err(fail)?;
    idat.flush_chunk().map_err(fail)?;
    let mut w = idat.out;
    chunk(&mut w, b"IEND", &[]).map_err(fail)?;
    w.flush().map_err(fail)?;
    drop(w);
    std::fs::rename(&png_tmp.0, out).map_err(|e| format!("Couldn't save {}: {e}", out.display()))?;
    let picture_bytes = std::fs::metadata(out).map(|m| m.len()).unwrap_or(0);
    Ok(DeepInfo { side, original, packed, picture_bytes, folder: plan.map(|p| p.summary) })
}

// ---------------------------------------------------------------- reading

/// Is this a Deep Dataprint picture? (A 16-bit RGBA PNG.)
pub fn is_deep(path: &Path) -> bool {
    let mut head = [0u8; 29];
    File::open(path).and_then(|mut f| f.read_exact(&mut head)).is_ok() && head.starts_with(b"\x89PNG") && &head[12..16] == b"IHDR" && head[24] == 16 && head[25] == 6
}

/// Reads a PNG's pixel rows as one stream of bytes.
struct Rows<R: std::io::BufRead + std::io::Seek> {
    reader: png::Reader<R>,
    row: Vec<u8>,
    pos: usize,
    done: bool,
}

impl<R: std::io::BufRead + std::io::Seek> Read for Rows<R> {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        while self.pos == self.row.len() {
            if self.done {
                return Ok(0);
            }
            match self.reader.next_row().map_err(|_| io_err("The picture is damaged and can't be read, so it can't be recovered."))? {
                Some(r) => {
                    self.row.clear();
                    self.row.extend_from_slice(r.data());
                    self.pos = 0;
                }
                None => self.done = true,
            }
        }
        let n = out.len().min(self.row.len() - self.pos);
        out[..n].copy_from_slice(&self.row[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

fn open_rows(path: &Path) -> Result<Rows<BufReader<File>>, String> {
    let f = File::open(path).map_err(|e| format!("Couldn't read {}: {e}", path.display()))?;
    let mut dec = png::Decoder::new(BufReader::with_capacity(1 << 20, f));
    dec.set_transformations(png::Transformations::IDENTITY);
    dec.set_limits(png::Limits { bytes: usize::MAX });
    let reader = dec.read_info().map_err(|e| format!("This isn't a readable PNG picture ({e})."))?;
    Ok(Rows { reader, row: Vec::new(), pos: 0, done: false })
}

/// A Deep Dataprint picture, opened (its header read).
pub struct DeepFile {
    pub path: PathBuf,
    pub name: String,
    pub folder: bool,
    pub original: u64,
    pub packed: u64,
    pub sha256: [u8; 32],
    pub side: usize,
    /// Top bits of each channel used by the picture (0 = data only).
    pub picture_bits: u32,
    crc: u32,
    method: Method,
    /// Set when the picture is encrypted: its envelope and the unlocked key.
    seal: Option<(crate::seal::Header, crate::seal::FileKey)>,
    pub encrypted: Option<crate::seal::Cipher>,
}

/// Is this Deep Dataprint encrypted? (Read from its outside.)
#[cfg_attr(not(test), allow(dead_code))]
pub fn is_encrypted(path: &Path) -> bool {
    open_rows(path)
        .map(|rows| rows.reader.info().uncompressed_latin1_text.iter().any(|t| t.keyword == crate::dataprint::KEY_KIND && t.text == "encrypted"))
        .unwrap_or(false)
}

/// Turns the raw 16-bit samples back into data: the low 16 − vb bits of each.
struct Unpack<R: Read> {
    inner: R,
    vb: u32,
    acc: u64,
    n: u32,
    raw: Vec<u8>,
    odd: Option<u8>,
    out: Vec<u8>,
    pos: usize,
}

impl<R: Read> Unpack<R> {
    fn new(inner: R, vb: u32) -> Unpack<R> {
        Unpack { inner, vb, acc: 0, n: 0, raw: vec![0u8; 1 << 16], odd: None, out: Vec::with_capacity(1 << 16), pos: 0 }
    }

    /// Decode the next chunk of samples into `out`; false at the end.
    fn refill(&mut self) -> std::io::Result<bool> {
        let keep = 16 - self.vb;
        let mask = (1u64 << keep) - 1;
        self.out.clear();
        self.pos = 0;
        while self.out.is_empty() {
            let mut start = 0;
            if let Some(b) = self.odd.take() {
                self.raw[0] = b;
                start = 1;
            }
            let got = self.inner.read(&mut self.raw[start..])?;
            if got == 0 {
                return Ok(false);
            }
            let total = start + got;
            let whole = total / 2 * 2;
            if whole < total {
                self.odd = Some(self.raw[total - 1]);
            }
            for pair in self.raw[..whole].chunks_exact(2) {
                let sample = u16::from_be_bytes([pair[0], pair[1]]) as u64;
                self.acc = (self.acc << keep) | (sample & mask);
                self.n += keep;
                while self.n >= 8 {
                    self.n -= 8;
                    self.out.push((self.acc >> self.n) as u8);
                }
            }
        }
        Ok(true)
    }
}

impl<R: Read> Read for Unpack<R> {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if self.vb == 0 {
            return self.inner.read(out);
        }
        if self.pos == self.out.len() && !self.refill()? {
            return Ok(0);
        }
        let n = out.len().min(self.out.len() - self.pos);
        out[..n].copy_from_slice(&self.out[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

fn read_header(r: &mut impl Read) -> Result<(String, bool, u64, u64, [u8; 32], u32, Method), String> {
    let bad = || "This picture doesn't hold a file, or it was changed (resized, re-coloured or saved as JPEG).".to_string();
    let mut h = [0u8; 62];
    r.read_exact(&mut h).map_err(|_| bad())?;
    if &h[..4] != MAGIC || h[4] != DEEP_VERSION {
        return Err(bad());
    }
    let method = Method::from_u8(h[5]).ok_or_else(bad)?;
    let original = u64::from_le_bytes(h[8..16].try_into().unwrap());
    let packed = u64::from_le_bytes(h[16..24].try_into().unwrap());
    let sha: [u8; 32] = h[24..56].try_into().unwrap();
    let crc = u32::from_le_bytes(h[56..60].try_into().unwrap());
    let nlen = u16::from_le_bytes(h[60..62].try_into().unwrap()) as usize;
    let mut name = vec![0u8; nlen];
    r.read_exact(&mut name).map_err(|_| bad())?;
    let name = String::from_utf8_lossy(&name).into_owned();
    let name = Path::new(&name)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "recovered-file".into());
    Ok((name, h[6] & 1 == 1, original, packed, sha, crc, method))
}

/// Passes bytes on while hashing them and reporting progress.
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
            p.done.store(self.count, Ordering::Relaxed);
        }
        let n = self.inner.read(out)?;
        self.sha.update(&out[..n]);
        self.count += n as u64;
        Ok(n)
    }
}

/// CRCs what is read.
struct CrcRead<R: Read> {
    inner: R,
    crc: crc32fast::Hasher,
}

impl<R: Read> Read for CrcRead<R> {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(out)?;
        self.crc.update(&out[..n]);
        Ok(n)
    }
}

impl DeepFile {
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn open(path: &Path) -> Result<DeepFile, String> {
        DeepFile::open_with(path, &crate::seal::Unlock::default())
    }

    pub fn open_with(path: &Path, unlock: &crate::seal::Unlock) -> Result<DeepFile, String> {
        let rows = open_rows(path)?;
        let side = rows.reader.info().width as usize;
        let stated = rows.reader.info().uncompressed_latin1_text.iter().find(|t| t.keyword == KEY_BITS).and_then(|t| t.text.trim().parse::<u32>().ok());
        drop(rows);
        // How many top bits the picture uses: as written inside, else the
        // first that brings the header back.
        let mut tries: Vec<u32> = stated.into_iter().filter(|b| *b <= 8).collect();
        tries.extend([0, 4, 3, 2, 5, 6, 1]);
        let mut found = None;
        let mut last = String::new();
        for vb in tries {
            let mut unpack = Unpack::new(open_rows(path)?, vb);
            let mut magic = [0u8; 4];
            if unpack.read_exact(&mut magic).is_err() {
                continue;
            }
            let mut r = std::io::Read::chain(&magic[..], unpack);
            if crate::seal::is_sealed(&magic) {
                let h = match crate::seal::Header::read(&mut r) {
                    Ok(h) => h,
                    Err(e) => {
                        last = e;
                        continue;
                    }
                };
                // The right layout: from here, a missing key or password is the answer.
                let key = h.unlock(unlock)?;
                let mut op = crate::seal::Opener::new(r, &h, &key);
                match read_header(&mut op) {
                    Ok(hd) => {
                        let c = h.cipher;
                        found = Some((vb, hd, Some((h, key)), Some(c)));
                        break;
                    }
                    Err(e) => last = e,
                }
                continue;
            }
            match read_header(&mut r) {
                Ok(h) => {
                    found = Some((vb, h, None, None));
                    break;
                }
                Err(e) => last = e,
            }
        }
        let (picture_bits, (name, folder, original, packed, sha256, crc, method), seal, encrypted) = found.ok_or(last)?;
        if method != Method::Packed(Codec::Zstd, 0) {
            return Err("This picture was made by a newer Zanbaq.".into());
        }
        Ok(DeepFile { path: path.to_path_buf(), name, folder, original, packed, sha256, side, picture_bits, crc, method, seal, encrypted })
    }

    /// Rebuild the file or folder at `dest`, streaming, and check it. On
    /// failure nothing half-made is left behind.
    pub fn restore(&self, dest: &Path, merge: bool, progress: Option<&Progress>) -> Result<Option<crate::folderpack::Summary>, String> {
        if let Some(p) = progress {
            p.total.store(self.original.max(1), Ordering::Relaxed);
            p.done.store(0, Ordering::Relaxed);
        }
        let _ = self.method;
        let unpack = Unpack::new(open_rows(&self.path)?, self.picture_bits);
        let mut rows: Box<dyn Read> = match &self.seal {
            Some((h, key)) => {
                let mut r = unpack;
                crate::seal::Header::read(&mut r)?;
                Box::new(crate::seal::Opener::new(r, h, key))
            }
            None => Box::new(unpack),
        };
        read_header(&mut rows)?;
        let crc_read = CrcRead { inner: (&mut rows).take(self.packed), crc: crc32fast::Hasher::new() };
        let mut dec = zstd::stream::Decoder::new(crc_read).map_err(|e| e.to_string())?;
        dec.window_log_max(31).map_err(|e| e.to_string())?;
        let mut hr = HashRead { inner: dec, sha: Sha256::new(), count: 0, progress };
        let fresh = !dest.exists();
        if !fresh && !merge {
            return Err(format!("{} already exists.", dest.display()));
        }
        let result = if self.folder {
            crate::folderpack::restore_from(&mut hr, dest, merge).map(Some)
        } else {
            (|| -> Result<(), String> {
                let mut f = BufWriter::with_capacity(1 << 20, File::create(dest).map_err(|e| format!("Couldn't write {}: {e}", dest.display()))?);
                std::io::copy(&mut hr, &mut f).map_err(|e| e.to_string())?;
                f.flush().map_err(|e| e.to_string())
            })()
            .map(|_| None)
        };
        let check = result.and_then(|r| {
            let digest: [u8; 32] = hr.sha.clone().finalize().into();
            let crc_ok = {
                let crc_read = hr.inner.get_mut().get_mut();
                // Anything the decompressor didn't need still counts for the CRC.
                let _ = std::io::copy(&mut crc_read.inner, &mut std::io::sink());
                crc_read.crc.clone().finalize() == self.crc
            };
            if !crc_ok {
                Err("The picture is damaged: its checksum doesn't match, so the file can't be trusted.".to_string())
            } else if hr.count != self.original {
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
    fn deep_round_trip() {
        let base = std::env::temp_dir().join(format!("zanbaq-deep-test-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        let mut data: Vec<u8> = (0..3_000_000)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x >> 24) as u8
            })
            .collect();
        data.extend((0..2_000_000u32).flat_map(|i| format!("{i}\n").into_bytes()));
        let src = base.join("mixed.bin");
        std::fs::write(&src, &data).unwrap();
        let pic = base.join("mixed.dna.png");
        let info = encode(&src, Effort::Fast, &pic, None, None, None).unwrap();
        assert_eq!(info.side % 64, 0);
        assert!(is_deep(&pic));
        let deep = DeepFile::open(&pic).unwrap();
        assert_eq!(deep.original, data.len() as u64);
        let back = base.join("back.bin");
        deep.restore(&back, false, None).unwrap();
        assert_eq!(std::fs::read(&back).unwrap(), data);
        // A changed pixel is caught.
        let mut bytes = std::fs::read(&pic).unwrap();
        let mid = bytes.len() / 2;
        bytes[mid] ^= 0x40;
        let bad = base.join("bad.dna.png");
        std::fs::write(&bad, &bytes).unwrap();
        let r = DeepFile::open(&bad).and_then(|d| d.restore(&base.join("bad.bin"), false, None));
        assert!(r.is_err());
        assert!(!base.join("bad.bin").exists());
        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn encrypted_deep_round_trip() {
        let base = std::env::temp_dir().join(format!("zanbaq-deep-sealed-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        let data: Vec<u8> = (0..300_000u32).flat_map(|i| format!("{i},").into_bytes()).collect();
        let src = base.join("table.csv");
        std::fs::write(&src, &data).unwrap();
        let friend = crate::keys::SecretKey::generate("Friend");
        let spec = crate::seal::Spec { cipher: crate::seal::Cipher::Aes256Gcm, password: None, recipients: vec![friend.public.clone()] };
        for vb in [0u32, 4] {
            let pic = base.join(format!("t{vb}.png"));
            let visual = (vb > 0).then(|| Visual { bits: vb, art: crate::render::Art { size: 64, rgba: vec![200u8; 64 * 64 * 4] } });
            encode(&src, Effort::Fast, &pic, None, visual.as_ref(), Some(&spec)).unwrap();
            assert!(is_encrypted(&pic));
            assert!(DeepFile::open(&pic).is_err());
            let deep = DeepFile::open_with(&pic, &crate::seal::Unlock { password: None, keys: std::slice::from_ref(&friend) }).unwrap();
            assert_eq!(deep.name, "table.csv");
            let back = base.join(format!("back{vb}.csv"));
            deep.restore(&back, false, None).unwrap();
            assert_eq!(std::fs::read(&back).unwrap(), data);
        }
        std::fs::remove_dir_all(&base).ok();
    }
}
