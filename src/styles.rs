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

//! Visual styles. "Classic" is the round emblem drawn in `render.rs`; the
//! others are drawn here. Every style spells out the whole hash in some
//! visible way (bars, tiles, rungs, ticks…), so two different hashes can
//! never give the same picture in any style.
//!
//! Coordinates: x, y in -1..1 across the square picture, y pointing down.

use crate::render::{hsv, mix, palette_at, scale, smooth, Params, BASE_COLORS};
use crate::styles2 as s2;
use crate::styles3 as s3;
use crate::styles4 as s4;
use crate::styles5 as s5;
use crate::styles6 as s6;
use crate::styles7 as s7;
use crate::styles8 as s8;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Style {
    #[default]
    Classic,
    Helix,
    Mosaic,
    Barcode,
    Constellation,
    Rings,
    Sunburst,
    Maze,
    Mandala,
    Pixel,
    Topography,
    Binary,
    Scatter,
    Bubbles,
    Heatmap,
    Waveform,
    Circuit,
    Tartan,
    Spiral,
    Honeycomb,
    StainedGlass,
    Skyline,
    ParticleSphere,
    ParticleWave,
    Radar,
    Burst,
    RippleDots,
    CyberEye,
    Vortex,
    Contours,
    Confetti,
    Orbits,
    BinaryPrint,
    FingerprintCard,
    PixelCloud,
    QrCode,
    HalftoneHelix,
    DashTunnel,
    ColorBurst,
    AnalyticsRing,
    WaveMesh,
    BinaryShapes,
    DotBloom,
    LilyGold,
    LilyLine,
    // Painted lily designs to choose from (not in the gallery yet).
    LilyBouquet,
    LilySatin,
    LilyStar,
}

impl Style {
    /// Painted lily designs to choose from; reachable by name, not shown in the gallery.
    pub const LILIES: [Style; 3] = [Style::LilyBouquet, Style::LilySatin, Style::LilyStar];

