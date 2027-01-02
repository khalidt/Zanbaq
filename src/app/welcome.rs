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

//! The welcome screen: shown on start and whenever every tab is closed.
//! A Digitalprint backdrop in the app's own style, the version, quick actions,
//! recently opened items, and the light / dark theme switch.

use super::*;
use crate::dna::Kind;
use crate::recent::{self, Recent};
use eframe::egui::{Align, Layout, RichText, Sense, UiBuilder};

impl DnaApp {
    /// No tab has anything in it yet.
    pub(super) fn is_welcome(&self) -> bool {
        self.tabs.len() == 1 && self.active_is_empty()
    }

    /// A decorative Digitalprint drawn from the app's own name, faded at its edge.
    fn backdrop(&mut self, ctx: &egui::Context) -> egui::TextureId {
        if let Some(t) = &self.backdrop {
            return t.id();
        }
        use sha2::Digest;
        let digest = sha2::Sha256::digest(b"Zanbaq").to_vec();
        let a = Analysis {
            name: "Zanbaq".into(),
            path: Default::default(),
            kind: Kind::File,
            size: 0,
            files: 1,
            algo: Algo::Sha256,
            digest: digest.clone(),
            hashes: vec![(Algo::Sha256, digest)],
            entropy: 0.0,
            profile: (0..dna::PROFILE_LEN).map(|i| 0.55 + 0.4 * (i as f32 * 0.19).sin() * (i as f32 * 0.047).cos()).collect(),
            histogram: (0..256).map(|i| 0.5 + 0.5 * (i as f32 * 0.09).sin().abs()).collect(),
        };
        // In the light theme, the drawing made for a light page (richer ink).
        let mut art = if is_light() {
            crate::looks::draw(&a, 768, crate::styles::Style::Classic, crate::looks::Backdrop::White, crate::looks::Tone::Color, None)
        } else {
            render::render(&a, 768)
        };
        // Hide the white start mark at the top (it would look like a stray bar here)
        // by copying the ring pattern from just beside it.
        {
            let n = art.size;
            let shift = (n as f32 * 0.03) as usize;
            let half = (n as f32 * 0.012) as usize + 1;
            for y in 0..(n / 8) {
                for x in (n / 2 - half)..(n / 2 + half) {
                    let src = (y * n + x + shift) * 4;
                    let dst = (y * n + x) * 4;
                    for k in 0..4 {
                        art.rgba[dst + k] = art.rgba[src + k];
                    }
                }
            }
        }
        // Fade the square background away so only the round emblem remains.
        let s = art.size as f32;
        let r = s * 0.45;
        for y in 0..art.size {
            for x in 0..art.size {
                let d = ((x as f32 + 0.5 - s / 2.0).powi(2) + (y as f32 + 0.5 - s / 2.0).powi(2)).sqrt() / r;
                let fade = 1.0 - ((d - 0.97) / 0.12).clamp(0.0, 1.0);
                let i = (y * art.size + x) * 4 + 3;
                let mut a = fade;
                if is_light() {
                    // On the light page, dark parts fade out: only the colours remain.
                    let p = &art.rgba[i - 3..i];
                    let l = (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32) / 255.0;
                    a *= ((l - 0.08) / 0.3).clamp(0.0, 1.0);
                }
                art.rgba[i] = (a * 255.0) as u8;
            }
        }
        let img = egui::ColorImage::from_rgba_unmultiplied([art.size, art.size], &art.rgba);
        let t = ctx.load_texture(
            "backdrop",
            img,
            TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR },
        );
        let id = t.id();
        self.backdrop = Some(t);
        id
    }

    fn recent_thumb(&mut self, ctx: &egui::Context, r: &Recent) -> Option<egui::TextureId> {
        let key = r.thumb_path()?.to_string_lossy().into_owned();
        if !self.recent_tex.contains_key(&key) {
            let tex = recent::load_thumb(r).map(|(size, rgba)| {
                ctx.load_texture(
                    format!("recent-{key}"),
                    egui::ColorImage::from_rgba_unmultiplied([size, size], &rgba),
                    TextureOptions::LINEAR,
                )
            });
            self.recent_tex.insert(key.clone(), tex);
        }
        self.recent_tex.get(&key).and_then(|t| t.as_ref().map(|t| t.id()))
    }

    fn open_recent(&mut self, i: usize) {
        let Some(r) = self.recent.get(i).cloned() else { return };
        if !r.exists() {
            self.say(format!("{} can't be found any more. It may have been moved or deleted.", r.path.display()), pal().bad);
            return;
        }
        let algo = Algo::from_label(&r.algo).unwrap_or(self.settings.default_algo);
        self.queue.push_back(Task::Open { path: r.path, algo, target: Target::NewTab, style: self.settings.style });
    }

    /// Two small icons: light and dark theme.
    pub(super) fn theme_switch(&mut self, ui: &mut egui::Ui) {
        let mut pick = None;
        egui::Frame::new()
            .fill(pal().card)
            .stroke(Stroke::new(1.0, pal().border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(3))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                ui.horizontal(|ui| {
                    for light in [true, false] {
                        let on = is_light() == light;
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(30.0, 26.0), Sense::click());
                        let p = ui.painter();
                        let bgc = if on { selected_fill() } else if resp.hovered() { pal().hover } else { pal().card };
                        p.rect_filled(rect, CornerRadius::same(8), bgc);
                        if on {
                            p.rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, pal().accent.linear_multiply(0.7)), StrokeKind::Inside);
                        }
                        let ink = if on { pal().accent_ink } else { pal().muted };
                        let c = rect.center();
                        if light {
                            // Sun: a disc with eight rays.
                            p.circle_filled(c, 4.2, ink);
                            for k in 0..8 {
                                let a = k as f32 * std::f32::consts::TAU / 8.0;
                                let d = Vec2::new(a.cos(), a.sin());
                                p.line_segment([c + d * 6.6, c + d * 9.0], Stroke::new(1.6, ink));
                            }
                        } else {
                            // Moon: a disc with a bite taken out.
                            p.circle_filled(c, 7.0, ink);
                            p.circle_filled(c + Vec2::new(3.6, -2.8), 6.0, bgc);
                        }
                        let tip = if light { "Light theme" } else { "Dark theme" };
                        if resp.on_hover_text(tip).clicked() {
                            pick = Some(light);
                        }
                    }
                });
            });
        if let Some(light) = pick {
            if light != is_light() {
                set_light(ui.ctx(), light);
                // Pictures on screen follow the theme: white in light, the style's own in dark.
                self.refresh_pictures();
                self.settings.light = light;
                self.save_settings();
            }
        }
    }

    /// The whole-window welcome screen.
    pub(super) fn welcome_screen(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        let ctx = ui.ctx().clone();
        let painter = ui.painter().clone();
        painter.rect_filled(rect, CornerRadius::ZERO, pal().bg);

        // Background: a faint dot grid and a large Digitalprint in the app's style.
        let dot = if is_light() { Color32::from_black_alpha(18) } else { Color32::from_white_alpha(10) };
        let step = 28.0;
        let mut y = rect.top() + step * 0.5;
        while y < rect.bottom() {
            let mut x = rect.left() + step * 0.5;
            while x < rect.right() {
                painter.circle_filled(Pos2::new(x, y), 1.1, dot);
                x += step;
            }
            y += step;
        }
        let tex = self.backdrop(&ctx);
        let side = rect.height() * 1.18;
        let center = Pos2::new(rect.right() - side * 0.2, rect.center().y + rect.height() * 0.06);
        let tint = Color32::from_white_alpha(if is_light() { 120 } else { 60 });
        painter.image(tex, Rect::from_center_size(center, Vec2::splat(side)), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), tint);

        // Top right: theme switch and About.
        let corner = Rect::from_min_max(Pos2::new(rect.right() - 440.0, rect.top() + 16.0), Pos2::new(rect.right() - 20.0, rect.top() + 52.0));
        let mut c = ui.new_child(UiBuilder::new().max_rect(corner).layout(Layout::right_to_left(Align::Center)));
        self.theme_switch(&mut c);
        if icon_button(&mut c, Glyph::About, "", false, Vec2::new(34.0, 32.0)).on_hover_text("About Zanbaq").clicked() {
            self.show_about = true;
        }
        self.update_badge(&mut c);

        let body = rect.shrink2(Vec2::new((rect.width() * 0.07).max(40.0), 0.0));
        self.welcome_body(ui, body, true);

        // Footer.
        let msg = match &self.status {
            Some((m, col, at)) if at.elapsed() < Duration::from_secs(8) => (m.clone(), *col),
            _ => (
                format!("Zanbaq v{VERSION}  ·  default hash {}  ·  everything stays on this computer", self.settings.default_algo.label()),
                pal().muted,
            ),
        };
        painter.text(Pos2::new(rect.center().x, rect.bottom() - 22.0), egui::Align2::CENTER_CENTER, msg.0, FontId::proportional(12.0), msg.1);
        ctx.request_repaint_after(Duration::from_millis(500));
    }

    /// Hero, actions and recent items laid out inside `area`.
    /// `big` is the full-window version; otherwise it fits an empty tab.
    pub(super) fn welcome_body(&mut self, ui: &mut egui::Ui, area: Rect, big: bool) {
        let ctx = ui.ctx().clone();
        let wide = area.width() > 900.0;
        let hero_w = if wide { 400.0 } else { area.width().min(460.0) };
        let gap = 56.0;
        let list_w = if wide { (area.width() - hero_w - gap).clamp(380.0, 560.0) } else { area.width().min(560.0) };
        let total_w = if wide { hero_w + gap + list_w } else { list_w.max(hero_w) };
        let left = area.center().x - total_w * 0.5;
        let hero_h = if big { 430.0 } else { 360.0 };
        let list_h = (area.height() - if wide { 120.0 } else { hero_h + 80.0 }).clamp(220.0, 560.0);
        let block_h = if wide { hero_h.max(list_h) } else { hero_h + 24.0 + list_h };
        let top = area.center().y - block_h * 0.5;
        let hero = Rect::from_min_size(Pos2::new(left, top + if wide { (block_h - hero_h) * 0.5 } else { 0.0 }), Vec2::new(hero_w, hero_h));
        let list = if wide {
            Rect::from_min_size(Pos2::new(left + hero_w + gap, top + (block_h - list_h) * 0.5), Vec2::new(list_w, list_h))
        } else {
            Rect::from_min_size(Pos2::new(left, hero.bottom() + 24.0), Vec2::new(list_w, list_h))
        };

        // Hero: logo, name, version and the main actions.
        let mut h = ui.new_child(UiBuilder::new().max_rect(hero).layout(Layout::top_down(Align::Min)));
        let icon = self.app_icon(&ctx);
        let (logo, _) = h.allocate_exact_size(Vec2::splat(if big { 84.0 } else { 68.0 }), Sense::hover());
        match icon {
            Some(tex) => {
                h.painter().image(tex, logo, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            }
            None => draw_helix(h.painter(), logo, self.start.elapsed().as_secs_f32() * 0.7, 1.0),
        }
        h.add_space(10.0);
        h.label(RichText::new("Zanbaq").size(if big { 42.0 } else { 32.0 }).strong().color(pal().text));
        h.add_space(2.0);
        h.add(
            egui::Label::new(
                RichText::new("Visualizing the DNA of the Digital Content.").size(16.0).color(pal().muted),
            )
            .wrap(),
        );
        h.add_space(10.0);
        h.horizontal(|ui| {
            pill(ui, &format!("Version {VERSION}"), pal().accent_ink);
            if super::panels::has_release_notes()
                && ui
                .add(egui::Label::new(RichText::new("What's new").size(12.5).color(pal().accent_2).underline()).sense(Sense::click()))
                .clicked()
            {
                self.show_about = true;
            }
        });
        h.add_space(24.0);
        let bw = hero_w.min(300.0);
        self.create_button(&mut h, Vec2::new(bw, 44.0));
        h.add_space(6.0);
        self.recover_button(&mut h, Vec2::new(bw, 44.0));
        h.add_space(14.0);
        h.label(RichText::new("Or drop anything onto this window.").size(12.5).color(pal().muted));
        let cmd = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl+" };
        h.label(RichText::new(format!("{cmd}O open   ·   {cmd}T new tab   ·   {cmd}W close tab")).size(11.5).color(pal().muted));

        // Recent items.
        let card_fill = {
            let c = pal().card;
            Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 242)
        };
        let painter = ui.painter();
        painter.rect_filled(list, CornerRadius::same(16), card_fill);
        painter.rect_stroke(list, CornerRadius::same(16), Stroke::new(1.0, pal().border), StrokeKind::Inside);
        let mut l = ui.new_child(UiBuilder::new().max_rect(list.shrink(16.0)).layout(Layout::top_down(Align::Min)));
        let mut clear = false;
        l.horizontal(|ui| {
            ui.label(RichText::new("Recent").size(17.0).strong().color(pal().text));
            ui.label(RichText::new(format!("{}", self.recent.len())).size(12.0).color(pal().muted));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !self.recent.is_empty() && ui.add(small_button("Clear list")).on_hover_text("Forget recent items (the files are not touched)").clicked() {
                    clear = true;
                }
            });
        });
        l.add_space(6.0);
        if self.recent.is_empty() {
            l.add_space(30.0);
            l.vertical_centered(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::new(90.0, 40.0), Sense::hover());
                draw_helix(ui.painter(), r, 0.0, 0.5);
                ui.add_space(8.0);
                ui.label(RichText::new("Nothing opened yet").size(15.0).color(pal().text));
                ui.add(
                    egui::Label::new(RichText::new("Files, folders and apps you open will appear here, ready to open again.").color(pal().muted))
                        .wrap(),
                );
            });
        }
        let mut open = None;
        let mut remove = None;
        let items: Vec<Recent> = self.recent.clone();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut l, |ui| {
            for (i, r) in items.iter().enumerate() {
                let exists = r.exists();
                let thumb = self.recent_thumb(&ctx, r);
                let row_w = ui.available_width();
                let (row, resp) = ui.allocate_exact_size(Vec2::new(row_w, 56.0), Sense::click());
                let p = ui.painter();
                if resp.hovered() {
                    p.rect_filled(row, CornerRadius::same(10), pal().hover);
                }
                let ic = Rect::from_min_size(row.min + Vec2::new(8.0, 8.0), Vec2::splat(40.0));
                match thumb {
                    Some(t) => {
                        let tint = if exists { Color32::WHITE } else { Color32::from_white_alpha(90) };
                        p.image(t, ic, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), tint);
                    }
                    None => {
                        p.circle_filled(ic.center(), 18.0, pal().card_hi);
                    }
                }
                let tx = ic.right() + 12.0;
                let right_w = 120.0;
                let name_w = (row.right() - tx - right_w).max(60.0);
                let name_col = if exists { pal().text } else { pal().muted };
                let name = ui.fonts_mut(|f| {
                    let mut job = egui::text::LayoutJob::simple(r.name.clone(), FontId::proportional(14.5), name_col, name_w);
                    job.wrap.max_rows = 1;
                    job.wrap.break_anywhere = true;
                    f.layout_job(job)
                });
                p.galley(Pos2::new(tx, row.top() + 9.0), name, name_col);
                let sub = if exists { format!("{}  ·  {}", r.kind, r.path.display()) } else { format!("Not found  ·  {}", r.path.display()) };
                let sub = ui.fonts_mut(|f| {
                    let mut job = egui::text::LayoutJob::simple(sub, FontId::proportional(11.5), pal().muted, name_w);
                    job.wrap.max_rows = 1;
                    job.wrap.break_anywhere = true;
                    f.layout_job(job)
                });
                p.galley(Pos2::new(tx, row.top() + 31.0), sub, pal().muted);
                p.text(Pos2::new(row.right() - 12.0, row.top() + 18.0), egui::Align2::RIGHT_CENTER, &r.algo, FontId::proportional(11.5), pal().accent_2);
                p.text(Pos2::new(row.right() - 12.0, row.top() + 38.0), egui::Align2::RIGHT_CENTER, recent::ago(r.when), FontId::proportional(11.5), pal().muted);
                if !exists {
                    let x = Rect::from_center_size(Pos2::new(row.right() - 12.0 - right_w + 8.0, row.center().y), Vec2::splat(22.0));
                    if ui.put(x, egui::Button::new(RichText::new("×").color(pal().muted)).frame(false)).on_hover_text("Remove from the list").clicked() {
                        remove = Some(i);
                    }
                }
                let resp = resp.on_hover_text(format!("{}\n{} · {}…", r.path.display(), r.algo, &r.hash[..r.hash.len().min(16)]));
                if resp.clicked() && exists {
                    open = Some(i);
                }
            }
        });
        if clear {
            self.recent.clear();
            self.recent_tex.clear();
            if self.shot.is_none() {
                recent::save(&self.recent);
            }
        }
        if let Some(i) = remove {
            self.recent.remove(i);
            if self.shot.is_none() {
                recent::save(&self.recent);
            }
        }
        if let Some(i) = open {
            self.open_recent(i);
        }
    }
}
