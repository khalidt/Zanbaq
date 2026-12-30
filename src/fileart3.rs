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

//! File DNA art shapes after the geometry styles: Wave mesh, Binary shapes
//! and Dot bloom.
//!
//! Same scheme as `fileart2` (whose `Ctx` hands these shapes over to
//! `Shape3`): the packed file is cut into 4-bit pieces placed on the shape's
//! data pixels in a fixed order, every other pixel is decoration. The shapes
//! depend only on the picture's side and use plain arithmetic (`dsin`, `sqrt`),
//! so a picture made on one computer decodes on any other. Where a rough
//! angle is needed to find nearby dots, the exact choice is still made with
//! plain arithmetic among a generous set of candidates.

use crate::fileart::dsin;
use crate::filedna::Mode;

const TAU: f64 = std::f64::consts::TAU;
const PI: f64 = std::f64::consts::PI;

// Decoration palette entries (shared numbering with `fileart2`).
const BG: u8 = 16;
const BG2: u8 = 17;
const LINE: u8 = 18;
const LINE2: u8 = 19;
const GLOW_A: u8 = 20;
const GLOW_B: u8 = 21;
const GLOW_C: u8 = 22;
const DARK: u8 = 28;
const LIGHT: u8 = 29;
const GHOST: u8 = 30;
/// Binary shapes: data shades per colour band, then soft band tints.
const BAND_BASE: [u8; 4] = [0, 32, 48, 64];
const TINT: u8 = 80;
const TINT_SOFT: u8 = 84;
const SPHERE: u8 = 88;

pub fn is_mine(mode: Mode) -> bool {
    matches!(mode, Mode::WaveMesh | Mode::BinaryShapes | Mode::DotBloom)
}

pub fn info(mode: Mode) -> Option<(&'static str, &'static str, &'static str)> {
    Some(match mode {
        Mode::WaveMesh => ("Wave mesh", "wave-mesh", "A ribbon of wavy lines on deep navy: the file runs along smooth curves, tight and bright in the middle, wide apart outside."),
        Mode::BinaryShapes => ("Binary shapes", "binary-shapes", "Rows of outlined 0s, 1s, squares, hexagons and bars on a light page: the file fills their strokes in orange, pink, violet and blue."),
        Mode::DotBloom => ("Dot bloom", "dot-bloom", "A ruffled shell of dots around a dotted sphere: every dot of the shell holds a piece of the file."),
        _ => return None,
    })
}

fn dcos(x: f64) -> f64 {
    dsin(x + PI / 2.0)
}

fn fract(v: f64) -> f64 {
    v - v.floor()
}

/// Rows covered by one column of a line: (first row, last row, core line).
type Span = (u32, u32, bool);

pub(crate) struct Shape3 {
    mode: Mode,
    s: usize,
    sf: f64,
    // Wave mesh: merged spans per column.
    col_start: Vec<u32>,
    spans: Vec<Span>,
    // Binary shapes: rows of placed tokens (centre y, items).
    rows: Vec<(f64, Vec<Item>)>,
    unit: f64,
    // Dot bloom.
    rings: usize,
    /// Dot bloom: every dot's centre (from the picture centre), ring by ring.
    dots: Vec<Vec<(f64, f64)>>,
}

#[derive(Clone, Copy)]
enum Glyph {
    Digit(bool),
    Square,
    Hex,
    Wide,
    Tall,
}

#[derive(Clone, Copy)]
struct Item {
    g: Glyph,
    x0: f64,
    w: f64,
}

impl Glyph {
    fn width(self) -> f64 {
        match self {
            Glyph::Digit(_) => 0.55,
            Glyph::Square => 0.95,
            Glyph::Hex => 1.1,
            Glyph::Wide => 2.0,
            Glyph::Tall => 0.6,
        }
    }
}

// ---------------------------------------------------------------- wave mesh geometry

const W_OMEGA: [f64; 3] = [PI * 1.3, PI * 2.6, PI * 4.9];
const W_PHASE: [f64; 3] = [0.7, 2.1, 4.0];
const W_AMP: [f64; 3] = [0.42, 0.2, 0.08];
const W_DELTA: [f64; 3] = [1.6, -1.5, 1.2];

fn wave_lines(sf: f64) -> usize {
    ((sf / 14.0) as usize).clamp(14, 60)
}

