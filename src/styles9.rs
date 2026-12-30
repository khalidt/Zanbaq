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

//! Poly lily: a lily on its stem, with an open bloom, two buds, stamens and
//! leaves, drawn as glassy surfaces with a thick rim and a low-poly mesh of
//! lines between glowing points. The outline is fixed; the mesh, the colours
//! and the sparkles come from the hash, and every mesh point is one bit of
//! the hash (a bright, glowing point for a 1, a small one for a 0).
//!
//! Coordinates: x, y in -1..1 across the picture, y pointing down.

use crate::render::{mix, scale, smooth, Params};
use crate::styles::{over, seg_dist};
use std::f32::consts::PI;

const E: f32 = 0.004;

fn fill(d: f32) -> f32 {
    1.0 - smooth(-E, E, d)
}

fn line(d: f32, half: f32) -> f32 {
    1.0 - smooth(half - E * 0.6, half + E * 0.6, d)
}

struct Rng(u64);

impl Rng {
    fn new(bytes: &[u8], salt: u64) -> Rng {
        let mut h = 0x51_7CC1_B727_220Au64 ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        for &b in bytes {
            h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01B3);
            h ^= h >> 29;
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

/// From the drawing's pixel grid (about 1930 px tall) to -1..1.
fn n(px: f32, py: f32) -> (f32, f32) {
    const S: f32 = 0.000_983;
    ((px - 965.0) * S, (py - 1005.0) * S)
}

/// A smooth closed outline through the given points (Catmull-Rom).
fn smooth_loop(pts: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let k = pts.len();
    let mut out = Vec::with_capacity(k * 6);
    for i in 0..k {
        let p0 = pts[(i + k - 1) % k];
        let p1 = pts[i];
        let p2 = pts[(i + 1) % k];
        let p3 = pts[(i + 2) % k];
        for s in 0..6 {
            let t = s as f32 / 6.0;
            let (t2, t3) = (t * t, t * t * t);
            let c = |a: f32, b: f32, c: f32, d: f32| 0.5 * (2.0 * b + (-a + c) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (-a + 3.0 * b - 3.0 * c + d) * t3);
            out.push((c(p0.0, p1.0, p2.0, p3.0), c(p0.1, p1.1, p2.1, p3.1)));
        }
    }
    out
}

/// A pointed leaf from its base to its tip, `w` wide, bent sideways.
fn leaf(base: (f32, f32), tip: (f32, f32), w: f32, bend: f32) -> Vec<(f32, f32)> {
    let (b, t) = (n(base.0, base.1), n(tip.0, tip.1));
    let (dx, dy) = (t.0 - b.0, t.1 - b.1);
    let len = (dx * dx + dy * dy).sqrt();
    let (ux, uy) = (dx / len, dy / len);
    let (nx, ny) = (-uy, ux);
    let half = w * 0.000_983 * 0.5;
    let mut pts = Vec::new();
    for side in [1.0f32, -1.0] {
        for i in 0..=16 {
            let u = if side > 0.0 { i as f32 / 16.0 } else { 1.0 - i as f32 / 16.0 };
            let wid = half * (PI * u).sin().max(0.0).powf(0.75) * (1.0 - 0.25 * u);
            let off = bend * len * (PI * u).sin() * 0.5 + side * wid;
            pts.push((b.0 + ux * len * u + nx * off, b.1 + uy * len * u + ny * off));
        }
    }
    pts
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Stem,
    Leaf,
    Bud,
    Petal,
    Stamen,
}

pub(crate) struct Shape {
    pts: Vec<(f32, f32)>,
    lo: (f32, f32),
    hi: (f32, f32),
    part: Part,
}

impl Shape {
    fn new(pts: Vec<(f32, f32)>, part: Part) -> Shape {
        let mut lo = (f32::MAX, f32::MAX);
        let mut hi = (f32::MIN, f32::MIN);
        for &(x, y) in &pts {
            lo = (lo.0.min(x), lo.1.min(y));
            hi = (hi.0.max(x), hi.1.max(y));
        }
        Shape { pts, lo, hi, part }
    }

    fn near(&self, x: f32, y: f32, m: f32) -> bool {
        x >= self.lo.0 - m && x <= self.hi.0 + m && y >= self.lo.1 - m && y <= self.hi.1 + m
    }

    /// (inside, distance to the outline).
    fn test(&self, x: f32, y: f32) -> (bool, f32) {
        let mut inside = false;
        let mut d2 = f32::MAX;
        let k = self.pts.len();
        let mut j = k - 1;
        for i in 0..k {
            let (xi, yi) = self.pts[i];
            let (xj, yj) = self.pts[j];
            if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
                inside = !inside;
            }
            let (ex, ey) = (xj - xi, yj - yi);
            let l2 = ex * ex + ey * ey;
            let t = if l2 > 0.0 { (((x - xi) * ex + (y - yi) * ey) / l2).clamp(0.0, 1.0) } else { 0.0 };
            let (px, py) = (x - xi - t * ex, y - yi - t * ey);
            d2 = d2.min(px * px + py * py);
            j = i;
        }
        (inside, d2.sqrt())
    }
}

/// The lily's parts, back to front.
fn outline() -> Vec<Shape> {
    let sm = |v: &[(f32, f32)], part| Shape::new(smooth_loop(&v.iter().map(|&(x, y)| n(x, y)).collect::<Vec<_>>()), part);
    let mut v = Vec::new();
    // Stem, then leaves in front of it.
    v.push(Shape::new([(925.0, 1150.0), (985.0, 1150.0), (982.0, 1880.0), (918.0, 1880.0)].iter().map(|&(x, y)| n(x, y)).collect(), Part::Stem));
    v.push(Shape::new(leaf((940.0, 1265.0), (500.0, 1180.0), 120.0, -0.12), Part::Leaf));
    v.push(Shape::new(leaf((905.0, 1525.0), (395.0, 1225.0), 135.0, -0.1), Part::Leaf));
    v.push(Shape::new(leaf((962.0, 1475.0), (1350.0, 1170.0), 140.0, 0.12), Part::Leaf));
    v.push(Shape::new(leaf((925.0, 1715.0), (640.0, 1548.0), 95.0, -0.1), Part::Leaf));
    v.push(Shape::new(leaf((975.0, 1795.0), (1232.0, 1525.0), 95.0, 0.12), Part::Leaf));
    // Buds behind the bloom.
    v.push(sm(&[(905.0, 610.0), (850.0, 430.0), (858.0, 270.0), (890.0, 215.0), (918.0, 232.0), (918.0, 420.0)], Part::Bud));
    v.push(sm(&[(968.0, 610.0), (918.0, 450.0), (905.0, 300.0), (935.0, 180.0), (985.0, 122.0), (1032.0, 135.0), (1082.0, 232.0), (1112.0, 382.0), (1102.0, 522.0), (1062.0, 642.0)], Part::Bud));
    v.push(sm(&[(562.0, 880.0), (420.0, 640.0), (385.0, 470.0), (400.0, 420.0), (432.0, 415.0), (472.0, 470.0), (560.0, 640.0), (612.0, 800.0)], Part::Bud));
    v.push(sm(&[(602.0, 862.0), (470.0, 640.0), (410.0, 470.0), (410.0, 330.0), (440.0, 275.0), (482.0, 258.0), (532.0, 300.0), (592.0, 420.0), (642.0, 600.0), (662.0, 780.0)], Part::Bud));
    // The two tall petals at the back of the bloom.
    v.push(sm(&[(822.0, 1000.0), (700.0, 860.0), (610.0, 700.0), (590.0, 520.0), (610.0, 400.0), (660.0, 340.0), (740.0, 322.0), (830.0, 350.0), (920.0, 440.0), (985.0, 560.0), (1010.0, 700.0), (990.0, 860.0), (930.0, 960.0)], Part::Petal));
    v.push(sm(&[(1062.0, 962.0), (1040.0, 800.0), (1060.0, 620.0), (1120.0, 470.0), (1190.0, 380.0), (1262.0, 328.0), (1322.0, 340.0), (1347.0, 420.0), (1340.0, 562.0), (1290.0, 722.0), (1200.0, 862.0), (1122.0, 942.0)], Part::Petal));
    // Stamens: filaments and their anthers.
    for &((bx, by), (tx, ty)) in &[((955.0, 1060.0), (932.0, 650.0)), ((972.0, 1060.0), (965.0, 705.0)), ((995.0, 1060.0), (1058.0, 590.0)), ((1008.0, 1060.0), (1125.0, 650.0))] {
        let (b, t) = (n(bx, by), n(tx, ty));
        let (dx, dy) = (t.0 - b.0, t.1 - b.1);
        let l = (dx * dx + dy * dy).sqrt();
        let (nx, ny) = (-dy / l * 0.0095, dx / l * 0.0095);
        v.push(Shape::new(vec![(b.0 + nx, b.1 + ny), (t.0 + nx * 0.8, t.1 + ny * 0.8), (t.0 - nx * 0.8, t.1 - ny * 0.8), (b.0 - nx, b.1 - ny)], Part::Stamen));
        // The anther: a capsule along the filament's tip.
        let (ux, uy) = (dx / l, dy / l);
        let (cx, cy) = (t.0 + ux * 0.03, t.1 + uy * 0.03);
        let pts: Vec<(f32, f32)> = (0..24)
            .map(|i| {
                let a = i as f32 / 24.0 * 2.0 * PI;
                let (p, q) = (a.cos() * 0.055, a.sin() * 0.021);
                (cx + ux * p - uy * q, cy + uy * p + ux * q)
            })
            .collect();
        v.push(Shape::new(pts, Part::Stamen));
    }
    // The two wide side petals, then the front of the cup.
    v.push(sm(&[(782.0, 1010.0), (640.0, 962.0), (520.0, 902.0), (400.0, 842.0), (300.0, 800.0), (212.0, 762.0), (208.0, 742.0), (240.0, 718.0), (330.0, 668.0), (420.0, 648.0), (520.0, 648.0), (612.0, 680.0), (702.0, 740.0), (782.0, 822.0), (822.0, 922.0)], Part::Petal));
    v.push(sm(&[(1082.0, 1120.0), (1150.0, 1000.0), (1250.0, 862.0), (1360.0, 760.0), (1460.0, 700.0), (1560.0, 660.0), (1662.0, 650.0), (1722.0, 690.0), (1728.0, 782.0), (1700.0, 772.0), (1620.0, 800.0), (1540.0, 852.0), (1472.0, 922.0), (1452.0, 1000.0), (1482.0, 1015.0), (1462.0, 1062.0), (1350.0, 1072.0), (1222.0, 1102.0)], Part::Petal));
    v.push(sm(&[(630.0, 935.0), (700.0, 940.0), (800.0, 992.0), (900.0, 1060.0), (1000.0, 1100.0), (1100.0, 1100.0), (1250.0, 1062.0), (1400.0, 1032.0), (1482.0, 1025.0), (1462.0, 1066.0), (1300.0, 1112.0), (1150.0, 1162.0), (1020.0, 1202.0), (960.0, 1192.0), (900.0, 1132.0), (780.0, 1072.0), (680.0, 1002.0)], Part::Petal));
    v
}

#[derive(Clone, Copy)]
struct Vert {
    x: f32,
    y: f32,
    flare: bool,
}

pub(crate) struct PolyGeo {
    shapes: Vec<Shape>,
    verts: Vec<Vert>,
    segs: Vec<(f32, f32, f32, f32)>,
    dust: Vec<(f32, f32, f32)>,
    vgrid: Vec<Vec<u32>>,
    sgrid: Vec<Vec<u32>>,
    dgrid: Vec<Vec<u32>>,
    pub(crate) scheme: usize,
}

const GRID: usize = 64;

fn cell(x: f32, y: f32) -> Option<usize> {
    let gx = ((x + 1.0) * 0.5 * GRID as f32).floor();
    let gy = ((y + 1.0) * 0.5 * GRID as f32).floor();
    if gx < 0.0 || gy < 0.0 || gx >= GRID as f32 || gy >= GRID as f32 {
        return None;
    }
    Some(gy as usize * GRID + gx as usize)
}

/// Add item `i` to every cell its box (grown by `m`) touches.
fn add_box(grid: &mut [Vec<u32>], i: usize, x0: f32, y0: f32, x1: f32, y1: f32, m: f32) {
    let c = |v: f32| (((v + 1.0) * 0.5 * GRID as f32).floor().clamp(0.0, GRID as f32 - 1.0)) as usize;
    for gy in c(y0.min(y1) - m)..=c(y0.max(y1) + m) {
        for gx in c(x0.min(x1) - m)..=c(x0.max(x1) + m) {
            grid[gy * GRID + gx].push(i as u32);
        }
    }
}

pub(crate) fn geo(bytes: &[u8], bits: usize) -> PolyGeo {
    let mut r = Rng::new(bytes, 31);
    let shapes = outline();
    let scheme = (r.next() % SCHEMES.len() as u64) as usize;
    // Mesh points: along each outline, then scattered inside, until there is
    // at least one point per bit.
    let mut verts: Vec<Vert> = Vec::new();
    let mut owner: Vec<usize> = Vec::new();
    let mut grid: Vec<Vec<u32>> = vec![Vec::new(); GRID * GRID];
    let place = |x: f32, y: f32, gap: f32, k: usize, verts: &mut Vec<Vert>, owner: &mut Vec<usize>, grid: &mut Vec<Vec<u32>>| -> bool {
        let Some(c) = cell(x, y) else { return false };
        let gx = (c % GRID) as i64;
        let gy = (c / GRID) as i64;
        for oy in -2..=2i64 {
            for ox in -2..=2i64 {
                let (cx, cy) = (gx + ox, gy + oy);
                if cx < 0 || cy < 0 || cx >= GRID as i64 || cy >= GRID as i64 {
                    continue;
                }
                for &j in &grid[(cy * GRID as i64 + cx) as usize] {
                    let v = verts[j as usize];
                    if (v.x - x).powi(2) + (v.y - y).powi(2) < gap * gap {
                        return false;
                    }
                }
            }
        }
        grid[c].push(verts.len() as u32);
        verts.push(Vert { x, y, flare: false });
        owner.push(k);
        true
    };
    for (k, sh) in shapes.iter().enumerate() {
        let step = if sh.part == Part::Stamen { 0.05 } else { 0.06 };
        let mut acc = r.range(0.0, step);
        let m = sh.pts.len();
        for i in 0..m {
            let (a, b) = (sh.pts[i], sh.pts[(i + 1) % m]);
            let l = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
            let mut t = acc;
            while t < l {
                let f = t / l;
                place(a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f, 0.028, k, &mut verts, &mut owner, &mut grid);
                t += step * r.range(0.8, 1.25);
            }
            acc = t - l;
        }
    }
    let area = |s: &Shape| (s.hi.0 - s.lo.0) * (s.hi.1 - s.lo.1);
    let total: f32 = shapes.iter().map(area).sum();
    let mut gap = 0.062;
    let mut tries = 0;
    while (verts.len() < bits + bits / 8 + 40 || tries < 3000) && tries < 200_000 {
        tries += 1;
        if tries % 20_000 == 0 {
            gap *= 0.85;
        }
        let mut w = r.f() * total;
        let mut k = 0;
        for (i, s) in shapes.iter().enumerate() {
            w -= area(s);
            if w <= 0.0 {
                k = i;
                break;
            }
        }
        let s = &shapes[k];
        let (x, y) = (r.range(s.lo.0, s.hi.0), r.range(s.lo.1, s.hi.1));
        let (inside, d) = s.test(x, y);
        if !inside || d < 0.02 {
            continue;
        }
        place(x, y, gap, k, &mut verts, &mut owner, &mut grid);
    }
    // Some bright points get a star-shaped flare.
    for v in verts.iter_mut() {
        v.flare = r.next() % 9 == 0;
    }
    // Lines: each point to its nearest neighbours on the same part, plus the
    // odd long line across it.
    let mut segs = Vec::new();
    for i in 0..verts.len() {
        let v = verts[i];
        let mut near: Vec<(f32, usize)> = (0..verts.len())
            .filter(|&j| j != i && owner[j] == owner[i])
            .map(|j| ((verts[j].x - v.x).powi(2) + (verts[j].y - v.y).powi(2), j))
            .filter(|&(d2, _)| d2 < 0.3 * 0.3)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut links: Vec<usize> = near.iter().take(4).map(|p| p.1).collect();
        if near.len() > 6 && r.next() % 2 == 0 {
            links.push(near[4 + (r.next() % (near.len() as u64 - 4)) as usize].1);
        }
        let sh = &shapes[owner[i]];
        for j in links {
            if j < i && near.iter().take(4).any(|p| p.1 == j) {
                continue;
            }
            let w = verts[j];
            let (mx, my) = ((v.x + w.x) * 0.5, (v.y + w.y) * 0.5);
            if sh.test(mx, my).0 || sh.part == Part::Stamen {
                segs.push((v.x, v.y, w.x, w.y));
            }
        }
    }
    // Dust settling below the stem, and a few motes around the flower.
    let mut dust = Vec::new();
    for _ in 0..420 {
        let (x, y) = (r.range(-0.42, 0.42) * r.f().sqrt(), 0.86 + r.range(-0.07, 0.08) * r.f());
        dust.push((x * (1.0 - (y - 0.86).abs() * 2.0), y, r.range(0.0015, 0.0042)));
    }
    for _ in 0..90 {
        let (x, y) = (r.range(-0.8, 0.8), r.range(-0.9, 0.3));
        dust.push((x, y, r.range(0.0012, 0.003)));
    }
    let mut vgrid = vec![Vec::new(); GRID * GRID];
    for (i, v) in verts.iter().enumerate() {
        let m = if v.flare { 0.05 } else { 0.03 };
        add_box(&mut vgrid, i, v.x, v.y, v.x, v.y, m);
    }
    let mut sgrid = vec![Vec::new(); GRID * GRID];
    for (i, s) in segs.iter().enumerate() {
        add_box(&mut sgrid, i, s.0, s.1, s.2, s.3, 0.006);
    }
    let mut dgrid = vec![Vec::new(); GRID * GRID];
    for (i, d) in dust.iter().enumerate() {
        add_box(&mut dgrid, i, d.0, d.1, d.0, d.1, d.2 + 0.004);
    }
    PolyGeo { shapes, verts, segs, dust, vgrid, sgrid, dgrid, scheme }
}

/// Colour schemes: (background top-left, background bottom-right, line,
/// surface, point, dark ink on a light page).
struct Scheme {
    bg0: [f32; 3],
    bg1: [f32; 3],
    line: [f32; 3],
    face: [f32; 3],
    dot: [f32; 3],
    light: bool,
}

const SCHEMES: [Scheme; 6] = [
    Scheme { bg0: [0.06, 0.3, 0.46], bg1: [0.01, 0.05, 0.09], line: [0.36, 0.78, 1.0], face: [0.18, 0.5, 0.76], dot: [0.8, 0.96, 1.0], light: false },
    Scheme { bg0: [1.0, 1.0, 1.0], bg1: [0.93, 0.93, 0.94], line: [0.33, 0.33, 0.36], face: [0.6, 0.6, 0.64], dot: [0.08, 0.08, 0.1], light: true },
    Scheme { bg0: [0.26, 0.12, 0.42], bg1: [0.04, 0.02, 0.08], line: [0.78, 0.6, 1.0], face: [0.5, 0.32, 0.8], dot: [0.95, 0.88, 1.0], light: false },
    Scheme { bg0: [0.04, 0.3, 0.26], bg1: [0.01, 0.05, 0.05], line: [0.4, 1.0, 0.82], face: [0.2, 0.66, 0.56], dot: [0.86, 1.0, 0.95], light: false },
    Scheme { bg0: [0.3, 0.2, 0.06], bg1: [0.05, 0.03, 0.01], line: [1.0, 0.8, 0.42], face: [0.72, 0.5, 0.2], dot: [1.0, 0.95, 0.8], light: false },
    Scheme { bg0: [0.36, 0.08, 0.2], bg1: [0.06, 0.01, 0.04], line: [1.0, 0.56, 0.76], face: [0.76, 0.3, 0.5], dot: [1.0, 0.9, 0.95], light: false },
];

pub(crate) fn background(p: &Params, x: f32, y: f32) -> [f32; 3] {
    let s = &SCHEMES[p.poly().scheme];
    // Light from the top left, as in a studio shot.
    let t = ((x + y) * 0.35 + 0.55 + 0.25 * ((x + 1.0).powi(2) + (y + 1.0).powi(2)).sqrt() * 0.3).clamp(0.0, 1.0);
    mix(s.bg0, s.bg1, smooth(0.0, 1.0, t))
}

pub(crate) fn poly_lily(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let g = p.poly();
    let s = &SCHEMES[g.scheme];
    let mut col = [0.0; 3];
    let mut a = 0.0;
    // Glass surfaces with a thick rim: brighter towards the edges, a bright
    // outer line and a second line inside it.
    for sh in &g.shapes {
        if !sh.near(x, y, 0.01) {
            continue;
        }
        let (inside, d) = sh.test(x, y);
        let rim = if sh.part == Part::Stamen { 0.006 } else { 0.013 };
        if inside {
            let edge = 1.0 - smooth(0.0, 0.09, d);
            let base = if s.light { 0.05 } else { 0.1 };
            over(&mut col, &mut a, (s.face, base + 0.2 * edge * edge));
            if d < rim {
                over(&mut col, &mut a, (mix(s.face, s.line, 0.5), 0.22));
            }
            over(&mut col, &mut a, (s.line, line((d - rim).abs(), 0.0011) * 0.55));
        }
        over(&mut col, &mut a, (s.line, line(d, 0.0019) * 0.95));
    }
    // The mesh.
    if let Some(c) = cell(x, y) {
        for &i in &g.sgrid[c] {
            let (x0, y0, x1, y1) = g.segs[i as usize];
            let d = seg_dist(x, y, x0, y0, x1, y1);
            if d < 0.004 {
                over(&mut col, &mut a, (s.line, line(d, 0.0008) * if s.light { 0.5 } else { 0.42 }));
            }
        }
        for &i in &g.dgrid[c] {
            let (dx, dy, r) = g.dust[i as usize];
            let d = ((x - dx).powi(2) + (y - dy).powi(2)).sqrt();
            over(&mut col, &mut a, (if s.light { s.dot } else { s.line }, fill(d - r) * 0.7));
        }
        // Points: one per bit, glowing for a 1.
        for &i in &g.vgrid[c] {
            let v = g.verts[i as usize];
            let one = !p.bits.is_empty() && p.bits[i as usize % p.bits.len()];
            let (dx, dy) = (x - v.x, y - v.y);
            let d = (dx * dx + dy * dy).sqrt();
            if one && !s.light {
                over(&mut col, &mut a, (s.line, (1.0 - smooth(0.0, 0.026, d)).powi(2) * 0.5));
                if v.flare {
                    // A four-pointed star.
                    let ray = |u: f32, w: f32| (1.0 - smooth(0.0, 0.0018, w)) * (1.0 - smooth(0.0, 0.05, u));
                    let (ax, ay) = (dx.abs(), dy.abs());
                    let (p1, p2) = ((dx + dy).abs() * 0.7071, (dx - dy).abs() * 0.7071);
                    let st = ray(ax, ay).max(ray(ay, ax)).max(ray(p1, p2) * 0.6).max(ray(p2, p1) * 0.6);
                    over(&mut col, &mut a, (s.dot, st * 0.9));
                }
            }
            let rad = if one { 0.0058 } else { 0.0028 };
            let c = if one { s.dot } else { mix(s.line, s.dot, 0.3) };
            over(&mut col, &mut a, (c, fill(d - rad) * if one { 1.0 } else { 0.85 }));
        }
    }
    let _ = scale;
    (col, a)
}
