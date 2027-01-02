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

//! Encryption in the window: the Encryption part of the save windows, the
//! Keys window, and the prompt that unlocks an encrypted Dataprint.

use super::dialogs::Ask;
use super::DnaApp;
use crate::keys::Keyring;
use crate::seal::{Cipher, Spec};
use crate::settings::Settings;
use crate::widgets::*;
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};
use std::collections::HashSet;
use std::path::PathBuf;
use zeroize::Zeroizing;

/// What the save window's Encryption part chose.
pub(super) enum SealChoice {
    Off,
    Ready(Spec),
    Incomplete(String),
}

/// The Encryption part's state (passwords are never saved).
#[derive(Default)]
pub(super) struct SealUi {
    pub use_password: bool,
    pub password: Zeroizing<String>,
    pub repeat: Zeroizing<String>,
    pub show: bool,
    pub chosen: HashSet<[u8; 8]>,
    pub loaded: bool,
}

/// The Keys window's state.
#[derive(Default)]
pub(super) struct KeysUi {
    pub new_name: String,
    pub contact_name: String,
    pub contact_text: String,
    pub backup_for: Option<[u8; 8]>,
    pub backup_pw: Zeroizing<String>,
    pub backup_pw2: Zeroizing<String>,
    pub restore: Option<String>,
    pub restore_pw: Zeroizing<String>,
    pub forget: Option<[u8; 8]>,
    pub msg: Option<(String, bool)>,
    /// A file window to show once the Keys window is drawn.
    pub want: Option<KeysAsk>,
}

/// File windows the Keys window asks for.
pub(super) enum KeysAsk {
    SavePublic { name: String, text: String },
    SaveBackup { name: String, text: String },
    RestoreFile,
    ContactFile,
}

/// An encrypted Dataprint waiting for its password.
pub(super) struct UnlockUi {
    pub path: PathBuf,
    pub password: Zeroizing<String>,
    pub error: Option<String>,
}

fn hex(id: &[u8; 8]) -> String {
    id.iter().map(|b| format!("{b:02x}")).collect()
}

/// A rough strength for a password: (words, colour).
fn strength(p: &str) -> (&'static str, Color32) {
    let n = p.chars().count();
    let mut pool = 0u32;
    if p.chars().any(|c| c.is_ascii_lowercase()) {
        pool += 26;
    }
    if p.chars().any(|c| c.is_ascii_uppercase()) {
        pool += 26;
    }
    if p.chars().any(|c| c.is_ascii_digit()) {
        pool += 10;
    }
    if p.chars().any(|c| !c.is_ascii_alphanumeric()) {
        pool += 33;
    }
    let bits = n as f32 * (pool.max(1) as f32).log2();
    if n < 8 {
        ("too short: at least 8 characters", pal().bad)
    } else if bits < 45.0 {
        ("weak: make it longer", pal().bad)
    } else if bits < 65.0 {
        ("fair", pal().accent_2)
    } else if bits < 85.0 {
        ("good", pal().good)
    } else {
        ("strong", pal().good)
    }
}

