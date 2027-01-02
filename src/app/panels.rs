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

//! The top bar, details panel, collection strip, save dialog and About box.

use super::*;
use crate::dna::BASES;
use eframe::egui::{text::LayoutJob, Align, Layout, RichText, Sense, TextFormat};

impl DnaApp {
    pub(super) fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let icon = self.app_icon(ui.ctx());
            let (rect, _) = ui.allocate_exact_size(Vec2::new(40.0, 40.0), Sense::hover());
            match icon {
                Some(tex) => {
                ui.painter().image(tex, rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            }
                None => draw_helix(ui.painter(), rect.shrink(4.0), self.start.elapsed().as_secs_f32() * 0.8, 1.0),
            }
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.add_space(1.0);
                ui.label(RichText::new("Zanbaq").size(20.0).strong().color(pal().text));
                ui.label(RichText::new("Visualizing the DNA of the Digital Content.").size(11.5).color(pal().muted));
            });
            ui.add_space(8.0);
            pill(ui, &format!("v{VERSION}"), pal().accent_ink);

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                self.theme_switch(ui);
                if icon_button(ui, Glyph::About, "", false, Vec2::new(34.0, 32.0)).on_hover_text("About Zanbaq").clicked() {
                    self.show_about = true;
                }
                if icon_button(ui, Glyph::Key, "", false, Vec2::new(34.0, 32.0)).on_hover_text("Keys for encrypted Dataprints").clicked() {
                    self.show_keys = true;
                }
                self.update_badge(ui);
                self.recover_button(ui, Vec2::ZERO);
                self.create_button(ui, Vec2::ZERO);
                ui.add_space(6.0);
                let before = self.settings.default_algo;
                algo_combo(ui, "default_algo", &mut self.settings.default_algo, 140.0)
                    .on_hover_text("The hash type used for new Digitalprints. Your choice is remembered.");
                ui.label(RichText::new("Default hash").size(12.0).color(pal().muted));
                if self.settings.default_algo != before {
                    self.save_settings();
                    let msg = format!("New Digitalprints will use {}.", self.settings.default_algo.label());
                    self.say(msg, pal().accent_ink);
                }
            });
        });
    }

    /// "Create Fileprint": choose a file, or a folder or app, to make its image.
    pub(super) fn create_button(&mut self, ui: &mut egui::Ui, min: Vec2) {
        let resp = icon_button(ui, Glyph::Create, "Create Fileprint", true, min)
            .on_hover_text("Select a file, folder, or application to generate its Zanbaq image\nFile, folder or app → Image");
        let mut pick = None;
        let cmd = if cfg!(target_os = "macos") { "⌘O" } else { "Ctrl+O" };
        egui::Popup::menu(&resp).show(|ui| {
            ui.set_width(330.0);
            ui.label(RichText::new("Create a Zanbaq image of:").size(11.5).color(pal().muted));
            ui.add_space(2.0);
            if menu_entry(ui, "📄  A file…", &format!("Any single file: a document, picture, video, archive… ({cmd})")) {
                pick = Some(false);
                ui.close();
            }
            if menu_entry(ui, "📁  A folder or app…", "A whole folder with everything inside, or an app") {
                pick = Some(true);
                ui.close();
            }
        });
        shot_menu(ui, &resp, "open");
        match pick {
            Some(false) => self.open_file(false),
            Some(true) => self.open_folder(false),
            None => {}
        }
    }

    /// "Recover from Fileprint": open a saved image and get back the original
    /// (Dataprint) or check a file against its hash (Digitalprint).
    pub(super) fn recover_button(&mut self, ui: &mut egui::Ui, min: Vec2) {
        let resp = icon_button(ui, Glyph::Recover, "Recover from Fileprint", false, min)
            .on_hover_text("Open a previously saved Zanbaq image to extract the original file or its hash.\nImage → File or hash");
        if resp.clicked() {
            let ctx = ui.ctx().clone();
            self.recover_any(&ctx);
        }
    }

    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if let Some((msg, color, at)) = &self.status {
                if at.elapsed() < Duration::from_secs(8) {
                    ui.label(RichText::new(msg).size(12.0).color(*color));
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("Zanbaq v{VERSION} · default hash {}", self.settings.default_algo.label()))
                        .size(11.0)
                        .color(pal().muted),
                );
            });
        });
    }

    pub(super) fn details(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.label(RichText::new("DETAILS").size(11.0).color(pal().muted).strong());
        ui.add_space(6.0);
        let Some(i) = self.current else {
            card(ui, |ui| {
                ui.label(RichText::new("Nothing read yet").size(16.0).color(pal().text));
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(
                            "Choose Create Fileprint, or drop a file, folder or app here. Zanbaq reads every byte and draws a picture \
                             that belongs to that exact content and nothing else.",
                        )
                        .color(pal().muted),
                    )
                    .wrap(),
                );
            });
            return;
        };

        let mut copy: Option<(String, String)> = None;
        let mut save = false;
        let mut redraw: Option<Algo> = None;
        let mut restyle: Option<Style> = None;
        let mut make_default = false;
        let mut file_mode: Option<crate::dataprint::Mode> = None;
        let mut file_pack: Option<crate::dataprint::Effort> = None;
        let mut set_holds: Option<bool> = None;
        let mut opened_group: Option<usize> = None;
        // Small previews of this item in every style, made the first time they're needed.
        if self.entries[i].file_thumbs.is_none() {
            let a = &self.entries[i].analysis;
            let ctx = ui.ctx().clone();
            let thumbs = crate::dataprint::Mode::ALL
                .iter()
                .map(|m| {
                    let rgba = crate::dataprint::sample(*m, &a.digest, 112);
                    ctx.load_texture(
                        format!("dataprint-thumb-{}-{}", m.id(), a.hex()),
                        egui::ColorImage::from_rgba_unmultiplied([112, 112], &rgba),
                        TextureOptions::NEAREST,
                    )
                })
                .collect();
            self.entries[i].file_thumbs = Some(thumbs);
        }
        if self.entries[i].style_thumbs.is_none() {
            let a = self.entries[i].analysis.clone();
            let ctx = ui.ctx().clone();
            let bd = self.screen_backdrop();
            let thumbs = Style::ALL
                .iter()
                .map(|st| {
                    let art = crate::looks::draw(&a, 112, *st, bd, crate::looks::Tone::Color, None);
                    ctx.load_texture(
                        format!("style-{}-{}", st.id(), a.hex()),
                        egui::ColorImage::from_rgba_unmultiplied([art.size, art.size], &art.rgba),
                        TextureOptions::LINEAR,
                    )
                })
                .collect();
            self.entries[i].style_thumbs = Some(thumbs);
        }
        let mut every = false;
        {
            let a = &self.entries[i].analysis;
            card(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(&a.name).size(17.0).strong().color(pal().text)).wrap());
                ui.horizontal(|ui| {
                    pill(ui, a.kind.label(), kind_tint());
                    pill(ui, a.algo.label(), hash_tint());
                });
                ui.add_space(2.0);
                ui.add(egui::Label::new(RichText::new(a.path.display().to_string()).size(11.0).color(pal().muted)).wrap());
                ui.add_space(8.0);
                egui::Grid::new("facts").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                    ui.label(RichText::new("Size").color(pal().muted));
                    ui.label(RichText::new(dna::human_size(a.size)).color(pal().text));
                    ui.end_row();
                    if a.kind != dna::Kind::File {
                        ui.label(RichText::new("Files inside").color(pal().muted));
                        ui.label(RichText::new(a.files.to_string()).color(pal().text));
                        ui.end_row();
                    }
                    ui.label(RichText::new("Entropy").color(pal().muted));
                    ui.label(RichText::new(format!("{:.2} bits/byte · {}", a.entropy, entropy_words(a.entropy, a.size))).color(pal().text));
                    ui.end_row();
                });
            });

            ui.add_space(8.0);
            let e = &self.entries[i];
            let default_style = self.settings.style;
            let is_file = e.analysis.kind == dna::Kind::File;
            card(ui, |ui| {
                // One gallery of visual styles; what the picture holds is a
                // separate, clear choice above it.
                let holds = e.holds_file;
                let what = if is_file { "file" } else if e.analysis.kind == dna::Kind::App { "app" } else { "folder" };
                // Step 1: what the picture holds. Step 2: its style, from the
                // styles that can hold that. Step 3 (whole item): packing.
                let step = |ui: &mut egui::Ui, n: &str, text: &str| {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 9.0, pal().accent);
                        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, n, FontId::proportional(11.0), pal().on_accent);
                        ui.label(RichText::new(text).strong().color(pal().text));
                    });
                };
                step(ui, "1", "What should the picture hold?");
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    for (on_file, label, tip) in [
                        (false, "Digitalprint".to_string(), "A small picture drawn from the hash: it identifies the item, but can't rebuild it"),
                        (true, "Dataprint".to_string(), "The picture holds the item's actual data: Recover gives it back exactly"),
                    ] {
                        let on = holds == on_file;
                        let b = egui::Button::new(RichText::new(label).size(12.5).color(if on { pal().on_accent } else { pal().text }))
                            .fill(if on { pal().accent } else { pal().card_hi })
                            .min_size(Vec2::new(120.0, 26.0))
                            .corner_radius(CornerRadius::same(6));
                        if ui.add(b).on_hover_text(tip).clicked() && !on {
                            set_holds = Some(on_file);
                        }
                    }
                });
                ui.label(
                    RichText::new(if holds {
                        format!("The picture holds the whole {what}: Recover gives it back exactly.")
                    } else {
                        "A small picture drawn from the hash: it identifies the item, but can't rebuild it.".to_string()
                    })
                    .size(11.0)
                    .color(pal().muted),
                );
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    step(ui, "2", "Choose a style");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if e.dataprint.is_none() {
                            if e.style == default_style {
                                ui.label(RichText::new("Default for new items").size(11.0).color(pal().muted));
                            } else if ui.add(small_button("Make default")).on_hover_text("Draw new Digitalprints in this style").clicked() {
                                make_default = true;
                            }
                        }
                    });
                });
                // What is chosen now, in one line.
                let (chosen, about) = match (&e.dataprint, holds) {
                    (Some(f), _) => (f.mode.label().to_string(), f.mode.about().to_string()),
                    (None, true) => (
                        format!("{} (Deep Dataprint)", e.style.label()),
                        format!("Shows this Digitalprint and holds the whole {what} in its colour channels."),
                    ),
                    (None, false) => (e.style.label().to_string(), e.style.about().to_string()),
                };
                ui.add(
                    egui::Label::new(
                        RichText::new(format!("Chosen: {chosen}"))
                            .size(11.5)
                            .color(pal().accent_ink),
                    )
                    .wrap(),
                );
                ui.add(egui::Label::new(RichText::new(about).size(11.0).color(pal().muted)).wrap());
                ui.add_space(6.0);
                let (Some(style_thumbs), Some(file_thumbs)) = (&e.style_thumbs, &e.file_thumbs) else { return };
                let gap = 6.0;
                ui.spacing_mut().item_spacing.y = gap;
                // Four tiles a row, sized to the space they are in (groups are indented).
                let side_in = |ui: &egui::Ui| ((ui.available_width() - gap * 3.0) / 4.0).floor().max(40.0);
                // A tile: picture, outline, name; returns true when clicked.
                let tile = |ui: &mut egui::Ui, side: f32, tex: &TextureHandle, name: &str, tip: String, selected: bool| -> bool {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(side, side + 18.0), Sense::click());
                    let pic = Rect::from_min_size(rect.min, Vec2::splat(side));
                    let p = ui.painter();
                    p.image(tex.id(), pic.shrink(3.0), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                    let stroke = if selected {
                        Stroke::new(2.0, pal().accent)
                    } else if resp.hovered() {
                        Stroke::new(1.0, pal().text)
                    } else {
                        Stroke::new(1.0, pal().border)
                    };
                    p.rect_stroke(pic, CornerRadius::same(8), stroke, StrokeKind::Inside);
                    p.text(
                        Pos2::new(pic.center().x, pic.bottom() + 9.0),
                        egui::Align2::CENTER_CENTER,
                        name,
                        FontId::proportional(10.5),
                        if selected { pal().accent_ink } else { pal().muted },
                    );
                    resp.on_hover_text(tip).clicked() && !selected
                };
                // The Digitalprint styles: every one works both ways (as a
                // Digitalprint, or as Deep Dataprint holding the whole item).
                let mut digitalprint_grid = |ui: &mut egui::Ui| {
                    let side = side_in(ui);
                    for (r, row) in Style::ALL.chunks(4).enumerate() {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for (c, st) in row.iter().enumerate() {
                                let selected = *st == e.style && e.dataprint.is_none();
                                let tip = if holds {
                                    format!("{}\n{}\nAs Deep Dataprint: shows this Digitalprint and holds the whole {what}.", st.label(), st.about())
                                } else {
                                    format!("{}\n{}", st.label(), st.about())
                                };
                                if tile(ui, side, &style_thumbs[r * 4 + c], st.label(), tip, selected) {
                                    restyle = Some(*st);
                                }
                            }
                        });
                    }
                };
                if !holds {
                    // A Digitalprint can only use the Digitalprint styles, so
                    // only they are shown.
                    digitalprint_grid(ui);
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!("More styles (art shapes, digital signal, pixel looks) are under \"Dataprint\": they hold the item itself."))
                            .size(11.0)
                            .color(pal().muted),
                    );
                } else {
                    // Every style that can hold the whole item, in groups;
                    // the group with the current choice starts open.
                    let signal = crate::dataprint::Mode::signal();
                    let shapes = crate::dataprint::Mode::shapes();
                    let current = e.dataprint.as_ref().map(|f| f.mode);
                    let group_of = |m: crate::dataprint::Mode| {
                        if shapes.contains(&m) {
                            1
                        } else if signal.contains(&m) {
                            2
                        } else {
                            3
                        }
                    };
                    let open_group = current.map(group_of).unwrap_or(0);
                    // When the choice moves to another group, open that group.
                    let force = (e.open_group != open_group).then(|| {
                        opened_group = Some(open_group);
                        open_group
                    });
                    egui::CollapsingHeader::new(RichText::new(format!("Digitalprint styles · {} · as Deep Dataprint", Style::ALL.len())).strong().color(pal().text))
                        .id_salt("g-Digitalprint")
                        .open(force.map(|g| g == 0))
                        .show(ui, |ui| {
                            ui.label(RichText::new(format!("The picture shows the Digitalprint; its colour channels hold the whole {what}.")).size(11.0).color(pal().muted));
                            digitalprint_grid(ui);
                        });
                    let groups: [(usize, &str, &str, &[crate::dataprint::Mode]); 3] = [
                        (1, "Art shapes", "the item drawn as a planet, an eye, a maze, a mandala…", &shapes),
                        (2, "Digital signal", "circuits, chips, scopes and screens", &signal),
                        (3, "Pixel looks", "the item's bytes as coloured pixels, smallest pictures", crate::dataprint::Mode::classic()),
                    ];
                    for (g, title, blurb, group) in groups {
                        egui::CollapsingHeader::new(RichText::new(format!("{title} · {}", group.len())).strong().color(pal().text))
                            .id_salt(("g-dataprint", g))
                            .open(force.map(|f| f == g))
                            .show(ui, |ui| {
                                ui.label(RichText::new(blurb).size(11.0).color(pal().muted));
                                let side = side_in(ui);
                                for row in group.chunks(4) {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = gap;
                                        for m in row.iter() {
                                            let k = crate::dataprint::Mode::ALL.iter().position(|x| x == m).unwrap_or(0);
                                            let selected = current == Some(*m);
                                            let tip = format!("{}\n{}", m.label(), m.about());
                                            if tile(ui, side, &file_thumbs[k], m.label(), tip, selected) {
                                                file_mode = Some(*m);
                                            }
                                        }
                                    });
                                }
                            });
                    }
                    ui.add_space(10.0);
                    step(ui, "3", "Packing");
                    ui.horizontal(|ui| {
                        for eff in crate::dataprint::Effort::ALL {
                            let on = self.settings.file_pack == eff;
                            let b = egui::Button::new(RichText::new(eff.label()).size(12.0).color(if on && is_light() { Color32::WHITE } else if on { pal().on_accent } else { pal().text }))
                                .fill(if on { pal().accent_2 } else { pal().card_hi })
                                .corner_radius(CornerRadius::same(6));
                            if ui.add(b).on_hover_text(eff.about()).clicked() && !on {
                                file_pack = Some(eff);
                            }
                        }
                    });
                    ui.label(RichText::new(self.settings.file_pack.about()).size(11.0).color(pal().muted));
                    if !is_file {
                        ui.label(
                            RichText::new("Folders and apps are packed whole: every file, sub-folder, link and permission, rebuilt exactly on recovery.")
                                .size(11.0)
                                .color(pal().accent_2),
                        );
                    }
                }
                if let Some(f) = &e.dataprint {
                    let enc = &f.enc;
                    ui.add_space(6.0);
                    egui::Grid::new("fdna").num_columns(2).spacing([10.0, 3.0]).show(ui, |ui| {
                        let pct = enc.picture_bytes as f64 / enc.original.max(1) as f64 * 100.0;
                        let what = match &enc.folder {
                            Some(f) => ("Folder", format!("{} · {}", dna::human_size(enc.original), f.describe())),
                            None => ("File", dna::human_size(enc.original)),
                        };
                        for (k, v) in [
                            what,
                            ("Picture", match &enc.preview_of {
                                Some(big) => format!("about {} when saved", dna::human_size(big.estimate)),
                                None => format!("{} ({pct:.0}%)", dna::human_size(enc.picture_bytes)),
                            }),
                            ("Pixels", match &enc.parts {
                                Some(p) => format!("{} pictures · first {} × {}", p.count(), enc.width, enc.height),
                                None => format!("{} × {}", enc.width, enc.height),
                            }),
                            ("Packing", enc.method.label().to_string()),
                        ] {
                            ui.label(RichText::new(k).size(11.5).color(pal().muted));
                            ui.label(RichText::new(v).size(11.5).color(pal().text));
                            ui.end_row();
                        }
                    });
                }
            });

            ui.add_space(8.0);
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{} identity", a.algo.label())).strong().color(pal().text));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(small_button("Copy")).clicked() {
                            copy = Some((a.hex(), format!("{} hash copied.", a.algo.label())));
                        }
                    });
                });
                ui.label(RichText::new(format!("{} bits · {} family", a.algo.bits(), a.algo.family())).size(11.0).color(pal().muted));
                ui.add(egui::Label::new(RichText::new(a.hex()).monospace().size(12.5).color(pal().accent_ink)).wrap());
                if let Some(w) = a.algo.warning() {
                    ui.add(egui::Label::new(RichText::new(w).size(11.0).color(pal().warn)).wrap());
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Redraw with").size(12.0).color(pal().muted));
                    let mut pick = a.algo;
                    algo_combo(ui, "redraw_algo", &mut pick, 140.0)
                        .on_hover_text("Make this item's Digitalprint again with another hash type");
                    if pick != a.algo {
                        redraw = Some(pick);
                    }
                });
            });

            ui.add_space(8.0);
            card(ui, |ui| {
                let seq = dna::bases_of(&a.digest);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("DNA sequence").strong().color(pal().text));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(small_button("Copy")).clicked() {
                            copy = Some((a.sequence(), "DNA sequence copied.".into()));
                        }
                    });
                });
                ui.label(RichText::new(format!("{} bases: the hash written in A, C, G and T", seq.len())).size(11.0).color(pal().muted));
                ui.add_space(4.0);
                for row in seq.chunks(32) {
                    let mut job = LayoutJob::default();
                    for (k, b) in row.iter().enumerate() {
                        let s = if k % 8 == 7 && k + 1 != row.len() {
                            format!("{} ", BASES[*b as usize])
                        } else {
                            BASES[*b as usize].to_string()
                        };
                        job.append(
                            &s,
                            0.0,
                            TextFormat { font_id: FontId::monospace(12.5), color: base_color(*b as usize), ..Default::default() },
                        );
                    }
                    ui.label(job);
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    for (k, n) in ["A", "C", "G", "T"].iter().enumerate() {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                        ui.painter().rect_filled(r, CornerRadius::same(2), base_color(k));
                        ui.label(RichText::new(*n).size(11.0).color(pal().muted));
                        ui.add_space(4.0);
                    }
                });
            });

            ui.add_space(10.0);
            let save_label = if self.entries[i].holds_file { "Save picture with the whole item…" } else { "Save Digitalprint picture…" };
            if ui.add(primary_button(save_label).min_size(Vec2::new(0.0, 32.0))).clicked() {
                save = true;
            }

            ui.add_space(10.0);
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("All hashes").strong().color(pal().text));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if a.hashes.len() < Algo::ALL.len() && ui.add(small_button("Work out every hash")).clicked() {
                            every = true;
                        }
                    });
                });
                ui.label(
                    RichText::new(format!("{} of {} hash types worked out for this item", a.hashes.len(), Algo::ALL.len()))
                        .size(11.0)
                        .color(pal().muted),
                );
                for (algo, d) in &a.hashes {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(algo.label()).size(12.0).strong().color(pal().text));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.add(small_button("Copy")).clicked() {
                                copy = Some((dna::to_hex(d), format!("{} hash copied.", algo.label())));
                            }
                        });
                    });
                    ui.add(egui::Label::new(RichText::new(dna::to_hex(d)).monospace().size(11.5).color(pal().muted)).wrap());
                }
            });
        }
        if let Some((text, msg)) = copy {
            ui.ctx().copy_text(text);
            self.say(msg, pal().good);
        }
        if save {
            self.show_save = true;
        }
        if let Some(style) = restyle {
            let e = &mut self.entries[i];
            e.dataprint = None;
            if style != e.style {
                self.queue.push_back(Task::Restyle { idx: i, style });
            }
        }
        if let Some(g) = opened_group {
            self.entries[i].open_group = g;
        }
        if let Some(h) = set_holds {
            let e = &mut self.entries[i];
            e.holds_file = h;
            if !h {
                // Back to the Digitalprint: a Dataprint look can't be a Digitalprint.
                e.dataprint = None;
            }
        }
        if let Some(eff) = file_pack {
            self.settings.file_pack = eff;
            self.save_settings();
            if let Some(f) = &self.entries[i].dataprint {
                let mode = f.mode;
                self.queue.push_back(Task::Dataprint { idx: i, mode });
            }
        }
        if let Some(mode) = file_mode {
            // Dataprint looks always hold the whole item.
            self.entries[i].holds_file = true;
            self.settings.file_mode = mode;
            self.save_settings();
            self.queue.push_back(Task::Dataprint { idx: i, mode });
        }
        if make_default {
            self.settings.style = self.entries[i].style;
            self.save_settings();
            let msg = format!("New Digitalprints will be drawn in the {} style.", self.settings.style.label());
            self.say(msg, pal().accent_ink);
        }
        if let Some(algo) = redraw {
            let path = self.entries[i].analysis.path.clone();
            let style = self.entries[i].style;
            self.queue.push_back(Task::Open { path, algo, target: Target::Replace(self.active_id()), style });
        }
        if every {
            let have: Vec<Algo> = self.entries[i].analysis.hashes.iter().map(|(a, _)| *a).collect();
            let algos: Vec<Algo> = Algo::ALL.iter().copied().filter(|a| !have.contains(a)).collect();
            self.queue.push_back(Task::Hashes { idx: i, algos });
        }
    }

    pub(super) fn collection(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("COLLECTION").size(11.0).color(pal().muted).strong());
            ui.label(RichText::new(format!("{} Fileprint(s) this session", self.entries.len())).size(11.0).color(pal().muted));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !self.entries.is_empty() && ui.add(small_button("Clear")).clicked() {
                    if let Some(job) = &self.job {
                        job.progress.cancel.store(true, Ordering::Relaxed);
                    }
                    self.queue.retain(|t| matches!(t, Task::Open { .. }));
                    self.entries.clear();
                    self.reset_tabs();
                }
            });
        });
        ui.add_space(4.0);
        if self.entries.is_empty() {
            ui.label(RichText::new("Digitalprints you make appear here. Pick two to compare them.").color(pal().muted));
            return;
        }
        let mut select: Option<usize> = None;
        let mut compare: Option<usize> = None;
        egui::ScrollArea::horizontal().auto_shrink([false, true]).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                for (i, e) in self.entries.iter().enumerate() {
                    let selected = self.current == Some(i);
                    let compared = matches!(self.view, View::Compare(j) if j == i);
                    let fill = if selected { selected_fill() } else { pal().card };
                    let stroke = if selected {
                        Stroke::new(1.5, pal().accent)
                    } else if compared {
                        Stroke::new(1.5, pal().accent_2)
                    } else {
                        Stroke::new(1.0, pal().border)
                    };
                    egui::Frame::new()
                        .fill(fill)
                        .stroke(stroke)
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(6))
                        .show(ui, |ui| {
                            ui.set_width(230.0);
                            ui.horizontal_top(|ui| {
                                let r = ui
                                    .add(
                                        egui::Image::new((e.thumb.id(), Vec2::splat(64.0)))
                                            .corner_radius(CornerRadius::same(6))
                                            .sense(Sense::click()),
                                    )
                                    .on_hover_text("Open in a tab");
                                if r.clicked() {
                                    select = Some(i);
                                }
                                ui.vertical(|ui| {
                                    ui.set_width(150.0);
                                    // At most two lines here; the full name is on hover and in the main view.
                                    let mut job = LayoutJob::simple(e.analysis.name.clone(), FontId::proportional(14.0), pal().text, 150.0);
                                    job.wrap.max_rows = 2;
                                    job.wrap.break_anywhere = true;
                                    if ui
                                        .add(egui::Label::new(job).sense(Sense::click()))
                                        .on_hover_text(&e.analysis.name)
                                        .clicked()
                                    {
                                        select = Some(i);
                                    }
                                    ui.label(
                                        RichText::new(format!("{} · {}", e.analysis.algo.label(), &e.analysis.hex()[..8]))
                                            .monospace()
                                            .size(10.5)
                                            .color(pal().muted),
                                    );
                                    if self.current.is_some() && !selected {
                                        if ui
                                            .add(small_button(if compared { "Comparing" } else { "Compare" }))
                                            .on_hover_text("Compare with the Digitalprint on screen, in a new tab")
                                            .clicked()
                                        {
                                            compare = Some(i);
                                        }
                                    } else if selected {
                                        ui.label(RichText::new("On screen").size(11.0).color(pal().accent_ink));
                                    }
                                });
                            });
                        });
                }
            });
        });
        if let Some(i) = select {
            // Switch to the tab showing it, or open it in a new tab.
            self.open_in_tab(i);
        }
        if let Some(i) = compare {
            if matches!(self.view, View::Compare(_)) {
                self.view = View::Compare(i);
            } else {
                self.new_tab(View::Compare(i), self.current);
            }
        }
    }

    /// What the item weighs and what the chosen picture will weigh.
    fn size_block(ui: &mut egui::Ui, item: u64, what: &str, picture: Option<&Result<u64, String>>, estimate: bool, note: &str) {
        egui::Frame::new()
            .fill(pal().card_hi)
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::Grid::new(("size_block", what)).num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                    ui.label(RichText::new(format!("The {what}")).color(pal().muted));
                    ui.label(RichText::new(dna::human_size(item)).color(pal().text));
                    ui.end_row();
                    ui.label(RichText::new("The picture").color(pal().muted));
                    let text = match picture {
                        None => "working out the size…".to_string(),
                        Some(Err(e)) => format!("can't tell ({e})"),
                        Some(Ok(n)) => format!("{}{}", if estimate { "about " } else { "" }, size_words(*n, item, what)),
                    };
                    let good = matches!(picture, Some(Ok(n)) if *n <= item);
                    ui.label(RichText::new(text).strong().color(if good { pal().good } else { pal().text }));
                    ui.end_row();
                });
                if !note.is_empty() {
                    ui.add(egui::Label::new(RichText::new(note).size(11.0).color(pal().muted)).wrap());
                }
            });
    }

    /// Saving a Digitalprint style that holds the whole item: a Deep Dataprint
    /// picture showing the Digitalprint, with the item in its colour channels.
    fn save_deep_window(&mut self, ctx: &egui::Context, i: usize) {
        let mut open = self.show_save;
        let mut go = false;
        let mut cancel = false;
        let mut look = self.settings.deep_look;
        let mut choice = secure::SealChoice::Off;
        // The size of each look: exact for items up to 64 MB (made in the
        // background), estimated from samples for bigger ones.
        let (deep_sizes, deep_exact): (Vec<Option<Result<u64, String>>>, bool) = {
            let e = &self.entries[i];
            let (a, style, effort) = (e.analysis.clone(), e.style, self.settings.file_pack);
            let exact = e.analysis.size <= crate::dataprint::BIG;
            let mut v = Vec::new();
            for l in crate::dataprint_deep::DeepLook::ALL {
                let key = format!("deep|{}|{}|{}|{:?}", a.hex(), style.id(), l.id(), effort);
                let a = a.clone();
                v.push(self.probe(ctx, key, move || {
                    Box::new(move || {
                        if exact {
                            let tmp = probe_path("png");
                            let pic = crate::dataprint_deep::digitalprint_visual(&a, style, l);
                            let r = crate::dataprint_deep::encode(&a.path, effort, &tmp, None, pic.as_ref(), None).map(|i| i.picture_bytes);
                            let _ = std::fs::remove_file(&tmp);
                            r
                        } else {
                            crate::dataprint::estimate_packed(&a.path).map(|(_, est)| est * 16 / (16 - l.bits()) as u64)
                        }
                    })
                }));
            }
            (v, exact)
        };
        egui::Window::new("Save Deep Dataprint picture")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .vscroll(true)
            .default_height(780.0)
            .default_width(480.0)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                let e = &self.entries[i];
                let what = match e.analysis.kind {
                    dna::Kind::File => "file",
                    dna::Kind::App => "app",
                    _ => "folder",
                };
                ui.label(RichText::new(format!("{} · {} · {} style", e.analysis.name, dna::human_size(e.analysis.size), e.style.label())).strong().color(pal().text));
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "One PNG that shows this Digitalprint and holds the whole {what} in its colour channels (four 16-bit channels: the top bits draw \
                             the picture, the rest hold the packed {what}). Recover gives back the exact {what}."
                        ))
                        .size(11.5)
                        .color(pal().muted),
                    )
                    .wrap(),
                );
                ui.add_space(8.0);
                let size_txt = |k: usize| match deep_sizes.get(k).cloned().flatten() {
                    Some(Ok(n)) => format!("{}{}", if deep_exact { "" } else { "about " }, short_size(n)),
                    Some(Err(_)) => "?".to_string(),
                    None => "…".to_string(),
                };
                ui.label(RichText::new("Looks like").color(pal().text));
                ui.horizontal(|ui| {
                    for (k, l) in crate::dataprint_deep::DeepLook::ALL.iter().enumerate() {
                        ui.radio_value(&mut look, *l, format!("{} · {}", l.label(), size_txt(k))).on_hover_text(l.about());
                    }
                });
                ui.label(RichText::new(look.about()).size(11.0).color(pal().muted));
                ui.add_space(6.0);
                let k = crate::dataprint_deep::DeepLook::ALL.iter().position(|l| *l == look).unwrap_or(0);
                Self::size_block(
                    ui,
                    e.analysis.size,
                    what,
                    deep_sizes.get(k).cloned().flatten().as_ref(),
                    !deep_exact,
                    if deep_exact {
                        "Worked out by making the picture. Pictures are at least 512 pixels across, so a small item can make a bigger picture."
                    } else {
                        "Estimated from samples of the item; the exact size is known once it is saved."
                    },
                );
                choice = secure::seal_section(ui, &mut self.seal_ui, &self.keyring, &mut self.settings, &mut self.show_keys, None);
                if let secure::SealChoice::Incomplete(why) = &choice {
                    ui.add_space(4.0);
                    ui.label(RichText::new(why).size(11.5).color(pal().bad));
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let ready = !matches!(choice, secure::SealChoice::Incomplete(_));
                    if ui.add_enabled(ready, primary_button("Save…")).clicked() {
                        go = true;
                    }
                    if ui.add(nav_button("Cancel")).clicked() {
                        cancel = true;
                    }
                });
            });
        self.show_save = open && !go && !cancel;
        if look != self.settings.deep_look {
            self.settings.deep_look = look;
            self.settings.save();
        }
        if go {
            let e = &self.entries[i];
            let seal = match choice {
                secure::SealChoice::Ready(spec) => Some(spec),
                _ => None,
            };
            // An encrypted picture's file name shouldn't give the item away.
            let default = if seal.is_some() { "encrypted.deep-dataprint.png".to_string() } else { format!("{}.deep-dataprint.png", e.analysis.name) };
            let (src, mode, effort, analysis, style) = (e.analysis.path.clone(), self.settings.file_mode, self.settings.file_pack, e.analysis.clone(), e.style);
            let d = rfd::AsyncFileDialog::new().set_title("Save the Deep Dataprint picture").set_file_name(default).add_filter("PNG picture", &["png"]);
            self.ask_one(dialogs::Ask::Save, d, move |app, _, path| {
                let out = if path.extension().map(|x| x.eq_ignore_ascii_case("png")).unwrap_or(false) { path } else { path.with_extension("png") };
                let task = Task::SaveBig { src, mode, effort, deep: Some(out), set: None, visual: Some(DeepVisual::Digitalprint(analysis, style, look)), seal };
                app.queue.push_back(task);
            });
        }
    }

    /// Saving a big file: everything is packed now, as one Deep Dataprint picture
    /// or (optionally) a set of pictures in the chosen look.
    fn save_big_window(&mut self, ctx: &egui::Context, i: usize) {
        let mut open = self.show_save;
        let mut go = false;
        let mut cancel = false;
        let mut split = self.settings.big_split && !self.settings.seal_on;
        let mut svg = self.settings.file_svg;
        let mut look = self.settings.deep_look;
        let mut choice = secure::SealChoice::Off;
        egui::Window::new("Save Dataprint")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .vscroll(true)
            .default_height(780.0)
            .default_width(500.0)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                let e = &self.entries[i];
                let Some(f) = &e.dataprint else { return };
                let Some(big) = &f.enc.preview_of else { return };
                let what = if f.enc.folder.is_some() { "folder" } else { "file" };
                ui.label(RichText::new(format!("{} · {}", e.analysis.name, dna::human_size(big.total))).strong().color(pal().text));
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "The whole {what} is packed now (it can take a while for big {what}s). Packed, it should come to about {}.",
                        dna::human_size(big.estimate)
                    ))
                    .size(11.5)
                    .color(pal().muted),
                );
                ui.add_space(8.0);
                // Estimated sizes of each option, from the packed estimate.
                let deep_of = |l: crate::dataprint_deep::DeepLook| (big.estimate as f64 * 16.0 / (16 - l.bits()) as f64) as u64;
                let bytes_px = 8.0 * (16 - look.bits()) as f64 / 16.0;
                let side = ((big.estimate as f64 / bytes_px).sqrt().ceil() as usize).div_ceil(64) * 64;
                let deep_size = deep_of(look);
                let set_size = |svg: bool| if svg { big.estimate * 4 / 3 } else { big.estimate };
                ui.radio_value(&mut split, false, RichText::new("One picture: Deep Dataprint (multi-channel)").color(pal().text));
                ui.label(
                    RichText::new(format!(
                        "    Four 16-bit colour channels in every pixel: about {side} × {side} pixels, about {} in one PNG. {}",
                        size_words(deep_size, big.total, what),
                        if side > crate::dataprint::MAX_SIDE { "Over 16384 pixels some viewers can't show it, but it still recovers." } else { "" }
                    ))
                    .size(11.0)
                    .color(pal().muted),
                );
                if !split {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("    Looks like").color(pal().text));
                        for l in crate::dataprint_deep::DeepLook::ALL {
                            ui.radio_value(&mut look, l, format!("{} · about {}", l.label(), short_size(deep_of(l)))).on_hover_text(l.about());
                        }
                    });
                    ui.label(
                        RichText::new(format!("    The picture shows the {} look, as on screen. {}", f.mode.label(), look.about().replace("digitalprint", "picture")))
                            .size(11.0)
                            .color(pal().muted),
                    );
                }
                ui.add_space(4.0);
                let per = crate::dataprint::part_cap(f.mode) as u64;
                let n = big.estimate.div_ceil(per).max(1);
                ui.add_enabled_ui(!self.settings.seal_on, |ui| {
                    ui.radio_value(&mut split, true, RichText::new(format!("A set of pictures in the {} look", f.mode.label())).color(pal().text))
                        .on_disabled_hover_text("A set of pictures can't be encrypted; encrypted big items are saved as one Deep Dataprint picture.");
                });
                ui.label(
                    RichText::new(format!(
                        "    About {n} picture{} of up to {} each, numbered part001, part002… In all about {}.",
                        if n == 1 { "" } else { "s" },
                        short_size(per),
                        size_words(set_size(svg), big.total, what)
                    ))
                        .size(11.0)
                        .color(pal().muted),
                );
                if split {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("    File type").color(pal().text));
                        ui.radio_value(&mut svg, false, format!("PNG · about {}", short_size(set_size(false))));
                        ui.radio_value(&mut svg, true, format!("SVG · about {}", short_size(set_size(true))));
                    });
                }
                ui.add_space(8.0);
                let chosen = if split { set_size(svg) } else { deep_size };
                Self::size_block(
                    ui,
                    big.total,
                    what,
                    Some(&Ok(chosen)),
                    true,
                    "Estimated from samples of the item; the exact size is known once it is saved.",
                );
                choice = secure::seal_section(ui, &mut self.seal_ui, &self.keyring, &mut self.settings, &mut self.show_keys, None);
                if self.settings.seal_on {
                    split = false;
                }
                if let secure::SealChoice::Incomplete(why) = &choice {
                    ui.add_space(4.0);
                    ui.label(RichText::new(why).size(11.5).color(pal().bad));
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let ready = !matches!(choice, secure::SealChoice::Incomplete(_));
                    if ui.add_enabled(ready, primary_button("Save…")).clicked() {
                        go = true;
                    }
                    if ui.add(nav_button("Cancel")).clicked() {
                        cancel = true;
                    }
                });
            });
        self.show_save = open && !go && !cancel;
        if split != self.settings.big_split || svg != self.settings.file_svg || look != self.settings.deep_look {
            self.settings.big_split = split;
            self.settings.file_svg = svg;
            self.settings.deep_look = look;
            self.settings.save();
        }
        if go {
            let Some(f) = &self.entries[i].dataprint else { return };
            let Some(big) = f.enc.preview_of.clone() else { return };
            let (mode, effort) = (f.mode, f.enc.effort);
            let name = self.entries[i].analysis.name.clone();
            let ext = if split && svg { "svg" } else { "png" };
            let seal = match choice {
                secure::SealChoice::Ready(spec) if !split => Some(spec),
                _ => None,
            };
            let default = if seal.is_some() { format!("encrypted.dataprint.{ext}") } else { format!("{name}.dataprint.{ext}") };
            // Deep Dataprint shows what is on screen: this Dataprint look.
            let art = (!split).then(|| {
                let (w, _, rgba) = crate::dataprint::preview(&f.enc, 2048);
                crate::render::Art { size: w, rgba }
            });
            let d = rfd::AsyncFileDialog::new()
                .set_title(if split { "Save the Dataprint pictures (numbered part001, part002…)" } else { "Save the Deep Dataprint picture" })
                .set_file_name(default)
                .add_filter(if ext == "svg" { "SVG picture" } else { "PNG picture" }, &[ext]);
            self.ask_one(dialogs::Ask::Save, d, move |app, _, path| {
                let has_ext = path.extension().map(|x| x.eq_ignore_ascii_case(ext)).unwrap_or(false);
                let task = match art {
                    None => {
                        let base = if has_ext { path.with_extension("") } else { path };
                        Task::SaveBig { src: big.path, mode, effort, deep: None, set: Some(crate::dataparts::PartOut { base, svg }), visual: None, seal: None }
                    }
                    Some(art) => {
                        let out = if has_ext { path } else { path.with_extension("png") };
                        Task::SaveBig { src: big.path, mode, effort, deep: Some(out), set: None, visual: Some(DeepVisual::Image(art, look)), seal }
                    }
                };
                app.queue.push_back(task);
            });
        }
    }

    /// Saving a Dataprint picture: the exact PNG, at its own size or enlarged
    /// 2×, 4× or 8× (each pixel a block, so it can still be recovered).
    fn save_dataprint_window(&mut self, ctx: &egui::Context, i: usize) {
        let mut open = self.show_save;
        let mut go = false;
        let mut cancel = false;
        let mut scale = self.settings.file_scale;
        let mut svg = self.settings.file_svg;
        let mut choice = secure::SealChoice::Off;
        // The exact size of the picture at every scale, for the file type chosen.
        let mut sizes: Vec<Option<Result<u64, String>>> = Vec::new();
        if let Some(enc) = self.entries[i].dataprint.as_ref().map(|f| f.enc.clone()) {
            let fmt_svg = self.settings.file_svg;
            for k in crate::dataprint::SCALES {
                if enc.parts.is_some() {
                    // A set: its pictures as made (an SVG of each is a third bigger).
                    let n = enc.picture_bytes;
                    sizes.push(Some(Ok(if fmt_svg { n * 4 / 3 + 1024 * enc.parts.as_ref().map(|p| p.count() as u64).unwrap_or(1) } else { n })));
                    continue;
                }
                if k > enc.max_scale() {
                    sizes.push(Some(Err("too big".into())));
                    continue;
                }
                let key = format!("fdna|{}|{}|{}|{}|{fmt_svg}|{k}", enc.name, enc.mode.id(), enc.original, enc.payload);
                let enc = enc.clone();
                sizes.push(self.probe(ctx, key, move || {
                    Box::new(move || if fmt_svg { Ok(enc.svg_at(k).len() as u64) } else { enc.png_at(k).map(|p| p.len() as u64) })
                }));
            }
        }
        egui::Window::new("Save Dataprint picture")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .vscroll(true)
            .default_height(780.0)
            .default_width(460.0)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                let e = &self.entries[i];
                let Some(f) = &e.dataprint else { return };
                let enc = &f.enc;
                let what = if enc.folder.is_some() { "folder" } else { "file" };
                let size_of = |k: usize| sizes.get(crate::dataprint::SCALES.iter().position(|x| *x == k).unwrap_or(0)).cloned().flatten();
                let words = |k: usize| match size_of(k) {
                    Some(Ok(n)) => size_words(n, enc.original, what),
                    Some(Err(_)) => "too big for this picture".to_string(),
                    None => "working out…".to_string(),
                };
                // Laid out like the Digitalprint save window: file type, size,
                // preview, then what the picture holds and how big it is.
                ui.label(RichText::new("File type").color(pal().text));
                ui.horizontal(|ui| {
                    ui.radio_value(&mut svg, false, "PNG picture");
                    ui.radio_value(&mut svg, true, "SVG vector picture");
                });
                ui.add(
                    egui::Label::new(
                        RichText::new(if svg {
                            "The SVG carries the exact PNG inside (about a third bigger) and shows it at the size you pick."
                        } else {
                            "PNG works everywhere. A Dataprint holds the whole item, so its size follows the item, not the picture size."
                        })
                        .size(11.0)
                        .color(pal().muted),
                    )
                    .wrap(),
                );
                ui.add_space(6.0);
                // A set's PNGs are saved as made; an SVG can still show them bigger.
                let max = if enc.parts.is_some() && !svg { 1 } else { enc.max_scale() };
                scale = scale.min(max);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Size").color(pal().text));
                    let name = |k: usize| {
                        let px = enc.width * k;
                        if k == 1 { format!("{px} × {px} · own size") } else { format!("{px} × {px} · {k}× enlarged") }
                    };
                    egui::ComboBox::from_id_salt("fdna_scale").selected_text(name(scale)).width(200.0).show_ui(ui, |ui| {
                        for k in crate::dataprint::SCALES {
                            ui.add_enabled_ui(k <= max, |ui| {
                                ui.selectable_value(&mut scale, k, format!("{} · {}", name(k), words(k)));
                            });
                        }
                    });
                });
                if let Some(p) = &enc.parts {
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!(
                                "Too big for one picture, so it is a set of {} pictures. They are saved together; keep them in one folder to recover it.",
                                p.count()
                            ))
                            .size(11.0)
                            .color(pal().accent_2),
                        )
                        .wrap(),
                    );
                }
                ui.add_space(8.0);
                ui.label(RichText::new("Preview").size(11.0).color(pal().muted));
                egui::Frame::new()
                    .fill(Color32::from_rgb(12, 16, 26))
                    .stroke(Stroke::new(1.0, pal().border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let side = 132.0;
                            let aspect = enc.height as f32 / enc.width.max(1) as f32;
                            let (r, _) = ui.allocate_exact_size(Vec2::new(side, side * aspect), Sense::hover());
                            ui.painter().image(f.tex.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                            ui.add_space(10.0);
                            ui.vertical(|ui| {
                                ui.add_space(4.0);
                                ui.label(RichText::new(&e.analysis.name).size(15.0).color(Color32::from_rgb(236, 238, 244)));
                                ui.label(RichText::new(format!("Dataprint · {}", f.mode.label())).size(12.0).color(Color32::from_rgb(150, 220, 210)));
                                ui.add_space(6.0);
                                let facts = [
                                    match &enc.folder {
                                        Some(fo) => format!("Folder: {} · {}", dna::human_size(enc.original), fo.describe()),
                                        None => format!("File: {}", dna::human_size(enc.original)),
                                    },
                                    match &enc.parts {
                                        Some(p) => format!("{} pictures · first {} × {} px", p.count(), enc.width, enc.height),
                                        None => format!("{} × {} px at its own size", enc.width, enc.height),
                                    },
                                    format!("Packing: {}", enc.method.label()),
                                    "Checks: CRC-32 and SHA-256".to_string(),
                                ];
                                for t in facts {
                                    ui.add(egui::Label::new(RichText::new(t).size(11.5).color(Color32::from_rgb(170, 176, 192))).wrap());
                                }
                            });
                        });
                    });
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(
                            "Nothing is written on a Dataprint: every pixel belongs to the item. Enlarging keeps it recoverable. \
                             Don't resize it to other sizes, edit it, screenshot it or save it as JPEG; use \"Recover from Fileprint\" to get the item back.",
                        )
                        .size(11.0)
                        .color(pal().muted),
                    )
                    .wrap(),
                );
                ui.add_space(6.0);
                Self::size_block(
                    ui,
                    enc.original,
                    what,
                    size_of(scale).as_ref(),
                    false,
                    &format!("{} picture at {scale}×. The {what} is recovered exactly from it.", if svg { "SVG" } else { "PNG" }),
                );
                let blocked = enc.parts.is_some().then_some("A set of pictures can't be encrypted. Pick a pixel look (such as DNA bases) so it fits in one picture, or a Digitalprint style to save it as one Deep Dataprint.");
                choice = secure::seal_section(ui, &mut self.seal_ui, &self.keyring, &mut self.settings, &mut self.show_keys, blocked);
                if let secure::SealChoice::Incomplete(why) = &choice {
                    ui.add_space(4.0);
                    ui.label(RichText::new(why).size(11.5).color(pal().bad));
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let ready = !matches!(choice, secure::SealChoice::Incomplete(_));
                    if ui.add_enabled(ready, primary_button("Save…")).clicked() {
                        go = true;
                    }
                    if ui.add(nav_button("Cancel")).clicked() {
                        cancel = true;
                    }
                });
            });
        self.show_save = open && !go && !cancel;
        if scale != self.settings.file_scale || svg != self.settings.file_svg {
            self.settings.file_scale = scale;
            self.settings.file_svg = svg;
            self.settings.save();
        }
        if go {
            let e = &self.entries[i];
            if let Some(f) = &e.dataprint {
                if f.enc.parts.is_some() {
                    let ext = if svg { "svg" } else { "png" };
                    let k = if svg { scale.min(f.enc.max_scale()) } else { 1 };
                    let d = rfd::AsyncFileDialog::new()
                        .set_title("Save the Dataprint pictures (numbered part001, part002…)")
                        .set_file_name(format!("{}.dataprint.{ext}", e.analysis.name))
                        .add_filter(if svg { "SVG picture" } else { "PNG picture" }, &[ext]);
                    self.ask_one(dialogs::Ask::Save, d, move |app, _, path| {
                        let base = if path.extension().map(|x| x.eq_ignore_ascii_case(ext)).unwrap_or(false) { path.with_extension("") } else { path };
                        app.queue.push_back(Task::SaveSet { idx: i, out: crate::dataparts::PartOut { base, svg }, scale: k });
                    });
                    return;
                }
                let scale = scale.min(f.enc.max_scale());
                let ext = if svg { "svg" } else { "png" };
                // Encrypt now (the picture on screen stays as it is).
                let sealed = match &choice {
                    secure::SealChoice::Ready(spec) => match f.enc.sealed(spec) {
                        Ok(s) => Some(s),
                        Err(err) => {
                            self.say(format!("Couldn't encrypt: {err}"), pal().bad);
                            return;
                        }
                    },
                    _ => None,
                };
                let shown = if sealed.is_some() { "encrypted".to_string() } else { e.analysis.name.clone() };
                let default = if scale > 1 { format!("{shown}.dataprint@{scale}x.{ext}") } else { format!("{shown}.dataprint.{ext}") };
                let want = if svg { export::Format::Svg } else { export::Format::Png };
                let plain = f.enc.clone();
                let d = rfd::AsyncFileDialog::new().set_title("Save Dataprint picture").set_file_name(&default).add_filter(if svg { "SVG picture" } else { "PNG picture" }, &[ext]);
                self.ask_one(dialogs::Ask::Save, d, move |app, _, mut path| {
                    if export::Format::from_path(&path) != Some(want) {
                        let mut name = path.file_name().map(|n| n.to_os_string()).unwrap_or_default();
                        name.push(format!(".{ext}"));
                        path.set_file_name(name);
                    }
                    let enc = sealed.as_ref().unwrap_or(&plain);
                    let bytes = if svg { Ok(enc.svg_at(scale).into_bytes()) } else { enc.png_at(scale) };
                    let lock = enc.encrypted.map(|c| format!(", encrypted with {}", c.label())).unwrap_or_default();
                    let msg = match bytes.and_then(|b| std::fs::write(&path, b).map_err(|e| e.to_string())) {
                        Ok(()) => (format!("Saved {}. It holds the whole file{lock}.", path.display()), pal().good),
                        Err(err) => (format!("Couldn't save: {err}"), pal().bad),
                    };
                    app.say(msg.0, msg.1);
                });
            }
        }
    }

    pub(super) fn save_window(&mut self, ctx: &egui::Context) {
        let Some(i) = self.current else {
            self.show_save = false;
            return;
        };
        if let Some(f) = &self.entries[i].dataprint {
            if f.enc.preview_of.is_some() {
                self.save_big_window(ctx, i);
            } else {
                self.save_dataprint_window(ctx, i);
            }
            return;
        }
        if self.entries[i].holds_file {
            self.save_deep_window(ctx, i);
            return;
        }
        let mut open = self.show_save;
        let mut go = false;
        let mut cancel = false;
        let before = self.settings.export_options();
        // The exact size of the picture these options make, worked out in the background.
        let (item_size, item_what, fp_size, fp_estimate) = {
            let e = &self.entries[i];
            let mut opts = self.settings.export_options();
            opts.style = e.style;
            // Very big PNGs are measured at 2048 and scaled up (an estimate),
            // instead of drawing the whole picture just to know its size.
            let big = opts.format == export::Format::Png && opts.size > 2048;
            let factor = if big { (opts.size as f64 / 2048.0).powi(2) } else { 1.0 };
            if big {
                opts.size = 2048;
            }
            let key = format!("fp|{}|{:?}", e.analysis.hex(), opts);
            let a = e.analysis.clone();
            let what = kind_word(&e.analysis);
            let size = e.analysis.size;
            // Only measure once the options have stayed the same for a moment.
            let settled = match &self.fp_seen {
                Some((k, t)) if *k == key => t.elapsed() > Duration::from_millis(400),
                _ => {
                    self.fp_seen = Some((key.clone(), Instant::now()));
                    false
                }
            };
            let probe = if settled || self.probes.contains_key(&key) {
                self.probe(ctx, key, move || {
                    Box::new(move || {
                        let tmp = probe_path(opts.format.ext());
                        let r = export::export(&tmp, &a, None, &opts, None)
                            .and_then(|_| std::fs::metadata(&tmp).map(|m| (m.len() as f64 * factor) as u64).map_err(|e| e.to_string()));
                        let _ = std::fs::remove_file(&tmp);
                        r
                    })
                })
            } else {
                ctx.request_repaint_after(Duration::from_millis(450));
                None
            };
            (size, what, probe, big)
        };
        egui::Window::new("Save Digitalprint picture")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(460.0)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                let a = &self.entries[i].analysis;
                ui.label(RichText::new("File type").color(pal().text));
                ui.horizontal(|ui| {
                    let f = &mut self.settings.format;
                    ui.radio_value(f, export::Format::Png, "PNG picture");
                    ui.radio_value(f, export::Format::Svg, "SVG vector picture");
                });
                let svg = self.settings.format == export::Format::Svg;
                ui.add(
                    egui::Label::new(
                        RichText::new(if svg {
                            "SVG is drawn with shapes instead of pixels, so it stays sharp at any size and is small to share."
                        } else {
                            "PNG works everywhere. A Digitalprint's size depends on the picture size you pick, not on the file: smaller sizes and \"Smaller file\" make it lighter."
                        })
                        .size(11.0)
                        .color(pal().muted),
                    )
                    .wrap(),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(if svg { "Display size" } else { "Size" }).color(pal().text));
                    let size = &mut self.settings.size;
                    let name = |n: usize| match n {
                        256 => "256 × 256 · small".to_string(),
                        512 => "512 × 512 · medium".to_string(),
                        1024 => "1024 × 1024 · standard".to_string(),
                        2048 => "2048 × 2048 · large".to_string(),
                        4096 => "4096 × 4096 · very large".to_string(),
                        8192 => "8192 × 8192 · huge (slow)".to_string(),
                        n => format!("{n} × {n} · custom"),
                    };
                    let custom = !crate::render::EXPORT_SIZES.contains(size);
                    egui::ComboBox::from_id_salt("save_size").selected_text(name(*size)).width(200.0).show_ui(ui, |ui| {
                        for n in crate::render::EXPORT_SIZES {
                            ui.selectable_value(size, n, name(n));
                        }
                        if ui.selectable_label(custom, "Custom size…").clicked() && !custom {
                            *size = match *size { 256 => 384, 512 => 640, 1024 => 768, 2048 => 1536, 4096 => 3072, _ => 6144 };
                        }
                    });
                    if !crate::render::EXPORT_SIZES.contains(size) {
                        ui.add(egui::DragValue::new(size).range(export::MIN_SIZE..=export::MAX_SIZE).speed(8.0).suffix(" px"))
                            .on_hover_text(format!("Any size from {} to {} pixels per side", export::MIN_SIZE, export::MAX_SIZE));
                    }
                });
                if !svg {
                    ui.checkbox(&mut self.settings.compact, "Smaller file (up to 256 colours)")
                        .on_hover_text("Keeps the look but stores at most 256 colours, which usually makes the PNG several times smaller.");
                }
                ui.add_space(6.0);
                egui::Grid::new("save_looks").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label(RichText::new("Background").color(pal().text));
                    let bd = &mut self.settings.backdrop;
                    egui::ComboBox::from_id_salt("save_bg").selected_text(bd.label()).width(180.0).show_ui(ui, |ui| {
                        for b in crate::looks::Backdrop::ALL {
                            ui.selectable_value(bd, b, b.label());
                        }
                    });
                    ui.end_row();
                    ui.label(RichText::new("Colour").color(pal().text));
                    let tn = &mut self.settings.tone;
                    egui::ComboBox::from_id_salt("save_tone").selected_text(tn.label()).width(180.0).show_ui(ui, |ui| {
                        for t in crate::looks::Tone::ALL {
                            ui.selectable_value(tn, t, t.label());
                        }
                    });
                    ui.end_row();
                });
                let backdrop = self.settings.backdrop;
                let hint = match backdrop {
                    crate::looks::Backdrop::Original => "Each style keeps the background it was designed with.",
                    crate::looks::Backdrop::Transparent => "Only the drawing is kept; everything around it is see-through, so it sits on any page or slide.",
                    crate::looks::Backdrop::White => "On white, styles made for dark backgrounds are re-inked (light lines become dark, keeping their colour).",
                    _ => "Styles made for light paper are re-inked to read well on this darker background.",
                };
                ui.add(egui::Label::new(RichText::new(hint).size(11.0).color(pal().muted)).wrap());
                let transparent = backdrop.light_caption();
                ui.add_space(8.0);
                ui.label(RichText::new("Write underneath the picture:").color(pal().text));
                ui.add_space(4.0);
                let l = &mut self.settings.label;
                ui.checkbox(&mut l.name, "The file or app name");
                ui.checkbox(&mut l.hash, format!("The {} hash", a.algo.label()));
                ui.checkbox(&mut l.time, "The date and time it was saved");
                ui.checkbox(&mut l.credit, format!("The app name (\"Made with Zanbaq v{VERSION}\")"));
                ui.add_space(8.0);
                ui.label(RichText::new("Preview").size(11.0).color(pal().muted));
                egui::Frame::new()
                    .fill(match backdrop {
                        crate::looks::Backdrop::White => Color32::WHITE,
                        crate::looks::Backdrop::Gray => Color32::from_rgb(77, 79, 87),
                        crate::looks::Backdrop::Black => Color32::from_rgb(9, 9, 11),
                        crate::looks::Backdrop::Transparent => pal().bg,
                        crate::looks::Backdrop::Original => Color32::from_rgb(12, 16, 26),
                    })
                    .stroke(Stroke::new(1.0, pal().border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let lines = export::caption_lines(a, l, &chrono::Local::now(), transparent);
                        if lines.is_empty() {
                            ui.label(RichText::new("Just the picture, nothing written under it.").color(pal().muted));
                        }
                        ui.vertical_centered(|ui| {
                            for line in lines {
                                let mut rt = RichText::new(line.text)
                                    .size(line.size * 0.55)
                                    .color(Color32::from_rgb(line.color[0], line.color[1], line.color[2]));
                                if line.face == crate::label::Face::Mono {
                                    rt = rt.monospace();
                                }
                                ui.add(egui::Label::new(rt).wrap());
                            }
                        });
                    });
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        RichText::new("The hash, hash type, name and date are always stored inside the picture, so it can be checked later.")
                            .size(11.0)
                            .color(pal().muted),
                    )
                    .wrap(),
                );
                ui.add_space(6.0);
                Self::size_block(
                    ui,
                    item_size,
                    item_what,
                    fp_size.as_ref(),
                    fp_estimate,
                    "A Digitalprint identifies the item; it doesn't hold it, so its size comes from the picture size, not the item. To keep the item itself, choose \"Dataprint\" in step 1.",
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.add(primary_button("Save…")).clicked() {
                        go = true;
                    }
                    if ui.add(nav_button("Cancel")).clicked() {
                        cancel = true;
                    }
                });
            });
        if self.settings.export_options() != before {
            self.save_settings();
        }
        self.show_save = open && !go && !cancel;
        if go {
            self.save_current();
        }
    }

    pub(super) fn about(&mut self, ctx: &egui::Context) {
        let icon = self.app_icon(ctx);
        let mut open = self.show_about;
        egui::Window::new("About Zanbaq")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(500.0)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                // Header: the icon, name and version, centred.
                ui.vertical_centered(|ui| {
                    ui.add_space(4.0);
                    if let Some(tex) = &icon {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(84.0), Sense::hover());
                        ui.painter().image(*tex, r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                    }
                    ui.add_space(6.0);
                    ui.label(RichText::new("Zanbaq").size(24.0).strong().color(pal().text));
                    pill(ui, &format!("Version {VERSION}"), pal().accent_ink);
                    ui.add_space(8.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Zanbaq transforms files, folders and applications into visual representations derived from \
                                 their actual binary content and cryptographic hashes.",
                            )
                            .size(14.0)
                            .color(pal().text),
                        )
                        .wrap(),
                    );
                });
                ui.add_space(10.0);
                about_section(ui, "License");
                ui.add(
                    egui::Label::new(
                        RichText::new(
                            "Copyright (C) 2026 Khalid Alkhaldi. Licensed under the PolyForm Noncommercial License 1.0.0: free for \
                             noncommercial use; commercial use is prohibited. Provided as is, without any warranty.",
                        )
                        .size(12.0)
                        .color(pal().muted),
                    )
                    .wrap(),
                );
                ui.horizontal(|ui| {
                    if ui.link(RichText::new("License").size(12.5)).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab("https://github.com/khalidt/Zanbaq/blob/main/LICENSE"));
                    }
                    ui.label(RichText::new("·").color(pal().muted));
                    if ui.link(RichText::new("Third-party licenses").size(12.5)).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab("https://github.com/khalidt/Zanbaq/blob/main/THIRD-PARTY-LICENSES.txt"));
                    }
                    ui.label(RichText::new("·").color(pal().muted));
                    if ui.link(RichText::new("Source code").size(12.5)).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab("https://github.com/khalidt/Zanbaq"));
                    }
                });
                ui.add_space(8.0);
                about_section(ui, "Updates");
                self.update_section(ui);
                if !has_release_notes() {
                    return;
                }
                ui.add_space(8.0);
                about_section(ui, "What's new in this version");
                // The changelog holds the notes for the latest release only.
                egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                    for line in include_str!("../../CHANGELOG.md").lines() {
                        let l = line.trim_end();
                        if let Some(h) = l.strip_prefix("## ") {
                            ui.add_space(6.0);
                            ui.label(RichText::new(h).strong().color(pal().accent_ink));
                        } else if let Some(h) = l.strip_prefix("### ") {
                            ui.label(RichText::new(h).size(11.5).color(pal().muted));
                        } else if let Some(item) = l.strip_prefix("- ") {
                            let item = item.replace("**", "").replace('`', "");
                            ui.add(egui::Label::new(RichText::new(format!("• {item}")).color(pal().text)).wrap());
                        }
                    }
                    ui.add_space(6.0);
                    if ui.link(RichText::new("Notes for earlier versions").size(12.0)).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(crate::update::RELEASES_PAGE));
                    }
                });
            });
        self.show_about = open;
    }
}

