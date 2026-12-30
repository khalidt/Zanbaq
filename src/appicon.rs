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

//! The app's icon (assets/Zanbaq.icns), built into the
//! program: used for the window and Dock icon and for the logo inside the app.

use eframe::egui;

const ICNS: &[u8] = include_bytes!("../assets/Zanbaq.icns");

/// The PNG stored under an icns entry type (ic07 = 128 px, ic08 = 256,
/// ic09 = 512, ic10 = 1024).
fn entry(kind: &[u8; 4]) -> Option<&'static [u8]> {
    if !ICNS.starts_with(b"icns") {
        return None;
    }
    let mut at = 8;
    while at + 8 <= ICNS.len() {
        let len = u32::from_be_bytes(ICNS[at + 4..at + 8].try_into().ok()?) as usize;
        if len < 8 || at + len > ICNS.len() {
            return None;
        }
        if &ICNS[at..at + 4] == kind && ICNS[at + 8..].starts_with(b"\x89PNG") {
            return Some(&ICNS[at + 8..at + len]);
        }
        at += len;
    }
    None
}

/// The icon as RGBA pixels: (width, height, pixels).
fn rgba(kind: &[u8; 4]) -> Option<(u32, u32, Vec<u8>)> {
    let png_bytes = entry(kind).or_else(|| entry(b"ic09")).or_else(|| entry(b"ic08"))?;
    let mut dec = png::Decoder::new(std::io::Cursor::new(png_bytes));
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let px = &buf[..info.buffer_size()];
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => px.to_vec(),
        png::ColorType::Rgb => px.chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => px.chunks(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        png::ColorType::Grayscale => px.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        _ => return None,
    };
    Some((info.width, info.height, rgba))
}

/// The icon's tile (cropped to its visible part) for drawing into pictures:
/// (width, height, RGBA pixels). Loaded once.
pub fn tile() -> Option<&'static (usize, usize, Vec<u8>)> {
    static TILE: std::sync::OnceLock<Option<(usize, usize, Vec<u8>)>> = std::sync::OnceLock::new();
    TILE.get_or_init(|| {
        let (w, h, px) = rgba(b"ic08")?;
        let (w, h) = (w as usize, h as usize);
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        for y in 0..h {
            for x in 0..w {
                if px[(y * w + x) * 4 + 3] > 24 {
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x + 1);
                    y1 = y1.max(y + 1);
                }
            }
        }
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        let (cw, ch) = (x1 - x0, y1 - y0);
        let mut out = Vec::with_capacity(cw * ch * 4);
        for y in y0..y1 {
            out.extend_from_slice(&px[(y * w + x0) * 4..(y * w + x1) * 4]);
        }
        Some((cw, ch, out))
    })
    .as_ref()
}

/// The icon tile's colour and coverage at (u, v), each 0..1 across the tile.
pub fn sample(u: f32, v: f32) -> Option<([f32; 3], f32)> {
    let (w, h, px) = tile()?;
    if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
        return None;
    }
    // Bilinear, so the small badge stays smooth.
    let fx = (u * *w as f32 - 0.5).max(0.0);
    let fy = (v * *h as f32 - 0.5).max(0.0);
    let (ix, iy) = ((fx as usize).min(w - 1), (fy as usize).min(h - 1));
    let (jx, jy) = ((ix + 1).min(w - 1), (iy + 1).min(h - 1));
    let (tx, ty) = (fx - ix as f32, fy - iy as f32);
    let at = |x: usize, y: usize, c: usize| px[(y * w + x) * 4 + c] as f32 / 255.0;
    let lerp = |c: usize| {
        let top = at(ix, iy, c) * (1.0 - tx) + at(jx, iy, c) * tx;
        let bot = at(ix, jy, c) * (1.0 - tx) + at(jx, jy, c) * tx;
        top * (1.0 - ty) + bot * ty
    };
    // Weight colour by coverage so edges don't pick up dark fringes.
    let wa = |x: usize, y: usize, c: usize| at(x, y, c) * at(x, y, 3);
    let lerp_pm = |c: usize| {
        let top = wa(ix, iy, c) * (1.0 - tx) + wa(jx, iy, c) * tx;
        let bot = wa(ix, jy, c) * (1.0 - tx) + wa(jx, jy, c) * tx;
        top * (1.0 - ty) + bot * ty
    };
    let a = lerp(3);
    if a <= 0.001 {
        return Some(([0.0; 3], 0.0));
    }
    Some(([lerp_pm(0) / a, lerp_pm(1) / a, lerp_pm(2) / a], a))
}

/// The window (and Dock / taskbar) icon.
pub fn icon_data() -> Option<egui::IconData> {
    rgba(b"ic09").map(|(width, height, rgba)| egui::IconData { rgba, width, height })
}

/// The icon as a texture for drawing inside the app.
pub fn texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let (w, h, rgba) = rgba(b"ic08")?;
    let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
    Some(ctx.load_texture(
        "app-icon",
        img,
        egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR },
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn icon_decodes() {
        let icon = super::icon_data().expect("icon");
        assert_eq!(icon.width, 512);
        assert_eq!(icon.rgba.len(), 512 * 512 * 4);
        assert!(super::rgba(b"ic08").is_some());
    }
}
