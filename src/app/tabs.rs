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

//! Tabs: every opened file, comparison or check gets its own tab.
//!
//! The active tab's state lives in `DnaApp::view` / `DnaApp::current` so the
//! rest of the window works unchanged; inactive tabs keep theirs in `Tab`.

use super::*;
use eframe::egui::{Align, Key, Layout, Modifiers, RichText, Sense};

pub(super) struct Tab {
    pub(super) id: u64,
    /// Only meaningful while the tab is inactive.
    pub(super) view: View,
    pub(super) current: Option<usize>,
}

/// Where a newly read item should appear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Target {
    /// In its own tab (re-using an empty tab, or the tab already showing it).
    NewTab,
    /// Replace what this tab shows (e.g. redrawn with another hash type).
    Replace(u64),
    /// The file to check this tab's saved Digitalprint against.
    Check(u64),
}

enum TabKind {
    Empty,
    Item,
    Compare,
    Check,
}

impl DnaApp {
    pub(super) fn active_id(&self) -> u64 {
        self.tabs[self.active].id
    }

    fn state(&self, k: usize) -> (&View, Option<usize>) {
        if k == self.active {
            (&self.view, self.current)
        } else {
            (&self.tabs[k].view, self.tabs[k].current)
        }
    }

    /// The view and item of the tab with this id, wherever it is.
    pub(super) fn tab_state_mut(&mut self, id: u64) -> Option<(&mut View, &mut Option<usize>)> {
        let k = self.tabs.iter().position(|t| t.id == id)?;
        if k == self.active {
            Some((&mut self.view, &mut self.current))
        } else {
            let t = &mut self.tabs[k];
            Some((&mut t.view, &mut t.current))
        }
    }

    pub(super) fn activate(&mut self, k: usize) {
        if k == self.active || k >= self.tabs.len() {
            return;
        }
        let old = self.active;
        self.tabs[old].view = std::mem::replace(&mut self.view, View::Single);
        self.tabs[old].current = self.current;
        self.view = std::mem::replace(&mut self.tabs[k].view, View::Single);
        self.current = self.tabs[k].current;
        self.active = k;
    }

    pub(super) fn active_is_empty(&self) -> bool {
        matches!(self.view, View::Single) && self.current.is_none()
    }

    /// Open a new tab showing `view` / `current` and switch to it.
    pub(super) fn new_tab(&mut self, view: View, current: Option<usize>) {
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        self.tabs.push(Tab { id, view, current });
        self.activate(self.tabs.len() - 1);
    }

    /// Show `view` in the current tab if it's empty, otherwise in a new tab.
    pub(super) fn show_in_tab(&mut self, view: View, current: Option<usize>) {
        if self.active_is_empty() {
            self.view = view;
            self.current = current;
        } else {
            self.new_tab(view, current);
        }
    }

    /// Show an item: switch to a tab already showing it, else use a new tab.
    pub(super) fn open_in_tab(&mut self, idx: usize) {
        if let Some(k) = (0..self.tabs.len()).find(|&k| {
            let (v, c) = self.state(k);
            matches!(v, View::Single) && c == Some(idx)
        }) {
            self.activate(k);
        } else {
            self.show_in_tab(View::Single, Some(idx));
        }
    }

    /// Put a newly read item where it was asked for.
    pub(super) fn place(&mut self, idx: usize, target: Target) {
        match target {
            Target::Check(id) => {
                if let Some((view, cur)) = self.tab_state_mut(id) {
                    if let View::Check(c) = view {
                        c.against = Some(idx);
                    }
                    *cur = Some(idx);
                } else {
                    self.open_in_tab(idx);
                }
            }
            Target::Replace(id) => {
                if let Some((view, cur)) = self.tab_state_mut(id) {
                    *view = View::Single;
                    *cur = Some(idx);
                } else {
                    self.open_in_tab(idx);
                }
            }
            Target::NewTab => self.open_in_tab(idx),
        }
    }

    /// "Back" from a comparison or check: close that tab and go to the item's
    /// own tab (re-using it if it is already open, so nothing is shown twice).
    pub(super) fn back_from_view(&mut self) {
        let item = self.current;
        self.close_tab(self.active);
        if let Some(i) = item {
            self.open_in_tab(i);
        }
    }

    pub(super) fn close_tab(&mut self, k: usize) {
        if k >= self.tabs.len() {
            return;
        }
        if self.tabs.len() == 1 {
            self.view = View::Single;
            self.current = None;
            return;
        }
        self.tabs.remove(k);
        if k == self.active {
            self.active = k.min(self.tabs.len() - 1);
            self.view = std::mem::replace(&mut self.tabs[self.active].view, View::Single);
            self.current = self.tabs[self.active].current;
        } else if k < self.active {
            self.active -= 1;
        }
    }

    /// Back to a single empty tab (after the collection is cleared).
    pub(super) fn reset_tabs(&mut self) {
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        self.tabs = vec![Tab { id, view: View::Single, current: None }];
        self.active = 0;
        self.view = View::Single;
        self.current = None;
    }

