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

//! Colours, buttons and layout helpers shared by the window.

use crate::dna::{self, Algo};
use crate::render::BASE_COLORS;
use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Layout, Margin, Pos2, Rect, RichText, Stroke, TextureHandle, UiBuilder, Vec2,
};

/// The interface colours for one theme.
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub card_hi: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    /// The accent for text and thin lines (darker than `accent` where the
    /// accent itself is too light to read on the page).
    pub accent_ink: Color32,
    pub accent_2: Color32,
    pub good: Color32,
    pub warn: Color32,
    pub bad: Color32,
    /// Text drawn on the accent colour.
    pub on_accent: Color32,
    pub hover: Color32,
    pub pressed: Color32,
}

pub static DARK: Palette = Palette {
    bg: Color32::from_rgb(10, 14, 24),
    panel: Color32::from_rgb(15, 21, 35),
    card: Color32::from_rgb(22, 30, 49),
    card_hi: Color32::from_rgb(30, 41, 66),
    border: Color32::from_rgb(38, 50, 78),
    text: Color32::from_rgb(230, 236, 245),
    muted: Color32::from_rgb(138, 150, 173),
    accent: Color32::from_rgb(79, 209, 197),
    accent_ink: Color32::from_rgb(79, 209, 197),
    accent_2: Color32::from_rgb(167, 139, 250),
    good: Color32::from_rgb(74, 222, 128),
    warn: Color32::from_rgb(251, 191, 36),
    bad: Color32::from_rgb(248, 113, 113),
    on_accent: Color32::from_rgb(6, 26, 28),
    hover: Color32::from_rgb(40, 54, 86),
    pressed: Color32::from_rgb(50, 68, 106),
};

pub static LIGHT: Palette = Palette {
    // Soft neutral greys with an antique gold accent.
    bg: Color32::from_rgb(245, 245, 242),       // #F5F5F2 background
    panel: Color32::from_rgb(255, 255, 255),    // #FFFFFF sidebar
    card: Color32::from_rgb(255, 255, 255),     // #FFFFFF elevated
    card_hi: Color32::from_rgb(240, 240, 236),  // #F0F0EC surface: buttons and fields
    border: Color32::from_rgb(223, 225, 220),   // #DFE1DC
    text: Color32::from_rgb(37, 42, 45),        // #252A2D primary text
    muted: Color32::from_rgb(116, 123, 124),    // #747B7C secondary
    accent: Color32::from_rgb(214, 173, 89),    // #D6AD59 accent
    accent_ink: Color32::from_rgb(150, 110, 32), // #966E20, the accent deep enough for small text
    accent_2: Color32::from_rgb(140, 100, 30),  // #8C641E, bronze for second-accent text
    good: Color32::from_rgb(22, 128, 74),
    warn: Color32::from_rgb(176, 104, 0),
    bad: Color32::from_rgb(196, 40, 52),
    on_accent: Color32::from_rgb(31, 26, 16),   // near-black on the gold (about 5.5:1)
    hover: Color32::from_rgb(233, 234, 228),
    pressed: Color32::from_rgb(224, 225, 218),
};

static LIGHT_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

