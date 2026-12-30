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

//! Art shapes for Dataprint: the whole file drawn like a visual style.
//!
//! The packed file is split into 4-bit pieces and laid out along a path
//! through the picture, from the centre outward (a planet, an eye, a gem, a
//! prism, rippling rings) or along the two strands of a DNA helix. Every
//! other pixel is decoration: glows, orbits, rungs, stars. Pixels are 8-bit
//! palette entries: 0-15 are file data, 16 and up are decoration, so the
//! decoder simply reads the path back and keeps the 0-15 values.
//!
//! The path depends only on the picture's size and uses plain arithmetic
//! (no platform maths library), so a picture made on one computer decodes
//! on any other. Data symbols are 4 bits each and PNG's own compression
//! codes them in about 4 bits, so the picture stays close to the packed size.

use crate::dataprint::Mode;

/// Largest packed file an art shape takes (bigger files use the classic looks).
pub const ART_MAX: usize = 8 << 20;

// Palette slots for decoration.
const BG: u8 = 16;
const BG2: u8 = 17;
const LINE: u8 = 18;
const LINE2: u8 = 19;
const GLOW_A: u8 = 20;
const GLOW_B: u8 = 21;
const GLOW_C: u8 = 22;
const STAR: u8 = 23;
const ACC: [u8; 4] = [24, 25, 26, 27];
const DARK: u8 = 28;
const LIGHT: u8 = 29;
const GHOST: u8 = 30;

pub fn is_art(mode: Mode) -> bool {
    matches!(mode, Mode::Orbit | Mode::Iris | Mode::HexGem | Mode::Prism | Mode::Helix | Mode::Echo) || crate::dataart2::is_mine(mode)
}