    pub const ALL: [Style; 45] = [
        Style::Classic,
        Style::Helix,
        Style::Mosaic,
        Style::Barcode,
        Style::Constellation,
        Style::Rings,
        Style::Sunburst,
        Style::Maze,
        Style::Mandala,
        Style::Pixel,
        Style::Topography,
        Style::Binary,
        Style::Scatter,
        Style::Bubbles,
        Style::Heatmap,
        Style::Waveform,
        Style::Circuit,
        Style::Tartan,
        Style::Spiral,
        Style::Honeycomb,
        Style::StainedGlass,
        Style::Skyline,
        Style::ParticleSphere,
        Style::ParticleWave,
        Style::Radar,
        Style::Burst,
        Style::RippleDots,
        Style::CyberEye,
        Style::Vortex,
        Style::Contours,
        Style::Confetti,
        Style::Orbits,
        Style::BinaryPrint,
        Style::FingerprintCard,
        Style::PixelCloud,
        Style::QrCode,
        Style::HalftoneHelix,
        Style::DashTunnel,
        Style::ColorBurst,
        Style::AnalyticsRing,
        Style::WaveMesh,
        Style::BinaryShapes,
        Style::DotBloom,
        Style::LilyGold,
        Style::LilyLine,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Style::Classic => "Classic",
            Style::Helix => "Helix",
            Style::Mosaic => "Mosaic",
            Style::Barcode => "Barcode",
            Style::Constellation => "Constellation",
            Style::Rings => "Tree rings",
            Style::Sunburst => "Sunburst",
            Style::Maze => "Maze",
            Style::Mandala => "Mandala",
            Style::Pixel => "Pixel",
            Style::Topography => "Topography",
            Style::Binary => "Binary",
            Style::Scatter => "Scatter",
            Style::Bubbles => "Bubbles",
            Style::Heatmap => "Heatmap",
            Style::Waveform => "Waveform",
            Style::Circuit => "Circuit",
            Style::Tartan => "Tartan",
            Style::Spiral => "Spiral",
            Style::Honeycomb => "Honeycomb",
            Style::StainedGlass => "Stained glass",
            Style::Skyline => "Skyline",
            Style::ParticleSphere => "Particle sphere",
            Style::ParticleWave => "Particle wave",
            Style::Radar => "Radar",
            Style::Burst => "Burst",
            Style::RippleDots => "Ripple dots",
            Style::CyberEye => "Cyber eye",
            Style::Vortex => "Vortex",
            Style::Contours => "Contours",
            Style::Confetti => "Confetti",
            Style::Orbits => "Orbits",
            Style::BinaryPrint => "Binary print",
            Style::FingerprintCard => "Fingerprint card",
            Style::PixelCloud => "Pixel cloud",
            Style::QrCode => "QR code",
            Style::HalftoneHelix => "Halftone helix",
            Style::DashTunnel => "Dash tunnel",
            Style::ColorBurst => "Color burst",
            Style::AnalyticsRing => "Analytics ring",
            Style::WaveMesh => "Wave mesh",
            Style::BinaryShapes => "Binary shapes",
            Style::DotBloom => "Dot bloom",
            Style::LilyGold => "Gold lily",
            Style::LilyLine => "Line lily",
            Style::LilyBouquet => "Lily bouquet",
            Style::LilySatin => "Satin lily",
            Style::LilyStar => "Star lily",
        }
    }

    /// Short name for files and the command line.
    pub fn id(self) -> &'static str {
        match self {
            Style::Classic => "classic",
            Style::Helix => "helix",
            Style::Mosaic => "mosaic",
            Style::Barcode => "barcode",
            Style::Constellation => "constellation",
            Style::Rings => "rings",
            Style::Sunburst => "sunburst",
            Style::Maze => "maze",
            Style::Mandala => "mandala",
            Style::Pixel => "pixel",
            Style::Topography => "topography",
            Style::Binary => "binary",
            Style::Scatter => "scatter",
            Style::Bubbles => "bubbles",
            Style::Heatmap => "heatmap",
            Style::Waveform => "waveform",
            Style::Circuit => "circuit",
            Style::Tartan => "tartan",
            Style::Spiral => "spiral",
            Style::Honeycomb => "honeycomb",
            Style::StainedGlass => "stained-glass",
            Style::Skyline => "skyline",
            Style::ParticleSphere => "particle-sphere",
            Style::ParticleWave => "particle-wave",
            Style::Radar => "radar",
            Style::Burst => "burst",
            Style::RippleDots => "ripple-dots",
            Style::CyberEye => "cyber-eye",
            Style::Vortex => "vortex",
            Style::Contours => "contours",
            Style::Confetti => "confetti",
            Style::Orbits => "orbits",
            Style::BinaryPrint => "binary-print",
            Style::FingerprintCard => "fingerprint-card",
            Style::PixelCloud => "pixel-cloud",
            Style::QrCode => "qr-code",
            Style::HalftoneHelix => "halftone-helix",
            Style::DashTunnel => "dash-tunnel",
            Style::ColorBurst => "color-burst",
            Style::AnalyticsRing => "analytics-ring",
            Style::WaveMesh => "wave-mesh",
            Style::BinaryShapes => "binary-shapes",
            Style::DotBloom => "dot-bloom",
            Style::LilyGold => "lily-gold",
            Style::LilyLine => "lily-line",
            Style::LilyBouquet => "lily-bouquet",
            Style::LilySatin => "lily-satin",
            Style::LilyStar => "lily-star",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Style::Classic => "The round DNA emblem: bit and base rings around a fingerprint whorl.",
            Style::Helix => "Double helices whose coloured rungs are the DNA bases of the hash.",
            Style::Mosaic => "A round tile mosaic: its pattern, centre and colours come from the hash, its shading from the content, with the DNA bases in the outer rings.",
            Style::Barcode => "One bar per bit of the hash; tall bars rise with the content's texture.",
            Style::Constellation => "Each byte of the hash is a star in a night sky, joined in order.",
            Style::Rings => "Tree rings whose widths come from the hash bytes, with a bark of bits.",
            Style::Sunburst => "A burst of rays, one per DNA base, reaching out with the content.",
            Style::Maze => "A neon maze of curved tiles, one tile per DNA base.",
            Style::Mandala => "A symmetric mandala shaped by the hash, ringed with its DNA bases.",
            Style::Pixel => "Isometric pixel blocks: one column for every 4 bits of the hash, as tall as their value.",
            Style::Topography => "A contour map of hills placed by the hash, framed by its bits.",
            Style::Binary => "Glowing 0s and 1s spelling the hash, in rows as long as the content is busy.",
            Style::Scatter => "A chart whose trend line follows the content, with the hash as points and a rug of its bits.",
            Style::Bubbles => "One bubble per hash byte, sized by it and packed together; beads show its 8 bits.",
            Style::Heatmap => "A heat-map grid: one cell per DNA base, warmed by the content.",
            Style::Waveform => "A sound-wave of the content, with every bit of the hash as dots below.",
            Style::Circuit => "A circuit board: chip size, pins on each side, track fan-out, endings and parts all come from the hash; its bits light the die.",
            Style::Tartan => "A woven tartan: one stripe per hash byte, in colour and width.",
            Style::Spiral => "A sunflower spiral of dots, one per DNA base.",
            Style::Honeycomb => "A honeycomb of hexagons, one per DNA base.",
            Style::StainedGlass => "A stained-glass window: each pane is placed by the hash bytes.",
            Style::Skyline => "A night city: building heights from the hash bytes, lit windows from its bits.",
            Style::ParticleSphere => "A glowing sphere of dots with a dusty rim; bigger dots are the 1 bits of the hash.",
            Style::ParticleWave => "Rows of glowing dots twisted into a wave; bigger dots are the 1 bits of the hash.",
            Style::Radar => "A polar data chart: a wave of the content, soft blobs and a ring of the hash bits.",
            Style::Burst => "Radial spikes, one per bit; the 1s reach further and end in a glowing tip.",
            Style::RippleDots => "Wavy rings of coloured dots; bigger dots are the 1 bits of the hash.",
            Style::CyberEye => "A digital eye: circuit lines in the iris and the hash in binary around it.",
            Style::Vortex => "A swirling ring of strands, with one dash outside for every 1 bit.",
            Style::Contours => "Wavy coloured outlines from the hash bytes, with a barcode of its bits.",
            Style::Confetti => "Scattered rectangles: lit for a 1 bit, dark for a 0.",
            Style::Orbits => "A golden cluster with orbits of nodes: white for a 1 bit, gold for a 0.",
            Style::BinaryPrint => "A fingerprint made of dashed ridges, surrounded by the hash in binary.",
            Style::FingerprintCard => "One inked fingerprint (whorl, loop, double loop or arch) with its own core, ridge flow and minutiae, and a barcode of the bits.",
            Style::PixelCloud => "An oval of coloured tiles; tile sizes spell the DNA bases of the hash.",
            Style::QrCode => "A real, scannable QR code holding the hash type and the full hash, with round modules and the app's icon in the middle.",
            Style::HalftoneHelix => "Rings of ink dots with a DNA helix running through them; bigger dots are the 1 bits.",
            Style::DashTunnel => "A tunnel of glowing dashes split by dark veins; bright dashes are the 1 bits.",
            Style::ColorBurst => "Spikes in gold, pink and violet around a ring of blocks; the 1 bits reach out, glow and zig-zag together.",
            Style::AnalyticsRing => "A light chart of blue and orange lollipops, ringed with a tick for every bit of the hash.",
            Style::WaveMesh => "A ribbon of smooth wavy lines: waves from the hash, height from the content; brighter stretches spell the bits.",
            Style::BinaryShapes => "The hash as rows of 0s and 1s, with outlined squares, hexagons and bars for groups of bits.",
            Style::DotBloom => "A ruffled shell of dots around a dotted sphere; lobes from the hash, ruffles from the content.",
            Style::LilyGold => "One to three lilies of dots dissolving into sparkles, in gold, other metals or colours from the hash; bigger dots are the 1 bits.",
            Style::LilyBouquet => "A bouquet of painted lilies with leaves and buds on a light page; dark speckles on the petals are the 1 bits of the hash.",
            Style::LilySatin => "Satin-white lilies with a blush throat on black; dark speckles on the petals are the 1 bits of the hash.",
            Style::LilyStar => "Deep pink star lilies with white edges on dark green; dark speckles on the petals are the 1 bits of the hash.",
            Style::LilyLine => "A lily drawn as fine nested outlines, framed by a dash for every bit of the hash.",
        }
    }

    pub fn from_name(s: &str) -> Option<Style> {
        let s = s.trim().to_ascii_lowercase().replace([' ', '_'], "-");
        let s = match s.as_str() {
            "tree-rings" | "treerings" => "rings",
            "topo" => "topography",
            "stars" => "constellation",
            "dna" => "helix",
            "stainedglass" | "glass" | "voronoi" => "stained-glass",
            "scatter-plot" | "chart" => "scatter",
            "city" => "skyline",
            "sphere" | "particles" => "particle-sphere",
            "eye" => "cyber-eye",
            "qr" | "qrcode" => "qr-code",
            "halftone" => "halftone-helix",
            "colorburst" | "colour-burst" => "color-burst",
            "analytics" | "lollipop" => "analytics-ring",
            "tunnel" | "dashes" => "dash-tunnel",
            "fingerprint" => "fingerprint-card",
            "swirl" => "vortex",
            "binary-code" | "matrix" => "binary",
            "waves" | "mesh" => "wave-mesh",
            "shapes" => "binary-shapes",
            "bloom" | "flower" => "dot-bloom",
            other => other,
        };
        Style::ALL.iter().chain(Style::LILIES.iter()).copied().find(|x| x.id() == s)
    }
}

