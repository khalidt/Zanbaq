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

//! Updates in the window: an automatic check on start (at most once a day,
//! can be turned off), a badge when a newer version is out, and a window to
//! install it and restart.

use super::*;
use crate::update::{self, Release};
use eframe::egui::RichText;

#[derive(Clone, Debug)]
pub(super) enum UpdState {
    Idle,
    Checking,
    Current,
    Available(Release),
    Installing(Release),
    Installed(PathBuf),
    Failed { why: String, release: Option<Release>, manual: bool },
}

/// How often the automatic check runs.
const EVERY: i64 = 20 * 3600;

impl DnaApp {
    fn upd(&self) -> UpdState {
        self.upd.lock().map(|g| g.clone()).unwrap_or(UpdState::Idle)
    }

    fn set_upd(slot: &Arc<std::sync::Mutex<UpdState>>, s: UpdState) {
        if let Ok(mut g) = slot.lock() {
            *g = s;
        }
    }

    /// On start: tidy up after an earlier update and check for a new one if due.
    pub(super) fn startup_update(&mut self, ctx: &egui::Context) {
        // Screenshots don't look for updates (unless pointed at a test release).
        if self.shot.is_some() {
            if std::env::var_os("ZANBAQ_UPDATE_URL").is_some() {
                self.show_update = std::env::var_os("ZANBAQ_SHOW_UPDATE").is_some();
                self.check_updates(ctx, true);
            }
            return;
        }
        update::tidy();
        let now = chrono::Local::now().timestamp();
        if self.settings.update_check && now - self.settings.update_last > EVERY {
            self.check_updates(ctx, false);
        }
    }