/// Height of line `t` (-1..1) at `u` (-1..1), in pixels.
fn wave_y(sf: f64, t: f64, u: f64) -> f64 {
    let at = t.abs();
    let spread = 0.12 + 0.88 * at * (0.6 + 0.4 * at);
    let mut v = 0.0;
    for k in 0..3 {
        v += W_AMP[k] * dsin(W_OMEGA[k] * u + W_PHASE[k] + W_DELTA[k] * t);
    }
    let env = 0.8 + 0.2 * dsin(PI * 0.5 * u + 1.0);
    sf * 0.5 + sf * 0.42 * (t * 0.07 + spread * env * v)
}

// ---------------------------------------------------------------- binary shapes geometry

fn glyph_dist(bit: bool, dx: f64, dy: f64) -> f64 {
    if bit {
        dx.abs().max(dy.abs() - 0.34)
    } else {
        let e = ((dx / 0.24) * (dx / 0.24) + (dy / 0.34) * (dy / 0.34)).sqrt();
        (e - 1.0).abs() * 0.28
    }
}

fn sd_box(x: f64, y: f64, hw: f64, hh: f64) -> f64 {
    let qx = x.abs() - hw;
    let qy = y.abs() - hh;
    (qx.max(0.0) * qx.max(0.0) + qy.max(0.0) * qy.max(0.0)).sqrt() + qx.max(qy).min(0.0)
}

fn sd_hex(x: f64, y: f64, r: f64) -> f64 {
    let (kx, ky, kz) = (-0.866_025_403_784_438_6, 0.5, 0.577_350_269_189_625_8);
    let (mut px, mut py) = (x.abs(), y.abs());
    let d = 2.0 * (kx * px + ky * py).min(0.0);
    px -= d * kx;
    py -= d * ky;
    px -= px.clamp(-kz * r, kz * r);
    py -= r;
    (px * px + py * py).sqrt() * if py < 0.0 { -1.0 } else { 1.0 }
}

// ---------------------------------------------------------------- dot bloom geometry

const S_IN: f64 = 0.36;

fn bloom_r(sf: f64, th: f64) -> f64 {
    sf * 0.4 * (1.0 + 0.075 * dcos(6.0 * th + 0.5) + 0.04 * dcos(3.0 * th + 1.3))
}

fn bloom_ruffle(sf: f64, th: f64, s: f64) -> f64 {
    sf * 0.4 * s * s * s.sqrt() * 0.03 * dsin(11.0 * th + 2.0 + 6.0 * s)
}

fn bloom_spacing(sf: f64) -> f64 {
    (sf / 110.0).max(5.0)
}

impl Shape3 {
    /// `dashed`: the v1.26.0 Wave mesh, whose outer lines were dashed
    /// (kept to read those pictures).
    pub fn new(mode: Mode, s: usize, dashed: bool) -> Option<Shape3> {
        if !is_mine(mode) {
            return None;
        }
        let sf = s as f64;
        let mut sh = Shape3 { mode, s, sf, col_start: Vec::new(), spans: Vec::new(), rows: Vec::new(), unit: 1.0, rings: 0, dots: Vec::new() };
        match mode {
            Mode::WaveMesh => sh.build_waves(dashed),
            Mode::BinaryShapes => sh.build_rows(),
            _ => {
                let gap = bloom_spacing(sf);
                sh.rings = ((sf * 0.4 * (1.0 - S_IN) / gap) as usize).max(6);
                let step = (1.0 - S_IN) / sh.rings as f64;
                sh.dots = (0..=sh.rings)
                    .map(|j| {
                        let s = S_IN + j as f64 * step;
                        let nd = ((TAU * s * sf * 0.4 / gap) as usize).max(12);
                        let shift = if j % 2 == 1 { 0.5 } else { 0.0 };
                        (0..nd)
                            .map(|k| {
                                let tk = (k as f64 + shift) / nd as f64 * TAU;
                                let rr = s * bloom_r(sf, tk) + bloom_ruffle(sf, tk, s);
                                (rr * dcos(tk), rr * dsin(tk))
                            })
                            .collect()
                    })
                    .collect();
            }
        }
        Some(sh)
    }