/// One point of a non-Classic style: colour and coverage. With `transparent`
/// only the drawing itself is returned; otherwise it sits on its background.
pub(crate) fn sample(style: Style, p: &Params, u: f32, v: f32, transparent: bool) -> ([f32; 3], f32) {
    // `u, v` are in units of the Classic emblem radius (0.9 of the half-width).
    let (x, y) = (u * 0.9, v * 0.9);
    let (fg, a) = match style {
        Style::Classic => ([0.0; 3], 0.0),
        Style::Helix => helix(p, x, y),
        Style::Mosaic => s7::mosaic(p, x, y),
        Style::Barcode => barcode(p, x, y),
        Style::Constellation => constellation(p, x, y),
        Style::Rings => rings(p, x, y),
        Style::Sunburst => sunburst(p, x, y),
        Style::Maze => maze(p, x, y),
        Style::Mandala => mandala(p, x, y),
        Style::Pixel => s7::pixel(p, x, y),
        Style::Topography => topography(p, x, y),
        Style::Binary => s2::binary(p, x, y),
        Style::Scatter => s7::scatter(p, x, y),
        Style::Bubbles => s7::bubbles(p, x, y),
        Style::Heatmap => s2::heatmap(p, x, y),
        Style::Waveform => s2::waveform(p, x, y),
        Style::Circuit => s7::circuit(p, x, y),
        Style::Tartan => s2::tartan(p, x, y),
        Style::Spiral => s2::spiral(p, x, y),
        Style::Honeycomb => s2::honeycomb(p, x, y),
        Style::StainedGlass => s2::stained_glass(p, x, y),
        Style::Skyline => s2::skyline(p, x, y),
        Style::ParticleSphere => s3::particle_sphere(p, x, y),
        Style::ParticleWave => s3::particle_wave(p, x, y),
        Style::Radar => s3::radar(p, x, y),
        Style::Burst => s3::burst(p, x, y),
        Style::RippleDots => s3::ripple_dots(p, x, y),
        Style::CyberEye => s3::cyber_eye(p, x, y),
        Style::Vortex => s4::vortex(p, x, y),
        Style::Contours => s4::contours(p, x, y),
        Style::Confetti => s4::confetti(p, x, y),
        Style::Orbits => s4::orbits(p, x, y),
        Style::BinaryPrint => s4::binary_print(p, x, y),
        Style::FingerprintCard => s7::fingerprint_card(p, x, y),
        Style::PixelCloud => s4::pixel_cloud(p, x, y),
        Style::QrCode => s5::qr_code(p, x, y),
        Style::HalftoneHelix => s5::halftone_helix(p, x, y),
        Style::DashTunnel => s5::dash_tunnel(p, x, y),
        Style::ColorBurst => s6::color_burst(p, x, y),
        Style::AnalyticsRing => s6::analytics_ring(p, x, y),
        Style::WaveMesh => s7::wave_mesh(p, x, y),
        Style::BinaryShapes => s7::binary_shapes(p, x, y),
        Style::DotBloom => s7::dot_bloom(p, x, y),
        Style::LilyGold => s8::gold_lily(p, x, y),
        Style::LilyLine => s8::line_lily(p, x, y),
        Style::LilyBouquet => s8::bouquet_lily(p, x, y),
        Style::LilySatin => s8::satin_lily(p, x, y),
        Style::LilyStar => s8::star_lily(p, x, y),
    };
    if transparent {
        (fg, a)
    } else {
        (mix(background(style, p, x, y), fg, a), 1.0)
    }
}

