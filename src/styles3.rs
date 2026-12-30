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

//! Data-art styles (part 1): Particle sphere, Particle wave, Radar, Burst,
//! Ripple dots and Cyber eye. Each still spells out the whole hash: dot
//! sizes, dots on a ring, spikes or binary digits follow its bits in order.
//!
//! Coordinates: x, y in -1..1 across the square picture, y pointing down.

use crate::render::{hsv, mix, palette_at, profile_at, scale, smooth, Params};
use crate::styles::{hash2, over, turn};
use std::f32::consts::{PI, TAU};

/// Background behind these styles (None: use the shared dark background).
pub(crate) fn background(style: crate::styles::Style, p: &Params, x: f32, y: f32) -> Option<[f32; 3]> {
    use crate::styles::Style as S;
    let r = (x * x + y * y).sqrt();
    let vign = 1.0 - 0.3 * (r / 1.4).min(1.0);
    Some(match style {
        S::ParticleSphere => scale([0.02, 0.02, 0.04], vign),
        S::ParticleWave => scale(mix(hsv(208.0, 0.6, 0.32), hsv(214.0, 0.7, 0.12), (r / 1.3).min(1.0)), 1.0),
        S::Radar => scale(mix([0.07, 0.07, 0.03], p.palette[1], 0.05), vign),
        S::Burst => scale(mix([0.03, 0.07, 0.03], p.palette[0], 0.04), vign),
        S::RippleDots => scale([0.03, 0.06, 0.08], vign),
        S::CyberEye => {
            let glow = (-(r * r) / 0.5).exp();
            mix([0.0, 0.02, 0.06], hsv(205.0, 0.8, 0.35), glow * 0.7)
        }
        _ => return None,
    })
}

/// A hash-driven wobble around the circle (1.0 = round).
fn wobble(p: &Params, ang: f32, k: f32) -> f32 {
    let e = &p.extra;
    1.0 + k * (0.045 * (3.0 * ang + e[10] * TAU).sin() + 0.03 * (5.0 * ang + e[11] * TAU).sin() + 0.02 * (9.0 * ang + e[12] * TAU).sin())
}

// ---------------------------------------------------------------- Particle sphere

pub(crate) fn particle_sphere(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let ang = y.atan2(x);
    let r0 = 0.74 * wobble(p, ang, 1.0);
    let (sx, sy) = (x / r0, y / r0);
    let r = (sx * sx + sy * sy).sqrt();
    let mut col = [0.0; 3];
    let mut a = 0.0;
    // Cool at the top, warm at the bottom, tinted by the hash colours.
    let tint = |yy: f32| {
        let t = ((yy + 1.0) * 0.5).clamp(0.0, 1.0);
        mix(mix(p.palette[1], [0.45, 0.55, 1.0], 0.45), mix(p.palette[0], [1.0, 0.55, 0.35], 0.45), t)
    };
    if r < 1.03 {
        // Dots on a latitude/longitude grid of the front of a sphere.
        const NL: usize = 56;
        const NB: usize = 44;
        let rr = r.min(0.9999);
        let z = (1.0 - rr * rr).sqrt();
        let lon = sx.atan2(z);
        let lat = sy.clamp(-1.0, 1.0).asin();
        let (dl, db) = (PI / NL as f32, PI / NB as f32);
        let i0 = ((lon + PI / 2.0) / dl).floor() as i32;
        let j0 = ((lat + PI / 2.0) / db).floor() as i32;
        for j in j0 - 1..=j0 + 1 {
            if j < 0 || j >= NB as i32 {
                continue;
            }
            for i in i0 - 1..=i0 + 1 {
                if i < 0 || i >= NL as i32 {
                    continue;
                }
                let lc = -PI / 2.0 + (i as f32 + 0.5) * dl;
                let bc = -PI / 2.0 + (j as f32 + 0.5) * db;
                let (xc, yc, zc) = (bc.cos() * lc.sin(), bc.sin(), bc.cos() * lc.cos());
                let d = ((sx - xc).powi(2) + (sy - yc).powi(2)).sqrt() * r0;
                // Every dot is one bit of the hash: 1s are bigger.
                let k = j as usize * NL + i as usize;
                let rad = if p.bits[k % p.bits.len()] { 0.0056 } else { 0.0036 };
                if d < rad * 1.5 {
                    let limb = (1.0 - zc).powf(1.6);
                    let bright = 0.5 + 0.5 * limb;
                    let core = 1.0 - smooth(rad * 0.55, rad, d);
                    over(&mut col, &mut a, (scale(tint(yc), 0.6 + 0.6 * bright), core * (0.45 + 0.55 * bright)));
                }
            }
        }
    }
    // Loose dust around the rim.
    if (r - 1.0).abs() < 0.22 {
        let g = 150.0;
        let (cx, cy) = ((x + 1.0) * g * 0.5, (y + 1.0) * g * 0.5);
        let (ix, iy) = (cx.floor(), cy.floor());
        let h = hash2(ix as i32, iy as i32, p.bytes[1] as i32 + 11);
        let (ccx, ccy) = ((ix + 0.5) / g * 2.0 - 1.0, (iy + 0.5) / g * 2.0 - 1.0);
        let cr = (ccx * ccx + ccy * ccy).sqrt() / (0.74 * wobble(p, ccy.atan2(ccx), 1.0));
        let prob = (-((cr - 1.0) / 0.055).powi(2)).exp() * 0.7;
        if h < prob {
            let ox = hash2(ix as i32 + 3, iy as i32, 7) * 0.6 + 0.2;
            let oy = hash2(ix as i32, iy as i32 + 3, 9) * 0.6 + 0.2;
            let d = ((cx - ix - ox).powi(2) + (cy - iy - oy).powi(2)).sqrt();
            over(&mut col, &mut a, (mix(tint(ccy), [1.0; 3], 0.3), (1.0 - smooth(0.12, 0.2, d)) * 0.9));
        }
    }
    (col, a)
}