    fn build_waves(&mut self, dashed: bool) {
        let (s, sf) = (self.s, self.sf);
        let nl = wave_lines(sf);
        let m = sf * 0.04;
        let w = sf - 2.0 * m;
        let half = (sf * 0.0022).max(0.75);
        self.col_start = Vec::with_capacity(s + 1);
        let mut raw: Vec<(f64, f64, bool)> = Vec::with_capacity(nl);
        for x in 0..s {
            self.col_start.push(self.spans.len() as u32);
            let xf = x as f64 + 0.5;
            if xf < m || xf > sf - m {
                continue;
            }
            let ul = (x as f64 - m) / w * 2.0 - 1.0;
            let ur = (x as f64 + 1.0 - m) / w * 2.0 - 1.0;
            let uc = (xf - m) / w * 2.0 - 1.0;
            raw.clear();
            for i in 0..nl {
                let t = i as f64 / (nl - 1) as f64 * 2.0 - 1.0;
                let core = t.abs() < 0.24;
                if dashed && !core && fract((uc + 1.0) * 34.0 + i as f64 * 0.37) >= 0.62 {
                    continue;
                }
                let (a, b) = (wave_y(sf, t, ul), wave_y(sf, t, ur));
                raw.push((a.min(b) - half, a.max(b) + half, core));
            }
            // Rows whose centre falls inside, merged.
            let mut cols: Vec<Span> = raw
                .iter()
                .filter_map(|&(lo, hi, core)| {
                    let y0 = (lo - 0.5).ceil().max(0.0);
                    let y1 = (hi - 0.5).floor().min(sf - 1.0);
                    (y1 >= y0).then_some((y0 as u32, y1 as u32, core))
                })
                .collect();
            cols.sort_unstable_by_key(|c| c.0);
            let mut merged: Vec<Span> = Vec::with_capacity(cols.len());
            for c in cols {
                if let Some(last) = merged.last_mut() {
                    if c.0 <= last.1 + 1 {
                        last.1 = last.1.max(c.1);
                        last.2 |= c.2;
                        continue;
                    }
                }
                merged.push(c);
            }
            self.spans.extend(merged);
        }
        self.col_start.push(self.spans.len() as u32);
    }

    fn wave_span(&self, x: usize, y: usize) -> Option<&Span> {
        let (a, b) = (self.col_start[x] as usize, self.col_start[x + 1] as usize);
        let col = &self.spans[a..b];
        let y = y as u32;
        let i = col.partition_point(|sp| sp.1 < y);
        col.get(i).filter(|sp| sp.0 <= y)
    }

