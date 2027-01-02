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

//! More Dataprint art shapes, after the visual styles, and digital-signal
//! shapes (circuit board, microchip, oscilloscope, waveform, spectrum,
//! radar, terminal, barcode).
//!
//! Same scheme as `dataart`: the packed file is cut into 4-bit pieces placed
//! on the shape's data pixels (palette entries 0-15) in a fixed order; all
//! other pixels are decoration (16 and up). Each shape is described by
//! * which pixels can hold data and in what order (`Ctx::slot`),
//! * what every other pixel shows (`Ctx::decoration`),
//! * its colours (`colours`).
//! Everything depends only on the picture's side and uses plain arithmetic,
//! so a picture made on one computer decodes on any other.

use crate::dataart::{centred, dsin, hash, turn};
use crate::dataprint::Mode;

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

const TAU: f64 = std::f64::consts::TAU;
/// Number of spikes in the Burst shape.
const SPIKES: usize = 72;
const SQRT3: f64 = 1.732_050_807_568_877_2;

pub const MODES: [Mode; 26] = [
    Mode::Circuit,
    Mode::Chip,
    Mode::Scope,
    Mode::Waveform,
    Mode::Spectrum,
    Mode::Radar,
    Mode::Terminal,
    Mode::Barcode,
    Mode::Mosaic,
    Mode::Sunburst,
    Mode::Maze,
    Mode::Mandala,
    Mode::Topography,
    Mode::Tartan,
    Mode::Spiral,
    Mode::Honeycomb,
    Mode::Glass,
    Mode::Skyline,
    Mode::Bubbles,
    Mode::Burst,
    Mode::Tunnel,
    Mode::WaveMesh,
    Mode::BinaryShapes,
    Mode::DotBloom,
    Mode::LilyGold,
    Mode::LilyLine,
];

pub fn is_mine(mode: Mode) -> bool {
    MODES.contains(&mode)
}

/// Digital-signal shapes (shown in their own gallery group).
pub fn is_signal(mode: Mode) -> bool {
    matches!(
        mode,
        Mode::Circuit | Mode::Chip | Mode::Scope | Mode::Waveform | Mode::Spectrum | Mode::Radar | Mode::Terminal | Mode::Barcode | Mode::WaveMesh | Mode::BinaryShapes
    )
}

/// Label, id and a short description.
pub fn info(mode: Mode) -> Option<(&'static str, &'static str, &'static str)> {
    Some(match mode {
        Mode::Circuit => ("Circuit board", "circuit", "A circuit board: the file runs through copper traces, pads and chips on a dark green board."),
        Mode::Chip => ("Microchip", "chip", "A microchip: the file fills the silicon die and its pins, with traces leading off the board."),
        Mode::Scope => ("Oscilloscope", "scope", "A 4-channel oscilloscope: the file runs along clear yellow, cyan, magenta and green signal traces over a measuring grid."),
        Mode::Waveform => ("Waveform", "waveform", "An audio waveform: the file forms the bars of a sound wave around a centre line."),
        Mode::Spectrum => ("Spectrum", "spectrum", "A spectrum analyser: the file fills segmented equaliser bars with peak markers."),
        Mode::Radar => ("Radar", "radar", "A radar screen: the file fills the scope between range rings and cross hairs."),
        Mode::Terminal => ("Terminal", "terminal", "A terminal: the file is laid out as lines of glowing code with line numbers."),
        Mode::Barcode => ("Barcode", "barcode", "A barcode on paper: the file fills the bars between the guard lines."),
        Mode::Mosaic => ("Mosaic", "mosaic", "A mosaic: the file fills square tiles set in grout, one tile after another."),
        Mode::Sunburst => ("Sunburst", "sunburst", "A sunburst: the file fills rays spreading from a glowing sun."),
        Mode::Maze => ("Maze", "maze", "A maze: the file flows through the corridors in the order they were dug."),
        Mode::Mandala => ("Mandala", "mandala", "A mandala: the file fills sixteen petals with ornament rings and veins."),
        Mode::Topography => ("Topography", "topography", "A contour map: the file fills the land between contour lines."),
        Mode::Tartan => ("Tartan", "tartan", "Tartan: the file fills the crossing stripes over a twill weave."),
        Mode::Spiral => ("Spiral", "spiral", "A spiral: the file fills two arms winding out from the centre."),
        Mode::Honeycomb => ("Honeycomb", "honeycomb", "A honeycomb: the file fills hexagon cells from the centre outward."),
        Mode::Glass => ("Stained glass", "glass", "A rose window: the file fills panes of stained glass held by lead lines."),
        Mode::Skyline => ("Skyline", "skyline", "A city at dusk: the file fills the buildings under a moon and stars."),
        Mode::Bubbles => ("Bubbles", "bubbles", "Bubbles: the file fills circles of every size, largest first."),
        Mode::Burst => ("Burst", "burst", "A burst: the file fills spikes of different lengths around a bright core."),
        Mode::Tunnel => ("Dash tunnel", "tunnel", "A tunnel of dashes: the file fills rings of dashes around a dark centre."),
        _ => return crate::dataart3::info(mode),
    })
}

// ---------------------------------------------------------------- colours

struct Pal {
    data: [[u8; 3]; 4],
    bg: [u8; 3],
    bg2: [u8; 3],
    line: [u8; 3],
    line2: [u8; 3],
    glow: [[u8; 3]; 3],
    acc: [[u8; 3]; 4],
    dark: [u8; 3],
    light: [u8; 3],
    ghost: [u8; 3],
}

#[allow(clippy::too_many_arguments)]
fn pal(data: [[u8; 3]; 4], bg: [u8; 3], bg2: [u8; 3], line: [u8; 3], line2: [u8; 3], glow: [[u8; 3]; 3], dark: [u8; 3], light: [u8; 3], ghost: [u8; 3]) -> Pal {
    // Shared accents: soft DNA-base colours.
    let acc = [[112, 220, 150], [112, 170, 250], [250, 200, 92], [245, 122, 122]];
    Pal { data, bg, bg2, line, line2, glow, acc, dark, light, ghost }
}

