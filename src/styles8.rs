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

//! Lily styles (Zanbaq means lily). The number of lilies, their colours and
//! petal shapes come from the hash; the number of petals comes from the
//! item's size. Each spells out every bit of the hash:
//!
//! * Gold lily: lilies of dots that dissolve into sparkles, like the app's
//!   icon, in gold or other metals and colours; bigger dots are the 1 bits.
//! * Line lily: lilies of fine nested outlines in coloured inks, framed by a
//!   ring of dashes; long dashes are the 1 bits.
//!
//! Coordinates: x, y in -1..1 across the picture, y pointing down.

use crate::render::{hsv, mix, scale, smooth, Params};
use crate::styles::{over, seg_dist, Style};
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

/// One petal: its base, direction, length, width and a sideways bend.
#[derive(Clone, Copy)]
pub(crate) struct Petal {
    ox: f32,
    oy: f32,
    ang: f32,
    len: f32,
    wid: f32,
    bend: f32,
}

impl Petal {
    /// Position along the petal (0 at the base, 1 at the tip) and across it.
    fn local(&self, x: f32, y: f32) -> (f32, f32) {
        let (x, y) = (x - self.ox, y - self.oy);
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
            let (dx, dy) = (x - self.ox, y - self.oy);
            return (dx * dx + dy * dy).sqrt().min(0.05) + 0.02 - u * self.len;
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
        (self.ox + a * c - b * s, self.oy + a * s + b * c)
    }
}

/// How many petals each lily has (5 to 9): from the item's size, so a small
/// note and a large app look different.
pub(crate) fn petal_count(size: u64) -> usize {
    let bits = 64 - size.max(1).leading_zeros() as usize;
    5 + (bits / 2) % 5
}

/// `n` petals around (ox, oy), shaped by the hash. With an even count they
/// alternate long outer and wider inner petals, like a real lily.
fn petals(r: &mut Rng, ox: f32, oy: f32, len_scale: f32, wid_scale: f32, n: usize) -> Vec<Petal> {
    let rot = r.range(0.0, TAU);
    let alternate = n % 2 == 0;
    let thin = (6.0 / n as f32).powf(0.75);
    let mut v = Vec::new();
    for k in 0..n {
        let outer = !alternate || k % 2 == 0;
        let base = rot + k as f32 * TAU / n as f32 + r.range(-0.12, 0.12) * 6.0 / n as f32;
        let len = len_scale
            * match (alternate, outer) {
                (false, _) => r.range(0.68, 0.86),
                (true, true) => r.range(0.74, 0.86),
                (true, false) => r.range(0.62, 0.7),
            };
        let wid = wid_scale * thin * if outer { r.range(0.15, 0.2) } else { r.range(0.17, 0.23) };
        v.push(Petal { ox, oy, ang: base, len, wid, bend: r.range(-0.16, 0.16) });
    }
    // Shorter petals are drawn on top of the longer ones.
    v.sort_by(|a, b| b.len.total_cmp(&a.len));
    v
}

/// A dot of the gold lily: position, radius, bright (a 1 bit) or not, alpha,
/// and the flower whose colour it takes.
#[derive(Clone, Copy)]
pub(crate) struct Dot {
    x: f32,
    y: f32,
    r: f32,
    one: bool,
    a: f32,
    f: u8,
}

/// One lily: centre, size and colour (a metal for gold, a hue for line).
pub(crate) struct Flower {
    cx: f32,
    cy: f32,
    s: f32,
    col: [f32; 3],
    hue: f32,
}

/// Metals and colours for the dotted lilies.
const METALS: [[f32; 3]; 8] = [
    [0.95, 0.76, 0.36], // gold
    [0.97, 0.62, 0.54], // rose gold
    [0.84, 0.87, 0.94], // platinum
    [0.93, 0.56, 0.32], // copper
    [0.98, 0.88, 0.64], // champagne
    [0.42, 0.86, 0.84], // turquoise
    [0.84, 0.58, 0.96], // orchid
    [1.0, 0.56, 0.7],   // pink
];

/// Ink hues for the line lilies: indigo, rose, teal, violet, terracotta,
/// green, blue, magenta.
const INKS: [f32; 8] = [232.0, 345.0, 178.0, 275.0, 18.0, 140.0, 205.0, 315.0];

