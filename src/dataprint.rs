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

//! Dataprint: the whole file packed, losslessly, into a PNG picture, so the
//! exact file can be recovered from the picture later.
//!
//! How a file becomes a picture:
//! 1. Normalise and compress the bytes (see `filepack`): delta strides when
//!    they help, then Zstandard (or, for "Smallest", the best of Zstandard, xz
//!    and Brotli); already-compact files are stored as is.
//! 2. Lay the bytes out as pixels. A small header (magic, version, method,
//!    sizes, SHA-256, CRC-32, file name) plus the packed data fill the picture
//!    row after row, 1, 2, 8 or 24 bits a pixel depending on the look.
//! 3. Normalise the picture: it is always square, its side a multiple of 64
//!    pixels, and the space after the data is filled with a calm band of the
//!    look's colours (which costs almost nothing once compressed).
//!    The PNG is written directly: data rows go in as they are (they can't
//!    shrink further), only the pad band is compressed.
//! 4. Optionally enlarge it 2×, 4× or 8× (each pixel becomes a block), so it
//!    stays crisp on screens and in documents. Recovery finds the scale itself.
//!
//! Recovering reads the pixels back, checks the CRC-32, unpacks the data and
//! checks its size and SHA-256, so a recovered file is either exact or refused.
//! The picture must stay a PNG: resizing it to another size, re-colouring or
//! saving it as JPEG destroys the data (and recovery will say so).

use crate::dna::Progress;
pub use crate::filepack::{Effort, Method};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::atomic::Ordering;

/// Largest file or folder packed into a single picture (all in memory).
/// Anything bigger is streamed into a numbered set of pictures (`dataparts`),
/// so there is no limit on size.
pub const MAX_FILE: u64 = 256 * 1024 * 1024;
pub(crate) const MAGIC: &[u8; 4] = b"ZNBQ";
/// Version 2: square pictures, Burrows–Wheeler packing, enlarged saving.
/// Version 3: Zstandard, xz and Brotli packing.
/// Version 4: folders and apps (header byte 6 = 1: the data is a folder archive).
const VERSION: u8 = 4;
/// Version written for single files, so v1.13-v1.15 can still read them.
const FILE_VERSION: u8 = 3;
pub const KEY_KIND: &str = "Zanbaq-Dataprint-Kind";
pub const KEY_DATAPRINT: &str = "Zanbaq-Dataprint";
pub const KEY_MODE: &str = "Zanbaq-Dataprint-Mode";
pub const KEY_SCALE: &str = "Zanbaq-Dataprint-Scale";
/// Set on an encrypted Dataprint: the cipher it uses.
pub const KEY_ENCRYPTED: &str = "Zanbaq-Dataprint-Encryption";
/// The name shown for an encrypted Dataprint (its real name is inside, encrypted).
pub const SEALED_NAME: &str = "Encrypted Dataprint";
/// Pictures are squares with sides in steps of this many pixels.
pub const STEP: usize = 64;
/// Largest side of an enlarged picture.
pub const MAX_SIDE: usize = 16384;
/// Enlargements offered when saving.
pub const SCALES: [usize; 4] = [1, 2, 4, 8];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Mode {
    #[default]
    Bases,
    Binary,
    Gray,
    Color,
    Pastel,
    Ocean,
    Sunset,
    Forest,
    Lavender,
    Mint,
    Rose,
    Aurora,
    Ember,
    Nordic,
    // Art shapes (see `dataart`).
    Orbit,
    Iris,
    HexGem,
    Prism,
    Helix,
    Echo,
    // Shapes after the visual styles, and digital-signal shapes (see `dataart2`).
    Circuit,
    Chip,
    Scope,
    Waveform,
    Spectrum,
    Radar,
    Terminal,
    Barcode,
    Mosaic,
    Sunburst,
    Maze,
    Mandala,
    Topography,
    Tartan,
    Spiral,
    Honeycomb,
    Glass,
    Skyline,
    Bubbles,
    Burst,
    Tunnel,
    // Shapes after the geometry styles (see `dataart3`).
    WaveMesh,
    BinaryShapes,
    DotBloom,
    // Lily shapes (see `dataart3`).
    LilyGold,
    LilyLine,
}

/// How a look stores its pixels.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Gray levels (1 or 8 bits).
    Gray,
    /// Colours from the look's palette (1, 2 or 8 bits).
    Indexed,
    /// Red, green and blue bytes.
    Rgb,
}

/// The DNA colours used for the four bases (A, C, G, T).
pub const BASE_PALETTE: [[u8; 3]; 4] = [[74, 222, 128], [97, 166, 250], [250, 191, 36], [247, 112, 112]];

impl Mode {
    pub const ALL: [Mode; 46] = [
        Mode::Bases,
        Mode::Binary,
        Mode::Gray,
        Mode::Color,
        Mode::Pastel,
        Mode::Ocean,
        Mode::Sunset,
        Mode::Forest,
        Mode::Lavender,
        Mode::Mint,
        Mode::Rose,
        Mode::Aurora,
        Mode::Ember,
        Mode::Nordic,
        Mode::Orbit,
        Mode::Iris,
        Mode::HexGem,
        Mode::Prism,
        Mode::Helix,
        Mode::Echo,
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

    /// Looks that fill the picture with the file's pixels, row by row.
    pub fn classic() -> &'static [Mode] {
        &Mode::ALL[..14]
    }

