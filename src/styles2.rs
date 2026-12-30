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

//! More visual styles: Binary, Heatmap, Waveform,
//! Tartan, Spiral, Honeycomb, Stained glass and Skyline. Like the others, each
//! spells out the whole hash somewhere in the picture.
//!
//! Coordinates: x, y in -1..1 across the square picture, y pointing down.

use crate::render::{hsv, mix, palette_at, scale, smooth, Params, BASE_COLORS};
use crate::styles::{grid_cell, hash2, over};
use std::f32::consts::TAU;

/// Background behind these styles (None: use the shared dark background).
pub(crate) fn background(style: crate::styles::Style, p: &Params, x: f32, y: f32) -> Option<[f32; 3]> {
    use crate::styles::Style as S;
    let r = (x * x + y * y).sqrt();
    Some(match style {
        S::Binary => {
            // A deep, quiet slate-blue rather than bright blue.
            let hue = 220.0 + (p.extra[5] - 0.5) * 30.0;
            let top = hsv(hue, 0.5, 0.2);
            let bottom = hsv(hue + 6.0, 0.55, 0.1);
            scale(mix(top, bottom, (y + 1.0) * 0.5), 1.0 - 0.2 * (r / 1.4).min(1.0))
        }
        S::Skyline if y > 0.62 => {
            // Dark water below the ground line.
            let t = ((y - 0.62) / 0.4).clamp(0.0, 1.0);
            mix(scale(p.palette[2], 0.12), [0.01, 0.01, 0.03], t)
        }
        S::Skyline => {
            let sky = mix(scale(p.palette[2], 0.35), [0.02, 0.02, 0.06], ((y + 1.0) * 0.5).clamp(0.0, 1.0).powf(0.7));
            // A moon placed by the hash.
            let (mx, my) = (-0.6 + 1.2 * p.extra[6], -0.75 + 0.25 * p.extra[7]);
            let d = ((x - mx).powi(2) + (y - my).powi(2)).sqrt();
            let moon = 1.0 - smooth(0.075, 0.085, d);
            let glow = (-(d * d) / 0.03).exp() * 0.25;
            mix(mix(sky, [0.9, 0.9, 0.8], glow), [0.97, 0.95, 0.85], moon)
        }
        _ => return None,
    })
}

// ---------------------------------------------------------------- Binary

pub(crate) fn binary(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let mut col = [0.0; 3];
    let mut a = 0.0;
    let (top, height) = (-0.95, 1.9);
    // Left panel: a column of coloured dots, one per hash byte (repeated).
    if x < -0.64 {
        const DC: usize = 5;
        const DR: usize = 60;
        let fx = (x + 0.96) / 0.3 * DC as f32;
        let fy = (y - top) / height * DR as f32;
        if fx < 0.0 || fy < 0.0 || fx >= DC as f32 || fy >= DR as f32 {
            return (col, a);
        }
        let (c, r) = (fx.floor() as usize, fy.floor() as usize);
        let m = r * DC + c;
        let b = p.bytes[m % p.bytes.len()];
        // Measure in real units so the dots stay round.
        let (cw, ch) = (0.3 / DC as f32, height / DR as f32);
        let d = (((fx - c as f32 - 0.5) * cw).powi(2) + ((fy - r as f32 - 0.5) * ch).powi(2)).sqrt() / ch;
        let rad = 0.14 + 0.34 * (b % 16) as f32 / 15.0;
        // Soft, muted dot colours: sand, dusty rose, sea green, slate blue.
        let colors = [[0.85, 0.74, 0.52], [0.78, 0.56, 0.66], [0.5, 0.74, 0.78], [0.5, 0.6, 0.82]];
        let cc = colors[(b >> 4) as usize % 4];
        let core = 1.0 - smooth(rad * 0.8, rad, d);
        let glow = (-(d * d) / (rad * rad * 2.0)).exp() * 0.2;
        over(&mut col, &mut a, (cc, (core * 0.85 + glow * (1.0 - core)).min(1.0)));
        return (col, a);
    }
    // Digits: the hash written in binary, row after row (repeated to fill).
    const ROWS: usize = 36;
    const COLS: usize = 30;
    let (left, width) = (-0.6, 1.56);
    let fx = (x - left) / width * COLS as f32;
    let fy = (y - top) / height * ROWS as f32;
    if fx < 0.0 || fy < 0.0 || fx >= COLS as f32 || fy >= ROWS as f32 {
        return (col, a);
    }
    let (i, j) = (fx.floor() as usize, fy.floor() as usize);
    let (lx, ly) = (fx - i as f32, fy - j as f32);
    let k = j * COLS + i;
    let nb = p.bits.len();
    let bit = p.bits[k % nb];
    // Glyph distance in row-height units (cells are a little narrower than tall).
    let aspect = (width / COLS as f32) / (height / ROWS as f32);
    let (dx, dy) = ((lx - 0.5) * aspect, ly - 0.5);
    let d = if bit {
        dx.abs().max(dy.abs() - 0.34)
    } else {
        let e = ((dx / 0.24).powi(2) + (dy / 0.34).powi(2)).sqrt();
        (e - 1.0).abs() * 0.28
    };
    let core = 1.0 - smooth(0.06, 0.1, d);
    let glow = (-(d * d) / 0.02).exp() * 0.22;
    // Row length follows the content (and the hash); digits past it fade out.
    let busy = 0.5 * p.profile[j * p.profile.len() / ROWS] + 0.5 * p.bytes[j % p.bytes.len()] as f32 / 255.0;
    let row_len = (0.3 + 0.7 * busy) * COLS as f32;
    let fade = if (i as f32) < row_len { 0.85 } else { 0.22 * (1.0 - (i as f32 - row_len) / COLS as f32) };
    let base = p.bases[k % p.bases.len()];
    // Soft, low-saturation colours with a few gentle warm accents.
    let hue = 198.0 + (p.extra[5] - 0.5) * 30.0;
    let c = match (base, k % 7) {
        (2, 0) | (2, 3) => [0.88, 0.76, 0.52],
        (3, 0) | (3, 4) => [0.8, 0.58, 0.7],
        (0, _) => hsv(hue, 0.38, 0.86),
        (1, _) => hsv(hue + 16.0, 0.42, 0.78),
        _ => hsv(hue + 8.0, 0.3, 0.7),
    };
    let alpha = (core + glow * (1.0 - core)).min(1.0) * fade;
    over(&mut col, &mut a, (c, alpha));
    (col, a)
}