    /// Ask GitHub for the latest release in the background.
    pub(super) fn check_updates(&mut self, ctx: &egui::Context, manual: bool) {
        if matches!(self.upd(), UpdState::Checking | UpdState::Installing(_)) {
            return;
        }
        self.settings.update_last = chrono::Local::now().timestamp();
        self.save_settings();
        Self::set_upd(&self.upd, UpdState::Checking);
        let slot = self.upd.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let s = match update::check() {
                Ok(Some(r)) => UpdState::Available(r),
                Ok(None) => UpdState::Current,
                Err(why) => UpdState::Failed { why, release: None, manual },
            };
            Self::set_upd(&slot, s);
            ctx.request_repaint();
        });
    }

    fn install_update(&mut self, ctx: &egui::Context, rel: Release) {
        Self::set_upd(&self.upd, UpdState::Installing(rel.clone()));
        let slot = self.upd.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let s = match update::install(&rel) {
                Ok(path) => UpdState::Installed(path),
                Err(why) => UpdState::Failed { why, release: Some(rel), manual: true },
            };
            Self::set_upd(&slot, s);
            ctx.request_repaint();
        });
    }

    /// A small "Update available" button, shown only when there is one.
    pub(super) fn update_badge(&mut self, ui: &mut egui::Ui) {
        let label = match self.upd() {
            UpdState::Available(r) | UpdState::Installing(r) => format!("Update to v{}", r.version),
            UpdState::Installed(_) => "Restart to update".to_string(),
            _ => return,
        };
        if ui.add(primary_button(&label)).on_hover_text("A newer version of Zanbaq is ready").clicked() {
            self.show_update = true;
        }
    }

    /// The window that shows what's new and installs it.
    pub(super) fn update_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_update;
        let state = self.upd();
        let mut install = None;
        let mut restart = None;
        let mut page = None;
        egui::Window::new("Update Zanbaq")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(460.0)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                match &state {
                    UpdState::Available(r) | UpdState::Installing(r) | UpdState::Failed { release: Some(r), .. } => {
                        ui.label(RichText::new(format!("Zanbaq v{} is available.", r.version)).strong().color(pal().text));
                        ui.label(RichText::new(format!("You have v{VERSION}.")).color(pal().muted));
                        if !r.notes.trim().is_empty() {
                            ui.add_space(6.0);
                            ui.label(RichText::new("What's new").color(pal().text));
                            egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                                ui.add(egui::Label::new(RichText::new(plain_notes(&r.notes)).size(12.0).color(pal().muted)).wrap());
                            });
                        }
                        ui.add_space(8.0);
                        if let UpdState::Failed { why, .. } = &state {
                            ui.add(egui::Label::new(RichText::new(why).color(pal().bad)).wrap());
                            ui.add_space(6.0);
                        }
                        ui.horizontal(|ui| {
                            if matches!(state, UpdState::Installing(_)) {
                                ui.spinner();
                                ui.label(RichText::new("Downloading and checking the new version…").color(pal().muted));
                            } else {
                                if r.program.is_some() && ui.add(primary_button("Install and restart")).clicked() {
                                    install = Some(r.clone());
                                }
                                if ui.add(nav_button("Release page")).clicked() {
                                    page = Some(r.page.clone());
                                }
                            }
                        });
                        if r.program.is_none() {
                            ui.add(egui::Label::new(RichText::new("This release has no ready-made download for this computer. Get it from the release page.").size(11.5).color(pal().muted)).wrap());
                        }
                    }
                    UpdState::Installed(path) => {
                        ui.label(RichText::new("The new version is installed.").strong().color(pal().good));
                        ui.label(RichText::new("Restart Zanbaq to start using it.").color(pal().muted));
                        ui.add_space(8.0);
                        if ui.add(primary_button("Restart now")).clicked() {
                            restart = Some(path.clone());
                        }
                    }
                    _ => {
                        ui.label(RichText::new(format!("You have the latest version (v{VERSION}).")).color(pal().text));
                    }
                }
            });
        if let Some(r) = install {
            self.install_update(ctx, r);
        }
        if let Some(url) = page {
            ctx.open_url(egui::OpenUrl::new_tab(url));
        }
        if let Some(path) = restart {
            match update::relaunch(&path) {
                Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                Err(e) => self.say(format!("Couldn't restart ({e}). Please start Zanbaq again."), pal().bad),
            }
        }
        self.show_update = open;
    }

    /// The Updates part of the About window.
    pub(super) fn update_section(&mut self, ui: &mut egui::Ui) {
        let before = self.settings.update_check;
        ui.checkbox(&mut self.settings.update_check, "Check for updates automatically")
            .on_hover_text(format!("Once a day at most, Zanbaq asks GitHub ({}) for the latest version. Nothing about your files is sent.", update::REPO));
        if self.settings.update_check != before {
            self.save_settings();
        }
        let state = self.upd();
        ui.horizontal(|ui| {
            let busy = matches!(state, UpdState::Checking | UpdState::Installing(_));
            if ui.add_enabled(!busy, nav_button("Check now")).clicked() {
                self.check_updates(ui.ctx(), true);
            }
            let (text, color) = match &state {
                UpdState::Checking => ("Checking…".to_string(), pal().muted),
                UpdState::Current => (format!("You have the latest version (v{VERSION})."), pal().good),
                UpdState::Available(r) => (format!("v{} is available.", r.version), pal().accent_ink),
                UpdState::Installing(r) => (format!("Installing v{}…", r.version), pal().muted),
                UpdState::Installed(_) => ("Installed. Restart to use it.".to_string(), pal().good),
                UpdState::Failed { why, manual: true, .. } => (why.clone(), pal().bad),
                _ => (String::new(), pal().muted),
            };
            ui.add(egui::Label::new(RichText::new(text).size(12.0).color(color)).wrap());
            if matches!(state, UpdState::Available(_) | UpdState::Installed(_)) && ui.add(primary_button("Open")).clicked() {
                self.show_update = true;
            }
        });
        if ui.link(RichText::new("All releases").size(12.0)).clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(update::RELEASES_PAGE));
        }
    }
}

/// Release notes written in Markdown, as plain text: no heading marks or
/// emphasis, bullets as dots.
fn plain_notes(md: &str) -> String {
    md.trim()
        .lines()
        .map(|l| {
            let t = l.trim_end().replace("**", "").replace('`', "");
            let lead = t.len() - t.trim_start().len();
            let body = t.trim_start();
            if let Some(h) = body.strip_prefix('#') {
                h.trim_start_matches('#').trim().to_string()
            } else if let Some(item) = body.strip_prefix("- ").or_else(|| body.strip_prefix("* ")) {
                format!("{}• {item}", " ".repeat(lead))
            } else {
                t
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