    /// Looks that draw the file as a shape, like the visual styles.
    pub fn art() -> &'static [Mode] {
        &Mode::ALL[14..]
    }

    /// Art shapes that look like digital signals and electronics.
    pub fn signal() -> Vec<Mode> {
        Mode::art().iter().copied().filter(|m| crate::dataart2::is_signal(*m)).collect()
    }

    /// The other art shapes.
    pub fn shapes() -> Vec<Mode> {
        Mode::art().iter().copied().filter(|m| !crate::dataart2::is_signal(*m)).collect()
    }

    pub fn is_art(self) -> bool {
        crate::dataart::is_art(self)
    }

    pub fn label(self) -> &'static str {
        if let Some((l, _, _)) = crate::dataart2::info(self) {
            return l;
        }
        match self {
            Mode::Bases => "DNA bases",
            Mode::Binary => "Binary",
            Mode::Gray => "Grayscale",
            Mode::Color => "Colour",
            Mode::Pastel => "Pastel",
            Mode::Ocean => "Ocean",
            Mode::Sunset => "Sunset",
            Mode::Forest => "Forest",
            Mode::Lavender => "Lavender",
            Mode::Mint => "Mint duo",
            Mode::Rose => "Rose duo",
            Mode::Aurora => "Aurora",
            Mode::Ember => "Ember",
            Mode::Nordic => "Nordic",
            Mode::Orbit => "Orbit",
            Mode::Iris => "Iris",
            Mode::HexGem => "Hex gem",
            Mode::Prism => "Prism",
            Mode::Helix => "Double helix",
            Mode::Echo => "Echo rings",
            _ => "",
        }
    }

    pub fn id(self) -> &'static str {
        if let Some((_, id, _)) = crate::dataart2::info(self) {
            return id;
        }
        match self {
            Mode::Bases => "bases",
            Mode::Binary => "binary",
            Mode::Gray => "gray",
            Mode::Color => "color",
            Mode::Pastel => "pastel",
            Mode::Ocean => "ocean",
            Mode::Sunset => "sunset",
            Mode::Forest => "forest",
            Mode::Lavender => "lavender",
            Mode::Mint => "mint",
            Mode::Rose => "rose",
            Mode::Aurora => "aurora",
            Mode::Ember => "ember",
            Mode::Nordic => "nordic",
            Mode::Orbit => "orbit",
            Mode::Iris => "iris",
            Mode::HexGem => "hexgem",
            Mode::Prism => "prism",
            Mode::Helix => "helix",
            Mode::Echo => "echo",
            _ => "",
        }
    }

    pub fn about(self) -> &'static str {
        if let Some((_, _, about)) = crate::dataart2::info(self) {
            return about;
        }
        match self {
            Mode::Bases => "Every 2 bits of the file is one A, C, G or T pixel in DNA colours.",
            Mode::Binary => "Every bit of the file is one black or white pixel.",
            Mode::Gray => "Every byte of the file is one gray pixel.",
            Mode::Color => "Every 3 bytes of the file are one colour pixel: the smallest picture.",
            Mode::Pastel => "Every 2 bits is one of four soft pastels: blush, peach, mint and sky.",
            Mode::Ocean => "Every 2 bits is one of four sea blues, from the deep to the shallows.",
            Mode::Sunset => "Every 2 bits is one of four evening colours: plum, rose, coral and apricot.",
            Mode::Forest => "Every 2 bits is one of four greens, from pine to pale moss.",
            Mode::Lavender => "Every 2 bits is one of four violets, from dusk to lilac.",
            Mode::Mint => "Every bit is deep teal or fresh mint.",
            Mode::Rose => "Every bit is soft plum or rose.",
            Mode::Aurora => "Every byte is a colour on a night-sky gradient: navy, teal, green and violet.",
            Mode::Ember => "Every byte is a colour on a warm gradient: charcoal, wine, coral and gold.",
            Mode::Nordic => "Every byte is a colour on a cool gradient: slate, frost blue and snow.",
            Mode::Orbit => "A planet: the file spirals out from the centre in blues and violets, with glowing orbits and moons.",
            Mode::Iris => "An eye: the file forms the iris in amber, green and teal around a dark pupil.",
            Mode::HexGem => "A gem: the file grows in hexagon layers of mint and teal, framed by hexagon lines.",
            Mode::Prism => "A diamond on paper: the file in plum, rose, coral and apricot over a fine diagonal grid.",
            Mode::Helix => "DNA: the file runs along two twisting strands joined by coloured base-pair rungs.",
            Mode::Echo => "Ripples: the file fills rings of sea colours spreading out from the centre.",
            _ => "",
        }
    }

    pub fn from_name(s: &str) -> Option<Mode> {
        let s = s.trim().to_ascii_lowercase();
        let m = match s.as_str() {
            "bases" | "dna" | "dna-bases" => Mode::Bases,
            "binary" | "bw" | "bits" => Mode::Binary,
            "gray" | "grey" | "grayscale" | "greyscale" => Mode::Gray,
            "color" | "colour" | "rgb" => Mode::Color,
            "mint" | "mint-duo" | "mintduo" => Mode::Mint,
            "hex" | "hex-gem" | "gem" => Mode::HexGem,
            "double-helix" | "dna-helix" => Mode::Helix,
            "echo-rings" | "ripples" => Mode::Echo,
            "planet" => Mode::Orbit,
            "eye" => Mode::Iris,
            "diamond" => Mode::Prism,
            "circuit-board" | "pcb" => Mode::Circuit,
            "microchip" => Mode::Chip,
            "oscilloscope" => Mode::Scope,
            "equalizer" | "equaliser" => Mode::Spectrum,
            "stained-glass" => Mode::Glass,
            "city" => Mode::Skyline,
            "dash-tunnel" => Mode::Tunnel,
            "rose" | "rose-duo" | "roseduo" => Mode::Rose,
            other => return Mode::ALL.into_iter().find(|m| m.id() == other),
        };
        Some(m)
    }

    /// Bits of the file held by one pixel.
    pub fn bits(self) -> usize {
        match self {
            Mode::Binary | Mode::Mint | Mode::Rose => 1,
            Mode::Bases | Mode::Pastel | Mode::Ocean | Mode::Sunset | Mode::Forest | Mode::Lavender => 2,
            Mode::Gray | Mode::Aurora | Mode::Ember | Mode::Nordic => 8,
            Mode::Color => 24,
            // Art shapes: one palette entry per pixel (4 bits of the file in each data pixel).
            _ => 8,
        }
    }

    fn kind(self) -> Kind {
        match self {
            Mode::Binary | Mode::Gray => Kind::Gray,
            Mode::Color => Kind::Rgb,
            _ => Kind::Indexed,
        }
    }

    /// The look's colours, one per pixel value (empty for gray and RGB looks).
    pub fn palette(self) -> Vec<[u8; 3]> {
        let four = |p: [[u8; 3]; 4]| p.to_vec();
        match self {
            Mode::Bases => BASE_PALETTE.to_vec(),
            Mode::Pastel => four([[244, 172, 188], [255, 211, 168], [164, 226, 200], [166, 200, 250]]),
            Mode::Ocean => four([[14, 46, 78], [28, 104, 142], [76, 170, 198], [176, 230, 240]]),
            Mode::Sunset => four([[64, 44, 94], [190, 76, 124], [244, 130, 100], [255, 204, 124]]),
            Mode::Forest => four([[30, 58, 48], [62, 112, 82], [134, 172, 110], [214, 224, 172]]),
            Mode::Lavender => four([[72, 62, 122], [136, 118, 192], [194, 178, 234], [238, 230, 252]]),
            Mode::Mint => vec![[22, 64, 68], [150, 232, 200]],
            Mode::Rose => vec![[84, 40, 66], [248, 186, 198]],
            Mode::Aurora => gradient(&[[14, 18, 48], [34, 74, 140], [52, 168, 184], [124, 222, 158], [196, 168, 244]]),
            Mode::Ember => gradient(&[[34, 18, 26], [116, 34, 58], [222, 92, 72], [248, 166, 88], [255, 228, 168]]),
            Mode::Nordic => gradient(&[[42, 48, 62], [78, 92, 118], [122, 158, 194], [152, 196, 196], [234, 238, 244]]),
            Mode::Binary | Mode::Gray | Mode::Color => Vec::new(),
            _ => crate::dataart::palette(self),
        }
    }
}

/// 256 colours running smoothly through `stops`.
fn gradient(stops: &[[u8; 3]]) -> Vec<[u8; 3]> {
    (0..256)
        .map(|i| {
            let t = i as f32 / 255.0 * (stops.len() - 1) as f32;
            let k = (t as usize).min(stops.len() - 2);
            let f = t - k as f32;
            let (a, b) = (stops[k], stops[k + 1]);
            [0, 1, 2].map(|c| (a[c] as f32 + (b[c] as f32 - a[c] as f32) * f).round() as u8)
        })
        .collect()
}

/// Turns pixel values of a look into screen colours.
struct Painter {
    mode: Mode,
    pal: Vec<[u8; 3]>,
}

impl Painter {
    fn new(mode: Mode) -> Painter {
        Painter { mode, pal: mode.palette() }
    }

    fn rgb(&self, v: u32) -> [u8; 3] {
        match self.mode.kind() {
            Kind::Indexed => self.pal.get(v as usize).copied().unwrap_or([0; 3]),
            Kind::Gray if self.mode.bits() == 1 => [if v == 1 { 255 } else { 0 }; 3],
            Kind::Gray => [v as u8; 3],
            Kind::Rgb => [(v >> 16) as u8, (v >> 8) as u8, v as u8],
        }
    }
}

// ---------------------------------------------------------------- pixel bits

fn row_bytes(bits: usize, w: usize) -> usize {
    (w * bits).div_ceil(8)
}

fn get_px(stream: &[u8], bits: usize, row: usize, x: usize, y: usize) -> u32 {
    let at = y * row;
    match bits {
        24 => {
            let i = at + x * 3;
            ((stream[i] as u32) << 16) | ((stream[i + 1] as u32) << 8) | stream[i + 2] as u32
        }
        8 => stream[at + x] as u32,
        _ => {
            let bit = x * bits;
            ((stream[at + bit / 8] >> (8 - bits - bit % 8)) & ((1u8 << bits) - 1)) as u32
        }
    }
}

/// Write a pixel value (sub-byte pixels must start from a zeroed byte).
fn put_px(stream: &mut [u8], bits: usize, row: usize, x: usize, y: usize, v: u32) {
    let at = y * row;
    match bits {
        24 => {
            let i = at + x * 3;
            stream[i..i + 3].copy_from_slice(&[(v >> 16) as u8, (v >> 8) as u8, v as u8]);
        }
        8 => stream[at + x] = v as u8,
        _ => {
            let bit = x * bits;
            stream[at + bit / 8] |= (v as u8) << (8 - bits - bit % 8);
        }
    }
}

/// What fills the picture after the data: a calm band of the look's colours.
fn pad_value(mode: Mode, x: usize, y: usize, w: usize) -> u32 {
    match mode.bits() {
        // A fine dot grid on the darker colour.
        1 => (x % 4 == 1 && y % 4 == 1) as u32,
        // The four colours as wide stripes, like a legend.
        2 => (x * 4 / w) as u32,
        // The whole gradient (or gray ramp) from left to right.
        8 => (x * 255 / (w - 1).max(1)) as u32,
        // A soft dusk-to-blush wash.
        _ => {
            let t = x as f32 / (w - 1).max(1) as f32;
            let a = [124.0, 146.0, 206.0];
            let b = [236.0, 176.0, 200.0];
            let c = [0, 1, 2].map(|i| (a[i] + (b[i] - a[i]) * t).round() as u32);
            (c[0] << 16) | (c[1] << 8) | c[2]
        }
    }
}

