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

//! Data-art styles (part 2): Vortex, Contours, Confetti, Orbits, Binary
//! print and Pixel cloud. Each still spells out the whole
//! hash: dashes, a barcode, lit tiles, white/gold dots, digits or tile sizes.
//!
//! Coordinates: x, y in -1..1 across the square picture, y pointing down.

use crate::render::{mix, scale, smooth, Params};
use crate::styles::{hash2, over, turn};
use crate::styles3::glyph;
use std::f32::consts::TAU;

/// Background behind these styles (None: use the shared dark background).
pub(crate) fn background(style: crate::styles::Style, _p: &Params, x: f32, y: f32) -> Option<[f32; 3]> {
    use crate::styles::Style as S;
    let r = (x * x + y * y).sqrt();
    let vign = 1.0 - 0.3 * (r / 1.4).min(1.0);
    Some(match style {
        S::Vortex | S::Orbits => scale([0.015, 0.015, 0.02], vign),
        S::Contours => scale([0.03, 0.04, 0.06], vign),
        S::Confetti => scale([0.03, 0.04, 0.07], vign),
        // These two sit on paper, like the printed originals.
        S::BinaryPrint | S::PixelCloud => mix([0.985, 0.985, 0.99], [0.93, 0.94, 0.96], (r / 1.4).min(1.0)),
        _ => return None,
    })
}

// ---------------------------------------------------------------- Vortex

pub(crate) fn vortex(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let r = (x * x + y * y).sqrt();
    let th = y.atan2(x);
    let t = turn(x, y);
    let e = &p.extra;
    let lobes = 9.0 + (p.bytes[0] % 5) as f32;
    let rin = 0.3 + 0.025 * (lobes * th + e[10] * TAU).sin();
    let rout = 0.6 + 0.035 * (lobes * th + 0.6 + e[10] * TAU).sin() + 0.02 * (5.0 * th + e[11] * TAU).sin();
    let mut col = [0.0; 3];
    let mut a = 0.0;
    // Soft colours that change around the ring.
    let seg = |tt: f32| {
        let cols = [[0.9, 0.55, 0.6], [0.95, 0.85, 0.5], [0.55, 0.65, 0.95], [0.85, 0.85, 0.9], [0.8, 0.5, 0.75]];
        let f = (tt + e[12]).rem_euclid(1.0) * 5.0;
        let i = f.floor() as usize % 5;
        mix(mix(cols[i], cols[(i + 1) % 5], smooth(0.0, 1.0, f.fract())), p.palette[i % 3], 0.2)
    };
    // The swirling band of strands.
    if r > rin && r < rout {
        let along = (r - rin) / (rout - rin);
        let phase = th / TAU + along * 0.35;
        let strand = ((phase * 140.0).fract() - 0.5).abs();
        let line = 1.0 - smooth(0.12, 0.3, strand);
        let c = seg(t + along * 0.1);
        over(&mut col, &mut a, (scale(c, 0.35 + 0.65 * along), line * (0.25 + 0.5 * along)));
    }
    // Bright dots along the outer and inner edges.
    for (rr, k) in [(rout, 1.0), (rin, 0.6)] {
        let d = (r - rr).abs();
        if d < 0.012 {
            let h = hash2((t * 900.0) as i32, (d * 300.0) as i32, 3);
            if h < 0.5 {
                over(&mut col, &mut a, (seg(t), (1.0 - smooth(0.002, 0.008, d)) * k));
            }
        }
    }
    // The calm centre: fine spiral threads and a white point.
    if r < rin - 0.01 {
        let s = ((th / TAU + r.max(1e-3).ln() * 0.9) * 60.0).fract();
        let line = 1.0 - smooth(0.05, 0.2, (s - 0.5).abs());
        over(&mut col, &mut a, ([0.8, 0.8, 0.85], line * 0.13));
    }
    if r < 0.014 {
        over(&mut col, &mut a, ([1.0; 3], 1.0 - smooth(0.01, 0.014, r)));
    }
    // Outside: one short dash per bit, drawn only for 1s.
    if r > 0.68 && r < 0.97 {
        let nb = p.bits.len();
        let f = t * nb as f32;
        let i = (f.floor() as usize) % nb;
        if p.bits[i] {
            let h = hash2(i as i32, 5, p.bytes[i % p.bytes.len()] as i32);
            let r0 = 0.7 + 0.18 * h;
            let len = 0.03 + 0.06 * hash2(i as i32, 9, 1);
            let dist = (f.fract() - 0.5).abs() / nb as f32 * TAU * r;
            if r > r0 && r < r0 + len {
                over(&mut col, &mut a, (seg(t), (1.0 - smooth(0.0012, 0.0025, dist)) * 0.8));
            }
        }
    }
    (col, a)
}