// ---------------------------------------------------------------- Particle wave

pub(crate) fn particle_wave(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    const ROWS: usize = 64;
    let (top, span) = (-0.78f32, 1.56f32);
    let e = &p.extra;
    let row = |j: usize| {
        let yj = top + span * j as f32 / (ROWS - 1) as f32;
        let base = (1.0 - (yj / 0.8).powi(2)).max(0.0).sqrt();
        let wj = 0.72 * base.powf(0.6) * (1.0 + 0.12 * (yj * 7.0 + e[13] * TAU).sin()) + 0.02;
        let cj = 0.1 * (yj * 4.0 + e[14] * TAU).sin() + 0.05 * (yj * 11.0 + e[15] * TAU).sin();
        (yj, cj, wj)
    };
    let s = 0.016;
    let cyan = hsv(195.0 + (e[9] - 0.5) * 30.0, 0.5, 1.0);
    let mut col = [0.0; 3];
    let mut a = 0.0;
    let j0 = ((y - top) / span * (ROWS - 1) as f32).round() as i32;
    for j in j0 - 1..=j0 + 1 {
        if j < 0 || j >= ROWS as i32 {
            continue;
        }
        let j = j as usize;
        let (yj, cj, wj) = row(j);
        let n = (2.0 * wj / s).floor() as i32 + 1;
        let start = cj - wj;
        let i0 = ((x - start) / s).round() as i32;
        for i in i0 - 1..=i0 + 1 {
            if i < 0 || i >= n {
                continue;
            }
            let xd = start + i as f32 * s;
            let yd = yj + 0.008 * (xd * 9.0 + j as f32 * 0.7).sin();
            let d = ((x - xd).powi(2) + (y - yd).powi(2)).sqrt();
            // Dot k of the drawing is bit k of the hash: 1s are bigger.
            let k = j * 37 + i as usize;
            let rad = if p.bits[k % p.bits.len()] { 0.0046 } else { 0.0029 };
            if d < rad * 2.5 {
                let edge = 1.0 - (i.min(n - 1 - i) as f32 / (n as f32 * 0.5).max(1.0));
                let bright = 0.35 + 0.65 * edge.powi(3) + 0.25 * (1.0 - (yj / 0.8).abs()).powi(4);
                let core = 1.0 - smooth(rad * 0.5, rad, d);
                let glow = (-(d * d) / (rad * rad * 3.0)).exp() * 0.35;
                over(&mut col, &mut a, (mix(cyan, [1.0; 3], core * 0.3), ((core + glow) * bright.min(1.0)).min(1.0)));
            }
        }
    }
    (col, a)
}

// ---------------------------------------------------------------- Radar

/// Smooth noise around the circle, from the hash bytes.
fn ring_noise(p: &Params, t: f32, seed: usize) -> f32 {
    let mut v = 0.0;
    for k in 0..5 {
        let b = p.bytes[(seed + k * 3) % p.bytes.len()] as f32 / 255.0;
        v += (1.0 / (k as f32 + 1.0)) * ((3 + k * 2) as f32 * TAU * t + b * TAU).sin();
    }
    v * 0.5
}

