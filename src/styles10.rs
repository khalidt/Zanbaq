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

//! X-ray lily: an open lily seen as if X-rayed: see-through petals that glow
//! at their edges and folds, fine veins running from the heart to every tip,
//! bright filaments and dark anthers. The shape is fixed; every vein is one
//! bit of the hash (a full, bright vein for a 1, a short, faint one for a 0),
//! and the hash tints the light.
//!
//! Coordinates: x, y in -1..1 across the picture, y pointing down.

use crate::render::{mix, smooth, Params};
use crate::styles::{over, seg_dist};
use std::f32::consts::PI;

/// From the drawing's pixel grid (1200 px) to -1..1.
fn n(px: f32, py: f32) -> (f32, f32) {
    ((px - 590.0) / 560.0, (py - 600.0) / 560.0)
}

/// One petal: from the heart to its tip along a gently bent line, its
/// widest half width, how much wider one side is, and how wavy its edge is.
pub(crate) struct Petal {
    c: (f32, f32),
    dir: (f32, f32),
    len: f32,
    /// Sideways bend at the middle (the control point's pull).
    bow: f32,
    wide: f32,
    skew: f32,
    wave: f32,
    phase: f32,
    lo: (f32, f32),
    hi: (f32, f32),
    /// Where its veins sit across it (-1..1) and which bit each one is.
    veins: Vec<(f32, usize)>,
}

impl Petal {
    fn new(c: (f32, f32), mid: (f32, f32), tip: (f32, f32), wide: f32, skew: f32, wave: f32, phase: f32) -> Petal {
        let (c, mid, tip) = (n(c.0, c.1), n(mid.0, mid.1), n(tip.0, tip.1));
        let (dx, dy) = (tip.0 - c.0, tip.1 - c.1);
        let len = (dx * dx + dy * dy).sqrt();
        let dir = (dx / len, dy / len);
        // How far the middle point sits off the straight line (a quadratic
        // curve bends half as far as its control point).
        let (mx, my) = (mid.0 - c.0, mid.1 - c.1);
        let bow = (-mx * dir.1 + my * dir.0) * 0.5;
        let w = wide / 560.0;
        let m = w * 1.4 + bow.abs();
        let lo = (c.0.min(tip.0) - m, c.1.min(tip.1) - m);
        let hi = (c.0.max(tip.0) + m, c.1.max(tip.1) + m);
        Petal { c, dir, len, bow, wide: w, skew, wave, phase, lo, hi, veins: Vec::new() }
    }

    /// Along (0 at the heart, 1 at the tip) and signed distance across.
    fn local(&self, x: f32, y: f32) -> (f32, f32) {
        let (px, py) = (x - self.c.0, y - self.c.1);
        let a = px * self.dir.0 + py * self.dir.1;
        let b = -px * self.dir.1 + py * self.dir.0;
        let u = a / self.len;
        (u, b - 4.0 * self.bow * u * (1.0 - u))
    }

    /// Half width at `u` on one side (+1 or -1): narrow at the heart, wide in
    /// the middle, rounding to the tip, with a gentle wave.
    fn half(&self, u: f32, side: f32) -> f32 {
        if u <= 0.0 || u >= 1.0 {
            return 0.0;
        }
        // Widest near the middle, then a soft point.
        let prof = u.powf(0.6) * (1.0 - u).max(0.0).powf(0.55) * 2.15;
        self.wide * prof * (1.0 + side * self.skew) * (1.0 + self.wave * (u * 17.0 + self.phase).sin() * u)
    }
}

pub(crate) struct XrayGeo {
    petals: Vec<Petal>,
    heart: (f32, f32),
    /// Filaments: (end x, end y, bend), and the dark anthers: (centre x,
    /// centre y, angle, half length, half width).
    filaments: Vec<(f32, f32, f32)>,
    anthers: Vec<(f32, f32, f32, f32, f32)>,
    tint: [f32; 3],
}

