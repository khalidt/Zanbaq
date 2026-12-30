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

//! More styles: Color burst and Analytics ring.
//!
//! * Color burst: spikes in gold, pink and violet around a ring of coloured
//!   blocks; every bit is a spike, the 1s reach further, glow at the tip and
//!   are joined by a zig-zag line.
//! * Analytics ring: blue and orange lollipop lines on a light chart, with an
//!   outer ring of ticks spelling every bit (tall blue = 1, short orange = 0).
//!
//! Coordinates: x, y in -1..1 across the square picture, y pointing down.

use crate::render::{mix, smooth, Params};
use crate::styles::{hash2, over, seg_dist, turn};
use std::f32::consts::TAU;

/// Background behind these styles (None: use the shared dark background).
pub(crate) fn background(style: crate::styles::Style, _p: &Params, x: f32, y: f32) -> Option<[f32; 3]> {
    use crate::styles::Style as S;
    let r = (x * x + y * y).sqrt();
    Some(match style {
        S::ColorBurst => mix([0.05, 0.06, 0.03], [0.02, 0.02, 0.02], (r / 1.4).min(1.0)),
        S::AnalyticsRing => mix([0.95, 0.95, 0.96], [0.9, 0.9, 0.92], (r / 1.4).min(1.0)),
        _ => return None,
    })
}

// ---------------------------------------------------------------- Color burst

/// Gold at the top, blue-violet at the bottom, pink on the left.
fn burst_colour(p: &Params, t: f32) -> [f32; 3] {
    let stops: [(f32, [f32; 3]); 6] = [
        (0.0, [1.0, 0.8, 0.48]),
        (0.25, [0.98, 0.6, 0.48]),
        (0.5, [0.5, 0.55, 1.0]),
        (0.65, [0.65, 0.45, 0.92]),
        (0.8, [0.93, 0.45, 0.72]),
        (1.0, [1.0, 0.8, 0.48]),
    ];
    let t = t.rem_euclid(1.0);
    let mut c = stops[0].1;
    for w in stops.windows(2) {
        if t >= w[0].0 && t <= w[1].0 {
            c = mix(w[0].1, w[1].1, smooth(0.0, 1.0, (t - w[0].0) / (w[1].0 - w[0].0)));
        }
    }
    mix(c, p.palette[0], 0.12)
}

pub(crate) fn color_burst(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let r = (x * x + y * y).sqrt();
    let t = turn(x, y);
    let mut col = [0.0; 3];
    let mut a = 0.0;
    let grid = [0.6, 0.42, 0.75];
    // Faint polar grid.
    if r > 0.3 && r < 0.92 {
        let ringd = ((r * 10.0).fract() - 0.5).abs() / 10.0;
        let spoke = ((t * 40.0).fract() - 0.5).abs() / 40.0 * TAU * r;
        if 0.05 - ringd < 0.0012 || 0.5 / 40.0 * TAU * r - spoke < 0.0012 {
            over(&mut col, &mut a, (grid, 0.25));
        }
    }
    // Warm dust.
    if r > 0.24 && r < 0.8 {
        let g = 110.0;
        let (cx, cy) = ((x + 1.0) * g * 0.5, (y + 1.0) * g * 0.5);
        if hash2(cx as i32, cy as i32, 40 + p.bytes[11 % p.bytes.len()] as i32) < 0.12 {
            let d = ((cx.fract() - 0.5).powi(2) + (cy.fract() - 0.5).powi(2)).sqrt();
            over(&mut col, &mut a, ([0.95, 0.55, 0.25], (1.0 - smooth(0.08, 0.16, d)) * 0.6));
        }
    }
    // Spikes, one per bit.
    let nb = p.bits.len();
    let len_of = |i: usize| {
        let on = p.bits[i];
        0.27 + 0.36 * p.profile[i * p.profile.len() / nb]
            + if on { 0.12 + 0.24 * p.bytes[i % p.bytes.len()] as f32 / 255.0 } else { 0.0 }
    };
    let tip = |i: usize| {
        let ang = (i as f32 + 0.5) / nb as f32 * TAU;
        let l = len_of(i);
        (l * ang.sin(), -l * ang.cos())
    };
    let fi = (t * nb as f32).floor() as i32;
    for di in -2i32..=2 {
        let i = ((fi + di).rem_euclid(nb as i32)) as usize;
        let ti = (i as f32 + 0.5) / nb as f32;
        let c = burst_colour(p, ti);
        let mut dt = (t - ti).abs();
        dt = dt.min(1.0 - dt);
        let dist = dt * TAU * r;
        let len = len_of(i);
        if di.abs() <= 1 && r > 0.24 && r < len {
            let along = (r - 0.24) / (len - 0.24);
            let w = 0.0018 + 0.002 * (1.0 - along);
            over(&mut col, &mut a, (c, (1.0 - smooth(w * 0.5, w, dist)) * (0.35 + 0.6 * along)));
        }
        if p.bits[i] {
            let (tx, ty) = tip(i);
            let d = ((x - tx).powi(2) + (y - ty).powi(2)).sqrt();
            let core = 1.0 - smooth(0.003, 0.006, d);
            let glow = (-(d * d) / 0.0005).exp() * 0.5;
            over(&mut col, &mut a, (mix(c, [1.0; 3], 0.35), (core + glow * (1.0 - core)).min(1.0)));
            // Zig-zag to the next 1.
            let j = (i + 1) % nb;
            if p.bits[j] {
                let (ux, uy) = tip(j);
                let ds = seg_dist(x, y, tx, ty, ux, uy);
                over(&mut col, &mut a, (c, (1.0 - smooth(0.0012, 0.0024, ds)) * 0.7));
            }
        }
    }
    // Inner ring of blocks: one per DNA base, coloured and sized by the base.
    if (0.16..0.235).contains(&r) {
        let n = p.bases.len();
        let f = t * n as f32;
        let i = (f.floor() as usize) % n;
        let b = p.bases[i] as usize;
        let reach = 0.175 + 0.015 * (b as f32 + 1.0);
        if r < reach && (0.08..0.92).contains(&f.fract()) {
            let c = [burst_colour(p, 0.0), burst_colour(p, 0.8), burst_colour(p, 0.6), [0.16, 0.13, 0.2]][b];
            over(&mut col, &mut a, (c, 0.95));
        }
    }
    if (r - 0.157).abs() < 0.003 || (r - 0.238).abs() < 0.003 {
        over(&mut col, &mut a, ([0.1, 0.09, 0.11], 1.0));
    }
    (col, a)
}