    fn tab_info(&self, k: usize) -> (TabKind, String, String) {
        let (view, cur) = self.state(k);
        let name = |i: usize| self.entries.get(i).map(|e| e.analysis.name.clone()).unwrap_or_default();
        match view {
            View::Check(c) => {
                let saved = c.saved_name.clone().unwrap_or_else(|| c.file_name.clone());
                (TabKind::Check, format!("Check: {saved}"), format!("Saved Digitalprint {} ({saved})", c.file_name))
            }
            View::Compare(j) => {
                let a = cur.map(name).unwrap_or_default();
                let b = name(*j);
                (TabKind::Compare, format!("{a} ↔ {b}"), format!("Comparing {a} with {b}"))
            }
            View::Single => match cur.and_then(|i| self.entries.get(i)) {
                Some(e) => (
                    TabKind::Item,
                    e.analysis.name.clone(),
                    format!("{}\n{} · {}", e.analysis.path.display(), e.analysis.algo.label(), e.analysis.kind.label()),
                ),
                None => (TabKind::Empty, "New tab".into(), "Create Fileprint, or drop a file, folder or app here".into()),
            },
        }
    }

    /// Title for the window: the active tab's name.
    pub(super) fn window_title(&self) -> String {
        match self.tab_info(self.active) {
            (TabKind::Empty, ..) => format!("Zanbaq v{VERSION}"),
            (_, title, _) => format!("{title} · Zanbaq v{VERSION}"),
        }
    }

    /// Cmd/Ctrl+T new tab, Cmd/Ctrl+W close, Ctrl+Tab / Ctrl+Shift+Tab switch, Cmd/Ctrl+O open.
    pub(super) fn tab_shortcuts(&mut self, ctx: &egui::Context) {
        let (new, close, next, prev, open) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::COMMAND, Key::T),
                i.consume_key(Modifiers::COMMAND, Key::W),
                i.consume_key(Modifiers::CTRL, Key::Tab),
                i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::Tab),
                i.consume_key(Modifiers::COMMAND, Key::O),
            )
        });
        if new {
            self.new_tab(View::Single, None);
        }
        if close {
            self.close_tab(self.active);
        }
        let n = self.tabs.len();
        if next && n > 1 {
            self.activate((self.active + 1) % n);
        }
        if prev && n > 1 {
            self.activate((self.active + n - 1) % n);
        }
        if open {
            self.open_file(false);
        }
    }

    pub(super) fn tab_bar(&mut self, ui: &mut egui::Ui) {
        let mut activate = None;
        let mut close = None;
        let mut add = false;
        ui.horizontal(|ui| {
            egui::ScrollArea::horizontal().auto_shrink([false, true]).max_width(ui.available_width() - 44.0).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for k in 0..self.tabs.len() {
                        let active = k == self.active;
                        let (kind, title, hover) = self.tab_info(k);
                        let (view, cur) = self.state(k);
                        let dot = match kind {
                            TabKind::Empty => pal().muted,
                            TabKind::Item => pal().accent_ink,
                            TabKind::Compare => pal().accent_2,
                            TabKind::Check => pal().warn,
                        };
                        // A tiny picture of what the tab shows.
                        let icon = match view {
                            View::Check(c) => Some(c.tex.id()),
                            _ => cur.and_then(|i| self.entries.get(i)).map(|e| e.thumb.id()),
                        };
                        egui::Frame::new()
                            .fill(if active { pal().bg } else { pal().card })
                            .stroke(Stroke::new(1.0, if active { pal().accent.linear_multiply(0.7) } else { pal().border }))
                            .corner_radius(CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 })
                            .inner_margin(Margin { left: 8, right: 4, top: 5, bottom: 5 })
                            .show(ui, |ui| {
                                ui.set_max_width(250.0);
                                ui.horizontal(|ui| {
                                    let pic = match icon {
                                        Some(id) => ui.add(
                                            egui::Image::new((id, Vec2::splat(18.0)))
                                                .corner_radius(CornerRadius::same(9))
                                                .sense(Sense::click()),
                                        ),
                                        None => {
                                            let (r, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                                            ui.painter().circle_filled(r.center(), 4.0, dot);
                                            resp
                                        }
                                    };
                                    if pic.clicked() {
                                        activate = Some(k);
                                    }
                                    if pic.middle_clicked() {
                                        close = Some(k);
                                    }
                                    let text = RichText::new(&title).size(13.0).color(if active { pal().text } else { pal().muted });
                                    let label = ui
                                        .add(egui::Label::new(text).truncate().sense(Sense::click()))
                                        .on_hover_text(format!("{title}\n{hover}"));
                                    if label.clicked() {
                                        activate = Some(k);
                                    }
                                    if label.middle_clicked() {
                                        close = Some(k);
                                    }
                                    let x = ui
                                        .add(
                                            egui::Button::new(RichText::new("×").size(14.0).color(pal().muted))
                                                .frame(false)
                                                .min_size(Vec2::splat(18.0)),
                                        )
                                        .on_hover_text("Close tab (⌘W / Ctrl+W)");
                                    if x.clicked() {
                                        close = Some(k);
                                    }
                                });
                            });
                    }
                });
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(egui::Button::new(RichText::new("+").size(16.0).color(pal().text)).fill(pal().card).min_size(Vec2::new(30.0, 26.0)))
                    .on_hover_text("New tab (⌘T / Ctrl+T)")
                    .clicked()
                {
                    add = true;
                }
            });
        });
        if let Some(k) = close {
            self.close_tab(k);
        } else if let Some(k) = activate {
            self.activate(k);
        }
        if add {
            self.new_tab(View::Single, None);
        }
    }
}