    fn build_rows(&mut self) {
        let sf = self.sf;
        let unit = (sf / 24.0).max(10.0);
        let row_h = 1.45 * unit;
        let nrows = (((sf * 0.84) / row_h) as usize).max(3);
        let width = sf * 0.86;
        // A fixed run of tokens, like bits read off a tape.
        let mut seed = 0x5EED_B17Eu64;
        let mut next = move || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as u32
        };
        let gap = 0.32;
        let mut rows = Vec::with_capacity(nrows);
        for r in 0..nrows {
            let t = (r as f64 + 0.5) / nrows as f64 * 2.0 - 1.0;
            let env = (1.0 - t * t * 0.7).sqrt();
            let cap = width * env / unit;
            let mut items: Vec<(Glyph, f64)> = Vec::new();
            let mut used = 0.0;
            loop {
                let v = next();
                let group: Vec<Glyph> = if v & 1 == 0 {
                    let n = 2 + (v >> 1) % 3;
                    (0..n).map(|k| Glyph::Digit((v >> (4 + k)) & 1 == 1)).collect()
                } else {
                    vec![match (v >> 1) % 4 {
                        0 => Glyph::Square,
                        1 => Glyph::Hex,
                        2 => Glyph::Wide,
                        _ => Glyph::Tall,
                    }]
                };
                let gw: f64 = group.iter().map(|g| g.width()).sum();
                if used + gw > cap {
                    break;
                }
                for g in group {
                    items.push((g, used));
                    used += g.width();
                }
                used += gap;
            }
            let total = (used - gap).max(0.0);
            let y = sf * 0.5 + (r as f64 + 0.5 - nrows as f64 / 2.0) * row_h;
            let placed = items
                .into_iter()
                .map(|(g, at)| Item { g, x0: sf * 0.5 + (at - total / 2.0) * unit, w: g.width() * unit })
                .collect();
            rows.push((y, placed));
        }
        self.rows = rows;
        self.unit = unit;
    }

    /// Binary shapes: (row, item index, distance to the stroke centre line).
    fn shape_hit(&self, x: usize, y: usize) -> Option<(usize, usize, f64)> {
        let u = self.unit;
        let (xf, yf) = (x as f64 + 0.5, y as f64 + 0.5);
        let row_h = 1.45 * u;
        let r = self.rows.iter().position(|(cy, _)| (yf - cy).abs() < row_h * 0.5)?;
        let (cy, items) = &self.rows[r];
        let dy = yf - cy;
        let i = items.partition_point(|it| it.x0 + it.w < xf - u * 0.1);
        let lw = (u * 0.075).max(1.2);
        for j in i.saturating_sub(1)..(i + 2).min(items.len()) {
            let it = items[j];
            let cx = it.x0 + it.w * 0.5;
            let lx = xf - cx;
            let d = match it.g {
                Glyph::Digit(b) => {
                    let c = 0.55 * u * 1.25;
                    glyph_dist(b, lx / c, dy / c) * c
                }
                Glyph::Square => sd_box(lx, dy, 0.42 * u, 0.42 * u).abs(),
                Glyph::Hex => sd_hex(dy, lx, 0.5 * u).abs(),
                Glyph::Wide => sd_box(lx, dy, it.w * 0.5, 0.3 * u).abs(),
                Glyph::Tall => sd_box(lx, dy, 0.26 * u, 0.62 * u).abs(),
            };
            if d <= lw {
                return Some((r, j, d));
            }
        }
        None
    }

    /// Dot bloom: (ring, dot, distance to the dot's centre, dot radius).
    fn bloom_dot(&self, x: usize, y: usize) -> Option<(usize, usize, f64, f64)> {
        let sf = self.sf;
        let (dx, dy) = (x as f64 + 0.5 - sf * 0.5, y as f64 + 0.5 - sf * 0.5);
        let r = (dx * dx + dy * dy).sqrt();
        let rings = self.rings;
        let gap = (1.0 - S_IN) / rings as f64;
        // Far inside or outside the shell (with room to spare): no dot.
        let (big, spare) = (sf * 0.4, bloom_spacing(sf) + 2.0);
        if r < S_IN * big * 0.885 - big * 0.03 - spare || r > big * 1.115 + big * 0.03 + spare {
            return None;
        }
        // A rough angle only picks candidates; the choice below is exact.
        let th0 = dy.atan2(dx);
        let r0 = bloom_r(sf, th0);
        let mut s0 = r / r0;
        for _ in 0..2 {
            s0 = (r - bloom_ruffle(sf, th0, s0.clamp(0.0, 1.0))) / r0;
        }
        if s0 < S_IN - 3.0 * gap || s0 > 1.0 + 3.0 * gap {
            return None;
        }
        let j0 = ((s0 - S_IN) / gap).round() as i64;
        let spacing = bloom_spacing(sf);
        let mut best: Option<(usize, usize, f64)> = None;
        for j in (j0 - 2)..=(j0 + 2) {
            if j < 0 || j > rings as i64 {
                continue;
            }
            let j = j as usize;
            let ring = &self.dots[j];
            let nd = ring.len();
            let shift = if j % 2 == 1 { 0.5 } else { 0.0 };
            let kf = fract(th0 / TAU) * nd as f64 - shift;
            let k0 = kf.floor() as i64;
            for k in (k0 - 2)..=(k0 + 3) {
                let kk = k.rem_euclid(nd as i64) as usize;
                let (px, py) = ring[kk];
                let d2 = (dx - px) * (dx - px) + (dy - py) * (dy - py);
                if best.map(|b| d2 < b.2).unwrap_or(true) {
                    best = Some((j, kk, d2));
                }
            }
        }
        best.map(|(j, k, d2)| {
            let s = S_IN + j as f64 * gap;
            (j, k, d2.sqrt(), spacing * 0.36 * (0.8 + 0.4 * s))
        })
    }

    pub fn slot(&self, x: usize, y: usize) -> Option<u64> {
        let s = self.s;
        let p = (y * s + x) as u64;
        match self.mode {
            Mode::WaveMesh => self.wave_span(x, y).map(|_| (x as u64) << 32 | y as u64),
            Mode::BinaryShapes => self.shape_hit(x, y).map(|(r, j, _)| (r as u64) << 52 | (j as u64) << 40 | p),
            _ => {
                let (j, k, d, dr) = self.bloom_dot(x, y)?;
                (d <= dr).then_some((j as u64) << 48 | (k as u64) << 28 | p)
            }
        }
    }

    /// Palette offset of a data pixel.
    pub fn base(&self, x: usize, _y: usize) -> u8 {
        if self.mode == Mode::BinaryShapes {
            BAND_BASE[(x * 4 / self.s).min(3)]
        } else {
            0
        }
    }

    pub fn decoration(&self, x: usize, y: usize, unused: bool) -> u8 {
        let sf = self.sf;
        let (xf, yf) = (x as f64 + 0.5, y as f64 + 0.5);
        let (dx, dy) = (xf - sf * 0.5, yf - sf * 0.5);
        let r = (dx * dx + dy * dy).sqrt() / sf;
        match self.mode {
            Mode::WaveMesh => {
                if unused {
                    return GHOST;
                }
                if r < 0.3 {
                    BG
                } else if r < 0.55 {
                    BG2
                } else {
                    DARK
                }
            }
            Mode::BinaryShapes => {
                if unused {
                    return GHOST;
                }
                // Soft upright glows behind the four colour bands.
                let band = ((xf / sf * 4.0) as usize).min(3);
                let cx = (band as f64 + 0.5) / 4.0;
                let off = (xf / sf - cx).abs() * 4.0;
                let vy = (yf / sf - 0.5).abs();
                if vy < 0.36 && off < 0.35 {
                    TINT + band as u8
                } else if vy < 0.42 && off < 0.6 {
                    TINT_SOFT + band as u8
                } else {
                    BG
                }
            }
            _ => {
                if unused {
                    return GHOST;
                }
                // The sphere: shaded in steps, with a grid of light dots.
                let rs = sf * 0.4 * 0.3;
                let q = (dx * dx + dy * dy).sqrt() / rs;
                if q < 1.0 {
                    let z = (1.0 - q * q).sqrt();
                    let (nx, ny) = (dx / rs, dy / rs);
                    let lat = ny * 7.0;
                    let lon = nx / (1.0 - ny * ny).max(0.05).sqrt() * 7.0;
                    let dd = ((lat - lat.round()).powi(2) + (lon - lon.round()).powi(2)).sqrt();
                    if dd < 0.16 && z > 0.25 {
                        return LIGHT;
                    }
                    if q > 0.93 {
                        return SPHERE + 4;
                    }
                    let light = (-0.45 * nx - 0.55 * ny + 0.7 * z).max(0.0);
                    return SPHERE + ((light * 4.0) as u8).min(3);
                }
                if r < 0.2 {
                    LINE
                } else if r < 0.36 {
                    BG
                } else if r < 0.52 {
                    BG2
                } else {
                    DARK
                }
            }
        }
    }
}