/// 256 colours: 16 data shades, then the decoration colours.
pub fn palette(mode: Mode) -> Vec<[u8; 3]> {
    if crate::dataart2::is_mine(mode) {
        return crate::dataart2::palette(mode);
    }
    struct P {
        data: [[u8; 3]; 4],
        bg: [u8; 3],
        bg2: [u8; 3],
        line: [u8; 3],
        line2: [u8; 3],
        glow: [[u8; 3]; 3],
        star: [u8; 3],
        acc: [[u8; 3]; 4],
        dark: [u8; 3],
        light: [u8; 3],
        ghost: [u8; 3],
    }
    let p = match mode {
        Mode::Iris => P {
            data: [[96, 64, 28], [206, 148, 58], [116, 182, 112], [72, 192, 204]],
            bg: [12, 14, 22],
            bg2: [18, 22, 34],
            line: [255, 214, 130],
            line2: [70, 86, 110],
            glow: [[236, 196, 120], [150, 120, 80], [62, 54, 46]],
            star: [210, 220, 240],
            acc: [[255, 214, 130], [120, 200, 180], [255, 160, 120], [180, 160, 240]],
            dark: [4, 4, 8],
            light: [250, 250, 255],
            ghost: [26, 30, 40],
        },
        Mode::HexGem => P {
            data: [[18, 58, 78], [38, 146, 150], [118, 218, 180], [206, 250, 224]],
            bg: [12, 22, 30],
            bg2: [16, 30, 40],
            line: [36, 72, 82],
            line2: [58, 104, 110],
            glow: [[150, 240, 210], [80, 170, 160], [34, 84, 90]],
            star: [200, 250, 230],
            acc: [[150, 240, 210], [120, 200, 250], [250, 220, 150], [240, 160, 200]],
            dark: [6, 12, 16],
            light: [230, 255, 245],
            ghost: [22, 40, 50],
        },
        Mode::Prism => P {
            data: [[92, 62, 142], [200, 92, 140], [248, 142, 112], [255, 202, 124]],
            bg: [250, 246, 238],
            bg2: [244, 238, 228],
            line: [232, 222, 208],
            line2: [214, 200, 186],
            glow: [[236, 190, 200], [242, 214, 218], [246, 232, 230]],
            star: [210, 190, 200],
            acc: [[200, 92, 140], [248, 142, 112], [92, 62, 142], [255, 202, 124]],
            dark: [60, 44, 80],
            light: [255, 255, 255],
            ghost: [238, 228, 222],
        },
        Mode::Helix => P {
            data: [[38, 196, 186], [62, 140, 228], [150, 112, 240], [238, 122, 200]],
            bg: [12, 16, 30],
            bg2: [16, 22, 40],
            line: [44, 56, 96],
            line2: [70, 86, 140],
            glow: [[90, 120, 200], [50, 70, 130], [28, 38, 70]],
            star: [220, 230, 255],
            acc: [[112, 220, 150], [112, 170, 250], [250, 200, 92], [245, 122, 122]],
            dark: [6, 8, 16],
            light: [240, 245, 255],
            ghost: [30, 40, 66],
        },
        Mode::Echo => P {
            data: [[22, 82, 122], [42, 142, 172], [92, 200, 190], [204, 242, 222]],
            bg: [8, 22, 34],
            bg2: [13, 33, 49],
            line: [30, 60, 80],
            line2: [50, 90, 110],
            glow: [[150, 230, 220], [80, 160, 170], [30, 70, 90]],
            star: [200, 240, 240],
            acc: [[150, 230, 220], [120, 180, 250], [250, 210, 150], [240, 160, 190]],
            dark: [4, 12, 20],
            light: [230, 250, 250],
            ghost: [18, 44, 62],
        },
        // Orbit
        _ => P {
            data: [[40, 90, 162], [58, 170, 204], [142, 122, 232], [232, 162, 240]],
            bg: [10, 12, 28],
            bg2: [16, 20, 42],
            line: [40, 52, 92],
            line2: [70, 86, 140],
            glow: [[124, 212, 255], [76, 146, 220], [38, 76, 136]],
            star: [222, 230, 255],
            acc: [[250, 204, 124], [255, 150, 172], [140, 230, 190], [190, 170, 255]],
            dark: [4, 6, 14],
            light: [240, 245, 255],
            ghost: [26, 32, 60],
        },
    };
    let mut out = vec![[0u8; 3]; 256];
    for i in 0..16 {
        let t = i as f32 / 15.0 * 3.0;
        let k = (t as usize).min(2);
        let f = t - k as f32;
        let (a, b) = (p.data[k], p.data[k + 1]);
        out[i] = [0, 1, 2].map(|c| (a[c] as f32 + (b[c] as f32 - a[c] as f32) * f).round() as u8);
    }
    out[BG as usize] = p.bg;
    out[BG2 as usize] = p.bg2;
    out[LINE as usize] = p.line;
    out[LINE2 as usize] = p.line2;
    out[GLOW_A as usize] = p.glow[0];
    out[GLOW_B as usize] = p.glow[1];
    out[GLOW_C as usize] = p.glow[2];
    out[STAR as usize] = p.star;
    for (i, c) in p.acc.iter().enumerate() {
        out[ACC[i] as usize] = *c;
    }
    out[DARK as usize] = p.dark;
    out[LIGHT as usize] = p.light;
    out[GHOST as usize] = p.ghost;
    // A mark so each art palette is told apart from the others.
    out[255] = [mode_tag(mode), 0x44, 0x4E];
    out
}

fn mode_tag(mode: Mode) -> u8 {
    match mode {
        Mode::Orbit => 1,
        Mode::Iris => 2,
        Mode::HexGem => 3,
        Mode::Prism => 4,
        Mode::Helix => 5,
        _ => 6,
    }
}

// ---------------------------------------------------------------- geometry

/// Doubled coordinates from the centre (exact integers).
pub(crate) fn centred(x: usize, y: usize, s: usize) -> (i64, i64) {
    (2 * x as i64 + 1 - s as i64, 2 * y as i64 + 1 - s as i64)
}

/// An angle-like value in [0, 1) from integer offsets, with plain division.
pub(crate) fn turn(dx: i64, dy: i64) -> f64 {
    if dx == 0 && dy == 0 {
        return 0.0;
    }
    let p = dy as f64 / (dx.abs() + dy.abs()) as f64;
    let a = if dx < 0 {
        2.0 - p
    } else if dy < 0 {
        4.0 + p
    } else {
        p
    };
    a / 4.0
}

