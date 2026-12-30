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

//! More styles: QR code, Halftone helix and Dash tunnel.
//!
//! * QR code is a real, scannable QR code holding "DNA:<hash type>:<hash>",
//!   drawn with round modules, rounded finder squares and the app's icon in the middle.
//! * Halftone helix: rings of ink dots with a DNA helix running through them;
//!   bigger dots are the 1 bits of the hash.
//! * Dash tunnel: rings of short dashes around a dark centre, split by dark
//!   veins; bright dashes are the 1 bits of the hash.
//!
//! Coordinates: x, y in -1..1 across the square picture, y pointing down.

use crate::render::{hsv, mix, scale, smooth, Params};
use crate::styles::{hash2, over, seg_dist, turn};
use std::f32::consts::TAU;

/// Background behind these styles (None: use the shared dark background).
pub(crate) fn background(style: crate::styles::Style, _p: &Params, x: f32, y: f32) -> Option<[f32; 3]> {
    use crate::styles::Style as S;
    let r = (x * x + y * y).sqrt();
    Some(match style {
        S::QrCode => mix([0.93, 0.94, 0.96], [0.84, 0.86, 0.9], (r / 1.4).min(1.0)),
        S::HalftoneHelix => mix([0.985, 0.985, 0.98], [0.94, 0.94, 0.93], (r / 1.4).min(1.0)),
        S::DashTunnel => [0.0, 0.0, 0.0],
        _ => return None,
    })
}