/// The side of the square picture for `bytes` of data: a multiple of 64.
fn side(mode: Mode, bytes: usize) -> usize {
    let px = (bytes * 8).div_ceil(mode.bits()).max(1);
    ((px as f64).sqrt().ceil() as usize).max(1).div_ceil(STEP) * STEP
}

/// Lay `data` out in a square picture and fill the rest with the pad band
/// (or, for art shapes, draw the shape).
pub(crate) fn layout(mode: Mode, data: &[u8]) -> Result<(usize, Vec<u8>), String> {
    if mode.is_art() {
        return crate::dataart::layout(mode, data);
    }
    let bits = mode.bits();
    let w = side(mode, data.len());
    let row = row_bytes(bits, w);
    let mut stream = vec![0u8; row * w];
    stream[..data.len()].copy_from_slice(data);
    let first = (data.len() * 8).div_ceil(bits);
    // Sub-byte pixels share the last data byte, which is complete because
    // 8 is a multiple of the bit count; the rest are zero so `put_px` works.
    for p in first..w * w {
        let (x, y) = (p % w, p / w);
        let v = pad_value(mode, x, y, w);
        if v != 0 {
            put_px(&mut stream, bits, row, x, y, v);
        }
    }
    Ok((w, stream))
}

/// Every pixel of a w × h picture as a k × k block.
fn enlarge(bits: usize, w: usize, h: usize, stream: &[u8], k: usize) -> Vec<u8> {
    if k == 1 {
        return stream.to_vec();
    }
    let (row, row2) = (row_bytes(bits, w), row_bytes(bits, w * k));
    let mut out = Vec::with_capacity(row2 * h * k);
    let mut line = vec![0u8; row2];
    for y in 0..h {
        line.iter_mut().for_each(|b| *b = 0);
        for x in 0..w {
            let v = get_px(stream, bits, row, x, y);
            for j in 0..k {
                put_px(&mut line, bits, row2, x * k + j, 0, v);
            }
        }
        for _ in 0..k {
            out.extend_from_slice(&line);
        }
    }
    out
}

/// Undo `enlarge`: one pixel from each k × k block (`h2` rows of the big picture).
fn shrink(bits: usize, w2: usize, h2: usize, stream: &[u8], k: usize) -> Vec<u8> {
    if k == 1 {
        return stream[..row_bytes(bits, w2) * h2].to_vec();
    }
    let (w, h) = (w2 / k, h2.div_ceil(k));
    let (row2, row) = (row_bytes(bits, w2), row_bytes(bits, w));
    let mut out = vec![0u8; row * h];
    for y in 0..h {
        for x in 0..w {
            put_px(&mut out, bits, row, x, y, get_px(stream, bits, row2, x * k, y * k));
        }
    }
    out
}

// ---------------------------------------------------------------- encode

/// A file packed into a picture.
pub struct Encoded {
    pub mode: Mode,
    /// Size of the picture at 1× (it is square: width = height).
    pub width: usize,
    pub height: usize,
    /// Pixel bytes, row after row, exactly as stored in the 1× PNG.
    pub stream: Vec<u8>,
    /// The finished PNG file at 1×.
    pub png: Vec<u8>,
    pub method: Method,
    pub effort: Effort,
    pub original: u64,
    /// Bytes of packed (compressed or stored) file data inside the picture.
    pub payload: u64,
    pub sha256: [u8; 32],
    /// For a folder or app: what it holds.
    pub folder: Option<crate::folderpack::Summary>,
    /// Bytes of all the pictures (one, or every part of a set).
    pub picture_bytes: u64,
    /// Set when the file was too big for one picture and was split into parts
    /// (then `png` and `stream` are the first part's).
    pub parts: Option<crate::dataparts::PartsInfo>,
    /// Set for a big input shown as a preview: the picture is only its first
    /// few MB; the whole is packed when saving.
    pub preview_of: Option<BigPreview>,
    /// Header + packed data (for classic looks, the first bytes of `stream`).
    pub(crate) packed: Vec<u8>,
    pub(crate) name: String,
    pub(crate) text: Vec<(&'static str, String)>,
    /// Set when the data inside is encrypted.
    pub encrypted: Option<crate::seal::Cipher>,
}

impl Encoded {
    /// The largest enlargement that keeps the picture at most `MAX_SIDE` wide.
    pub fn max_scale(&self) -> usize {
        SCALES.iter().copied().filter(|k| self.width * k <= MAX_SIDE).max().unwrap_or(1)
    }

    /// The PNG enlarged k times (each pixel a k × k block). Still recoverable.
    pub fn png_at(&self, k: usize) -> Result<Vec<u8>, String> {
        if k <= 1 {
            return Ok(self.png.clone());
        }
        if self.width * k > MAX_SIDE {
            return Err(format!("That would be over {MAX_SIDE} pixels wide; pick a smaller enlargement."));
        }
        let big = enlarge(self.mode.bits(), self.width, self.height, &self.stream, k);
        let mut text = self.text.clone();
        text.push((KEY_SCALE, k.to_string()));
        to_png(self.mode, self.width * k, self.height * k, &big, &text, &self.name)
    }

    /// The same packed file in another look: no compressing again, so it is
    /// almost instant.
    pub fn relook(&self, mode: Mode) -> Result<Encoded, String> {
        if self.parts.is_some() {
            return Err("A picture set has to be packed again for another look.".into());
        }
        let (w, stream) = layout(mode, &self.packed)?;
        let mut text = self.text.clone();
        for (k, v) in text.iter_mut() {
            if *k == KEY_MODE {
                *v = mode.id().to_string();
            }
        }
        let png = write_png(mode, w, &stream, self.packed.len(), &text, &self.name);
        let picture_bytes = png.len() as u64;
        Ok(Encoded {
            mode,
            width: w,
            height: w,
            stream,
            png,
            method: self.method,
            effort: self.effort,
            original: self.original,
            payload: self.payload,
            sha256: self.sha256,
            folder: self.folder,
            picture_bytes,
            parts: None,
            preview_of: self.preview_of.clone(),
            packed: self.packed.clone(),
            name: self.name.clone(),
            text,
            encrypted: self.encrypted,
        })
    }