/// sin with plain arithmetic, the same on every computer.
pub(crate) fn dsin(x: f64) -> f64 {
    let tau = std::f64::consts::TAU;
    let mut x = x - (x / tau).floor() * tau; // 0..2π
    if x > std::f64::consts::PI {
        x -= tau; // -π..π
    }
    let half = std::f64::consts::FRAC_PI_2;
    if x > half {
        x = std::f64::consts::PI - x;
    } else if x < -half {
        x = -std::f64::consts::PI - x;
    }
    let x2 = x * x;
    x * (1.0 - x2 / 6.0 * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0 * (1.0 - x2 / 72.0 * (1.0 - x2 / 110.0)))))
}

/// How far a pixel is from the centre in the shape's own measure (pixels).
fn measure(mode: Mode, dx: i64, dy: i64) -> f64 {
    match mode {
        Mode::HexGem => {
            let (ax, ay) = (dx.abs() as f64, dy.abs() as f64);
            (ay).max((ax * 1.732_050_807_568_877_2 + ay) / 2.0) / 2.0
        }
        Mode::Prism => (dx.abs() + dy.abs()) as f64 / 2.0,
        _ => ((dx * dx + dy * dy) as f64).sqrt() / 2.0,
    }
}

/// Outermost measure data may reach.
fn limit(mode: Mode, s: usize) -> f64 {
    let s = s as f64;
    match mode {
        Mode::Prism => s * 0.47,
        Mode::HexGem => s * 0.43,
        Mode::Echo => s * 0.47,
        Mode::Orbit => s * 0.36,
        _ => s * 0.44,
    }
}

fn iris_hole(s: usize) -> f64 {
    s as f64 * 0.11
}

fn echo_period(s: usize) -> f64 {
    (s as f64 / 36.0).max(5.0)
}

/// Helix strands: centre lines and half thickness, for a column.
struct Strands {
    y1: f64,
    y2: f64,
    half: f64,
}

fn helix_margin(s: usize) -> usize {
    s / 24
}

fn strands(s: usize, x: usize) -> Strands {
    let sf = s as f64;
    let m = helix_margin(s) as f64;
    let period = (sf - 2.0 * m) / 1.75;
    let t = std::f64::consts::TAU * (x as f64 - m) / period;
    let amp = sf * 0.27;
    let c = sf / 2.0;
    let sv = dsin(t);
    Strands { y1: c + amp * sv, y2: c - amp * sv, half: sf * 0.064 }
}

fn on_strand(st: &Strands, y: usize) -> bool {
    let yc = y as f64 + 0.5;
    (yc - st.y1).abs() <= st.half || (yc - st.y2).abs() <= st.half
}

/// Can this pixel hold data?
fn eligible(mode: Mode, s: usize, x: usize, y: usize) -> bool {
    match mode {
        Mode::Helix => {
            let m = helix_margin(s);
            x >= m && x < s - m && on_strand(&strands(s, x), y)
        }
        _ => {
            let (dx, dy) = centred(x, y, s);
            let r = measure(mode, dx, dy);
            if r > limit(mode, s) {
                return false;
            }
            match mode {
                Mode::Iris => r >= iris_hole(s),
                Mode::Echo => {
                    let p = echo_period(s);
                    r - (r / p).floor() * p < p * 0.72
                }
                _ => true,
            }
        }
    }
}

/// The path the data follows: pixel positions (y * s + x) in order.
pub fn path(mode: Mode, s: usize) -> Vec<u32> {
    if mode == Mode::Helix {
        let mut out = Vec::new();
        let m = helix_margin(s);
        for x in m..s - m {
            let st = strands(s, x);
            for y in 0..s {
                if on_strand(&st, y) {
                    out.push((y * s + x) as u32);
                }
            }
        }
        return out;
    }
    let mut keyed: Vec<(u64, u32)> = Vec::new();
    for y in 0..s {
        for x in 0..s {
            if eligible(mode, s, x, y) {
                let (dx, dy) = centred(x, y, s);
                let r = measure(mode, dx, dy);
                let key = ((r * 64.0) as u64) << 24 | (turn(dx, dy) * (1u64 << 24) as f64) as u64;
                keyed.push((key, (y * s + x) as u32));
            }
        }
    }
    keyed.sort_unstable();
    keyed.into_iter().map(|(_, p)| p).collect()
}