const fn c(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// Candidate light colour schemes, for mock-ups only: picked with the
/// ZANBAQ_LIGHT_MOCK environment variable, never shown otherwise.
pub fn light_mock(name: &str) -> Option<Palette> {
    let p = |bg, panel, card, card_hi, border, text, muted, accent, accent_2, hover, pressed| Palette {
        bg,
        panel,
        card,
        card_hi,
        border,
        text,
        muted,
        accent,
        accent_ink: accent,
        accent_2,
        good: c(10, 130, 70),
        warn: c(176, 104, 0),
        bad: c(206, 38, 52),
        on_accent: c(255, 255, 255),
        hover,
        pressed,
    };
    Some(match name {
        // Warm cream and sand, like paper.
        "sand" => p(c(236, 226, 208), c(244, 236, 222), c(251, 246, 236), c(234, 222, 200), c(214, 198, 172), c(46, 34, 22), c(110, 92, 70), c(0, 128, 118), c(150, 80, 40), c(228, 214, 190), c(216, 198, 170)),
        // Soft lavender mist.
        "lavender" => p(c(226, 220, 242), c(234, 229, 248), c(244, 241, 252), c(222, 214, 244), c(198, 188, 228), c(28, 20, 58), c(88, 78, 124), c(104, 64, 224), c(0, 132, 124), c(214, 204, 240), c(198, 186, 234)),
        // Fresh mint and sage.
        "mint" => p(c(214, 234, 224), c(225, 241, 233), c(238, 248, 243), c(208, 232, 220), c(180, 210, 196), c(16, 40, 32), c(68, 100, 88), c(0, 128, 104), c(96, 70, 200), c(200, 226, 214), c(184, 216, 200)),
        // Clear sky blue, a step deeper than today's.
        "sky" => p(c(212, 228, 247), c(223, 235, 250), c(236, 243, 252), c(206, 222, 246), c(176, 198, 232), c(12, 24, 52), c(64, 84, 124), c(0, 120, 168), c(104, 64, 224), c(198, 216, 244), c(180, 202, 238)),
        // Peach and blush.
        "peach" => p(c(244, 224, 216), c(249, 233, 226), c(253, 243, 238), c(242, 218, 208), c(226, 194, 182), c(52, 24, 26), c(118, 84, 82), c(196, 70, 96), c(104, 64, 224), c(238, 210, 200), c(230, 196, 184)),
        // Low-glare slate dusk: light, but not bright.
        "dusk" => p(c(196, 206, 222), c(207, 216, 230), c(222, 229, 239), c(190, 202, 220), c(162, 176, 200), c(14, 22, 40), c(56, 70, 98), c(0, 112, 112), c(88, 56, 196), c(182, 196, 218), c(168, 184, 210)),
        // Cream with the icon's gold for buttons and highlights.
        "gold" => Palette {
            good: c(40, 128, 60),
            warn: c(170, 100, 0),
            bad: c(190, 44, 40),
            on_accent: c(255, 252, 240),
            ..p(c(238, 230, 214), c(245, 239, 226), c(251, 247, 238), c(236, 226, 204), c(214, 198, 166), c(40, 30, 16), c(110, 94, 68), c(168, 118, 26), c(132, 84, 34), c(230, 218, 192), c(220, 204, 172))
        },
        // Today's light scheme, for comparison.
        "current" => LIGHT,
        _ => return None,
    })
}

/// Candidate dark colour schemes in the icon's gold, for mock-ups only
/// (ZANBAQ_DARK_MOCK), never shown otherwise.
pub fn dark_mock(name: &str) -> Option<Palette> {
    let gold = c(232, 186, 92);
    Some(match name {
        // Today's navy, with gold buttons and highlights.
        "navy-gold" => Palette { accent: gold, accent_ink: gold, accent_2: c(240, 150, 90), on_accent: c(36, 24, 6), ..DARK },
        // Warm bronze-black like the icon's tile, with gold.
        "bronze-gold" => Palette {
            bg: c(16, 13, 9),
            panel: c(23, 19, 13),
            card: c(32, 27, 19),
            card_hi: c(45, 38, 27),
            border: c(66, 55, 38),
            text: c(242, 234, 216),
            muted: c(170, 154, 126),
            accent: gold,
            accent_ink: gold,
            accent_2: c(226, 140, 80),
            good: c(132, 206, 120),
            warn: c(246, 190, 70),
            bad: c(236, 110, 98),
            on_accent: c(36, 24, 6),
            hover: c(56, 47, 33),
            pressed: c(70, 59, 41),
        },
        _ => return None,
    })
}

/// The dark scheme in use (today's, unless a mock-up asks for another).
fn dark() -> &'static Palette {
    static CHOSEN: std::sync::OnceLock<Palette> = std::sync::OnceLock::new();
    CHOSEN.get_or_init(|| std::env::var("ZANBAQ_DARK_MOCK").ok().and_then(|n| dark_mock(&n)).unwrap_or(DARK))
}