// ---------------------------------------------------------------- Contours

pub(crate) fn contours(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let mut col = [0.0; 3];
    let mut a = 0.0;
    let line_cols = [[0.42, 0.55, 0.85], [0.8, 0.4, 0.45], [0.85, 0.65, 0.3], [0.35, 0.7, 0.6], [0.5, 0.45, 0.85]];
    // Wavy rings: each shaped by three harmonics from the hash bytes.
    let (cx, cy) = (x, y + 0.08);
    let r = (cx * cx + cy * cy).sqrt();
    let th = cy.atan2(cx);
    let n = p.bytes.len();
    const M: usize = 22;
    for m in 0..M {
        let base = 0.1 + m as f32 * (0.7 / M as f32);
        let mut rr = 0.0;
        for (k, h) in [(3.0f32, 0usize), (5.0, 1), (7.0, 2)] {
            let b1 = p.bytes[(m * 3 + h) % n] as f32 / 255.0;
            let b2 = p.bytes[(m * 5 + h + 7) % n] as f32 / 255.0;
            rr += (0.02 + 0.05 * b1) * (k * th + b2 * TAU).sin();
        }
        let rm = base * (1.0 + rr);
        let d = (r - rm).abs();
        if d < 0.006 {
            let c = mix(line_cols[m % 5], p.palette[m % 3], 0.2);
            over(&mut col, &mut a, (c, 1.0 - smooth(0.0016, 0.003, d)));
        }
    }
    // The barcode: every bit of the hash, tall bar = 1.
    let (bx0, bx1, by0, by1) = (-0.86f32, 0.86f32, 0.84f32, 0.92f32);
    if x > bx0 - 0.02 && x < bx1 + 0.02 && y > by0 - 0.015 && y < by1 + 0.015 {
        let edge = (x.max(bx0 - 0.02) - (bx0 - 0.02)).min((bx1 + 0.02) - x).min(y - (by0 - 0.015)).min((by1 + 0.015) - y);
        over(&mut col, &mut a, ([0.08, 0.1, 0.16], 0.9));
        if edge < 0.003 {
            over(&mut col, &mut a, ([0.25, 0.28, 0.4], 0.9));
        }
        if x > bx0 && x < bx1 {
            let nb = p.bits.len();
            let f = (x - bx0) / (bx1 - bx0) * nb as f32;
            let i = (f.floor() as usize).min(nb - 1);
            let lavender = mix([0.62, 0.6, 0.98], p.palette[1], 0.15);
            if (0.2..0.8).contains(&f.fract()) {
                if p.bits[i] && y > by0 + 0.008 && y < by1 - 0.008 {
                    over(&mut col, &mut a, (lavender, 1.0));
                } else if (y - (by0 + by1) * 0.5).abs() < 0.004 {
                    over(&mut col, &mut a, ([0.3, 0.32, 0.42], 1.0));
                }
            }
        }
    }
    (col, a)
}

// ---------------------------------------------------------------- Confetti

pub(crate) fn confetti(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    const G: usize = 30;
    let half = 0.95;
    if x.abs() >= half || y.abs() >= half {
        return ([0.0; 3], 0.0);
    }
    let cell = 2.0 * half / G as f32;
    let (fx, fy) = ((x + half) / cell, (y + half) / cell);
    let mut col = [0.0; 3];
    let mut a = 0.0;
    let seed = p.bytes[5] as i32 * 7 + p.bytes[6] as i32;
    // Look at this cell and its neighbours, since rectangles can spill over.
    for dj in -1i32..=1 {
        for di in -1i32..=1 {
            let (i, j) = (fx.floor() as i32 + di, fy.floor() as i32 + dj);
            if i < 0 || j < 0 || i >= G as i32 || j >= G as i32 {
                continue;
            }
            let k = j as usize * G + i as usize;
            let w = 0.25 + 0.75 * hash2(i, j, seed);
            let h = 0.25 + 0.75 * hash2(i, j, seed + 1);
            let ox = (hash2(i, j, seed + 2) - 0.5) * 0.6;
            let oy = (hash2(i, j, seed + 3) - 0.5) * 0.6;
            let (cxm, cym) = (i as f32 + 0.5 + ox, j as f32 + 0.5 + oy);
            if (fx - cxm).abs() < w * 0.5 && (fy - cym).abs() < h * 0.5 {
                // Lit (lavender) for a 1 bit, dark slate for a 0.
                let lit = p.bits[k % p.bits.len()];
                let c = if lit {
                    scale(mix([0.6, 0.55, 0.95], p.palette[1], 0.2), 0.8 + 0.25 * hash2(i, j, seed + 4))
                } else {
                    mix([0.17, 0.2, 0.28], [0.3, 0.3, 0.45], hash2(i, j, seed + 5))
                };
                over(&mut col, &mut a, (c, if lit { 0.95 } else { 0.8 }));
            }
        }
    }
    (col, a)
}