// ---------------------------------------------------------------- Heatmap

fn inferno(v: f32) -> [f32; 3] {
    let stops = [
        [0.02, 0.01, 0.06],
        [0.34, 0.06, 0.43],
        [0.73, 0.21, 0.33],
        [0.98, 0.55, 0.04],
        [0.98, 0.99, 0.64],
    ];
    let f = v.clamp(0.0, 1.0) * 4.0;
    let i = (f.floor() as usize).min(3);
    mix(stops[i], stops[i + 1], f - i as f32)
}

pub(crate) fn heatmap(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let Some((i, j, lx, ly)) = grid_cell(x, y, 16, 0.86) else { return ([0.0; 3], 0.0) };
    if !(0.04..0.96).contains(&lx) || !(0.04..0.96).contains(&ly) {
        return ([0.0; 3], 0.0);
    }
    let k = j * 16 + i;
    let b = p.bases[k % p.bases.len()] as f32;
    // The base sets the band (0-3), the content adds a little within it.
    let v = (b + 0.85 * p.profile[k % p.profile.len()]) / 4.0;
    (mix(inferno(v), p.palette[0], 0.08), 1.0)
}

// ---------------------------------------------------------------- Waveform

pub(crate) fn waveform(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let mut col = [0.0; 3];
    let mut a = 0.0;
    let (left, width, mid) = (-0.86, 1.72, -0.1);
    // Bars: the content, like a sound wave.
    const BARS: usize = 96;
    let f = (x - left) / width * BARS as f32;
    if f >= 0.0 && f < BARS as f32 {
        let i = f.floor() as usize;
        let local = f - i as f32;
        let t = i as f32 / BARS as f32;
        let env = (t * std::f32::consts::PI).sin().powf(0.4);
        let amp = (0.06 + 0.5 * p.profile[i * p.profile.len() / BARS]) * env + 0.02;
        let half_w = 0.32;
        let dx = (local - 0.5).abs();
        if dx < half_w {
            let dy = ((y - mid).abs() - amp).max(0.0);
            let d = (dy * dy + ((dx - half_w + 0.1).max(0.0) * width / BARS as f32).powi(2)).sqrt();
            let c = palette_at(p, t * 0.9 + p.extra[8]);
            over(&mut col, &mut a, (mix(c, [1.0; 3], 0.15 * (1.0 - (y - mid).abs() / amp.max(0.01))), 1.0 - smooth(0.0, 0.006, d)));
        }
    }
    // Dots: every bit of the hash (filled = 1, ring = 0), in rows of 64.
    let nb = p.bits.len();
    let per = 64usize;
    let nrows = nb.div_ceil(per);
    for row in 0..nrows {
        let ry = 0.5 + row as f32 * 0.055;
        if (y - ry).abs() > 0.03 {
            continue;
        }
        let g = (x - left) / width * per as f32;
        if g < 0.0 || g >= per as f32 {
            continue;
        }
        let i = g.floor() as usize;
        let idx = row * per + i;
        if idx >= nb {
            continue;
        }
        let cx = left + width * (i as f32 + 0.5) / per as f32;
        let rad = (width / per as f32 * 0.38).min(0.02);
        let d = ((x - cx).powi(2) + (y - ry).powi(2)).sqrt();
        let c = mix(p.palette[0], [1.0; 3], 0.3);
        if p.bits[idx] {
            over(&mut col, &mut a, (c, 1.0 - smooth(rad * 0.8, rad, d)));
        } else {
            over(&mut col, &mut a, (c, (1.0 - smooth(rad * 0.15, rad * 0.3, (d - rad * 0.7).abs())) * 0.7));
        }
    }
    (col, a)
}