fn background(style: Style, p: &Params, x: f32, y: f32) -> [f32; 3] {
    if let Some(c) = s8::background(style, p, x, y)
        .or_else(|| s7::background(style, p, x, y))
        .or_else(|| s2::background(style, p, x, y))
        .or_else(|| s3::background(style, p, x, y))
        .or_else(|| s4::background(style, p, x, y))
        .or_else(|| s5::background(style, p, x, y))
        .or_else(|| s6::background(style, p, x, y))
    {
        return c;
    }
    let r = (x * x + y * y).sqrt() / 0.9;
    let base = scale(p.bg, 1.25 - 0.45 * r.min(1.4));
    match style {
        Style::Constellation => {
            // Night sky with faint background stars.
            let sky = mix(scale(p.bg, 0.7), scale(p.palette[2], 0.16), (0.5 - y * 0.5).clamp(0.0, 1.0));
            let g = 70.0;
            let (cx, cy) = ((x + 1.0) * g * 0.5, (y + 1.0) * g * 0.5);
            let (ix, iy) = (cx.floor(), cy.floor());
            let h = hash2(ix as i32, iy as i32, p.bytes[0] as i32);
            if h < 0.1 {
                let ox = hash2(ix as i32 + 7, iy as i32, 3) * 0.8 + 0.1;
                let oy = hash2(ix as i32, iy as i32 + 5, 9) * 0.8 + 0.1;
                let d = ((cx - ix - ox).powi(2) + (cy - iy - oy).powi(2)).sqrt();
                let k = (1.0 - smooth(0.02, 0.09, d)) * (0.3 + 4.0 * h);
                return mix(sky, [0.9, 0.92, 1.0], k);
            }
            sky
        }
        Style::Pixel => scale(p.bg, 0.8),
        _ => base,
    }
}

