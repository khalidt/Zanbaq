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

//! Saving Digitalprints as PNG pictures, with the DNA written inside the file
//! so a saved picture can later be checked against a file.

use crate::dna::{self, Algo, Analysis};
use crate::label::{self, Face, Line};
use crate::render::Art;
use crate::looks::{draw, Backdrop, Tone};
use crate::styles::Style;
use std::fs::File;
use std::io::{BufReader, BufWriter};
use std::path::Path;

pub const KEY_ALGO: &str = "Zanbaq-Algorithm";
pub const KEY_HASH: &str = "Zanbaq-Hash";
/// Written by v1.0.0 (always SHA-256); still written for SHA-256 pictures.
pub const KEY_SHA256: &str = "Zanbaq-SHA256";
pub const KEY_NAME: &str = "Zanbaq-Name";
pub const KEY_CREATED: &str = "Zanbaq-Created";
pub const KEY_VERSION: &str = "Zanbaq-Version";
pub const KEY_BACKGROUND: &str = "Zanbaq-Background";
pub const KEY_TONE: &str = "Zanbaq-Tone";
pub const KEY_STYLE: &str = "Zanbaq-Style";

/// What to write under the picture when saving.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LabelOptions {
    pub name: bool,
    pub hash: bool,
    pub time: bool,
    pub credit: bool,
}

impl Default for LabelOptions {
    fn default() -> Self {
        Self { name: true, hash: true, time: true, credit: true }
    }
}

impl LabelOptions {
    pub fn any(&self) -> bool {
        self.name || self.hash || self.time || self.credit
    }
}

pub fn write_png(
    path: &Path,
    size: [usize; 2],
    rgba: &[u8],
    text: &[(&str, String)],
    utf8: &[(&str, String)],
) -> Result<(), String> {
    write_png_with(path, size, rgba, text, utf8, false)
}

/// Like `write_png`; with `compact` the picture is reduced to at most 256
/// colours first, which usually makes the file several times smaller.
pub fn write_png_with(
    path: &Path,
    size: [usize; 2],
    rgba: &[u8],
    text: &[(&str, String)],
    utf8: &[(&str, String)],
    compact: bool,
) -> Result<(), String> {
    let file = File::create(path).map_err(|e| e.to_string())?;
    png_to(BufWriter::new(file), size, rgba, text, utf8, compact)
}

/// The PNG file as bytes in memory (used to put pictures inside SVG files).
pub fn encode_png(size: [usize; 2], rgba: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    png_to(&mut out, size, rgba, &[], &[], false)?;
    Ok(out)
}

/// Reduce a picture to at most `max` colours (median cut, then each pixel
/// takes its nearest colour). Pictures that already have few colours keep
/// them exactly. Returns the palette (RGBA) and one index per pixel.
pub fn quantize(rgba: &[u8], max: usize) -> (Vec<[u8; 4]>, Vec<u8>) {
    use std::collections::HashMap;
    let px = |i: usize| [rgba[i * 4], rgba[i * 4 + 1], rgba[i * 4 + 2], rgba[i * 4 + 3]];
    let n = rgba.len() / 4;
    // Few colours: an exact palette.
    let mut exact: HashMap<[u8; 4], u8> = HashMap::new();
    let mut palette: Vec<[u8; 4]> = Vec::new();
    let mut few = true;
    for i in 0..n {
        let c = px(i);
        if !exact.contains_key(&c) {
            if palette.len() == max {
                few = false;
                break;
            }
            exact.insert(c, palette.len() as u8);
            palette.push(c);
        }
    }
    if few {
        let idx = (0..n).map(|i| exact[&px(i)]).collect();
        return (palette, idx);
    }
    // Median cut over a sample of the pixels.
    let step = (n / 200_000).max(1);
    let sample: Vec<[u8; 4]> = (0..n).step_by(step).map(px).collect();
    let mut boxes: Vec<Vec<[u8; 4]>> = vec![sample];
    while boxes.len() < max {
        // Split the box with the widest spread (weighted by its size).
        let mut best = None;
        for (bi, b) in boxes.iter().enumerate() {
            if b.len() < 2 {
                continue;
            }
            for ch in 0..4 {
                let (lo, hi) = b.iter().fold((255u8, 0u8), |(lo, hi), c| (lo.min(c[ch]), hi.max(c[ch])));
                let score = (hi - lo) as f64 * (b.len() as f64).sqrt();
                if hi > lo && best.map(|(_, _, s)| score > s).unwrap_or(true) {
                    best = Some((bi, ch, score));
                }
            }
        }
        let Some((bi, ch, _)) = best else { break };
        let mut b = boxes.swap_remove(bi);
        b.sort_unstable_by_key(|c| c[ch]);
        let upper = b.split_off(b.len() / 2);
        boxes.push(b);
        boxes.push(upper);
    }
    let palette: Vec<[u8; 4]> = boxes
        .iter()
        .filter(|b| !b.is_empty())
        .map(|b| {
            let mut sum = [0u64; 4];
            for c in b {
                for k in 0..4 {
                    sum[k] += c[k] as u64;
                }
            }
            sum.map(|v| (v / b.len() as u64) as u8)
        })
        .collect();
    let mut cache: HashMap<[u8; 4], u8> = HashMap::new();
    let idx = (0..n)
        .map(|i| {
            let c = px(i);
            *cache.entry(c).or_insert_with(|| {
                let mut best = (u32::MAX, 0u8);
                for (k, p) in palette.iter().enumerate() {
                    let d: u32 = (0..4)
                        .map(|j| {
                            let e = c[j] as i32 - p[j] as i32;
                            (e * e) as u32 * if j == 3 { 2 } else { 1 }
                        })
                        .sum();
                    if d < best.0 {
                        best = (d, k as u8);
                    }
                }
                best.1
            })
        })
        .collect();
    (palette, idx)
}

