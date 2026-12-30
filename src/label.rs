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

//! Writing text (name, hash, date) under a saved Digitalprint picture.

use crate::render::Art;
use ab_glyph::{point, Font, FontRef, PxScale, ScaleFont};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Sans,
    Mono,
}

pub struct Line {
    pub text: String,
    pub face: Face,
    pub size: f32,
    pub color: [u8; 3],
}

fn font(face: Face) -> FontRef<'static> {
    let bytes = match face {
        Face::Sans => epaint_default_fonts::UBUNTU_LIGHT,
        Face::Mono => epaint_default_fonts::HACK_REGULAR,
    };
    FontRef::try_from_slice(bytes).expect("built-in font")
}

/// Swap characters the fonts can't draw for '?'.
fn drawable(f: &FontRef<'static>, c: char) -> char {
    if f.glyph_id(c).0 != 0 {
        c
    } else {
        '?'
    }
}

fn width(f: &FontRef<'static>, size: f32, text: &str) -> f32 {
    let s = f.as_scaled(PxScale::from(size));
    let mut w = 0.0;
    let mut prev = None;
    for c in text.chars() {
        let id = s.glyph_id(drawable(f, c));
        if let Some(p) = prev {
            w += s.kern(p, id);
        }
        w += s.h_advance(id);
        prev = Some(id);
    }
    w
}

/// Break text into lines no wider than `max`; long words are split.
fn wrap(f: &FontRef<'static>, size: f32, text: &str, max: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split(' ') {
        let candidate = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if width(f, size, &candidate) <= max {
            cur = candidate;
            continue;
        }
        if !cur.is_empty() {
            lines.push(std::mem::take(&mut cur));
        }
        // The word alone may still be too long: split it by characters.
        for c in word.chars() {
            let next = format!("{cur}{c}");
            if width(f, size, &next) > max && !cur.is_empty() {
                lines.push(std::mem::take(&mut cur));
                cur.push(c);
            } else {
                cur = next;
            }
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

fn draw(buf: &mut [u8], w: usize, h: usize, f: &FontRef<'static>, size: f32, x0: f32, baseline: f32, text: &str, color: [u8; 3]) {
    let scale = PxScale::from(size);
    let s = f.as_scaled(scale);
    let mut x = x0;
    let mut prev = None;
    for c in text.chars() {
        let id = s.glyph_id(drawable(f, c));
        if let Some(p) = prev {
            x += s.kern(p, id);
        }
        let glyph = id.with_scale_and_position(scale, point(x, baseline));
        x += s.h_advance(id);
        prev = Some(id);
        let Some(outlined) = f.outline_glyph(glyph) else { continue };
        let b = outlined.px_bounds();
        outlined.draw(|gx, gy, cov| {
            let px = b.min.x as i32 + gx as i32;
            let py = b.min.y as i32 + gy as i32;
            if px < 0 || py < 0 || px as usize >= w || py as usize >= h {
                return;
            }
            let i = (py as usize * w + px as usize) * 4;
            let a = cov.clamp(0.0, 1.0);
            let under = buf[i + 3] as f32 / 255.0;
            let out = a + under * (1.0 - a);
            for k in 0..3 {
                let mixed = color[k] as f32 * a + buf[i + k] as f32 * under * (1.0 - a);
                buf[i + k] = if out > 0.0 { (mixed / out).round().clamp(0.0, 255.0) as u8 } else { 0 };
            }
            buf[i + 3] = (out * 255.0).round() as u8;
        });
    }
}

/// One wrapped line of the caption, ready to draw.
pub struct Laid {
    pub face: Face,
    pub size: f32,
    pub color: [u8; 3],
    pub text: String,
    /// Baseline, measured down from the top of the caption band.
    pub baseline: f32,
}

/// Wrap the caption for a picture `w` wide. Line sizes are given for a
/// 1024-wide picture and scaled to `w`. Returns the lines, the band height and the side padding.
pub fn layout(lines: &[Line], w: f32) -> (Vec<Laid>, f32, f32) {
    let k = w / 1024.0;
    let pad = (w * 0.045).round();
    let max = w - pad * 2.0;
    let mut laid = Vec::new();
    let mut cursor = pad * 0.7;
    for l in lines {
        let f = font(l.face);
        let size = l.size * k;
        for piece in wrap(&f, size, &l.text, max) {
            laid.push(Laid { face: l.face, size, color: l.color, text: piece, baseline: cursor + size });
            cursor += size * 1.35;
        }
    }
    let band = (cursor + pad * 0.7).ceil();
    (laid, band, pad)
}

/// The Digitalprint with a caption band underneath. Returns (width, height, rgba).
pub fn with_caption(art: &Art, lines: &[Line]) -> (usize, usize, Vec<u8>) {
    let w = art.size;
    let (laid, band, pad) = layout(lines, w as f32);
    let band = band as usize;
    let h = w + band;

    // Band colour: the corner of the picture, so it blends in.
    let corner = (w * (w - 2) + 2) * 4;
    let bg = [art.rgba[corner], art.rgba[corner + 1], art.rgba[corner + 2]];
    // A see-through picture gets a see-through caption band.
    let band_alpha = if art.rgba[corner + 3] < 255 { 0 } else { 255 };
    let mut buf = Vec::with_capacity(w * h * 4);
    buf.extend_from_slice(&art.rgba);
    for _ in 0..w * band {
        buf.extend_from_slice(&[bg[0], bg[1], bg[2], band_alpha]);
    }
    // Thin divider.
    let thick = (w / 1024).max(1);
    for y in (w + 1)..(w + 1 + thick) {
        for x in (pad as usize)..(w - pad as usize) {
            let i = (y * w + x) * 4;
            for k in 0..3 {
                buf[i + k] = if band_alpha == 0 { 140 } else { (bg[k] as u16 + 40).min(255) as u8 };
            }
            buf[i + 3] = if band_alpha == 0 { 90 } else { 255 };
        }
    }

    for l in &laid {
        let f = font(l.face);
        let tw = width(&f, l.size, &l.text);
        let x = (w as f32 - tw) * 0.5;
        draw(&mut buf, w, h, &f, l.size, x, w as f32 + l.baseline, &l.text, l.color);
    }
    (w, h, buf)
}

/// A one-line text as a coverage mask (0..255), tightly sized. Used to write
/// words inside the drawn styles (e.g. the app name under the QR code).
pub fn text_mask(text: &str, size: f32) -> (usize, usize, Vec<u8>) {
    let f = font(Face::Sans);
    let w = width(&f, size, text).ceil() as usize + 4;
    let h = (size * 1.25).ceil() as usize;
    let mut buf = vec![0u8; w * h * 4];
    draw(&mut buf, w, h, &f, size, 2.0, size * 0.95, text, [255, 255, 255]);
    let mask = buf.chunks(4).map(|px| px[3]).collect();
    (w, h, mask)
}