/// For colour mock-ups only: the page colour pictures are drawn on, matching
/// the mocked scheme's background (None normally: pictures use white).
pub fn mock_page() -> Option<[f32; 3]> {
    static PAGE: std::sync::OnceLock<Option<[f32; 3]>> = std::sync::OnceLock::new();
    *PAGE.get_or_init(|| {
        let name = std::env::var("ZANBAQ_LIGHT_MOCK").ok()?;
        if name == "current" {
            return None;
        }
        let p = light_mock(&name)?;
        Some([p.bg.r(), p.bg.g(), p.bg.b()].map(|v| v as f32 / 255.0))
    })
}

/// The light scheme in use (today's, unless a mock-up asks for another).
fn light() -> &'static Palette {
    static CHOSEN: std::sync::OnceLock<Palette> = std::sync::OnceLock::new();
    CHOSEN.get_or_init(|| std::env::var("ZANBAQ_LIGHT_MOCK").ok().and_then(|n| light_mock(&n)).unwrap_or(LIGHT))
}

/// The colours of the theme in use.
pub fn pal() -> &'static Palette {
    if LIGHT_ON.load(std::sync::atomic::Ordering::Relaxed) {
        light()
    } else {
        dark()
    }
}

/// The page background colour, see-through by `alpha` (0..255).
pub fn veil(alpha: u8) -> Color32 {
    let b = pal().bg;
    Color32::from_rgba_unmultiplied(b.r(), b.g(), b.b(), alpha)
}

pub fn is_light() -> bool {
    LIGHT_ON.load(std::sync::atomic::Ordering::Relaxed)
}

/// Switch theme and restyle the whole window.
pub fn set_light(ctx: &egui::Context, light: bool) {
    LIGHT_ON.store(light, std::sync::atomic::Ordering::Relaxed);
    setup_style(ctx);
}

pub fn base_color(i: usize) -> Color32 {
    let c = BASE_COLORS[i];
    // Deeper on a light page so the letters stay readable.
    let k = if is_light() { 0.66 } else { 1.0 };
    Color32::from_rgb((c[0] * 255.0 * k) as u8, (c[1] * 255.0 * k) as u8, (c[2] * 255.0 * k) as u8)
}

/// Badge colour for the item's kind (File, Folder, App): the dark theme's
/// violet, deepened on the light theme so it reads on white.
pub fn kind_tint() -> Color32 {
    if is_light() { Color32::from_rgb(112, 84, 214) } else { pal().accent_2 }
}

/// Badge colour for the hash type: the dark theme's teal, deepened on the
/// light theme so it reads on white.
pub fn hash_tint() -> Color32 {
    if is_light() { Color32::from_rgb(14, 128, 120) } else { pal().accent_ink }
}

/// The fill of a selected card or switch: a light gold wash on the light
/// theme, the raised card colour on the dark one.
pub fn selected_fill() -> Color32 {
    if is_light() {
        let (a, c) = (pal().accent, pal().card);
        let m = |x: u8, y: u8| (y as f32 + (x as f32 - y as f32) * 0.16).round() as u8;
        Color32::from_rgb(m(a.r(), c.r()), m(a.g(), c.g()), m(a.b(), c.b()))
    } else {
        pal().card_hi
    }
}

