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

//! Geometry styles whose shapes come from the hash and the file's content:
//!
//! * Wave mesh: a ribbon of wavy lines, tight and bright in the middle,
//!   loose and dashed outside; the waves come from the hash, their height
//!   from how busy the content is, the dashes spell the bits.
//! * Binary shapes: the hash written as rows of 0s and 1s, with outlined
//!   squares, hexagons and bars standing in for groups of bits, in a warm to
//!   cool gradient on a light page.
//! * Dot bloom: a ruffled shell of dots around a dotted sphere; lobes from the
//!   hash, ruffles from the content, bigger rim dots for the 1 bits.
//! * Mosaic: a hash-split mosaic of tiles of every size, framed by the bases.
//! * Pixel: a mirrored pixel creature grown from the hash, framed by its bits.
//! * Bubbles: one bubble per hash byte, sized by it and packed together;
//!   each shows its own 8 bits as beads.
//! * Scatter: a chart whose trend follows the content and whose points are
//!   the hash, with a rug of its bits.
//! * Circuit: a chip whose pins fan out to vias; pin count, fan-out and
//!   lengths come from the hash, and the bits ring the board.
//! * Fingerprint card: one inked fingerprint (whorl, loop, double loop or
//!   arch) with its own core, ridge flow and minutiae, and a bit barcode.
//!
//! Coordinates: x, y in -1..1 across the picture, y pointing down.

use crate::render::{mix, scale, smooth, Params, BASE_COLORS};
use crate::styles::{hash2, over, seg_dist};
use std::f32::consts::{PI, TAU};

/// Soft edge width.
const E: f32 = 0.004;

fn fill(d: f32) -> f32 {
    1.0 - smooth(-E, E, d)
}

fn stroke(d: f32, half: f32) -> f32 {
    1.0 - smooth(half - E, half + E, d.abs())
}