fn colours(mode: Mode) -> Pal {
    match mode {
        Mode::Circuit => pal(
            [[30, 150, 120], [80, 214, 170], [214, 182, 86], [250, 226, 160]],
            [10, 40, 34], [7, 28, 24], [26, 70, 58], [60, 110, 90],
            [[90, 230, 180], [50, 150, 120], [24, 80, 64]],
            [6, 18, 16], [226, 196, 110], [40, 84, 66],
        ),
        Mode::Chip => pal(
            [[60, 52, 128], [102, 96, 200], [80, 180, 220], [180, 220, 250]],
            [16, 20, 34], [24, 30, 48], [150, 130, 80], [210, 190, 120],
            [[160, 150, 250], [90, 90, 170], [40, 44, 80]],
            [8, 10, 18], [230, 210, 150], [36, 38, 70],
        ),
        Mode::Scope => pal(
            [[40, 200, 120], [90, 240, 170], [120, 230, 240], [240, 250, 150]],
            [6, 20, 16], [20, 26, 30], [22, 60, 44], [60, 130, 100],
            [[120, 250, 190], [60, 160, 120], [20, 60, 44]],
            [4, 10, 8], [200, 250, 220], [20, 54, 40],
        ),
        Mode::Waveform => pal(
            [[44, 170, 220], [96, 120, 240], [180, 110, 240], [250, 130, 190]],
            [12, 14, 28], [18, 22, 40], [90, 100, 160], [60, 66, 110],
            [[150, 160, 255], [80, 90, 170], [40, 44, 80]],
            [6, 8, 16], [240, 240, 255], [30, 34, 62],
        ),
        Mode::Spectrum => pal(
            [[70, 220, 170], [70, 190, 230], [130, 130, 240], [220, 120, 230]],
            [10, 12, 22], [16, 18, 32], [70, 80, 120], [240, 240, 255],
            [[160, 240, 220], [80, 140, 160], [30, 50, 70]],
            [6, 6, 12], [250, 250, 255], [26, 30, 52],
        ),
        Mode::Radar => pal(
            [[20, 90, 50], [40, 160, 90], [110, 230, 140], [210, 255, 200]],
            [4, 16, 10], [10, 26, 18], [70, 200, 120], [40, 120, 74],
            [[140, 255, 180], [60, 160, 100], [20, 60, 36]],
            [2, 8, 4], [220, 255, 230], [14, 44, 28],
        ),
        Mode::Terminal => pal(
            [[40, 140, 90], [70, 210, 130], [120, 230, 200], [220, 250, 230]],
            [10, 14, 16], [20, 26, 30], [40, 60, 56], [60, 90, 84],
            [[120, 240, 170], [60, 140, 100], [24, 50, 40]],
            [4, 6, 8], [230, 250, 240], [26, 40, 38],
        ),
        Mode::Barcode => pal(
            [[24, 28, 44], [40, 48, 74], [56, 70, 104], [76, 96, 134]],
            [250, 249, 244], [240, 238, 230], [200, 198, 190], [120, 124, 136],
            [[220, 218, 210], [232, 230, 222], [242, 240, 234]],
            [20, 22, 34], [255, 255, 255], [222, 222, 228],
        ),
        Mode::Mosaic => pal(
            [[38, 96, 128], [64, 170, 172], [234, 186, 112], [214, 104, 84]],
            [242, 234, 220], [228, 216, 196], [206, 192, 170], [150, 130, 110],
            [[230, 210, 180], [236, 224, 200], [240, 232, 214]],
            [70, 56, 46], [255, 252, 244], [226, 214, 194],
        ),
        Mode::Sunburst => pal(
            [[240, 120, 60], [250, 170, 70], [255, 214, 110], [255, 140, 150]],
            [44, 20, 40], [62, 28, 52], [250, 190, 120], [140, 70, 90],
            [[255, 230, 160], [250, 170, 90], [140, 70, 70]],
            [24, 10, 22], [255, 250, 230], [90, 44, 62],
        ),
        Mode::Maze => pal(
            [[30, 120, 150], [60, 190, 180], [140, 230, 170], [230, 250, 190]],
            [12, 20, 30], [18, 30, 42], [40, 64, 84], [70, 100, 120],
            [[150, 240, 210], [70, 150, 150], [30, 60, 70]],
            [6, 10, 16], [230, 255, 245], [36, 78, 86],
        ),
        Mode::Mandala => pal(
            [[120, 50, 110], [210, 90, 130], [246, 160, 110], [255, 216, 140]],
            [28, 16, 40], [40, 24, 56], [250, 210, 140], [255, 226, 170],
            [[200, 120, 160], [120, 60, 100], [60, 30, 64]],
            [16, 8, 24], [255, 246, 224], [60, 34, 72],
        ),
        Mode::Topography => pal(
            [[90, 130, 80], [150, 170, 100], [210, 190, 130], [240, 226, 180]],
            [246, 240, 226], [232, 226, 206], [150, 110, 80], [190, 160, 120],
            [[220, 210, 180], [230, 222, 196], [240, 234, 214]],
            [90, 64, 46], [255, 252, 240], [222, 216, 196],
        ),
        Mode::Tartan => pal(
            [[140, 36, 48], [200, 70, 70], [40, 80, 70], [230, 190, 100]],
            [28, 40, 60], [36, 52, 76], [60, 80, 110], [90, 110, 140],
            [[200, 120, 110], [120, 70, 70], [60, 40, 50]],
            [14, 20, 30], [240, 230, 210], [50, 62, 86],
        ),
        Mode::Spiral => pal(
            [[90, 60, 180], [170, 90, 220], [240, 120, 180], [255, 180, 130]],
            [14, 10, 30], [22, 16, 44], [80, 60, 140], [120, 90, 190],
            [[250, 200, 240], [170, 110, 220], [70, 40, 110]],
            [6, 4, 14], [255, 240, 250], [36, 26, 66],
        ),
        Mode::Honeycomb => pal(
            [[190, 110, 20], [230, 160, 40], [250, 200, 80], [255, 232, 150]],
            [40, 26, 14], [70, 46, 22], [120, 76, 30], [160, 110, 50],
            [[255, 220, 140], [200, 140, 60], [100, 64, 26]],
            [60, 36, 12], [255, 248, 220], [90, 60, 28],
        ),
        Mode::Glass => pal(
            [[170, 30, 60], [40, 90, 190], [40, 150, 100], [240, 180, 60]],
            [36, 34, 44], [56, 54, 66], [90, 88, 100], [120, 116, 130],
            [[200, 190, 210], [130, 126, 140], [70, 68, 80]],
            [16, 14, 20], [250, 246, 236], [60, 58, 76],
        ),
        Mode::Skyline => pal(
            [[40, 40, 92], [92, 72, 150], [240, 160, 110], [255, 220, 150]],
            [28, 26, 70], [60, 44, 100], [120, 110, 170], [70, 60, 120],
            [[240, 150, 140], [180, 100, 140], [110, 70, 130]],
            [14, 12, 30], [255, 246, 220], [36, 32, 66],
        ),
        Mode::Bubbles => pal(
            [[60, 170, 200], [110, 210, 220], [200, 150, 230], [250, 180, 210]],
            [16, 28, 46], [22, 38, 60], [60, 90, 120], [90, 130, 160],
            [[180, 240, 255], [100, 170, 210], [40, 70, 100]],
            [8, 14, 24], [250, 255, 255], [30, 48, 72],
        ),
        Mode::Burst => pal(
            [[250, 190, 60], [250, 120, 150], [180, 110, 240], [110, 200, 250]],
            [18, 12, 30], [28, 20, 44], [90, 70, 130], [140, 110, 190],
            [[255, 240, 200], [250, 190, 120], [140, 90, 110]],
            [8, 6, 14], [255, 250, 235], [40, 30, 62],
        ),
        // Dash tunnel
        _ => pal(
            [[50, 90, 160], [80, 150, 210], [140, 210, 240], [220, 240, 255]],
            [10, 14, 30], [16, 22, 44], [40, 60, 100], [70, 96, 150],
            [[170, 220, 255], [80, 130, 200], [30, 50, 90]],
            [2, 4, 10], [240, 248, 255], [24, 34, 62],
        ),
    }
}

/// 256 colours: 16 data shades, then the decoration colours.
pub fn palette(mode: Mode) -> Vec<[u8; 3]> {
    let p = colours(mode);
    let mut out = vec![[0u8; 3]; 256];
    for (i, o) in out.iter_mut().enumerate().take(16) {
        let t = i as f32 / 15.0 * 3.0;
        let k = (t as usize).min(2);
        let f = t - k as f32;
        let (a, b) = (p.data[k], p.data[k + 1]);
        *o = [0, 1, 2].map(|c| (a[c] as f32 + (b[c] as f32 - a[c] as f32) * f).round() as u8);
    }
    out[BG as usize] = p.bg;
    out[BG2 as usize] = p.bg2;
    out[LINE as usize] = p.line;
    out[LINE2 as usize] = p.line2;
    out[GLOW_A as usize] = p.glow[0];
    out[GLOW_B as usize] = p.glow[1];
    out[GLOW_C as usize] = p.glow[2];
    out[STAR as usize] = [230, 236, 255];
    for (i, c) in p.acc.iter().enumerate() {
        out[ACC[i] as usize] = *c;
    }
    out[DARK as usize] = p.dark;
    out[LIGHT as usize] = p.light;
    out[GHOST as usize] = p.ghost;
    if mode == Mode::Scope {
        // A phosphor screen in a graphite case; each channel its own colour.
        let screen = [7u8, 12, 14];
        let mix = |a: [u8; 3], b: [u8; 3], t: f32| [0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8);
        for (k, ch) in SCOPE_CH.iter().enumerate() {
            for v in 0..16usize {
                let t = 0.72 + 0.28 * v as f32 / 15.0;
                let mut c = ch.map(|x| (x as f32 * t) as u8);
                if v >= 12 {
                    c = mix(c, [255, 255, 255], (v - 11) as f32 / 4.0 * 0.4);
                }
                out[SCOPE_BASE[k] as usize + v] = c;
            }
            out[(SCOPE_MARK + k as u8) as usize] = *ch;
            out[(SCOPE_GHOST + k as u8) as usize] = mix(screen, *ch, 0.3);
        }
        out[BG as usize] = screen;
        out[BG2 as usize] = [30, 32, 38];
        out[LINE as usize] = [30, 50, 50];
        out[LINE2 as usize] = [74, 100, 100];
        out[LIGHT as usize] = [70, 74, 86];
        out[DARK as usize] = [3, 6, 8];
    }
    crate::dataart3::palette(mode, &mut out);
    let tag = MODES.iter().position(|m| *m == mode).unwrap_or(0) as u8;
    out[255] = [100 + tag, 0x44, 0x4E];
    out
}

// ---------------------------------------------------------------- shape context

/// A tiny deterministic random number generator.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as u32
    }

    fn unit(&mut self) -> f64 {
        // `next` gives 31 bits.
        self.next() as f64 / 2_147_483_648.0
    }
}

fn unit_hash(a: usize, b: usize) -> f64 {
    hash(a, b) as f64 / 4_294_967_296.0
}

fn fract(v: f64) -> f64 {
    v - v.floor()
}

fn tri(v: f64) -> f64 {
    1.0 - (2.0 * fract(v) - 1.0).abs()
}

#[derive(Clone, Copy, PartialEq)]
enum Order {
    /// Row after row.
    Rows,
    /// Column after column.
    Cols,
    /// By the key from `slot`.
    Keyed,
}