pub fn setup_style(ctx: &egui::Context) {
    let light = is_light();
    ctx.set_theme(if light { egui::ThemePreference::Light } else { egui::ThemePreference::Dark });
    ctx.all_styles_mut(|style| {
        style.visuals = if light { egui::Visuals::light() } else { egui::Visuals::dark() };
        let v = &mut style.visuals;
        v.panel_fill = pal().panel;
        v.window_fill = pal().card;
        v.window_stroke = Stroke::new(1.0, pal().border);
        v.window_corner_radius = CornerRadius::same(12);
        v.extreme_bg_color = pal().bg;
        v.override_text_color = None;
        v.selection.bg_fill = pal().accent.linear_multiply(0.4);
        v.hyperlink_color = pal().accent_ink;
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, pal().text);
        v.widgets.inactive.bg_fill = pal().card_hi;
        v.widgets.inactive.weak_bg_fill = pal().card_hi;
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, pal().text);
        v.widgets.hovered.weak_bg_fill = pal().hover;
        v.widgets.hovered.bg_fill = pal().hover;
        v.widgets.hovered.fg_stroke = Stroke::new(1.0, pal().text);
        v.widgets.active.fg_stroke = Stroke::new(1.0, pal().text);
        v.widgets.active.bg_fill = pal().pressed;
        v.widgets.open.weak_bg_fill = pal().card_hi;
        v.faint_bg_color = pal().card_hi;
        v.window_shadow.color = Color32::from_black_alpha(if light { 30 } else { 90 });
        v.popup_shadow.color = Color32::from_black_alpha(if light { 25 } else { 80 });
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, pal().accent);
        v.widgets.active.weak_bg_fill = pal().pressed;
        // Widgets keep their exact size when hovered or pressed (no jumping).
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open, &mut v.widgets.noninteractive] {
            w.expansion = 0.0;
        }
        style.spacing.button_padding = Vec2::new(12.0, 6.0);
        style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    });
}

/// A drop-down listing every hash type, grouped by family.
pub fn algo_combo(ui: &mut egui::Ui, id: &str, value: &mut Algo, width: f32) -> egui::Response {
    egui::ComboBox::from_id_salt(id)
        .selected_text(RichText::new(value.label()).color(pal().text))
        .width(width)
        .height(440.0)
        .show_ui(ui, |ui| {
            let mut family = "";
            for a in Algo::ALL {
                if a.family() != family {
                    family = a.family();
                    ui.label(RichText::new(family).size(10.5).color(pal().muted));
                }
                let text = if a.warning().is_some() {
                    format!("{}  (older, less secure)", a.label())
                } else if a == Algo::Sha256 {
                    format!("{}  (recommended)", a.label())
                } else {
                    a.label().to_string()
                };
                ui.selectable_value(value, a, text);
            }
        })
        .response
}

pub fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(pal().card)
        .stroke(Stroke::new(1.0, pal().border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        });
}

/// A small rounded badge (like "File" or the version). Drawn at a fixed size,
/// so it never stretches to the height of the row it sits in.
pub fn pill(ui: &mut egui::Ui, text: &str, color: Color32) -> egui::Response {
    let galley = ui.fonts_mut(|f| f.layout_no_wrap(text.to_string(), FontId::proportional(11.5), color));
    let size = galley.size() + Vec2::new(16.0, 4.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(9), color.linear_multiply(0.16));
    p.rect_stroke(rect, CornerRadius::same(9), Stroke::new(1.0, color.linear_multiply(0.6)), egui::StrokeKind::Inside);
    p.galley(rect.center() - galley.size() * 0.5, galley, color);
    resp
}

pub fn primary_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_string()).color(pal().on_accent).strong())
        .fill(pal().accent)
        .stroke(if is_light() { Stroke::new(1.0, Color32::from_rgb(190, 150, 70)) } else { Stroke::NONE })
        .corner_radius(CornerRadius::same(8))
}

/// A menu row: a title with a short explanation underneath. True when clicked.
pub fn menu_entry(ui: &mut egui::Ui, title: &str, detail: &str) -> bool {
    let mut job = egui::text::LayoutJob::default();
    job.append(title, 0.0, egui::TextFormat { font_id: FontId::proportional(14.0), color: pal().text, ..Default::default() });
    job.append(
        &format!("\n{detail}"),
        0.0,
        egui::TextFormat { font_id: FontId::proportional(11.5), color: pal().muted, ..Default::default() },
    );
    ui.add(egui::Button::new(job).min_size(Vec2::new(ui.available_width(), 0.0)).corner_radius(CornerRadius::same(6)))
        .clicked()
}