pub(crate) fn radar(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let r = (x * x + y * y).sqrt();
    let t = turn(x, y);
    let lime = mix([0.68, 0.95, 0.3], p.palette[0], 0.25);
    let teal = mix([0.35, 0.55, 0.75], p.palette[1], 0.3);
    let mut col = [0.0; 3];
    let mut a = 0.0;
    if r > 0.985 {
        return (col, a);
    }
    // Soft background blobs.
    let b1 = 0.7 + 0.12 * ring_noise(p, t, 2);
    let b2 = 0.6 + 0.1 * ring_noise(p, t, 7);
    if r > 0.45 && r < b1 {
        over(&mut col, &mut a, (scale(lime, 0.45), 0.28 * smooth(0.45, 0.52, r)));
    }
    if r > 0.42 && r < b2 {
        over(&mut col, &mut a, (scale(teal, 0.55), 0.4 * smooth(0.42, 0.5, r)));
    }
    // Polar grid.
    let ringd = ((r * 13.33).fract() - 0.5).abs() / 13.33;
    let spoke = ((t * 36.0).fract() - 0.5).abs() / 36.0 * TAU * r;
    if r > 0.2 && (0.5 / 13.33 - ringd < 0.0012 || 0.5 / 36.0 * TAU * r - spoke < 0.0012) {
        over(&mut col, &mut a, (teal, 0.22));
    }
    if (r - 0.97).abs() < 0.002 || (r - 0.88).abs() < 0.0015 {
        over(&mut col, &mut a, (teal, 0.6));
    }
    // Outer ring of dots: every bit of the hash, bright for 1, faint for 0.
    if (r - 0.925).abs() < 0.02 {
        let nb = p.bits.len();
        let i = ((t * nb as f32) as usize).min(nb - 1);
        let ac = (i as f32 + 0.5) / nb as f32 * TAU;
        let (cx, cy) = (0.925 * ac.sin(), -0.925 * ac.cos());
        let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
        let rad = (PI * 0.925 / nb as f32 * 0.7).min(0.008);
        let on = p.bits[i];
        over(&mut col, &mut a, (if on { lime } else { teal }, (1.0 - smooth(rad * 0.6, rad, d)) * if on { 1.0 } else { 0.35 }));
    }
    // The wave band: thin radial bars, as tall as the content is busy.
    const BARS: usize = 320;
    let f = t * BARS as f32;
    let bi = (f.floor() as usize) % BARS;
    let local = f.fract();
    let amp = 0.05 + 0.2 * profile_at(p, bi as f32 / BARS as f32) + 0.04 * ring_noise(p, bi as f32 / BARS as f32, 11);
    let (rin, rout) = (0.38, 0.38 + amp.max(0.02));
    if r >= rin && r <= rout && (0.3..0.7).contains(&local) {
        let along = (r - rin) / (rout - rin);
        over(&mut col, &mut a, (mix(teal, lime, along.powi(2)), 0.55 + 0.45 * along));
    }
    if (r - rout).abs() < 0.004 {
        over(&mut col, &mut a, (mix(lime, [1.0; 3], 0.2), 0.8));
    }
    // Inner dust.
    if r < 0.37 {
        let g = 120.0;
        let (cx, cy) = ((x + 1.0) * g * 0.5, (y + 1.0) * g * 0.5);
        let h = hash2(cx as i32, cy as i32, 21 + p.bytes[2] as i32);
        if h < 0.22 * (r / 0.37) {
            let d = ((cx.fract() - 0.5).powi(2) + (cy.fract() - 0.5).powi(2)).sqrt();
            over(&mut col, &mut a, (lime, (1.0 - smooth(0.12, 0.22, d)) * 0.7));
        }
    }
    (col, a)
}

// ---------------------------------------------------------------- Burst