/// Shapes worked out once per picture.
pub(crate) struct LilyGeo {
    gold_flowers: Vec<Flower>,
    gold_petals: Vec<(usize, Petal)>,
    gold_dots: Vec<Dot>,
    gold_grid: Vec<Vec<u32>>,
    line_flowers: Vec<Flower>,
    line_petals: Vec<(usize, Petal)>,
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

/// Put item `i` (a circle) in every grid cell it touches.
fn grid_add(grid: &mut [Vec<u32>], i: usize, x: f32, y: f32, reach: f32) {
    for (ox, oy) in [(-reach, -reach), (reach, -reach), (-reach, reach), (reach, reach)] {
        if let Some(c) = cell(x + ox, y + oy) {
            if !grid[c].contains(&(i as u32)) {
                grid[c].push(i as u32);
            }
        }
    }
}

/// One to three lilies: (centre x, centre y, size), turned by the hash.
/// `fit` shrinks the group to stay inside a frame.
fn layout(r: &mut Rng, fit: f32) -> Vec<(f32, f32, f32)> {
    let count = 1 + (r.next() % 3) as usize;
    let base: &[(f32, f32, f32)] = match count {
        1 => &[(0.0, 0.0, 0.95)],
        2 => &[(-0.28, -0.24, 0.68), (0.32, 0.3, 0.58)],
        _ => &[(-0.36, -0.3, 0.55), (0.4, -0.18, 0.5), (-0.02, 0.42, 0.52)],
    };
    let (ts, tc) = r.range(0.0, TAU).sin_cos();
    base.iter()
        .map(|&(lx, ly, s)| {
            let s = s * r.range(0.94, 1.04);
            ((lx * tc - ly * ts) * fit, (lx * ts + ly * tc) * fit, s * fit)
        })
        .collect()
}

/// Pick `count` different entries (or the same one for all, now and then).
fn colours(r: &mut Rng, count: usize, n: usize, favour_first: bool) -> Vec<usize> {
    let same = count == 1 || r.next() % 3 == 0;
    let first = if favour_first && r.next() % 3 == 0 { 0 } else { (r.next() % n as u64) as usize };
    let mut v = vec![first];
    while v.len() < count {
        let i = if same { first } else { (r.next() % n as u64) as usize };
        if same || !v.contains(&i) {
            v.push(i);
        }
    }
    v
}

pub(crate) fn geo(bytes: &[u8], bits: &[bool], profile: &[f32], size: u64) -> LilyGeo {
    let bitn = bits.len().max(1);
    let b = |i: usize| bits.get(i % bitn).copied().unwrap_or(false);
    let pf = |t: f32| -> f32 {
        if profile.is_empty() {
            return 0.5;
        }
        profile[((t.clamp(0.0, 1.0)) * (profile.len() - 1) as f32) as usize]
    };
    let n_petals = petal_count(size);

    // ---- Gold lily: dotted lilies, then a trail of sparkles.
    let mut r = Rng::new(bytes, 11);
    let places = layout(&mut r, 1.0);
    let count = places.len();
    let cols = colours(&mut r, count, METALS.len(), true);
    let mut gold_flowers = Vec::new();
    let mut gold_petals = Vec::new();
    let mut dots = Vec::new();
    let mut idx = 0usize;
    for (k, &(cx, cy, s)) in places.iter().enumerate() {
        gold_flowers.push(Flower { cx, cy, s, col: METALS[cols[k]], hue: 0.0 });
        let ps = petals(&mut r, cx, cy, 0.95 * s, s, n_petals);
        let spacing = 0.026 * s.powf(0.6);
        let dr = spacing / 0.026;
        for pt in &ps {
            gold_petals.push((k, *pt));
            // Lines of dots that follow the petal's outline, from the edge in
            // to the midrib (each a smaller copy of the outline), like the icon.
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
                        let rad = if one { 0.0088 } else { 0.0058 } * if edge { 1.12 } else { 1.0 } * shrink.max(0.6) * dr;
                        dots.push(Dot { x: p2.0, y: p2.1, r: rad, one, a: 1.0, f: k as u8 });
                        last = p2;
                        u = nu;
                    }
                }
            }
        }
    }
    // Sparkles drift away from the group to one side, thinning out (more
    // when the content is busy), each in the colour of a lily.
    let (gx, gy) = (
        gold_flowers.iter().map(|f| f.cx).sum::<f32>() / count as f32,
        gold_flowers.iter().map(|f| f.cy).sum::<f32>() / count as f32,
    );
    let drift = r.range(0.0, TAU);
    let n_sparks = 260 + (pf(0.5) * 200.0) as usize;
    for k in 0..n_sparks {
        let t = (k as f32 + r.f()) / n_sparks as f32;
        let dist = 0.25 + t.powf(0.7) * 0.75;
        let spread = 0.12 + t * 0.45;
        let ang = drift + r.range(-spread, spread);
        let (x, y) = (gx + dist * ang.cos() + r.range(-0.03, 0.03), gy + dist * ang.sin() + r.range(-0.03, 0.03));
        if x.abs() > 0.97 || y.abs() > 0.97 {
            continue;
        }
        let one = b(idx);
        idx += 1;
        let f = (r.next() % count as u64) as u8;
        dots.push(Dot { x, y, r: r.range(0.003, 0.0075) * if one { 1.35 } else { 1.0 }, one, a: (1.0 - t * 0.85).max(0.12), f });
    }
    let mut grid = vec![Vec::new(); GRID * GRID];
    for (i, d) in dots.iter().enumerate() {
        grid_add(&mut grid, i, d.x, d.y, d.r + 0.002);
    }

    // ---- Line lily: the same kind of group, inside the ring of dashes.
    let mut r = Rng::new(bytes, 14);
    let places = layout(&mut r, 0.86);
    let inks = colours(&mut r, places.len(), INKS.len(), false);
    let mut line_flowers = Vec::new();
    let mut line_petals = Vec::new();
    for (k, &(cx, cy, s)) in places.iter().enumerate() {
        let hue = INKS[inks[k]] + r.range(-8.0, 8.0);
        line_flowers.push(Flower { cx, cy, s, col: hsv(hue, 0.6, 0.55), hue });
        for pt in petals(&mut r, cx, cy, 0.95 * s, s, n_petals) {
            line_petals.push((k, pt));
        }
    }

    LilyGeo { gold_flowers, gold_petals, gold_dots: dots, gold_grid: grid, line_flowers, line_petals }
}

