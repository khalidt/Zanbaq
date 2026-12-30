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

//! Drawing the DNA Digitalprint picture.
//!
//! The picture is a round emblem made of layers, from the outside in:
//! * Bit ring   – all 256 bits of the SHA-256 hash as bright/dim ticks.
//! * DNA ring   – the same hash as 128 coloured bases (A, C, G, T) with their
//!                complementary strand. These two rings encode the whole hash,
//!                so two different hashes can never give the same picture.
//! * Spectrum   – how often each of the 256 byte values occurs.
//! * Wave ring  – how "busy" each of 128 slices of the content is.
//! * Ridges     – a whorl of ridges whose shape comes from the hash and
//!                whose ridge thickness follows the content.
//! * Core       – a rosette whose petals and colours come from the hash.

use crate::dna::{bases_of, Algo, Analysis, Progress, PROFILE_LEN};
use crate::styles::Style;
use std::sync::atomic::Ordering;
use sha2::{Digest, Sha256};
use std::f32::consts::TAU;

pub const ART_SIZE: usize = 1024;
pub const THUMB_SIZE: usize = 128;

/// Fixed colours for the four bases, so the legend is always the same.
pub const BASE_COLORS: [[f32; 3]; 4] = [
    [0.29, 0.87, 0.50], // A green
    [0.38, 0.65, 0.98], // C blue
    [0.98, 0.75, 0.14], // G amber
    [0.97, 0.44, 0.44], // T red
];

#[derive(Clone)]
pub struct Art {
    pub size: usize,
    pub rgba: Vec<u8>,
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        // splitmix64
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}

pub(crate) struct Warp {
    pub(crate) amp: f32,
    pub(crate) n: f32,
    pub(crate) phase: f32,
    pub(crate) rf: f32,
}

pub(crate) struct Params {
    pub(crate) palette: [[f32; 3]; 3],
    pub(crate) bg: [f32; 3],
    pub(crate) face: [f32; 3],
    pub(crate) petals: f32,
    pub(crate) petal_phase: f32,
    pub(crate) freq: f32,
    pub(crate) spiral: f32,
    pub(crate) center: (f32, f32),
    pub(crate) warps: Vec<Warp>,
    pub(crate) color_m: f32,
    pub(crate) color_phase: f32,
    pub(crate) bases: Vec<u8>,
    pub(crate) bits: Vec<bool>,
    pub(crate) profile: Vec<f32>,
    pub(crate) histogram: Vec<f32>,
    /// The hash bytes themselves (used by the other visual styles).
    pub(crate) bytes: Vec<u8>,
    /// Extra hash-derived numbers in 0..1 for the other visual styles.
    pub(crate) extra: Vec<f32>,
    /// A real QR code holding "DNA:<hash type>:<hash>" (dark modules, row by row).
    pub(crate) qr: Vec<bool>,
    pub(crate) qr_width: usize,
    /// "Zanbaq" as a text mask (width, height, coverage), for the QR card.
    pub(crate) title: (usize, usize, Vec<u8>),
    /// Shapes for the geometry styles, worked out once per picture.
    pub(crate) geo: crate::styles7::Geo,
    /// Shapes for the lily styles.
    pub(crate) lily: std::sync::OnceLock<crate::styles8::LilyGeo>,
    /// Shapes for the Poly lily style.
    pub(crate) poly: std::sync::OnceLock<crate::styles9::PolyGeo>,
    /// Shapes for the X-ray lily style.
    pub(crate) xray: std::sync::OnceLock<crate::styles10::XrayGeo>,
    /// The item's size in bytes (the lilies' petal count comes from it).
    pub(crate) size: u64,
}

impl Params {
    pub(crate) fn geo(&self) -> &crate::styles7::Geo {
        &self.geo
    }

    pub(crate) fn xray(&self) -> &crate::styles10::XrayGeo {
        self.xray.get_or_init(|| crate::styles10::geo(&self.bytes, self.bits.len().max(1)))
    }