// ---------------------------------------------------------------- helpers

pub(crate) fn hash2(x: i32, y: i32, s: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ (s as u32).wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65535.0
}

/// Paint `top` (colour, coverage) over the current colour/coverage.
pub(crate) fn over(col: &mut [f32; 3], a: &mut f32, top: ([f32; 3], f32)) {
    let (c2, a2) = top;
    if a2 <= 0.0 {
        return;
    }
    let na = a2 + *a * (1.0 - a2);
    for k in 0..3 {
        col[k] = (c2[k] * a2 + col[k] * *a * (1.0 - a2)) / na;
    }
    *a = na;
}

pub(crate) fn seg_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((px - ax) * dx + (py - ay) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    ((px - ax - t * dx).powi(2) + (py - ay - t * dy).powi(2)).sqrt()
}

/// Turn clockwise from the top, 0..1.
pub(crate) fn turn(x: f32, y: f32) -> f32 {
    (x.atan2(-y) / TAU).rem_euclid(1.0)
}

// ---------------------------------------------------------------- styles

fn helix(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let n = p.bases.len();
    const PER: usize = 32;
    let cols = n.div_ceil(PER);
    let (x0, span) = (-0.86, 1.72);
    let cw = span / cols as f32;
    let ci = ((x - x0) / cw).floor();
    if ci < 0.0 || ci >= cols as f32 || y.abs() > 0.92 {
        return ([0.0; 3], 0.0);
    }
    let ci = ci as usize;
    let xc = x0 + cw * (ci as f32 + 0.5);
    let amp = cw * 0.33;
    let (y0, ys) = (-0.86, 1.72);
    let turns = 2.0 + p.extra[0];
    let off = p.extra[1 + ci % 8] * TAU;
    let phase = |yy: f32| (yy - y0) / ys * TAU * turns + off;
    let ph = phase(y);
    let (s, c) = ph.sin_cos();
    let mut col = [0.0; 3];
    let mut a = 0.0;

    // Rungs: one DNA base each, with its matching base on the other half.
    if y >= y0 && y <= y0 + ys {
        let jf = ((y - y0) / ys * PER as f32).floor();
        let idx = ci * PER + jf as usize;
        if idx < n {
            let yr = y0 + (jf + 0.5) / PER as f32 * ys;
            let pr = phase(yr);
            let (xa, xb) = (xc + amp * pr.sin(), xc - amp * pr.sin());
            let (lo, hi) = (xa.min(xb), xa.max(xb));
            if (y - yr).abs() < 0.0055 && x > lo && x < hi {
                let b = p.bases[idx] as usize;
                let first = (x < (lo + hi) * 0.5) == (xa < xb);
                let bc = if first { BASE_COLORS[b] } else { scale(BASE_COLORS[3 - b], 0.75) };
                over(&mut col, &mut a, (scale(bc, 0.65 + 0.35 * pr.cos().abs()), 1.0));
            }
        }
    }

    // The two strands, the one in front drawn last.
    let slope = amp * TAU * turns / ys * c;
    let norm = (1.0 + slope * slope).sqrt();
    let strand = |d: f32, depth: f32, cc: [f32; 3]| {
        let core = 1.0 - smooth(0.004, 0.0075, d);
        let glow = (-(d * d) / 0.0006).exp() * 0.3;
        (scale(mix(cc, [1.0; 3], core * 0.25), 0.45 + 0.55 * depth), (core + glow * (1.0 - core)).min(1.0))
    };
    let sa = strand((x - (xc + amp * s)).abs() / norm, 0.5 + 0.5 * c, p.palette[0]);
    let sb = strand((x - (xc - amp * s)).abs() / norm, 0.5 - 0.5 * c, p.palette[1]);
    if c > 0.0 {
        over(&mut col, &mut a, sb);
        over(&mut col, &mut a, sa);
    } else {
        over(&mut col, &mut a, sa);
        over(&mut col, &mut a, sb);
    }
    (col, a)
}

pub(crate) fn grid_cell(x: f32, y: f32, g: usize, half: f32) -> Option<(usize, usize, f32, f32)> {
    if x.abs() >= half || y.abs() >= half {
        return None;
    }
    let cell = 2.0 * half / g as f32;
    let fx = (x + half) / cell;
    let fy = (y + half) / cell;
    let (i, j) = ((fx.floor() as usize).min(g - 1), (fy.floor() as usize).min(g - 1));
    Some((i, j, fx - i as f32, fy - j as f32))
}