// ================================================================ backgrounds

pub(crate) fn background(style: Style, p: &Params, x: f32, y: f32) -> Option<[f32; 3]> {
    let r = (x * x + y * y).sqrt();
    Some(match style {
        Style::LilyGold => {
            let g = p.lily();
            let tint = g.gold_flowers.first().map(|f| f.col).unwrap_or(METALS[0]);
            let warm = mix([0.1, 0.08, 0.05], scale(tint, 0.13), 0.55);
            mix(warm, [0.022, 0.018, 0.016], (r / 1.35).min(1.0))
        }
        Style::LilyLine => mix([0.985, 0.975, 0.955], [0.93, 0.92, 0.9], (r / 1.4).min(1.0)),
        _ => return None,
    })
}

// ================================================================ gold lily

pub(crate) fn gold_lily(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let g = p.lily();
    let mut col = [0.0; 3];
    let mut a = 0.0;
    let tint = |f: usize| mix(g.gold_flowers[f].col, p.palette[0], 0.1);
    for (fi, fl) in g.gold_flowers.iter().enumerate() {
        let (dx, dy) = (x - fl.cx, y - fl.cy);
        if dx * dx + dy * dy > (fl.s + 0.1).powi(2) {
            continue;
        }
        // A faint glow behind the petals.
        let mut inside = f32::MAX;
        for (f, pt) in &g.gold_petals {
            if *f == fi {
                inside = inside.min(pt.sd(x, y));
            }
        }
        if inside < 0.06 {
            over(&mut col, &mut a, (scale(tint(fi), 0.5), (1.0 - smooth(-0.04, 0.06, inside)) * 0.12));
        }
        // Stamens from the centre, one between each pair of petals.
        let gc = tint(fi);
        let n = g.gold_petals.iter().filter(|(f, _)| *f == fi).count().max(1);
        for (k, (_, pt)) in g.gold_petals.iter().filter(|(f, _)| *f == fi).enumerate() {
            let ang = pt.ang + PI / n as f32;
            let len = (0.28 + 0.05 * (k % 3) as f32) * fl.s;
            let (ex, ey) = (fl.cx + len * ang.cos(), fl.cy + len * ang.sin());
            let d = seg_dist(x, y, fl.cx, fl.cy, ex, ey);
            over(&mut col, &mut a, (scale(gc, 0.8), stroke(d, 0.0025) * 0.8));
            let da = ((x - ex).powi(2) + (y - ey).powi(2)).sqrt();
            over(&mut col, &mut a, (mix(gc, [1.0; 3], 0.3), fill(da - 0.012 * fl.s.sqrt())));
        }
    }
    // The dots.
    if let Some(c) = cell(x, y) {
        for &i in &g.gold_grid[c] {
            let d = g.gold_dots[i as usize];
            let dd = ((x - d.x).powi(2) + (y - d.y).powi(2)).sqrt();
            if dd > d.r + E {
                continue;
            }
            let gc = tint(d.f as usize);
            let c = if d.one { mix(gc, [1.0, 0.97, 0.9], 0.35) } else { scale(gc, 0.78) };
            over(&mut col, &mut a, (c, fill(dd - d.r) * d.a));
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
    // Ring of dashes: one per bit, long for a 1, running through the inks
    // of the lilies.
    let n = p.bits.len().max(1);
    if r > 0.86 && r < 0.97 {
        let ti = (y.atan2(x) / TAU + 0.25).rem_euclid(1.0) * n as f32;
        let i = ti as usize;
        let one = bit(p, i);
        let outer = if one { 0.955 } else { 0.91 };
        if (ti.fract() - 0.5).abs() < 0.28 && r < outer {
            let t = i as f32 / n as f32 * g.line_flowers.len() as f32;
            let k = (t as usize).min(g.line_flowers.len() - 1);
            let next = (k + 1) % g.line_flowers.len();
            let (h0, h1) = (g.line_flowers[k].hue, g.line_flowers[next].hue);
            let hue = if g.line_flowers.len() == 1 { h0 + 60.0 * (t * TAU).sin() } else { h0 + (h1 - h0) * smooth(0.5, 1.0, t.fract()) };
            over(&mut col, &mut a, (hsv(hue, 0.55, 0.58), 0.95));
        }
        return (col, a);
    }
    // Nested outlines inside each petal, in its lily's ink.
    for (k, (fi, pt)) in g.line_petals.iter().enumerate() {
        let fl = &g.line_flowers[*fi];
        let (dx, dy) = (x - fl.cx, y - fl.cy);
        if dx * dx + dy * dy > fl.s * fl.s {
            continue;
        }
        let (u, v) = pt.local(x, y);
        let d = pt.sd(x, y);
        if d > 0.01 || u <= 0.0 {
            continue;
        }
        let c = hsv(fl.hue + 14.0 * (k % 4) as f32 + p.extra[1] * 20.0, 0.6, 0.55);
        // Outline plus contours inside, fading inwards.
        let gap = 0.022 * fl.s.max(0.5);
        let depth = -d;
        let ring = (depth / gap).fract();
        let k2 = (depth / gap).floor();
        let line = stroke(ring - 0.5, 0.06) * (1.0 - smooth(0.0, 4.0 * gap, depth)) * 0.8;
        let edge = stroke(d, 0.0022);
        let fade = 0.35 + 0.65 * (1.0 - k2 / 5.0).max(0.0);
        over(&mut col, &mut a, (c, (edge + line * fade).min(1.0)));
        // The midrib.
        if u > 0.05 && u < 0.92 {
            over(&mut col, &mut a, (scale(c, 0.85), stroke(v, 0.0016) * 0.8));
        }
    }
    // Stamens, one between each pair of petals.
    for (fi, fl) in g.line_flowers.iter().enumerate() {
        let c = hsv(fl.hue + 180.0 + p.extra[2] * 40.0, 0.5, 0.55);
        let mine: Vec<&Petal> = g.line_petals.iter().filter(|(f, _)| *f == fi).map(|(_, pt)| pt).collect();
        let n = mine.len().max(1);
        for (k, pt) in mine.iter().enumerate() {
            let ang = pt.ang + PI / n as f32;
            let len = (0.4 + 0.05 * (k % 2) as f32) * fl.s;
            let (ex, ey) = (fl.cx + len * ang.cos(), fl.cy + len * ang.sin());
            over(&mut col, &mut a, (c, stroke(seg_dist(x, y, fl.cx, fl.cy, ex, ey), 0.0018)));
            let dd = ((x - ex).powi(2) + (y - ey).powi(2)).sqrt();
            over(&mut col, &mut a, (c, fill(dd - 0.014 * fl.s.sqrt())));
        }
    }
    (col, a)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every gold picture has at least one dot per bit, for any size.
    #[test]
    fn gold_dots_spell_every_bit() {
        for seed in 0..24u8 {
            let bytes: Vec<u8> = (0..32u8).map(|i| i.wrapping_mul(37).wrapping_add(seed.wrapping_mul(91))).collect();
            for n in [256usize, 512] {
                let bits: Vec<bool> = (0..n).map(|i| bytes[i / 8 % 32] >> (i % 8) & 1 == 1).collect();
                for size in [10u64, 5_000, 2_000_000, 900_000_000] {
                    let g = geo(&bytes, &bits, &[], size);
                    assert!(g.gold_dots.len() >= n);
                    assert!((5..=9).contains(&petal_count(size)));
                }
            }
        }
    }
}