/// The Encryption part of a save window. `blocked` explains why this
/// picture can't be encrypted (then the part is shown but can't be used).
pub(super) fn seal_section(ui: &mut egui::Ui, st: &mut SealUi, ring: &Keyring, settings: &mut Settings, show_keys: &mut bool, blocked: Option<&str>) -> SealChoice {
    if !st.loaded {
        st.loaded = true;
        st.use_password = true;
        let known: Vec<crate::keys::Recipient> = ring.recipients();
        st.chosen = settings.seal_keys.iter().filter_map(|h| known.iter().find(|r| &hex(&r.public.id()) == h).map(|r| r.public.id())).collect();
        if !st.chosen.is_empty() {
            st.use_password = false;
        }
    }
    let before = (settings.seal_on, settings.seal_cipher, settings.seal_keys.clone());
    ui.add_space(8.0);
    egui::Frame::new()
        .fill(pal().card)
        .stroke(Stroke::new(1.0, if settings.seal_on && blocked.is_none() { pal().accent } else { pal().border }))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.add_enabled(blocked.is_none(), egui::Checkbox::new(&mut settings.seal_on, RichText::new("Encrypt the data (optional)").strong().color(pal().text)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(small_button("Keys…")).on_hover_text("Make keys and add contacts' public keys").clicked() {
                        *show_keys = true;
                    }
                });
            });
            if let Some(why) = blocked {
                ui.add(egui::Label::new(RichText::new(why).size(11.0).color(pal().muted)).wrap());
                return;
            }
            if !settings.seal_on {
                ui.add(
                    egui::Label::new(
                        RichText::new("Lock the Dataprint with a password or a key, so only you (or the people you choose) can get the item back.")
                            .size(11.0)
                            .color(pal().muted),
                    )
                    .wrap(),
                );
                return;
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Cipher").color(pal().text));
                egui::ComboBox::from_id_salt("seal_cipher").selected_text(settings.seal_cipher.label()).width(200.0).show_ui(ui, |ui| {
                    for c in Cipher::ALL {
                        ui.selectable_value(&mut settings.seal_cipher, c, c.label()).on_hover_text(c.about());
                    }
                });
            });
            ui.label(RichText::new(settings.seal_cipher.about()).size(11.0).color(pal().muted));
            ui.add_space(6.0);
            ui.label(RichText::new("Unlock with").color(pal().text));
            ui.checkbox(&mut st.use_password, "A password (stretched with Argon2id)");
            if st.use_password {
                egui::Grid::new("seal_pw").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                    ui.label(RichText::new("Password").size(12.0).color(pal().muted));
                    ui.add(egui::TextEdit::singleline(&mut *st.password).password(!st.show).desired_width(220.0));
                    ui.end_row();
                    ui.label(RichText::new("Again").size(12.0).color(pal().muted));
                    ui.add(egui::TextEdit::singleline(&mut *st.repeat).password(!st.show).desired_width(220.0));
                    ui.end_row();
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut st.show, "Show");
                    if !st.password.is_empty() {
                        let (w, c) = strength(&st.password);
                        ui.label(RichText::new(format!("Strength: {w}")).size(11.5).color(c));
                    }
                });
            }
            let recipients = ring.recipients();
            ui.add_space(4.0);
            if recipients.is_empty() {
                ui.add(
                    egui::Label::new(
                        RichText::new("Keys: none yet. Under Keys… you can make your own key and add the public keys of people you send Dataprints to.")
                            .size(11.0)
                            .color(pal().muted),
                    )
                    .wrap(),
                );
            } else {
                ui.label(RichText::new("Keys (hybrid post-quantum: X25519 + ML-KEM-768)").size(12.0).color(pal().muted));
                for r in &recipients {
                    let id = r.public.id();
                    let mut on = st.chosen.contains(&id);
                    let who = if r.mine { "your key" } else { "contact" };
                    if ui.checkbox(&mut on, format!("{} · {} · {who}", r.name, r.public.fingerprint())).changed() {
                        if on {
                            st.chosen.insert(id);
                        } else {
                            st.chosen.remove(&id);
                        }
                    }
                }
            }
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    RichText::new(
                        "Nothing about the item is written on the outside. Without the password or one of the keys, nobody can get it back, not even you.",
                    )
                    .size(11.0)
                    .color(pal().accent_2),
                )
                .wrap(),
            );
        });
    let recipients = ring.recipients();
    settings.seal_keys = recipients.iter().filter(|r| st.chosen.contains(&r.public.id())).map(|r| hex(&r.public.id())).collect();
    if (settings.seal_on, settings.seal_cipher, settings.seal_keys.clone()) != before {
        settings.save();
    }
    if !settings.seal_on || blocked.is_some() {
        return SealChoice::Off;
    }
    let keys: Vec<crate::keys::PublicKey> = recipients.into_iter().filter(|r| st.chosen.contains(&r.public.id())).map(|r| r.public).collect();
    if st.use_password {
        if st.password.chars().count() < 8 {
            return SealChoice::Incomplete("Enter a password of at least 8 characters.".into());
        }
        if *st.password != *st.repeat {
            return SealChoice::Incomplete("The two passwords don't match.".into());
        }
    }
    if !st.use_password && keys.is_empty() {
        return SealChoice::Incomplete("Choose a password or at least one key.".into());
    }
    let password = st.use_password.then(|| Zeroizing::new(st.password.to_string()));
    SealChoice::Ready(Spec { cipher: settings.seal_cipher, password, recipients: keys })
}

