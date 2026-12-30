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

//! Recently opened files, folders and apps, shown on the welcome screen.
//! Stored next to the settings, with a small thumbnail of each Digitalprint.

use crate::dna::Analysis;
use crate::render::Art;
use crate::settings::Settings;
use std::path::PathBuf;

pub const MAX: usize = 12;

#[derive(Clone, Debug)]
pub struct Recent {
    pub path: PathBuf,
    pub name: String,
    pub kind: String,
    pub algo: String,
    pub hash: String,
    /// When it was last opened (seconds since 1970).
    pub when: i64,
}

impl Recent {
    pub fn exists(&self) -> bool {
        self.path.exists()
    }

    /// Where its thumbnail picture is kept.
    pub fn thumb_path(&self) -> Option<PathBuf> {
        let key: String = self.hash.chars().take(24).collect();
        Some(dir()?.join("thumbs").join(format!("{}-{key}.png", self.algo.replace('/', "_"))))
    }
}

fn dir() -> Option<PathBuf> {
    Settings::location()?.parent().map(|p| p.to_path_buf())
}

fn file() -> Option<PathBuf> {
    Some(dir()?.join("recent.txt"))
}

fn clean(s: &str) -> String {
    s.replace(['\t', '\n', '\r'], " ")
}

pub fn load() -> Vec<Recent> {
    let Some(text) = file().and_then(|f| std::fs::read_to_string(f).ok()) else { return Vec::new() };
    text.lines()
        .filter_map(|l| {
            let mut p = l.splitn(6, '\t');
            let when = p.next()?.parse().ok()?;
            let kind = p.next()?.to_string();
            let algo = p.next()?.to_string();
            let hash = p.next()?.to_string();
            let name = p.next()?.to_string();
            let path = PathBuf::from(p.next()?);
            Some(Recent { path, name, kind, algo, hash, when })
        })
        .take(MAX)
        .collect()
}

pub fn save(list: &[Recent]) {
    let Some(f) = file() else { return };
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let text: String = list
        .iter()
        .take(MAX)
        .map(|r| {
            format!(
                "{}\t{}\t{}\t{}\t{}\t{}\n",
                r.when,
                clean(&r.kind),
                clean(&r.algo),
                clean(&r.hash),
                clean(&r.name),
                clean(&r.path.to_string_lossy())
            )
        })
        .collect();
    let _ = std::fs::write(f, text);
    // Thumbnails of items that fell off the list aren't needed any more.
    let keep: Vec<PathBuf> = list.iter().take(MAX).filter_map(|r| r.thumb_path()).collect();
    if let Some(thumbs) = dir().map(|d| d.join("thumbs")) {
        if let Ok(rd) = std::fs::read_dir(&thumbs) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) == Some("png") && !keep.contains(&p) {
                    let _ = std::fs::remove_file(p);
                }
            }
        }
    }
}

/// Put an item at the top of the list (keeping its thumbnail) and save.
pub fn add(list: &mut Vec<Recent>, a: &Analysis, thumb: &Art) {
    let path = std::fs::canonicalize(&a.path).unwrap_or_else(|_| a.path.clone());
    list.retain(|r| r.path != path);
    let r = Recent {
        path,
        name: a.name.clone(),
        kind: a.kind.label().to_string(),
        algo: a.algo.label().to_string(),
        hash: a.hex(),
        when: chrono::Local::now().timestamp(),
    };
    if let Some(tp) = r.thumb_path() {
        if !tp.exists() {
            if let Some(d) = tp.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let _ = crate::export::write_png(&tp, [thumb.size, thumb.size], &thumb.rgba, &[], &[]);
        }
    }
    list.insert(0, r);
    list.truncate(MAX);
    save(list);
}

/// Read a thumbnail back as RGBA pixels.
pub fn load_thumb(r: &Recent) -> Option<(usize, Vec<u8>)> {
    let l = crate::export::load_digitalprint(&r.thumb_path()?).ok()?;
    (l.width == l.height).then_some((l.width, l.rgba))
}

/// "just now", "5 min ago", "yesterday"...
pub fn ago(when: i64) -> String {
    let now = chrono::Local::now().timestamp();
    let s = (now - when).max(0);
    match s {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", s / 60),
        3600..=86_399 => format!("{} h ago", s / 3600),
        86_400..=172_799 => "yesterday".into(),
        172_800..=604_799 => format!("{} days ago", s / 86_400),
        _ => chrono::DateTime::from_timestamp(when, 0)
            .map(|t| t.with_timezone(&chrono::Local).format("%-d %b %Y").to_string())
            .unwrap_or_default(),
    }
}