// ---------------------------------------------------------------- Analytics ring

pub(crate) fn analytics_ring(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let r = (x * x + y * y).sqrt();
    let t = turn(x, y);
    let blue = mix([0.25, 0.56, 0.9], p.palette[1], 0.1);
    let orange = mix([0.93, 0.4, 0.2], p.palette[0], 0.1);
    let mut col = [0.0; 3];
    let mut a = 0.0;
    // Light blue polar grid.
    if r > 0.34 && r < 0.88 {
        let ringd = ((r * 10.0).fract() - 0.5).abs() / 10.0;
        let spoke = ((t * 36.0).fract() - 0.5).abs() / 36.0 * TAU * r;
        if 0.05 - ringd < 0.0012 || 0.5 / 36.0 * TAU * r - spoke < 0.0012 {
            over(&mut col, &mut a, (blue, 0.28));
        }
    }
    // Blue and orange sectors, from the hash.
    let e = &p.extra;
    let k = 3.0 + (p.bytes[12 % p.bytes.len()] % 4) as f32;
    let sector = |tt: f32| (tt * TAU * k + e[6] * TAU).sin() + 0.6 * (tt * TAU * 7.0 + e[7] * TAU).sin() > 0.0;
    // Lollipops: a thin line out from the ring, ending in a node.
    const N: usize = 200;
    let len_of = |i: usize| {
        let b = p.bytes[(i * 7) % p.bytes.len()] as f32 / 255.0;
        0.45 + 0.36 * (0.6 * p.profile[i * p.profile.len() / N] + 0.4 * b)
    };
    let fi = (t * N as f32).floor() as i32;
    for di in -1i32..=1 {
        let i = ((fi + di).rem_euclid(N as i32)) as usize;
        let ti = (i as f32 + 0.5) / N as f32;
        let c = if sector(ti) { blue } else { orange };
        let mut dt = (t - ti).abs();
        dt = dt.min(1.0 - dt);
        let dist = dt * TAU * r;
        let len = len_of(i);
        if r > 0.38 && r < len {
            over(&mut col, &mut a, (c, (1.0 - smooth(0.0008, 0.0018, dist)) * 0.55));
        }
        let ang = ti * TAU;
        let size = 0.004 + 0.007 * p.bytes[(i * 3 + 1) % p.bytes.len()] as f32 / 255.0;
        for kk in [len, 0.38 + (len - 0.38) * hash2(i as i32, 2, 3)] {
            let (nx, ny) = (kk * ang.sin(), -kk * ang.cos());
            let d = ((x - nx).powi(2) + (y - ny).powi(2)).sqrt();
            if d < size * 2.5 {
                over(&mut col, &mut a, (c, (1.0 - smooth(size * 1.6, size * 2.4, d)) * 0.25));
                over(&mut col, &mut a, (c, 1.0 - smooth(size * 0.8, size, d)));
            }
        }
    }
    // Faint dots inside the ring.
    if r > 0.28 && r < 0.38 {
        let rr = ((r - 0.28) / 0.02).round() * 0.02 + 0.28;
        let n = (TAU * rr / 0.016) as usize;
        let f = t * n as f32;
        let ac = (f.round() / n as f32) * TAU;
        let d = ((x - rr * ac.sin()).powi(2) + (y + rr * ac.cos()).powi(2)).sqrt();
        let c = if sector(t) { blue } else { orange };
        over(&mut col, &mut a, (c, (1.0 - smooth(0.002, 0.0035, d)) * 0.18));
    }
    // Outer ticks: every bit of the hash, tall blue for 1, short orange for 0.
    if (0.9..0.97).contains(&r) {
        let nb = p.bits.len();
        let f = t * nb as f32;
        let i = (f.floor() as usize) % nb;
        if (0.25..0.75).contains(&f.fract()) {
            let on = p.bits[i];
            let (lo, hi) = if on { (0.9, 0.965) } else { (0.915, 0.945) };
            if r > lo && r < hi {
                over(&mut col, &mut a, (if on { blue } else { orange }, 0.9));
            }
        }
    }
    (col, a)
}