fn barcode(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let nb = p.bits.len();
    let (left, w, base) = (-0.86, 1.72, 0.36);
    if x < left || x > left + w {
        return ([0.0; 3], 0.0);
    }
    let f = (x - left) / w * nb as f32;
    let i = (f.floor() as usize).min(nb - 1);
    let local = f - i as f32;
    let mut col = [0.0; 3];
    let mut a = 0.0;
    if (y - base - 0.008).abs() < 0.0025 {
        over(&mut col, &mut a, (p.palette[0], 0.6));
    }
    if !(0.1..0.9).contains(&local) {
        return (col, a);
    }
    let on = p.bits[i];
    let pr = p.profile[i * p.profile.len() / nb];
    let h = if on { 0.34 + 0.7 * pr } else { 0.1 };
    let bar = if on { palette_at(p, i as f32 / nb as f32 + p.extra[2]) } else { scale(p.face, 2.4) };
    if y <= base && y >= base - h {
        let along = (base - y) / h;
        over(&mut col, &mut a, (scale(bar, 0.6 + 0.5 * along), 1.0));
    } else if y > base + 0.016 && y < base + 0.016 + h * 0.5 {
        let fade = 1.0 - (y - base - 0.016) / (h * 0.5);
        over(&mut col, &mut a, (scale(bar, 0.7), 0.3 * fade));
    }
    (col, a)
}

fn star_pos(p: &Params, i: usize) -> (f32, f32) {
    let n = p.bytes.len();
    let b = p.bytes[i] as f32 / 255.0;
    let t = (i as f32 + 0.5) / n as f32 + (p.bytes[(i + 1) % n] & 7) as f32 * 0.002;
    let r = 0.12 + 0.74 * b;
    let ang = t * TAU;
    (r * ang.sin(), -r * ang.cos())
}

fn constellation(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let n = p.bytes.len();
    let mut col = [0.0; 3];
    let mut a = 0.0;
    for i in 0..n {
        let (ax, ay) = star_pos(p, i);
        let (bx, by) = star_pos(p, (i + 1) % n);
        let d = seg_dist(x, y, ax, ay, bx, by);
        if d < 0.006 {
            over(&mut col, &mut a, (p.palette[1], (1.0 - smooth(0.0012, 0.0035, d)) * 0.5));
        }
    }
    for i in 0..n {
        let (sx, sy) = star_pos(p, i);
        let d = ((x - sx).powi(2) + (y - sy).powi(2)).sqrt();
        let sz = 0.007 + 0.012 * (p.bytes[i] % 16) as f32 / 15.0;
        if d < sz * 4.0 {
            let core = 1.0 - smooth(sz * 0.45, sz, d);
            let glow = (-(d * d) / (sz * sz * 4.0)).exp() * 0.55;
            let c = mix(p.palette[i % 3], [1.0; 3], core * 0.7);
            over(&mut col, &mut a, (c, (core + glow * (1.0 - core)).min(1.0)));
        }
    }
    (col, a)
}

fn rings(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let r = (x * x + y * y).sqrt();
    let t = turn(x, y);
    if r > 0.94 {
        return ([0.0; 3], 0.0);
    }
    // Bark: every bit of the hash as a tick.
    if (0.865..0.915).contains(&r) {
        let nb = p.bits.len();
        let f = t * nb as f32;
        let local = f - f.floor();
        let on = p.bits[(f as usize) % nb];
        if (0.15..0.85).contains(&local) {
            let c = if on { mix(p.palette[0], [1.0; 3], 0.3) } else { scale(p.face, 2.0) };
            return (c, 1.0);
        }
        return (scale(p.palette[2], 0.22), 1.0);
    }
    if (0.84..0.94).contains(&r) {
        return (scale(p.palette[2], 0.22), 1.0 - smooth(0.93, 0.94, r));
    }
    let ang = y.atan2(x);
    let mut rr = r;
    for w in &p.warps {
        rr += w.amp * (w.n * ang + w.phase).sin() * (0.2 + r) * 0.9;
    }
    if rr >= 0.84 {
        return (scale(p.palette[2], 0.22), 1.0);
    }
    // Ring widths follow the hash bytes.
    let n = p.bytes.len();
    let total: f32 = p.bytes.iter().map(|b| 0.35 + *b as f32 / 255.0).sum();
    let (start, span) = (0.05, 0.79);
    if rr < start {
        return (scale(mix([0.55, 0.42, 0.3], p.palette[0], 0.3), 0.6), 1.0);
    }
    let mut acc = 0.0;
    let mut i = n - 1;
    let mut frac = 1.0;
    for k in 0..n {
        let w = (0.35 + p.bytes[k] as f32 / 255.0) / total * span;
        if rr < start + acc + w {
            i = k;
            frac = (rr - start - acc) / w;
            break;
        }
        acc += w;
    }
    let light = mix([0.86, 0.72, 0.52], p.palette[i % 3], 0.35);
    let dark = scale(mix([0.5, 0.36, 0.24], p.palette[(i + 1) % 3], 0.25), 0.7);
    let c = mix(light, dark, frac.powf(2.6));
    let grain = 0.94 + 0.06 * ((ang * 40.0 + rr * 300.0).sin());
    (scale(c, grain), 1.0)
}