fn rounded_box(px: f32, py: f32, hw: f32, hh: f32, rad: f32) -> f32 {
    let (qx, qy) = (px.abs() - hw + rad, py.abs() - hh + rad);
    (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - rad
}

// ---------------------------------------------------------------- QR code

pub(crate) fn qr_code(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let w = p.qr_width;
    let mut col = [0.0; 3];
    let mut a = 0.0;
    // A white card: the code on top (with its 4-module quiet zone) and the
    // app's name written underneath.
    let card = 1.0 - smooth(-0.004, 0.004, rounded_box(x, y, 0.8, 0.94, 0.07));
    if card <= 0.0 || w == 0 {
        return (col, a);
    }
    over(&mut col, &mut a, ([0.99, 0.99, 1.0], card));
    // Dark ink: deep and contrasty so phones can read it, tinted by the hash.
    let ink1 = mix(scale(p.palette[0], 0.32), [0.05, 0.07, 0.16], 0.45);
    let ink2 = mix(scale(p.palette[1], 0.3), [0.08, 0.05, 0.16], 0.45);
    // The app name.
    let (tw, th, mask) = (&p.title.0, &p.title.1, &p.title.2);
    let text_w = 0.78;
    let text_h = text_w * *th as f32 / *tw as f32;
    let (tx0, ty0) = (-text_w * 0.5, 0.79 - text_h * 0.5);
    if x >= tx0 && x < tx0 + text_w && y >= ty0 && y < ty0 + text_h {
        let mx = (((x - tx0) / text_w) * *tw as f32) as usize;
        let my = (((y - ty0) / text_h) * *th as f32) as usize;
        let cov = mask[my.min(th - 1) * tw + mx.min(tw - 1)] as f32 / 255.0;
        over(&mut col, &mut a, (mix(ink1, ink2, (x - tx0) / text_w), cov));
        return (col, a);
    }
    let side = 1.5;
    let n = (w + 8) as f32;
    let m = side / n;
    let gx = (x + side * 0.5) / m - 4.0;
    let gy = (y + 0.9) / m - 4.0;
    if gx < 0.0 || gy < 0.0 || gx >= w as f32 || gy >= w as f32 {
        return (col, a);
    }
    let (ix, iy) = (gx.floor() as usize, gy.floor() as usize);
    let ink = mix(ink1, ink2, ((gx + gy) / (2.0 * w as f32)).clamp(0.0, 1.0));
    // Finder squares in three corners: rounded rings with a rounded centre.
    let finder = |ox: f32, oy: f32| -> Option<f32> {
        let (fx, fy) = (gx - ox - 3.5, gy - oy - 3.5);
        if fx.abs() > 3.5 || fy.abs() > 3.5 {
            return None;
        }
        let outer = rounded_box(fx, fy, 3.5, 3.5, 1.4);
        let hole = rounded_box(fx, fy, 2.5, 2.5, 0.9);
        let ring = (1.0 - smooth(-0.04, 0.04, outer)) * smooth(-0.04, 0.04, hole);
        let centre = 1.0 - smooth(-0.04, 0.04, rounded_box(fx, fy, 1.5, 1.5, 0.6));
        Some(ring.max(centre))
    };
    let wf = w as f32;
    for (ox, oy) in [(0.0, 0.0), (wf - 7.0, 0.0), (0.0, wf - 7.0)] {
        if let Some(cov) = finder(ox, oy) {
            over(&mut col, &mut a, (ink, cov));
            return (col, a);
        }
    }
    // The app's icon in the middle (the strong error correction covers it).
    let (bx, by) = (gx - wf * 0.5, gy - wf * 0.5);
    let bh = wf * 0.12;
    if bx.abs() < bh + 0.9 && by.abs() < bh + 0.9 {
        // A thin white margin keeps the icon apart from the modules.
        let margin = rounded_box(bx, by, bh + 0.5, bh + 0.5, bh * 0.35 + 0.5);
        over(&mut col, &mut a, ([0.99, 0.99, 1.0], 1.0 - smooth(-0.05, 0.05, margin)));
        if let Some(icon) = crate::appicon::sample((bx / bh + 1.0) * 0.5, (by / bh + 1.0) * 0.5) {
            over(&mut col, &mut a, icon);
            return (col, a);
        }
        // Without the icon file: a dark rounded square with a double helix.
        let sd = rounded_box(bx, by, bh, bh, bh * 0.35);
        over(&mut col, &mut a, ([0.06, 0.09, 0.16], 1.0 - smooth(-0.05, 0.05, sd)));
        if sd < 0.0 {
            let (u, v) = (bx / bh, by / bh);
            let teal = [0.31, 0.82, 0.77];
            let violet = [0.65, 0.55, 0.98];
            let ph = u * 1.55 * std::f32::consts::PI;
            let amp = 0.42;
            // Rungs: short bars between the strands, in the four base colours.
            let rf = (u + 1.0) * 3.0;
            let ri = rf.round();
            if (rf - ri).abs() < 0.11 && v.abs() < amp * ph.sin().abs() * 0.92 && u.abs() < 0.8 {
                let c = crate::render::BASE_COLORS[(ri as usize) % 4];
                over(&mut col, &mut a, (c, 0.95));
            }
            let slope = amp * 1.55 * std::f32::consts::PI * ph.cos();
            let norm = (1.0 + slope * slope).sqrt();
            let s1 = (v - amp * ph.sin()).abs() / norm;
            let s2 = (v + amp * ph.sin()).abs() / norm;
            let fade = 1.0 - smooth(0.78, 0.86, u.abs());
            over(&mut col, &mut a, (violet, (1.0 - smooth(0.06, 0.1, s2)) * fade));
            over(&mut col, &mut a, (teal, (1.0 - smooth(0.06, 0.1, s1)) * fade));
        }
        return (col, a);
    }
    // Data modules as round dots.
    if p.qr[iy * w + ix] {
        let d = ((gx.fract() - 0.5).powi(2) + (gy.fract() - 0.5).powi(2)).sqrt();
        over(&mut col, &mut a, (ink, 1.0 - smooth(0.42, 0.5, d)));
    }
    (col, a)
}

// ---------------------------------------------------------------- Halftone helix

pub(crate) fn halftone_helix(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let e = &p.extra;
    let ink = mix([0.13, 0.13, 0.15], scale(p.palette[0], 0.25), 0.25);
    let mut col = [0.0; 3];
    let mut a = 0.0;
    // The helix runs along a gentle curve from bottom left to top right.
    let (ax0, ay0, ax1, ay1) = (-0.6f32, 0.95f32, 0.55f32, -0.95f32);
    let (dxl, dyl) = (ax1 - ax0, ay1 - ay0);
    let len = (dxl * dxl + dyl * dyl).sqrt();
    let (ux, uy) = (dxl / len, dyl / len);
    let s = (x - ax0) * ux + (y - ay0) * uy;
    let bend = 0.12 * (s / len * std::f32::consts::PI * 2.0 + e[3] * TAU).sin();
    let perp = (x - ax0) * -uy + (y - ay0) * ux - bend;
    let band = 0.13;
    let in_band = perp.abs() < band && s > 0.0 && s < len;

    // Rings of dots around a centre placed by the hash.
    let (cx, cy) = (0.12 + 0.2 * (e[0] - 0.5), 0.05 + 0.2 * (e[1] - 0.5));
    let (dx, dy) = (x - cx, y - cy);
    let r = (dx * dx + dy * dy).sqrt();
    let g = 0.028;
    let ring = (r / g).round() as i32;
    if ring >= 1 && ring <= 60 {
        let rm = ring as f32 * g;
        let count = |q: i32| ((TAU * q as f32 * g) / 0.028).floor().max(6.0) as usize;
        let nm = count(ring);
        let th = dy.atan2(dx);
        let i = (((th / TAU).rem_euclid(1.0) * nm as f32).round() as usize) % nm;
        let ac = i as f32 / nm as f32 * TAU;
        let d = ((dx - rm * ac.cos()).powi(2) + (dy - rm * ac.sin()).powi(2)).sqrt();
        // Dot k, counted ring by ring from the centre, is bit k: 1s are bigger.
        let before: usize = (1..ring).map(count).sum();
        let bit = p.bits[(before + i) % p.bits.len()];
        let rad = if bit { 0.0098 } else { 0.0068 };
        // Inside the helix's channel the ring dots fade right back.
        let fade = if in_band { 0.12 } else { 1.0 };
        over(&mut col, &mut a, (ink, (1.0 - smooth(rad - 0.0012, rad, d)) * fade));
    }

    // The helix itself: two dotted strands with ladder rungs between them.
    if in_band {
        let ph = s * 9.0 + e[4] * TAU;
        let amp = 0.085;
        let spacing = 0.021;
        let k = (s / spacing).round();
        let sk = k * spacing;
        let phk = sk * 9.0 + e[4] * TAU;
        for sign in [1.0f32, -1.0] {
            let off = sign * amp * phk.sin();
            let d = ((s - sk).powi(2) + (perp - off).powi(2)).sqrt();
            let depth = 0.75 + 0.25 * (sign * phk.cos());
            over(&mut col, &mut a, (ink, (1.0 - smooth(0.0085 * depth, 0.0098 * depth, d))));
        }
        // Rungs every few dots: short bars, one per DNA base, thicker for G and T.
        let rs = 0.042;
        let rk = (s / rs).round();
        let srk = rk * rs;
        let phr = srk * 9.0 + e[4] * TAU;
        let top = amp * phr.sin();
        let lo = top.min(-top);
        let hi = top.max(-top);
        if (s - srk).abs() < 0.012 && perp > lo && perp < hi {
            let base = p.bases[(rk.max(0.0) as usize) % p.bases.len()];
            let wdt = if base >= 2 { 0.0055 } else { 0.0035 };
            let d = seg_dist(s, perp, srk, lo, srk, hi);
            over(&mut col, &mut a, (ink, 1.0 - smooth(wdt * 0.7, wdt, d)));
        }
        let _ = ph;
    }
    (col, a)
}

// ---------------------------------------------------------------- Dash tunnel

pub(crate) fn dash_tunnel(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let r = (x * x + y * y).sqrt();
    let t = turn(x, y);
    let mut col = [0.0; 3];
    let mut a = 0.0;
    let (r0, gap) = (0.2f32, 0.019f32);
    if r < r0 || r > 1.08 {
        return (col, a);
    }
    let ring = ((r - r0) / gap).round() as i32;
    let rm = r0 + ring as f32 * gap;
    if (r - rm).abs() > 0.004 {
        return (col, a);
    }
    let count = |q: i32| ((TAU * (r0 + q as f32 * gap)) / 0.03).floor() as usize;
    let n = count(ring);
    let f = t * n as f32;
    let i = (f.floor() as usize) % n;
    if !(0.18..0.82).contains(&f.fract()) {
        return (col, a);
    }
    let radial = 1.0 - smooth(0.0022, 0.0038, (r - rm).abs());
    // Dark veins: the edges of cells laid out around the tunnel.
    const AROUND: i32 = 14;
    let (cu, cv) = (t * AROUND as f32, r.ln() * 5.0);
    let (iu, iv) = (cu.floor() as i32, cv.floor() as i32);
    let (mut d1, mut d2) = (f32::MAX, f32::MAX);
    let seed = p.bytes[10] as i32;
    for dv in -1..=1 {
        for du in -1..=1 {
            let (cx, cy) = (iu + du, iv + dv);
            let wrap = cx.rem_euclid(AROUND);
            let px = cx as f32 + 0.15 + 0.7 * hash2(wrap, cy, seed);
            let py = cy as f32 + 0.15 + 0.7 * hash2(wrap, cy, seed + 1);
            let d = ((cu - px).powi(2) + (cv - py).powi(2)).sqrt();
            if d < d1 {
                d2 = d1;
                d1 = d;
            } else if d < d2 {
                d2 = d;
            }
        }
    }
    let vein = 1.0 - smooth(0.1, 0.24, d2 - d1);
    // Dash k (ring by ring from the centre) is bit k: bright for 1, dim for 0.
    let before: usize = (0..ring).map(count).sum();
    let bit = p.bits[(before + i) % p.bits.len()];
    let fade = smooth(r0, r0 + 0.08, r) * (1.0 - smooth(0.75, 1.08, r));
    let level = if bit { 0.95 } else { 0.5 };
    let tint = mix([0.88, 0.88, 0.9], hsv(210.0, 0.15, 0.95), 0.5);
    let tint = mix(tint, p.palette[0], 0.08);
    // Veins dim the dashes strongly but never hide them completely.
    over(&mut col, &mut a, (tint, radial * level * fade * (1.0 - 0.9 * vein)));
    (col, a)
}