fn capacity(mode: Mode, s: usize) -> usize {
    let mut n = 0;
    for y in 0..s {
        for x in 0..s {
            n += eligible(mode, s, x, y) as usize;
        }
    }
    n
}

/// The smallest square (side in steps of 64) that holds `symbols` pieces.
fn side_for(mode: Mode, symbols: usize) -> usize {
    let frac = match mode {
        Mode::Helix => 0.19,
        Mode::Orbit => 0.38,
        Mode::Echo => 0.45,
        Mode::Iris => 0.55,
        Mode::Prism => 0.42,
        _ => 0.55,
    };
    let mut s = (((symbols as f64 / frac).sqrt() as usize) / 64 * 64).max(64);
    while capacity(mode, s) < symbols {
        s += 64;
    }
    s
}

// ---------------------------------------------------------------- drawing

pub(crate) fn hash(x: usize, y: usize) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 12)
}

/// Decoration for a pixel that isn't data. `reach` is how far the data goes.
fn decoration(mode: Mode, s: usize, x: usize, y: usize, reach: f64, used_eligible: bool) -> u8 {
    let sf = s as f64;
    if mode == Mode::Helix {
        let m = helix_margin(s);
        if used_eligible {
            return GHOST;
        }
        if x >= m && x < s - m {
            let st = strands(s, x);
            let yc = y as f64 + 0.5;
            let d = (yc - st.y1).abs().min((yc - st.y2).abs());
            if d <= st.half + 2.0 {
                return GLOW_B;
            }
            if d <= st.half + 4.0 {
                return GLOW_C;
            }
            let step = (s / 22).max(6);
            let (lo, hi) = if st.y1 < st.y2 { (st.y1, st.y2) } else { (st.y2, st.y1) };
            if (x - m) % step < (step / 4).max(2) && yc > lo + st.half && yc < hi - st.half {
                let rung = (x - m) / step;
                let mid = (lo + hi) / 2.0;
                let pair = if yc < mid { rung % 4 } else { 3 - rung % 4 };
                return ACC[pair];
            }
        }
        if hash(x, y) % 1400 == 0 {
            return STAR;
        }
        return if y % 2 == 0 && (y / 2) % 16 == 0 { BG2 } else { BG };
    }
    let (dx, dy) = centred(x, y, s);
    let r = measure(mode, dx, dy);
    match mode {
        Mode::Iris => {
            let hole = iris_hole(s);
            if r < hole - 2.0 {
                let (hx, hy) = (dx as f64 / 2.0 + hole * 0.35, dy as f64 / 2.0 + hole * 0.35);
                return if hx * hx + hy * hy < (hole * 0.28) * (hole * 0.28) { LIGHT } else { DARK };
            }
            if r < hole {
                return LINE;
            }
            if r <= reach + 2.0 {
                return if used_eligible { GHOST } else { LINE };
            }
            if r <= reach + 4.0 {
                return GLOW_A;
            }
            if r <= reach + 7.0 {
                return GLOW_B;
            }
            if r <= reach + 10.0 {
                return GLOW_C;
            }
            let lash_in = reach + 14.0;
            if r > lash_in && r < lash_in + sf * 0.035 && (turn(dx, dy) * 96.0).fract() < 0.18 {
                return LINE2;
            }
            if hash(x, y) % 1800 == 0 {
                return STAR;
            }
            BG
        }
        Mode::Echo => {
            if r <= limit(mode, s) {
                if used_eligible {
                    return GHOST;
                }
                if r > reach {
                    return BG2;
                }
                return LINE;
            }
            if r < limit(mode, s) + 3.0 {
                return GLOW_C;
            }
            BG
        }
        _ => {
            // Orbit, Hex gem, Prism: a glowing edge, then rings or lines.
            if r <= reach + 1.5 {
                return GLOW_A;
            }
            if r <= reach + 3.5 {
                return GLOW_B;
            }
            if r <= reach + 6.0 {
                return GLOW_C;
            }
            let gap = (sf * 0.045).max(6.0);
            let k = ((r - reach) / gap).round();
            if k >= 1.0 && (r - (reach + k * gap)).abs() < 0.6 && r < sf * 0.5 {
                if mode == Mode::Orbit && (k as usize) <= 3 {
                    return LINE;
                }
                if mode != Mode::Orbit {
                    return LINE;
                }
            }
            if mode == Mode::Orbit {
                // Moons on the first three orbits.
                for k in 1..=3usize {
                    let rk = reach + k as f64 * gap;
                    let ang = [0.12, 0.55, 0.81][k - 1];
                    let (cx, cy) = moon_at(rk, ang);
                    let (px, py) = (dx as f64 / 2.0 - cx, dy as f64 / 2.0 - cy);
                    let mr = (sf * 0.012).max(2.0) + k as f64 * 0.5;
                    if px * px + py * py <= mr * mr {
                        return ACC[k - 1];
                    }
                }
                if hash(x, y) % 1300 == 0 {
                    return STAR;
                }
            }
            if mode == Mode::Prism && ((x + y) % 24 == 0 || (x + s - y) % 24 == 0) {
                return LINE;
            }
            BG
        }
    }
}

