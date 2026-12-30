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

//! Lily styles (Zanbaq means lily). Four designs, each a lily whose petals,
//! colours and details come from the hash and the content, and which spells
//! out every bit of the hash:
//!
//! * Gold lily: six petals of gold dots that dissolve into sparkles, like the
//!   app's icon; bigger dots are the 1 bits.
//! * Tiger lily: coloured, curving petals with stamens; the spots on the
//!   petals are the 1 bits.
//! * Water lily: a flower seen from above on its leaf, rings of petals around
//!   a crown of stamens; long stamens are the 1 bits.
//! * Line lily: the petals as fine nested outlines, framed by a ring of
//!   dashes; long dashes are the 1 bits.
//!
//! Coordinates: x, y in -1..1 across the picture, y pointing down.

use crate::render::{hsv, mix, scale, smooth, Params};
use crate::styles::{hash2, over, seg_dist, Style};
use std::f32::consts::{PI, TAU};

const E: f32 = 0.004;

fn fill(d: f32) -> f32 {
    1.0 - smooth(-E, E, d)
}

fn stroke(d: f32, half: f32) -> f32 {
    1.0 - smooth(half - E, half + E, d.abs())
}

fn bit(p: &Params, i: usize) -> bool {
    !p.bits.is_empty() && p.bits[i % p.bits.len()]
}

/// A small generator seeded from the hash.
struct Rng(u64);

