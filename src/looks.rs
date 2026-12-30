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

//! Backgrounds and colour treatments for Digitalprint pictures.
//!
//! A style is drawn on its own designed background ("Style's own"), or with a
//! see-through background and then placed on black, gray or white. A drawing
//! that would be too faint on the new background gets one even adjustment
//! (deepened on white, lifted on black), so all its colours keep their
//! relationship; solid badges and tilings keep their colours as designed. Finally the picture can be kept
//! in full colour, turned to grayscale or to pure black and white.

use crate::dna::{Analysis, Progress};
use crate::render::{render_opts, Art};
use crate::styles::Style;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
pub enum Backdrop {
    /// The background each style was designed with.
    #[default]
    Original,
    Black,
    Gray,
    White,
    Transparent,
}

impl Backdrop {
    pub const ALL: [Backdrop; 5] = [Backdrop::Original, Backdrop::Black, Backdrop::Gray, Backdrop::White, Backdrop::Transparent];

    pub fn label(self) -> &'static str {
        match self {
            Backdrop::Original => "Style's own",
            Backdrop::Black => "Black",
            Backdrop::Gray => "Gray",
            Backdrop::White => "White",
            Backdrop::Transparent => "Transparent",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Backdrop::Original => "original",
            Backdrop::Black => "black",
            Backdrop::Gray => "gray",
            Backdrop::White => "white",
            Backdrop::Transparent => "transparent",
        }
    }

    pub fn from_name(s: &str) -> Option<Backdrop> {
        match s.trim().to_ascii_lowercase().as_str() {
            // "dark" was the name of the style's own background before v1.11.
            "original" | "own" | "style" | "default" | "dark" => Some(Backdrop::Original),
            "black" => Some(Backdrop::Black),
            "gray" | "grey" => Some(Backdrop::Gray),
            "white" | "light" => Some(Backdrop::White),
            "transparent" | "clear" | "none" => Some(Backdrop::Transparent),
            _ => None,
        }
    }

    pub fn color(self) -> Option<[f32; 3]> {
        match self {
            Backdrop::Black => Some([0.035, 0.035, 0.045]),
            Backdrop::Gray => Some([0.3, 0.31, 0.34]),
            // (A colour mock-up may tint the light page; see widgets::mock_page.)
            Backdrop::White => Some(crate::widgets::mock_page().unwrap_or([1.0, 1.0, 1.0])),
            _ => None,
        }
    }

    /// Text under the picture should be dark-on-light (white / see-through).
    pub fn light_caption(self) -> bool {
        matches!(self, Backdrop::White | Backdrop::Transparent)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
pub enum Tone {
    #[default]
    Color,
    Grayscale,
    BlackWhite,
}

impl Tone {
    pub const ALL: [Tone; 3] = [Tone::Color, Tone::Grayscale, Tone::BlackWhite];

    pub fn label(self) -> &'static str {
        match self {
            Tone::Color => "Full colour",
            Tone::Grayscale => "Grayscale",
            Tone::BlackWhite => "Black & white",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Tone::Color => "color",
            Tone::Grayscale => "grayscale",
            Tone::BlackWhite => "bw",
        }
    }

    pub fn from_name(s: &str) -> Option<Tone> {
        match s.trim().to_ascii_lowercase().as_str() {
            "color" | "colour" | "full" => Some(Tone::Color),
            "gray" | "grey" | "grayscale" | "greyscale" => Some(Tone::Grayscale),
            "bw" | "b&w" | "black-white" | "blackwhite" | "mono" => Some(Tone::BlackWhite),
            _ => None,
        }
    }
}

/// Styles that are a solid badge, card or tiling of their own: they keep
/// their colours on every background.
fn solid_design(style: Style) -> bool {
    matches!(
        style,
        Style::Classic
            | Style::QrCode
            | Style::DigitalprintCard
            | Style::Rings
            | Style::StainedGlass
            | Style::Tartan
            | Style::Topography
            | Style::Heatmap
            | Style::Mosaic
            | Style::Honeycomb
            | Style::Pixel
            | Style::Circuit
    )
}

fn luminance(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// How a drawing is adjusted to sit well on a new background.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fit {
    Keep,
    /// Multiply every colour by this factor (deepen evenly).
    Deepen(f32),
    /// Move every colour this far towards white (lift evenly).
    Lift(f32),
}

impl Fit {
    fn apply(self, c: [f32; 3]) -> [f32; 3] {
        match self {
            Fit::Keep => c,
            Fit::Deepen(k) => [c[0] * k, c[1] * k, c[2] * k],
            Fit::Lift(t) => [c[0] + (1.0 - c[0]) * t, c[1] + (1.0 - c[1]) * t, c[2] + (1.0 - c[2]) * t],
        }
    }
}