/// The shape's colours, written over `out` (256 entries).
pub fn palette(mode: Mode, out: &mut [[u8; 3]]) {
    let ramp = |out: &mut [[u8; 3]], base: usize, a: [u8; 3], b: [u8; 3]| {
        for v in 0..16 {
            let t = v as f32 / 15.0;
            out[base + v] = [0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8);
        }
    };
    let mix = |a: [u8; 3], b: [u8; 3], t: f32| [0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8);
    match mode {
        Mode::WaveMesh => {
            ramp(out, 0, [70, 120, 170], [200, 245, 255]);
            out[BG as usize] = [14, 21, 54];
            out[BG2 as usize] = [11, 17, 45];
            out[DARK as usize] = [8, 12, 35];
            out[GHOST as usize] = [40, 64, 100];
        }
        Mode::BinaryShapes => {
            let bands = [[236, 140, 50], [226, 92, 140], [128, 88, 220], [56, 150, 228]];
            let page = [246u8, 246, 249];
            for (k, c) in bands.iter().enumerate() {
                ramp(out, BAND_BASE[k] as usize, mix(*c, [40, 30, 60], 0.3), mix(*c, [255, 255, 255], 0.15));
                out[(TINT + k as u8) as usize] = mix(page, *c, 0.14);
                out[(TINT_SOFT + k as u8) as usize] = mix(page, *c, 0.07);
            }
            out[BG as usize] = page;
            out[GHOST as usize] = [214, 214, 222];
        }
        Mode::DotBloom => {
            ramp(out, 0, [96, 88, 200], [255, 214, 240]);
            out[BG as usize] = [30, 18, 43];
            out[BG2 as usize] = [25, 15, 37];
            out[LINE as usize] = [34, 20, 49];
            out[DARK as usize] = [20, 12, 31];
            out[GHOST as usize] = [60, 44, 90];
            out[LIGHT as usize] = [210, 210, 255];
            let deep = [40u8, 46, 130];
            let lit = [130, 140, 240];
            for k in 0..4 {
                out[(SPHERE + k) as usize] = mix(deep, lit, k as f32 / 3.0);
            }
            out[(SPHERE + 4) as usize] = [190, 180, 250];
        }
        _ => {}
    }
    let _ = (LINE2, GLOW_A, GLOW_B, GLOW_C);
}