    /// The same picture with its data encrypted (laid out again in the same
    /// look). Its name and hash are no longer written on the outside.
    pub fn sealed(&self, spec: &crate::seal::Spec) -> Result<Encoded, String> {
        if self.parts.is_some() {
            return Err("A picture set can't be encrypted. Save big items as one Deep Dataprint picture to encrypt them.".into());
        }
        if self.encrypted.is_some() {
            return Err("This Dataprint is already encrypted.".into());
        }
        let sealed = crate::seal::seal_bytes(&self.packed, spec)?;
        if sealed.len() > part_cap(self.mode) {
            return Err(format!("Encrypted, this is too big for one {} picture. Choose a pixel look (such as DNA bases) or a bigger Dataprint.", self.mode.label()));
        }
        let (w, stream) = layout(self.mode, &sealed)?;
        let text = sealed_text(self.mode, spec.cipher, VERSION);
        let png = write_png(self.mode, w, &stream, sealed.len(), &text, SEALED_NAME);
        let picture_bytes = png.len() as u64;
        Ok(Encoded {
            mode: self.mode,
            width: w,
            height: w,
            stream,
            png,
            method: self.method,
            effort: self.effort,
            original: self.original,
            payload: self.payload,
            sha256: self.sha256,
            folder: self.folder,
            picture_bytes,
            parts: None,
            preview_of: None,
            packed: sealed,
            name: SEALED_NAME.to_string(),
            text,
            encrypted: Some(spec.cipher),
        })
    }
}

/// What is written on the outside of an encrypted Dataprint: only what is
/// needed to read it, nothing about the item inside.
pub(crate) fn sealed_text(mode: Mode, cipher: crate::seal::Cipher, version: u8) -> Vec<(&'static str, String)> {
    vec![
        (KEY_DATAPRINT, version.to_string()),
        (KEY_MODE, mode.id().to_string()),
        (KEY_KIND, "encrypted".to_string()),
        (KEY_ENCRYPTED, cipher.id().to_string()),
        (crate::export::KEY_CREATED, chrono::Local::now().to_rfc3339()),
        (crate::export::KEY_VERSION, env!("CARGO_PKG_VERSION").to_string()),
        ("Software", format!("Zanbaq v{}", env!("CARGO_PKG_VERSION"))),
    ]
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// An SVG holding an exact Dataprint PNG, shown `k` times bigger with sharp
/// pixels. It recovers like the PNG does (about a third bigger, as the PNG
/// is stored as text inside). `extra` adds attributes to the metadata.
#[allow(clippy::too_many_arguments)]
pub(crate) fn svg_wrap(png: &[u8], width: usize, k: usize, name: &str, mode: Mode, what: &str, kind: &str, sha_hex: &str, extra: &str) -> String {
    let side = width * k.max(1);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"{side}\" height=\"{side}\" viewBox=\"0 0 {w} {w}\" shape-rendering=\"crispEdges\">\n\
<title>{name} · Dataprint</title>\n\
<desc>{what} packed into a picture by Zanbaq v{ver} ({look} look). Recover it with Zanbaq: Recover from Fileprint. SHA-256 {sha}</desc>\n\
<metadata><zanbaq file-dna=\"{fv}\" look=\"{id}\" kind=\"{kind}\" name=\"{name}\" sha256=\"{sha}\"{extra} /></metadata>\n\
<image x=\"0\" y=\"0\" width=\"{w}\" height=\"{w}\" preserveAspectRatio=\"none\" image-rendering=\"pixelated\" style=\"image-rendering:pixelated;image-rendering:crisp-edges\" xlink:href=\"data:image/png;base64,{b64}\" />\n\
</svg>\n",
        w = width,
        name = xml(name),
        what = xml(what),
        ver = env!("CARGO_PKG_VERSION"),
        look = xml(mode.label()),
        id = mode.id(),
        fv = VERSION,
        sha = sha_hex,
        b64 = crate::svg::base64(png),
    )
}

impl Encoded {
    /// An SVG holding the exact PNG, shown `k` times bigger with sharp pixels.
    pub fn svg_at(&self, k: usize) -> String {
        if let Some(c) = self.encrypted {
            let what = format!("Encrypted data ({})", c.label());
            return svg_wrap(&self.png, self.width, k, SEALED_NAME, self.mode, &what, "encrypted", "", "");
        }
        let what = match &self.folder {
            Some(sum) => format!("A folder: {}", sum.describe()),
            None => "A file".to_string(),
        };
        let kind = if self.folder.is_some() { "folder" } else { "file" };
        let sha = self.sha256.iter().map(|b| format!("{b:02x}")).collect::<String>();
        svg_wrap(&self.png, self.width, k, &self.name, self.mode, &what, kind, &sha, "")
    }
}

fn header(name: &str, method: Method, original: u64, payload: &[u8], sha: &[u8; 32], folder: bool) -> Vec<u8> {
    let name = name.as_bytes();
    let name = &name[..name.len().min(1024)];
    let mut h = Vec::with_capacity(64 + name.len());
    h.extend_from_slice(MAGIC);
    h.push(if folder { VERSION } else { FILE_VERSION });
    h.push(method.to_u8());
    h.extend_from_slice(&[folder as u8, 0]);
    h.extend_from_slice(&original.to_le_bytes());
    h.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    h.extend_from_slice(sha);
    h.extend_from_slice(&crc32fast::hash(payload).to_le_bytes());
    h.extend_from_slice(&(name.len() as u16).to_le_bytes());
    h.extend_from_slice(name);
    h
}

fn set_format(enc: &mut png::Encoder<impl std::io::Write>, mode: Mode) {
    enc.set_depth(match mode.bits() {
        1 => png::BitDepth::One,
        2 => png::BitDepth::Two,
        _ => png::BitDepth::Eight,
    });
    match mode.kind() {
        Kind::Gray => enc.set_color(png::ColorType::Grayscale),
        Kind::Rgb => enc.set_color(png::ColorType::Rgb),
        Kind::Indexed => {
            enc.set_color(png::ColorType::Indexed);
            enc.set_palette(mode.palette().into_iter().flatten().collect::<Vec<u8>>());
        }
    }
}

/// An enlarged picture (rows and pixels repeat, so PNG compression helps).
fn to_png(mode: Mode, w: usize, h: usize, stream: &[u8], text: &[(&str, String)], name: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w as u32, h as u32);
        set_format(&mut enc, mode);
        enc.set_compression(png::Compression::Balanced);
        enc.set_filter(png::Filter::Adaptive);
        for (k, v) in text {
            enc.add_text_chunk((*k).to_string(), v.clone()).map_err(|e| e.to_string())?;
        }
        enc.add_itxt_chunk(crate::export::KEY_NAME.to_string(), name.to_string()).map_err(|e| e.to_string())?;
        let mut wr = enc.write_header().map_err(|e| e.to_string())?;
        wr.write_image_data(stream).map_err(|e| e.to_string())?;
        wr.finish().map_err(|e| e.to_string())?;
    }
    Ok(out)
}

fn adler32(data: &[&[u8]]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for part in data {
        for chunk in part.chunks(5552) {
            for &x in chunk {
                a += x as u32;
                b += a;
            }
            a %= 65521;
            b %= 65521;
        }
    }
    (b << 16) | a
}

/// Raw deflate that only takes matches of 5 bytes or more. Right for art
/// shapes: the repeating decoration shrinks to almost nothing, while the
/// random-looking 4-bit data isn't wrongly coded as short, costly matches.
///
/// `cuts` are byte offsets where a new block starts, so each band of the
/// picture gets its own code table (an oscilloscope channel's 16 colours
/// then cost 4 bits, not the 6 that all 64 would).
fn deflate_art(input: &[u8], cuts: &[usize]) -> Vec<u8> {
    use miniz_oxide::deflate::core::{compress, create_comp_flags_from_zip_params, CompressionStrategy, CompressorOxide, TDEFLFlush, TDEFLStatus};
    let flags = create_comp_flags_from_zip_params(6, 0, CompressionStrategy::Filtered as i32);
    let mut c = CompressorOxide::new(flags);
    let mut out = vec![0u8; (input.len() / 2).max(64)];
    let mut at = 0;
    let mut edges: Vec<usize> = cuts.iter().copied().filter(|&e| e > 0 && e < input.len()).collect();
    edges.dedup();
    edges.push(input.len());
    let mut from = 0;
    for (n, &to) in edges.iter().enumerate() {
        let last = n + 1 == edges.len();
        let flush = if last { TDEFLFlush::Finish } else { TDEFLFlush::Sync };
        let mut seg = &input[from..to];
        loop {
            let room = seg.len() + seg.len() / 8 + 1024;
            if out.len() - at < room {
                out.resize(at + room, 0);
            }
            let (status, used, wrote) = compress(&mut c, seg, &mut out[at..], flush);
            at += wrote;
            seg = &seg[used..];
            match status {
                TDEFLStatus::Done => break,
                TDEFLStatus::Okay if seg.is_empty() && !last && out.len() - at > 0 => break,
                TDEFLStatus::Okay => {}
                _ => break,
            }
        }
        from = to;
    }
    out.truncate(at);
    out
}