fn sunburst(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let r = (x * x + y * y).sqrt();
    let t = turn(x, y);
    let inner = 0.14;
    let mut col = [0.0; 3];
    let mut a = 0.0;
    if r < inner - 0.012 {
        let c = mix(mix(p.palette[0], [1.0; 3], 0.5), p.palette[1], r / inner);
        return (c, 1.0);
    }
    if (r - inner + 0.006).abs() < 0.003 {
        over(&mut col, &mut a, (p.palette[0], 0.8));
    }
    let n = p.bases.len();
    let f = t * n as f32;
    let i = (f.floor() as usize) % n;
    let local = f - f.floor();
    let ext = 0.3 + 0.56 * p.profile[i * p.profile.len() / n];
    if r >= inner && r <= inner + ext && (0.1..0.9).contains(&local) {
        let along = (r - inner) / ext;
        let b = p.bases[i] as usize;
        let tip = mix(BASE_COLORS[b], palette_at(p, t + p.extra[3]), 0.3);
        let c = mix(scale(tip, 0.45), mix(tip, [1.0; 3], 0.15), along);
        over(&mut col, &mut a, (c, 1.0 - smooth(0.96, 1.0, along) * 0.5));
    }
    (col, a)
}

fn maze(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let Some((i, j, lx, ly)) = grid_cell(x, y, 16, 0.88) else { return ([0.0; 3], 0.0) };
    let n = p.bases.len();
    let k = j * 16 + i;
    let b = p.bases[k % n] as usize;
    let (c1, c2) = if b & 1 == 0 { ((0.0, 0.0), (1.0, 1.0)) } else { ((1.0, 0.0), (0.0, 1.0)) };
    let d1 = (((lx - c1.0) as f32).powi(2) + ((ly - c1.1) as f32).powi(2)).sqrt() - 0.5;
    let d2 = (((lx - c2.0) as f32).powi(2) + ((ly - c2.1) as f32).powi(2)).sqrt() - 0.5;
    let d = d1.abs().min(d2.abs());
    let color = if b >> 1 == 0 { p.palette[0] } else { p.palette[1] };
    let core = 1.0 - smooth(0.06, 0.1, d);
    let glow = (-(d * d) / 0.012).exp() * 0.35;
    let mut col = [0.0; 3];
    let mut a = 0.0;
    // Faint dots at the tile corners.
    let cd = ((lx - lx.round()).powi(2) + (ly - ly.round()).powi(2)).sqrt();
    over(&mut col, &mut a, (scale(p.palette[2], 0.6), (1.0 - smooth(0.03, 0.06, cd)) * 0.5));
    over(&mut col, &mut a, (mix(color, [1.0; 3], core * 0.35), (core + glow * (1.0 - core)).min(1.0)));
    (col, a)
}

fn mandala(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let r = (x * x + y * y).sqrt();
    let t = turn(x, y);
    let mut col = [0.0; 3];
    let mut a = 0.0;
    // Outer ring of dots: every DNA base of the hash.
    if (0.86..0.95).contains(&r) {
        let n = p.bases.len();
        let f = t * n as f32;
        let i = (f.floor() as usize) % n;
        let ang = (i as f32 + 0.5) / n as f32 * TAU;
        let (cx, cy) = (0.905 * ang.sin(), -0.905 * ang.cos());
        let rad = (PI * 0.905 / n as f32 * 0.85).min(0.035);
        let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
        let c = BASE_COLORS[p.bases[i] as usize];
        over(&mut col, &mut a, (c, 1.0 - smooth(rad * 0.8, rad, d)));
        if (r - 0.86).abs() < 0.0025 || (r - 0.95).abs() < 0.0025 {
            over(&mut col, &mut a, (p.palette[0], 0.6));
        }
        return (col, a);
    }
    if r > 0.86 {
        return (col, a);
    }
    let k = 6 + (p.petals as usize % 7);
    let sector = 1.0 / k as f32;
    let mut an = (t % sector) / sector;
    if an > 0.5 {
        an = 1.0 - an;
    }
    let an = an * 2.0; // 0 at the petal middle, 1 at the edge
    if r < 0.1 {
        let petal = 0.06 + 0.035 * (an * PI).cos().abs();
        let c = if r < petal { mix([1.0; 3], p.palette[0], r / petal) } else { scale(p.palette[1], 0.5) };
        return (c, 1.0);
    }
    let band = (((r - 0.1) / 0.108).floor() as usize).min(6);
    let lr = (r - 0.1) / 0.108 - band as f32;
    let byte = p.bytes[(band * 3 + 1) % p.bytes.len()];
    let m = 1.0 + (byte % 3) as f32;
    let shape = 0.25 + 0.75 * ((an * PI * 0.5 * m).cos()).powi(2);
    let ca = p.palette[band % 3];
    let cb = p.palette[(band + 1) % 3];
    if lr < shape {
        let edge = 1.0 - smooth(shape - 0.08, shape, lr);
        let c = mix(scale(ca, 0.5), mix(ca, cb, lr), 0.4 + 0.6 * edge);
        over(&mut col, &mut a, (c, 1.0));
        // A dot in the middle of each petal.
        if byte & 4 == 4 && an < 0.12 && (lr - shape * 0.5).abs() < 0.08 {
            over(&mut col, &mut a, (mix(cb, [1.0; 3], 0.5), 0.9));
        }
    } else {
        over(&mut col, &mut a, (scale(cb, 0.18), 0.6));
    }
    if lr < 0.03 {
        over(&mut col, &mut a, (scale(p.palette[0], 0.8), 0.7));
    }
    (col, a)
}