// ---------------------------------------------------------------- Tartan

pub(crate) fn tartan(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    if x.abs() > 0.9 || y.abs() > 0.9 {
        return ([0.0; 3], 0.0);
    }
    // The sett: one stripe per hash byte (colour from 2 bits, width from 6).
    let n = p.bytes.len();
    let width = |b: u8| 1.0 + (b & 63) as f32 / 8.0;
    let total: f32 = p.bytes.iter().map(|b| width(*b)).sum();
    let colors = [p.palette[0], p.palette[1], p.palette[2], scale(p.bg, 1.6)];
    let stripe = |t: f32| {
        let pos = (t + 0.9) / 1.8 * total;
        let mut acc = 0.0;
        for k in 0..n {
            acc += width(p.bytes[k]);
            if pos < acc {
                return colors[(p.bytes[k] >> 6) as usize];
            }
        }
        colors[(p.bytes[n - 1] >> 6) as usize]
    };
    let (cx, cy) = (stripe(x), stripe(y));
    // Twill: warp and weft alternate on a diagonal.
    let thread = 1.8 / total / 2.0;
    let (tx, ty) = ((x / thread).floor() as i32, (y / thread).floor() as i32);
    let warp_up = (tx + ty).rem_euclid(4) < 2;
    let c = if warp_up { mix(cx, cy, 0.3) } else { mix(cx, cy, 0.7) };
    (scale(c, 0.92 + 0.08 * hash2(tx, ty, 1)), 1.0)
}

// ---------------------------------------------------------------- Spiral

pub(crate) fn spiral(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let n = p.bases.len().max(64);
    let r = (x * x + y * y).sqrt();
    if r > 0.92 {
        return ([0.0; 3], 0.0);
    }
    let golden = TAU * (1.0 - 1.0 / 1.618_034);
    let rmax = 0.86;
    let dot = rmax * (1.0 / n as f32).sqrt() * 0.95;
    let i0 = ((r / rmax).powi(2) * n as f32) as i32;
    let mut col = [0.0; 3];
    let mut a = 0.0;
    for i in (i0 - 60).max(0)..(i0 + 60).min(n as i32) {
        let i = i as usize;
        let rr = rmax * ((i as f32 + 0.5) / n as f32).sqrt();
        let th = i as f32 * golden + p.extra[9] * TAU;
        let (cx, cy) = (rr * th.cos(), rr * th.sin());
        let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
        let rad = dot * (0.45 + 0.4 * p.profile[i % p.profile.len()]);
        if d < rad * 1.6 {
            let b = p.bases[i % p.bases.len()] as usize;
            let c = mix(BASE_COLORS[b], p.palette[i % 3], 0.2);
            let core = 1.0 - smooth(rad * 0.85, rad, d);
            over(&mut col, &mut a, (mix(c, [1.0; 3], (1.0 - d / rad).max(0.0) * 0.35), core));
        }
    }
    (col, a)
}

// ---------------------------------------------------------------- Honeycomb

pub(crate) fn honeycomb(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let s = 0.062;
    let sq3 = 3.0f32.sqrt();
    // Pixel to hex (pointy-top), then round to the nearest cell.
    let q = (sq3 / 3.0 * x - y / 3.0) / s;
    let r = (2.0 / 3.0 * y) / s;
    let (mut rq, mut rr, rs) = (q.round(), r.round(), (-q - r).round());
    let (dq, dr, ds) = ((rq - q).abs(), (rr - r).abs(), (rs + q + r).abs());
    if dq > dr && dq > ds {
        rq = -rr - rs;
    } else if dr > ds {
        rr = -rq - rs;
    }
    let (cx, cy) = (s * sq3 * (rq + rr / 2.0), s * 1.5 * rr);
    // Distance to the hexagon's edge.
    let (px, py) = ((x - cx).abs(), (y - cy).abs());
    let edge = (px * 0.5 + py * sq3 / 2.0).max(px) / (s * sq3 / 2.0);
    let cov = 1.0 - smooth(0.86, 0.92, edge);
    // Only whole cells are drawn (19 rows x 17), numbered row by row without
    // gaps, so every DNA base of the hash appears at least once.
    let row = rr as i32;
    let colm = rq as i32 + (row - (row & 1)) / 2;
    if row.abs() > 9 || colm.abs() > 8 {
        return ([0.0; 3], 0.0);
    }
    let k = ((row + 9) * 17 + (colm + 8)) as usize;
    let b = p.bases[k % p.bases.len()] as usize;
    let c = mix(BASE_COLORS[b], p.palette[k % 3], 0.3);
    let shade = 1.05 - 0.3 * edge;
    (scale(c, shade), cov)
}