fn png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    let at = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(body);
    let crc = crc32fast::hash(&out[at..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// A standard PNG written directly. The rows holding packed data are already
/// as small as they get, so they go in as they are (no time spent trying to
/// compress them again); only the pad band after them is compressed, which
/// shrinks it to almost nothing. Any PNG viewer or decoder reads it.
pub(crate) fn write_png(mode: Mode, w: usize, stream: &[u8], data_len: usize, text: &[(&str, String)], name: &str) -> Vec<u8> {
    let bits = mode.bits();
    let row = row_bytes(bits, w);
    let h = stream.len() / row;
    // Art shapes mix data and decoration in every row, so the whole picture is
    // compressed: the 4-bit data pieces still cost about 4 bits each.
    let data_len = if mode.is_art() { 0 } else { data_len };
    let data_rows = if data_len == 0 { 0 } else { data_len.div_ceil(row).clamp(1, h) };
    // Filtered scanlines: data rows as they are (filter 0)…
    let mut plain = Vec::with_capacity(data_rows * (row + 1));
    for y in 0..data_rows {
        plain.push(0);
        plain.extend_from_slice(&stream[y * row..(y + 1) * row]);
    }
    // …and pad rows with the "Up" filter, which turns repeats into zeros.
    let mut pad = Vec::with_capacity((h - data_rows) * (row + 1));
    for y in data_rows..h {
        let cur = &stream[y * row..(y + 1) * row];
        if y == data_rows || mode.is_art() {
            pad.push(0);
            pad.extend_from_slice(cur);
        } else {
            let prev = &stream[(y - 1) * row..y * row];
            pad.push(2);
            pad.extend(cur.iter().zip(prev).map(|(c, p)| c.wrapping_sub(*p)));
        }
    }
    // zlib stream: stored deflate blocks, then a compressed final block run.
    let mut z = Vec::with_capacity(plain.len() + plain.len() / 65535 * 5 + pad.len() / 8 + 64);
    z.extend_from_slice(&[0x78, 0x01]);
    let blocks = plain.chunks(65535).count();
    if plain.is_empty() && pad.is_empty() {
        z.extend_from_slice(&[1, 0, 0, 0xFF, 0xFF]);
    }
    for (i, c) in plain.chunks(65535).enumerate() {
        z.push((i + 1 == blocks && pad.is_empty()) as u8);
        z.extend_from_slice(&(c.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(c.len() as u16)).to_le_bytes());
        z.extend_from_slice(c);
    }
    if !pad.is_empty() {
        let cuts: Vec<usize> = if mode.is_art() && data_rows == 0 {
            crate::dataart2::block_rows(mode, w, h).into_iter().map(|y| y * (row + 1)).collect()
        } else {
            Vec::new()
        };
        z.extend_from_slice(&if mode.is_art() { deflate_art(&pad, &cuts) } else { miniz_oxide::deflate::compress_to_vec(&pad, 6) });
    }
    z.extend_from_slice(&adler32(&[&plain, &pad]).to_be_bytes());

    let mut out = Vec::with_capacity(z.len() + 1024);
    out.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.push(if bits == 24 { 8 } else { bits as u8 });
    ihdr.push(match mode.kind() {
        Kind::Gray => 0,
        Kind::Rgb => 2,
        Kind::Indexed => 3,
    });
    ihdr.extend_from_slice(&[0, 0, 0]);
    png_chunk(&mut out, b"IHDR", &ihdr);
    if mode.kind() == Kind::Indexed {
        png_chunk(&mut out, b"PLTE", &mode.palette().concat());
    }
    for (k, v) in text {
        let mut body = k.as_bytes().to_vec();
        body.push(0);
        body.extend(v.chars().map(|c| if (c as u32) < 256 { c as u8 } else { b'?' }));
        png_chunk(&mut out, b"tEXt", &body);
    }
    let mut itxt = crate::export::KEY_NAME.as_bytes().to_vec();
    itxt.extend_from_slice(&[0, 0, 0, 0, 0]);
    itxt.extend_from_slice(name.as_bytes());
    png_chunk(&mut out, b"iTXt", &itxt);
    png_chunk(&mut out, b"IDAT", &z);
    png_chunk(&mut out, b"IEND", &[]);
    out
}

/// Largest packed data one picture of a set holds: sides stay at most
/// 16384 pixels (so ordinary viewers open them) and memory stays modest.
pub(crate) fn part_cap(mode: Mode) -> usize {
    if mode.is_art() {
        crate::dataart::ART_MAX - 4096
    } else {
        // 64 MB a picture keeps memory use modest (a few hundred MB at most).
        (MAX_SIDE * MAX_SIDE * mode.bits() / 8).min(64 << 20) - 65536
    }
}

/// Pack a file, folder or app into a square picture (or, when it is too big
/// for one picture, a numbered set of pictures in a temporary folder).
pub fn encode(path: &Path, mode: Mode, effort: Effort, progress: Option<&Progress>) -> Result<Encoded, String> {
    encode_to(path, mode, effort, progress, None)
}

/// Like `encode`; a set of pictures (if needed) is written as `out` says.
pub fn encode_to(path: &Path, mode: Mode, effort: Effort, progress: Option<&Progress>, out: Option<crate::dataparts::PartOut>) -> Result<Encoded, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("Can't open it: {e}"))?;
    let stream_it = |out: Option<crate::dataparts::PartOut>| crate::dataparts::encode_stream(path, mode, effort, progress, out);
    if meta.is_file() && meta.len() > MAX_FILE {
        return stream_it(out);
    }
    let plan = if meta.is_dir() { Some(crate::folderpack::Plan::new(path)?) } else { None };
    if plan.as_ref().map(|p| p.archive_len() > MAX_FILE).unwrap_or(false) {
        return stream_it(out);
    }
    let step = |n: u64| {
        if let Some(p) = progress {
            p.done.store(n, Ordering::Relaxed);
        }
    };
    if let Some(p) = progress {
        p.total.store(10, Ordering::Relaxed);
    }
    step(0);
    // A folder or app becomes one archive holding everything inside it.
    let (data, folder) = if let Some(plan) = &plan {
        let mut arc = Vec::with_capacity(plan.archive_len() as usize);
        plan.write_to(&mut arc)?;
        (arc, Some(plan.summary))
    } else {
        (std::fs::read(path).map_err(|e| format!("Couldn't read it: {e}"))?, None)
    };
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
    match encode_bytes(data, name, folder, mode, effort, progress)? {
        Some(enc) => Ok(enc),
        // Too much for one picture in this look: make a set instead.
        None => stream_it(out),
    }
}

/// One picture from bytes in memory; `None` if they don't fit in one.
fn encode_bytes(data: Vec<u8>, name: String, folder: Option<crate::folderpack::Summary>, mode: Mode, effort: Effort, progress: Option<&Progress>) -> Result<Option<Encoded>, String> {
    let step = |n: u64| {
        if let Some(p) = progress {
            p.done.store(n, Ordering::Relaxed);
        }
    };
    let sha: [u8; 32] = Sha256::digest(&data).into();
    let hex: String = sha.iter().map(|b| format!("{b:02x}")).collect();
    let text = vec![
        (KEY_DATAPRINT, VERSION.to_string()),
        (KEY_MODE, mode.id().to_string()),
        (KEY_KIND, if folder.is_some() { "folder" } else { "file" }.to_string()),
        (crate::export::KEY_ALGO, "SHA-256".to_string()),
        (crate::export::KEY_HASH, hex.clone()),
        (crate::export::KEY_SHA256, hex),
        (crate::export::KEY_CREATED, chrono::Local::now().to_rfc3339()),
        (crate::export::KEY_VERSION, env!("CARGO_PKG_VERSION").to_string()),
        ("Software", format!("Zanbaq v{}", env!("CARGO_PKG_VERSION"))),
    ];
    step(1);
    let (method, payload) = crate::filepack::pack(&data, effort, progress);
    step(9);
    let mut bytes = header(&name, method, data.len() as u64, &payload, &sha, folder.is_some());
    bytes.extend_from_slice(&payload);
    drop(payload);
    if bytes.len() > part_cap(mode) {
        return Ok(None);
    }
    let (w, stream) = layout(mode, &bytes)?;
    let png = write_png(mode, w, &stream, bytes.len(), &text, &name);
    let picture_bytes = png.len() as u64;
    step(10);
    Ok(Some(Encoded {
        mode,
        width: w,
        height: w,
        stream,
        png,
        method,
        effort,
        original: data.len() as u64,
        payload: (bytes.len() - 62 - name.len().min(1024)) as u64,
        sha256: sha,
        folder,
        picture_bytes,
        parts: None,
        preview_of: None,
        packed: bytes,
        name,
        text,
        encrypted: None,
    }))
}

// ---------------------------------------------------------------- big inputs

/// Inputs bigger than this are previewed (the first few MB in the chosen
/// look) and packed in full only when saved.
pub const BIG: u64 = 64 << 20;
/// How much of a big input the preview shows.
pub const PREVIEW_BYTES: usize = 4 << 20;

/// A preview of a big file: what it is and how big its pictures will be.
#[derive(Clone, Debug)]
pub struct BigPreview {
    pub path: std::path::PathBuf,
    /// The whole file (or folder archive) in bytes.
    pub total: u64,
    /// Estimated size of the packed data (and so of the pictures).
    pub estimate: u64,
}