pub fn nav_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_string()).color(pal().text))
        .fill(pal().card_hi)
        .stroke(Stroke::new(1.0, pal().border))
        .corner_radius(CornerRadius::same(8))
}

pub fn small_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_string()).size(12.0).color(pal().text))
        .fill(pal().card_hi)
        .stroke(Stroke::new(1.0, pal().border))
        .corner_radius(CornerRadius::same(6))
}

pub fn how_to_read(ui: &mut egui::Ui) {
    egui::CollapsingHeader::new(RichText::new("How to read a fingerprint").color(pal().text)).default_open(false).show(ui, |ui| {
        for (title, text) in [
            ("Outer ticks", "Every bit of the hash, starting at the white mark on top and going clockwise."),
            ("Coloured ring", "The same hash as DNA bases (A, C, G, T) with the matching strand inside it."),
            ("Fine ticks", "How often each of the 256 possible byte values appears in the content."),
            ("Wave ring", "How varied each of 128 slices of the content is, from start to end."),
            ("Ridges", "A fingerprint whorl shaped by the hash; thicker ridges mean busier content."),
            ("Core", "A rosette whose petals and colours come from the hash."),
        ] {
            ui.label(RichText::new(title).strong().color(pal().accent_ink));
            ui.add(egui::Label::new(RichText::new(text).size(12.0).color(pal().muted)).wrap());
            ui.add_space(2.0);
        }
    });
}

pub fn entropy_words(e: f32, size: u64) -> &'static str {
    if size == 0 {
        "empty"
    } else if e < 1.5 {
        "very repetitive"
    } else if e < 5.0 {
        "text-like"
    } else if e < 7.0 {
        "mixed data"
    } else if e < 7.8 {
        "dense binary"
    } else {
        "compressed or encrypted"
    }
}

/// "file", "folder" or "app".
pub fn kind_word(a: &dna::Analysis) -> &'static str {
    match a.kind {
        dna::Kind::File => "file",
        dna::Kind::App => "app",
        _ => "folder",
    }
}

/// "1.2 MB · 34% of the file · 66% smaller" (or "… · 2.1× bigger").
pub fn size_words(picture: u64, item: u64, what: &str) -> String {
    let (p, f) = (picture as f64, item.max(1) as f64);
    if p <= f {
        format!("{} · {:.0}% of the {what} · {:.0}% smaller", short_size(picture), p / f * 100.0, (1.0 - p / f) * 100.0)
    } else if p / f < 10.0 {
        format!("{} · {:.0}% of the {what} · {:.1}× bigger", short_size(picture), p / f * 100.0, p / f)
    } else {
        format!("{} · {:.0}× bigger than the {what}", short_size(picture), p / f)
    }
}

/// A unique temporary file for working out a size (removed by the caller).
pub fn probe_path(ext: &str) -> std::path::PathBuf {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!("zanbaq-size-{}-{n}.{ext}", std::process::id()))
}

pub fn short_size(b: u64) -> String {
    let s = dna::human_size(b);
    s.split(" (").next().unwrap_or(&s).to_string()
}

pub fn dashed_rect(painter: &egui::Painter, r: Rect, stroke: Stroke) {
    let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    for w in pts.windows(2) {
        painter.add(egui::Shape::dashed_line(&[w[0], w[1]], stroke, 8.0, 6.0));
    }
}