pub(crate) fn burst(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let r = (x * x + y * y).sqrt();
    let t = turn(x, y);
    let green = mix(hsv(105.0 + (p.extra[8] - 0.5) * 50.0, 0.6, 0.9), p.palette[0], 0.15);
    let mut col = [0.0; 3];
    let mut a = 0.0;
    // Faint polar grid.
    if r > 0.3 && r < 0.9 {
        let ringd = ((r * 10.0).fract() - 0.5).abs() / 10.0;
        let spoke = ((t * 48.0).fract() - 0.5).abs() / 48.0 * TAU * r;
        if 0.05 - ringd < 0.0012 || 0.5 / 48.0 * TAU * r - spoke < 0.0012 {
            over(&mut col, &mut a, (green, 0.16));
        }
    }
    // Spikes: one per bit; 1s reach further and end in a glowing tip.
    let nb = p.bits.len();
    let fi = t * nb as f32;
    for di in -1i32..=1 {
        let i = ((fi.floor() as i32 + di).rem_euclid(nb as i32)) as usize;
        let ti = (i as f32 + 0.5) / nb as f32;
        let mut dt = (t - ti).abs();
        dt = dt.min(1.0 - dt);
        let dist = dt * TAU * r;
        let on = p.bits[i];
        let len = 0.26 + 0.42 * p.profile[i * p.profile.len() / nb] + if on { 0.12 + 0.18 * p.bytes[i % p.bytes.len()] as f32 / 255.0 } else { 0.0 };
        if r > 0.22 && r < len {
            let along = (r - 0.22) / (len - 0.22);
            let w = 0.0016 + 0.0012 * (1.0 - along);
            over(&mut col, &mut a, (green, (1.0 - smooth(w * 0.5, w, dist)) * (0.3 + 0.6 * along)));
        }
        if on {
            let ang = ti * TAU;
            let (cx, cy) = (len * ang.sin(), -len * ang.cos());
            let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
            let core = 1.0 - smooth(0.003, 0.006, d);
            let glow = (-(d * d) / 0.0004).exp() * 0.5;
            over(&mut col, &mut a, (mix(green, [1.0; 3], 0.4), (core + glow * (1.0 - core)).min(1.0)));
        }
    }
    // Inner ring: one segment per DNA base, brightness by base.
    if (0.16..0.21).contains(&r) {
        let n = p.bases.len();
        let i = ((t * n as f32) as usize).min(n - 1);
        let b = p.bases[i] as f32;
        over(&mut col, &mut a, (scale(green, 0.35 + 0.22 * b), 0.95));
    }
    if (r - 0.157).abs() < 0.003 || (r - 0.213).abs() < 0.003 {
        over(&mut col, &mut a, (green, 0.8));
    }
    (col, a)
}

// ---------------------------------------------------------------- Ripple dots

pub(crate) fn ripple_dots(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    const RINGS: i32 = 34;
    let (gap, first) = (0.025, 0.05);
    let s = 0.011;
    let r = (x * x + y * y).sqrt();
    let ang = y.atan2(x);
    let e = &p.extra;
    let wob = |m: i32, th: f32| {
        let k = m as f32 * 0.0013;
        k * ((3.0 * th + e[10] * TAU).sin() + 0.6 * (5.0 * th + e[11] * TAU).sin() + 0.4 * (8.0 * th + e[12] * TAU).sin())
    };
    let count = |m: i32| ((TAU * (first + m as f32 * gap)) / s).floor() as usize;
    let mut col = [0.0; 3];
    let mut a = 0.0;
    // Guess the ring, then correct the guess for that ring's wobble.
    let guess = ((r - first) / gap).round().clamp(0.0, (RINGS - 1) as f32) as i32;
    let m0 = ((r - wob(guess, ang) - first) / gap).round() as i32;
    for m in (m0 - 1).max(0)..=(m0 + 1).min(RINGS - 1) {
        let rm = first + m as f32 * gap + wob(m, ang);
        if (r - rm).abs() > 0.012 {
            continue;
        }
        let n = count(m);
        let tt = (ang / TAU).rem_euclid(1.0);
        let i = ((tt * n as f32).round() as usize) % n;
        let ac = i as f32 / n as f32 * TAU;
        let rc = first + m as f32 * gap + wob(m, ac);
        let (cx, cy) = (rc * ac.cos(), rc * ac.sin());
        let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
        // Dot k (counted ring by ring from the centre) is bit k of the hash.
        let before: usize = (0..m).map(count).sum();
        let bit = p.bits[(before + i) % p.bits.len()];
        let rad = if bit { 0.0036 } else { 0.0024 };
        if d < rad * 1.5 {
            let inner = 1.0 - m as f32 / RINGS as f32;
            let c = if inner > 0.75 {
                mix([0.55, 0.85, 0.95], p.palette[1], 0.2)
            } else {
                palette_at(p, tt + m as f32 * 0.035 + e[13])
            };
            let c = mix(c, [0.95, 0.45, 0.35], 0.25 * (1.0 - inner) * ((ang * 2.0 + e[14] * TAU).sin() * 0.5 + 0.5));
            over(&mut col, &mut a, (c, (1.0 - smooth(rad * 0.6, rad, d)) * (0.55 + 0.45 * inner)));
        }
    }
    (col, a)
}

// ---------------------------------------------------------------- Cyber eye