// ---------------------------------------------------------------- Stained glass

pub(crate) fn stained_glass(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    if x.abs() > 0.92 || y.abs() > 0.92 {
        return ([0.0; 3], 0.0);
    }
    let n = p.bytes.len();
    let (mut d1, mut d2, mut best) = (f32::MAX, f32::MAX, 0usize);
    for k in 0..n {
        let sx = -0.9 + 1.8 * p.bytes[k] as f32 / 255.0;
        let sy = -0.9 + 1.8 * p.bytes[(k + 1) % n] as f32 / 255.0;
        let d = (x - sx).powi(2) + (y - sy).powi(2);
        if d < d1 {
            d2 = d1;
            d1 = d;
            best = k;
        } else if d < d2 {
            d2 = d;
        }
    }
    let (d1, d2) = (d1.sqrt(), d2.sqrt());
    let lead = 1.0 - smooth(0.006, 0.012, d2 - d1);
    let b = p.bases[best % p.bases.len()] as usize;
    let glass = mix(BASE_COLORS[b], p.palette[best % 3], 0.45);
    let light = 1.15 - 1.6 * d1;
    let tex = 0.92 + 0.08 * hash2((x * 200.0) as i32, (y * 200.0) as i32, 5);
    let c = mix(scale(glass, light.clamp(0.5, 1.2) * tex), [0.05, 0.05, 0.06], lead);
    // A lead frame around the window.
    let frame = 1.0 - smooth(0.006, 0.012, 0.92 - x.abs().max(y.abs()));
    (mix(c, [0.05, 0.05, 0.06], frame), 1.0)
}

// ---------------------------------------------------------------- Skyline

pub(crate) fn skyline(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let n = p.bytes.len();
    let (left, width, ground) = (-0.95, 1.9, 0.62);
    let mut col = [0.0; 3];
    let mut a = 0.0;
    let bw = width / n as f32;
    // Water: a dim reflection of the buildings below the ground line.
    let (yy, refl) = if y > ground { (ground - (y - ground) * 1.4, true) } else { (y, false) };
    let f = (x - left) / bw;
    if f < 0.0 || f >= n as f32 {
        return (col, a);
    }
    let k = f.floor() as usize;
    let lx = f - k as f32;
    let h = 0.18 + 0.62 * p.bytes[k] as f32 / 255.0;
    if yy < ground - h || !(0.06..0.94).contains(&lx) {
        return (col, a);
    }
    let body = scale(mix([0.08, 0.09, 0.14], p.palette[k % 3], 0.12), 0.9 + 0.1 * lx);
    let mut c = body;
    // Windows: every bit of the hash, lit or dark, counted building by building.
    let wcols = if bw > 0.05 { 3 } else { 2 };
    let rowh = 0.034;
    let rows = ((h - 0.02) / rowh).floor() as usize;
    let mut before = 0usize;
    for m in 0..k {
        let hm = 0.18 + 0.62 * p.bytes[m] as f32 / 255.0;
        before += wcols * ((hm - 0.02) / rowh).floor() as usize;
    }
    let wx = (lx - 0.06) / 0.88 * wcols as f32;
    let wy = (yy - (ground - h + 0.02)) / rowh;
    if wy >= 0.0 && (wy as usize) < rows {
        let (ci, ri) = (wx.floor() as usize, wy.floor() as usize);
        let (fx, fy) = (wx.fract(), wy.fract());
        if (0.22..0.78).contains(&fx) && (0.25..0.75).contains(&fy) {
            let idx = before + ri * wcols + ci;
            let lit = p.bits[idx % p.bits.len()];
            c = if lit { mix([1.0, 0.85, 0.45], p.palette[0], 0.2) } else { scale(body, 0.6) };
        }
    }
    let alpha = if refl { 0.35 * (1.0 - (y - ground) / 0.35).max(0.0) } else { 1.0 };
    over(&mut col, &mut a, (c, alpha));
    (col, a)
}