/// A small animated double helix, used as the logo and loading indicator.
pub fn draw_helix(painter: &egui::Painter, r: Rect, phase: f32, alpha: f32) {
    let n = 48;
    let turns = (r.width() / r.height()).max(1.0);
    let mut a = Vec::with_capacity(n + 1);
    let mut b = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let f = i as f32 / n as f32;
        let x = r.left() + f * r.width();
        let ang = f * std::f32::consts::TAU * turns + phase;
        let amp = r.height() * 0.38;
        a.push(Pos2::new(x, r.center().y + ang.sin() * amp));
        b.push(Pos2::new(x, r.center().y - ang.sin() * amp));
    }
    let rungs = (8.0 * turns) as usize;
    for k in 0..rungs {
        let i = (k * n) / rungs + n / (rungs * 2);
        let col = base_color(k % 4).linear_multiply(0.85 * alpha);
        painter.line_segment([a[i], b[i]], Stroke::new(1.6, col));
    }
    painter.add(egui::Shape::line(a, Stroke::new(2.2, pal().accent.linear_multiply(alpha))));
    painter.add(egui::Shape::line(b, Stroke::new(2.2, pal().accent_2.linear_multiply(alpha))));
}

/// One picture with its caption: a title and extra lines (text, colour, monospace, size).
pub struct Shown<'a> {
    pub tex: &'a TextureHandle,
    pub aspect: f32,
    pub title: String,
    pub lines: Vec<(String, Color32, bool, f32)>,
}

fn text_height(ui: &egui::Ui, text: &str, font: FontId, width: f32) -> f32 {
    ui.ctx().fonts_mut(|f| f.layout(text.to_string(), font, pal().text, width).size().y)
}

fn font_for(mono: bool, size: f32) -> FontId {
    if mono {
        FontId::monospace(size)
    } else {
        FontId::proportional(size)
    }
}

/// Back button + optional extra buttons on top, a wrapped verdict banner,
/// then the pictures side by side with full, wrapped captions.
/// Returns 0 when Back was pressed, or the id of another pressed button.
pub fn show_items_with_buttons(
    ui: &mut egui::Ui,
    area: Rect,
    verdict: Option<(&str, Color32)>,
    buttons: &[(&str, u8)],
    items: &[Shown<'_>],
) -> Option<u8> {
    let mut pressed = None;
    let inner = area.shrink2(Vec2::new(14.0, 10.0));
    let mut top = ui.new_child(UiBuilder::new().max_rect(inner).layout(Layout::top_down(Align::Min)));
    top.horizontal_wrapped(|ui| {
        if ui.add(small_button("← Back")).clicked() {
            pressed = Some(0);
        }
        for (label, id) in buttons {
            if ui.add(small_button(label)).clicked() {
                pressed = Some(*id);
            }
        }
    });
    if let Some((text, color)) = verdict {
        if !text.is_empty() {
            top.add_space(4.0);
            egui::Frame::new()
                .fill(color.linear_multiply(0.14))
                .stroke(Stroke::new(1.0, color.linear_multiply(0.7)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(14, 8))
                .show(&mut top, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        ui.add(egui::Label::new(RichText::new(text).size(15.0).color(color)).wrap());
                    });
                });
        }
    }
    let used = top.min_rect().bottom();
    let rest = Rect::from_min_max(Pos2::new(area.left(), used + 6.0), area.max);
    layout_items(ui, rest, items);
    pressed
}