/// Distance to a binary digit glyph (cell coordinates centred on 0).
pub(crate) fn glyph(bit: bool, dx: f32, dy: f32) -> f32 {
    if bit {
        dx.abs().max(dy.abs() - 0.34)
    } else {
        let e = ((dx / 0.24).powi(2) + (dy / 0.34).powi(2)).sqrt();
        (e - 1.0).abs() * 0.28
    }
}

pub(crate) fn cyber_eye(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let r = (x * x + y * y).sqrt();
    let t = turn(x, y);
    let cyan = mix([0.35, 0.82, 1.0], p.palette[1], 0.2);
    let blue = mix([0.15, 0.45, 0.95], p.palette[0], 0.2);
    let mut col = [0.0; 3];
    let mut a = 0.0;
    // Pupil with a glossy highlight.
    if r < 0.19 {
        let (hx, hy) = (x - 0.075, y + 0.085);
        let hd = (hx * hx + hy * hy).sqrt();
        let pupil = [0.0, 0.01, 0.02];
        let hl = 1.0 - smooth(0.035, 0.045, hd);
        let c = mix(pupil, mix([0.95; 3], [0.6, 0.65, 0.7], (hd / 0.045).min(1.0)), hl);
        return (c, 1.0 - smooth(0.185, 0.19, r) * 0.0);
    }
    // Iris: a radial glow with circuit lines.
    if r < 0.54 {
        let glow = (1.0 - (r - 0.19) / 0.35).max(0.0);
        over(&mut col, &mut a, (mix(blue, cyan, glow), 0.35 + 0.4 * glow));
        const LINES: usize = 200;
        let f = t * LINES as f32;
        let i = (f.floor() as usize) % LINES;
        let h1 = hash2(i as i32, 1, p.bytes[3] as i32);
        let h2 = hash2(i as i32, 2, p.bytes[4] as i32);
        let len = 0.3 + 0.22 * h1;
        let kink = 0.26 + 0.1 * h2;
        let shift = if r > kink { (h2 - 0.5) * 0.5 } else { 0.0 };
        let lt = (f - shift).fract();
        let dist = (lt - 0.5).abs() / LINES as f32 * TAU * r;
        if r > 0.2 && r < len && dist < 0.003 {
            over(&mut col, &mut a, (mix(cyan, [1.0; 3], 0.4), 1.0 - smooth(0.0012, 0.0024, dist)));
        }
        let tip = (r - len).abs();
        if tip < 0.008 && dist < 0.008 {
            let d = (tip * tip + dist * dist).sqrt();
            over(&mut col, &mut a, ([0.9, 0.97, 1.0], (1.0 - smooth(0.0025, 0.0045, (d - 0.004).abs())) * 0.9));
        }
        return (col, a);
    }
    if (r - 0.56).abs() < 0.004 {
        over(&mut col, &mut a, (cyan, 0.7));
    }
    // Rings of binary digits: the whole hash, read clockwise from the top.
    let rows = [0.61f32, 0.655, 0.70];
    let cw = 0.024;
    let mut start = 0usize;
    for &rr in &rows {
        let n = (TAU * rr / cw).floor() as usize;
        if (r - rr).abs() < 0.02 {
            let f = t * n as f32;
            let i = (f.floor() as usize) % n;
            let dx = (f.fract() - 0.5) * cw / 0.04;
            let dy = (r - rr) / 0.04;
            let bit = p.bits[(start + i) % p.bits.len()];
            let d = glyph(bit, dx, dy);
            over(&mut col, &mut a, (mix(cyan, [1.0; 3], 0.2), (1.0 - smooth(0.07, 0.11, d)) * 0.9));
        }
        start += n;
    }
    // Outer arcs and dashes, lengths from the hash bytes.
    if (0.75..0.95).contains(&r) {
        let lane = ((r - 0.75) / 0.05).floor() as usize;
        let lr = (r - 0.75) / 0.05 - lane as f32;
        let segs = 10 + lane * 6;
        let f = (t + p.extra[lane % 16] * 0.1) * segs as f32;
        let si = (f.floor() as usize) % segs;
        let b = p.bytes[(lane * 7 + si) % p.bytes.len()];
        let on = (f.fract()) < 0.25 + 0.7 * b as f32 / 255.0;
        let thick = if b & 1 == 1 { 0.45 } else { 0.18 };
        if on && (lr - 0.5).abs() < thick * 0.5 {
            over(&mut col, &mut a, (mix(blue, cyan, (b % 7) as f32 / 6.0), 0.85));
        }
    }
    (col, a)
}