fn order(mode: Mode) -> Order {
    match mode {
        Mode::Topography | Mode::Tartan | Mode::Terminal | Mode::Circuit => Order::Rows,
        Mode::Barcode | Mode::Waveform | Mode::Skyline | Mode::Scope => Order::Cols,
        _ => Order::Keyed,
    }
}

/// Radial key: distance (1/64 px), then angle.
fn radial_key(r: f64, dx: i64, dy: i64) -> u64 {
    ((r * 64.0) as u64) << 24 | (turn(dx, dy) * (1u64 << 24) as f64) as u64
}

fn cell_key(cell: u64, p: usize) -> u64 {
    cell << 28 | p as u64
}

struct Maze {
    n: usize,
    cell: usize,
    wall: usize,
    right: Vec<bool>,
    down: Vec<bool>,
    ord: Vec<u32>,
}

fn dig_maze(n: usize, cell: usize, wall: usize) -> Maze {
    let mut right = vec![false; n * n];
    let mut down = vec![false; n * n];
    let mut ord = vec![u32::MAX; n * n];
    let mut rng = Rng(0x3A2E_0001);
    let mut stack = vec![0usize];
    ord[0] = 0;
    let mut count = 1u32;
    while let Some(&cur) = stack.last() {
        let (cx, cy) = (cur % n, cur / n);
        let mut next = Vec::with_capacity(4);
        if cx > 0 && ord[cur - 1] == u32::MAX {
            next.push(cur - 1);
        }
        if cx + 1 < n && ord[cur + 1] == u32::MAX {
            next.push(cur + 1);
        }
        if cy > 0 && ord[cur - n] == u32::MAX {
            next.push(cur - n);
        }
        if cy + 1 < n && ord[cur + n] == u32::MAX {
            next.push(cur + n);
        }
        if next.is_empty() {
            stack.pop();
            continue;
        }
        let nx = next[rng.next() as usize % next.len()];
        if nx + 1 == cur {
            right[nx] = true;
        } else if nx == cur + 1 {
            right[cur] = true;
        } else if nx + n == cur {
            down[nx] = true;
        } else {
            down[cur] = true;
        }
        ord[nx] = count;
        count += 1;
        stack.push(nx);
    }
    Maze { n, cell, wall, right, down, ord }
}

struct Ctx {
    mode: Mode,
    s: usize,
    sf: f64,
    m: usize,
    /// Per-column (or per-bar) values: amplitudes, tops, traces.
    a: Vec<f64>,
    b: Vec<f64>,
    c: Vec<f64>,
    /// Per-column ids (bar, building; u32::MAX = none).
    id: Vec<u32>,
    /// Topography terms (by x, y, x+y, x−y).
    tx: Vec<f64>,
    ty: Vec<f64>,
    tsum: Vec<f64>,
    tdiff: Vec<f64>,
    /// Tartan stripes.
    on: Vec<bool>,
    /// Terminal: which columns of each text line hold characters.
    lines: Vec<Vec<bool>>,
    maze: Option<Maze>,
    bubbles: Vec<(f64, f64, f64)>,
    buckets: Vec<Vec<u32>>,
    bsize: f64,
    bn: usize,
    /// Oscilloscope: the shape made before v1.24 (kept to read old pictures).
    legacy: bool,
    /// Oscilloscope: the v1.24.0-v1.24.4 layout with a control strip under
    /// the screen (kept to read those pictures).
    strip: bool,
    /// Oscilloscope: for each column, every channel's (centre y, half height).
    traces: Vec<[(f64, f64); 4]>,
    /// The geometry-style shapes, worked out in `dataart3`.
    three: Option<crate::dataart3::Shape3>,
}

/// Oscilloscope channel colours: yellow, cyan, magenta, green.
const SCOPE_CH: [[u8; 3]; 4] = [[255, 206, 84], [84, 214, 255], [255, 104, 214], [110, 238, 140]];
/// Where each channel's 16 data shades start in the palette.
const SCOPE_BASE: [u8; 4] = [0, 32, 48, 64];
const SCOPE_MARK: u8 = 88;
const SCOPE_GHOST: u8 = 92;

impl Ctx {
    fn new(mode: Mode, s: usize) -> Ctx {
        Ctx::new_with(mode, s, 2)
    }

