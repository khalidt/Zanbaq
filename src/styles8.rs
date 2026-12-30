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

//! Lily styles (Zanbaq means lily). Each is a lily whose number of flowers,
//! petals, colours and details come from the hash and the content, and which
//! spells out every bit of the hash:
//!
//! * Gold lily: one to three lilies of dots that dissolve into sparkles, like
//!   the app's icon, in gold or other metals and colours; bigger dots are the
//!   1 bits.
//! * Line lily: the petals as fine nested outlines, framed by a ring of
//!   dashes; long dashes are the 1 bits.
//! * Lily bouquet, Satin lily and Star lily: painted lilies with shaded,
//!   recurving petals, stamens, leaves and buds; the dark speckles on the
//!   petals are the 1 bits.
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
    fn pick<T: Copy>(&mut self, v: &[T]) -> T {
        v[(self.next() % v.len() as u64) as usize]
    }
}

/// One petal (or leaf, or bud): its base, direction, length, width and a
/// sideways bend.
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

/// Six petals (three outer, three inner) around (ox, oy), shaped by the hash.
fn petals(r: &mut Rng, ox: f32, oy: f32, len_scale: f32, wid_scale: f32) -> Vec<Petal> {
    let rot = r.range(0.0, TAU);
    let mut v = Vec::new();
    for k in 0..6 {
        let outer = k % 2 == 0;
        let base = rot + k as f32 * TAU / 6.0 + r.range(-0.12, 0.12);
        v.push(Petal {
            ox,
            oy,
            ang: base,
            len: len_scale * if outer { r.range(0.74, 0.86) } else { r.range(0.62, 0.74) },
            wid: wid_scale * if outer { r.range(0.15, 0.2) } else { r.range(0.17, 0.23) },
            bend: r.range(-0.16, 0.16),
        });
    }
    // Inner petals are drawn on top of the outer ones.
    v.sort_by_key(|p| (p.len < 0.7 * len_scale) as u8);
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

/// One gold lily: centre, size and colour.
pub(crate) struct GoldFlower {
    cx: f32,
    cy: f32,
    s: f32,
    col: [f32; 3],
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

// ---------------------------------------------------------------- painted lilies

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    Bouquet,
    Satin,
    Star,
}

/// One painted lily, slightly turned: its petals live in a "flower frame"
/// that is squashed along one axis to look tilted.
pub(crate) struct Bloom {
    cx: f32,
    cy: f32,
    rs: f32,
    rc: f32,
    squash: f32,
    size: f32,
    hue: f32,
    /// In the flower frame, back to front.
    petals: Vec<Petal>,
    /// Stamens in picture space: (end x, end y, bend), then the pistil.
    stamens: Vec<(f32, f32, f32)>,
    pistil: (f32, f32),
}

impl Bloom {
    fn to_frame(&self, x: f32, y: f32) -> (f32, f32) {
        let (dx, dy) = (x - self.cx, y - self.cy);
        (dx * self.rc + dy * self.rs, (-dx * self.rs + dy * self.rc) / self.squash)
    }
    fn from_frame(&self, a: f32, b: f32) -> (f32, f32) {
        let b = b * self.squash;
        (self.cx + a * self.rc - b * self.rs, self.cy + a * self.rs + b * self.rc)
    }
}

/// A speckle on a painted petal: one bit of the hash.
#[derive(Clone, Copy)]
pub(crate) struct Spot {
    x: f32,
    y: f32,
    r: f32,
    ang: f32,
    owner: u16,
}

pub(crate) struct Bouquet {
    kind: Kind,
    blooms: Vec<Bloom>,
    leaves: Vec<Petal>,
    buds: Vec<Petal>,
    stems: Vec<(f32, f32, f32, f32)>,
    spots: Vec<Spot>,
    grid: Vec<Vec<u32>>,
}

/// Shapes worked out once per picture.
pub(crate) struct LilyGeo {
    gold_flowers: Vec<GoldFlower>,
    gold_petals: Vec<(usize, Petal)>,
    gold_dots: Vec<Dot>,
    gold_grid: Vec<Vec<u32>>,
    line_petals: Vec<Petal>,
    bouquet: Bouquet,
    satin: Bouquet,
    star: Bouquet,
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

pub(crate) fn geo(bytes: &[u8], bits: &[bool], profile: &[f32]) -> LilyGeo {
    let bitn = bits.len().max(1);
    let b = |i: usize| bits.get(i % bitn).copied().unwrap_or(false);
    let pf = |t: f32| -> f32 {
        if profile.is_empty() {
            return 0.5;
        }
        profile[((t.clamp(0.0, 1.0)) * (profile.len() - 1) as f32) as usize]
    };

    // ---- Gold lily: one to three dotted lilies, then a trail of sparkles.
    let mut r = Rng::new(bytes, 11);
    let count = 1 + (r.next() % 3) as usize;
    let layout: &[(f32, f32, f32)] = match count {
        1 => &[(0.0, 0.0, 0.95)],
        2 => &[(-0.28, -0.24, 0.68), (0.32, 0.3, 0.58)],
        _ => &[(-0.36, -0.3, 0.55), (0.4, -0.18, 0.5), (-0.02, 0.42, 0.52)],
    };
    let turn = r.range(0.0, TAU);
    let (ts, tc) = turn.sin_cos();
    // Colours: one metal for all, or each lily its own.
    let mut cols: Vec<[f32; 3]> = Vec::new();
    let same = count == 1 || r.next() % 3 == 0;
    let first = r.pick(&[0usize, 0, 0, 1, 2, 3, 4, 5, 6, 7]);
    for k in 0..count {
        let i = if same || k == 0 {
            first
        } else {
            loop {
                let i = (r.next() % METALS.len() as u64) as usize;
                if !cols.contains(&METALS[i]) {
                    break i;
                }
            }
        };
        cols.push(METALS[i]);
    }
    let mut gold_flowers = Vec::new();
    let mut gold_petals = Vec::new();
    let mut dots = Vec::new();
    let mut idx = 0usize;
    for (k, &(lx, ly, s)) in layout.iter().enumerate() {
        let (cx, cy) = (lx * tc - ly * ts, lx * ts + ly * tc);
        let s = s * r.range(0.94, 1.04);
        gold_flowers.push(GoldFlower { cx, cy, s, col: cols[k] });
        let ps = petals(&mut r, cx, cy, 0.95 * s, s);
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

    // ---- Line lily.
    let mut r = Rng::new(bytes, 14);
    let line_petals = petals(&mut r, 0.0, 0.0, 0.84, 1.0);

    LilyGeo {
        gold_flowers,
        gold_petals,
        gold_dots: dots,
        gold_grid: grid,
        line_petals,
        bouquet: bouquet(bytes, bitn, Kind::Bouquet),
        satin: bouquet(bytes, bitn, Kind::Satin),
        star: bouquet(bytes, bitn, Kind::Star),
    }
}

/// A painted lily group: blooms (count and placement from the hash), leaves,
/// buds, and one speckle per bit of the hash.
fn bouquet(bytes: &[u8], bitn: usize, kind: Kind) -> Bouquet {
    let mut r = Rng::new(bytes, 20 + kind as u64);
    let count = match kind {
        Kind::Bouquet => 2 + (r.next() % 2) as usize,
        Kind::Satin => 1 + (r.next() % 3) as usize,
        Kind::Star => 1 + (r.next() % 2) as usize,
    };
    let big = match kind {
        Kind::Bouquet => 1.0,
        Kind::Satin => 1.12,
        Kind::Star => 1.08,
    };
    let layout: &[(f32, f32, f32)] = match count {
        1 => &[(0.0, 0.0, 0.8)],
        2 => &[(-0.24, -0.2, 0.62), (0.24, 0.2, 0.64)],
        _ => &[(-0.32, -0.08, 0.54), (0.3, -0.32, 0.5), (0.1, 0.3, 0.58)],
    };
    let flip = if r.next() % 2 == 0 { 1.0 } else { -1.0 };
    let lift = if kind == Kind::Bouquet { -0.1 } else { 0.0 };
    let hues: &[f32] = match kind {
        Kind::Bouquet => &[340.0, 340.0, 350.0, 330.0, 12.0, 0.0, 45.0],
        Kind::Satin => &[345.0, 345.0, 335.0, 355.0, 20.0],
        Kind::Star => &[335.0, 342.0, 325.0, 350.0],
    };
    let base_hue = r.pick(hues);
    let mut blooms = Vec::new();
    for &(lx, ly, s) in layout {
        let size = s * big * r.range(0.92, 1.06);
        let (cx, cy) = (lx * flip + r.range(-0.03, 0.03), ly + lift + r.range(-0.03, 0.03));
        // Which way the flower faces, and how far it is tilted.
        let face = PI / 2.0 + r.range(-1.1, 1.1) + if cy < -0.15 { PI * 0.25 * -flip * lx.signum() } else { 0.0 };
        let rot = face - PI / 2.0;
        let (rs, rc) = rot.sin_cos();
        let squash = r.range(0.62, 0.9);
        let mut ps = Vec::new();
        let spin = r.range(0.0, TAU);
        for k in 0..6 {
            let inner = k % 2 == 1;
            let len = size * if inner { r.range(0.86, 0.94) } else { r.range(0.95, 1.02) };
            ps.push((inner, Petal { ox: 0.0, oy: 0.0, ang: spin + k as f32 * TAU / 6.0 + r.range(-0.1, 0.1), len, wid: len * r.range(0.34, 0.39), bend: r.range(-0.24, 0.24) }));
        }
        ps.sort_by(|a, b| {
            let ka = a.1.ang.sin() + if a.0 { 0.5 } else { 0.0 };
            let kb = b.1.ang.sin() + if b.0 { 0.5 } else { 0.0 };
            ka.total_cmp(&kb)
        });
        let mut bl = Bloom { cx, cy, rs, rc, squash, size, hue: base_hue + r.range(-7.0, 7.0), petals: ps.into_iter().map(|p| p.1).collect(), stamens: Vec::new(), pistil: (0.0, 0.0) };
        // Stamens reach out towards the viewer: fanned around the facing side.
        let (fx, fy) = (-rs, rc);
        let fa = fy.atan2(fx);
        for k in 0..6 {
            let a = fa + (k as f32 - 2.5) * 0.24 + r.range(-0.08, 0.08);
            let l = size * r.range(0.58, 0.72);
            bl.stamens.push((cx + l * a.cos(), cy + l * a.sin(), r.range(-0.06, 0.06) * size));
        }
        let pa = fa + r.range(-0.15, 0.15);
        let pl = size * 0.74;
        bl.pistil = (cx + pl * pa.cos(), cy + pl * pa.sin());
        blooms.push(bl);
    }
    // Lower flowers sit in front.
    blooms.sort_by(|a, b| a.cy.total_cmp(&b.cy));

    // Leaves and stems spring from below the group.
    let mut leaves = Vec::new();
    let mut stems = Vec::new();
    let root = (r.range(-0.08, 0.08), 1.08);
    if kind != Kind::Satin {
        let n = 4 + (r.next() % 3) as usize;
        for k in 0..n {
            let side = if k % 2 == 0 { -1.0 } else { 1.0 };
            let lean = r.range(0.25, 1.15) * side;
            let ang = -PI / 2.0 + lean;
            let len = r.range(0.55, 0.85);
            let (ox, oy) = (r.range(-0.2, 0.2), r.range(0.62, 0.95));
            leaves.push(Petal { ox, oy, ang, len, wid: len * r.range(0.16, 0.2), bend: r.range(-0.25, 0.25) * side });
        }
    }
    for bl in &blooms {
        stems.push((bl.cx, bl.cy, root.0, root.1));
    }
    // A closed bud or two on longer stems.
    let mut buds = Vec::new();
    let nb = match kind {
        Kind::Bouquet => 1 + (r.next() % 2) as usize,
        Kind::Satin => (r.next() % 2) as usize,
        Kind::Star => (r.next() % 2) as usize,
    };
    for k in 0..nb {
        let side = if k % 2 == 0 { flip } else { -flip };
        let (ox, oy) = (side * r.range(0.42, 0.55), r.range(-0.42, -0.1));
        let ang = -PI / 2.0 + side * r.range(0.35, 0.8);
        let len = r.range(0.32, 0.4);
        buds.push(Petal { ox, oy, ang, len, wid: len * 0.2, bend: r.range(-0.05, 0.05) });
        stems.push((ox, oy, root.0, root.1));
    }

    let mut bq = Bouquet { kind, blooms, leaves, buds, stems, spots: Vec::new(), grid: vec![Vec::new(); GRID * GRID] };

    // Speckles: one per bit, on the throat of a petal where it can be seen.
    let total: f32 = bq.blooms.iter().map(|b| b.size * b.size).sum();
    let mut min_gap = 0.02;
    let mut tries = 0;
    while bq.spots.len() < bitn && tries < 400_000 {
        tries += 1;
        if tries % 40_000 == 0 {
            min_gap *= 0.82;
        }
        let mut w = r.f() * total;
        let mut bi = 0;
        for (i, b) in bq.blooms.iter().enumerate() {
            w -= b.size * b.size;
            if w <= 0.0 {
                bi = i;
                break;
            }
        }
        let bl = &bq.blooms[bi];
        let k = (r.next() % bl.petals.len() as u64) as usize;
        let pt = bl.petals[k];
        let u = 0.12 + 0.52 * r.f().powf(1.2);
        let across = r.range(-0.72, 0.72);
        let (fx, fy) = pt.point(u, across);
        let (x, y) = bl.from_frame(fx, fy);
        if x.abs() > 0.97 || y.abs() > 0.97 {
            continue;
        }
        let rad = 0.0085 * bl.size.sqrt() * (1.0 - 0.35 * u);
        let owner = (bi * 8 + k) as u16;
        // Seen: the petal is on top at the centre and around the edge.
        let seen = [(0.0, 0.0), (rad, 0.0), (-rad, 0.0), (0.0, rad), (0.0, -rad)]
            .iter()
            .all(|&(ox, oy)| top_petal(&bq, x + ox, y + oy) == Some(owner));
        if !seen {
            continue;
        }
        let gap = min_gap * bl.size.sqrt() / 0.7;
        let crowded = cell(x, y).map(|c| bq.grid[c].iter().any(|&j| {
            let s = bq.spots[j as usize];
            ((s.x - x).powi(2) + (s.y - y).powi(2)).sqrt() < gap
        }));
        if crowded != Some(false) {
            continue;
        }
        // Along the petal, in picture space.
        let (ax, ay) = bl.from_frame(fx + pt.ang.cos() * 0.01, fy + pt.ang.sin() * 0.01);
        let i = bq.spots.len();
        bq.spots.push(Spot { x, y, r: rad, ang: (ay - y).atan2(ax - x), owner });
        grid_add(&mut bq.grid, i, x, y, gap.max(rad * 1.6) + 0.002);
    }
    bq
}

/// Which petal (bloom * 8 + petal) is on top at a point, if any.
fn top_petal(bq: &Bouquet, x: f32, y: f32) -> Option<u16> {
    let mut top = None;
    for (bi, bl) in bq.blooms.iter().enumerate() {
        let (fx, fy) = bl.to_frame(x, y);
        if fx * fx + fy * fy > bl.size * bl.size * 1.1 {
            continue;
        }
        for (k, pt) in bl.petals.iter().enumerate() {
            if pt.sd(fx, fy) < -0.004 {
                top = Some((bi * 8 + k) as u16);
            }
        }
        // The flower's heart covers the petal bases.
        if fx * fx + fy * fy < (0.09 * bl.size).powi(2) {
            top = None;
        }
    }
    top
}

// ================================================================ backgrounds

pub(crate) fn background(style: Style, p: &Params, x: f32, y: f32) -> Option<[f32; 3]> {
    let r = (x * x + y * y).sqrt();
    Some(match style {
        Style::LilyGold => {
            let g = p.lily();
            let tint = g.gold_flowers.first().map(|f| f.col).unwrap_or([0.95, 0.76, 0.36]);
            let warm = mix([0.1, 0.08, 0.05], scale(tint, 0.13), 0.55);
            mix(warm, [0.022, 0.018, 0.016], (r / 1.35).min(1.0))
        }
        Style::LilyLine => mix([0.985, 0.975, 0.955], [0.93, 0.92, 0.9], (r / 1.4).min(1.0)),
        Style::LilyBouquet => mix([0.985, 0.978, 0.972], [0.9, 0.89, 0.88], (r / 1.45).min(1.0)),
        Style::LilySatin => mix([0.07, 0.05, 0.06], [0.008, 0.008, 0.01], (r / 1.2).min(1.0)),
        Style::LilyStar => mix([0.05, 0.11, 0.08], [0.01, 0.025, 0.02], (r / 1.3).min(1.0)),
        _ => return None,
    })
}

// ================================================================ gold lily

pub(crate) fn gold_lily(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let g = p.lily();
    let mut col = [0.0; 3];
    let mut a = 0.0;
    let tint = |f: usize| mix(g.gold_flowers[f].col, p.palette[0], 0.1);
    // A faint glow behind each lily's petals.
    for (fi, fl) in g.gold_flowers.iter().enumerate() {
        let (dx, dy) = (x - fl.cx, y - fl.cy);
        if dx * dx + dy * dy > (fl.s + 0.1).powi(2) {
            continue;
        }
        let mut inside = f32::MAX;
        for (f, pt) in &g.gold_petals {
            if *f == fi {
                inside = inside.min(pt.sd(x, y));
            }
        }
        if inside < 0.06 {
            over(&mut col, &mut a, (scale(tint(fi), 0.5), (1.0 - smooth(-0.04, 0.06, inside)) * 0.12));
        }
        // Stamens from the centre.
        let gc = tint(fi);
        for (k, (_, pt)) in g.gold_petals.iter().filter(|(f, _)| *f == fi).enumerate() {
            let ang = pt.ang + PI / 6.0;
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
    // Ring of dashes: one per bit, long for a 1.
    let n = p.bits.len().max(1);
    if r > 0.86 && r < 0.97 {
        let ti = (y.atan2(x) / TAU + 0.25).rem_euclid(1.0) * n as f32;
        let i = ti as usize;
        let one = bit(p, i);
        let outer = if one { 0.955 } else { 0.91 };
        if (ti.fract() - 0.5).abs() < 0.28 && r < outer {
            let c = hsv(200.0 + 160.0 * i as f32 / n as f32 + p.extra[0] * 60.0, 0.55, 0.55);
            over(&mut col, &mut a, (c, 0.95));
        }
        return (col, a);
    }
    // Nested outlines inside each petal, coloured along the flower.
    for (k, pt) in g.line_petals.iter().enumerate() {
        let (u, v) = pt.local(x, y);
        let d = pt.sd(x, y);
        if d > 0.01 || u <= 0.0 {
            continue;
        }
        let hue = 200.0 + 25.0 * k as f32 + p.extra[1] * 120.0;
        let c = hsv(hue, 0.6, 0.55);
        // Outline plus contours every 0.022 inside, fading inwards.
        let depth = -d;
        let ring = (depth / 0.022).fract();
        let k2 = (depth / 0.022).floor();
        let line = stroke(ring - 0.5, 0.06) * (1.0 - smooth(0.0, 0.09, depth)) * 0.8;
        let edge = stroke(d, 0.0022);
        let fade = 0.35 + 0.65 * (1.0 - k2 / 5.0).max(0.0);
        over(&mut col, &mut a, (c, (edge + line * fade).min(1.0)));
        // The midrib.
        if u > 0.05 && u < 0.92 {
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
    (col, a)
}

// ================================================================ painted lilies

pub(crate) fn bouquet_lily(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    paint(p, &p.lily().bouquet, x, y)
}

pub(crate) fn satin_lily(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    paint(p, &p.lily().satin, x, y)
}

pub(crate) fn star_lily(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    paint(p, &p.lily().star, x, y)
}

/// Colours of a painted lily: (pale, deep, throat, speckle, anther).
fn tones(kind: Kind, hue: f32) -> ([f32; 3], [f32; 3], [f32; 3], [f32; 3], [f32; 3]) {
    let white = (hue - 0.0).abs() < 1.0;
    match kind {
        Kind::Bouquet => {
            let (ps, ds) = if white { (0.03, 0.22) } else if (hue - 45.0).abs() < 10.0 { (0.25, 0.7) } else { (0.14, 0.52) };
            (hsv(hue, ps, 1.0), hsv(hue, ds, 0.95), [0.78, 0.86, 0.5], hsv(hue - 15.0, 0.85, 0.5), [0.78, 0.36, 0.14])
        }
        Kind::Satin => (hsv(hue, 0.04, 1.0), hsv(hue, 0.42, 0.97), [0.97, 0.86, 0.86], hsv(hue - 10.0, 0.8, 0.55), [0.6, 0.1, 0.12]),
        Kind::Star => (hsv(hue, 0.05, 1.0), hsv(hue, 0.86, 0.8), [0.82, 0.9, 0.55], hsv(hue - 10.0, 0.9, 0.38), [0.62, 0.26, 0.1]),
    }
}

fn paint(p: &Params, bq: &Bouquet, x: f32, y: f32) -> ([f32; 3], f32) {
    let mut col = [0.0; 3];
    let mut a = 0.0;
    let kind = bq.kind;
    // Leaves at the back.
    for lf in &bq.leaves {
        let d = lf.sd(x, y);
        if d < 0.02 && d > 0.0 && a > 0.3 {
            over(&mut col, &mut a, ([0.0; 3], 0.14 * (1.0 - d / 0.02)));
        }
        if d > E {
            continue;
        }
        let (u, v) = lf.local(x, y);
        let across = v / lf.half(u).max(1e-3);
        let (lo, hi) = if kind == Kind::Star { ([0.08, 0.26, 0.12], [0.2, 0.46, 0.22]) } else { ([0.16, 0.4, 0.2], [0.36, 0.62, 0.32]) };
        // Light on one half of the fold, shade on the other.
        let mut c = mix(lo, hi, 0.5 + 0.5 * across.clamp(-1.0, 1.0) * 0.8 + 0.2 * (1.0 - u));
        c = mix(c, scale(hi, 1.15), stroke(v, 0.003 * (1.0 - u) + 0.001) * 0.7);
        c = mix(c, scale(c, 0.75), stroke(d + 0.002, 0.002));
        over(&mut col, &mut a, (c, fill(d)));
    }
    // Stems.
    for &(x0, y0, x1, y1) in &bq.stems {
        let d = seg_dist(x, y, x0, y0, x1, y1);
        if d < 0.012 {
            let c = mix([0.3, 0.55, 0.28], [0.18, 0.38, 0.18], d / 0.012);
            over(&mut col, &mut a, (c, fill(d - 0.009)));
        }
    }
    // Buds: closed, green at the base, blushing at the tip.
    for bd in &bq.buds {
        let d = bd.sd(x, y);
        if d > E {
            continue;
        }
        let (u, v) = bd.local(x, y);
        let across = v / bd.half(u).max(1e-3);
        let hue = bq.blooms.first().map(|b| b.hue).unwrap_or(340.0);
        let (pale, deep, ..) = tones(kind, hue);
        let mut c = mix([0.55, 0.72, 0.4], mix(deep, pale, 0.4), smooth(0.15, 0.7, u));
        c = scale(c, 0.85 + 0.2 * (1.0 - across.abs()) - 0.1 * across);
        // Seams where the petals meet.
        c = mix(c, scale(c, 0.8), (stroke(across - 0.35, 0.05) + stroke(across + 0.4, 0.05)).min(1.0) * smooth(0.2, 0.5, u) * 0.6);
        c = mix(c, scale(c, 0.75), stroke(d + 0.002, 0.002));
        over(&mut col, &mut a, (c, fill(d)));
    }
    // The blooms, back to front.
    for (bi, bl) in bq.blooms.iter().enumerate() {
        let (fx, fy) = bl.to_frame(x, y);
        let reach = bl.size * 1.1;
        let (pale, deep, throat, speck, anther) = tones(kind, bl.hue);
        if fx * fx + fy * fy < reach * reach {
            for (k, pt) in bl.petals.iter().enumerate() {
                let (u, _) = pt.local(fx, fy);
                let d = pt.sd(fx, fy) + 0.005 * bl.size * (u * 23.0 + k as f32 * 2.1).sin() * smooth(0.25, 0.6, u);
                // A soft shadow on whatever lies beneath.
                if d > 0.0 && d < 0.03 && a > 0.3 {
                    over(&mut col, &mut a, ([0.05, 0.0, 0.02], 0.2 * (1.0 - d / 0.03).powi(2)));
                }
                if d > E {
                    continue;
                }
                let c = petal_colour(p, bq, bl, bi, k, pt, x, y, fx, fy, d, (pale, deep, throat, speck));
                over(&mut col, &mut a, (c, fill(d)));
            }
            // The heart of the flower.
            let hr = (fx * fx + fy * fy).sqrt();
            let heart = 0.09 * bl.size;
            if hr < heart + E {
                let c = mix(throat, scale(throat, 0.75), hr / heart);
                over(&mut col, &mut a, (c, fill(hr - heart)));
            }
        }
        // Stamens: pale filaments with anthers across their tips, and the pistil.
        let fil = if kind == Kind::Satin { [0.96, 0.9, 0.88] } else { [0.72, 0.84, 0.56] };
        let w = 0.0055 * bl.size.sqrt() / 0.75;
        for &(ex, ey, bend) in &bl.stamens {
            let (mx, my) = ((bl.cx + ex) * 0.5 - (ey - bl.cy) * bend, (bl.cy + ey) * 0.5 + (ex - bl.cx) * bend);
            let d = seg_dist(x, y, bl.cx, bl.cy, mx, my).min(seg_dist(x, y, mx, my, ex, ey));
            if d < w + 0.01 {
                over(&mut col, &mut a, (mix(fil, scale(fil, 0.7), (d / w).min(1.0)), stroke(d, w)));
            }
        }
        let (px, py) = bl.pistil;
        let d = seg_dist(x, y, bl.cx, bl.cy, px, py);
        if d < w * 1.3 + 0.01 {
            over(&mut col, &mut a, (scale(fil, 0.92), stroke(d, w * 1.25)));
        }
        let sr = 0.026 * bl.size;
        let ds = ((x - px).powi(2) + (y - py).powi(2)).sqrt();
        if ds < sr + 0.01 {
            let knob = if kind == Kind::Satin { [0.86, 0.68, 0.74] } else { [0.5, 0.7, 0.32] };
            over(&mut col, &mut a, (mix(scale(knob, 1.15), scale(knob, 0.7), ds / sr), fill(ds - sr)));
        }
        for &(ex, ey, _) in &bl.stamens {
            // Anthers lie across the filament.
            let da = (ey - bl.cy).atan2(ex - bl.cx) + PI / 2.0 + 0.4;
            let (s, c) = da.sin_cos();
            let (lx, ly) = (x - ex, y - ey);
            let (pa, pb) = (lx * c + ly * s, -lx * s + ly * c);
            let (ra, rb) = (0.06 * bl.size, 0.016 * bl.size);
            let e = ((pa / ra).powi(2) + (pb / rb).powi(2)).sqrt();
            if e < 1.6 {
                let shade = mix(scale(anther, 1.2), scale(anther, 0.6), (pb / rb * 0.5 + 0.5).clamp(0.0, 1.0));
                over(&mut col, &mut a, (shade, fill((e - 1.0) * rb)));
            }
        }
    }
    (col, a)
}

#[allow(clippy::too_many_arguments)]
fn petal_colour(
    p: &Params,
    bq: &Bouquet,
    bl: &Bloom,
    bi: usize,
    k: usize,
    pt: &Petal,
    x: f32,
    y: f32,
    fx: f32,
    fy: f32,
    d: f32,
    (pale, deep, throat, speck): ([f32; 3], [f32; 3], [f32; 3], [f32; 3]),
) -> [f32; 3] {
    let kind = bq.kind;
    let (u, v) = pt.local(fx, fy);
    let hw = pt.half(u).max(1e-3);
    let across = (v / hw).clamp(-1.0, 1.0);
    // Colour gathers in the middle of the petal near the throat and fades
    // to pale edges and tip.
    let centre = (1.0 - across.abs()).powf(0.7) * (1.0 - smooth(0.2, 0.95, u));
    let strength = match kind {
        Kind::Bouquet => 0.55 + 0.35 * (1.0 - u),
        Kind::Satin => 0.45 * (1.0 - smooth(0.1, 0.7, u)),
        Kind::Star => 0.9,
    };
    let mut c = mix(pale, deep, centre * strength + if kind == Kind::Bouquet { 0.25 } else { 0.0 });
    if kind == Kind::Star {
        // Star lilies: a deep band down the middle with white margins.
        c = mix(c, pale, smooth(0.45, 0.9, across.abs()));
    }
    // A touch of green in the throat.
    c = mix(c, throat, (1.0 - smooth(0.0, 0.2, u)) * (1.0 - across.abs()) * 0.7);
    // Satin light: one half of the petal catches the light.
    let lit = (pt.ang + 0.6).sin();
    c = scale(c, 0.9 + 0.1 * (1.0 - across * across) + 0.07 * across * lit);
    c = mix(c, [1.0, 1.0, 1.0], smooth(0.2, 0.9, 1.0 - (across - 0.35 * lit.signum()).abs()) * 0.18 * smooth(0.2, 0.6, u));
    // The midrib: a groove with a bright edge beside it.
    let w = 0.004 * bl.size / 0.5;
    let wu = w * (1.0 - u * 0.6);
    c = mix(c, mix(pale, [1.0; 3], 0.5), stroke(v, wu) * 0.65 * (1.0 - smooth(0.6, 0.95, u)));
    c = mix(c, scale(c, 0.8), (stroke(v - wu * 2.4, wu * 0.7) + stroke(v + wu * 2.4, wu * 0.7)).min(1.0) * 0.55);
    // Fine veins.
    for t in [-0.62f32, -0.3, 0.3, 0.62] {
        c = mix(c, scale(c, 0.93), stroke(across - t, 0.025) * smooth(0.15, 0.4, u) * 0.5);
    }
    // The tip curls back, showing its paler underside.
    let curl = 0.84 + 0.04 * ((k as f32) * 1.7).sin();
    let fold = curl + 0.05 * across * across;
    if u > fold - 0.06 {
        let t = smooth(fold - 0.06, fold + 0.04, u);
        c = mix(c, mix(pale, [1.0; 3], 0.35), t * 0.55);
    }
    // Speckles: one per bit, a dark raised spot for a 1, a faint freckle for a 0.
    let owner = (bi * 8 + k) as u16;
    if let Some(ci) = cell(x, y) {
        for &si in &bq.grid[ci] {
            let s = bq.spots[si as usize];
            if s.owner != owner {
                continue;
            }
            let (s0, c0) = s.ang.sin_cos();
            let (lx, ly) = (x - s.x, y - s.y);
            let (pa, pb) = (lx * c0 + ly * s0, -lx * s0 + ly * c0);
            let one = bit(p, si as usize);
            let (ra, rb) = if one { (s.r * 1.25, s.r * 0.75) } else { (s.r * 0.45, s.r * 0.4) };
            let e = ((pa / ra).powi(2) + (pb / rb).powi(2)).sqrt();
            if e < 1.5 {
                c = mix(c, speck, fill((e - 1.0) * rb) * if one { 0.95 } else { 0.4 });
            }
        }
    }
    // A thin darker rim keeps overlapping petals apart.
    mix(c, scale(c, 0.78), stroke(d + 0.0025, 0.0025))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every painted design places one speckle per bit of the hash.
    #[test]
    fn speckles_spell_every_bit() {
        for seed in 0..24u8 {
            let bytes: Vec<u8> = (0..32u8).map(|i| i.wrapping_mul(37).wrapping_add(seed.wrapping_mul(91))).collect();
            for n in [256usize, 512] {
                let bits: Vec<bool> = (0..n).map(|i| bytes[i / 8 % 32] >> (i % 8) & 1 == 1).collect();
                let g = geo(&bytes, &bits, &[]);
                for bq in [&g.bouquet, &g.satin, &g.star] {
                    assert_eq!(bq.spots.len(), n, "seed {seed}");
                }
                assert!(g.gold_dots.len() >= n);
            }
        }
    }
}