// ---------------------------------------------------------------- Orbits

pub(crate) fn orbits(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let r = (x * x + y * y).sqrt();
    let th = y.atan2(x);
    let gold = mix([0.86, 0.66, 0.32], p.palette[0], 0.12);
    let white = [0.95, 0.94, 0.9];
    let mut col = [0.0; 3];
    let mut a = 0.0;
    let n = p.bytes.len();
    // Central cluster: a sunflower of white and gold nodes.
    if r < 0.27 {
        const N: usize = 420;
        let golden = TAU * (1.0 - 1.0 / 1.618_034);
        let i0 = ((r / 0.25).powi(2) * N as f32) as i32;
        for i in (i0 - 40).max(0)..(i0 + 40).min(N as i32) {
            let i = i as usize;
            let rr = 0.25 * ((i as f32 + 0.5) / N as f32).sqrt();
            let ang = i as f32 * golden;
            let (cx, cy) = (rr * ang.cos(), rr * ang.sin());
            let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
            if d < 0.006 {
                let h = hash2(i as i32, 3, p.bytes[7] as i32);
                over(&mut col, &mut a, (if h < 0.55 { white } else { gold }, 1.0 - smooth(0.0028, 0.0045, d)));
            }
        }
    }
    // Orbits with nodes: node j of orbit m is white for a 1 bit, gold for a 0.
    const M: usize = 14;
    const D: usize = 48;
    for m in 0..M {
        let b1 = p.bytes[m % n] as f32 / 255.0;
        let b2 = p.bytes[(m + 5) % n] as f32 / 255.0;
        let orbit = |ang: f32| 0.42 + m as f32 * 0.028 + 0.05 * (2.0 * ang + b1 * TAU).sin() + 0.03 * (3.0 * ang + b2 * TAU).sin();
        let rm = orbit(th);
        let d = (r - rm).abs();
        if d < 0.004 {
            over(&mut col, &mut a, (mix(gold, white, 0.3), (1.0 - smooth(0.0008, 0.0022, d)) * 0.5));
        }
        if d < 0.02 {
            let off = b2 * TAU;
            let f = ((th - off) / TAU).rem_euclid(1.0) * D as f32;
            let j = (f.round() as usize) % D;
            let aj = off + j as f32 / D as f32 * TAU;
            let rj = orbit(aj);
            let (cx, cy) = (rj * aj.cos(), rj * aj.sin());
            let dd = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
            let bit = p.bits[(m * D + j) % p.bits.len()];
            over(&mut col, &mut a, (if bit { white } else { gold }, 1.0 - smooth(0.0045, 0.0068, dd)));
        }
    }
    (col, a)
}

// ---------------------------------------------------------------- Binary print

fn print_color(x: f32, y: f32, p: &Params) -> [f32; 3] {
    let t = ((x * 0.6 - y * 0.8) * 0.5 + 0.5).clamp(0.0, 1.0);
    let navy = [0.16, 0.28, 0.62];
    let violet = [0.48, 0.32, 0.68];
    let gold = [0.96, 0.74, 0.32];
    let c = if t < 0.55 { mix(navy, violet, t / 0.55) } else { mix(violet, gold, (t - 0.55) / 0.45) };
    mix(c, p.palette[1], 0.1)
}