fn png_to<W: std::io::Write>(
    out: W,
    size: [usize; 2],
    rgba: &[u8],
    text: &[(&str, String)],
    utf8: &[(&str, String)],
    compact: bool,
) -> Result<(), String> {
    let mut enc = png::Encoder::new(out, size[0] as u32, size[1] as u32);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::High);
    let opaque = rgba.chunks(4).all(|p| p[3] == 255);
    // What gets written: palette indices, RGB (no see-through parts) or RGBA.
    let data: std::borrow::Cow<[u8]> = if compact {
        let (palette, idx) = quantize(rgba, 256);
        enc.set_color(png::ColorType::Indexed);
        enc.set_palette(palette.iter().flat_map(|c| [c[0], c[1], c[2]]).collect::<Vec<u8>>());
        if !opaque {
            let mut trns: Vec<u8> = palette.iter().map(|c| c[3]).collect();
            while trns.last() == Some(&255) {
                trns.pop();
            }
            if !trns.is_empty() {
                enc.set_trns(trns);
            }
        }
        std::borrow::Cow::Owned(idx)
    } else if opaque {
        enc.set_color(png::ColorType::Rgb);
        std::borrow::Cow::Owned(rgba.chunks(4).flat_map(|p| [p[0], p[1], p[2]]).collect())
    } else {
        enc.set_color(png::ColorType::Rgba);
        std::borrow::Cow::Borrowed(rgba)
    };
    for (k, v) in text {
        let clean: String = v.chars().map(|c| if c.is_ascii() && !c.is_control() { c } else { '?' }).collect();
        enc.add_text_chunk((*k).to_string(), clean).map_err(|e| e.to_string())?;
    }
    for (k, v) in utf8 {
        enc.add_itxt_chunk((*k).to_string(), v.clone()).map_err(|e| e.to_string())?;
    }
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(&data).map_err(|e| e.to_string())?;
    w.finish().map_err(|e| e.to_string())
}

pub fn pretty_time(t: &chrono::DateTime<chrono::Local>) -> String {
    t.format("%-d %b %Y, %H:%M:%S").to_string()
}

/// The text written under a picture. With a see-through background the colours
/// are mid-tones that read on both light and dark pages.
pub fn caption_lines(
    a: &Analysis,
    opts: &LabelOptions,
    when: &chrono::DateTime<chrono::Local>,
    light: bool,
) -> Vec<Line> {
    let (title, muted, hash) = if light {
        ([92, 104, 126], [120, 130, 148], [13, 148, 136])
    } else {
        ([236, 241, 248], [150, 162, 184], [79, 209, 197])
    };
    let mut lines = Vec::new();
    if opts.name {
        lines.push(Line { text: a.name.clone(), face: Face::Sans, size: 36.0, color: title });
    }
    if opts.hash {
        lines.push(Line { text: a.algo.label().to_string(), face: Face::Sans, size: 19.0, color: muted });
        lines.push(Line { text: a.hex(), face: Face::Mono, size: 20.0, color: hash });
    }
    let mut last = Vec::new();
    if opts.time {
        last.push(format!("Saved {}", pretty_time(when)));
    }
    if opts.credit {
        last.push(format!("Made with Zanbaq v{}", env!("CARGO_PKG_VERSION")));
    }
    if !last.is_empty() {
        lines.push(Line { text: last.join("  ·  "), face: Face::Sans, size: 19.0, color: muted });
    }
    lines
}