/// Pictures side by side, each with its full caption wrapped underneath.
pub fn layout_items(ui: &mut egui::Ui, area: Rect, items: &[Shown<'_>]) {
    if items.is_empty() {
        return;
    }
    let col_w = area.width() / items.len() as f32;
    for (k, item) in items.iter().enumerate() {
        let col = Rect::from_min_size(Pos2::new(area.left() + col_w * k as f32, area.top()), Vec2::new(col_w, area.height()));
        let cap_w = col.width() - 32.0;
        // Measure the caption so the picture leaves exactly enough room for it.
        let mut cap_h = text_height(ui, &item.title, FontId::proportional(17.0), cap_w) + 8.0;
        for (t, _, mono, size) in &item.lines {
            cap_h += text_height(ui, t, font_for(*mono, *size), cap_w) + 4.0;
        }
        let max_w = col.width() - 28.0;
        let max_h = (col.height() - cap_h - 28.0).max(80.0);
        let img_w = max_w.min(max_h / item.aspect).max(60.0);
        let img = Rect::from_min_size(
            Pos2::new(col.center().x - img_w * 0.5, col.top() + 10.0),
            Vec2::new(img_w, img_w * item.aspect),
        );
        ui.painter().image(item.tex.id(), img, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);

        let cap = Rect::from_min_max(Pos2::new(col.left() + 16.0, img.bottom() + 10.0), Pos2::new(col.right() - 16.0, col.bottom()));
        let mut c = ui.new_child(UiBuilder::new().max_rect(cap).layout(Layout::top_down(Align::Center)));
        c.spacing_mut().item_spacing.y = 4.0;
        c.add(egui::Label::new(RichText::new(&item.title).size(17.0).color(pal().text)).wrap().halign(Align::Center));
        for (t, color, mono, size) in &item.lines {
            let mut rt = RichText::new(t).size(*size).color(*color);
            if *mono {
                rt = rt.monospace();
            }
            c.add(egui::Label::new(rt).wrap().halign(Align::Center));
        }
    }
}


// ---------------------------------------------------------------- app icons

/// Icons drawn for Zanbaq's own buttons.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    /// A file turning into a Zanbaq image.
    Create,
    /// A Zanbaq image giving back the file (or its hash).
    Recover,
    /// Information.
    About,
}

fn mix_col(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// A page with a folded corner and two lines of text.
fn glyph_doc(p: &egui::Painter, r: Rect, col: Color32) {
    let f = r.width() * 0.32;
    let pts = vec![
        r.left_top(),
        Pos2::new(r.right() - f, r.top()),
        Pos2::new(r.right(), r.top() + f),
        r.right_bottom(),
        r.left_bottom(),
    ];
    p.add(egui::Shape::closed_line(pts, Stroke::new(1.5, col)));
    p.line_segment([Pos2::new(r.right() - f, r.top()), Pos2::new(r.right() - f, r.top() + f)], Stroke::new(1.2, col));
    p.line_segment([Pos2::new(r.right() - f, r.top() + f), Pos2::new(r.right(), r.top() + f)], Stroke::new(1.2, col));
    for k in [0.55f32, 0.75] {
        let y = r.top() + r.height() * k;
        p.line_segment([Pos2::new(r.left() + 2.5, y), Pos2::new(r.right() - 2.5, y)], Stroke::new(1.2, col));
    }
}

/// A picture tile with a small double helix in it: a Zanbaq image.
fn glyph_tile(p: &egui::Painter, r: Rect, col: Color32) {
    p.rect_stroke(r, CornerRadius::same(3), Stroke::new(1.5, col), egui::StrokeKind::Inside);
    let inner = r.shrink(2.6);
    let n = 14;
    let (mut a, mut b) = (Vec::with_capacity(n + 1), Vec::with_capacity(n + 1));
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let x = inner.left() + inner.width() * t;
        let s = (t * std::f32::consts::TAU).sin() * inner.height() * 0.36;
        a.push(Pos2::new(x, inner.center().y + s));
        b.push(Pos2::new(x, inner.center().y - s));
    }
    p.add(egui::Shape::line(a, Stroke::new(1.3, col)));
    p.add(egui::Shape::line(b, Stroke::new(1.3, col)));
    for t in [0.25f32, 0.75] {
        let x = inner.left() + inner.width() * t;
        let s = inner.height() * 0.3;
        p.line_segment([Pos2::new(x, inner.center().y - s), Pos2::new(x, inner.center().y + s)], Stroke::new(1.0, col));
    }
}

fn glyph_arrow(p: &egui::Painter, a: Pos2, b: Pos2, col: Color32) {
    let st = Stroke::new(1.5, col);
    p.line_segment([a, b], st);
    p.line_segment([b, Pos2::new(b.x - 3.2, b.y - 3.0)], st);
    p.line_segment([b, Pos2::new(b.x - 3.2, b.y + 3.0)], st);
}