pub(crate) fn binary_print(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let (cx, cy) = (x, y - 0.02);
    let mut ed = ((cx / 0.55).powi(2) + (cy / 0.74).powi(2)).sqrt();
    let th = cy.atan2(cx);
    for w in &p.warps {
        ed += w.amp * 0.8 * (w.n * th + w.phase).sin();
    }
    let c = print_color(x, y, p);
    // Inside the print: dashed ridges around a core of digits.
    if ed < 1.0 {
        let ring = ed * 17.0;
        let ri = ring.floor() as i32;
        if ring > 4.6 {
            let dash = hash2(ri, ((th / TAU + 0.5) * (8.0 + ri as f32 * 2.0)) as i32, p.bytes[8] as i32) < 0.86;
            let line = 1.0 - smooth(0.2, 0.32, (ring.fract() - 0.5).abs());
            return (c, if dash { line } else { 0.0 });
        }
    }
    // Binary digits, in a grid (the core and the rain outside the print):
    // digit k is bit k of the hash; faint ones still show their digit.
    const COLS: usize = 40;
    const ROWS: usize = 46;
    let (fx, fy) = ((x + 0.96) / 1.92 * COLS as f32, (y + 0.96) / 1.92 * ROWS as f32);
    if fx < 0.0 || fy < 0.0 || fx >= COLS as f32 || fy >= ROWS as f32 {
        return ([0.0; 3], 0.0);
    }
    let (i, j) = (fx.floor() as usize, fy.floor() as usize);
    let k = j * COLS + i;
    let bit = p.bits[k % p.bits.len()];
    let aspect = (1.92 / COLS as f32) / (1.92 / ROWS as f32);
    let d = glyph(bit, (fx.fract() - 0.5) * aspect, fy.fract() - 0.5);
    let core = 1.0 - smooth(0.05, 0.085, d);
    let outside = ed >= 1.0;
    let near = (1.0 - ((ed - 1.0) / 0.45).clamp(0.0, 1.0)).powf(0.7);
    let strength = if outside { 0.25 + 0.75 * near * hash2(i as i32, 1, 2).max(0.3) } else { 0.9 };
    (c, core * strength)
}

// ---------------------------------------------------------------- Pixel cloud

pub(crate) fn pixel_cloud(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    const COLS: usize = 34;
    const ROWS: usize = 48;
    let (ax, by) = (0.6f32, 0.9f32);
    let (cw, ch) = (2.0 * ax / COLS as f32, 2.0 * by / ROWS as f32);
    let (fx, fy) = ((x + ax) / cw, (y + by) / ch);
    if fx < 0.0 || fy < 0.0 || fx >= COLS as f32 || fy >= ROWS as f32 {
        return ([0.0; 3], 0.0);
    }
    let (i, j) = (fx.floor() as usize, fy.floor() as usize);
    let (ccx, ccy) = (-ax + (i as f32 + 0.5) * cw, -by + (j as f32 + 0.5) * ch);
    let e = ((ccx / ax).powi(2) + (ccy / by).powi(2)).sqrt();
    let h = hash2(i as i32, j as i32, p.bytes[9] as i32);
    let core_e = 0.72;
    // Core tiles are always drawn; edge tiles thin out towards the rim.
    let (size, shown) = if e < core_e {
        // Core tiles are counted row by row: tile k's size shows DNA base k.
        // First and last core column of a row, worked out directly.
        let span = |row: usize| -> (i32, i32) {
            let yy = -by + (row as f32 + 0.5) * ch;
            let half = ax * (core_e * core_e - (yy / by).powi(2)).max(0.0).sqrt();
            let lo = ((ax - half) / cw - 0.5).ceil() as i32;
            let hi = ((ax + half) / cw - 0.5).floor() as i32;
            (lo.max(0), hi.min(COLS as i32 - 1))
        };
        let before: usize = (0..j).map(|row| { let (lo, hi) = span(row); (hi - lo + 1).max(0) as usize }).sum();
        let (lo, _) = span(j);
        let idx = before + (i as i32 - lo).max(0) as usize;
        let base = p.bases[idx % p.bases.len()] as f32;
        (0.5 + 0.12 * base, true)
    } else if e < 1.05 {
        let keep = 1.0 - (e - core_e) / (1.05 - core_e);
        (0.3 + 0.5 * h, h < keep * 0.95)
    } else {
        (0.0, false)
    };
    if !shown {
        return ([0.0; 3], 0.0);
    }
    let (lx, ly) = ((fx.fract() - 0.5).abs(), (fy.fract() - 0.5).abs());
    if lx > size * 0.5 || ly > size * 0.5 {
        return ([0.0; 3], 0.0);
    }
    // Left to right: navy, blue, red-orange, orange, yellow.
    let t = ((ccx + ax) / (2.0 * ax) + (h - 0.5) * 0.18).clamp(0.0, 1.0);
    let stops = [[0.08, 0.14, 0.34], [0.2, 0.36, 0.62], [0.92, 0.38, 0.16], [0.97, 0.58, 0.16], [0.99, 0.84, 0.36]];
    let f = t * 4.0;
    let k = (f.floor() as usize).min(3);
    let c = mix(mix(stops[k], stops[k + 1], f - k as f32), p.palette[0], 0.08);
    (scale(c, 0.9 + 0.2 * hash2(i as i32, j as i32, 77)), 1.0)
}