/// A point at `r` from the centre, at a fraction `t` of a turn (plain maths).
fn moon_at(r: f64, t: f64) -> (f64, f64) {
    let a = t * std::f64::consts::TAU;
    (r * dsin(a + std::f64::consts::FRAC_PI_2), r * dsin(a))
}

/// Lay `data` out as an art shape: (side, one palette index per pixel).
pub fn layout(mode: Mode, data: &[u8]) -> Result<(usize, Vec<u8>), String> {
    if data.len() > ART_MAX {
        return Err(format!(
            "Art shapes hold files that pack to {} MB or less; this one packs to {}. Use one of the classic looks.",
            ART_MAX >> 20,
            crate::dna::human_size(data.len() as u64)
        ));
    }
    if crate::dataart2::is_mine(mode) {
        return Ok(crate::dataart2::layout(mode, data));
    }
    let symbols = data.len() * 2;
    let s = side_for(mode, symbols);
    let order = path(mode, s);
    Ok((s, paint(mode, s, &order, symbols, |i| {
        let b = data[i / 2];
        if i % 2 == 0 {
            b >> 4
        } else {
            b & 15
        }
    })))
}

fn paint(mode: Mode, s: usize, order: &[u32], symbols: usize, value: impl Fn(usize) -> u8) -> Vec<u8> {
    let symbols = symbols.min(order.len());
    let reach = order[..symbols]
        .last()
        .map(|&p| {
            let (x, y) = (p as usize % s, p as usize / s);
            let (dx, dy) = centred(x, y, s);
            measure(mode, dx, dy)
        })
        .unwrap_or(0.0);
    let mut used = vec![false; s * s];
    for &p in &order[symbols..] {
        used[p as usize] = true;
    }
    let mut img = vec![0u8; s * s];
    for y in 0..s {
        for x in 0..s {
            img[y * s + x] = decoration(mode, s, x, y, reach, used[y * s + x]);
        }
    }
    for (i, &p) in order[..symbols].iter().enumerate() {
        img[p as usize] = value(i);
    }
    img
}

/// Read the data back from an art picture (one palette index per pixel).
pub fn extract(mode: Mode, s: usize, img: &[u8]) -> Vec<u8> {
    if crate::dataart2::is_mine(mode) {
        return crate::dataart2::extract(mode, s, img);
    }
    let order = path(mode, s);
    let mut out = Vec::with_capacity(order.len() / 2);
    for pair in order.chunks(2) {
        let hi = img.get(pair[0] as usize).copied().unwrap_or(0) & 15;
        let lo = pair.get(1).and_then(|&p| img.get(p as usize)).copied().unwrap_or(0) & 15;
        out.push((hi << 4) | lo);
    }
    out
}

/// A small sample of the shape for the gallery.
pub fn sample(mode: Mode, bytes: &[u8], size: usize) -> Vec<u8> {
    if crate::dataart2::is_mine(mode) {
        return crate::dataart2::sample(mode, bytes, size);
    }
    let order = path(mode, size);
    let symbols = order.len() * 4 / 5;
    paint(mode, size, &order, symbols, |i| {
        let b = bytes[(i / 2) % bytes.len()].rotate_left((i / (2 * bytes.len())) as u32);
        if i % 2 == 0 {
            b >> 4
        } else {
            b & 15
        }
    })
}