/// Light colours: white (most often), ice, rose, gold, violet and mint.
const TINTS: [[f32; 3]; 8] = [
    [0.96, 0.97, 1.0],
    [0.96, 0.97, 1.0],
    [0.96, 0.97, 1.0],
    [0.72, 0.88, 1.0],
    [1.0, 0.8, 0.88],
    [1.0, 0.88, 0.66],
    [0.86, 0.78, 1.0],
    [0.74, 1.0, 0.9],
];

pub(crate) fn geo(bytes: &[u8], bits: usize) -> XrayGeo {
    let c = (548.0, 655.0);
    let mut petals = vec![
        // Top petal, curling over at its tip.
        Petal::new(c, (480.0, 420.0), (430.0, 165.0), 150.0, 0.18, 0.03, 0.4),
        // Upper right, the widest.
        Petal::new(c, (700.0, 400.0), (880.0, 235.0), 200.0, -0.2, 0.04, 1.7),
        // Right, curling down at the end.
        Petal::new(c, (840.0, 630.0), (1000.0, 790.0), 150.0, 0.22, 0.035, 2.6),
        // Left.
        Petal::new(c, (340.0, 530.0), (165.0, 595.0), 145.0, -0.15, 0.03, 0.9),
        // Lower left.
        Petal::new(c, (430.0, 790.0), (262.0, 885.0), 140.0, 0.15, 0.03, 3.3),
        // Lower right, the front petal.
        Petal::new(c, (720.0, 850.0), (640.0, 995.0), 190.0, -0.25, 0.04, 5.1),
    ];
    // One vein per bit, shared out by petal width.
    let total: f32 = petals.iter().map(|p| p.wide * p.len).sum();
    let bits = bits.max(1);
    let mut k = 0;
    let count = petals.len();
    for (i, p) in petals.iter_mut().enumerate() {
        let m = if i + 1 == count { bits - k } else { ((p.wide * p.len / total) * bits as f32).round() as usize };
        let m = m.min(bits - k).max(1);
        p.veins = (0..m).map(|j| ((j as f32 + 0.5) / m as f32 * 1.9 - 0.95, (k + j) % bits)).collect();
        k += m;
    }
    let heart = n(c.0, c.1);
    let anthers = [(625.0, 530.0, -92.0, 78.0), (727.0, 492.0, -100.0, 30.0), (757.0, 518.0, -108.0, 46.0), (764.0, 586.0, -118.0, 52.0), (748.0, 625.0, -125.0, 38.0)]
        .iter()
        .map(|&(x, y, a, l)| {
            let (cx, cy) = n(x, y);
            (cx, cy, a * PI / 180.0, l / 560.0, 8.0 / 560.0)
        })
        .collect::<Vec<_>>();
    let filaments = anthers
        .iter()
        .map(|&(cx, cy, a, l, _)| (cx - a.cos() * l, cy - a.sin() * l, 0.06))
        .chain([(n(780.0, 640.0).0, n(780.0, 640.0).1, -0.04)])
        .collect();
    let mut h = 0u64;
    for &b in bytes {
        h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01B3);
    }
    let tint = TINTS[(h >> 7) as usize % TINTS.len()];
    XrayGeo { petals, heart, filaments, anthers, tint }
}

pub(crate) fn background(p: &Params, x: f32, y: f32) -> [f32; 3] {
    let g = p.xray();
    let r = (x * x + y * y).sqrt();
    // Black, with the faintest halo of the light behind the flower.
    mix([0.0; 3], g.tint, 0.035 * (1.0 - smooth(0.0, 1.1, r)))
}