    pub(crate) fn poly(&self) -> &crate::styles9::PolyGeo {
        self.poly.get_or_init(|| crate::styles9::geo(&self.bytes, self.bits.len().max(1)))
    }

    pub(crate) fn lily(&self) -> &crate::styles8::LilyGeo {
        self.lily.get_or_init(|| crate::styles8::geo(&self.bytes, &self.bits, &self.profile, self.size))
    }
}

pub fn hsv(h: f32, s: f32, v: f32) -> [f32; 3] {
    let h = (h.rem_euclid(360.0)) / 60.0;
    let c = v * s;
    let x = c * (1.0 - ((h % 2.0) - 1.0).abs());
    let (r, g, b) = match h as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [r + m, g + m, b + m]
}

pub(crate) fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

pub(crate) fn scale(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

pub(crate) fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(crate) fn params(a: &Analysis) -> Params {
    // Art settings come from a second hash of the identity, so every bit of
    // the identity influences every setting.
    let mut h = Sha256::new();
    h.update(b"zanbaq/art/v1");
    // SHA-256 keeps the exact look it had in v1.0.0; other algorithms add their name.
    if a.algo != Algo::Sha256 {
        h.update(a.algo.label().as_bytes());
    }
    h.update(&a.digest);
    let seed: [u8; 32] = h.finalize().into();
    let mut rng = Rng(u64::from_le_bytes(seed[0..8].try_into().unwrap())
        ^ u64::from_le_bytes(seed[8..16].try_into().unwrap()).rotate_left(17)
        ^ u64::from_le_bytes(seed[16..24].try_into().unwrap()).rotate_left(31)
        ^ u64::from_le_bytes(seed[24..32].try_into().unwrap()).rotate_left(47));

    let h0 = rng.range(0.0, 360.0);
    let schemes: [[f32; 3]; 5] = [
        [0.0, 35.0, 70.0],
        [0.0, 120.0, 240.0],
        [0.0, 150.0, 210.0],
        [0.0, 180.0, 40.0],
        [0.0, -50.0, 60.0],
    ];
    let scheme = schemes[(rng.next() % schemes.len() as u64) as usize];
    let s = rng.range(0.55, 0.85);
    let palette = [
        hsv(h0 + scheme[0], s, 1.0),
        hsv(h0 + scheme[1], s * 0.95, 0.95),
        hsv(h0 + scheme[2], s * 0.9, 0.98),
    ];

    let warps = (0..5)
        .map(|i| Warp {
            amp: rng.range(0.004, 0.022) / (1.0 + i as f32 * 0.35),
            n: (1 + (rng.next() % 7)) as f32,
            phase: rng.range(0.0, TAU),
            rf: rng.range(-9.0, 9.0),
        })
        .collect();

    let bits: Vec<bool> = a.digest.iter().flat_map(|b| (0..8).map(move |j| (b >> (7 - j)) & 1 == 1)).collect();

    // Strong error correction leaves room for the small DNA badge in the middle.
    let qr = qrcode::QrCode::with_error_correction_level(
        format!("DNA:{}:{}", a.algo.label(), a.hex()),
        qrcode::EcLevel::H,
    )
    .ok();

    let mut profile = a.profile.clone();
    profile.resize(PROFILE_LEN, 0.0);
    let geo = crate::styles7::geo(&a.digest, &bits, &profile);
    let mut histogram = a.histogram.clone();
    histogram.resize(256, 0.0);

    Params {
        palette,
        bg: hsv(h0, 0.35, 0.075),
        face: hsv(h0, 0.45, 0.13),
        petals: (5 + rng.next() % 8) as f32,
        petal_phase: rng.range(0.0, TAU),
        freq: rng.range(30.0, 42.0),
        spiral: (rng.next() % 5) as f32 - 2.0,
        center: (rng.range(-0.06, 0.06), rng.range(-0.06, 0.06)),
        warps,
        color_m: (1 + rng.next() % 4) as f32,
        color_phase: rng.range(0.0, TAU),
        bases: bases_of(&a.digest),
        bits,
        profile,
        histogram,
        bytes: a.digest.clone(),
        // Drawn last so the Classic style keeps exactly the look it always had.
        extra: (0..16).map(|_| rng.f()).collect(),
        qr: qr.as_ref().map(|q| q.to_colors().into_iter().map(|c| c == qrcode::Color::Dark).collect()).unwrap_or_default(),
        qr_width: qr.as_ref().map(|q| q.width()).unwrap_or(0),
        title: crate::label::text_mask("Zanbaq", 120.0),
        geo,
        lily: std::sync::OnceLock::new(),
        poly: std::sync::OnceLock::new(),
        xray: std::sync::OnceLock::new(),
        size: a.size,
    }
}

pub(crate) fn palette_at(p: &Params, t: f32) -> [f32; 3] {
    let t = t.rem_euclid(1.0) * 3.0;
    let i = t as usize % 3;
    let f = t - t.floor();
    let f = f * f * (3.0 - 2.0 * f);
    mix(p.palette[i], p.palette[(i + 1) % 3], f)
}

pub(crate) fn profile_at(p: &Params, t: f32) -> f32 {
    let x = t.rem_euclid(1.0) * PROFILE_LEN as f32;
    let i = x as usize % PROFILE_LEN;
    let j = (i + 1) % PROFILE_LEN;
    let f = smooth(0.0, 1.0, x - x.floor());
    p.profile[i] * (1.0 - f) + p.profile[j] * f
}

/// Colour of one point; (u, v) are in units of the emblem radius.
fn shade(p: &Params, u: f32, v: f32) -> [f32; 3] {
    let r = (u * u + v * v).sqrt();
    // Angle measured clockwise from the top, 0..1.
    let t = (u.atan2(-v) / TAU).rem_euclid(1.0);

    // Background with a soft vignette, and a slightly lighter round face.
    let mut col = scale(p.bg, 1.25 - 0.45 * r.min(1.4));
    let face = scale(p.face, 1.0 - 0.25 * r);
    col = mix(col, face, 1.0 - smooth(0.985, 0.995, r));
    if r > 1.0 {
        // Faint halo in the main colour.
        let halo = (1.0 - smooth(1.0, 1.1, r)) * 0.18;
        return mix(col, p.palette[0], halo);
    }

    // Start marker at the top, so the rings can be read in order.
    if r > 0.988 && r < 1.0 && (t < 0.004 || t > 0.996) {
        return [1.0, 1.0, 1.0];
    }

    // Bit ring: one tick per bit of the hash.
    if (0.955..0.982).contains(&r) {
        let nb = p.bits.len();
        let x = t * nb as f32;
        let local = x - x.floor();
        if local > 0.14 && local < 0.86 {
            let on = p.bits[x as usize % nb];
            return if on {
                mix(p.palette[0], [1.0, 1.0, 1.0], 0.35)
            } else {
                scale(p.face, 1.9)
            };
        }
        return col;
    }

    // DNA ring: one base per 2 bits, with the complementary strand inside.
    if (0.858..0.942).contains(&r) {
        let nb = p.bases.len();
        let x = t * nb as f32;
        let local = x - x.floor();
        let base = p.bases[x as usize % nb] as usize;
        if local > 0.09 && local < 0.91 {
            if r > 0.902 {
                let k = 0.8 + 0.2 * smooth(0.902, 0.942, r);
                return scale(BASE_COLORS[base], k);
            } else if r < 0.898 {
                return scale(BASE_COLORS[3 - base], 0.55);
            } else {
                return mix(col, [1.0, 1.0, 1.0], 0.25);
            }
        }
        return col;
    }

    // Thin guide circles.
    for (rc, w, k) in [(0.95, 0.0016, 0.35), (0.85, 0.0016, 0.35), (0.66, 0.002, 0.5), (0.155, 0.002, 0.6)] {
        if (r - rc).abs() < w {
            return mix(col, p.palette[0], k);
        }
    }

    // Wave ring: content texture per slice.
    if (0.70..0.842).contains(&r) {
        let x = t * PROFILE_LEN as f32;
        let local = x - x.floor();
        let val = p.profile[x as usize % PROFILE_LEN];
        let h = 0.01 + 0.13 * val;
        if local > 0.18 && local < 0.82 && r < 0.70 + h {
            let along = (r - 0.70) / 0.14;
            let c = mix(p.palette[1], p.palette[2], val);
            return mix(scale(c, 0.55), c, along * 1.5);
        }
        return col;
    }

    // Spectrum: 256 ticks, one per byte value.
    if (0.672..0.692).contains(&r) {
        let x = t * 256.0;
        let local = x - x.floor();
        if local > 0.2 && local < 0.8 {
            let k = p.histogram[x as usize % 256];
            return mix(col, p.palette[2], 0.12 + 0.88 * k);
        }
        return col;
    }

    // The ridges.
    if r > 0.16 && r < 0.655 {
        let x = u - p.center.0;
        let y = v - p.center.1;
        let rr = (x * x + y * y).sqrt();
        let a = y.atan2(x);
        let mut d = rr;
        for w in &p.warps {
            d += w.amp * (w.n * a + w.phase + w.rf * rr).sin() * (0.4 + rr);
        }
        let phase = d * p.freq + p.spiral * a / TAU;
        let val = 0.5 + 0.5 * (TAU * phase).cos();
        let prof = profile_at(p, t);
        let thr = 0.78 - 0.42 * prof;
        let line = smooth(thr - 0.12, thr + 0.12, val);
        let fade = smooth(0.16, 0.215, r) * (1.0 - smooth(0.60, 0.655, r));
        let ct = r * 1.4 + 0.12 * (p.color_m * t * TAU + p.color_phase).sin();
        let ridge = palette_at(p, ct);
        return mix(col, ridge, line * fade * 0.95);
    }

    // Core rosette.
    if r <= 0.16 {
        let a = t * TAU;
        let pr = 0.125 * (0.7 + 0.3 * (p.petals * a * 0.5 + p.petal_phase).cos().abs());
        if r < 0.03 {
            return mix([1.0, 1.0, 1.0], p.palette[0], r / 0.03 * 0.6);
        }
        if r < pr {
            let k = r / pr;
            let c = mix(p.palette[1], p.palette[0], k);
            let edge = 1.0 - smooth(0.85, 1.0, k) * 0.5;
            return scale(c, edge);
        }
        // Thin petal outlines.
        if r < pr + 0.006 {
            return mix(col, p.palette[2], 0.6);
        }
        return col;
    }

    col
}

/// Sizes offered for saved pictures (pixels per side).
pub const EXPORT_SIZES: [usize; 6] = [256, 512, 1024, 2048, 4096, 8192];

/// Draw the Digitalprint for an item at the given size (square).
pub fn render(a: &Analysis, size: usize) -> Art {
    render_with(a, size, None)
}

/// Like [`render`], reporting finished rows to `progress` (done / total).
pub fn render_with(a: &Analysis, size: usize, progress: Option<&Progress>) -> Art {
    render_opts(a, size, progress, false, Style::Classic)
}

/// Draw the Digitalprint in a given visual style.
#[allow(dead_code)]
pub fn render_style(a: &Analysis, size: usize, style: Style) -> Art {
    render_opts(a, size, None, false, style)
}

/// Colour and coverage of one point when the background is see-through:
/// only the round emblem (and a faint glow around it) is drawn.
fn shade_clear(p: &Params, u: f32, v: f32) -> ([f32; 3], f32) {
    let r = (u * u + v * v).sqrt();
    if r <= 0.985 {
        return (shade(p, u, v), 1.0);
    }
    let t = (u.atan2(-v) / TAU).rem_euclid(1.0);
    if r > 0.988 && r < 1.0 && (t < 0.004 || t > 0.996) {
        return ([1.0, 1.0, 1.0], 1.0);
    }
    let face_a = 1.0 - smooth(0.985, 0.995, r);
    let halo_a = if r > 1.0 { (1.0 - smooth(1.0, 1.1, r)) * 0.35 } else { 0.0 };
    let a = face_a + halo_a * (1.0 - face_a);
    if a <= 0.0 {
        return ([0.0; 3], 0.0);
    }
    let face = scale(p.face, 1.0 - 0.25 * r);
    let c = [
        (face[0] * face_a + p.palette[0][0] * halo_a * (1.0 - face_a)) / a,
        (face[1] * face_a + p.palette[0][1] * halo_a * (1.0 - face_a)) / a,
        (face[2] * face_a + p.palette[0][2] * halo_a * (1.0 - face_a)) / a,
    ];
    (c, a)
}

/// Draw the Digitalprint; with `transparent`, everything outside the emblem is see-through.
pub fn render_opts(a: &Analysis, size: usize, progress: Option<&Progress>, transparent: bool, style: Style) -> Art {
    let p = params(a);
    if let Some(pr) = progress {
        pr.total.store(size as u64, Ordering::Relaxed);
        pr.done.store(0, Ordering::Relaxed);
    }
    // Fewer samples per pixel for big pictures: their pixels are already tiny.
    let ss: usize = if size <= 1024 { 3 } else if size <= 4096 { 2 } else { 1 };
    let mut rgba = vec![0u8; size * size * 4];
    let radius = size as f32 * 0.5 * 0.9;
    let c = size as f32 * 0.5;
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(1, 16);
    let rows_per = size.div_ceil(threads);
    std::thread::scope(|s| {
        for (chunk_i, chunk) in rgba.chunks_mut(rows_per * size * 4).enumerate() {
            let p = &p;
            s.spawn(move || {
                let ss = ss;
                let y0 = chunk_i * rows_per;
                for (row_i, row) in chunk.chunks_mut(size * 4).enumerate() {
                    let y = y0 + row_i;
                    for x in 0..size {
                        // Colour is summed pre-multiplied by coverage so soft edges stay clean.
                        let mut acc = [0.0f32; 3];
                        let mut cover = 0.0f32;
                        for sy in 0..ss {
                            for sx in 0..ss {
                                let px = x as f32 + (sx as f32 + 0.5) / ss as f32;
                                let py = y as f32 + (sy as f32 + 0.5) / ss as f32;
                                let (u, v) = ((px - c) / radius, (py - c) / radius);
                                let (col, al) = match style {
                                    Style::Classic if transparent => shade_clear(p, u, v),
                                    Style::Classic => (shade(p, u, v), 1.0),
                                    other => crate::styles::sample(other, p, u, v, transparent),
                                };
                                acc[0] += col[0] * al;
                                acc[1] += col[1] * al;
                                acc[2] += col[2] * al;
                                cover += al;
                            }
                        }
                        let n = (ss * ss) as f32;
                        let o = x * 4;
                        let k = if cover > 0.0 { 1.0 / cover } else { 0.0 };
                        row[o] = (acc[0] * k * 255.0).clamp(0.0, 255.0) as u8;
                        row[o + 1] = (acc[1] * k * 255.0).clamp(0.0, 255.0) as u8;
                        row[o + 2] = (acc[2] * k * 255.0).clamp(0.0, 255.0) as u8;
                        row[o + 3] = (cover / n * 255.0).round().clamp(0.0, 255.0) as u8;
                    }
                    if let Some(pr) = progress {
                        pr.done.fetch_add(1, Ordering::Relaxed);
                    }
                }
            });
        }
    });
    Art { size, rgba }
}

/// Shrink a picture by averaging blocks of pixels.
pub fn downscale(art: &Art, size: usize) -> Art {
    let f = art.size / size;
    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let mut acc = [0u32; 4];
            for dy in 0..f {
                for dx in 0..f {
                    let i = ((y * f + dy) * art.size + (x * f + dx)) * 4;
                    for k in 0..4 {
                        acc[k] += art.rgba[i + k] as u32;
                    }
                }
            }
            let o = (y * size + x) * 4;
            for k in 0..4 {
                rgba[o + k] = (acc[k] / (f * f) as u32) as u8;
            }
        }
    }
    Art { size, rgba }
}