/// Size of what Dataprint would pack: the file, or the folder's archive.
pub fn input_size(path: &Path) -> Result<u64, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("Can't open it: {e}"))?;
    if meta.is_dir() {
        Ok(crate::folderpack::Plan::new(path)?.archive_len())
    } else {
        Ok(meta.len())
    }
}

/// Stops a writer after `cap` bytes (to read just the start of something).
struct Capped {
    buf: Vec<u8>,
    cap: usize,
}

impl std::io::Write for Capped {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        let room = self.cap - self.buf.len();
        if room == 0 {
            return Err(std::io::Error::other("enough"));
        }
        let n = room.min(data.len());
        self.buf.extend_from_slice(&data[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Quick estimate of (input size, packed size) from samples (Zstandard on up
/// to three 1-4 MB pieces), without packing the whole.
pub fn estimate_packed(path: &Path) -> Result<(u64, u64), String> {
    use std::io::{Read, Seek, SeekFrom};
    let meta = std::fs::metadata(path).map_err(|e| format!("Can't open it: {e}"))?;
    let (total, slices) = if meta.is_dir() {
        let plan = crate::folderpack::Plan::new(path)?;
        let mut cap = Capped { buf: Vec::with_capacity(PREVIEW_BYTES), cap: PREVIEW_BYTES };
        let _ = plan.write_to(&mut cap);
        (plan.archive_len(), vec![cap.buf])
    } else {
        let mut f = std::fs::File::open(path).map_err(|e| format!("Couldn't read it: {e}"))?;
        let len = meta.len();
        let mut take = |at: u64, n: usize| -> Result<Vec<u8>, String> {
            f.seek(SeekFrom::Start(at)).map_err(|e| e.to_string())?;
            let mut b = Vec::with_capacity(n);
            (&mut f).take(n as u64).read_to_end(&mut b).map_err(|e| e.to_string())?;
            Ok(b)
        };
        let v = if len <= (3 << 20) { vec![take(0, len as usize)?] } else { vec![take(0, 1 << 20)?, take(len / 2, 1 << 20)?, take(len - (1 << 20), 1 << 20)?] };
        (len, v)
    };
    let (raw, packed) = slices.iter().fold((0u64, 0u64), |(r, p), s| {
        let z = zstd::bulk::compress(s, 6).map(|v| v.len()).unwrap_or(s.len());
        (r + s.len() as u64, p + z.min(s.len()) as u64)
    });
    let ratio = if raw == 0 { 1.0 } else { packed as f64 / raw as f64 };
    Ok((total, ((total as f64 * ratio) as u64).max(1)))
}

/// A fast preview of a big file, folder or app: its first few MB in the
/// chosen look, and an estimate of the whole packed size from samples.
pub fn preview_big(path: &Path, mode: Mode, effort: Effort, progress: Option<&Progress>) -> Result<Encoded, String> {
    use std::io::{Read, Seek, SeekFrom};
    if let Some(p) = progress {
        p.total.store(10, Ordering::Relaxed);
    }
    let meta = std::fs::metadata(path).map_err(|e| format!("Can't open it: {e}"))?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
    let (sample, total, folder, slices) = if meta.is_dir() {
        let plan = crate::folderpack::Plan::new(path)?;
        let mut cap = Capped { buf: Vec::with_capacity(PREVIEW_BYTES), cap: PREVIEW_BYTES };
        let _ = plan.write_to(&mut cap);
        let s = cap.buf;
        (s.clone(), plan.archive_len(), Some(plan.summary), vec![s])
    } else {
        let mut f = std::fs::File::open(path).map_err(|e| format!("Couldn't read it: {e}"))?;
        let mut take = |at: u64, n: usize| -> Result<Vec<u8>, String> {
            f.seek(SeekFrom::Start(at)).map_err(|e| e.to_string())?;
            let mut b = Vec::with_capacity(n);
            (&mut f).take(n as u64).read_to_end(&mut b).map_err(|e| e.to_string())?;
            Ok(b)
        };
        let len = meta.len();
        let first = take(0, PREVIEW_BYTES)?;
        let mid = take(len / 2, 1 << 20)?;
        let end = take(len.saturating_sub(1 << 20), 1 << 20)?;
        (first.clone(), len, None, vec![first, mid, end])
    };
    // Estimate how well the whole packs from the samples (quick Zstandard).
    let (raw, packed) = slices.iter().fold((0u64, 0u64), |(r, p), s| {
        let z = zstd::bulk::compress(s, 3).map(|v| v.len()).unwrap_or(s.len());
        (r + s.len() as u64, p + z.min(s.len()) as u64)
    });
    let ratio = if raw == 0 { 1.0 } else { packed as f64 / raw as f64 };
    let estimate = ((total as f64 * ratio) as u64).max(1);
    let mut enc = encode_bytes(sample, name, folder, mode, effort, progress)?.ok_or("Couldn't make the preview.")?;
    enc.original = total;
    enc.preview_of = Some(BigPreview { path: path.to_path_buf(), total, estimate });
    Ok(enc)
}

// ---------------------------------------------------------------- decode

/// A file read back from a picture.
pub struct Recovered {
    pub name: String,
    pub data: Vec<u8>,
    pub method: Method,
    pub mode: Mode,
    pub sha256: [u8; 32],
    /// The enlargement the picture was saved at (1 = its own size).
    pub scale: usize,
    /// `data` is a folder archive (restore it with `folderpack::restore`).
    pub folder: bool,
    /// Set when the picture was encrypted (and was unlocked).
    pub encrypted: Option<crate::seal::Cipher>,
}

const NOT_FILE_DNA: &str = "This picture doesn't hold a file, or it was changed (resized, re-coloured or saved as JPEG).";

/// What a Dataprint picture holds.
pub enum Opened {
    /// One picture with the whole file or folder.
    Single(Recovered),
    /// One picture of a numbered set (the others were found next to it).
    Parts(crate::dataparts::PartSet),
    /// A Deep Dataprint (multi-channel) picture, read as a stream when restored.
    Deep(crate::dataprint_deep::DeepFile),
}

/// Something recovered by streaming: a set of pictures or a Deep Dataprint picture.
pub enum Streamed {
    Set(crate::dataparts::PartSet),
    Deep(crate::dataprint_deep::DeepFile),
}

impl Streamed {
    pub fn name(&self) -> &str {
        match self {
            Streamed::Set(s) => &s.name,
            Streamed::Deep(d) => &d.name,
        }
    }

    pub fn folder(&self) -> bool {
        match self {
            Streamed::Set(s) => s.folder,
            Streamed::Deep(d) => d.folder,
        }
    }

    pub fn original(&self) -> u64 {
        match self {
            Streamed::Set(s) => s.original,
            Streamed::Deep(d) => d.original,
        }
    }

    pub fn sha256(&self) -> [u8; 32] {
        match self {
            Streamed::Set(s) => s.sha256,
            Streamed::Deep(d) => d.sha256,
        }
    }

    /// "8 Colour pictures" or "1 Deep Dataprint picture".
    pub fn describe(&self) -> String {
        match self {
            Streamed::Set(s) => format!("{} {} pictures", s.count, s.mode.label()),
            Streamed::Deep(d) => match d.encrypted {
                Some(c) => format!("1 Deep Dataprint picture ({0} × {0}), decrypted with {1}", d.side, c.label()),
                None => format!("1 Deep Dataprint picture ({0} × {0})", d.side),
            },
        }
    }

    pub fn restore(&self, dest: &Path, merge: bool, progress: Option<&Progress>) -> Result<Option<crate::folderpack::Summary>, String> {
        match self {
            Streamed::Set(s) => s.restore(dest, merge, progress),
            Streamed::Deep(d) => d.restore(dest, merge, progress),
        }
    }
}

impl Opened {
    /// A set or Deep Dataprint picture as one thing to restore (None for a single picture).
    pub fn streamed(self) -> Result<Streamed, Recovered> {
        match self {
            Opened::Single(r) => Err(r),
            Opened::Parts(s) => Ok(Streamed::Set(s)),
            Opened::Deep(d) => Ok(Streamed::Deep(d)),
        }
    }
}

/// Open a Dataprint picture (PNG or SVG): a single picture is read back at
/// once; a picture from a set finds the rest of its set.
pub fn open(path: &Path) -> Result<Opened, String> {
    open_with(path, &crate::seal::Unlock::default())
}

/// Like `open`, unlocking an encrypted picture with a key or password.
pub fn open_with(path: &Path, unlock: &crate::seal::Unlock) -> Result<Opened, String> {
    if crate::dataprint_deep::is_deep(path) {
        return Ok(Opened::Deep(crate::dataprint_deep::DeepFile::open_with(path, unlock)?));
    }
    let png = load_picture(path)?;
    let (stream, mode, scale) = picture_stream(&png)?;
    let (stream, encrypted) = if crate::seal::is_sealed(&stream) {
        let (plain, c) = crate::seal::open_bytes(&stream, unlock)?;
        (plain, Some(c))
    } else {
        (stream, None)
    };
    if encrypted.is_none() && stream[4] == crate::dataparts::PART_VERSION {
        return Ok(Opened::Parts(crate::dataparts::find_set(path, &stream, mode)?));
    }
    let (name, data, method, sha, folder) = read_stream(&stream)?;
    Ok(Opened::Single(Recovered { name, data, method, mode, sha256: sha, scale, folder, encrypted }))
}

/// Is this picture an encrypted Dataprint? (Read from its outside, no key needed.)
#[cfg_attr(not(test), allow(dead_code))]
pub fn is_encrypted(path: &Path) -> bool {
    if crate::dataprint_deep::is_deep(path) {
        return crate::dataprint_deep::is_encrypted(path);
    }
    load_picture(path).ok().and_then(|png| picture_stream(&png).ok()).map(|(s, _, _)| crate::seal::is_sealed(&s)).unwrap_or(false)
}

/// Read a single Dataprint picture back into the exact original file or folder.
#[cfg_attr(not(test), allow(dead_code))]
pub fn decode(path: &Path) -> Result<Recovered, String> {
    match open(path)? {
        Opened::Single(r) => Ok(r),
        Opened::Parts(set) => Err(format!("This picture is one of a set of {} that hold {} together.", set.count, set.name)),
        Opened::Deep(d) => Err(format!("This Deep Dataprint picture holds {}; restore it to a file.", d.name)),
    }
}

/// The PNG of a picture file (an SVG's embedded PNG for SVGs).
pub(crate) fn load_picture(path: &Path) -> Result<Vec<u8>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Couldn't read {}: {e}", path.display()))?;
    if bytes.starts_with(b"\x89PNG") {
        Ok(bytes)
    } else {
        png_inside_svg(&bytes)
    }
}

/// The PNG an SVG Dataprint picture carries.
fn png_inside_svg(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let text = String::from_utf8_lossy(bytes);
    if !text.contains("<svg") {
        return Err("This isn't a PNG or SVG picture.".into());
    }
    let key = "data:image/png;base64,";
    let start = text.find(key).ok_or("This SVG doesn't hold a Dataprint picture.")? + key.len();
    let end = text[start..].find(['"', '\'']).map(|e| start + e).ok_or("This SVG doesn't hold a Dataprint picture.")?;
    base64_decode(&text[start..end]).ok_or_else(|| "The picture inside this SVG is damaged.".to_string())
}

pub(crate) fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let clean: Vec<u8> = s.bytes().filter(|c| !c.is_ascii_whitespace()).collect();
    let body: Vec<u8> = clean.iter().copied().take_while(|c| *c != b'=').collect();
    let mut out = Vec::with_capacity(body.len() * 3 / 4);
    for chunk in body.chunks(4) {
        let mut n = 0u32;
        for (i, c) in chunk.iter().enumerate() {
            n |= val(*c)? << (18 - 6 * i);
        }
        out.push((n >> 16) as u8);
        if chunk.len() > 2 {
            out.push((n >> 8) as u8);
        }
        if chunk.len() > 3 {
            out.push(n as u8);
        }
        if chunk.len() == 1 {
            return None;
        }
    }
    Some(out)
}

/// The data bytes a picture holds (starting with the Dataprint header), its
/// look and the scale it was saved at.
pub(crate) fn picture_stream(bytes: &[u8]) -> Result<(Vec<u8>, Mode, usize), String> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::IDENTITY);
    let mut reader = dec.read_info().map_err(|e| format!("This isn't a readable PNG picture ({e})."))?;
    let (ct, bd) = reader.output_color_type();
    let bits = match (ct, bd) {
        (png::ColorType::Indexed | png::ColorType::Grayscale, png::BitDepth::One) => 1,
        (png::ColorType::Indexed, png::BitDepth::Two) => 2,
        (png::ColorType::Indexed | png::ColorType::Grayscale, png::BitDepth::Eight) => 8,
        (png::ColorType::Rgb, png::BitDepth::Eight) => 24,
        _ => return Err("This picture doesn't hold a file (it isn't a Dataprint picture).".into()),
    };
    let info = reader.info();
    let (w2, h2) = (info.width as usize, info.height as usize);
    let text = |key: &str| info.uncompressed_latin1_text.iter().find(|t| t.keyword == key).map(|t| t.text.clone());
    let palette: Option<Vec<u8>> = info.palette.as_ref().map(|p| p.to_vec());
    // Which look it is: as written inside, else by its colours.
    let mode = text(KEY_MODE)
        .and_then(|m| Mode::from_name(&m))
        .filter(|m| m.bits() == bits)
        .or_else(|| {
            Mode::ALL.into_iter().find(|m| {
                m.bits() == bits
                    && match (m.kind(), &palette) {
                        (Kind::Indexed, Some(p)) => m.palette().concat() == *p,
                        (Kind::Indexed, None) => false,
                        (_, Some(_)) => false,
                        (_, None) => (ct == png::ColorType::Rgb) == (m.kind() == Kind::Rgb),
                    }
            })
        })
        .unwrap_or(match bits {
            1 => Mode::Binary,
            2 => Mode::Bases,
            8 => Mode::Gray,
            _ => Mode::Color,
        });
    let stated: Option<usize> = text(KEY_SCALE).and_then(|s| s.trim().parse().ok()).filter(|k| (1..=64).contains(k));
    let mut buf = vec![0u8; reader.output_buffer_size().ok_or("The picture is too large.")?];
    let frame = reader
        .next_frame(&mut buf)
        .map_err(|_| "The picture is damaged and can't be read, so the file can't be recovered.".to_string())?;
    let big = &buf[..frame.buffer_size()];