pub fn save_digitalprint(path: &Path, a: &Analysis, art: &Art, opts: &ExportOptions) -> Result<(), String> {
    let when = chrono::Local::now();
    let style = opts.style;
    let (w, h, rgba) = if opts.label.any() {
        label::with_caption(art, &caption_lines(a, &opts.label, &when, opts.background.light_caption()))
    } else {
        (art.size, art.size, art.rgba.clone())
    };
    let mut text = vec![
        (KEY_ALGO, a.algo.label().to_string()),
        (KEY_HASH, a.hex()),
        (KEY_CREATED, when.to_rfc3339()),
        (KEY_VERSION, env!("CARGO_PKG_VERSION").to_string()),
        ("Software", format!("Zanbaq v{}", env!("CARGO_PKG_VERSION"))),
        (KEY_BACKGROUND, opts.background.id().to_string()),
        (KEY_TONE, opts.tone.id().to_string()),
        (KEY_STYLE, style.id().to_string()),
    ];
    if a.algo == Algo::Sha256 {
        text.push((KEY_SHA256, a.hex()));
    }
    write_png_with(path, [w, h], &rgba, &text, &[(KEY_NAME, a.name.clone())], opts.compact)
}

/// Picture file types that can be saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Png,
    Svg,
}

impl Format {
    pub fn ext(self) -> &'static str {
        match self {
            Format::Png => "png",
            Format::Svg => "svg",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Format::Png => "PNG picture",
            Format::Svg => "SVG vector picture",
        }
    }

    pub fn from_name(s: &str) -> Option<Format> {
        match s.trim().to_ascii_lowercase().as_str() {
            "png" => Some(Format::Png),
            "svg" => Some(Format::Svg),
            _ => None,
        }
    }

    pub fn from_path(p: &Path) -> Option<Format> {
        p.extension().and_then(|e| e.to_str()).and_then(Format::from_name)
    }
}

/// Everything about how to save a Digitalprint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportOptions {
    pub format: Format,
    /// Pixels per side (PNG), or the size the SVG asks to be shown at.
    pub size: usize,
    pub label: LabelOptions,
    /// The background around the picture.
    pub background: Backdrop,
    /// Full colour, grayscale or black and white.
    pub tone: Tone,
    /// Which visual style to draw.
    pub style: Style,
    /// PNG: at most 256 colours, for a much smaller file.
    pub compact: bool,
}

pub const MIN_SIZE: usize = 128;
pub const MAX_SIZE: usize = 16384;

/// Save a Digitalprint as PNG or SVG. `art` is reused when it already has the
/// right size; otherwise the picture is drawn again at `opts.size`.
/// Returns the saved picture's width and height.
pub fn export(
    path: &Path,
    a: &Analysis,
    art: Option<&Art>,
    opts: &ExportOptions,
    progress: Option<&dna::Progress>,
) -> Result<(usize, usize), String> {
    let size = opts.size.clamp(MIN_SIZE, MAX_SIZE);
    match opts.format {
        Format::Png => {
            let fresh;
            let art = match art {
                // `art` (when given) is drawn in `opts.style` with `opts.background`.
                Some(x) if x.size == size && opts.tone == Tone::Color => x,
                _ => {
                    fresh = draw(a, size, opts.style, opts.background, opts.tone, progress);
                    &fresh
                }
            };
            save_digitalprint(path, a, art, opts)?;
            let h = if opts.label.any() {
                label::layout(&caption_lines(a, &opts.label, &chrono::Local::now(), opts.background.light_caption()), size as f32).1 as usize + size
            } else {
                size
            };
            Ok((size, h))
        }
        Format::Svg => {
            let text = crate::svg::build(a, opts, &chrono::Local::now(), size, progress)?;
            std::fs::write(path, text).map_err(|e| e.to_string())?;
            let h = if opts.label.any() {
                let band = label::layout(&caption_lines(a, &opts.label, &chrono::Local::now(), opts.background.light_caption()), 1024.0).1;
                (size as f32 * (1024.0 + band) / 1024.0).round() as usize
            } else {
                size
            };
            Ok((size, h))
        }
    }
}