fn sd_box(x: f32, y: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let qx = x.abs() - hw + r;
    let qy = y.abs() - hh + r;
    (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r
}

fn sd_hex(x: f32, y: f32, r: f32) -> f32 {
    let (kx, ky, kz) = (-0.866_025_4, 0.5, 0.577_350_3);
    let (mut px, mut py) = (x.abs(), y.abs());
    let d = 2.0 * (kx * px + ky * py).min(0.0);
    px -= d * kx;
    py -= d * ky;
    px -= px.clamp(-kz * r, kz * r);
    py -= r;
    (px * px + py * py).sqrt() * py.signum()
}

/// A small deterministic generator seeded from the hash.
struct Rng(u64);

impl Rng {
    fn new(bytes: &[u8], salt: u64) -> Rng {
        let mut h = 0x9E37_79B9_7F4A_7C15u64 ^ salt.wrapping_mul(0xD6E8_FEB8_6659_FD93);
        for &b in bytes {
            h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01B3);
            h ^= h >> 29;
        }
        Rng(h)
    }
    fn next(&mut self) -> u64 {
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

/// The content profile (0..1) at t in 0..1, smoothly interpolated.
fn prof(p: &Params, t: f32) -> f32 {
    let n = p.profile.len();
    if n == 0 {
        return 0.5;
    }
    let f = (t.clamp(0.0, 1.0) * (n - 1) as f32).max(0.0);
    let i = (f as usize).min(n - 1);
    let j = (i + 1).min(n - 1);
    let k = f - i as f32;
    let k = k * k * (3.0 - 2.0 * k);
    p.profile[i] * (1.0 - k) + p.profile[j] * k
}

fn bit(p: &Params, i: usize) -> bool {
    !p.bits.is_empty() && p.bits[i % p.bits.len()]
}

fn base(p: &Params, i: usize) -> usize {
    if p.bases.is_empty() {
        0
    } else {
        p.bases[i % p.bases.len()] as usize & 3
    }
}

// ================================================================ geometry

/// Mosaic: a rosette of tiles around a centre placed by the hash.
pub(crate) struct Rosette {
    cx: f32,
    cy: f32,
    twist: f32,
    petals: f32,
    swirl: f32,
    rings: f32,
    phase: f32,
    motif: u8,
}

pub(crate) struct Bubble {
    x: f32,
    y: f32,
    r: f32,
    byte: usize,
}

pub(crate) struct Point {
    x: f32,
    y: f32,
    r: f32,
    group: usize,
    hollow: bool,
}

pub(crate) struct Trace {
    pts: [(f32, f32); 4],
    /// How the track ends: 0 via, 1 square pad, 2 small part, 3 test point.
    end: u8,
}

pub(crate) enum Tok {
    Digits(usize, u8),
    Shape(u8),
}

pub(crate) struct Placed {
    tok: Tok,
    x: f32,
    w: f32,
}

/// Shapes worked out once per picture.
pub(crate) struct Geo {
    mosaic: Rosette,
    bubbles: Vec<Bubble>,
    points: Vec<Point>,
    trend: Vec<f32>,
    spread: f32,
    // Circuit: chip half sizes, pins per side (top, right, bottom, left), parts.
    traces: Vec<Trace>,
    chip_w: f32,
    chip_h: f32,
    pins: [usize; 4],
    smalls: Vec<(f32, f32, bool)>,
    mask: [f32; 3],
    // Pixel: a square of block columns, one per 4 bits (-1: no block).
    vox_n: usize,
    vox: Vec<f32>,
    // Wave mesh: per component (omega, phase, amplitude, delta); per line (t, cos/sin of delta*t per component).
    waves: Vec<[f32; 4]>,
    lines: Vec<(f32, [(f32, f32); 3])>,
    // Binary shapes.
    rows: Vec<(f32, Vec<Placed>)>,
    unit: f32,
    // Fingerprint.
    fp_kind: u8,
    fp_core: (f32, f32),
    fp_rot: f32,
    fp_dir: f32,
    minutiae: Vec<(f32, f32, f32)>,
    ink: [f32; 3],
    // Dot bloom.
    lobes: [(f32, f32, f32); 3],
}

pub(crate) fn geo(bytes: &[u8], bits: &[bool], profile: &[f32]) -> Geo {
    let nbytes = bytes.len().max(1);
    let pf = |t: f32| -> f32 {
        if profile.is_empty() {
            return 0.5;
        }
        profile[((t.clamp(0.0, 1.0)) * (profile.len() - 1) as f32) as usize]
    };

    // ---- Mosaic: a tile rosette.
    let mut r = Rng::new(bytes, 1);
    let mosaic = Rosette {
        cx: r.range(-0.1, 0.1),
        cy: r.range(-0.1, 0.1),
        twist: r.range(0.0, 1.0),
        petals: (3 + r.next() % 6) as f32,
        swirl: r.range(-5.0, 5.0),
        rings: r.range(5.0, 11.0),
        phase: r.range(0.0, TAU),
        motif: (r.next() % 3) as u8,
    };

    // ---- Bubbles: one per byte, packed.
    let n = nbytes.min(64);
    let mut rad: Vec<f32> = (0..n).map(|i| 0.04 + 0.12 * (bytes.get(i).copied().unwrap_or(0) as f32 / 255.0).powf(0.9)).collect();
    let area: f32 = rad.iter().map(|r| PI * r * r).sum();
    let k = ((0.5 * PI * 0.8 * 0.8) / area.max(1e-4)).sqrt().clamp(0.5, 1.8);
    for r in &mut rad {
        *r *= k;
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|a, b| rad[*b].partial_cmp(&rad[*a]).unwrap_or(std::cmp::Ordering::Equal));
    let mut r = Rng::new(bytes, 2);
    let spin = r.range(0.0, TAU);
    let mut pos: Vec<(f32, f32)> = vec![(0.0, 0.0); n];
    for (k, &i) in order.iter().enumerate() {
        let rr = ((k as f32 + 0.5) / n as f32).sqrt() * 0.7;
        let a = spin + k as f32 * 2.399_963;
        pos[i] = (rr * a.cos(), rr * a.sin());
    }
    for _ in 0..240 {
        for i in 0..n {
            for j in (i + 1)..n {
                let (dx, dy) = (pos[j].0 - pos[i].0, pos[j].1 - pos[i].1);
                let d = (dx * dx + dy * dy).sqrt().max(1e-5);
                let o = rad[i] + rad[j] + 0.01 - d;
                if o > 0.0 {
                    let (ux, uy) = (dx / d * o * 0.5, dy / d * o * 0.5);
                    pos[i].0 -= ux;
                    pos[i].1 -= uy;
                    pos[j].0 += ux;
                    pos[j].1 += uy;
                }
            }
        }
        for i in 0..n {
            pos[i].0 *= 0.992;
            pos[i].1 *= 0.992;
            let d = (pos[i].0 * pos[i].0 + pos[i].1 * pos[i].1).sqrt();
            let lim = 0.9 - rad[i];
            if d > lim {
                pos[i].0 *= lim / d;
                pos[i].1 *= lim / d;
            }
        }
    }
    let bubbles = order.iter().map(|&i| Bubble { x: pos[i].0, y: pos[i].1, r: rad[i], byte: i }).collect();

    // ---- Scatter: points follow the content's trend, offset by the hash.
    let smooth_prof: Vec<f32> = (0..64)
        .map(|i| {
            let mut s = 0.0;
            let mut w = 0.0;
            for d in -6i32..=6 {
                let t = ((i as i32 + d).clamp(0, 63)) as f32 / 63.0;
                let k = (-(d * d) as f32 / 18.0).exp();
                s += pf(t) * k;
                w += k;
            }
            s / w
        })
        .collect();
    let lo = smooth_prof.iter().cloned().fold(f32::MAX, f32::min);
    let hi = smooth_prof.iter().cloned().fold(f32::MIN, f32::max);
    let trend: Vec<f32> = smooth_prof.iter().map(|v| 0.25 + 0.5 * (v - lo) / (hi - lo).max(0.08)).collect();
    let np = (nbytes * 2).min(72);
    let mut points = Vec::with_capacity(np);
    let mut resid = 0.0;
    for i in 0..np {
        let byte = bytes.get(i / 2).copied().unwrap_or(0);
        let nib = if i % 2 == 0 { byte >> 4 } else { byte & 15 } as f32;
        let jit = bytes.get((i * 7 + 3) % nbytes).copied().unwrap_or(0) as f32 / 255.0 - 0.5;
        let xv = ((i as f32 + 0.5 + jit * 0.8) / np as f32).clamp(0.01, 0.99);
        let tv = trend[((xv * 63.0) as usize).min(63)];
        let off = (nib / 15.0 - 0.5) * 0.42;
        resid += off * off;
        let yv = (tv + off).clamp(0.03, 0.97);
        let ones = (nib as u32).count_ones() as f32;
        points.push(Point { x: xv, y: yv, r: 0.011 + 0.006 * ones, group: (nib as usize) >> 2, hollow: (nib as u32) & 1 == 1 });
    }
    let spread = (resid / np.max(1) as f32).sqrt();

    // ---- Circuit: a chip whose shape, pins and tracks come from the hash.
    let mut r = Rng::new(bytes, 3);
    let chip_w = r.range(0.14, 0.27);
    let chip_h = r.range(0.14, 0.27);
    let mut pins = [0usize; 4];
    for n in pins.iter_mut() {
        *n = if r.f() < 0.2 { 0 } else { 4 + (r.next() % 15) as usize };
    }
    if pins.iter().filter(|&&n| n > 0).count() < 2 {
        pins[0] = pins[0].max(8);
        pins[2] = pins[2].max(6);
    }
    let masks = [[0.03, 0.2, 0.11], [0.03, 0.08, 0.24], [0.13, 0.05, 0.22], [0.05, 0.06, 0.07], [0.22, 0.05, 0.05], [0.02, 0.16, 0.2]];
    let mask = masks[(r.next() % masks.len() as u64) as usize];
    let mut traces = Vec::new();
    for (side, &n) in pins.iter().enumerate() {
        let (half, out) = if side % 2 == 0 { (chip_w, chip_h) } else { (chip_h, chip_w) };
        let fan = r.range(0.5, 1.6);
        let l1 = r.range(0.02, 0.11);
        for k in 0..n {
            let off = (k as f32 + 0.5) / n as f32 * 2.0 - 1.0;
            let along = off * half * 0.86;
            let start = out + 0.035;
            let diag = along.abs() * fan;
            let sgn = along.signum();
            let p1 = start + l1;
            let p2 = p1 + diag;
            let lat = along + sgn * diag;
            let cap = if lat.abs() > 0.56 { 0.56 } else { 0.84 };
            let end = r.range(0.5, 0.84).min(cap).max(p2 + 0.04);
            let local = [(along, start), (along, p1), (lat, p2), (lat, end)];
            let rot = |(a, d): (f32, f32)| match side {
                0 => (a, -d),
                1 => (d, a),
                2 => (-a, d),
                _ => (-d, -a),
            };
            traces.push(Trace { pts: [rot(local[0]), rot(local[1]), rot(local[2]), rot(local[3])], end: (r.next() % 4) as u8 });
        }
    }
    let mut smalls = Vec::new();
    for (cx, cy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        if r.f() < 0.65 {
            smalls.push((cx * 0.7, cy * 0.7, r.f() < 0.5));
        }
    }

    // ---- Pixel: block heights, one column per 4 bits.
    let nibs: Vec<u8> = bytes.iter().flat_map(|b| [b >> 4, b & 15]).collect();
    let vox_n = ((nibs.len() as f32).sqrt().ceil() as usize).max(2);
    let vox: Vec<f32> = (0..vox_n * vox_n).map(|i| nibs.get(i).map(|&v| v as f32).unwrap_or(-1.0)).collect();

    // ---- Wave mesh.
    let mut r = Rng::new(bytes, 5);
    let waves = vec![
        [PI * r.range(0.9, 1.6), r.range(0.0, TAU), 0.42 * r.range(0.75, 1.15), r.range(0.8, 2.4)],
        [PI * r.range(2.0, 3.2), r.range(0.0, TAU), 0.21 * r.range(0.7, 1.2), r.range(-2.4, -0.6)],
        [PI * r.range(3.8, 6.0), r.range(0.0, TAU), 0.08 * r.range(0.6, 1.3), r.range(0.5, 2.0)],
    ];
    let nl = 54;
    let lines = (0..nl)
        .map(|i| {
            let t = i as f32 / (nl - 1) as f32 * 2.0 - 1.0;
            let cs = [0, 1, 2].map(|k| ((waves[k][3] * t).cos(), (waves[k][3] * t).sin()));
            (t, cs)
        })
        .collect();

    // ---- Binary shapes: the bits as groups of digits and shapes.
    let mut toks: Vec<(Tok, f32)> = Vec::new();
    let mut i = 0;
    while i < bits.len() {
        let b = |k: usize| bits.get(k).copied().unwrap_or(false) as u8;
        if !bits[i] {
            let mut v = 0u8;
            let take = (bits.len() - i - 1).min(4);
            for k in 0..take {
                v = (v << 1) | b(i + 1 + k);
            }
            toks.push((Tok::Digits(take, v), take as f32 * 0.55));
            i += 1 + take;
        } else {
            let kind = (b(i + 1) << 1) | b(i + 2);
            let w = match kind {
                0 => 0.95,
                1 => 1.1,
                2 => 2.0,
                _ => 0.6,
            };
            toks.push((Tok::Shape(kind), w));
            i += 3;
        }
    }
    let gap = 0.32;
    let total: f32 = toks.iter().map(|t| t.1 + gap).sum();
    let nrows = ((total / 13.0).sqrt() * 2.6).round().clamp(5.0, 13.0) as usize;
    let env: Vec<f32> = (0..nrows)
        .map(|k| {
            let t = (k as f32 + 0.5) / nrows as f32 * 2.0 - 1.0;
            (1.0 - t * t * 0.75).sqrt() * (0.8 + 0.4 * pf(k as f32 / nrows as f32))
        })
        .collect();
    let env_sum: f32 = env.iter().sum();
    let mut wmax = total / env_sum;
    let rows_built = loop {
        let mut rows: Vec<Vec<(usize, f32)>> = vec![Vec::new(); nrows];
        let mut row = 0;
        let mut used = 0.0;
        let mut ok = true;
        for (ti, t) in toks.iter().enumerate() {
            if used + t.1 > wmax * env[row] && !rows[row].is_empty() {
                row += 1;
                used = 0.0;
                if row >= nrows {
                    ok = false;
                    break;
                }
            }
            rows[row].push((ti, used));
            used += t.1 + gap;
        }
        if ok {
            break rows;
        }
        wmax *= 1.06;
    };
    let widest = rows_built
        .iter()
        .map(|r| r.last().map(|&(ti, at)| at + toks[ti].1).unwrap_or(0.0))
        .fold(0.0f32, f32::max)
        .max(1.0);
    let unit = (1.72 / widest).min(1.66 / (nrows as f32 * 1.45));
    let mut tok_slots: Vec<Option<Tok>> = toks.into_iter().map(|t| Some(t.0)).collect();
    let rows = rows_built
        .iter()
        .enumerate()
        .map(|(k, r)| {
            let width = r.last().map(|&(ti, at)| at + tok_slots_w(&tok_slots, ti)).unwrap_or(0.0);
            let y = (k as f32 + 0.5 - nrows as f32 / 2.0) * 1.45 * unit;
            let placed = r
                .iter()
                .map(|&(ti, at)| {
                    let w = tok_slots_w(&tok_slots, ti);
                    Placed { tok: tok_slots[ti].take().unwrap_or(Tok::Shape(0)), x: (at - width / 2.0) * unit, w: w * unit }
                })
                .collect();
            (y, placed)
        })
        .collect();

    // ---- Fingerprint.
    let mut r = Rng::new(bytes, 6);
    let fp_kind = (r.next() % 5) as u8;
    let fp_core = (r.range(-0.08, 0.08), r.range(-0.14, 0.0));
    let fp_rot = r.range(-0.3, 0.3);
    let fp_dir = if r.f() < 0.5 { -1.0 } else { 1.0 };
    let minutiae = (0..12).map(|_| (r.range(-0.42, 0.42), r.range(-0.55, 0.45), if r.f() < 0.5 { -1.0 } else { 1.0 })).collect();
    let inks = [[0.08, 0.12, 0.3], [0.1, 0.1, 0.12], [0.3, 0.07, 0.12], [0.04, 0.22, 0.26], [0.2, 0.1, 0.32]];
    let ink = inks[(r.next() % inks.len() as u64) as usize];

    // ---- Dot bloom.
    let mut r = Rng::new(bytes, 7);
    let lobes = [
        ((4 + r.next() % 5) as f32, r.range(0.05, 0.1), r.range(0.0, TAU)),
        ((2 + r.next() % 2) as f32, r.range(0.03, 0.06), r.range(0.0, TAU)),
        ((9 + r.next() % 6) as f32, r.range(0.02, 0.04), r.range(0.0, TAU)),
    ];

    Geo {
        mosaic,
        bubbles,
        points,
        trend,
        spread,
        traces,
        chip_w,
        chip_h,
        pins,
        smalls,
        mask,
        vox_n,
        vox,
        waves,
        lines,
        rows,
        unit,
        fp_kind,
        fp_core,
        fp_rot,
        fp_dir,
        minutiae,
        ink,
        lobes,
    }
}

fn tok_slots_w(slots: &[Option<Tok>], i: usize) -> f32 {
    match &slots[i] {
        Some(Tok::Digits(n, _)) => *n as f32 * 0.55,
        Some(Tok::Shape(0)) => 0.95,
        Some(Tok::Shape(1)) => 1.1,
        Some(Tok::Shape(2)) => 2.0,
        Some(Tok::Shape(_)) => 0.6,
        None => 0.0,
    }
}

// ================================================================ backgrounds

pub(crate) fn background(style: crate::styles::Style, p: &Params, x: f32, y: f32) -> Option<[f32; 3]> {
    use crate::styles::Style as S;
    let r = (x * x + y * y).sqrt();
    let tint = |c: [f32; 3], k: f32| mix(c, p.palette[0], k);
    Some(match style {
        S::WaveMesh => mix(tint([0.07, 0.1, 0.26], 0.08), [0.015, 0.02, 0.06], (r / 1.35).min(1.0)),
        S::DotBloom => mix(tint([0.2, 0.11, 0.27], 0.06), [0.07, 0.04, 0.1], (r / 1.3).min(1.0)),
        S::BinaryShapes => {
            let mut c = [0.965, 0.965, 0.978];
            for (k, cx) in [-0.62f32, -0.2, 0.22, 0.62].iter().enumerate() {
                let g = (-((x - cx) / 0.17).powi(2)).exp() * (1.0 - smooth(0.55, 0.85, y.abs()));
                c = mix(c, shape_colour(p, (k as f32 + 0.5) / 4.0), g * 0.16);
            }
            c
        }
        S::Mosaic => mix([0.11, 0.11, 0.12], [0.05, 0.05, 0.06], (r / 1.4).min(1.0)),
        S::Pixel => mix(mix(scale(p.bg, 1.6), p.palette[2], 0.08), scale(p.bg, 0.45), ((y + 1.0) * 0.5).clamp(0.0, 1.0)),
        S::Bubbles => {
            let c = mix(tint([0.05, 0.07, 0.12], 0.1), [0.01, 0.015, 0.03], (r / 1.4).min(1.0));
            mix(c, scale(p.palette[1], 0.25), (1.0 - smooth(0.0, 0.9, ((x + 0.3).powi(2) + (y + 0.4).powi(2)).sqrt())) * 0.4)
        }
        S::Scatter => mix(tint([0.06, 0.07, 0.1], 0.06), [0.025, 0.03, 0.045], (r / 1.4).min(1.0)),
        S::Circuit => mix([0.12, 0.12, 0.13], [0.05, 0.05, 0.06], (r / 1.4).min(1.0)),
        S::FingerprintCard => mix([0.2, 0.21, 0.24], [0.1, 0.1, 0.12], (r / 1.4).min(1.0)),
        _ => return None,
    })
}

// ================================================================ wave mesh

pub(crate) fn wave_mesh(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let g = p.geo();
    let w = &g.waves;
    let (s0, c0) = (w[0][0] * x + w[0][1]).sin_cos();
    let (s1, c1) = (w[1][0] * x + w[1][1]).sin_cos();
    let (s2, c2) = (w[2][0] * x + w[2][1]).sin_cos();
    let sc = [(s0, c0), (s1, c1), (s2, c2)];
    let env = 0.45 + 0.75 * prof(p, (x + 1.0) * 0.5);
    let amp_total = w[0][2] + w[1][2] + w[2][2];
    let cyan = mix([0.62, 0.92, 1.0], p.palette[1], 0.15);
    let pale = mix([0.78, 0.84, 0.95], p.palette[0], 0.2);
    let mut col = [0.0; 3];
    let mut a = 0.0;
    let nl = g.lines.len();
    for (i, (t, cs)) in g.lines.iter().enumerate() {
        let spread = 0.12 + 0.88 * t.abs().powf(1.2);
        let off = t * 0.07;
        let bound = off.abs() + env * spread * amp_total + 0.01;
        if (y - off).abs() > bound {
            continue;
        }
        let mut yy = 0.0;
        let mut dy = 0.0;
        for k in 0..3 {
            let (s, c) = sc[k];
            let (cb, sb) = cs[k];
            yy += w[k][2] * (s * cb + c * sb);
            dy += w[k][2] * w[k][0] * (c * cb - s * sb);
        }
        let ly = off + env * spread * yy;
        let slope = env * spread * dy;
        let d = (y - ly).abs() / (1.0 + slope * slope).sqrt();
        let core = t.abs() < 0.24;
        let half = if core { 0.0026 } else { 0.0019 };
        if d > half + E {
            continue;
        }
        let mut cov = stroke(d, half);
        if !core {
            // Solid curves; along each one the bits of the hash show as
            // gentle changes in brightness (brighter for a 1).
            let u = (x + 1.0) * 17.0;
            let j = u.floor() as usize;
            let b0 = bit(p, i * 31 + j) as i32 as f32;
            let b1 = bit(p, i * 31 + j + 1) as i32 as f32;
            let k = smooth(0.7, 1.0, u.fract());
            let lit = b0 + (b1 - b0) * k;
            cov *= (0.8 - 0.45 * t.abs()) * (0.62 + 0.38 * lit);
        }
        let c = if core { cyan } else { mix(cyan, pale, t.abs()) };
        let _ = nl;
        over(&mut col, &mut a, (c, cov));
    }
    (col, a)
}

// ================================================================ binary shapes

fn shape_colour(p: &Params, t: f32) -> [f32; 3] {
    let stops = [[0.96, 0.6, 0.22], [0.93, 0.42, 0.58], [0.56, 0.38, 0.9], [0.26, 0.62, 0.94]];
    let shift = p.extra.first().copied().unwrap_or(0.0);
    let t = t.clamp(0.0, 1.0) * 3.0;
    let i = (t as usize).min(2);
    let c = mix(stops[i], stops[i + 1], t - i as f32);
    mix(c, p.palette[0], 0.12 + 0.1 * shift)
}

pub(crate) fn binary_shapes(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let g = p.geo();
    let u = g.unit;
    let rh = 1.45 * u;
    let mut col = [0.0; 3];
    let mut a = 0.0;
    for (ry, row) in &g.rows {
        if (y - ry).abs() > rh * 0.8 {
            continue;
        }
        let dy = y - ry;
        for pl in row {
            if x < pl.x - 0.6 * u || x > pl.x + pl.w + 0.6 * u {
                continue;
            }
            let c = shape_colour(p, (pl.x + pl.w * 0.5 + 0.9) / 1.8);
            let lw = 0.06 * u;
            let cov = match pl.tok {
                Tok::Digits(n, v) => {
                    let cell = 0.55 * u;
                    let k = ((x - pl.x) / cell).floor();
                    if k < 0.0 || k as usize >= n {
                        0.0
                    } else {
                        let k = k as usize;
                        let b = (v >> (n - 1 - k)) & 1 == 1;
                        let dx = (x - pl.x - (k as f32 + 0.5) * cell) / (cell * 1.25);
                        let d = crate::styles3::glyph(b, dx, dy / (cell * 1.25)) * cell * 1.25;
                        stroke(d, lw * 0.9) * 0.92
                    }
                }
                Tok::Shape(kind) => {
                    let cx = pl.x + pl.w * 0.5;
                    let (lx, ly) = (x - cx, dy);
                    let d = match kind {
                        0 => sd_box(lx, ly, 0.42 * u, 0.42 * u, 0.04 * u),
                        1 => sd_hex(ly, lx, 0.5 * u),
                        2 => sd_box(lx, ly, pl.w * 0.5, 0.3 * u, 0.04 * u),
                        _ => sd_box(lx, ly, 0.26 * u, 0.62 * u, 0.04 * u),
                    };
                    stroke(d, lw)
                }
            };
            if cov > 0.0 {
                over(&mut col, &mut a, (c, cov));
            }
        }
    }
    (col, a)
}

// ================================================================ dot bloom

pub(crate) fn dot_bloom(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let g = p.geo();
    let r = (x * x + y * y).sqrt();
    let th = y.atan2(x);
    let lob = &g.lobes;
    let shape = |th: f32| -> f32 {
        let t = (th / TAU).rem_euclid(1.0);
        0.8 * (1.0 + lob[0].1 * (lob[0].0 * th + lob[0].2).cos() + lob[1].1 * (lob[1].0 * th + lob[1].2).cos())
            * (0.94 + 0.1 * prof(p, t))
    };
    let ruffle = |th: f32, s: f32| -> f32 { s.powf(2.5) * lob[2].1 * (lob[2].0 * th + lob[2].2 + s * 6.0).sin() };
    let mut col = [0.0; 3];
    let mut a = 0.0;
    let rs = 0.21;
    // The sphere in the middle.
    if r < rs + 0.01 {
        let q = (r / rs).min(1.0);
        let z = (1.0 - q * q).max(0.0).sqrt();
        let (nx, ny) = (x / rs, y / rs);
        let light = (0.25 + 0.75 * (-0.45 * nx - 0.55 * ny + 0.7 * z).max(0.0)).min(1.0);
        let deep = mix([0.14, 0.16, 0.5], p.palette[2], 0.2);
        let mut c = mix(scale(deep, 0.6), [0.45, 0.5, 0.95], light * 0.8);
        c = mix(c, [0.8, 0.75, 1.0], q.powi(8) * 0.7);
        // A dotted grid on the sphere, turned by the hash.
        let spin = lob[0].2;
        let (px, pz) = (nx * spin.cos() + z * spin.sin(), -nx * spin.sin() + z * spin.cos());
        let lat = ny.clamp(-1.0, 1.0).asin();
        let lon = px.atan2(pz);
        let (gl, gm) = (lat / (PI / 14.0), lon / (TAU / 28.0));
        let d = ((gl - gl.round()).powi(2) + ((gm - gm.round()) * lat.cos()).powi(2)).sqrt();
        let dot = (1.0 - smooth(0.12, 0.2, d)) * z * 0.85;
        c = mix(c, [0.85, 0.85, 1.0], dot);
        over(&mut col, &mut a, (c, 1.0 - smooth(rs - E, rs + E, r)));
        if r < rs - E {
            return (col, a);
        }
    }
    let s_in = 0.36;
    let rings = 34usize;
    let gap = (1.0 - s_in) / rings as f32;
    let mut s0 = r / shape(th);
    s0 -= ruffle(th, s0.clamp(0.0, 1.0)) / shape(th);
    if s0 < s_in - gap * 2.0 || s0 > 1.0 + gap * 3.0 {
        return (col, a);
    }
    let j0 = ((s0 - s_in) / gap).round() as i32;
    let mut best = (f32::MAX, 0.0f32, 0.0f32, false);
    let outer_start = rings as i32 - 3;
    for j in (j0 - 1)..=(j0 + 1) {
        if j < 0 || j > rings as i32 {
            continue;
        }
        let s = s_in + j as f32 * gap;
        let spacing = gap * 0.8 * 1.05;
        let nd = ((TAU * s * 0.8 / spacing).round() as usize).max(12);
        let shift = if j % 2 == 1 { 0.5 } else { 0.0 };
        let kf = (th / TAU).rem_euclid(1.0) * nd as f32 - shift;
        for kk in [kf.floor(), kf.floor() + 1.0] {
            let tk = (kk + shift) / nd as f32 * TAU;
            let rr = s * shape(tk) + ruffle(tk, s);
            let (dx, dy) = (x - rr * tk.cos(), y - rr * tk.sin());
            let d = (dx * dx + dy * dy).sqrt();
            let one = if j >= outer_start {
                let idx = (j - outer_start) as usize * 997 + (kk.rem_euclid(nd as f32)) as usize;
                bit(p, idx)
            } else {
                false
            };
            if d < best.0 {
                best = (d, s, tk, one);
            }
        }
    }
    let (d, s, tk, one) = best;
    let fold = 0.5 + 0.5 * (lob[0].0 * tk + lob[0].2 + s * 2.2).cos();
    let dr = gap * 0.3 * (0.7 + 0.6 * s) * if one { 1.45 } else { 1.0 };
    let cov = 1.0 - smooth(dr * 0.7, dr, d);
    if cov <= 0.0 {
        return (col, a);
    }
    let inner = mix([0.36, 0.38, 0.92], p.palette[2], 0.2);
    let rim = mix([1.0, 0.82, 0.95], p.palette[0], 0.12);
    let t = (s.powi(2) * (0.55 + 0.45 * fold)).clamp(0.0, 1.0);
    let bright = 0.35 + 0.65 * (0.7 * s.powf(1.5) + 0.3 * fold);
    let c = scale(mix(inner, rim, t), bright.min(1.15));
    over(&mut col, &mut a, (c, cov));
    (col, a)
}

// ================================================================ mosaic

/// A colour on the hash's three-colour gradient.
fn ramp(p: &Params, t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        mix(p.palette[0], p.palette[1], t * 2.0)
    } else {
        mix(p.palette[1], p.palette[2], t * 2.0 - 1.0)
    }
}

pub(crate) fn mosaic(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let m = &p.geo().mosaic;
    let mut col = [0.0; 3];
    let mut a = 0.0;
    if x.abs() > 0.97 || y.abs() > 0.97 {
        return (col, a);
    }
    let (dx, dy) = (x - m.cx, y - m.cy);
    let r = (dx * dx + dy * dy).sqrt();
    let tile = 0.05;
    let grout = 0.009;
    let k = (r / tile).floor();
    let rk = (k + 0.5) * tile;
    let ring_n = |k: f32| if k < 1.0 { 1.0 } else { (TAU * (k + 0.5) * tile / tile).round().max(6.0) };
    let n = ring_n(k);
    let shift = m.twist * k * 0.13;
    let t = (dy.atan2(dx) / TAU + shift).rem_euclid(1.0);
    let f = t * n;
    let j = f.floor();
    let arc = TAU * rk / n;
    let u = r - k * tile;
    let d = if k < 1.0 {
        r - (tile - grout * 0.5)
    } else {
        sd_box(u - tile * 0.5, (f - j - 0.5) * arc, tile * 0.5 - grout * 0.5, arc * 0.5 - grout * 0.5, 0.007)
    };
    if d > E {
        return (col, a);
    }
    // One flat colour per tile, from the motif at the tile's centre.
    let thc = ((j + 0.5) / n - shift) * TAU;
    let motif = match m.motif {
        0 => 0.5 + 0.5 * (m.petals * thc + m.phase + m.swirl * rk).sin() * (rk * m.rings + m.phase).cos(),
        1 => 0.5 + 0.5 * (m.petals * thc + m.swirl * rk * 3.0 + m.phase).sin(),
        _ => 0.5 + 0.3 * (rk * m.rings * 1.4 + m.phase).sin() + 0.2 * (m.petals * thc).cos(),
    };
    let jit = hash2(k as i32, j as i32, p.bytes.first().copied().unwrap_or(0) as i32);
    let tone = prof(p, (rk / 1.3).min(1.0));
    let mut c = scale(ramp(p, motif), 0.62 + 0.3 * tone + 0.16 * jit);
    // The DNA bases of the hash fill the rings from radius 0.78 outwards.
    let k0 = (0.78 / tile).floor();
    if k >= k0 {
        let mut idx = j as usize;
        let mut kk = k0;
        while kk < k {
            idx += ring_n(kk) as usize;
            kk += 1.0;
        }
        if idx < p.bases.len() {
            c = mix(BASE_COLORS[base(p, idx)], p.palette[idx % 3], 0.18);
        } else {
            c = scale(c, 0.5);
        }
    }
    // A slight bevel: lighter towards the centre side of each tile.
    let bevel = if k < 1.0 { 1.0 + 0.15 * (1.0 - r / tile) } else { 1.06 - 0.14 * (u / tile) };
    over(&mut col, &mut a, (scale(c, bevel), fill(d)));
    (col, a)
}

// ================================================================ pixel

pub(crate) fn pixel(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let g = p.geo();
    let n = g.vox_n;
    let nf = n as f32;
    let layer = 0.22;
    let hmax = 0.3 + 15.0 * layer;
    // Isometric blocks: across = (i - j) * cw, down = (i + j) * ch - z * hz.
    let cw = 1.7 / (2.0 * nf);
    let ch = cw * 0.5;
    let hz = cw * 0.82;
    let total = 2.0 * nf * ch + hmax * hz;
    let top = -total / 2.0 + hmax * hz;
    let (sx, sy) = (x, y - top);
    let mut col = [0.0; 3];
    let mut a = 0.0;
    if sy < -hmax * hz - 0.01 || sy > 2.0 * nf * ch + 0.01 || sx.abs() > nf * cw + 0.01 {
        return (col, a);
    }
    let ax = sx / cw;
    for sum in (0..(2 * n - 1)).rev() {
        let lo = sum.saturating_sub(n - 1);
        let hi = sum.min(n - 1);
        for i in lo..=hi {
            let j = sum - i;
            let h = g.vox[i * n + j];
            let z = if h < 0.0 { 0.06 } else { 0.3 + h * layer };
            let (fi, fj) = (i as f32, j as f32);
            // Top face.
            let b = (sy + z * hz) / ch;
            let (ti, tj) = ((ax + b) * 0.5, (b - ax) * 0.5);
            let face = if ti >= fi && ti <= fi + 1.0 && tj >= fj && tj <= fj + 1.0 {
                Some((0, ti - fi, tj - fj))
            } else {
                // Right face (the plane i = i + 1).
                let rj = fi + 1.0 - ax;
                let rz = ((fi + 1.0 + rj) * ch - sy) / hz;
                if rj >= fj && rj <= fj + 1.0 && rz >= 0.0 && rz <= z {
                    Some((1, rj - fj, rz))
                } else {
                    // Left face (the plane j = j + 1).
                    let li = ax + fj + 1.0;
                    let lz = ((li + fj + 1.0) * ch - sy) / hz;
                    if li >= fi && li <= fi + 1.0 && lz >= 0.0 && lz <= z {
                        Some((2, li - fi, lz))
                    } else {
                        None
                    }
                }
            };
            let Some((kind, u, v)) = face else { continue };
            let t = if h < 0.0 { 0.0 } else { h / 15.0 };
            let base_c = if h < 0.0 { scale(p.bg, 1.6) } else { ramp(p, t) };
            let edge = 0.045;
            let c = match kind {
                0 => {
                    // Top: lit, with a fine 2 x 2 pixel grid and bright edges.
                    let mut c = mix(base_c, [1.0; 3], 0.12);
                    let gu = (u * 2.0).fract().min(1.0 - (u * 2.0).fract());
                    let gv = (v * 2.0).fract().min(1.0 - (v * 2.0).fract());
                    if gu < 0.03 || gv < 0.03 {
                        c = scale(c, 0.93);
                    }
                    if u < edge || v < edge {
                        c = mix(c, [1.0; 3], 0.3);
                    }
                    c
                }
                _ => {
                    let shade = if kind == 1 { 0.74 } else { 0.56 };
                    let mut c = scale(base_c, shade);
                    // Seams between stacked blocks.
                    if (v / (layer * 2.0)).fract() < 0.06 && v > 0.01 {
                        c = scale(c, 0.82);
                    }
                    if u < edge * 0.6 || u > 1.0 - edge * 0.6 {
                        c = scale(c, 0.8);
                    }
                    c
                }
            };
            over(&mut col, &mut a, (c, 1.0));
            return (col, a);
        }
    }
    (col, a)
}

// ================================================================ bubbles

pub(crate) fn bubbles(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let g = p.geo();
    let mut col = [0.0; 3];
    let mut a = 0.0;
    for b in &g.bubbles {
        let (dx, dy) = (x - b.x, y - b.y);
        let d = (dx * dx + dy * dy).sqrt();
        if d > b.r + E {
            continue;
        }
        let q = d / b.r;
        let byte = p.bytes.get(b.byte).copied().unwrap_or(0);
        let tint = mix(BASE_COLORS[(byte >> 6) as usize], p.palette[b.byte % 3], 0.45);
        let ang = dy.atan2(dx);
        let iri = mix(tint, p.palette[(b.byte + 1) % 3], 0.5 + 0.5 * (ang * 2.0 + q * 3.0).sin());
        let edge = fill(d - b.r);
        // Thin body, brighter towards the rim.
        over(&mut col, &mut a, (iri, edge * (0.14 + 0.6 * q.powi(4))));
        over(&mut col, &mut a, (mix(iri, [1.0; 3], 0.4), stroke(d - b.r * 0.975, b.r * 0.02) * 0.7));
        // Highlight.
        let (hx, hy) = (dx + b.r * 0.38, dy + b.r * 0.42);
        let hd = ((hx / (b.r * 0.28)).powi(2) + (hy / (b.r * 0.17)).powi(2)).sqrt();
        over(&mut col, &mut a, ([1.0; 3], (1.0 - smooth(0.4, 1.0, hd)) * 0.85));
        // The byte's 8 bits as beads inside the rim.
        for k in 0..8 {
            let t = -PI / 2.0 + k as f32 / 8.0 * TAU;
            let (bx, by) = (b.r * 0.76 * t.cos(), b.r * 0.76 * t.sin());
            let bd = ((dx - bx).powi(2) + (dy - by).powi(2)).sqrt();
            let br = (b.r * 0.065).max(0.006);
            if bd < br + E {
                let one = (byte >> (7 - k)) & 1 == 1;
                if one {
                    over(&mut col, &mut a, (mix(tint, [1.0; 3], 0.6), fill(bd - br)));
                } else {
                    over(&mut col, &mut a, (mix(tint, [1.0; 3], 0.3), stroke(bd - br * 0.8, br * 0.22) * 0.6));
                }
            }
        }
    }
    (col, a)
}

// ================================================================ scatter

pub(crate) fn scatter(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let g = p.geo();
    let (x0, x1, y0, y1) = (-0.8f32, 0.84f32, -0.74f32, 0.58f32);
    let to_x = |v: f32| x0 + (x1 - x0) * v;
    let to_y = |v: f32| y1 - (y1 - y0) * v;
    let mut col = [0.0; 3];
    let mut a = 0.0;
    let axis = mix([0.6, 0.65, 0.75], p.palette[0], 0.2);
    // Rug: every bit of the hash under the axis.
    let n = p.bits.len().max(1);
    if y > y1 + 0.06 && y < y1 + 0.2 && x > x0 && x < x1 {
        let f = (x - x0) / (x1 - x0) * n as f32;
        let i = f as usize;
        let h = if bit(p, i) { 0.12 } else { 0.05 };
        if (f.fract() - 0.5).abs() < 0.3 && y < y1 + 0.07 + h {
            over(&mut col, &mut a, (if bit(p, i) { p.palette[1] } else { scale(axis, 0.6) }, 0.9));
        }
        return (col, a);
    }
    if x < x0 - 0.02 || x > x1 + 0.02 || y < y0 - 0.02 || y > y1 + 0.02 {
        return (col, a);
    }
    // Grid and axes.
    let gx = (x - x0) / (x1 - x0) * 8.0;
    let gy = (y - y0) / (y1 - y0) * 6.0;
    if (gx - gx.round()).abs() * (x1 - x0) / 8.0 < 0.0015 || (gy - gy.round()).abs() * (y1 - y0) / 6.0 < 0.0015 {
        over(&mut col, &mut a, (axis, 0.12));
    }
    if (x - x0).abs() < 0.003 || (y - y1).abs() < 0.003 {
        over(&mut col, &mut a, (axis, 0.8));
    }
    // Trend of the content, with a band and a soft area under it.
    let v = ((x - x0) / (x1 - x0)).clamp(0.0, 1.0);
    let f = v * 63.0;
    let i = (f as usize).min(62);
    let tv = g.trend[i] + (g.trend[i + 1] - g.trend[i]) * (f - i as f32);
    let ty = to_y(tv);
    let slope = (g.trend[i + 1] - g.trend[i]) * 63.0 * (y1 - y0) / (x1 - x0);
    let band = g.spread * (y1 - y0);
    let line_c = mix(p.palette[0], [1.0; 3], 0.3);
    if y > ty && y < y1 {
        over(&mut col, &mut a, (p.palette[0], 0.16 * (1.0 - (y - ty) / (y1 - ty).max(0.01))));
    }
    if (y - ty).abs() < band {
        over(&mut col, &mut a, (p.palette[1], 0.1));
    }
    let d = (y - ty).abs() / (1.0 + slope * slope).sqrt();
    over(&mut col, &mut a, (line_c, stroke(d, 0.004)));
    over(&mut col, &mut a, (line_c, (1.0 - smooth(0.0, 0.03, d)) * 0.25));
    // Points.
    for pt in &g.points {
        let (px, py) = (to_x(pt.x), to_y(pt.y));
        let dd = ((x - px).powi(2) + (y - py).powi(2)).sqrt();
        if dd > pt.r * 2.6 {
            continue;
        }
        let c = mix(p.palette[pt.group % 3], BASE_COLORS[pt.group & 3], 0.35);
        over(&mut col, &mut a, (c, (1.0 - smooth(pt.r, pt.r * 2.2, dd)) * 0.2));
        if pt.hollow {
            over(&mut col, &mut a, (c, stroke(dd - pt.r * 0.8, pt.r * 0.22)));
        } else {
            over(&mut col, &mut a, (mix(c, [1.0; 3], 0.15), fill(dd - pt.r)));
        }
    }
    (col, a)
}

// ================================================================ circuit

pub(crate) fn circuit(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let g = p.geo();
    let copper = mix([0.92, 0.74, 0.38], p.palette[0], 0.12);
    let silk = [0.92, 0.93, 0.9];
    let mut col = [0.0; 3];
    let mut a = 0.0;
    // The board itself (part of the drawing, so it stays on any background).
    let board = sd_box(x, y, 0.97, 0.97, 0.05);
    if board > E {
        return (col, a);
    }
    let r = (x * x + y * y).sqrt();
    let weave = (((x + y) * 90.0).sin() * ((x - y) * 90.0).sin()).abs();
    let mask = scale(mix(scale(g.mask, 1.25), scale(g.mask, 0.75), (r / 1.4).min(1.0)), 0.96 + 0.05 * weave);
    over(&mut col, &mut a, (mask, fill(board)));
    over(&mut col, &mut a, (silk, stroke(sd_box(x, y, 0.93, 0.93, 0.03), 0.002) * 0.6));
    for (mx, my) in [(-0.86f32, -0.86f32), (0.86, -0.86), (-0.86, 0.86), (0.86, 0.86)] {
        let d = ((x - mx).powi(2) + (y - my).powi(2)).sqrt();
        if d < 0.05 {
            over(&mut col, &mut a, (copper, fill(d - 0.042)));
            over(&mut col, &mut a, ([0.03; 3], fill(d - 0.024)));
            return (col, a);
        }
    }
    // Small parts in some corners: little 8-pin chips.
    for &(cx, cy, turned) in &g.smalls {
        let (lx, ly) = if turned { (y - cy, x - cx) } else { (x - cx, y - cy) };
        if lx.abs() > 0.13 || ly.abs() > 0.13 {
            continue;
        }
        let body = sd_box(lx, ly, 0.075, 0.05, 0.008);
        if body < 0.0 {
            let dot = ((lx + 0.055).powi(2) + (ly + 0.03).powi(2)).sqrt();
            let c = if dot < 0.008 { [0.35; 3] } else { [0.1, 0.1, 0.11] };
            over(&mut col, &mut a, (c, fill(body)));
            return (col, a);
        }
        if ly.abs() > 0.05 && ly.abs() < 0.078 {
            let f = (lx + 0.06) / 0.04;
            if f > -0.3 && f < 3.3 && (f - f.round()).abs() < 0.22 {
                over(&mut col, &mut a, (mix(copper, [0.85; 3], 0.5), 1.0));
                return (col, a);
            }
        }
        over(&mut col, &mut a, (silk, stroke(sd_box(lx, ly, 0.1, 0.095, 0.01), 0.002) * 0.7));
    }
    // Tracks and their ends.
    let w = 0.0072;
    for t in &g.traces {
        let pts = &t.pts;
        let mut d = f32::MAX;
        for k in 0..3 {
            d = d.min(seg_dist(x, y, pts[k].0, pts[k].1, pts[k + 1].0, pts[k + 1].1));
        }
        if d < w + E {
            over(&mut col, &mut a, (copper, stroke(d, w)));
        }
        let (ex, ey) = pts[3];
        let (lx, ly) = (x - ex, y - ey);
        if lx.abs() > 0.04 || ly.abs() > 0.04 {
            continue;
        }
        let vd = (lx * lx + ly * ly).sqrt();
        match t.end {
            0 => {
                over(&mut col, &mut a, (copper, fill(vd - 0.019)));
                over(&mut col, &mut a, ([0.04; 3], fill(vd - 0.008)));
            }
            1 => over(&mut col, &mut a, (copper, fill(sd_box(lx, ly, 0.017, 0.017, 0.003)))),
            2 => {
                // A tiny two-pad part across the track's end.
                let (dx, dy) = (pts[3].0 - pts[2].0, pts[3].1 - pts[2].1);
                let vertical = dy.abs() > dx.abs();
                let (ax, ay) = if vertical { (lx, ly) } else { (ly, lx) };
                let pad = sd_box(ax, ay.abs() - 0.016, 0.013, 0.009, 0.002);
                let body = sd_box(ax, ay, 0.011, 0.012, 0.002);
                over(&mut col, &mut a, ([0.55, 0.42, 0.3], fill(body)));
                over(&mut col, &mut a, ([0.85; 3], fill(pad)));
            }
            _ => {
                over(&mut col, &mut a, (silk, stroke(vd - 0.022, 0.002)));
                over(&mut col, &mut a, (copper, fill(vd - 0.013)));
            }
        }
    }
    // The chip.
    let (cw, chh) = (g.chip_w, g.chip_h);
    let pin_len = 0.04;
    let body = sd_box(x, y, cw, chh, 0.012);
    if body < 0.0 {
        let mut k = mix([0.09, 0.09, 0.1], [0.17, 0.17, 0.19], 0.5 - (x / cw + y / chh) * 0.25);
        // The die: every bit of the hash as a lit (1) or dark (0) cell.
        let (dw, dh) = (cw * 0.72, chh * 0.72);
        if x.abs() < dw && y.abs() < dh {
            let nb = p.bits.len().max(1);
            let cols = ((nb as f32 * dw / dh).sqrt().ceil() as usize).max(1);
            let rows = nb.div_ceil(cols);
            let fx = (x + dw) / (2.0 * dw) * cols as f32;
            let fy = (y + dh) / (2.0 * dh) * rows as f32;
            let i = (fy as usize).min(rows - 1) * cols + (fx as usize).min(cols - 1);
            let inner = (fx.fract() - 0.5).abs() < 0.36 && (fy.fract() - 0.5).abs() < 0.36;
            k = [0.13, 0.12, 0.16];
            if inner && i < nb {
                k = if bit(p, i) { mix(copper, [1.0; 3], 0.15) } else { [0.22, 0.22, 0.27] };
            }
        }
        let pd = ((x + cw * 0.82).powi(2) + (y + chh * 0.82).powi(2)).sqrt();
        if pd < cw.min(chh) * 0.07 {
            k = [0.35, 0.35, 0.38];
        }
        over(&mut col, &mut a, (k, fill(body)));
        return (col, a);
    }
    // Pins, one per track, on every side that has some.
    for (side, &n) in g.pins.iter().enumerate() {
        if n == 0 {
            continue;
        }
        let (half, out, along, perp) = match side {
            0 => (cw, chh, x, -y),
            1 => (chh, cw, y, x),
            2 => (cw, chh, -x, y),
            _ => (chh, cw, -y, -x),
        };
        if perp <= out || perp > out + pin_len {
            continue;
        }
        let pitch = 2.0 * half * 0.86 / n as f32;
        let f = (along + half * 0.86) / pitch - 0.5;
        let pc = (f.round() + 0.5) * pitch - half * 0.86;
        if f.round() >= 0.0 && (f.round() as usize) < n && (along - pc).abs() < pitch * 0.3 {
            over(&mut col, &mut a, (mix(copper, [0.85; 3], 0.5), 1.0));
            return (col, a);
        }
    }
    // Silkscreen outline around the chip.
    over(&mut col, &mut a, (silk, stroke(sd_box(x, y, cw + pin_len + 0.03, chh + pin_len + 0.03, 0.01), 0.0025) * 0.8));
    (col, a)
}

// ================================================================ fingerprint card

pub(crate) fn fingerprint_card(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let g = p.geo();
    let mut col = [0.0; 3];
    let mut a = 0.0;
    let card = sd_box(x, y, 0.8, 0.94, 0.05);
    if card > E {
        return (col, a);
    }
    let paper = mix([0.97, 0.955, 0.92], p.palette[0], 0.04);
    let grain = hash2((x * 700.0) as i32, (y * 700.0) as i32, 5) * 0.03;
    over(&mut col, &mut a, (scale(paper, 1.0 - grain), fill(card)));
    let ink = g.ink;
    // Corner marks.
    for (mx, my) in [(-0.7f32, -0.84f32), (0.7, -0.84), (-0.7, 0.62), (0.7, 0.62)] {
        let (dx, dy) = (x - mx, y - my);
        if (dx.abs() < 0.05 && dy.abs() < 0.002) || (dy.abs() < 0.05 && dx.abs() < 0.002) {
            over(&mut col, &mut a, (ink, 0.5));
        }
    }
    // Bit barcode at the bottom.
    let n = p.bits.len().max(1);
    if y > 0.7 && y < 0.86 && x.abs() < 0.68 {
        let f = (x + 0.68) / 1.36 * n as f32;
        let i = f as usize;
        let tall = bit(p, i);
        if (f.fract() - 0.5).abs() < 0.32 && (tall || y > 0.79) {
            over(&mut col, &mut a, (ink, if tall { 0.9 } else { 0.45 }));
        }
        return (col, a);
    }
    // The impression: an oval with a ragged, pressure-faded edge.
    let (cx, cy) = (0.0, -0.11);
    let (ex, ey) = ((x - cx) / 0.56, (y - cy) / 0.7);
    let ang = ey.atan2(ex);
    let rag = 0.018 * (ang * 5.0 + p.extra[2] * TAU).sin() + 0.01 * (ang * 11.0 + p.extra[3] * TAU).sin();
    let e = (ex * ex + ey * ey).sqrt() - rag;
    if e > 1.0 {
        return (col, a);
    }
    // Ridge flow: a core shape near the centre, arches further out.
    let (cr, sr) = (g.fp_rot.cos(), g.fp_rot.sin());
    let (mut dx, mut dy) = (x - cx - g.fp_core.0, y - cy - g.fp_core.1);
    let (rx, ry) = (dx * cr - dy * sr, dx * sr + dy * cr);
    dx = rx;
    dy = ry;
    // Gentle, large bends only, so the ridges flow like a real print.
    for w in p.warps.iter().take(3) {
        let (wx, wy) = (dx, dy);
        dx += w.amp * 0.9 * (w.n.min(3.0) * wy * 1.6 + w.phase).sin();
        dy += w.amp * 0.9 * (w.n.min(3.0) * wx * 1.6 + w.phase).cos();
    }
    let dir = g.fp_dir;
    let core = match g.fp_kind {
        0 => (dx * dx + (dy * 1.12).powi(2)).sqrt(),
        1 | 2 => seg_dist(dx, dy, 0.0, -0.04, dir * 0.1, 0.16),
        3 => {
            let a1 = ((dx + 0.06).powi(2) + (dy + 0.03).powi(2)).sqrt();
            let a2 = ((dx - 0.06).powi(2) + (dy - 0.03).powi(2)).sqrt();
            a1.min(a2) + 0.25 * (a1 - a2).abs().min(0.06)
        }
        _ => 0.6 + dy.abs() * 0.2,
    };
    let mut phase = if g.fp_kind == 4 {
        // Arch: ridges run across and bulge up over the middle.
        0.2 - dy + 0.3 * (-dx * dx / 0.08).exp() + 0.1 * dx * dx
    } else {
        // Outer ridges keep circling the core, flattening into wide arches
        // above it and U-shapes below, so they never collide with it.
        let sx = 0.5 + 0.38 * smooth(-0.45, 0.25, dy);
        let outer = ((dx * sx).powi(2) + dy * dy).sqrt();
        let blend = smooth(0.12, 0.32, core);
        core * (1.0 - blend) + outer * blend
    };
    // Minutiae: ridge endings and forks.
    let spacing = 0.024;
    for (mx, my, s) in &g.minutiae {
        phase += s * (dy - my).atan2(dx - mx) / TAU * spacing;
    }
    let ridge = 0.5 + 0.5 * (phase / spacing * TAU).cos();
    let press = 0.5 + 0.2 * prof(p, (ang / TAU).rem_euclid(1.0)) - 0.25 * smooth(0.7, 1.0, e);
    let k = smooth(press - 0.12, press + 0.12, ridge);
    let fade = 1.0 - smooth(0.88, 1.0, e);
    let speck = 0.85 + 0.15 * hash2((x * 300.0) as i32, (y * 300.0) as i32, 11);
    over(&mut col, &mut a, (ink, k * fade * speck * 0.92));
    (col, a)
}