    // The scale it was saved at: as written inside, else the first that
    // brings the header's magic back.
    let mut scales: Vec<usize> = stated.into_iter().collect();
    scales.extend([1, 2, 4, 8, 16, 3, 5, 6]);
    let row2 = row_bytes(bits, w2);
    let mut last_err = NOT_FILE_DNA.to_string();
    let mut tried = Vec::new();
    for k in scales {
        if tried.contains(&k) || w2 % k != 0 || h2 % k != 0 || w2 / k == 0 {
            continue;
        }
        tried.push(k);
        if !mode.is_art() {
            let first = shrink(bits, w2, 1, &big[..row2], k);
            if first.len() < 4 || (&first[..4] != MAGIC && !crate::seal::is_sealed(&first)) {
                continue;
            }
        }
        let mut stream = shrink(bits, w2, h2, big, k);
        if mode.is_art() {
            if w2 != h2 {
                continue;
            }
            stream = crate::dataart::extract(mode, w2 / k, &stream);
            if stream.len() < 4 || (&stream[..4] != MAGIC && !crate::seal::is_sealed(&stream)) {
                continue;
            }
        }
        if crate::seal::is_sealed(&stream) {
            return Ok((stream, mode, k));
        }
        if stream.len() < 8 || &stream[..4] != MAGIC {
            continue;
        }
        if stream[4] == 0 || stream[4] > crate::dataparts::PART_VERSION {
            last_err = "This Dataprint picture was made by a newer Zanbaq.".into();
            continue;
        }
        return Ok((stream, mode, k));
    }
    Err(last_err)
}

