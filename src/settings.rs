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

//! Remembered choices: the default hash and the label options for saving.

use crate::dna::Algo;
use crate::export::{ExportOptions, Format, LabelOptions};
use crate::looks::{Backdrop, Tone};
use crate::styles::Style;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub default_algo: Algo,
    pub label: LabelOptions,
    pub format: Format,
    pub size: usize,
    /// Light theme instead of dark.
    pub light: bool,
    /// Background for saved pictures.
    pub backdrop: Backdrop,
    /// Colour treatment for saved pictures.
    pub tone: Tone,
    /// Look used for Dataprint pictures.
    pub file_mode: crate::dataprint::Mode,
    /// Enlargement for saved Dataprint pictures (1, 2, 4 or 8).
    pub file_scale: usize,
    /// How hard Dataprint works on the size.
    pub file_pack: crate::filepack::Effort,
    /// Save Dataprint pictures as SVG (holding the exact PNG) instead of PNG.
    pub file_svg: bool,
    /// Big files: a set of pictures in the chosen look instead of one Deep Dataprint picture.
    pub big_split: bool,
    /// How Deep Dataprint pictures look.
    pub deep_look: crate::dataprint_deep::DeepLook,
    /// Visual style for new Digitalprints.
    pub style: Style,
    /// Save Digitalprint PNGs with at most 256 colours (much smaller files).
    pub compact: bool,
    /// Look for a newer version on start (at most once a day).
    pub update_check: bool,
    /// When updates were last looked for (seconds since 1970).
    pub update_last: i64,
    /// Encrypt saved Dataprints (the password is never saved).
    pub seal_on: bool,
    /// Cipher for encrypted Dataprints.
    pub seal_cipher: crate::seal::Cipher,
    /// Keys (hex ids) chosen last time to encrypt for.
    pub seal_keys: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { default_algo: Algo::Sha256, label: LabelOptions::default(), format: Format::Png, size: 1024, light: false, backdrop: Backdrop::Original, tone: Tone::Color, file_mode: crate::dataprint::Mode::Bases, file_scale: 1, file_pack: crate::filepack::Effort::Fast, file_svg: false, big_split: false, deep_look: crate::dataprint_deep::DeepLook::Sharp, style: Style::Classic, compact: true, update_check: true, update_last: 0, seal_on: false, seal_cipher: crate::seal::Cipher::XChaCha20Poly1305, seal_keys: Vec::new() }
    }
}

fn path() -> Option<PathBuf> {
    // A separate settings folder, e.g. for a portable copy or for testing.
    if let Some(d) = std::env::var_os("ZANBAQ_HOME") {
        return Some(PathBuf::from(d).join("settings.txt"));
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let dir = if cfg!(target_os = "macos") {
        home?.join("Library/Application Support/Zanbaq")
    } else if cfg!(target_os = "windows") {
        PathBuf::from(std::env::var_os("APPDATA")?).join("Zanbaq")
    } else if let Some(x) = std::env::var_os("XDG_CONFIG_HOME") {
        PathBuf::from(x).join("zanbaq")
    } else {
        home?.join(".config/zanbaq")
    };
    Some(dir.join("settings.txt"))
}

impl Settings {
    pub fn load() -> Self {
        let mut s = Settings::default();
        let Some(p) = path() else { return s };
        let Ok(text) = std::fs::read_to_string(p) else { return s };
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let on = v.trim() == "true";
            match k.trim() {
                "default_hash" => {
                    if let Some(a) = Algo::from_label(v) {
                        s.default_algo = a;
                    }
                }
                "label_name" => s.label.name = on,
                "label_hash" => s.label.hash = on,
                "label_time" => s.label.time = on,
                "label_app" => s.label.credit = on,
                "theme" => s.light = v.trim() == "light",
                "background" => s.backdrop = Backdrop::from_name(v).unwrap_or_default(),
                "tone" => s.tone = Tone::from_name(v).unwrap_or_default(),
                "dataprint" => s.file_mode = crate::dataprint::Mode::from_name(v).unwrap_or_default(),
                "dataprint_scale" => {
                    if let Ok(n) = v.trim().parse::<usize>() {
                        if crate::dataprint::SCALES.contains(&n) {
                            s.file_scale = n;
                        }
                    }
                }
                "dataprint_deep" => s.deep_look = crate::dataprint_deep::DeepLook::from_name(v).unwrap_or_default(),
                "dataprint_big" => s.big_split = v.trim() == "split",
                "dataprint_format" => s.file_svg = v.trim() == "svg",
                "dataprint_packing" => s.file_pack = crate::filepack::Effort::from_name(v).unwrap_or_default(),
                "style" => s.style = Style::from_name(v).unwrap_or_default(),
                "save_compact" => s.compact = on,
                "update_check" => s.update_check = on,
                "update_last" => s.update_last = v.trim().parse().unwrap_or(0),
                "encrypt" => s.seal_on = on,
                "encryption_cipher" => s.seal_cipher = crate::seal::Cipher::from_name(v).unwrap_or_default(),
                "encryption_keys" => s.seal_keys = v.split(',').map(|k| k.trim().to_string()).filter(|k| !k.is_empty()).collect(),
                "save_format" => {
                    if let Some(f) = Format::from_name(v) {
                        s.format = f;
                    }
                }
                "save_size" => {
                    if let Ok(n) = v.trim().parse::<usize>() {
                        s.size = n.clamp(crate::export::MIN_SIZE, crate::export::MAX_SIZE);
                    }
                }
                _ => {}
            }
        }
        s
    }

    pub fn export_options(&self) -> ExportOptions {
        ExportOptions { format: self.format, size: self.size, label: self.label, background: self.backdrop, tone: self.tone, style: self.style, compact: self.compact }
    }

    /// Where the settings live on this computer.
    pub fn location() -> Option<PathBuf> {
        path()
    }

    pub fn save(&self) {
        let Some(p) = path() else { return };
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let text = format!(
            "default_hash={}\nlabel_name={}\nlabel_hash={}\nlabel_time={}\nlabel_app={}\nsave_format={}\nsave_size={}\ntheme={}\nbackground={}\ntone={}\ndataprint={}\ndataprint_scale={}\ndataprint_packing={}\ndataprint_format={}\ndataprint_big={}\ndataprint_deep={}\nstyle={}\nsave_compact={}\nupdate_check={}\nupdate_last={}\nencrypt={}\nencryption_cipher={}\nencryption_keys={}\n",
            self.default_algo.label(),
            self.label.name,
            self.label.hash,
            self.label.time,
            self.label.credit,
            self.format.ext(),
            self.size,
            if self.light { "light" } else { "dark" },
            self.backdrop.id(),
            self.tone.id(),
            self.file_mode.id(),
            self.file_scale,
            self.file_pack.id(),
            if self.file_svg { "svg" } else { "png" },
            if self.big_split { "split" } else { "one" },
            self.deep_look.id(),
            self.style.id(),
            self.compact,
            self.update_check,
            self.update_last,
            self.seal_on,
            self.seal_cipher.id(),
            self.seal_keys.join(",")
        );
        let _ = std::fs::write(p, text);
    }
}