fn topography(p: &Params, x: f32, y: f32) -> ([f32; 3], f32) {
    let edge = x.abs().max(y.abs());
    // Frame: every bit of the hash, like the scale bar of a map.
    if (0.865..0.915).contains(&edge) {
        let nb = p.bits.len();
        // Position along the frame, clockwise from the top left.
        let s = if y <= -0.865 && x.abs() < 0.915 {
            (x + 0.89) / 1.78 * 0.25
        } else if x >= 0.865 {
            0.25 + (y + 0.89) / 1.78 * 0.25
        } else if y >= 0.865 {
            0.5 + (0.89 - x) / 1.78 * 0.25
        } else {
            0.75 + (0.89 - y) / 1.78 * 0.25
        };
        let i = ((s.clamp(0.0, 0.9999) * nb as f32) as usize).min(nb - 1);
        let c = if p.bits[i] { [0.93, 0.92, 0.88] } else { [0.12, 0.12, 0.14] };
        return (c, 1.0);
    }
    if edge >= 0.915 && edge < 0.925 {
        return ([0.12, 0.12, 0.14], 1.0);
    }
    if edge >= 0.865 {
        return ([0.0; 3], 0.0);
    }
    // Height: hills placed by pairs of hash bytes.
    let n = p.bytes.len();
    let hills = (n / 2).min(24);
    let (mut h, mut gx, mut gy) = (0.0f32, 0.0f32, 0.0f32);
    for k in 0..hills {
        let cx = -0.8 + 1.6 * p.bytes[2 * k] as f32 / 255.0;
        let cy = -0.8 + 1.6 * p.bytes[2 * k + 1] as f32 / 255.0;
        let sg = 0.13 + 0.22 * p.bytes[(2 * k + 5) % n] as f32 / 255.0;
        let amp = (0.35 + 0.65 * p.bytes[(2 * k + 3) % n] as f32 / 255.0) * if p.bytes[(2 * k + 7) % n] & 1 == 1 { 1.0 } else { -0.45 };
        let (dx, dy) = (x - cx, y - cy);
        let g = amp * (-(dx * dx + dy * dy) / (sg * sg)).exp();
        h += g;
        gx += -2.0 * dx / (sg * sg) * g;
        gy += -2.0 * dy / (sg * sg) * g;
    }
    let levels = 10.0;
    let e = (h * 0.5 + 0.45).clamp(0.0, 1.0);
    let fill = if e < 0.28 {
        mix(scale(hsv(205.0, 0.45, 0.75), 0.8), hsv(195.0, 0.35, 0.85), e / 0.28)
    } else {
        let land = if e < 0.6 {
            mix([0.55, 0.7, 0.48], [0.86, 0.8, 0.6], (e - 0.28) / 0.32)
        } else {
            mix([0.86, 0.8, 0.6], [0.95, 0.94, 0.9], (e - 0.6) / 0.4)
        };
        mix(land, p.palette[0], 0.12)
    };
    let v = h * levels;
    let fr = v - v.round();
    let grad = (gx * gx + gy * gy).sqrt() * levels;
    let d = fr.abs() / grad.max(1e-3);
    let major = (v.round() as i32).rem_euclid(5) == 0;
    let w = if major { 0.0032 } else { 0.0018 };
    let line = 1.0 - smooth(w * 0.5, w, d);
    let ink = if e < 0.28 { scale(hsv(210.0, 0.5, 0.55), 0.9) } else { [0.42, 0.3, 0.2] };
    (mix(fill, ink, line * if major { 0.9 } else { 0.6 }), 1.0)
}