impl DnaApp {
    /// Keys: your key pairs and your contacts' public keys.
    pub(super) fn keys_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_keys;
        let ring = &mut self.keyring;
        let ku = &mut self.keys_ui;
        egui::Window::new("Keys")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(560.0)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(
                            "A key lets people encrypt Dataprints that only its owner can open. Each key is a hybrid post-quantum pair \
                             (X25519 + ML-KEM-768). Share your public key; keep your key itself private and backed up.",
                        )
                        .size(11.5)
                        .color(pal().muted),
                    )
                    .wrap(),
                );
                let mut say = |text: String, ok: bool| ku.msg = Some((text, ok));
                egui::ScrollArea::vertical().max_height(460.0).show(ui, |ui| {
                    ui.add_space(8.0);
                    ui.label(RichText::new(format!("Your keys ({})", ring.mine.len())).strong().color(pal().text));
                    let mut forget_now = None;
                    let mut backup_now = None;
                    for k in &ring.mine {
                        let id = k.public.id();
                        egui::Frame::new().fill(pal().card).corner_radius(CornerRadius::same(6)).inner_margin(Margin::same(8)).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&k.name).color(pal().text));
                                ui.label(RichText::new(k.public.fingerprint()).monospace().size(12.0).color(pal().accent_ink));
                                ui.label(RichText::new(format!("made {}", k.created)).size(11.0).color(pal().muted));
                            });
                            ui.horizontal(|ui| {
                                if ui.add(small_button("Copy public key")).clicked() {
                                    ui.ctx().copy_text(k.public.to_text());
                                    say(format!("Copied the public key of \"{}\". Send it to people who will encrypt for you.", k.name), true);
                                }
                                if ui.add(small_button("Save public key…")).clicked() {
                                    ku.want = Some(KeysAsk::SavePublic { name: k.name.clone(), text: format!("{}\n", k.public.to_text()) });
                                }
                                if ui.add(small_button("Back up…")).clicked() {
                                    ku.backup_for = Some(id);
                                }
                                if ui.add(small_button("Forget…")).clicked() {
                                    ku.forget = Some(id);
                                }
                            });
                            if ku.backup_for == Some(id) {
                                ui.label(RichText::new("A backup is protected by its own password. Keep both somewhere safe.").size(11.0).color(pal().muted));
                                ui.horizontal(|ui| {
                                    ui.add(egui::TextEdit::singleline(&mut *ku.backup_pw).password(true).hint_text("Backup password").desired_width(170.0));
                                    ui.add(egui::TextEdit::singleline(&mut *ku.backup_pw2).password(true).hint_text("Again").desired_width(170.0));
                                    let ok = ku.backup_pw.chars().count() >= 8 && *ku.backup_pw == *ku.backup_pw2;
                                    if ui.add_enabled(ok, primary_button("Save backup…")).on_disabled_hover_text("At least 8 characters, typed twice the same").clicked() {
                                        backup_now = Some(id);
                                    }
                                });
                            }
                            if ku.forget == Some(id) {
                                ui.label(
                                    RichText::new("Forget this key? Dataprints encrypted only for it can't be opened here any more (unless you restore a backup).")
                                        .size(11.5)
                                        .color(pal().bad),
                                );
                                ui.horizontal(|ui| {
                                    if ui.add(small_button("Forget the key")).clicked() {
                                        forget_now = Some(id);
                                    }
                                    if ui.add(small_button("Keep it")).clicked() {
                                        ku.forget = None;
                                    }
                                });
                            }
                        });
                        ui.add_space(4.0);
                    }
                    if let Some(id) = backup_now {
                        if let Some(k) = ring.mine.iter().find(|k| k.public.id() == id) {
                            // The backup is made now; only its file name is asked for.
                            match k.backup(&ku.backup_pw) {
                                Ok(text) => {
                                    ku.want = Some(KeysAsk::SaveBackup { name: k.name.clone(), text });
                                    ku.backup_for = None;
                                    ku.backup_pw = Zeroizing::new(String::new());
                                    ku.backup_pw2 = Zeroizing::new(String::new());
                                }
                                Err(e) => say(format!("Couldn't make the backup: {e}"), false),
                            }
                        }
                    }
                    if let Some(id) = forget_now {
                        match ring.remove_mine(&id) {
                            Ok(()) => say("The key was taken off this computer.".into(), true),
                            Err(e) => say(format!("Couldn't forget the key: {e}"), false),
                        }
                        ku.forget = None;
                    }
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut ku.new_name).hint_text("Name, e.g. Khalid").desired_width(200.0));
                        if ui.add(primary_button("Make a key")).clicked() {
                            match ring.create(&ku.new_name) {
                                Ok(k) => {
                                    let text = format!("Made the key \"{}\" ({}). Back it up: without it, Dataprints encrypted for it can't be opened.", k.name, k.public.fingerprint());
                                    say(text, true);
                                    ku.new_name.clear();
                                }
                                Err(e) => say(format!("Couldn't make the key: {e}"), false),
                            }
                        }
                        if ui.add(small_button("Restore a backup…")).clicked() {
                            ku.want = Some(KeysAsk::RestoreFile);
                        }
                    });
                    if ku.restore.is_some() {
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(&mut *ku.restore_pw).password(true).hint_text("The backup's password").desired_width(200.0));
                            if ui.add_enabled(!ku.restore_pw.is_empty(), primary_button("Restore")).clicked() {
                                let text = ku.restore.clone().unwrap_or_default();
                                match ring.import_backup(&text, &ku.restore_pw) {
                                    Ok(name) => {
                                        say(format!("Restored the key \"{name}\"."), true);
                                        ku.restore = None;
                                        ku.restore_pw = Zeroizing::new(String::new());
                                    }
                                    Err(e) => say(e, false),
                                }
                            }
                            if ui.add(small_button("Cancel")).clicked() {
                                ku.restore = None;
                            }
                        });
                    }

                    ui.add_space(12.0);
                    ui.label(RichText::new(format!("Contacts ({})", ring.contacts.len())).strong().color(pal().text));
                    ui.label(RichText::new("Public keys of people you encrypt Dataprints for.").size(11.0).color(pal().muted));
                    let mut drop_contact = None;
                    for c in &ring.contacts {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&c.name).color(pal().text));
                            ui.label(RichText::new(c.public.fingerprint()).monospace().size(12.0).color(pal().accent_ink));
                            ui.label(RichText::new(format!("added {}", c.added)).size(11.0).color(pal().muted));
                            if ui.add(small_button("Forget")).clicked() {
                                drop_contact = Some(c.public.id());
                            }
                        });
                    }
                    if let Some(id) = drop_contact {
                        if let Err(e) = ring.remove_contact(&id) {
                            say(format!("Couldn't forget the contact: {e}"), false);
                        }
                    }
                    ui.add_space(4.0);
                    ui.add(egui::TextEdit::singleline(&mut ku.contact_name).hint_text("Contact's name").desired_width(f32::INFINITY));
                    ui.add(
                        egui::TextEdit::multiline(&mut ku.contact_text)
                            .hint_text("Paste their public key (it starts with zanbaq-public-key-1:)")
                            .desired_rows(3)
                            .desired_width(f32::INFINITY)
                            .font(egui::TextStyle::Monospace),
                    );
                    ui.horizontal(|ui| {
                        if ui.add(primary_button("Add contact")).clicked() {
                            match ring.add_contact(&ku.contact_name, &ku.contact_text) {
                                Ok(n) => {
                                    say(format!("Added the contact \"{n}\". Compare the fingerprint with them to be sure it's really theirs."), true);
                                    ku.contact_name.clear();
                                    ku.contact_text.clear();
                                }
                                Err(e) => say(e, false),
                            }
                        }
                        if ui.add(small_button("From a file…")).clicked() {
                            ku.want = Some(KeysAsk::ContactFile);
                        }
                    });
                });
                if let Some((m, ok)) = &ku.msg {
                    ui.add_space(6.0);
                    ui.add(egui::Label::new(RichText::new(m).size(12.0).color(if *ok { pal().good } else { pal().bad })).wrap());
                }
            });
        self.show_keys = open;
        self.keys_file_window();
    }

    /// Show the file window the Keys window asked for, if any.
    fn keys_file_window(&mut self) {
        let Some(want) = self.keys_ui.want.take() else { return };
        let say = |app: &mut DnaApp, text: String, ok: bool| app.keys_ui.msg = Some((text, ok));
        match want {
            KeysAsk::SavePublic { name, text } => {
                let d = rfd::AsyncFileDialog::new().set_title("Save the public key").set_file_name(format!("{name}.zanbaq-public-key.txt"));
                self.ask_one(Ask::Save, d, move |app, _, p| match std::fs::write(&p, text) {
                    Ok(()) => say(app, format!("Saved the public key to {}.", p.display()), true),
                    Err(e) => say(app, format!("Couldn't save it: {e}"), false),
                });
            }
            KeysAsk::SaveBackup { name, text } => {
                let d = rfd::AsyncFileDialog::new().set_title("Save the key backup").set_file_name(format!("{name}.zanbaq-key-backup.txt"));
                self.ask_one(Ask::Save, d, move |app, _, p| match std::fs::write(&p, text) {
                    Ok(()) => say(app, format!("Saved a password-protected backup to {}.", p.display()), true),
                    Err(e) => say(app, format!("Couldn't save the backup: {e}"), false),
                });
            }
            KeysAsk::RestoreFile => {
                let d = rfd::AsyncFileDialog::new().set_title("Choose a key backup");
                self.ask_one(Ask::File, d, move |app, _, p| match std::fs::read_to_string(&p) {
                    Ok(t) => app.keys_ui.restore = Some(t),
                    Err(e) => say(app, format!("Couldn't read it: {e}"), false),
                });
            }
            KeysAsk::ContactFile => {
                let d = rfd::AsyncFileDialog::new().set_title("Choose a public key file");
                self.ask_one(Ask::File, d, move |app, _, p| match std::fs::read_to_string(&p) {
                    Ok(t) => app.keys_ui.contact_text = t.trim().to_string(),
                    Err(e) => say(app, format!("Couldn't read it: {e}"), false),
                });
            }
        }
    }

    /// The password prompt for an encrypted Dataprint.
    pub(super) fn unlock_window(&mut self, ctx: &egui::Context) {
        let Some(u) = &mut self.unlock else { return };
        let mut open = true;
        let mut go = false;
        let mut cancel = false;
        let name = u.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        egui::Window::new("Unlock Dataprint")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(420.0)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(RichText::new(&name).strong().color(pal().text));
                ui.add(egui::Label::new(RichText::new("This Dataprint is encrypted. Enter its password to get the item back.").size(12.0).color(pal().muted)).wrap());
                ui.add_space(6.0);
                let resp = ui.add(egui::TextEdit::singleline(&mut *u.password).password(true).hint_text("Password").desired_width(f32::INFINITY));
                resp.request_focus();
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    go = true;
                }
                if let Some(e) = &u.error {
                    ui.label(RichText::new(e).size(12.0).color(pal().bad));
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.add(primary_button("Unlock")).clicked() {
                        go = true;
                    }
                    if ui.add(nav_button("Cancel")).clicked() {
                        cancel = true;
                    }
                });
            });
        if !open || cancel {
            self.unlock = None;
            return;
        }
        if go {
            let path = u.path.clone();
            let pw = Zeroizing::new(u.password.to_string());
            let unlock = crate::seal::Unlock { password: Some(&pw), keys: &self.keyring.mine };
            match crate::dataprint::open_with(&path, &unlock) {
                Ok(opened) => {
                    self.unlock = None;
                    self.recover_opened(opened);
                }
                Err(e) => {
                    if let Some(u) = &mut self.unlock {
                        u.error = Some(e);
                        u.password = Zeroizing::new(String::new());
                    }
                }
            }
        }
    }
}
