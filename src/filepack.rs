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

//! Packing for Dataprint: an optional reversible normalisation of the bytes,
//! then lossless compression.
//!
//! Chosen from a benchmark of 13 kinds of files (text, code, JSON, PDF, WAV,
//! BMP, JPEG, PNG, programs, random data):
//! * **Fast** (default): Zstandard, level 19 for files up to 2 MB, level 12
//!   with long-range matching on all cores above that (plus Brotli for files
//!   up to 512 KB, where it is better on text and still quick). Several times
//!   faster than the v1.12 packing and smaller.
//! * **Smallest**: Zstandard 19, xz (LZMA2) and Brotli 11 race on separate
//!   cores and the smallest wins. Slower, about 5-15% smaller again.
//! * Delta normalisation (stride 1-4 bytes) is used first when a quick test on
//!   a sample shows it helps: audio, raw pictures and tables of numbers.
//! * A file that doesn't shrink (zip, jpg, mp4…) is stored as is.
//!
//! Older pictures used deflate, delta + deflate or Burrows–Wheeler + deflate;
//! those are still unpacked.

use crate::dna::Progress;
use std::io::{Read, Write};
use std::sync::atomic::Ordering;

/// How hard to work on the size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Effort {
    #[default]
    Fast,
    Smallest,
}

impl Effort {
    pub const ALL: [Effort; 2] = [Effort::Fast, Effort::Smallest];

    pub fn id(self) -> &'static str {
        match self {
            Effort::Fast => "fast",
            Effort::Smallest => "smallest",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Effort::Fast => "Fast",
            Effort::Smallest => "Smallest",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Effort::Fast => "Zstandard compression: a fraction of a second for most files, and small pictures.",
            Effort::Smallest => "Zstandard, xz and Brotli race on separate cores and the smallest wins: slower, a little smaller.",
        }
    }

    pub fn from_name(s: &str) -> Option<Effort> {
        match s.trim().to_ascii_lowercase().as_str() {
            "fast" | "quick" | "default" => Some(Effort::Fast),
            "smallest" | "small" | "best" | "max" => Some(Effort::Smallest),
            _ => None,
        }
    }
}

/// The compressor used (kept in the picture's header).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    Zstd,
    Brotli,
    Xz,
}

/// How the file's bytes were prepared before being laid out as pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// Kept as is (already-compressed files).
    Store,
    /// Deflate (pictures made before v1.13).
    Deflate,
    /// Delta with a stride of n bytes, then deflate (before v1.13).
    Delta(u8),
    /// Burrows–Wheeler + move-to-front, then deflate (v1.12).
    Bwt,
    /// A modern compressor, after delta with a stride of n bytes (0 = none).
    Packed(Codec, u8),
}