pub(crate) fn xray_lily(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let g = p.xray();
    let bit = |i: usize| !p.bits.is_empty() && p.bits[i % p.bits.len()];
    // Light adds up where petals overlap, as in an X-ray.
    let mut light = 0.0f32;
    for pt in &g.petals {
        if x < pt.lo.0 || x > pt.hi.0 || y < pt.lo.1 || y > pt.hi.1 {
            continue;
        }
        let (u, v) = pt.local(x, y);
        if u <= 0.0 || u >= 1.0 {
            continue;
        }
        let side = if v >= 0.0 { 1.0 } else { -1.0 };
        let hw = pt.half(u, side);
        let d = hw - v.abs();
        if d < -0.004 {
            continue;
        }
        let cover = smooth(-0.004, 0.002, d);
        // The thin body of the petal, brighter towards the heart.
        let mut l = 0.2 + 0.22 * (1.0 - u) * (1.0 - u);
        // The glowing rim, wider where the petal rolls over near its tip.
        let roll = smooth(0.7, 0.95, u);
        l += 0.9 * (1.0 - smooth(0.0, 0.012 + 0.02 * roll, d));
        l += 0.35 * (1.0 - smooth(0.0, 0.05, d));
        // The fold of the curling tip: a second bright line inside the rim.
        if roll > 0.0 {
            let fold = (d - 0.035 * roll).abs();
            l += 0.5 * roll * (1.0 - smooth(0.0, 0.006, fold));
        }
        // The midrib: a soft bright groove.
        l += 0.45 * (1.0 - smooth(0.0, 0.01 + 0.01 * (1.0 - u), v.abs())) * (1.0 - smooth(0.75, 1.0, u));
        // Veins: one per bit, running from the heart towards the tip.
        let across = (v / hw.max(1e-4)).clamp(-1.0, 1.0);
        let m = pt.veins.len();
        if m > 0 {
            let j = (((across + 0.95) / 1.9) * m as f32 - 0.5).round().clamp(0.0, m as f32 - 1.0) as usize;
            for jj in j.saturating_sub(1)..(j + 2).min(m) {
                let (va, bi) = pt.veins[jj];
                let dist = (across - va).abs() * hw;
                let one = bit(bi);
                let reach = if one { 0.97 } else { 0.62 };
                if u < reach {
                    let w = 0.0011 + 0.0009 * (1.0 - u);
                    let strength = if one { 0.36 } else { 0.07 };
                    l += strength * (1.0 - smooth(w * 0.5, w * 1.6, dist)) * smooth(0.04, 0.14, u) * (1.0 - smooth(reach - 0.08, reach, u));
                }
            }
        }
        light += l * cover;
    }
    // The heart glows.
    let (hx, hy) = (x - g.heart.0, y - g.heart.1);
    let hr = (hx * hx + hy * hy).sqrt();
    light += 1.2 * (-(hr / 0.055).powi(2)).exp() + 0.3 * (-(hr / 0.17).powi(2)).exp();
    // Filaments: bright curves from the heart.
    for &(ex, ey, bend) in &g.filaments {
        let (mx, my) = ((g.heart.0 + ex) * 0.5 - (ey - g.heart.1) * bend, (g.heart.1 + ey) * 0.5 + (ex - g.heart.0) * bend);
        let d = seg_dist(x, y, g.heart.0, g.heart.1, mx, my).min(seg_dist(x, y, mx, my, ex, ey));
        light += 1.1 * (1.0 - smooth(0.0025, 0.0065, d)) + 0.3 * (1.0 - smooth(0.0, 0.025, d));
    }
    let a = 1.0 - (-light * 1.1).exp();
    let mut col = g.tint;
    let mut alpha = a;
    // Dark anthers on top.
    for &(cx, cy, ang, l, w) in &g.anthers {
        let (s, c) = ang.sin_cos();
        let (lx, ly) = (x - cx, y - cy);
        let (pa, pb) = (lx * c + ly * s, -lx * s + ly * c);
        let along = (pa.abs() - (l - w)).max(0.0);
        let d = (along * along + pb * pb).sqrt() - w;
        let k = 1.0 - smooth(-0.002, 0.002, d);
        over(&mut col, &mut alpha, ([0.02, 0.02, 0.025], k * 0.95));
    }
    (col, alpha.min(1.0))
}