/// Whether the changelog has notes for a release (it can be empty).
pub(super) fn has_release_notes() -> bool {
    include_str!("../../CHANGELOG.md").lines().any(|l| l.starts_with("## "))
}

/// For screenshots only: ZANBAQ_SHOW_MENU=open|saved opens that menu
/// once, a few frames after start.
fn shot_menu(ui: &egui::Ui, resp: &egui::Response, which: &str) {
    if MENU_OPENED.get().is_some() || std::env::var("ZANBAQ_SHOW_MENU").ok().as_deref() != Some(which) {
        return;
    }
    if ui.ctx().cumulative_frame_nr() > 30 {
        let _ = MENU_OPENED.set(std::time::Instant::now());
        egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(resp));
    }
    ui.ctx().request_repaint();
}

static MENU_OPENED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// For screenshots: true once a menu asked for has finished fading in.
pub(super) fn menu_shot_settled() -> bool {
    if std::env::var_os("ZANBAQ_SHOW_MENU").is_none() {
        return true;
    }
    MENU_OPENED.get().map(|t| t.elapsed().as_secs_f32() > 0.6).unwrap_or(false)
}

/// A heading in the About window with a thin rule under it.
fn about_section(ui: &mut egui::Ui, title: &str) {
    ui.label(RichText::new(title).strong().size(14.0).color(pal().text));
    ui.add_space(2.0);
    let r = ui.available_rect_before_wrap();
    ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, pal().border));
    ui.add_space(6.0);
}