impl Method {
    pub fn label(self) -> &'static str {
        use Codec::*;
        match self {
            Method::Store => "stored as is (the file was already compact)",
            Method::Deflate => "deflate compression",
            Method::Delta(1) => "delta normalisation + deflate",
            Method::Delta(2) => "16-bit delta normalisation + deflate",
            Method::Delta(3) => "RGB delta normalisation + deflate",
            Method::Delta(_) => "32-bit delta normalisation + deflate",
            Method::Bwt => "Burrows-Wheeler normalisation + deflate",
            Method::Packed(Zstd, 0) => "Zstandard compression",
            Method::Packed(Zstd, 1) => "delta normalisation + Zstandard",
            Method::Packed(Zstd, 2) => "16-bit delta normalisation + Zstandard",
            Method::Packed(Zstd, 3) => "RGB delta normalisation + Zstandard",
            Method::Packed(Zstd, _) => "32-bit delta normalisation + Zstandard",
            Method::Packed(Xz, 0) => "xz (LZMA2) compression",
            Method::Packed(Xz, 1) => "delta normalisation + xz (LZMA2)",
            Method::Packed(Xz, 2) => "16-bit delta normalisation + xz (LZMA2)",
            Method::Packed(Xz, 3) => "RGB delta normalisation + xz (LZMA2)",
            Method::Packed(Xz, _) => "32-bit delta normalisation + xz (LZMA2)",
            Method::Packed(Brotli, 0) => "Brotli compression",
            Method::Packed(Brotli, 1) => "delta normalisation + Brotli",
            Method::Packed(Brotli, 2) => "16-bit delta normalisation + Brotli",
            Method::Packed(Brotli, 3) => "RGB delta normalisation + Brotli",
            Method::Packed(Brotli, _) => "32-bit delta normalisation + Brotli",
        }
    }

    pub fn to_u8(self) -> u8 {
        match self {
            Method::Store => 0,
            Method::Deflate => 1,
            // 2..=5: delta with a stride of 1..=4.
            Method::Delta(n) => 1 + n,
            Method::Bwt => 6,
            Method::Packed(Codec::Zstd, d) => 0x10 + d,
            Method::Packed(Codec::Brotli, d) => 0x20 + d,
            Method::Packed(Codec::Xz, d) => 0x30 + d,
        }
    }

    pub fn from_u8(v: u8) -> Option<Method> {
        let (hi, d) = (v & 0xF0, v & 0x0F);
        match v {
            0 => Some(Method::Store),
            1 => Some(Method::Deflate),
            2..=5 => Some(Method::Delta(v - 1)),
            6 => Some(Method::Bwt),
            _ if d <= 4 && hi == 0x10 => Some(Method::Packed(Codec::Zstd, d)),
            _ if d <= 4 && hi == 0x20 => Some(Method::Packed(Codec::Brotli, d)),
            _ if d <= 4 && hi == 0x30 => Some(Method::Packed(Codec::Xz, d)),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------- delta

fn delta(data: &[u8], n: usize) -> Vec<u8> {
    (0..data.len()).map(|i| if i >= n { data[i].wrapping_sub(data[i - n]) } else { data[i] }).collect()
}

fn undelta(data: &mut [u8], n: usize) {
    for i in n..data.len() {
        data[i] = data[i].wrapping_add(data[i - n]);
    }
}

// ---------------------------------------------------------------- codecs

pub(crate) fn cores() -> u32 {
    std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(4).clamp(1, 16)
}

fn zstd(data: &[u8], level: i32, long: bool) -> Option<Vec<u8>> {
    let mut e = zstd::stream::Encoder::new(Vec::with_capacity(data.len() / 3), level).ok()?;
    e.include_checksum(false).ok()?;
    e.include_contentsize(false).ok()?;
    e.set_pledged_src_size(Some(data.len() as u64)).ok()?;
    if long {
        e.long_distance_matching(true).ok()?;
        e.window_log(27).ok()?;
    }
    if data.len() > 1 << 20 {
        e.multithread(cores()).ok()?;
    }
    e.write_all(data).ok()?;
    e.finish().ok()
}

fn xz(data: &[u8]) -> Option<Vec<u8>> {
    let mut e = xz2::write::XzEncoder::new(Vec::with_capacity(data.len() / 3), 9);
    e.write_all(data).ok()?;
    e.finish().ok()
}

fn brotli(data: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(data.len() / 3);
    {
        let mut w = brotli::CompressorWriter::new(&mut out, 1 << 16, 11, 24);
        w.write_all(data).ok()?;
    }
    Some(out)
}

/// Read a whole stream, refusing anything longer than `limit`.
fn read_limited(r: impl Read, limit: usize) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(limit);
    r.take(limit as u64 + 1).read_to_end(&mut out).map_err(|_| BAD.to_string())?;
    if out.len() > limit {
        return Err(BAD.into());
    }
    Ok(out)
}

const BAD: &str = "The picture's data couldn't be unpacked.";

fn unpack_codec(codec: Codec, payload: &[u8], original: usize) -> Result<Vec<u8>, String> {
    match codec {
        Codec::Zstd => {
            let mut d = zstd::stream::Decoder::new(payload).map_err(|_| BAD.to_string())?;
            d.window_log_max(31).map_err(|_| BAD.to_string())?;
            read_limited(d, original)
        }
        Codec::Xz => read_limited(xz2::read::XzDecoder::new(payload), original),
        Codec::Brotli => read_limited(brotli::Decompressor::new(payload, 1 << 16), original),
    }
}

// ---------------------------------------------------------------- choose

/// The delta stride (0 = none) that helps this data, judged on a 1 MB sample
/// with fast Zstandard; it must save at least 2% to be used.
fn best_delta(data: &[u8]) -> u8 {
    let mid = data.len() / 2;
    let sample = &data[mid.saturating_sub(512 << 10)..(mid + (512 << 10)).min(data.len())];
    if sample.len() < 4096 {
        return 0;
    }
    let size = |d: u8| {
        let s = if d == 0 { sample.to_vec() } else { delta(sample, d as usize) };
        zstd::bulk::compress(&s, 3).map(|v| v.len()).unwrap_or(usize::MAX)
    };
    let plain = size(0);
    let (d, best) = (1..=4u8).map(|d| (d, size(d))).min_by_key(|x| x.1).unwrap();
    if (best as f64) < plain as f64 * 0.98 {
        d
    } else {
        0
    }
}

/// The packed version of `data` and how it was made.
///
/// Every candidate runs on its own core and the smallest wins, so the time is
/// that of the slowest one. When delta normalisation looks useful on a sample,
/// the file is packed both with and without it, because a sample can mislead.
pub fn pack(data: &[u8], effort: Effort, progress: Option<&Progress>) -> (Method, Vec<u8>) {
    let tick = |n: u64| {
        if let Some(p) = progress {
            p.done.store(n, Ordering::Relaxed);
        }
    };
    let d = best_delta(data);
    tick(3);
    let deltaed = (d > 0).then(|| delta(data, d as usize));
    let mut inputs: Vec<(u8, &[u8])> = vec![(0, data)];
    if let Some(v) = &deltaed {
        inputs.push((d, v));
    }
    let small = data.len() <= 512 << 10;
    let mut jobs: Vec<(Codec, u8, &[u8])> = Vec::new();
    for &(d, input) in &inputs {
        match effort {
            Effort::Fast => {
                jobs.push((Codec::Zstd, d, input));
                // Brotli is much better on small text and still quick there.
                if small {
                    jobs.push((Codec::Brotli, d, input));
                }
            }
            Effort::Smallest => {
                jobs.push((Codec::Zstd, d, input));
                jobs.push((Codec::Xz, d, input));
                if data.len() <= 4 << 20 {
                    jobs.push((Codec::Brotli, d, input));
                }
            }
        }
    }
    let run = |codec: Codec, input: &[u8]| -> Option<Vec<u8>> {
        match (codec, effort) {
            (Codec::Zstd, Effort::Fast) if input.len() <= 2 << 20 => zstd(input, 19, false),
            (Codec::Zstd, Effort::Fast) => zstd(input, 12, true),
            (Codec::Zstd, Effort::Smallest) => zstd(input, if input.len() <= 64 << 20 { 19 } else { 17 }, true),
            (Codec::Xz, _) => xz(input),
            (Codec::Brotli, _) => brotli(input),
        }
    };
    let results: Vec<(Codec, u8, Vec<u8>)> = std::thread::scope(|s| {
        let handles: Vec<_> = jobs.iter().map(|&(c, d, input)| (c, d, s.spawn(move || run(c, input)))).collect();
        handles.into_iter().filter_map(|(c, d, h)| h.join().ok().flatten().map(|v| (c, d, v))).collect()
    });
    tick(8);
    match results.into_iter().min_by_key(|(_, _, v)| v.len()) {
        Some((codec, d, v)) if v.len() < data.len() => (Method::Packed(codec, d), v),
        _ => (Method::Store, data.to_vec()),
    }
}

/// Undo `pack` (and the packings of older versions).
pub fn unpack(method: Method, payload: &[u8], original: usize) -> Result<Vec<u8>, String> {
    let inflate = |p: &[u8]| miniz_oxide::inflate::decompress_to_vec_with_limit(p, original.max(1)).map_err(|_| BAD.to_string());
    match method {
        Method::Store => Ok(payload.to_vec()),
        Method::Deflate => inflate(payload),
        Method::Delta(n) => {
            let mut d = inflate(payload)?;
            undelta(&mut d, n as usize);
            Ok(d)
        }
        Method::Bwt => unpack_bwt(payload, original),
        Method::Packed(codec, n) => {
            let mut d = unpack_codec(codec, payload, original)?;
            if n > 0 {
                undelta(&mut d, n as usize);
            }
            Ok(d)
        }
    }
}

// ---------------------------------------------------------------- v1.12 BWT (reading only)

const BWT_BLOCK: usize = 1 << 20;

fn ibwt(last: &[u8], primary: usize) -> Result<Vec<u8>, String> {
    let n = last.len();
    if n == 0 {
        return Ok(Vec::new());
    }
    if primary >= n {
        return Err(BAD.into());
    }
    let mut start = [0usize; 256];
    for &c in last {
        start[c as usize] += 1;
    }
    let mut sum = 0;
    for s in start.iter_mut() {
        let c = *s;
        *s = sum;
        sum += c;
    }
    let lf: Vec<usize> = last
        .iter()
        .map(|&c| {
            let v = start[c as usize];
            start[c as usize] += 1;
            v
        })
        .collect();
    let mut out = vec![0u8; n];
    let mut p = primary;
    for i in (0..n).rev() {
        out[i] = last[p];
        p = lf[p];
    }
    Ok(out)
}

fn unmtf(data: &[u8]) -> Vec<u8> {
    let mut order: Vec<u8> = (0..=255).collect();
    data.iter()
        .map(|&i| {
            let b = order.remove(i as usize);
            order.insert(0, b);
            b
        })
        .collect()
}

fn unpack_bwt(payload: &[u8], original: usize) -> Result<Vec<u8>, String> {
    let bad = || BAD.to_string();
    let u32_at = |i: usize| -> Result<u32, String> { payload.get(i..i + 4).map(|s| u32::from_le_bytes(s.try_into().unwrap())).ok_or_else(bad) };
    let count = u32_at(0)? as usize;
    if count > original / BWT_BLOCK + 2 {
        return Err(bad());
    }
    let mut blocks = Vec::with_capacity(count);
    for i in 0..count {
        blocks.push((u32_at(4 + i * 8)? as usize, u32_at(8 + i * 8)? as usize));
    }
    let body = payload.get(4 + count * 8..).ok_or_else(bad)?;
    let body = unmtf(&miniz_oxide::inflate::decompress_to_vec_with_limit(body, original.max(1)).map_err(|_| bad())?);
    let mut out = Vec::with_capacity(original);
    let mut at = 0;
    for (len, primary) in blocks {
        out.extend_from_slice(&ibwt(body.get(at..at + len).ok_or_else(bad)?, primary)?);
        at += len;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packing_round_trips() {
        let wave: Vec<u8> = (0..300_000u32).flat_map(|i| (((i as f32 / 20.0).sin() * 9000.0) as i16).to_le_bytes()).collect();
        let cases: Vec<Vec<u8>> = vec![
            vec![],
            vec![9],
            vec![0u8; 70_000],
            b"abcabcabc".repeat(5000),
            wave,
            (0..3_000_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect(),
        ];
        for data in cases {
            for e in Effort::ALL {
                let (m, p) = pack(&data, e, None);
                assert_eq!(Method::from_u8(m.to_u8()), Some(m));
                assert_eq!(unpack(m, &p, data.len()).unwrap(), data, "{m:?}");
            }
        }
    }
}
