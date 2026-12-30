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

//! Saving the fingerprint as an SVG vector picture (sharp at any size), and
//! reading one back. The vector drawing follows the same recipe as the pixel
//! renderer in `render.rs`; the DNA (hash, hash type, content profile) is stored
//! in the SVG's <metadata> so the picture can be checked and redrawn later.

use crate::dna::{self, Algo, Analysis, Kind, PROFILE_LEN};
use crate::export::{caption_lines, LabelOptions};
use crate::label::{self, Face};
use crate::render::{mix, palette_at, params, profile_at, scale, Params, BASE_COLORS};
use crate::export::ExportOptions;
use crate::looks::{Backdrop, Tone};
use crate::styles::Style;
use std::f32::consts::{PI, TAU};
use std::fmt::Write as _;

/// Drawing units: the emblem is laid out on a 1024-wide canvas.
const W: f32 = 1024.0;
const C: f32 = W * 0.5;
const R: f32 = W * 0.5 * 0.9;

fn col(c: [f32; 3]) -> String {
    let b = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", b(c[0]), b(c[1]), b(c[2]))
}

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

fn unesc(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// Point at radius `r` (emblem units) and turn `t` (0..1, clockwise from the top).
fn polar(r: f32, t: f32) -> (f32, f32) {
    let a = t * TAU;
    (C + r * R * a.sin(), C - r * R * a.cos())
}

/// A ring slice from turn `t0` to `t1` between radii `ri` and `ro`.
fn sector(ri: f32, ro: f32, t0: f32, t1: f32) -> String {
    let large = if t1 - t0 > 0.5 { 1 } else { 0 };
    let (x0, y0) = polar(ro, t0);
    let (x1, y1) = polar(ro, t1);
    let (x2, y2) = polar(ri, t1);
    let (x3, y3) = polar(ri, t0);
    format!(
        "M{x0:.2} {y0:.2}A{a:.2} {a:.2} 0 {large} 1 {x1:.2} {y1:.2}L{x2:.2} {y2:.2}A{b:.2} {b:.2} 0 {large} 0 {x3:.2} {y3:.2}Z",
        a = ro * R,
        b = ri * R
    )
}

fn ring_ticks(out: &mut String, n: usize, ri: f32, ro: f32, lo: f32, hi: f32, style: impl Fn(usize) -> Option<String>) {
    for i in 0..n {
        if let Some(st) = style(i) {
            let t0 = (i as f32 + lo) / n as f32;
            let t1 = (i as f32 + hi) / n as f32;
            let _ = writeln!(out, "<path d=\"{}\" {st}/>", sector(ri, ro, t0, t1));
        }
    }
}

/// Distance function of the ridge field and its slope, as in the pixel renderer.
fn ridge_d(p: &Params, rr: f32, a: f32) -> (f32, f32) {
    let mut d = rr;
    let mut dd = 1.0;
    for w in &p.warps {
        let arg = w.n * a + w.phase + w.rf * rr;
        let (s, c) = arg.sin_cos();
        d += w.amp * s * (0.4 + rr);
        dd += w.amp * (c * w.rf * (0.4 + rr) + s);
    }
    (d, dd.max(0.2))
}

fn ridges(out: &mut String, p: &Params) {
    const N: usize = 360;
    const SEG: usize = 12;
    let k0 = (0.08 * p.freq).floor() as i32 - 3;
    let k1 = (0.75 * p.freq).ceil() as i32 + 3;
    for k in k0..=k1 {
        // Centre line and half-width of ridge k at each angle around the whorl centre.
        let mut outer = Vec::with_capacity(N + 1);
        let mut inner = Vec::with_capacity(N + 1);
        let mut mids = Vec::with_capacity(N + 1);
        for i in 0..=N {
            let a = -PI + TAU * i as f32 / N as f32;
            let target = (k as f32 - p.spiral * a / TAU) / p.freq;
            let mut rr = target.max(0.0);
            for _ in 0..8 {
                let (d, dd) = ridge_d(p, rr, a);
                rr = (rr - (d - target) / dd).max(0.0);
            }
            let (_, dd) = ridge_d(p, rr, a);
            let (u, v) = (p.center.0 + rr * a.cos(), p.center.1 + rr * a.sin());
            let t = (u.atan2(-v) / TAU).rem_euclid(1.0);
            let thr = 0.78 - 0.42 * profile_at(p, t);
            let hw = (2.0 * thr - 1.0).clamp(-1.0, 1.0).acos() / TAU / (p.freq * dd);
            let pt = |r: f32| {
                let (u, v) = (p.center.0 + r * a.cos(), p.center.1 + r * a.sin());
                (C + u * R, C + v * R)
            };
            outer.push(pt(rr + hw));
            inner.push(pt((rr - hw).max(0.0)));
            mids.push(((u * u + v * v).sqrt(), t));
        }
        for s in (0..N).step_by(SEG) {
            let e = (s + SEG).min(N);
            let (r, t) = mids[(s + e) / 2];
            if !(0.13..0.69).contains(&r) {
                continue;
            }
            let ct = r * 1.4 + 0.12 * (p.color_m * t * TAU + p.color_phase).sin();
            let mut d = String::new();
            for (j, (x, y)) in outer[s..=e].iter().enumerate() {
                let _ = write!(d, "{}{x:.1} {y:.1}", if j == 0 { "M" } else { "L" });
            }
            for (x, y) in inner[s..=e].iter().rev() {
                let _ = write!(d, "L{x:.1} {y:.1}");
            }
            let _ = writeln!(out, "<path d=\"{d}Z\" fill=\"{}\"/>", col(palette_at(p, ct)));
        }
    }
}

/// Build the SVG text. `display` is the width it asks to be shown at.
/// Build the SVG text. Classic is drawn with shapes, so it stays sharp at any
/// size; the other styles are stored as a high-resolution picture inside it.
pub fn build(
    a: &Analysis,
    opts: &ExportOptions,
    when: &chrono::DateTime<chrono::Local>,
    display: usize,
    progress: Option<&dna::Progress>,
) -> Result<String, String> {
    let style = opts.style;
    // Classic on its own or a see-through background, in full colour, is drawn
    // with shapes; everything else is stored as a high-resolution picture.
    let vector = style == Style::Classic
        && matches!(opts.background, Backdrop::Original | Backdrop::Transparent)
        && opts.tone == Tone::Color;
    let raster = if vector {
        None
    } else {
        let px = display.clamp(1024, 4096);
        let art = crate::looks::draw(a, px, style, opts.background, opts.tone, progress);
        let bytes = crate::export::encode_png([art.size, art.size], &art.rgba)?;
        Some(format!("data:image/png;base64,{}", base64(&bytes)))
    };
    Ok(build_svg(a, &opts.label, when, display, opts.background, opts.tone, style, raster))
}

pub(crate) fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn build_svg(
    a: &Analysis,
    opts: &LabelOptions,
    when: &chrono::DateTime<chrono::Local>,
    display: usize,
    backdrop: Backdrop,
    tone: Tone,
    style: Style,
    raster: Option<String>,
) -> String {
    let p = params(a);
    let transparent = backdrop == Backdrop::Transparent;
    let lines = if opts.any() { caption_lines(a, opts, when, backdrop.light_caption()) } else { Vec::new() };
    let (laid, band, pad) = if lines.is_empty() { (Vec::new(), 0.0, 0.0) } else { label::layout(&lines, W) };
    let h = W + band;
    let mut s = String::with_capacity(400_000);
    let _ = writeln!(
        s,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {W} {h:.0}\">",
        display,
        (display as f32 * h / W).round()
    );

    // The DNA, so the picture can be checked and redrawn later.
    let q = |v: &[f32]| v.iter().map(|x| format!("{:02x}", (x.clamp(0.0, 1.0) * 255.0).round() as u8)).collect::<String>();
    let mut label_parts = Vec::new();
    for (on, n) in [(opts.name, "name"), (opts.hash, "hash"), (opts.time, "time"), (opts.credit, "app")] {
        if on {
            label_parts.push(n);
        }
    }
    let _ = writeln!(
        s,
        "<title>Zanbaq fingerprint of {}</title>\n<metadata><zanbaq version=\"{}\" algorithm=\"{}\" hash=\"{}\" name=\"{}\" created=\"{}\" kind=\"{}\" bytes=\"{}\" files=\"{}\" entropy=\"{:.4}\" profile=\"{}\" histogram=\"{}\" label=\"{}\" background=\"{}\" tone=\"{}\" style=\"{}\"/></metadata>",
        esc(&a.name),
        env!("CARGO_PKG_VERSION"),
        a.algo.label(),
        a.hex(),
        esc(&a.name),
        when.to_rfc3339(),
        a.kind.label(),
        a.size,
        a.files,
        a.entropy,
        q(&a.profile),
        q(&a.histogram),
        label_parts.join(","),
        backdrop.id(),
        tone.id(),
        style.id()
    );

    // Gradients, clip paths and masks.
    let face = p.face;
    let _ = writeln!(
        s,
        "<defs>\
<radialGradient id=\"bg\" gradientUnits=\"userSpaceOnUse\" cx=\"{C}\" cy=\"{C}\" r=\"{r14}\"><stop offset=\"0\" stop-color=\"{bg0}\"/><stop offset=\"1\" stop-color=\"{bg1}\"/></radialGradient>\
<radialGradient id=\"halo\" gradientUnits=\"userSpaceOnUse\" cx=\"{C}\" cy=\"{C}\" r=\"{r11}\"><stop offset=\"0.89\" stop-color=\"{p0}\" stop-opacity=\"{halo_op}\"/><stop offset=\"1\" stop-color=\"{p0}\" stop-opacity=\"0\"/></radialGradient>\
<radialGradient id=\"face\" gradientUnits=\"userSpaceOnUse\" cx=\"{C}\" cy=\"{C}\" r=\"{R}\"><stop offset=\"0\" stop-color=\"{f0}\"/><stop offset=\"1\" stop-color=\"{f1}\"/></radialGradient>\
<radialGradient id=\"barshade\" gradientUnits=\"userSpaceOnUse\" cx=\"{C}\" cy=\"{C}\" r=\"{rb}\"><stop offset=\"0.831\" stop-color=\"#000\" stop-opacity=\"0.45\"/><stop offset=\"0.942\" stop-color=\"#000\" stop-opacity=\"0\"/></radialGradient>\
<radialGradient id=\"fadeg\" gradientUnits=\"userSpaceOnUse\" cx=\"{C}\" cy=\"{C}\" r=\"{rf}\"><stop offset=\"0.244\" stop-color=\"#000\"/><stop offset=\"0.328\" stop-color=\"#fff\"/><stop offset=\"0.916\" stop-color=\"#fff\"/><stop offset=\"1\" stop-color=\"#000\"/></radialGradient>\
<mask id=\"fade\" maskUnits=\"userSpaceOnUse\" x=\"0\" y=\"0\" width=\"{W}\" height=\"{W}\"><rect width=\"{W}\" height=\"{W}\" fill=\"#000\"/><circle cx=\"{C}\" cy=\"{C}\" r=\"{rf}\" fill=\"url(#fadeg)\"/></mask>\
<radialGradient id=\"core\" cx=\"0.5\" cy=\"0.5\" r=\"0.5\"><stop offset=\"0\" stop-color=\"{p1}\"/><stop offset=\"0.72\" stop-color=\"{cm}\"/><stop offset=\"1\" stop-color=\"{ce}\"/></radialGradient>\
<radialGradient id=\"dot\" cx=\"0.5\" cy=\"0.5\" r=\"0.5\"><stop offset=\"0\" stop-color=\"#fff\"/><stop offset=\"1\" stop-color=\"{de}\"/></radialGradient>\
</defs>",
        r14 = 1.4 * R,
        halo_op = if transparent { 0.35 } else { 0.18 },
        r11 = 1.1 * R,
        rb = 0.842 * R,
        rf = 0.655 * R,
        bg0 = col(scale(p.bg, 1.25)),
        bg1 = col(scale(p.bg, 0.62)),
        p0 = col(p.palette[0]),
        p1 = col(p.palette[1]),
        f0 = col(face),
        f1 = col(scale(face, 0.75)),
        cm = col(mix(p.palette[1], p.palette[0], 0.85)),
        ce = col(scale(p.palette[0], 0.55)),
        de = col(mix([1.0, 1.0, 1.0], p.palette[0], 0.6)),
    );

    if let Some(uri) = &raster {
        // Other styles: the picture itself, drawn at high resolution.
        let _ = writeln!(s, "<image x=\"0\" y=\"0\" width=\"{W}\" height=\"{W}\" href=\"{uri}\"/>");
    } else {
        // Background, halo and face.
        if !transparent {
            let _ = writeln!(s, "<rect width=\"{W}\" height=\"{h:.0}\" fill=\"url(#bg)\"/>");
        }
        let _ = writeln!(s, "<circle cx=\"{C}\" cy=\"{C}\" r=\"{:.2}\" fill=\"url(#halo)\"/>", 1.1 * R);
        let _ = writeln!(s, "<circle cx=\"{C}\" cy=\"{C}\" r=\"{:.2}\" fill=\"url(#face)\"/>", 0.99 * R);

        // Fingerprint ridges, faded in and out at the edges.
        s.push_str("<g mask=\"url(#fade)\" fill-opacity=\"0.95\">\n");
        ridges(&mut s, &p);
        s.push_str("</g>\n");

        // Guide circles.
        for (rc, w, k) in [(0.95, 0.0016, 0.35), (0.85, 0.0016, 0.35), (0.66, 0.002, 0.5), (0.155, 0.002, 0.6)] {
            let _ = writeln!(
                s,
                "<circle cx=\"{C}\" cy=\"{C}\" r=\"{:.2}\" fill=\"none\" stroke=\"{}\" stroke-opacity=\"{k}\" stroke-width=\"{:.2}\"/>",
                rc * R,
                col(p.palette[0]),
                2.0 * w * R
            );
        }

        // Spectrum: how often each byte value appears.
        let p2 = col(p.palette[2]);
        ring_ticks(&mut s, 256, 0.672, 0.692, 0.2, 0.8, |i| {
            Some(format!("fill=\"{p2}\" fill-opacity=\"{:.3}\"", 0.12 + 0.88 * p.histogram[i]))
        });

        // Wave ring: one bar per slice of the content, shaded towards the centre.
        let mut bars = String::new();
        for i in 0..PROFILE_LEN {
            let val = p.profile[i];
            let t0 = (i as f32 + 0.18) / PROFILE_LEN as f32;
            let t1 = (i as f32 + 0.82) / PROFILE_LEN as f32;
            let d = sector(0.70, 0.70 + 0.01 + 0.13 * val, t0, t1);
            let _ = writeln!(s, "<path d=\"{d}\" fill=\"{}\"/>", col(mix(p.palette[1], p.palette[2], val)));
            let _ = write!(bars, "<path d=\"{d}\"/>");
        }
        let _ = writeln!(
            s,
            "<clipPath id=\"bars\">{bars}</clipPath><g clip-path=\"url(#bars)\"><circle cx=\"{C}\" cy=\"{C}\" r=\"{:.2}\" fill=\"url(#barshade)\"/></g>",
            0.842 * R
        );

        // DNA ring: every base of the hash, with its matching strand inside.
        let nb = p.bases.len();
        let mid = col(mix(face, [1.0, 1.0, 1.0], 0.25));
        ring_ticks(&mut s, nb, 0.902, 0.942, 0.09, 0.91, |i| Some(format!("fill=\"{}\"", col(scale(BASE_COLORS[p.bases[i] as usize], 0.9)))));
        ring_ticks(&mut s, nb, 0.898, 0.902, 0.09, 0.91, |_| Some(format!("fill=\"{mid}\"")));
        ring_ticks(&mut s, nb, 0.858, 0.898, 0.09, 0.91, |i| {
            Some(format!("fill=\"{}\"", col(scale(BASE_COLORS[3 - p.bases[i] as usize], 0.55))))
        });

        // Bit ring: every bit of the hash.
        let on = col(mix(p.palette[0], [1.0, 1.0, 1.0], 0.35));
        let off = col(scale(face, 1.9));
        let n = p.bits.len();
        ring_ticks(&mut s, n, 0.955, 0.982, 0.14, 0.86, |i| Some(format!("fill=\"{}\"", if p.bits[i] { &on } else { &off })));

        // Start marker.
        let _ = writeln!(s, "<path d=\"{}\" fill=\"#fff\"/>", sector(0.988, 1.0, -0.004, 0.004));

        // Core rosette with its outline and centre dot.
        let petal = |t: f32, extra: f32| {
            let pr = 0.125 * (0.7 + 0.3 * (p.petals * t * TAU * 0.5 + p.petal_phase).cos().abs()) + extra;
            polar(pr, t)
        };
        for (extra, style) in [
            (0.003, format!("fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\"", col(mix(face, p.palette[2], 0.6)), 0.006 * R)),
            (0.0, "fill=\"url(#core)\"".to_string()),
        ] {
            let mut d = String::new();
            for i in 0..=360 {
                let (x, y) = petal(i as f32 / 360.0, extra);
                let _ = write!(d, "{}{x:.1} {y:.1}", if i == 0 { "M" } else { "L" });
            }
            let _ = writeln!(s, "<path d=\"{d}Z\" {style}/>");
        }
        let _ = writeln!(s, "<circle cx=\"{C}\" cy=\"{C}\" r=\"{:.2}\" fill=\"url(#dot)\"/>", 0.03 * R);

    }

    // Caption underneath.
    if !laid.is_empty() {
        if transparent {
            let _ = writeln!(
                s,
                "<rect x=\"{pad}\" y=\"{}\" width=\"{}\" height=\"1\" fill=\"#8c8c8c\" fill-opacity=\"0.35\"/>",
                W + 1.0,
                W - 2.0 * pad
            );
        } else {
            let _ = writeln!(
                s,
                "<rect y=\"{W}\" width=\"{W}\" height=\"{band:.0}\" fill=\"{}\"/><rect x=\"{pad}\" y=\"{}\" width=\"{}\" height=\"1\" fill=\"{}\"/>",
                col(backdrop.color().unwrap_or(scale(p.bg, 0.62))),
                W + 1.0,
                W - 2.0 * pad,
                col(scale(p.bg, 0.62).map(|x| x + 40.0 / 255.0))
            );
        }
        for l in &laid {
            let family = match l.face {
                Face::Sans => "Ubuntu, 'Segoe UI', 'Helvetica Neue', Arial, sans-serif",
                Face::Mono => "Hack, Menlo, Consolas, 'DejaVu Sans Mono', monospace",
            };
            let _ = writeln!(
                s,
                "<text x=\"{C}\" y=\"{:.1}\" text-anchor=\"middle\" font-family=\"{family}\" font-size=\"{:.1}\" fill=\"rgb({},{},{})\">{}</text>",
                W + l.baseline,
                l.size,
                l.color[0],
                l.color[1],
                l.color[2],
                esc(&l.text)
            );
        }
    }
    s.push_str("</svg>\n");
    s
}

/// What a saved SVG fingerprint says about itself.
pub struct SvgInfo {
    pub analysis: Option<Analysis>,
    pub hash: Option<Vec<u8>>,
    pub algo: Option<Algo>,
    pub name: Option<String>,
    pub version: Option<String>,
    pub created: Option<String>,
    pub label: LabelOptions,
    pub background: Backdrop,
    pub tone: Tone,
    pub style: Style,
}

/// Read the DNA stored in a Zanbaq SVG.
pub fn parse(text: &str) -> Result<SvgInfo, String> {
    if !text.contains("<svg") {
        return Err("This isn't an SVG picture.".into());
    }
    let mut info = SvgInfo {
        analysis: None,
        hash: None,
        algo: None,
        name: None,
        version: None,
        created: None,
        label: LabelOptions { name: false, hash: false, time: false, credit: false },
        background: Backdrop::Original,
        tone: Tone::Color,
        style: Style::Classic,
    };
    let Some(start) = text.find("<zanbaq ") else { return Ok(info) };
    let rest = &text[start + "<zanbaq".len()..];
    let end = rest.find("/>").or_else(|| rest.find('>')).unwrap_or(rest.len());
    let mut attrs = std::collections::HashMap::new();
    let mut s = &rest[..end];
    while let Some(eq) = s.find("=\"") {
        let key = s[..eq].trim().to_string();
        let after = &s[eq + 2..];
        let Some(close) = after.find('"') else { break };
        attrs.insert(key, unesc(&after[..close]));
        s = &after[close + 1..];
    }
    let get = |k: &str| attrs.get(k).cloned();
    info.hash = get("hash").and_then(|h| dna::parse_hex(&h));
    info.algo = get("algorithm").and_then(|a| Algo::from_label(&a)).filter(|a| info.hash.as_ref().map(|h| h.len() == a.len()).unwrap_or(false));
    info.name = get("name");
    info.version = get("version");
    info.created = get("created");
    info.background = get("background").and_then(|b| Backdrop::from_name(&b)).unwrap_or_default();
    info.tone = get("tone").and_then(|t| Tone::from_name(&t)).unwrap_or_default();
    info.style = get("style").and_then(|s| Style::from_name(&s)).unwrap_or_default();
    let label = get("label").unwrap_or_default();
    info.label = LabelOptions {
        name: label.contains("name"),
        hash: label.contains("hash"),
        time: label.contains("time"),
        credit: label.contains("app"),
    };
    let unq = |k: &str| -> Vec<f32> {
        get(k).and_then(|h| dna::parse_hex(&h)).map(|b| b.iter().map(|x| *x as f32 / 255.0).collect()).unwrap_or_default()
    };
    if let Some(hash) = &info.hash {
        let algo = info.algo.or_else(|| Algo::with_len(hash.len()).first().copied()).unwrap_or(Algo::Sha256);
        let kind = match get("kind").as_deref() {
            Some("Folder") => Kind::Folder,
            Some("App bundle") => Kind::App,
            _ => Kind::File,
        };
        let mut a = Analysis {
            name: info.name.clone().unwrap_or_default(),
            path: Default::default(),
            kind,
            size: get("bytes").and_then(|v| v.parse().ok()).unwrap_or(0),
            files: get("files").and_then(|v| v.parse().ok()).unwrap_or(1),
            algo,
            digest: hash.clone(),
            hashes: Vec::new(),
            entropy: get("entropy").and_then(|v| v.parse().ok()).unwrap_or(0.0),
            profile: unq("profile"),
            histogram: unq("histogram"),
        };
        a.profile.resize(PROFILE_LEN, 0.0);
        a.histogram.resize(256, 0.0);
        a.hashes = vec![(algo, hash.clone())];
        info.analysis = Some(a);
    }
    Ok(info)
}