/// Look at the bright end of the drawing (the 90th percentile of its
/// visible pixels) and decide one even adjustment for the whole picture.
fn fit_for(art: &Art, page: f32) -> Fit {
    let mut lums: Vec<f32> = art
        .rgba
        .chunks(4)
        .step_by(7)
        .filter(|px| px[3] > 60)
        .map(|px| luminance([px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0]))
        .collect();
    if lums.is_empty() {
        return Fit::Keep;
    }
    lums.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let p90 = lums[(lums.len() - 1) * 9 / 10];
    if page > 0.5 {
        // Light page: keep the brightest parts at mid-tone or deeper.
        if p90 > 0.55 {
            Fit::Deepen(0.55 / p90)
        } else {
            Fit::Keep
        }
    } else if p90 < 0.42 {
        // Dark page: lift drawings made of dark ink.
        Fit::Lift(((0.62 - p90) / (1.0 - p90)).clamp(0.0, 0.9))
    } else {
        Fit::Keep
    }
}

/// Draw a Digitalprint with the chosen background and colour treatment.
pub fn draw(a: &Analysis, size: usize, style: Style, backdrop: Backdrop, tone: Tone, progress: Option<&Progress>) -> Art {
    let mut art = render_opts(a, size, progress, backdrop != Backdrop::Original, style);
    if let Some(bg) = backdrop.color() {
        // One adjustment for the whole picture, so every colour keeps its
        // place relative to the others: on a light page a drawing that is too
        // bright is deepened evenly; on a dark page one that is too dark is lifted.
        let lb = luminance(bg);
        let fit = if solid_design(style) { Fit::Keep } else { fit_for(&art, lb) };
        // On a light page, drawings made of fine glowing strokes and particles
        // (meant for a dark sky) would fade away: make faint ink more solid
        // and colours a little richer, evenly across the whole picture.
        let ink = lb > 0.5 && !solid_design(style);
        // Soft glows (meant to shine on a dark sky) would turn into blurry
        // blobs on a light page, so faint coverage fades out while lines and
        // dots become solid. Very sparse drawings (a few fine dots) keep more.
        let (lo, hi) = if ink {
            let (sum, n) = art.rgba.chunks(4).step_by(5).filter(|p| p[3] > 5).fold((0.0f32, 0u32), |(s, n), p| (s + p[3] as f32 / 255.0, n + 1));
            if n > 0 && sum / (n as f32) < 0.35 {
                (0.05, 0.4)
            } else {
                (0.14, 0.6)
            }
        } else {
            (0.0, 1.0)
        };
        for px in art.rgba.chunks_mut(4) {
            let mut al = px[3] as f32 / 255.0;
            let mut c = [px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0];
            c = fit.apply(c);
            if ink {
                al = crate::render::smooth(lo, hi, al);
                let l = luminance(c);
                c = c.map(|v| (l + (v - l) * 1.3).clamp(0.0, 1.0));
                // Near-colourless ink (white or gray glows meant for a dark
                // sky) takes a deep indigo instead of turning gray.
                let sat = c.iter().cloned().fold(0.0f32, f32::max) - c.iter().cloned().fold(1.0f32, f32::min);
                if sat < 0.22 {
                    let t = (0.22 - sat) / 0.22 * 0.75;
                    let tint = [0.20, 0.24, 0.58];
                    c = [0, 1, 2].map(|k| c[k] + (tint[k] * (0.4 + l) - c[k]) * t);
                }
            }
            for k in 0..3 {
                px[k] = ((c[k] * al + bg[k] * (1.0 - al)).clamp(0.0, 1.0) * 255.0).round() as u8;
            }
            px[3] = 255;
        }
    }
    apply_tone(&mut art, tone);
    art
}

pub fn apply_tone(art: &mut Art, tone: Tone) {
    if tone == Tone::Color {
        return;
    }
    for px in art.rgba.chunks_mut(4) {
        let l = 0.2126 * px[0] as f32 + 0.7152 * px[1] as f32 + 0.0722 * px[2] as f32;
        let v = match tone {
            Tone::Grayscale => l.round() as u8,
            _ => {
                if l >= 128.0 {
                    255
                } else {
                    0
                }
            }
        };
        px[0] = v;
        px[1] = v;
        px[2] = v;
        if tone == Tone::BlackWhite && px[3] < 255 {
            px[3] = if px[3] >= 96 { 255 } else { 0 };
        }
    }
}