    /// `gen` picks the oscilloscope layout: 0 before v1.24, 1 v1.24.0-v1.24.4,
    /// 2 now. Other shapes ignore it.
    fn new_with(mode: Mode, s: usize, gen: u8) -> Ctx {
        let (legacy, strip) = (gen == 0, gen == 1);
        let sf = s as f64;
        let m = (s / 24).max(2);
        let mut c = Ctx {
            mode,
            s,
            sf,
            m,
            a: Vec::new(),
            b: Vec::new(),
            c: Vec::new(),
            id: Vec::new(),
            tx: Vec::new(),
            ty: Vec::new(),
            tsum: Vec::new(),
            tdiff: Vec::new(),
            on: Vec::new(),
            lines: Vec::new(),
            maze: None,
            bubbles: Vec::new(),
            buckets: Vec::new(),
            bsize: 1.0,
            bn: 1,
            legacy,
            strip,
            traces: Vec::new(),
            three: crate::dataart3::Shape3::new(mode, s, gen < 2),
        };
        let inner = (s - 2 * m).max(1) as f64;
        match mode {
            Mode::Barcode => {
                let u = (s / 160).max(1);
                let mut id = vec![0u32; s];
                let mid = s / 2;
                for g in [m, m + 2 * u, mid - 2 * u, mid, mid + 2 * u, s - m - 3 * u, s - m - u] {
                    for x in g..(g + u).min(s) {
                        id[x] = 2;
                    }
                }
                let mut rng = Rng(0xBA5C_0DE5);
                let end = s - m - 4 * u;
                let mut x = m + 4 * u;
                let mut bar = true;
                while x < end {
                    let w = if bar { 1 + rng.next() as usize % 4 } else { 1 + rng.next() as usize % 3 } * u;
                    if bar {
                        for xx in x..(x + w).min(end) {
                            if xx + 3 * u < mid - 2 * u || xx > mid + 4 * u {
                                id[xx] = 1;
                            }
                        }
                    }
                    x += w;
                    bar = !bar;
                }
                c.id = id;
            }
            Mode::Waveform => {
                c.a = (0..s)
                    .map(|x| {
                        let u = (x as f64 - m as f64) / inner;
                        let env = (0.18 + 0.82 * dsin(std::f64::consts::PI * u).abs())
                            * (0.55 + 0.45 * dsin(TAU * u * 7.3 + 0.4).abs())
                            * (0.72 + 0.28 * dsin(TAU * u * 23.0));
                        env * sf * 0.42
                    })
                    .collect();
            }
            Mode::Spectrum => {
                let bw = (s / 36).max(3);
                let g = (bw / 3).max(1);
                let mut id = vec![u32::MAX; s];
                let bottom = sf * 0.88;
                let mut x = m;
                let mut i = 0usize;
                while x + bw <= s - m {
                    let fi = i as f64;
                    let h = 0.18 + 0.75 * (0.5 + 0.5 * dsin(fi * 0.45 + 0.3)) * (0.6 + 0.4 * dsin(fi * 1.7 + 1.1).abs());
                    c.a.push(bottom - h * sf * 0.78);
                    for slot in id.iter_mut().skip(x).take(bw) {
                        *slot = i as u32;
                    }
                    x += bw + g;
                    i += 1;
                }
                c.id = id;
            }
            Mode::Skyline => {
                let mut id = vec![u32::MAX; s];
                let mut top = vec![sf; s];
                let mut rng = Rng(0x5C71_A3E);
                let mut x = m;
                let mut i = 0u32;
                while x < s - m {
                    let w = ((sf * (0.035 + 0.07 * rng.unit())) as usize).max(3);
                    let h = sf * (0.18 + 0.44 * rng.unit());
                    for xx in x..(x + w).min(s - m) {
                        id[xx] = i;
                        top[xx] = sf * 0.86 - h;
                    }
                    x += w + 2 + rng.next() as usize % 3;
                    i += 1;
                }
                c.id = id;
                c.a = top;
            }
            Mode::Scope if !legacy => {
                let (x0, y0, x1, y1) = scope_screen(sf, strip);
                let (w, h) = (x1 - x0, y1 - y0);
                let centre = [0.24, 0.47, 0.67, 0.87].map(|f| y0 + h * f);
                let amp = [0.15, 0.085, 0.10, 0.09].map(|f| h * f);
                let tri = |t: f64, wd: f64| (1.0 - t.abs() / wd).max(0.0);
                let bump = |t: f64, wd: f64| (1.0 - (t / wd) * (t / wd)).max(0.0);
                let wave = |k: usize, u: f64| -> f64 {
                    match k {
                        // A sine with a harmonic.
                        0 => 0.75 * dsin(TAU * 2.25 * u) + 0.25 * dsin(TAU * 6.75 * u + 0.6),
                        // A square wave with quick edges.
                        1 => (2.6 * dsin(TAU * 3.5 * u + 0.3)).clamp(-1.0, 1.0),
                        // A carrier whose strength rises and falls.
                        2 => dsin(TAU * 13.0 * u) * (0.3 + 0.7 * dsin(std::f64::consts::PI * 1.5 * u + 0.2).abs()),
                        // A heartbeat.
                        _ => {
                            let q = fract(u * 4.0 + 0.1);
                            tri(q - 0.30, 0.025) - 0.3 * tri(q - 0.27, 0.015) - 0.4 * tri(q - 0.335, 0.02) + 0.18 * bump(q - 0.12, 0.06) + 0.3 * bump(q - 0.55, 0.08)
                        }
                    }
                };
                let ys: Vec<[f64; 4]> = (0..=s + 1)
                    .map(|x| {
                        let u = (x as f64 - 0.5 - x0) / w;
                        [0, 1, 2, 3].map(|k| centre[k] - amp[k] * wave(k, u))
                    })
                    .collect();
                let thick = (sf * 0.013).max(1.5);
                c.traces = if !strip {
                    // Drawn with a square pen: each column covers the line
                    // through its neighbours within one pen width, so steep
                    // edges stay as wide as flat parts and corners stay clean.
                    let r = thick.round().max(1.0) as isize;
                    (0..s)
                        .map(|x| {
                            [0, 1, 2, 3].map(|k| {
                                let (mut lo, mut hi) = (f64::MAX, f64::MIN);
                                for d in -r..=r {
                                    let j = (x as isize + 1 + d).clamp(0, s as isize + 1) as usize;
                                    let j2 = (j + 1).min(s + 1);
                                    let mid = (ys[j][k] + ys[j2][k]) / 2.0;
                                    lo = lo.min(ys[j][k]).min(mid);
                                    hi = hi.max(ys[j][k]).max(mid);
                                }
                                ((lo + hi) / 2.0, (hi - lo) / 2.0 + thick)
                            })
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                if strip {
                    // The v1.24.0-v1.24.4 traces (kept exactly, to read those pictures).
                    let thick = (sf * 0.013).max(1.5);
                    c.traces = (0..s)
                        .map(|x| {
                            let i = x + 1;
                            [0, 1, 2, 3].map(|k| {
                                let slope = (ys[i + 1][k] - ys[i - 1][k]) / 2.0;
                                (ys[i][k], (thick * (1.0 + slope * slope).sqrt()).min(h * 0.3))
                            })
                        })
                        .collect();
                }
            }
            Mode::Scope => {
                let mid = sf / 2.0;
                for x in 0..s {
                    let u = (x as f64 - m as f64) / inner;
                    c.a.push(mid + 0.30 * sf * dsin(TAU * 1.5 * u));
                    c.b.push(mid + 0.24 * sf * dsin(TAU * 3.1 * u + 1.0) * dsin(TAU * 0.45 * u + 0.4));
                    let sq = (4.0 * dsin(TAU * 4.0 * u + 0.6)).clamp(-1.0, 1.0);
                    c.c.push(mid + 0.18 * sf * sq);
                }
            }
            Mode::Topography => {
                c.tx = (0..s).map(|x| dsin(TAU * 1.3 * x as f64 / sf)).collect();
                c.ty = (0..s).map(|y| dsin(TAU * 1.1 * y as f64 / sf + 0.5)).collect();
                c.tsum = (0..2 * s).map(|v| dsin(TAU * 0.9 * v as f64 / sf + 1.0)).collect();
                c.tdiff = (0..2 * s).map(|v| dsin(TAU * 1.7 * (v as f64 - sf) / sf + 2.0)).collect();
            }
            Mode::Tartan => {
                let u = (s / 96).max(1);
                let sett: [(bool, usize); 8] = [(true, 6), (false, 3), (true, 2), (false, 8), (true, 10), (false, 3), (true, 2), (false, 6)];
                let mut on = Vec::with_capacity(s);
                'fill: loop {
                    for (o, w) in sett {
                        for _ in 0..w * u {
                            if on.len() == s {
                                break 'fill;
                            }
                            on.push(o);
                        }
                    }
                }
                c.on = on;
            }
            Mode::Terminal => {
                let h = (s / 60).max(3);
                let pitch = h + (h * 2 / 3).max(2);
                let cw = (h * 2 / 3).max(2);
                let gutter = 6 * cw;
                let mut rng = Rng(0x7E23_11A1);
                let mut y = m;
                while y + h <= s - m {
                    let mut row = vec![false; s];
                    if rng.next() % 9 != 0 {
                        let mut x = m + gutter + (rng.next() as usize % 4) * 2 * cw;
                        let end = (m + gutter + (12 + rng.next() as usize % 70) * cw).min(s - m);
                        while x < end {
                            let w = (2 + rng.next() as usize % 9) * cw;
                            for slot in row.iter_mut().take((x + w).min(end)).skip(x) {
                                *slot = true;
                            }
                            x += w + cw;
                        }
                    }
                    c.lines.push(row);
                    y += pitch;
                }
                c.a = vec![h as f64, pitch as f64, cw as f64];
            }
            Mode::Maze => {
                let cell = (s / 36).max(6);
                let wall = (cell / 4).max(1);
                let n = ((s - 2 * m) / cell).max(2);
                c.maze = Some(dig_maze(n, cell, wall));
            }
            Mode::Bubbles => {
                let mut rng = Rng(0xB0BB_1E5);
                let tries = 2600;
                for k in 0..tries {
                    let t = 1.0 - k as f64 / tries as f64;
                    let r = sf * (0.13 * t * t + 0.022);
                    let lo = m as f64 + r;
                    let hi = sf - m as f64 - r;
                    let (ux, uy) = (rng.unit(), rng.unit());
                    if hi <= lo {
                        continue;
                    }
                    let (x, y) = (lo + (hi - lo) * ux, lo + (hi - lo) * uy);
                    let ok = c.bubbles.iter().all(|&(bx, by, br)| {
                        let (dx, dy) = (bx - x, by - y);
                        let need = br + r + 3.0;
                        dx * dx + dy * dy >= need * need
                    });
                    if ok {
                        c.bubbles.push((x, y, r));
                    }
                }
                c.bsize = (sf * 0.16).max(4.0);
                c.bn = (sf / c.bsize).ceil() as usize + 1;
                c.buckets = vec![Vec::new(); c.bn * c.bn];
                for (i, &(x, y, r)) in c.bubbles.iter().enumerate() {
                    let x0 = ((x - r - 3.0) / c.bsize).floor().max(0.0) as usize;
                    let x1 = (((x + r + 3.0) / c.bsize).floor() as usize).min(c.bn - 1);
                    let y0 = ((y - r - 3.0) / c.bsize).floor().max(0.0) as usize;
                    let y1 = (((y + r + 3.0) / c.bsize).floor() as usize).min(c.bn - 1);
                    for by in y0..=y1 {
                        for bx in x0..=x1 {
                            c.buckets[by * c.bn + bx].push(i as u32);
                        }
                    }
                }
            }
            _ => {}
        }
        c
    }

    fn in_frame(&self, x: usize, y: usize) -> bool {
        x >= self.m && y >= self.m && x < self.s - self.m && y < self.s - self.m
    }

    /// The bubble a pixel is in or near: (index, distance, radius, dx, dy).
    fn bubble(&self, x: usize, y: usize) -> Option<(usize, f64, f64, f64, f64)> {
        let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
        let bx = ((px / self.bsize) as usize).min(self.bn - 1);
        let by = ((py / self.bsize) as usize).min(self.bn - 1);
        for &i in &self.buckets[by * self.bn + bx] {
            let (cx, cy, r) = self.bubbles[i as usize];
            let (dx, dy) = (px - cx, py - cy);
            let d2 = dx * dx + dy * dy;
            if d2 <= (r + 2.5) * (r + 2.5) {
                return Some((i as usize, d2.sqrt(), r, dx, dy));
            }
        }
        None
    }

    /// Circuit: is node (i, j) wired to the right (or down)?
    fn wire(&self, i: i64, j: i64, n: i64, horizontal: bool) -> bool {
        if i < 0 || j < 0 || i > n || j > n {
            return false;
        }
        if horizontal {
            i < n && hash(i as usize * 7 + 1, j as usize * 13 + 5) % 100 < 55
        } else {
            j < n && hash(i as usize * 11 + 3, j as usize * 17 + 9) % 100 < 42
        }
    }

    fn node_active(&self, i: i64, j: i64, n: i64) -> bool {
        self.wire(i, j, n, true) || self.wire(i, j, n, false) || self.wire(i - 1, j, n, true) || self.wire(i, j - 1, n, false)
    }

    /// Circuit chips in pixels: (x0, y0, x1, y1).
    fn chips(&self) -> [(f64, f64, f64, f64); 3] {
        let sf = self.sf;
        [(0.14, 0.16, 0.40, 0.34), (0.56, 0.58, 0.84, 0.80), (0.60, 0.14, 0.82, 0.38)].map(|(a, b, c, d)| (a * sf, b * sf, c * sf, d * sf))
    }

    fn circuit_grid(&self) -> (i64, i64, i64, i64) {
        let pitch = (self.s / 30).max(8) as i64;
        let hw = (pitch / 6).max(1);
        let pr = hw + (pitch / 8).max(1);
        let n = (self.s - 2 * self.m) as i64 / pitch;
        (pitch, hw, pr, n)
    }

    /// Topography height at a pixel.
    fn height(&self, x: usize, y: usize) -> f64 {
        self.tx[x] * self.ty[y] + 0.6 * self.tsum[x + y] + 0.4 * self.tdiff[x + self.s - y]
    }

    /// Honeycomb: the cell (axial q, r) a pixel is in, its centre, and the
    /// pixel's hexagonal distance from that centre (1 = the cell's edge).
    fn hex_cell(&self, x: usize, y: usize) -> (i64, i64, f64, f64, f64) {
        let size = (self.sf / 24.0).max(5.0);
        let (px, py) = (x as f64 + 0.5 - self.sf / 2.0, y as f64 + 0.5 - self.sf / 2.0);
        let q = (SQRT3 / 3.0 * px - py / 3.0) / size;
        let r = (2.0 / 3.0 * py) / size;
        let (cx, cz) = (q, r);
        let cy = -cx - cz;
        let (mut rx, ry, mut rz) = (cx.round(), cy.round(), cz.round());
        let (ex, ey, ez) = ((rx - cx).abs(), (ry - cy).abs(), (rz - cz).abs());
        if ex > ey && ex > ez {
            rx = -ry - rz;
        } else if ey <= ez {
            rz = -rx - ry;
        }
        let ccx = size * SQRT3 * (rx + rz / 2.0);
        let ccy = size * 1.5 * rz;
        let (dx, dy) = ((px - ccx).abs(), (py - ccy).abs());
        let d = (dx / (SQRT3 / 2.0)).max(dy + dx / SQRT3);
        (rx as i64, rz as i64, ccx, ccy, d / size)
    }

    /// Stained glass: the nearest pane's id and the distance to its edge.
    fn pane(&self, x: usize, y: usize) -> (u64, f64) {
        let g = (self.sf / 9.0).max(14.0);
        let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
        let (gi, gj) = ((px / g).floor() as i64, (py / g).floor() as i64);
        let mut best = (f64::MAX, 0i64, 0i64, 0.0, 0.0);
        let mut second = (f64::MAX, 0.0, 0.0);
        for j in gj - 1..=gj + 1 {
            for i in gi - 1..=gi + 1 {
                let (hi, hj) = ((i + 1000) as usize, (j + 1000) as usize);
                let sx = i as f64 * g + g * (0.15 + 0.7 * unit_hash(hi * 3 + 1, hj));
                let sy = j as f64 * g + g * (0.15 + 0.7 * unit_hash(hi * 3 + 2, hj));
                let d = (px - sx) * (px - sx) + (py - sy) * (py - sy);
                if d < best.0 {
                    second = (best.0, best.3, best.4);
                    best = (d, i, j, sx, sy);
                } else if d < second.0 {
                    second = (d, sx, sy);
                }
            }
        }
        let sep = ((best.3 - second.1) * (best.3 - second.1) + (best.4 - second.2) * (best.4 - second.2)).sqrt().max(1e-9);
        let edge = (second.0 - best.0) / (2.0 * sep);
        ((((best.2 + 1000) as u64) << 12) | (best.1 + 1000) as u64, edge)
    }

    /// Microchip: (Chebyshev distance, position along the side), in pixels.
    fn chip_pos(&self, dx: i64, dy: i64) -> (f64, f64) {
        let rc = dx.abs().max(dy.abs()) as f64 / 2.0;
        let along = if dx.abs() >= dy.abs() { dy } else { dx } as f64 / 2.0;
        (rc, along)
    }

    fn spike(&self, b: usize) -> f64 {
        let u = |k: usize| unit_hash(k % SPIKES, 77);
        let h = 0.5 * u(b) + 0.25 * (u(b + SPIKES - 1) + u(b + 1));
        self.sf * (0.2 + 0.27 * h)
    }

    /// If this pixel holds data: its sort key (ignored for row/column order).
    fn slot(&self, x: usize, y: usize) -> Option<u64> {
        if let Some(t) = &self.three {
            return t.slot(x, y);
        }
        let (s, sf) = (self.s, self.sf);
        let p = y * s + x;
        let (dx, dy) = centred(x, y, s);
        let r = ((dx * dx + dy * dy) as f64).sqrt() / 2.0;
        match self.mode {
            Mode::Mosaic => {
                let t = (s / 14).max(8);
                let g = (t / 6).max(1);
                if !self.in_frame(x, y) {
                    return None;
                }
                let (lx, ly) = (x - self.m, y - self.m);
                let n = (s - 2 * self.m) / t;
                let (tx, ty) = (lx / t, ly / t);
                if tx >= n || ty >= n || lx % t < g || ly % t < g {
                    return None;
                }
                Some(cell_key((ty * n + tx) as u64, p))
            }
            Mode::Barcode => (self.id[x] == 1 && y as f64 >= sf * 0.12 && (y as f64) < sf * 0.76).then_some(0),
            Mode::Sunburst => {
                let core = sf * 0.07;
                (r >= core && r <= sf * 0.46 && fract(turn(dx, dy) * 28.0) < 0.62).then(|| radial_key(r, dx, dy))
            }
            Mode::Maze => {
                let mz = self.maze.as_ref()?;
                if x < self.m || y < self.m {
                    return None;
                }
                let (lx, ly) = (x - self.m, y - self.m);
                if lx >= mz.n * mz.cell || ly >= mz.n * mz.cell {
                    return None;
                }
                let (cx, cy, ix, iy) = (lx / mz.cell, ly / mz.cell, lx % mz.cell, ly % mz.cell);
                let c = cy * mz.n + cx;
                let o = if ix >= mz.wall && iy >= mz.wall {
                    mz.ord[c]
                } else if ix < mz.wall && iy >= mz.wall && cx > 0 && mz.right[c - 1] {
                    mz.ord[c].max(mz.ord[c - 1])
                } else if iy < mz.wall && ix >= mz.wall && cy > 0 && mz.down[c - mz.n] {
                    mz.ord[c].max(mz.ord[c - mz.n])
                } else {
                    return None;
                };
                Some(cell_key(o as u64, p))
            }
            Mode::Mandala => {
                let big = sf * 0.46;
                let t = turn(dx, dy);
                let edge = big * (0.6 + 0.4 * tri(t * 16.0));
                if r > edge || r < big * 0.05 {
                    return None;
                }
                if (r - big * 0.25).abs() < 1.2 || (r - big * 0.45).abs() < 1.2 {
                    return None;
                }
                if r > big * 0.5 && (fract(t * 16.0) - 0.5).abs() * (r * TAU / 16.0) < 0.8 {
                    return None;
                }
                Some(radial_key(r, dx, dy))
            }
            Mode::Topography => {
                if !self.in_frame(x, y) {
                    return None;
                }
                let v = (self.height(x, y) + 2.0) * 3.0;
                (fract(v) >= 0.1 && (v.floor() as i64).rem_euclid(3) != 0).then_some(0)
            }
            Mode::Terminal => {
                let (h, pitch) = (self.a[0] as usize, self.a[1] as usize);
                if y < self.m {
                    return None;
                }
                let li = (y - self.m) / pitch;
                ((y - self.m) % pitch < h && li < self.lines.len() && self.lines[li][x]).then_some(0)
            }
            Mode::Waveform => {
                (self.in_frame(x, y) && (x - self.m) % 3 != 2 && (y as f64 + 0.5 - sf / 2.0).abs() <= self.a[x]).then_some(0)
            }
            Mode::Spectrum => {
                let bar = self.id[x];
                if bar == u32::MAX {
                    return None;
                }
                let seg = (s / 64).max(3);
                let bottom = (sf * 0.88) as usize;
                let top = self.a[bar as usize];
                if (y as f64) < top || y >= bottom || (bottom - 1 - y) % seg == seg - 1 {
                    return None;
                }
                Some((bar as u64) << 40 | ((s - y) as u64) << 20 | x as u64)
            }
            Mode::Circuit => {
                if !self.in_frame(x, y) {
                    return None;
                }
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                for (x0, y0, x1, y1) in self.chips() {
                    if px >= x0 && px < x1 && py >= y0 && py < y1 {
                        let b = (sf / 120.0).max(2.0);
                        return (px >= x0 + b && px < x1 - b && py >= y0 + b && py < y1 - b).then_some(0);
                    }
                }
                let (pitch, hw, pr, n) = self.circuit_grid();
                let (fx, fy) = (x as i64 - self.m as i64, y as i64 - self.m as i64);
                let (i, j) = ((fx + pitch / 2) / pitch, (fy + pitch / 2) / pitch);
                let (ox, oy) = (fx - i * pitch, fy - j * pitch);
                if ox.abs() <= pr && oy.abs() <= pr && self.node_active(i, j, n) {
                    return Some(0);
                }
                if oy.abs() <= hw && self.wire(fx.div_euclid(pitch), j, n, true) {
                    return Some(0);
                }
                if ox.abs() <= hw && self.wire(i, fy.div_euclid(pitch), n, false) {
                    return Some(0);
                }
                None
            }
            Mode::Tartan => (self.on[x] || self.on[y]).then_some(0),
            Mode::Spiral => {
                let arm = (sf * 0.055).max(6.0);
                let ph = r / arm - 2.0 * turn(dx, dy);
                (r >= sf * 0.03 && r <= sf * 0.46 && fract(ph) < 0.6).then(|| radial_key(r, dx, dy))
            }
            Mode::Honeycomb => {
                let (q, rr, cx, cy, d) = self.hex_cell(x, y);
                let gap = (1.2 / (sf / 24.0).max(5.0)).max(0.12);
                if cx * cx + cy * cy > (sf * 0.44) * (sf * 0.44) || d > 1.0 - gap {
                    return None;
                }
                let ring = ((q.abs() + rr.abs() + (q + rr).abs()) / 2) as u64;
                let ang = (turn((cx * 16.0) as i64, (cy * 16.0) as i64) * 65535.0) as u64;
                Some(cell_key(ring << 16 | ang, p))
            }
            Mode::Glass => {
                if r > sf * 0.46 {
                    return None;
                }
                let (pane, edge) = self.pane(x, y);
                (edge > (sf / 144.0).max(1.0)).then(|| cell_key(pane, p))
            }
            Mode::Skyline => (self.id[x] != u32::MAX && y as f64 >= self.a[x] && (y as f64) < sf * 0.86).then_some(0),
            Mode::Bubbles => {
                let (i, d, br, _, _) = self.bubble(x, y)?;
                (d < br - 1.5).then(|| cell_key(i as u64, p))
            }
            Mode::Burst => {
                let t = turn(dx, dy);
                let b = (t * SPIKES as f64) as usize % SPIKES;
                (r >= sf * 0.07 && r <= self.spike(b) && fract(t * SPIKES as f64) < 0.62).then(|| radial_key(r, dx, dy))
            }
            Mode::Tunnel => {
                let period = (sf / 36.0).max(5.0);
                let k = (r / period).floor();
                let dashes = 6.0 + 6.0 * k;
                let ok = fract(r / period) < 0.6 && fract(turn(dx, dy) * dashes + k * 0.37) < 0.7 && r >= sf * 0.06 && r <= sf * 0.47;
                ok.then(|| radial_key(r, dx, dy))
            }
            Mode::Radar => {
                let big = sf * 0.44;
                if r > big {
                    return None;
                }
                let ring = big / 5.0;
                let on_line = (r > 2.0 && r - (r / ring).floor() * ring < 1.0) || dx.abs() <= 1 || dy.abs() <= 1 || (dx.abs() - dy.abs()).abs() <= 1;
                (!on_line).then(|| radial_key(r, dx, dy))
            }
            Mode::Scope if !self.legacy => self.scope_channel(x, y).map(|_| 0),
            Mode::Scope => {
                if !self.in_frame(x, y) {
                    return None;
                }
                let yc = y as f64 + 0.5;
                let t = sf * 0.042;
                ((yc - self.a[x]).abs() <= t || (yc - self.b[x]).abs() <= t || (yc - self.c[x]).abs() <= t).then_some(0)
            }
            Mode::Chip => {
                let (rc, along) = self.chip_pos(dx, dy);
                let die = sf * 0.26;
                let key = || ((rc * 64.0) as u64) << 24 | (turn(dx, dy) * (1u64 << 24) as f64) as u64;
                if rc <= die {
                    return Some(key());
                }
                let gap = (sf * 0.012).max(2.0);
                let pp = (sf / 30.0).max(4.0);
                let pin = fract((along + 10_000.0 * pp) / pp) < 0.55 && along.abs() < die - pp * 0.5;
                (rc >= die + gap && rc <= die + sf * 0.12 && pin).then(key)
            }
            _ => None,
        }
    }

    /// What a pixel that holds no data shows. `unused`: it could hold data
    /// but the file ended before it.
    fn decoration(&self, x: usize, y: usize, unused: bool) -> u8 {
        if let Some(t) = &self.three {
            return t.decoration(x, y, unused);
        }
        let (s, sf) = (self.s, self.sf);
        let (dx, dy) = centred(x, y, s);
        let r = ((dx * dx + dy * dy) as f64).sqrt() / 2.0;
        if unused {
            if self.mode == Mode::Scope && !self.legacy {
                return SCOPE_GHOST + self.scope_channel(x, y).unwrap_or(0) as u8;
            }
            return if self.mode == Mode::Sunburst { GLOW_C } else { GHOST };
        }
        let near_frame = |pad: usize| x + pad >= self.m && y + pad >= self.m && x < s - self.m + pad && y < s - self.m + pad;
        match self.mode {
            Mode::Mosaic => {
                if self.in_frame(x, y) {
                    LINE
                } else if near_frame(3) {
                    LINE2
                } else {
                    BG
                }
            }
            Mode::Barcode => {
                let yf = y as f64;
                if self.id[x] == 2 && yf >= sf * 0.12 && yf < sf * 0.82 {
                    return DARK;
                }
                let cw = (s / 60).max(2);
                let digits = yf >= sf * 0.85 && yf < sf * 0.9 && x >= self.m + 4 * cw && x + 4 * cw < s - self.m;
                if digits && (x - self.m) % cw < cw * 2 / 3 && hash((x - self.m) / cw, 5) % 4 != 0 {
                    return LINE2;
                }
                BG
            }
            Mode::Sunburst => {
                let core = sf * 0.07;
                if r < core * 0.75 {
                    ACC[0]
                } else if r < core {
                    GLOW_A
                } else if r <= sf * 0.46 {
                    BG2
                } else if r <= sf * 0.475 {
                    LINE2
                } else {
                    BG
                }
            }
            Mode::Maze => {
                let Some(mz) = self.maze.as_ref() else { return BG };
                let span = mz.n * mz.cell + mz.wall;
                if x >= self.m && y >= self.m && x < self.m + span && y < self.m + span {
                    let (lx, ly) = (x - self.m, y - self.m);
                    // Entrance and exit.
                    if (lx < mz.cell && ly < mz.wall) || (lx + mz.cell >= span && ly + mz.wall >= span) {
                        return ACC[0];
                    }
                    LINE
                } else {
                    BG
                }
            }
            Mode::Mandala => {
                let big = sf * 0.46;
                let t = turn(dx, dy);
                let edge = big * (0.6 + 0.4 * tri(t * 16.0));
                if r < big * 0.05 {
                    return if r < big * 0.03 { LIGHT } else { ACC[0] };
                }
                if r <= edge {
                    return LINE2;
                }
                if r <= edge + 2.5 {
                    return GLOW_B;
                }
                if r >= sf * 0.475 && r <= sf * 0.488 && fract(t * 96.0) < 0.45 {
                    return LINE;
                }
                BG
            }
            Mode::Topography => {
                if !self.in_frame(x, y) {
                    return if near_frame(2) { DARK } else { BG };
                }
                let v = (self.height(x, y) + 2.0) * 3.0;
                if fract(v) < 0.1 {
                    if (v.floor() as i64).rem_euclid(3) == 0 {
                        DARK
                    } else {
                        LINE
                    }
                } else {
                    BG2
                }
            }
            Mode::Terminal => {
                let (h, pitch, cw) = (self.a[0] as usize, self.a[1] as usize, self.a[2] as usize);
                if y < self.m {
                    // A title bar with three coloured buttons.
                    let btn = (self.m / 3).max(1);
                    if y >= self.m / 3 && y < self.m / 3 + btn && x >= self.m && x < self.m + 6 * btn && (x - self.m) % (2 * btn) < btn {
                        return ACC[((x - self.m) / (2 * btn)) % 4];
                    }
                    return BG2;
                }
                let li = (y - self.m) / pitch;
                if (y - self.m) % pitch < h && li < self.lines.len() && x >= self.m && x < self.m + 4 * cw {
                    let digit = (x - self.m) / cw;
                    let shown = digit + (li + 1).to_string().len() >= 4;
                    if shown && (x - self.m) % cw < cw * 2 / 3 {
                        return LINE2;
                    }
                }
                if x == self.m + 5 * cw {
                    return LINE;
                }
                BG
            }
            Mode::Waveform => {
                let yc = y as f64 + 0.5 - sf / 2.0;
                if yc.abs() < 0.6 {
                    LINE
                } else if y % (s / 8).max(1) == 0 && self.in_frame(x, y) {
                    BG2
                } else {
                    BG
                }
            }
            Mode::Spectrum => {
                let bottom = (sf * 0.88) as usize;
                let seg = (s / 64).max(3);
                let bar = self.id[x];
                if bar != u32::MAX {
                    let top = self.a[bar as usize];
                    let yf = y as f64;
                    if yf >= top - seg as f64 * 1.6 && yf < top - seg as f64 * 0.9 {
                        return LINE2;
                    }
                    if yf >= top && y < bottom {
                        return BG;
                    }
                }
                if y > bottom && y <= bottom + 2 && x >= self.m && x < s - self.m {
                    return LINE;
                }
                if y < bottom && (bottom - y) % (seg * 4) == 0 && x >= self.m && x < s - self.m {
                    return BG2;
                }
                BG
            }
            Mode::Circuit => {
                if !self.in_frame(x, y) {
                    return BG2;
                }
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let (pitch, hw, _, _) = self.circuit_grid();
                let len = (sf / 50.0).max(2.0);
                let pin_step = (pitch / 2).max(2);
                for (x0, y0, x1, y1) in self.chips() {
                    if px >= x0 && px < x1 && py >= y0 && py < y1 {
                        return DARK;
                    }
                    // Gold pins along each chip's edges.
                    let near = px >= x0 - len && px < x1 + len && py >= y0 - len && py < y1 + len;
                    if near {
                        let on_v = (x as i64 - x0 as i64).rem_euclid(pin_step) <= hw / 2;
                        let on_h = (y as i64 - y0 as i64).rem_euclid(pin_step) <= hw / 2;
                        if (py < y0 || py >= y1) && on_v && px >= x0 + 2.0 && px < x1 - 2.0 {
                            return LIGHT;
                        }
                        if (px < x0 || px >= x1) && on_h && py >= y0 + 2.0 && py < y1 - 2.0 {
                            return LIGHT;
                        }
                    }
                }
                let fx = x as i64 - self.m as i64;
                let fy = y as i64 - self.m as i64;
                let (ox, oy) = ((fx + pitch / 2).rem_euclid(pitch) - pitch / 2, (fy + pitch / 2).rem_euclid(pitch) - pitch / 2);
                if ox.abs() <= 1 && oy.abs() <= 1 {
                    return LINE2;
                }
                if ox.abs() <= hw + 2 && oy.abs() <= hw + 2 {
                    return LINE;
                }
                BG
            }
            Mode::Tartan => {
                if (x + y) % 4 < 2 {
                    BG
                } else {
                    BG2
                }
            }
            Mode::Spiral => {
                if r < sf * 0.03 {
                    LIGHT
                } else if r <= sf * 0.46 {
                    BG2
                } else if r <= sf * 0.468 {
                    LINE
                } else {
                    BG
                }
            }
            Mode::Honeycomb => {
                let (_, _, cx, cy, d) = self.hex_cell(x, y);
                if cx * cx + cy * cy <= (sf * 0.44) * (sf * 0.44) {
                    DARK
                } else if d < 0.8 {
                    BG2
                } else {
                    BG
                }
            }
            Mode::Glass => {
                if r <= sf * 0.46 {
                    DARK
                } else if r <= sf * 0.48 {
                    LINE2
                } else if r <= sf * 0.485 {
                    DARK
                } else {
                    BG
                }
            }
            Mode::Skyline => {
                let yf = y as f64;
                let ground = sf * 0.86;
                if yf >= ground {
                    return if (y - ground as usize) % 6 == 0 && self.id[x] != u32::MAX { LINE2 } else { DARK };
                }
                let id = self.id[x];
                if id != u32::MAX && id % 3 == 0 {
                    // An antenna on every third building.
                    let first = self.id.iter().position(|v| *v == id).unwrap_or(x);
                    let last = self.id.iter().rposition(|v| *v == id).unwrap_or(x);
                    if x == (first + last) / 2 && yf >= self.a[x] - sf * 0.05 {
                        return LINE;
                    }
                }
                let (mx, my, mr) = (sf * 0.78, sf * 0.2, sf * 0.06);
                if (x as f64 - mx) * (x as f64 - mx) + (yf - my) * (yf - my) <= mr * mr {
                    return LIGHT;
                }
                if hash(x, y) % 900 == 0 && yf < ground * 0.6 {
                    return STAR;
                }
                match (yf / ground * 6.0) as usize {
                    0..=2 => BG,
                    3 | 4 => BG2,
                    _ => GLOW_C,
                }
            }
            Mode::Bubbles => {
                if let Some((_, d, br, ddx, ddy)) = self.bubble(x, y) {
                    if d <= br + 1.0 {
                        return if ddx + ddy < -br * 0.6 { LIGHT } else { GLOW_A };
                    }
                    if d <= br + 2.5 {
                        return GLOW_C;
                    }
                }
                BG
            }
            Mode::Burst => {
                let core = sf * 0.07;
                if r < core * 0.7 {
                    return LIGHT;
                }
                if r < core {
                    return GLOW_A;
                }
                let t = turn(dx, dy);
                let b = (t * SPIKES as f64) as usize % SPIKES;
                let len = self.spike(b);
                if fract(t * SPIKES as f64) < 0.62 && r > len + 2.0 && r < len + 2.0 + (sf * 0.012).max(2.0) {
                    return ACC[b % 4];
                }
                BG
            }
            Mode::Tunnel => {
                if r < sf * 0.06 {
                    DARK
                } else if r > sf * 0.47 && r < sf * 0.48 {
                    LINE
                } else {
                    BG
                }
            }
            Mode::Radar => {
                let big = sf * 0.44;
                if r <= big {
                    return LINE;
                }
                if r <= big + 3.0 {
                    return LINE2;
                }
                if r > big + 6.0 && r < big + 6.0 + sf * 0.025 && fract(turn(dx, dy) * 72.0) < 0.2 {
                    return LINE2;
                }
                BG
            }
            Mode::Scope if !self.legacy => self.scope_decoration(x, y),
            Mode::Scope => {
                if !self.in_frame(x, y) {
                    return BG2;
                }
                let div = ((s - 2 * self.m) / 10).max(2);
                let (lx, ly) = (x - self.m, y - self.m);
                if lx % div == 0 || ly % div == 0 {
                    return LINE;
                }
                let mid = s / 2;
                let tick = (div / 5).max(1);
                if (y.abs_diff(mid) <= 2 && lx % tick == 0) || (x.abs_diff(mid) <= 2 && ly % tick == 0) {
                    return LINE2;
                }
                BG
            }
            Mode::Chip => {
                let (rc, along) = self.chip_pos(dx, dy);
                let die = sf * 0.26;
                if rc <= die + (sf * 0.012).max(2.0) {
                    return LINE2;
                }
                let pp = (sf / 30.0).max(4.0);
                if rc > die + sf * 0.12 && fract((along + 10_000.0 * pp) / pp) < 0.22 && along.abs() < die - pp * 0.5 {
                    return LINE;
                }
                if x % 16 == 0 && y % 16 == 0 {
                    return BG2;
                }
                BG
            }
            _ => BG,
        }
    }

    /// The path the data follows: pixel positions (y * s + x) in order.
    fn path(&self) -> Vec<u32> {
        let s = self.s;
        match order(self.mode) {
            Order::Rows => (0..s * s).filter(|&p| self.slot(p % s, p / s).is_some()).map(|p| p as u32).collect(),
            Order::Cols => {
                let mut out = Vec::new();
                for x in 0..s {
                    for y in 0..s {
                        if self.slot(x, y).is_some() {
                            out.push((y * s + x) as u32);
                        }
                    }
                }
                out
            }
            Order::Keyed => {
                let mut keyed: Vec<(u64, u32)> = Vec::new();
                for y in 0..s {
                    for x in 0..s {
                        if let Some(k) = self.slot(x, y) {
                            keyed.push((k, (y * s + x) as u32));
                        }
                    }
                }
                keyed.sort_unstable();
                keyed.into_iter().map(|(_, p)| p).collect()
            }
        }
    }

    fn capacity(&self) -> usize {
        let s = self.s;
        (0..s * s).filter(|&p| self.slot(p % s, p / s).is_some()).count()
    }

    /// Oscilloscope: which channel's trace a pixel is on, if any.
    fn scope_channel(&self, x: usize, y: usize) -> Option<usize> {
        let (x0, y0, x1, y1) = scope_screen(self.sf, self.strip);
        let (xf, yc) = (x as f64 + 0.5, y as f64 + 0.5);
        if xf < x0 || xf >= x1 || yc < y0 || yc >= y1 {
            return None;
        }
        (0..4).find(|&k| {
            let (cy, half) = self.traces[x][k];
            (yc - cy).abs() <= half
        })
    }

    /// Oscilloscope: a thin case, the screen and its measuring grid.
    fn scope_decoration(&self, x: usize, y: usize) -> u8 {
        let sf = self.sf;
        let (x0, y0, x1, y1) = scope_screen(sf, self.strip);
        let (xf, yf) = (x as f64 + 0.5, y as f64 + 0.5);
        let inside = xf >= x0 && xf < x1 && yf >= y0 && yf < y1;
        if !inside {
            // A thin bright rim around the screen, then the case.
            let rim = (sf * 0.004).max(1.5);
            if xf >= x0 - rim && xf < x1 + rim && yf >= y0 - rim && yf < y1 + rim {
                return LIGHT;
            }
            return BG2;
        }
        let (w, h) = (x1 - x0, y1 - y0);
        // The trigger mark on the left edge, at channel 1's level.
        let c0 = y0 + h * 0.24;
        let tx = xf - x0;
        if tx < sf * 0.018 && (yf - c0).abs() < sf * 0.018 - tx {
            return SCOPE_MARK;
        }
        // The grid: 10 x 8 divisions, centre axes with fine ticks.
        let (gx, gy) = ((xf - x0) / (w / 10.0), (yf - y0) / (h / 8.0));
        let line = (sf * 0.0012).max(0.6);
        let on = |g: f64, span: f64| {
            let f = g - g.round();
            (f * span).abs() < line
        };
        let (cx, cy) = (x0 + w / 2.0, y0 + h / 2.0);
        let tick = (sf * 0.006).max(2.0);
        if (yf - cy).abs() < line + 0.1 || (xf - cx).abs() < line + 0.1 {
            return LINE2;
        }
        if ((yf - cy).abs() < tick && on(gx * 5.0, w / 50.0)) || ((xf - cx).abs() < tick && on(gy * 5.0, h / 40.0)) {
            return LINE2;
        }
        if on(gx, w / 10.0) || on(gy, h / 8.0) {
            return LINE;
        }
        BG
    }

    /// The palette offset of a data pixel (each oscilloscope channel has its own shades).
    fn data_base(&self, x: usize, y: usize) -> u8 {
        if let Some(t) = &self.three {
            return t.base(x, y);
        }
        if self.mode == Mode::Scope && !self.legacy {
            SCOPE_BASE[self.scope_channel(x, y).unwrap_or(0)]
        } else {
            0
        }
    }

    fn paint(&self, order: &[u32], symbols: usize, value: impl Fn(usize) -> u8) -> Vec<u8> {
        let s = self.s;
        let symbols = symbols.min(order.len());
        let mut unused = vec![false; s * s];
        for &p in &order[symbols..] {
            unused[p as usize] = true;
        }
        let mut img = vec![0u8; s * s];
        for y in 0..s {
            for x in 0..s {
                img[y * s + x] = self.decoration(x, y, unused[y * s + x]);
            }
        }
        for (i, &p) in order[..symbols].iter().enumerate() {
            img[p as usize] = value(i) + self.data_base(p as usize % s, p as usize / s);
        }
        img
    }
}

/// The oscilloscope's screen inside its case: (x0, y0, x1, y1). `strip`
/// is the v1.24.0-v1.24.4 layout that left room for controls underneath.
fn scope_screen(sf: f64, strip: bool) -> (f64, f64, f64, f64) {
    if strip {
        (sf * 0.05, sf * 0.05, sf * 0.95, sf * 0.85)
    } else {
        (sf * 0.03, sf * 0.03, sf * 0.97, sf * 0.97)
    }
}

/// Rows where the picture changes character, so the PNG can start a fresh
/// compression block there (only the oscilloscope's channel bands so far).
pub fn block_rows(mode: Mode, w: usize, h: usize) -> Vec<usize> {
    if mode != Mode::Scope || w != h || w < 64 {
        return Vec::new();
    }
    let (_, y0, _, y1) = scope_screen(w as f64, false);
    let sh = y1 - y0;
    [0.0, 0.385, 0.563, 0.775, 1.0].iter().map(|f| (y0 + sh * f).round() as usize).collect()
}

/// Smallest square (side in steps of 64) holding `symbols` pieces.
fn side_for(mode: Mode, symbols: usize) -> usize {
    let frac = match mode {
        Mode::Scope => 0.16,
        Mode::WaveMesh | Mode::BinaryShapes => 0.1,
        Mode::DotBloom => 0.2,
        Mode::LilyGold => 0.12,
        Mode::LilyLine => 0.1,
        Mode::Burst | Mode::Tunnel => 0.24,
        Mode::Circuit | Mode::Terminal | Mode::Skyline | Mode::Waveform => 0.3,
        Mode::Mosaic | Mode::Radar | Mode::Topography => 0.55,
        _ => 0.4,
    };
    let fits = |s: usize| Ctx::new(mode, s).capacity() >= symbols;
    let mut s = ((symbols as f64 / frac).sqrt() as usize).div_ceil(64).max(1) * 64;
    if fits(s) {
        while s > 64 && fits(s - 64) {
            s -= 64;
        }
    } else {
        while !fits(s) {
            s += 64;
        }
    }
    s
}

/// Lay `data` out: (side, one palette index per pixel).
pub fn layout(mode: Mode, data: &[u8]) -> (usize, Vec<u8>) {
    let symbols = data.len() * 2;
    let s = side_for(mode, symbols);
    let ctx = Ctx::new(mode, s);
    let order = ctx.path();
    (s, ctx.paint(&order, symbols, |i| if i % 2 == 0 { data[i / 2] >> 4 } else { data[i / 2] & 15 }))
}

/// Read the data back.
pub fn extract(mode: Mode, s: usize, img: &[u8]) -> Vec<u8> {
    let read = |order: Vec<u32>| {
        let mut out = Vec::with_capacity(order.len() / 2);
        for pair in order.chunks(2) {
            let hi = img.get(pair[0] as usize).copied().unwrap_or(0) & 15;
            let lo = pair.get(1).and_then(|&p| img.get(p as usize)).copied().unwrap_or(0) & 15;
            out.push((hi << 4) | lo);
        }
        out
    };
    let out = read(Ctx::new(mode, s).path());
    if mode == Mode::WaveMesh && !out.starts_with(crate::dataprint::MAGIC) && !crate::seal::is_sealed(&out) {
        // A Wave mesh picture from v1.26.0 (dashed outer lines).
        return read(Ctx::new_with(mode, s, 1).path());
    }
    if mode == Mode::Scope && !out.starts_with(crate::dataprint::MAGIC) && !crate::seal::is_sealed(&out) {
        // An oscilloscope picture from v1.24.0-v1.24.4, or from before v1.24.
        let strip = read(Ctx::new_with(mode, s, 1).path());
        if strip.starts_with(crate::dataprint::MAGIC) {
            return strip;
        }
        return read(Ctx::new_with(mode, s, 0).path());
    }
    out
}

/// A small sample for the gallery.
pub fn sample(mode: Mode, bytes: &[u8], size: usize) -> Vec<u8> {
    let ctx = Ctx::new(mode, size);
    let order = ctx.path();
    let symbols = order.len() * 9 / 10;
    ctx.paint(&order, symbols, |i| {
        let b = bytes[(i / 2) % bytes.len()].rotate_left((i / (2 * bytes.len())) as u32);
        if i % 2 == 0 {
            b >> 4
        } else {
            b & 15
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture laid out with layout generation `gen` reads back through `extract`.
    fn round_trip(mode: Mode, s: usize, gen: u8) {
        let mut data = crate::dataprint::MAGIC.to_vec();
        let mut v = 7u32;
        while data.len() < 3000 {
            v = v.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            data.push((v >> 16) as u8);
        }
        let ctx = Ctx::new_with(mode, s, gen);
        let order = ctx.path();
        assert!(order.len() >= data.len() * 2, "picture too small for the test");
        let img = ctx.paint(&order, data.len() * 2, |i| if i % 2 == 0 { data[i / 2] >> 4 } else { data[i / 2] & 15 });
        let out = extract(mode, s, &img);
        assert_eq!(&out[..data.len()], &data[..]);
    }

    #[test]
    fn wave_mesh_old_and_new() {
        round_trip(Mode::WaveMesh, 512, 2);
        round_trip(Mode::WaveMesh, 512, 1);
    }

    #[test]
    fn scope_all_layouts() {
        round_trip(Mode::Scope, 512, 2);
        round_trip(Mode::Scope, 512, 1);
        round_trip(Mode::Scope, 512, 0);
    }
}