/// Header + packed data → the original file, checked.
fn read_stream(stream: &[u8]) -> Result<(String, Vec<u8>, Method, [u8; 32], bool), String> {
    let bad = || NOT_FILE_DNA.to_string();
    if stream.len() < 64 || &stream[..4] != MAGIC {
        return Err(bad());
    }
    if stream[4] == 0 || stream[4] > VERSION {
        return Err("This Dataprint picture was made by a newer Zanbaq.".into());
    }
    let method = Method::from_u8(stream[5]).ok_or_else(bad)?;
    let u64_at = |i: usize| u64::from_le_bytes(stream[i..i + 8].try_into().unwrap());
    let original = u64_at(8);
    let payload_len = u64_at(16);
    let mut sha = [0u8; 32];
    sha.copy_from_slice(&stream[24..56]);
    let crc = u32::from_le_bytes(stream[56..60].try_into().unwrap());
    let name_len = u16::from_le_bytes(stream[60..62].try_into().unwrap()) as usize;
    let start = 62 + name_len;
    if original > MAX_FILE || payload_len > stream.len() as u64 || start + payload_len as usize > stream.len() {
        return Err(bad());
    }
    let name = String::from_utf8_lossy(&stream[62..start]).into_owned();
    let payload = &stream[start..start + payload_len as usize];
    if crc32fast::hash(payload) != crc {
        return Err("The picture is damaged: its checksum doesn't match, so the file can't be trusted.".into());
    }
    let data = crate::filepack::unpack(method, payload, original as usize)?;
    if data.len() as u64 != original {
        return Err("The recovered file has the wrong size, so it was refused.".into());
    }
    let check: [u8; 32] = Sha256::digest(&data).into();
    if check != sha {
        return Err("The recovered file's SHA-256 doesn't match, so it was refused.".into());
    }
    let name = std::path::Path::new(&name)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "recovered-file".into());
    let folder = stream[4] >= 4 && stream[6] & 1 == 1;
    if folder && !crate::folderpack::is_archive(&data) {
        return Err("The folder inside the picture is damaged.".into());
    }
    Ok((name, data, method, sha, folder))
}

// ---------------------------------------------------------------- screen

/// An RGBA picture for the screen, at most `max` pixels on its longer side.
pub fn preview(enc: &Encoded, max: usize) -> (usize, usize, Vec<u8>) {
    let (w, h) = (enc.width, enc.height);
    let bits = enc.mode.bits();
    let row = row_bytes(bits, w);
    let paint = Painter::new(enc.mode);
    let f = (w.max(h) as f32 / max as f32).max(1.0);
    let (pw, ph) = (((w as f32 / f).round() as usize).max(1), ((h as f32 / f).round() as usize).max(1));
    let mut rgba = Vec::with_capacity(pw * ph * 4);
    for py in 0..ph {
        for px in 0..pw {
            let x = ((px as f32 * f) as usize).min(w - 1);
            let y = ((py as f32 * f) as usize).min(h - 1);
            let c = paint.rgb(get_px(&enc.stream, bits, row, x, y));
            rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    (pw, ph, rgba)
}

/// A small sample of what a look is like, made from some bytes (for the
/// gallery): data pixels on top, the look's pad band underneath.
pub fn sample(mode: Mode, bytes: &[u8], size: usize) -> Vec<u8> {
    if mode.is_art() {
        let pal = mode.palette();
        return crate::dataart::sample(mode, bytes, size)
            .into_iter()
            .flat_map(|i| {
                let c = pal[i as usize];
                [c[0], c[1], c[2], 255]
            })
            .collect();
    }
    let bits = mode.bits();
    let cells = match bits {
        1 => 24,
        2 => 16,
        _ => 10,
    };
    let row = row_bytes(bits, cells);
    let stream: Vec<u8> = (0..row * cells).map(|i| bytes[i % bytes.len()].rotate_left((i / bytes.len()) as u32)).collect();
    let data_rows = cells * 3 / 4;
    let paint = Painter::new(mode);
    let mut rgba = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let (cx, cy) = (x * cells / size, y * cells / size);
            let v = if cy < data_rows { get_px(&stream, bits, row, cx, cy) } else { pad_value(mode, cx, cy, cells) };
            let c = paint.rgb(v);
            rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    rgba
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(mode: Mode, data: &[u8], k: usize) {
        let dir = std::env::temp_dir().join(format!("zanbaq-test-{}-{}-{}", mode.id(), data.len(), k));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("input.bin");
        std::fs::write(&src, data).unwrap();
        let enc = encode(&src, mode, Effort::Fast, None).unwrap();
        assert_eq!(enc.width % STEP, 0);
        assert_eq!(enc.width, enc.height);
        let pic = dir.join("pic.png");
        std::fs::write(&pic, enc.png_at(k).unwrap()).unwrap();
        let rec = decode(&pic).unwrap();
        assert_eq!(rec.data, data, "{mode:?} ×{k}");
        assert_eq!(rec.mode, mode);
        assert_eq!(rec.scale, k);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn encrypted_looks_round_trip() {
        let dir = std::env::temp_dir().join(format!("zanbaq-test-sealed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let data: Vec<u8> = (0..40_000u32).flat_map(|i| format!("{i} secret\n").into_bytes()).collect();
        let src = dir.join("secret.txt");
        std::fs::write(&src, &data).unwrap();
        let me = crate::keys::SecretKey::generate("Me");
        for (mode, cipher) in [(Mode::Bases, crate::seal::Cipher::XChaCha20Poly1305), (Mode::LilyGold, crate::seal::Cipher::Aes256Gcm), (Mode::WaveMesh, crate::seal::Cipher::XChaCha20Poly1305), (Mode::Color, crate::seal::Cipher::Aes256Gcm)] {
            let enc = encode(&src, mode, Effort::Fast, None).unwrap();
            let spec = crate::seal::Spec { cipher, password: Some(zeroize::Zeroizing::new("pass phrase".into())), recipients: vec![me.public.clone()] };
            let sealed = enc.sealed(&spec).unwrap();
            for k in [1, 2] {
                let pic = dir.join(format!("{}-{k}.png", mode.id()));
                std::fs::write(&pic, sealed.png_at(k).unwrap()).unwrap();
                assert!(is_encrypted(&pic));
                // Nothing about the file is written outside.
                let png = std::fs::read(&pic).unwrap();
                assert!(!png.windows(6).any(|w| w == b"secret"));
                assert!(matches!(open(&pic), Err(e) if e == crate::seal::NEEDS_PASSWORD));
                for unlock in [crate::seal::Unlock { password: Some("pass phrase"), keys: &[] }, crate::seal::Unlock { password: None, keys: std::slice::from_ref(&me) }] {
                    let Opened::Single(rec) = open_with(&pic, &unlock).unwrap() else { panic!("one picture") };
                    assert_eq!(rec.data, data, "{mode:?}");
                    assert_eq!(rec.name, "secret.txt");
                    assert_eq!(rec.encrypted, Some(cipher));
                }
                assert!(open_with(&pic, &crate::seal::Unlock { password: Some("nope"), keys: &[] }).is_err());
            }
            let svg = dir.join("s.svg");
            std::fs::write(&svg, sealed.svg_at(2)).unwrap();
            let Opened::Single(rec) = open_with(&svg, &crate::seal::Unlock { password: Some("pass phrase"), keys: &[] }).unwrap() else { panic!() };
            assert_eq!(rec.data, data);
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn every_look_round_trips() {
        let text: Vec<u8> = (0..30_000).flat_map(|i| format!("line {i}: the quick brown fox\n").into_bytes()).take(60_000).collect();
        let noise: Vec<u8> = (0..5_001u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
        for m in Mode::ALL {
            round_trip(m, &text, 1);
            round_trip(m, &noise, 1);
        }
        for k in [2, 4, 8] {
            round_trip(Mode::Bases, &text, k);
            round_trip(Mode::Mint, &noise, k);
            round_trip(Mode::Aurora, &noise, k);
            round_trip(Mode::Color, &text, k);
            round_trip(Mode::Helix, &noise, k);
            round_trip(Mode::Orbit, &text, k);
        }
        round_trip(Mode::Pastel, &[], 1);
        round_trip(Mode::Ocean, &[7], 2);
    }

    #[test]
    fn relook_and_smallest_round_trip() {
        let dir = std::env::temp_dir().join("zanbaq-test-relook");
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("input.txt");
        let data: Vec<u8> = (0..40_000).flat_map(|i| format!("{i},{},{}\n", i * 7, i % 13).into_bytes()).collect();
        std::fs::write(&src, &data).unwrap();
        let enc = encode(&src, Mode::Bases, Effort::Smallest, None).unwrap();
        for m in Mode::ALL {
            let other = enc.relook(m).unwrap();
            let pic = dir.join(format!("{}.png", m.id()));
            std::fs::write(&pic, &other.png).unwrap();
            let rec = decode(&pic).unwrap();
            assert_eq!(rec.data, data);
            assert_eq!(rec.mode, m);
        }
        std::fs::remove_dir_all(&dir).ok();
    }
}