fn load_svg(path: &Path) -> Result<Loaded, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let info = crate::svg::parse(&text)?;
    // Redraw the picture from the DNA stored inside it.
    let (width, height, rgba) = match &info.analysis {
        Some(a) => {
            let art = draw(a, crate::render::ART_SIZE, info.style, info.background, info.tone, None);
            if info.label.any() {
                let when = info
                    .created
                    .as_deref()
                    .and_then(|c| chrono::DateTime::parse_from_rfc3339(c).ok())
                    .map(|t| t.with_timezone(&chrono::Local))
                    .unwrap_or_else(chrono::Local::now);
                label::with_caption(&art, &caption_lines(a, &info.label, &when, info.background.light_caption()))
            } else {
                (art.size, art.size, art.rgba)
            }
        }
        None => (64, 64, vec![40; 64 * 64 * 4]),
    };
    let created = info.created.map(|c| {
        chrono::DateTime::parse_from_rfc3339(&c).map(|t| pretty_time(&t.with_timezone(&chrono::Local))).unwrap_or(c)
    });
    Ok(Loaded {
        hash: info.hash,
        algo: info.algo,
        name: info.name,
        version: info.version,
        created,
        style: Some(info.style),
        width,
        height,
        rgba,
    })
}

/// A Digitalprint picture loaded back from disk.
pub struct Loaded {
    pub hash: Option<Vec<u8>>,
    /// The algorithm named inside the picture, if any.
    pub algo: Option<Algo>,
    pub name: Option<String>,
    pub version: Option<String>,
    pub created: Option<String>,
    /// The visual style named inside the picture.
    pub style: Option<Style>,
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

impl Loaded {
    /// Algorithms that could have made this hash: the named one, or every
    /// algorithm with a hash of the same length.
    pub fn candidates(&self) -> Vec<Algo> {
        match (&self.algo, &self.hash) {
            (Some(a), _) => vec![*a],
            (None, Some(h)) => Algo::with_len(h.len()),
            _ => Vec::new(),
        }
    }
}

pub fn load_digitalprint(path: &Path) -> Result<Loaded, String> {
    let mut head = [0u8; 8];
    {
        use std::io::Read;
        let mut f = File::open(path).map_err(|e| e.to_string())?;
        let _ = f.read(&mut head);
    }
    if Format::from_path(path) == Some(Format::Svg) || head.starts_with(b"<") || head.starts_with(&[0xEF, 0xBB, 0xBF, b'<']) {
        return load_svg(path);
    }
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut dec = png::Decoder::new(BufReader::new(file));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().map_err(|e| format!("Not a readable PNG picture ({e})"))?;
    let mut hash = None;
    let mut legacy = None;
    let mut algo_name = None;
    let mut name = None;
    let mut version = None;
    let mut created = None;
    let mut style = None;
    let info = reader.info();
    let mut pairs: Vec<(String, String)> =
        info.uncompressed_latin1_text.iter().map(|t| (t.keyword.clone(), t.text.clone())).collect();
    for t in &info.utf8_text {
        if let Ok(s) = t.get_text() {
            pairs.push((t.keyword.clone(), s));
        }
    }
    for (k, v) in pairs {
        match k.as_str() {
            KEY_HASH => hash = dna::parse_hex(&v),
            KEY_SHA256 => legacy = dna::parse_hex(&v),
            KEY_ALGO => algo_name = Some(v),
            KEY_NAME => name = Some(v),
            KEY_VERSION => version = Some(v),
            KEY_CREATED => created = Some(v),
            KEY_STYLE => style = Style::from_name(&v),
            _ => {}
        }
    }
    let mut algo = algo_name.as_deref().and_then(Algo::from_label);
    if hash.is_none() {
        if let Some(l) = legacy {
            // Pictures from v1.0.0 only carry a SHA-256 hash.
            hash = Some(l);
            algo = Some(Algo::Sha256);
        }
    }
    // Ignore an algorithm name that doesn't fit the hash length.
    if let (Some(a), Some(h)) = (algo, &hash) {
        if a.len() != h.len() {
            algo = None;
        }
    }
    let mut buf = vec![0u8; reader.output_buffer_size().ok_or("Picture is too large")?];
    let fi = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let (w, h) = (fi.width as usize, fi.height as usize);
    let pixels = &buf[..fi.buffer_size()];
    let rgba: Vec<u8> = match fi.color_type {
        png::ColorType::Rgba => pixels.to_vec(),
        png::ColorType::Rgb => pixels.chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => pixels.chunks(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        png::ColorType::Grayscale => pixels.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err("Unsupported picture format".into()),
    };
    let created = created.map(|c| {
        chrono::DateTime::parse_from_rfc3339(&c)
            .map(|t| pretty_time(&t.with_timezone(&chrono::Local)))
            .unwrap_or(c)
    });
    Ok(Loaded { hash, algo, name, version, created, style, width: w, height: h, rgba })
}