impl Rng {
    fn new(bytes: &[u8], salt: u64) -> Rng {
        let mut h = 0xA076_1D64_78BD_642Fu64 ^ salt.wrapping_mul(0xE703_7ED1_A0B4_28DB);
        for &b in bytes {
            h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01B3);
            h ^= h >> 31;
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

/// One petal: direction, length, width and a sideways bend.
#[derive(Clone, Copy)]
pub(crate) struct Petal {
    ang: f32,
    len: f32,
    wid: f32,
    bend: f32,
}

impl Petal {
    /// Position along the petal (0 at the centre, 1 at the tip) and across it.
    fn local(&self, x: f32, y: f32) -> (f32, f32) {
        let (s, c) = self.ang.sin_cos();
        let a = x * c + y * s;
        let b = -x * s + y * c;
        let u = a / self.len;
        (u, b - self.bend * u * u * self.len)
    }

    /// Half the petal's width at `u`: narrow at the base, widest near the
    /// middle, pointed at the tip.
    fn half(&self, u: f32) -> f32 {
        if u <= 0.0 || u >= 1.0 {
            return 0.0;
        }
        self.wid * 1.9 * u.powf(0.62) * (1.0 - u).powf(0.85)
    }

    /// Signed distance-like value: negative inside.
    fn sd(&self, x: f32, y: f32) -> f32 {
        let (u, v) = self.local(x, y);
        if u <= 0.0 {
            return (x * x + y * y).sqrt().min(0.05) - 0.0 + 0.02 - u * self.len;
        }
        if u >= 1.0 {
            return (u - 1.0) * self.len + v.abs();
        }
        v.abs() - self.half(u)
    }

    /// The point at (u, across) where across is -1..1 of the half width.
    fn point(&self, u: f32, across: f32) -> (f32, f32) {
        let b = across * self.half(u) + self.bend * u * u * self.len;
        let a = u * self.len;
        let (s, c) = self.ang.sin_cos();
        (a * c - b * s, a * s + b * c)
    }
}

/// Six petals (three outer, three inner) shaped by the hash.
fn petals(r: &mut Rng, scale_len: f32) -> Vec<Petal> {
    let rot = r.range(0.0, TAU);
    let mut v = Vec::new();
    for k in 0..6 {
        let outer = k % 2 == 0;
        let base = rot + k as f32 * TAU / 6.0 + r.range(-0.12, 0.12);
        v.push(Petal {
            ang: base,
            len: scale_len * if outer { r.range(0.74, 0.86) } else { r.range(0.62, 0.74) },
            wid: if outer { r.range(0.15, 0.2) } else { r.range(0.17, 0.23) },
            bend: r.range(-0.16, 0.16),
        });
    }
    // Inner petals are drawn on top of the outer ones.
    v.sort_by_key(|p| (p.len < 0.7 * scale_len) as u8);
    v
}

/// A dot of the gold lily: position, radius, bright (a 1 bit) or not, alpha.
#[derive(Clone, Copy)]
pub(crate) struct Dot {
    x: f32,
    y: f32,
    r: f32,
    one: bool,
    a: f32,
}

/// Shapes worked out once per picture.
pub(crate) struct LilyGeo {
    gold_petals: Vec<Petal>,
    gold_dots: Vec<Dot>,
    gold_grid: Vec<Vec<u32>>,
    tiger_petals: Vec<Petal>,
    tiger_hue: f32,
    /// For each petal: spots as (u, across, bit index).
    tiger_spots: Vec<Vec<(f32, f32, usize)>>,
    water_rings: Vec<Vec<Petal>>,
    water_notch: f32,
    water_hue: f32,
    line_petals: Vec<Petal>,
}

const GRID: usize = 48;

fn cell(x: f32, y: f32) -> Option<usize> {
    let gx = ((x + 1.0) * 0.5 * GRID as f32).floor();
    let gy = ((y + 1.0) * 0.5 * GRID as f32).floor();
    if gx < 0.0 || gy < 0.0 || gx >= GRID as f32 || gy >= GRID as f32 {
        return None;
    }
    Some(gy as usize * GRID + gx as usize)
}

pub(crate) fn geo(bytes: &[u8], bits: &[bool], profile: &[f32]) -> LilyGeo {
    let bitn = bits.len().max(1);
    let b = |i: usize| bits.get(i % bitn).copied().unwrap_or(false);
    let pf = |t: f32| -> f32 {
        if profile.is_empty() {
            return 0.5;
        }
        profile[((t.clamp(0.0, 1.0)) * (profile.len() - 1) as f32) as usize]
    };

    // ---- Gold lily: dots on the petals, then a trail of sparkles.
    let mut r = Rng::new(bytes, 11);
    let gold_petals = petals(&mut r, 0.95);
    let mut dots = Vec::new();
    let mut idx = 0usize;
    let spacing = 0.026;
    for pt in &gold_petals {
        // Lines of dots that follow the petal's outline, from the edge in to
        // the midrib (each a smaller copy of the outline), like the icon.
        let lines = 6;
        for li in 0..=lines {
            let across = 1.0 - li as f32 / lines as f32;
            for side in [-1.0f32, 1.0] {
                if li == lines && side > 0.0 {
                    continue;
                }
                // Walk the line by arc length.
                let mut u = 0.04;
                let mut last = pt.point(u, side * across);
                while u < 0.985 {
                    let mut nu = u + 0.004;
                    let mut p2 = pt.point(nu, side * across);
                    while nu < 0.985 && ((p2.0 - last.0).powi(2) + (p2.1 - last.1).powi(2)).sqrt() < spacing {
                        nu += 0.004;
                        p2 = pt.point(nu, side * across);
                    }
                    if nu >= 0.985 {
                        break;
                    }
                    let one = b(idx);
                    idx += 1;
                    let edge = li == 0 || li == lines;
                    let shrink = 1.0 - 0.35 * nu;
                    dots.push(Dot { x: p2.0, y: p2.1, r: if one { 0.0088 } else { 0.0058 } * if edge { 1.12 } else { 1.0 } * shrink.max(0.6), one, a: 1.0 });
                    last = p2;
                    u = nu;
                }
            }
        }
    }
    // Sparkles drift away to one side, thinning out (more when the content is busy).
    let drift = r.range(0.0, TAU);
    let n_sparks = 260 + (pf(0.5) * 200.0) as usize;
    for k in 0..n_sparks {
        let t = (k as f32 + r.f()) / n_sparks as f32;
        let dist = 0.25 + t.powf(0.7) * 0.75;
        let spread = 0.12 + t * 0.45;
        let ang = drift + r.range(-spread, spread);
        let (x, y) = (dist * ang.cos() + r.range(-0.03, 0.03), dist * ang.sin() + r.range(-0.03, 0.03));
        if x.abs() > 0.97 || y.abs() > 0.97 {
            continue;
        }
        let one = b(idx);
        idx += 1;
        dots.push(Dot { x, y, r: r.range(0.003, 0.0075) * if one { 1.35 } else { 1.0 }, one, a: (1.0 - t * 0.85).max(0.12) });
    }
    let mut grid = vec![Vec::new(); GRID * GRID];
    for (i, d) in dots.iter().enumerate() {
        let reach = d.r + 0.002;
        for (ox, oy) in [(-reach, -reach), (reach, -reach), (-reach, reach), (reach, reach)] {
            if let Some(c) = cell(d.x + ox, d.y + oy) {
                if !grid[c].contains(&(i as u32)) {
                    grid[c].push(i as u32);
                }
            }
        }
    }

    // ---- Tiger lily.
    let mut r = Rng::new(bytes, 12);
    let tiger_petals = petals(&mut r, 0.92);
    let hues = [22.0f32, 345.0, 48.0, 8.0, 320.0, 30.0];
    let tiger_hue = hues[(r.next() % hues.len() as u64) as usize] + r.range(-8.0, 8.0);
    let per = bitn.div_ceil(tiger_petals.len());
    let mut tiger_spots = Vec::new();
    for k in 0..tiger_petals.len() {
        let mut v: Vec<(f32, f32, usize)> = Vec::new();
        let mut tries = 0;
        while v.len() < per && tries < 4000 {
            tries += 1;
            let u = 0.12 + 0.62 * r.f().powf(1.3);
            let across = r.range(-0.78, 0.78);
            let pt = tiger_petals[k];
            let (x, y) = pt.point(u, across);
            let ok = v.iter().all(|&(u2, a2, _)| {
                let (x2, y2) = pt.point(u2, a2);
                ((x - x2).powi(2) + (y - y2).powi(2)).sqrt() > 0.026
            });
            if ok {
                v.push((u, across, k * per + v.len()));
            }
        }
        tiger_spots.push(v);
    }

    // ---- Water lily: rings of petals, largest at the back.
    let mut r = Rng::new(bytes, 13);
    let mut water_rings = Vec::new();
    let counts = [8 + (r.next() % 5) as usize, 7 + (r.next() % 4) as usize, 5 + (r.next() % 3) as usize];
    for (ring, &n) in counts.iter().enumerate() {
        let rot = r.range(0.0, TAU);
        let len = [0.62, 0.48, 0.34][ring] * r.range(0.92, 1.08);
        let wid = [0.11, 0.1, 0.085][ring] * r.range(0.9, 1.15);
        let petals: Vec<Petal> = (0..n)
            .map(|k| Petal { ang: rot + k as f32 * TAU / n as f32 + r.range(-0.06, 0.06), len: len * r.range(0.93, 1.05), wid, bend: r.range(-0.05, 0.05) })
            .collect();
        water_rings.push(petals);
    }
    let water_notch = r.range(0.0, TAU);
    let whues = [330.0f32, 0.0, 45.0, 280.0, 200.0];
    let water_hue = whues[(r.next() % whues.len() as u64) as usize] + r.range(-6.0, 6.0);

    // ---- Line lily.
    let mut r = Rng::new(bytes, 14);
    let line_petals = petals(&mut r, 0.84);

    LilyGeo { gold_petals, gold_dots: dots, gold_grid: grid, tiger_petals, tiger_hue, tiger_spots, water_rings, water_notch, water_hue, line_petals }
}

// ================================================================ backgrounds

pub(crate) fn background(style: Style, p: &Params, x: f32, y: f32) -> Option<[f32; 3]> {
    let r = (x * x + y * y).sqrt();
    Some(match style {
        Style::LilyGold => mix([0.11, 0.085, 0.05], [0.025, 0.02, 0.015], (r / 1.35).min(1.0)),
        Style::LilyTiger => mix(mix([0.06, 0.12, 0.08], p.palette[1], 0.06), [0.015, 0.03, 0.02], (r / 1.35).min(1.0)),
        Style::LilyWater => {
            let g = p.lily();
            let base = mix([0.04, 0.16, 0.2], [0.01, 0.05, 0.07], (r / 1.35).min(1.0));
            // Soft ripples spreading from the flower.
            let ripple = 0.5 + 0.5 * (r * 34.0 - g.water_notch).sin();
            scale(base, 0.94 + 0.1 * ripple * (1.0 - smooth(0.6, 1.3, r)))
        }
        Style::LilyLine => mix([0.985, 0.975, 0.955], [0.93, 0.92, 0.9], (r / 1.4).min(1.0)),
        _ => return None,
    })
}

fn gold(p: &Params) -> [f32; 3] {
    // The icon's gold, nudged a little by the hash.
    mix([0.95, 0.76, 0.36], p.palette[0], 0.12)
}

// ================================================================ gold lily

pub(crate) fn gold_lily(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let g = p.lily();
    let mut col = [0.0; 3];
    let mut a = 0.0;
    let gc = gold(p);
    // A faint warm glow behind the petals.
    let mut inside = f32::MAX;
    for pt in &g.gold_petals {
        inside = inside.min(pt.sd(x, y));
    }
    if inside < 0.06 {
        over(&mut col, &mut a, (scale(gc, 0.5), (1.0 - smooth(-0.04, 0.06, inside)) * 0.12));
    }
    // Stamens from the centre.
    for (k, pt) in g.gold_petals.iter().enumerate() {
        let ang = pt.ang + PI / 6.0;
        let len = 0.28 + 0.05 * (k % 3) as f32;
        let (ex, ey) = (len * ang.cos(), len * ang.sin());
        let d = seg_dist(x, y, 0.0, 0.0, ex, ey);
        over(&mut col, &mut a, (scale(gc, 0.8), stroke(d, 0.0025) * 0.8));
        let da = ((x - ex).powi(2) + (y - ey).powi(2)).sqrt();
        over(&mut col, &mut a, (mix(gc, [1.0; 3], 0.3), fill(da - 0.012)));
    }
    // The dots.
    if let Some(c) = cell(x, y) {
        for &i in &g.gold_grid[c] {
            let d = g.gold_dots[i as usize];
            let dd = ((x - d.x).powi(2) + (y - d.y).powi(2)).sqrt();
            if dd > d.r + E {
                continue;
            }
            let c = if d.one { mix(gc, [1.0, 0.97, 0.85], 0.35) } else { scale(gc, 0.78) };
            over(&mut col, &mut a, (c, fill(dd - d.r) * d.a));
        }
    }
    (col, a)
}

// ================================================================ tiger lily

pub(crate) fn tiger_lily(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let g = p.lily();
    let mut col = [0.0; 3];
    let mut a = 0.0;
    let h = g.tiger_hue;
    let tip = hsv(h, 0.82, 0.98);
    let throat = hsv(h + 28.0, 0.55, 1.0);
    let spot = hsv(h - 10.0, 0.75, 0.32);
    let n = g.tiger_petals.len();
    for (k, pt) in g.tiger_petals.iter().enumerate() {
        let d = pt.sd(x, y);
        if d > E {
            continue;
        }
        let (u, v) = pt.local(x, y);
        let hw = pt.half(u).max(1e-3);
        let across = v / hw;
        // Throat to tip, darker towards the edges, a curl of light near the tip.
        let mut c = mix(throat, tip, smooth(0.08, 0.7, u));
        c = scale(c, 1.0 - 0.22 * across.abs().powf(2.0));
        c = mix(c, hsv(h + 15.0, 0.35, 1.0), smooth(0.8, 0.97, u) * (1.0 - across.abs()) * 0.45);
        // The midrib.
        c = mix(c, scale(c, 0.78), stroke(v, 0.004 * (1.0 - u)) * 0.8);
        // Spots scattered over the inner part: each is one bit, a dark spot
        // for a 1 and a faint freckle for a 0.
        for &(su, sa, i) in &g.tiger_spots[k] {
            let (sx, sy) = pt.point(su, sa);
            let sd = ((x - sx).powi(2) + (y - sy).powi(2)).sqrt();
            if sd > 0.014 {
                continue;
            }
            let one = bit(p, i);
            let rad = if one { 0.0105 - 0.004 * su } else { 0.004 };
            c = mix(c, spot, fill(sd - rad) * if one { 0.92 } else { 0.4 });
        }
        let _ = n;
        // A thin darker edge keeps overlapping petals apart.
        c = mix(c, scale(c, 0.7), stroke(d + 0.003, 0.003));
        over(&mut col, &mut a, (c, fill(d)));
    }
    // Stamens and the pistil.
    let fil = hsv(h + 40.0, 0.25, 0.95);
    let anther = hsv(h - 15.0, 0.8, 0.45);
    for (k, pt) in g.tiger_petals.iter().enumerate() {
        let ang = pt.ang + PI / 6.0 + 0.05 * (k as f32 - 2.5);
        let len = 0.5 + 0.06 * ((k * 7) % 3) as f32;
        let (ex, ey) = (len * ang.cos(), len * ang.sin());
        let (mx, my) = (0.55 * ex + 0.08 * ang.sin(), 0.55 * ey - 0.08 * ang.cos());
        let d = seg_dist(x, y, 0.0, 0.0, mx, my).min(seg_dist(x, y, mx, my, ex, ey));
        over(&mut col, &mut a, (fil, stroke(d, 0.0035)));
        let (lx, ly) = (x - ex, y - ey);
        let (s, c) = ang.sin_cos();
        let (pa, pb) = (lx * c + ly * s, -lx * s + ly * c);
        let e = ((pa / 0.012).powi(2) + (pb / 0.032).powi(2)).sqrt();
        over(&mut col, &mut a, (anther, fill((e - 1.0) * 0.012)));
    }
    let pd = seg_dist(x, y, 0.0, 0.0, 0.05, -0.55);
    over(&mut col, &mut a, (hsv(h + 70.0, 0.35, 0.85), stroke(pd, 0.0045)));
    let sd = ((x - 0.05).powi(2) + (y + 0.57).powi(2)).sqrt();
    over(&mut col, &mut a, (hsv(h + 80.0, 0.45, 0.7), fill(sd - 0.018)));
    (col, a)
}

// ================================================================ water lily

pub(crate) fn water_lily(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let g = p.lily();
    let mut col = [0.0; 3];
    let mut a = 0.0;
    let r = (x * x + y * y).sqrt();
    let t = (y.atan2(x) - g.water_notch).rem_euclid(TAU);
    // The leaf: a round pad with a notch and radial veins.
    let edge = 0.88 + 0.012 * (t * 7.0).sin() + 0.008 * (t * 13.0 + 1.0).sin();
    let notch = (t.min(TAU - t) * r - 0.018 - r * 0.06).min(0.0);
    if r < edge + E && notch >= 0.0 {
        let leaf = mix([0.2, 0.45, 0.22], [0.1, 0.3, 0.14], r / 0.9);
        let vein = (1.0 - smooth(0.0, 0.006, ((t * 13.0 / TAU).fract() - 0.5).abs() * r)) * 0.4;
        let c = mix(leaf, [0.34, 0.6, 0.34], vein * smooth(0.12, 0.3, r));
        let cut = 1.0 - smooth(-E, E, -(t.min(TAU - t) * r - 0.018 - r * 0.06));
        over(&mut col, &mut a, (c, fill(r - edge) * cut));
    }
    let tint = hsv(g.water_hue, 0.55, 0.95);
    let white = [0.99, 0.97, 0.98];
    let rings = g.water_rings.len();
    for (ri, ring) in g.water_rings.iter().enumerate() {
        for pt in ring {
            let d = pt.sd(x, y);
            if d > E {
                continue;
            }
            let (u, v) = pt.local(x, y);
            let across = v / pt.half(u).max(1e-3);
            let depth = ri as f32 / rings as f32;
            let mut c = mix(white, tint, smooth(0.25, 1.0, u) * (0.9 - depth * 0.5));
            c = scale(c, 0.88 + 0.12 * (1.0 - across.abs()));
            c = mix(c, scale(c, 0.85), stroke(v, 0.003) * 0.6);
            c = mix(c, scale(c, 0.72), stroke(d + 0.003, 0.003));
            over(&mut col, &mut a, (c, fill(d)));
        }
    }
    // The crown of stamens: one per bit, long and bright for a 1.
    let n = p.bits.len().max(1);
    if r < 0.2 {
        let ti = (y.atan2(x) / TAU).rem_euclid(1.0) * n as f32;
        let i = ti as usize;
        let one = bit(p, i);
        let reach = if one { 0.195 } else { 0.165 };
        let line = (ti.fract() - 0.5).abs() < 0.32;
        if r > 0.11 && r < reach && line {
            let c = if one { [1.0, 0.86, 0.3] } else { [0.85, 0.6, 0.18] };
            over(&mut col, &mut a, (c, 1.0));
        }
        if r < 0.115 {
            let c = mix([1.0, 0.82, 0.25], [0.88, 0.55, 0.12], r / 0.115);
            over(&mut col, &mut a, (c, fill(r - 0.11)));
        }
    }
    (col, a)
}

// ================================================================ line lily

pub(crate) fn line_lily(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let g = p.lily();
    let mut col = [0.0; 3];
    let mut a = 0.0;
    let r = (x * x + y * y).sqrt();
    // Ring of dashes: one per bit, long for a 1.
    let n = p.bits.len().max(1);
    if r > 0.86 && r < 0.97 {
        let ti = (y.atan2(x) / TAU + 0.25).rem_euclid(1.0) * n as f32;
        let i = ti as usize;
        let one = bit(p, i);
        let outer = if one { 0.955 } else { 0.91 };
        if (ti.fract() - 0.5).abs() < 0.28 && r < outer {
            let c = scale(hsv(200.0 + 160.0 * i as f32 / n as f32 + p.extra[0] * 60.0, 0.55, 0.55), 1.0);
            over(&mut col, &mut a, (c, 0.95));
        }
        return (col, a);
    }
    // Nested outlines inside each petal, coloured along the flower.
    for (k, pt) in g.line_petals.iter().enumerate() {
        let (u, _) = pt.local(x, y);
        let d = pt.sd(x, y);
        if d > 0.01 || u <= 0.0 {
            continue;
        }
        let hue = 200.0 + 25.0 * k as f32 + p.extra[1] * 120.0;
        let c = hsv(hue, 0.6, 0.55);
        // Outline plus contours every 0.02 inside, fading inwards.
        let depth = -d;
        let ring = (depth / 0.022).fract();
        let k2 = (depth / 0.022).floor();
        let line = stroke(ring - 0.5, 0.06) * (1.0 - smooth(0.0, 0.09, depth)) * 0.8;
        let edge = stroke(d, 0.0022);
        let fade = 0.35 + 0.65 * (1.0 - k2 / 5.0).max(0.0);
        over(&mut col, &mut a, (c, (edge + line * fade).min(1.0)));
        // The midrib.
        let (uu, v) = pt.local(x, y);
        if uu > 0.05 && uu < 0.92 {
            over(&mut col, &mut a, (scale(c, 0.85), stroke(v, 0.0016) * 0.8));
        }
    }
    // Stamens.
    for (k, pt) in g.line_petals.iter().enumerate() {
        let ang = pt.ang + PI / 6.0;
        let len = 0.36 + 0.04 * (k % 2) as f32;
        let (ex, ey) = (len * ang.cos(), len * ang.sin());
        let c = hsv(30.0 + p.extra[2] * 40.0, 0.6, 0.55);
        over(&mut col, &mut a, (c, stroke(seg_dist(x, y, 0.0, 0.0, ex, ey), 0.0018)));
        let dd = ((x - ex).powi(2) + (y - ey).powi(2)).sqrt();
        over(&mut col, &mut a, (c, fill(dd - 0.014)));
    }
    let _ = hash2(0, 0, 0);
    (col, a)
}