/// Draw an app icon into `rect` (about 18 points high).
pub fn draw_glyph(p: &egui::Painter, rect: Rect, g: Glyph, col: Color32) {
    match g {
        Glyph::About => {
            let c = rect.center();
            let r = rect.height() * 0.46;
            p.circle_stroke(c, r, Stroke::new(1.5, col));
            p.circle_filled(Pos2::new(c.x, c.y - r * 0.45), 1.5, col);
            p.line_segment([Pos2::new(c.x, c.y - r * 0.08), Pos2::new(c.x, c.y + r * 0.55)], Stroke::new(1.8, col));
        }
        Glyph::Create | Glyph::Recover => {
            let h = rect.height();
            let cy = rect.center().y;
            let doc = |x: f32| Rect::from_min_size(Pos2::new(x, cy - h * 0.46), Vec2::new(h * 0.62, h * 0.92));
            let tile = |x: f32| Rect::from_min_size(Pos2::new(x, cy - h * 0.42), Vec2::new(h * 0.84, h * 0.84));
            let x0 = rect.left();
            if g == Glyph::Create {
                let d = doc(x0);
                glyph_doc(p, d, col);
                glyph_arrow(p, Pos2::new(d.right() + 2.5, cy), Pos2::new(d.right() + 9.5, cy), col);
                glyph_tile(p, tile(d.right() + 12.0), col);
            } else {
                let t = tile(x0);
                glyph_tile(p, t, col);
                glyph_arrow(p, Pos2::new(t.right() + 2.5, cy), Pos2::new(t.right() + 9.5, cy), col);
                glyph_doc(p, doc(t.right() + 12.0), col);
            }
        }
    }
}

/// Width of a glyph drawn 18 points high.
fn glyph_width(g: Glyph) -> f32 {
    match g {
        Glyph::About => 18.0,
        Glyph::Create => 18.0 * 0.62 + 12.0 + 18.0 * 0.84,
        Glyph::Recover => 18.0 * 0.84 + 12.0 + 18.0 * 0.62,
    }
}

/// A button with one of the app's icons and a short label (or the icon
/// alone). Its size never changes on hover; only its colours do.
pub fn icon_button(ui: &mut egui::Ui, glyph: Glyph, label: &str, primary: bool, min: Vec2) -> egui::Response {
    let font = FontId::proportional(14.0);
    let text_col = if primary { pal().on_accent } else { pal().text };
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, text_col);
    let gw = glyph_width(glyph);
    let gap = if label.is_empty() { 0.0 } else { 9.0 };
    let pad = if label.is_empty() { 8.0 } else { 12.0 };
    let natural = pad * 2.0 + gw + gap + galley.size().x;
    let size = Vec2::new(natural.max(min.x), min.y.max(32.0));
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let down = resp.is_pointer_button_down_on();
        let (fill, stroke) = if primary {
            let base = pal().accent;
            let fill = if down {
                mix_col(base, Color32::BLACK, 0.12)
            } else if hovered {
                mix_col(base, Color32::WHITE, 0.14)
            } else {
                base
            };
            let edge = if is_light() { Color32::from_rgb(190, 150, 70) } else { fill };
            (fill, Stroke::new(1.0, edge))
        } else {
            let fill = if down {
                pal().pressed
            } else if hovered {
                pal().hover
            } else {
                pal().card_hi
            };
            (fill, Stroke::new(1.0, if hovered { pal().accent } else { pal().border }))
        };
        let p = ui.painter();
        p.rect(rect, CornerRadius::same(8), fill, stroke, egui::StrokeKind::Inside);
        // Centred content, or left aligned in a wide button.
        let content = gw + gap + galley.size().x;
        let x = if natural < size.x - 40.0 { rect.left() + 16.0 } else { rect.center().x - content / 2.0 };
        let icon = Rect::from_min_size(Pos2::new(x, rect.center().y - 9.0), Vec2::new(gw, 18.0));
        draw_glyph(p, icon, glyph, text_col);
        let ty = rect.center().y - galley.size().y / 2.0;
        p.galley(Pos2::new(x + gw + gap, ty), galley, text_col);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
