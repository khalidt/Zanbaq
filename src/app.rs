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

//! The Zanbaq window: state, background work and the main view.

mod dialogs;
mod panels;
mod secure;
mod tabs;
mod updates;
mod welcome;

use tabs::{Tab, Target};

use crate::dna::{self, Algo, Analysis, Progress};
use crate::export;
use crate::render::{self, Art};
use crate::dataprint;
use crate::looks::{self, Backdrop, Tone};
use crate::settings::Settings;
use crate::styles::Style;
use crate::widgets::*;
use eframe::egui::{
    self, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Stroke, StrokeKind, TextureHandle, TextureOptions, Vec2,
};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

struct Entry {
    analysis: Analysis,
    art: Arc<Art>,
    tex: TextureHandle,
    thumb: TextureHandle,
    /// The visual style its picture is drawn in.
    style: Style,
    /// Small previews of this item in every style (made when first needed).
    style_thumbs: Option<Vec<TextureHandle>>,
    /// The background `art` was drawn on.
    backdrop: Backdrop,
    /// When set, the item is shown as Dataprint (the whole file as a picture).
    dataprint: Option<FileView>,
    /// Small previews of the four Dataprint looks.
    file_thumbs: Option<Vec<TextureHandle>>,
    /// The picture holds the whole file (Dataprint / Deep Dataprint), not just the
    /// Digitalprint. With a Digitalprint style chosen it is a Deep Dataprint picture.
    holds_file: bool,
    /// Which style group was last opened for the current choice.
    open_group: usize,
}

/// A file packed into a picture, ready to show and save.
struct FileView {
    mode: dataprint::Mode,
    enc: Arc<dataprint::Encoded>,
    tex: TextureHandle,
}

/// What a Deep Dataprint picture shows.
enum DeepVisual {
    /// The item's Digitalprint in a visual style.
    Digitalprint(Analysis, Style, crate::dataprint_deep::DeepLook),
    /// A ready picture (a Dataprint look).
    Image(crate::render::Art, crate::dataprint_deep::DeepLook),
}

/// Work waiting to be done in the background.
enum Task {
    /// Read an item and draw its Digitalprint with this algorithm.
    Open { path: PathBuf, algo: Algo, target: Target, style: Style },
    /// Draw an item's picture again in another visual style (no re-reading).
    Restyle { idx: usize, style: Style },
    /// Pack an item's whole file into a Dataprint picture.
    Dataprint { idx: usize, mode: dataprint::Mode },
    /// Work out more hashes for an item already in the collection.
    Hashes { idx: usize, algos: Vec<Algo> },
    /// Save an item's Digitalprint picture.
    Export { idx: usize, path: PathBuf, opts: export::ExportOptions },
    /// Save every picture of a Dataprint set.
    SaveSet { idx: usize, out: crate::dataparts::PartOut, scale: usize },
    /// Pack a big file in full, as one Deep Dataprint picture or a set of pictures.
    SaveBig {
        src: PathBuf,
        mode: dataprint::Mode,
        effort: dataprint::Effort,
        deep: Option<PathBuf>,
        set: Option<crate::dataparts::PartOut>,
        /// For Deep Dataprint: the Digitalprint to show, its style, and how it looks.
        visual: Option<DeepVisual>,
        /// Encrypt the Deep Dataprint.
        seal: Option<crate::seal::Spec>,
    },
    /// Rebuild a file or folder from a set of Dataprint pictures.
    Restore { set: Arc<dataprint::Streamed>, dest: PathBuf, replace: bool },
}

enum JobOut {
    Entry(Analysis, Art, Art, Style, Backdrop),
    Restyled(Style, Art, Art, Backdrop),
    Dataprint(dataprint::Mode, Arc<dataprint::Encoded>, (usize, usize, Vec<u8>)),
    Hashes(Vec<(Algo, Vec<u8>)>),
    Saved(PathBuf, usize, usize),
    /// Done; tell the person this.
    Message(String),
}

struct Job {
    title: String,
    progress: Arc<Progress>,
    rx: Receiver<Result<JobOut, String>>,
    started: Instant,
    /// For `Task::Hashes`: which entry gets the result.
    idx: Option<usize>,
    target: Target,
}

struct CheckState {
    file_name: String,
    saved_name: Option<String>,
    saved_version: Option<String>,
    created: Option<String>,
    /// The algorithm named inside the picture.
    named_algo: Option<Algo>,
    /// Algorithms that could have made the stored hash.
    candidates: Vec<Algo>,
    hash: Option<Vec<u8>>,
    tex: TextureHandle,
    aspect: f32,
    /// Index of the entry it is compared with.
    against: Option<usize>,
    /// Entries we've already started extra hashing for.
    tried: Vec<usize>,
    /// The visual style the saved picture was drawn in.
    style: Style,
}

enum CheckStatus {
    NoDna,
    NeedFile,
    Working,
    Match(Algo),
    NoMatch,
}

enum View {
    Single,
    Compare(usize),
    Check(CheckState),
}

struct Shot {
    path: PathBuf,
    frames: u32,
    requested: bool,
    done: Arc<AtomicBool>,
}

/// A size being worked out in the background (None while running).
type ProbeSlot = Arc<std::sync::Mutex<Option<Result<u64, String>>>>;

pub struct DnaApp {
    /// Picture sizes for save options, worked out in the background.
    probes: std::collections::HashMap<String, ProbeSlot>,
    /// Digitalprint save options last seen, and since when (sizes are only
    /// worked out once they stop changing, e.g. while dragging a custom size).
    fp_seen: Option<(String, Instant)>,
    /// The app's icon, for drawing the logo inside the window.
    icon_tex: Option<TextureHandle>,
    /// When the save window opened (screenshots wait for its fade-in).
    save_opened: Option<Instant>,
    entries: Vec<Entry>,
    current: Option<usize>,
    view: View,
    job: Option<Job>,
    queue: VecDeque<Task>,
    status: Option<(String, Color32, Instant)>,
    show_about: bool,
    /// Update check and install state (shared with background work).
    upd: Arc<std::sync::Mutex<updates::UpdState>>,
    show_update: bool,
    show_save: bool,
    settings: Settings,
    shot: Option<Shot>,
    start: Instant,
    /// A saved Digitalprint to open in the check view on start.
    pending_check: Option<PathBuf>,
    show_save_on_start: bool,
    show_dataprint_on_start: Option<dataprint::Mode>,
    tabs: Vec<Tab>,
    active: usize,
    next_tab_id: u64,
    last_title: String,
    recent: Vec<crate::recent::Recent>,
    recent_tex: HashMap<String, Option<TextureHandle>>,
    backdrop: Option<TextureHandle>,
    /// Your keys and contacts, for encrypted Dataprints.
    keyring: crate::keys::Keyring,
    show_keys: bool,
    keys_ui: secure::KeysUi,
    seal_ui: secure::SealUi,
    /// An encrypted Dataprint waiting for its password.
    unlock: Option<secure::UnlockUi>,
    /// An open or save window being shown (it doesn't block the app).
    dialog: Option<dialogs::Pending>,
}

/// Upload a Digitalprint and its thumbnail to the screen.
fn textures(ctx: &egui::Context, a: &Analysis, art: &Art, thumb: &Art, style: Style) -> (TextureHandle, TextureHandle) {
    let opts = TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR };
    let key = format!("{}-{}-{}", a.algo.label(), a.hex(), style.id());
    let img = egui::ColorImage::from_rgba_unmultiplied([art.size, art.size], &art.rgba);
    let tex = ctx.load_texture(format!("dna-{key}"), img, opts);
    let timg = egui::ColorImage::from_rgba_unmultiplied([thumb.size, thumb.size], &thumb.rgba);
    let thumb_tex = ctx.load_texture(format!("thumb-{key}"), timg, TextureOptions::LINEAR);
    (tex, thumb_tex)
}

fn file_name(p: &std::path::Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string())
}

fn entry_shown(e: &Entry, algo: Option<Algo>) -> Shown<'_> {
    let a = &e.analysis;
    if let Some(f) = &e.dataprint {
        let enc = &f.enc;
        let pct = enc.picture_bytes as f64 / enc.original.max(1) as f64 * 100.0;
        let what = if enc.folder.is_some() { "folder" } else { "file" };
        if let Some(big) = &enc.preview_of {
            let lines = vec![
                (format!("Dataprint · {} · preview of the first {}", f.mode.label(), dna::human_size(dataprint::PREVIEW_BYTES as u64)), pal().accent_2, false, 12.5),
                (
                    format!("{what} {} · packed it comes to about {}", dna::human_size(big.total), dna::human_size(big.estimate)),
                    pal().muted,
                    false,
                    12.0,
                ),
                (
                    format!("Big {what}: the whole {what} is packed when you save, as one Deep Dataprint picture or a set of pictures in this look"),
                    pal().muted,
                    false,
                    11.5,
                ),
            ];
            return Shown { tex: &f.tex, aspect: enc.height as f32 / enc.width as f32, title: a.name.clone(), lines };
        }
        let n = enc.parts.as_ref().map(|p| p.count()).unwrap_or(1);
        let lines = vec![
            (
                if n > 1 {
                    format!("Dataprint · {} · {n} pictures hold the whole {what}", f.mode.label())
                } else {
                    format!("Dataprint · {} · holds the whole {what}", f.mode.label())
                },
                pal().accent_2,
                false,
                12.5,
            ),
            (
                format!(
                    "{what} {} → {} {} ({pct:.0}%) · {}",
                    dna::human_size(enc.original),
                    if n > 1 { format!("{n} pictures") } else { "picture".to_string() },
                    dna::human_size(enc.picture_bytes),
                    enc.method.label()
                ),
                pal().muted,
                false,
                12.0,
            ),
            (
                if n > 1 {
                    format!("Showing picture 1 of {n} ({} × {} pixels) · keep all {n} together to recover it", enc.width, enc.height)
                } else {
                    format!("{} × {} pixels · square, in 64-pixel steps · keep it as PNG to recover the {what}", enc.width, enc.height)
                },
                pal().muted,
                false,
                11.5,
            ),
        ];
        return Shown { tex: &f.tex, aspect: enc.height as f32 / enc.width as f32, title: a.name.clone(), lines };
    }
    if e.holds_file {
        // A Digitalprint style holding the whole item: a Deep Dataprint picture.
        let what = match a.kind {
            dna::Kind::File => "file",
            dna::Kind::App => "app",
            _ => "folder",
        };
        let lines = vec![
            (format!("Deep Dataprint · {} style · holds the whole {what}", e.style.label()), pal().accent_2, false, 12.5),
            (
                format!("{what} {} · packed into this picture's colour channels when you save", dna::human_size(a.size)),
                pal().muted,
                false,
                12.0,
            ),
            ("The picture shows this Digitalprint; Recover gives back the exact item".to_string(), pal().muted, false, 11.5),
        ];
        return Shown { tex: &e.tex, aspect: 1.0, title: a.name.clone(), lines };
    }
    digitalprint_shown(e, algo)
}

/// An item as its Digitalprint, even when it is showing a Dataprint picture
/// (comparisons and checks are about Digitalprints).
fn digitalprint_shown(e: &Entry, algo: Option<Algo>) -> Shown<'_> {
    let a = &e.analysis;
    let algo = algo.filter(|x| a.hash_of(*x).is_some()).unwrap_or(a.algo);
    let hash = a.hash_of(algo).map(dna::to_hex).unwrap_or_else(|| a.hex());
    let mut lines = vec![(algo.label().to_string(), pal().accent_2, false, 12.5), (hash, pal().muted, true, 12.0)];
    if algo != a.algo {
        lines.push((format!("Picture drawn with {}", a.algo.label()), pal().muted, false, 11.5));
    }
    Shown { tex: &e.tex, aspect: 1.0, title: a.name.clone(), lines }
}

/// `parent/name`, or `name (recovered)`, `name (recovered 2)`… if taken.
fn unique_path(parent: &std::path::Path, name: &str) -> PathBuf {
    let mut out = parent.join(name);
    let mut n = 1;
    while out.exists() {
        let p = std::path::Path::new(name);
        let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        let tag = if n == 1 { " (recovered)".to_string() } else { format!(" (recovered {n})") };
        out = parent.join(format!("{stem}{tag}{ext}"));
        n += 1;
    }
    out
}

impl DnaApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        paths: Vec<PathBuf>,
        screenshot: Option<PathBuf>,
        check: Option<PathBuf>,
    ) -> Self {
        let for_check = check.is_some();
        let settings = Settings::load();
        set_light(&cc.egui_ctx, settings.light);
        let algo = settings.default_algo;
        let mut app = Self {
            entries: Vec::new(),
            current: None,
            view: View::Single,
            job: None,
            queue: paths
                .into_iter()
                .map(|path| Task::Open {
                    path,
                    algo,
                    target: if for_check { Target::Check(0) } else { Target::NewTab },
                    style: settings.style,
                })
                .collect(),
            status: None,
            // Test hook: open the About window straight away (used to picture it).
            show_about: std::env::var_os("ZANBAQ_SHOW_ABOUT").is_some(),
            upd: Arc::new(std::sync::Mutex::new(updates::UpdState::Idle)),
            show_update: false,
            probes: std::collections::HashMap::new(),
            fp_seen: None,
            save_opened: None,
            icon_tex: None,
            show_save: false,
            settings,
            shot: screenshot.map(|path| Shot { path, frames: 0, requested: false, done: Arc::new(AtomicBool::new(false)) }),
            start: Instant::now(),
            pending_check: check,
            // Test hook: open the save dialog straight away (used to picture it).
            show_save_on_start: std::env::var_os("ZANBAQ_SHOW_SAVE").is_some(),
            show_dataprint_on_start: std::env::var("ZANBAQ_DATAPRINT").ok().and_then(|m| dataprint::Mode::from_name(&m)),
            tabs: vec![Tab { id: 0, view: View::Single, current: None }],
            active: 0,
            next_tab_id: 1,
            last_title: String::new(),
            recent: crate::recent::load(),
            recent_tex: HashMap::new(),
            backdrop: None,
            keyring: crate::keys::Keyring::load(),
            show_keys: std::env::var_os("ZANBAQ_SHOW_KEYS").is_some(),
            keys_ui: secure::KeysUi::default(),
            seal_ui: secure::SealUi::default(),
            unlock: None,
            dialog: None,
        };
        app.startup_update(&cc.egui_ctx);
        app
    }

    /// The background pictures are drawn on in the window: the style's own in
    /// the dark theme, white in the light theme.
    fn screen_backdrop(&self) -> Backdrop {
        if is_light() {
            Backdrop::White
        } else {
            Backdrop::Original
        }
    }

    /// Redraw every picture for the current theme.
    fn refresh_pictures(&mut self) {
        // The welcome backdrop is drawn for the theme too.
        self.backdrop = None;
        for i in 0..self.entries.len() {
            self.entries[i].style_thumbs = None;
            let style = self.entries[i].style;
            self.queue.push_back(Task::Restyle { idx: i, style });
        }
    }

    /// Get a file back from a Dataprint picture and save it.
    /// Open a saved Zanbaq image: a Dataprint image gives back the original
    /// file, folder or app; a Digitalprint is checked against a file by its hash.
    fn recover_any(&mut self, _ctx: &egui::Context) {
        let d = rfd::AsyncFileDialog::new().set_title("Choose a Zanbaq image to recover from").add_filter("Zanbaq image (PNG or SVG)", &["png", "svg"]);
        self.ask_one(dialogs::Ask::File, d, |app, ctx, pic| app.recover_picked(ctx, pic));
    }

    /// A picture was chosen to recover from.
    fn recover_picked(&mut self, ctx: &egui::Context, pic: PathBuf) {
        let unlock = crate::seal::Unlock { password: None, keys: &self.keyring.mine };
        match dataprint::open_with(&pic, &unlock) {
            Ok(opened) => self.recover_opened(opened),
            // Encrypted: ask for the password (a key here would have opened it).
            Err(e) if e == crate::seal::NEEDS_PASSWORD => {
                self.unlock = Some(secure::UnlockUi { path: pic, password: Default::default(), error: None });
            }
            Err(e) if e == crate::seal::NEEDS_KEY => self.say(e, pal().bad),
            Err(e) => match export::load_digitalprint(&pic) {
                // Not a Dataprint image: a Digitalprint, checked by its hash.
                Ok(l) if l.hash.is_some() => self.load_check(ctx, pic),
                _ => self.say(format!("{e} It isn't a Zanbaq Digitalprint either, so there is nothing to recover or check."), pal().bad),
            },
        }
    }

    pub(super) fn recover_opened(&mut self, opened: dataprint::Opened) {
        let rec = match opened.streamed() {
            Err(rec) => rec,
            Ok(set) => {
                // A set of pictures: pick where it goes, then rebuild it in the background.
                if set.folder() {
                    let d = rfd::AsyncFileDialog::new().set_title(format!("Choose where to put {}", set.name()));
                    self.ask_one(dialogs::Ask::Folder, d, move |app, _, parent| {
                        let dest = unique_path(&parent, set.name());
                        app.queue.push_back(Task::Restore { set: Arc::new(set), dest, replace: false });
                    });
                } else {
                    let d = rfd::AsyncFileDialog::new().set_title("Save the recovered file").set_file_name(set.name());
                    self.ask_one(dialogs::Ask::Save, d, move |app, _, out| {
                        // The save window already asked before replacing a file.
                        let replace = out.exists();
                        app.queue.push_back(Task::Restore { set: Arc::new(set), dest: out, replace });
                    });
                }
                return;
            }
        };
        let from = if rec.scale > 1 { format!(", from a {}× picture", rec.scale) } else { String::new() };
        if rec.folder {
            // A folder or app: rebuild it, with everything inside, in a chosen place.
            let d = rfd::AsyncFileDialog::new().set_title(format!("Choose where to put {}", rec.name));
            self.ask_one(dialogs::Ask::Folder, d, move |app, _, parent| {
                let out = unique_path(&parent, &rec.name);
                match crate::folderpack::restore(&rec.data, &out, false) {
                    Ok(sum) => app.say(
                        format!("Recovered {} ({}{from}): SHA-256 verified. Rebuilt at {}.", rec.name, sum.describe(), out.display()),
                        pal().good,
                    ),
                    Err(e) => app.say(format!("Couldn't rebuild the folder: {e}"), pal().bad),
                }
            });
            return;
        }
        let d = rfd::AsyncFileDialog::new().set_title("Save the recovered file").set_file_name(&rec.name);
        self.ask_one(dialogs::Ask::Save, d, move |app, _, out| match std::fs::write(&out, &rec.data) {
            Ok(()) => app.say(
                format!(
                    "Recovered {} ({}{from}): size and SHA-256 verified. Saved to {}.",
                    rec.name,
                    dna::human_size(rec.data.len() as u64),
                    out.display()
                ),
                pal().good,
            ),
            Err(e) => app.say(format!("Couldn't save the recovered file: {e}"), pal().bad),
        });
    }

    fn say(&mut self, text: impl Into<String>, color: Color32) {
        self.status = Some((text.into(), color, Instant::now()));
    }

    fn save_settings(&self) {
        if self.shot.is_none() {
            self.settings.save();
        }
    }

    fn open_paths(&mut self, paths: Vec<PathBuf>, for_check: bool) {
        let algo = self.settings.default_algo;
        let target = if for_check { Target::Check(self.active_id()) } else { Target::NewTab };
        for path in paths {
            self.queue.push_back(Task::Open { path, algo, target, style: self.settings.style });
        }
    }

    fn start_next(&mut self, ctx: &egui::Context) {
        if self.job.is_some() {
            return;
        }
        let Some(task) = self.queue.pop_front() else { return };
        let progress = Arc::new(Progress::default());
        let (tx, rx) = channel();
        let p = progress.clone();
        let ctx2 = ctx.clone();
        let (title, idx, target) = match task {
            Task::Open { path, mut algo, target, mut style } => {
                // When checking, draw the file with the picture's own hash type and
                // style, so a match looks identical.
                if let Target::Check(id) = target {
                    if let Some((View::Check(c), _)) = self.tab_state_mut(id) {
                        if let [only] = c.candidates.as_slice() {
                            algo = *only;
                        }
                        style = c.style;
                    }
                }
                let name = file_name(&path);
                let bd = self.screen_backdrop();
                std::thread::spawn(move || {
                    let result = dna::analyze(&path, &[algo], &p).map(|a| {
                        let art = looks::draw(&a, render::ART_SIZE, style, bd, Tone::Color, None);
                        let thumb = render::downscale(&art, render::THUMB_SIZE);
                        JobOut::Entry(a, art, thumb, style, bd)
                    });
                    let _ = tx.send(result);
                    ctx2.request_repaint();
                });
                (format!("Reading the DNA of {name} ({})…", algo.label()), None, target)
            }
            Task::Hashes { idx, algos } => {
                let Some(e) = self.entries.get(idx) else { return };
                let path = e.analysis.path.clone();
                let title = if algos.len() > 2 {
                    format!("Working out every hash of {}…", e.analysis.name)
                } else {
                    format!(
                        "Working out the {} of {}…",
                        algos.iter().map(|a| a.label()).collect::<Vec<_>>().join(", "),
                        e.analysis.name
                    )
                };
                std::thread::spawn(move || {
                    let result = dna::analyze(&path, &algos, &p).map(|a| JobOut::Hashes(a.hashes));
                    let _ = tx.send(result);
                    ctx2.request_repaint();
                });
                (title, Some(idx), Target::NewTab)
            }
            Task::Restyle { idx, style } => {
                let Some(e) = self.entries.get(idx) else { return };
                let analysis = e.analysis.clone();
                let title = format!("Drawing {} in the {} style…", analysis.name, style.label());
                let bd = self.screen_backdrop();
                std::thread::spawn(move || {
                    let art = looks::draw(&analysis, render::ART_SIZE, style, bd, Tone::Color, Some(&p));
                    let thumb = render::downscale(&art, render::THUMB_SIZE);
                    let _ = tx.send(Ok(JobOut::Restyled(style, art, thumb, bd)));
                    ctx2.request_repaint();
                });
                (title, Some(idx), Target::NewTab)
            }
            Task::Dataprint { idx, mode } => {
                let Some(e) = self.entries.get(idx) else { return };
                let path = e.analysis.path.clone();
                let effort = self.settings.file_pack;
                // Another look of a file already packed the same way: just lay
                // the packed bytes out again, no compressing.
                let packed = e.dataprint.as_ref().filter(|f| f.enc.effort == effort && f.enc.parts.is_none()).map(|f| f.enc.clone());
                let title = format!("Packing {} into a {} picture…", e.analysis.name, mode.label());
                std::thread::spawn(move || {
                    let result = match packed {
                        Some(prev) => prev.relook(mode),
                        // Big inputs: a quick preview now, the whole when saving.
                        None if dataprint::input_size(&path).map(|n| n > dataprint::BIG).unwrap_or(false) => dataprint::preview_big(&path, mode, effort, Some(&p)),
                        None => dataprint::encode(&path, mode, effort, Some(&p)),
                    };
                    let result = result.map(|enc| {
                        let view = dataprint::preview(&enc, 1024);
                        JobOut::Dataprint(mode, Arc::new(enc), view)
                    });
                    let _ = tx.send(result);
                    ctx2.request_repaint();
                });
                (title, Some(idx), Target::NewTab)
            }
            Task::Export { idx, path, opts } => {
                let Some(e) = self.entries.get(idx) else { return };
                let analysis = e.analysis.clone();
                // Reuse the picture on screen only if it was drawn on the same background.
                let art = (e.backdrop == opts.background).then(|| e.art.clone());
                let title = match opts.format {
                    export::Format::Png => format!("Saving a {0}×{0} picture of {1}…", opts.size, analysis.name),
                    export::Format::Svg => format!("Saving the SVG picture of {}…", analysis.name),
                };
                std::thread::spawn(move || {
                    let result = export::export(&path, &analysis, art.as_deref(), &opts, Some(&p))
                        .map(|(w, h)| JobOut::Saved(path.clone(), w, h));
                    let _ = tx.send(result);
                    ctx2.request_repaint();
                });
                (title, Some(idx), Target::NewTab)
            }
            Task::SaveSet { idx, out, scale } => {
                let Some(enc) = self.entries.get(idx).and_then(|e| e.dataprint.as_ref()).map(|f| f.enc.clone()) else { return };
                let title = format!("Saving the {} pictures of {}…", enc.parts.as_ref().map(|p| p.count()).unwrap_or(1), enc.name);
                std::thread::spawn(move || {
                    let result = crate::dataparts::save_set(&enc, &out, scale, Some(&p)).map(|files| {
                        let folder = files.first().and_then(|f| f.parent()).map(|d| d.display().to_string()).unwrap_or_default();
                        JobOut::Message(format!("Saved {} pictures in {folder}. Together they hold the whole {}. Keep them in one folder.", files.len(), if enc.folder.is_some() { "folder" } else { "file" }))
                    });
                    let _ = tx.send(result);
                    ctx2.request_repaint();
                });
                (title, Some(idx), Target::NewTab)
            }
            Task::SaveBig { src, mode, effort, deep, set, visual, seal } => {
                let name = file_name(&src);
                let title = format!("Packing all of {name}…");
                std::thread::spawn(move || {
                    let result = if let Some(out) = deep {
                        let picture = visual.and_then(|v| match v {
                            DeepVisual::Digitalprint(a, style, look) => crate::dataprint_deep::digitalprint_visual(&a, style, look),
                            DeepVisual::Image(art, look) => crate::dataprint_deep::image_visual(art, look),
                        });
                        let lock = seal.as_ref().map(|s| format!(", encrypted with {}", s.cipher.label())).unwrap_or_default();
                        crate::dataprint_deep::encode(&src, effort, &out, Some(&p), picture.as_ref(), seal.as_ref()).map(|info| {
                            let pct = info.picture_bytes as f64 / info.original.max(1) as f64 * 100.0;
                            JobOut::Message(format!(
                                "Saved {}: one Deep Dataprint picture, {} × {} pixels, {} ({pct:.0}% of {}). It holds the whole {}{lock}.",
                                out.display(),
                                info.side,
                                info.side,
                                dna::human_size(info.picture_bytes),
                                dna::human_size(info.original),
                                if info.folder.is_some() { "folder" } else { "file" }
                            ))
                        })
                    } else if let Some(out) = set {
                        crate::dataparts::encode_stream(&src, mode, effort, Some(&p), Some(out)).map(|enc| {
                            let n = enc.parts.as_ref().map(|p| p.count()).unwrap_or(1);
                            let dir = enc.parts.as_ref().and_then(|p| p.files.first()).and_then(|f| f.parent()).map(|d| d.display().to_string()).unwrap_or_default();
                            JobOut::Message(format!(
                                "Saved {n} pictures in {dir} ({} in all). Together they hold the whole {}; keep them in one folder.",
                                dna::human_size(enc.picture_bytes),
                                if enc.folder.is_some() { "folder" } else { "file" }
                            ))
                        })
                    } else {
                        Err("Nothing to save.".to_string())
                    };
                    let _ = tx.send(result);
                    ctx2.request_repaint();
                });
                (title, None, Target::NewTab)
            }
            Task::Restore { set, dest, replace } => {
                let title = format!("Recovering {} from {}…", set.name(), set.describe());
                std::thread::spawn(move || {
                    let result = set.restore(&dest, replace, Some(&p)).map(|folder| {
                        JobOut::Message(match folder {
                            Some(sum) => format!("Recovered {} ({}) from {}: SHA-256 verified. Rebuilt at {}.", set.name(), sum.describe(), set.describe(), dest.display()),
                            None => format!("Recovered {} ({}) from {}: size and SHA-256 verified. Saved to {}.", set.name(), dna::human_size(set.original()), set.describe(), dest.display()),
                        })
                    });
                    let _ = tx.send(result);
                    ctx2.request_repaint();
                });
                (title, None, Target::NewTab)
            }
        };
        self.job = Some(Job { title, progress, rx, started: Instant::now(), idx, target });
    }

    fn poll_job(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.job else { return };
        match job.rx.try_recv() {
            Ok(Ok(JobOut::Entry(analysis, art, thumb, style, bd))) => {
                if self.shot.is_none() {
                    crate::recent::add(&mut self.recent, &analysis, &thumb);
                }
                let target = job.target;
                self.job = None;
                let idx = self.add_entry(ctx, analysis, art, thumb, style, bd, matches!(target, Target::Check(_)));
                self.place(idx, target);
            }
            Ok(Ok(JobOut::Restyled(style, art, thumb, bd))) => {
                let idx = job.idx;
                self.job = None;
                if let Some(e) = idx.and_then(|i| self.entries.get_mut(i)) {
                    let (tex, thumb_tex) = textures(ctx, &e.analysis, &art, &thumb, style);
                    let changed = e.style != style;
                    e.art = Arc::new(art);
                    e.tex = tex;
                    e.thumb = thumb_tex;
                    e.style = style;
                    e.backdrop = bd;
                    if changed {
                        let msg = format!("{} is now drawn in the {} style.", e.analysis.name, style.label());
                        self.say(msg, pal().good);
                    }
                }
            }
            Ok(Ok(JobOut::Dataprint(mode, enc, (w, h, rgba)))) => {
                let idx = job.idx;
                self.job = None;
                if let Some(e) = idx.and_then(|i| self.entries.get_mut(i)) {
                    // Pixel looks show their pixels as crisp blocks; shapes are
                    // drawn smoothly, like a Digitalprint.
                    let opts = if mode.is_art() {
                        TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR }
                    } else {
                        TextureOptions::NEAREST
                    };
                    let tex = ctx.load_texture(
                        format!("dataprint-{}-{}", mode.id(), e.analysis.hex()),
                        egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba),
                        opts,
                    );
                    let msg = match &enc.preview_of {
                        Some(big) => format!(
                            "Preview ready: the first {} of {} ({}). The whole of it is packed when you save.",
                            dna::human_size(dataprint::PREVIEW_BYTES as u64),
                            e.analysis.name,
                            dna::human_size(big.total)
                        ),
                        None => format!(
                            "{} packed into a {}×{} picture: {} → {}.",
                            e.analysis.name,
                            enc.width,
                            enc.height,
                            dna::human_size(enc.original),
                            dna::human_size(enc.picture_bytes)
                        ),
                    };
                    e.dataprint = Some(FileView { mode, enc, tex });
                    self.say(msg, pal().good);
                }
            }
            Ok(Ok(JobOut::Message(msg))) => {
                self.job = None;
                self.say(msg, pal().good);
            }
            Ok(Ok(JobOut::Saved(path, w, h))) => {
                self.job = None;
                self.say(format!("Saved {} ({w}×{h}).", path.display()), pal().good);
            }
            Ok(Ok(JobOut::Hashes(hashes))) => {
                let idx = job.idx;
                self.job = None;
                if let Some(e) = idx.and_then(|i| self.entries.get_mut(i)) {
                    e.analysis.merge_hashes(hashes);
                }
            }
            Ok(Err(e)) => {
                let title = job.title.clone();
                self.job = None;
                if e == "cancelled" {
                    self.say("Stopped.", pal().muted);
                } else {
                    self.say(format!("{} {e}", title.trim_end_matches('…')), pal().bad);
                }
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(60));
            }
            Err(_) => {
                self.job = None;
                self.say("Something went wrong while reading.", pal().bad);
            }
        }
    }

    /// Add a finished Digitalprint to the collection and return its index.
    /// Where it is shown is decided by [`Self::place`]. `quiet` skips the status message.
    #[allow(clippy::too_many_arguments)]
    fn add_entry(
        &mut self,
        ctx: &egui::Context,
        analysis: Analysis,
        art: Art,
        thumb: Art,
        style: Style,
        backdrop: Backdrop,
        quiet: bool,
    ) -> usize {
        // Same item, same hash type, read again: just show it.
        if let Some(i) = self.entries.iter().position(|e| {
            e.analysis.path == analysis.path && e.analysis.algo == analysis.algo && e.analysis.digest == analysis.digest
        }) {
            if !quiet {
                self.say(format!("{} hasn't changed: same DNA as before.", analysis.name), pal().good);
            }
            return i;
        }
        let twin = self
            .entries
            .iter()
            .find(|e| e.analysis.algo == analysis.algo && e.analysis.digest == analysis.digest)
            .map(|e| e.analysis.name.clone());
        let changed = self.entries.iter().any(|e| {
            e.analysis.path == analysis.path && e.analysis.algo == analysis.algo && e.analysis.digest != analysis.digest
        });

        let (tex, thumb_tex) = textures(ctx, &analysis, &art, &thumb, style);

        let name = analysis.name.clone();
        let algo = analysis.algo;
        self.entries.push(Entry {
            analysis,
            art: Arc::new(art),
            tex,
            thumb: thumb_tex,
            style,
            style_thumbs: None,
            backdrop,
            dataprint: None,
            file_thumbs: None,
            holds_file: false,
            open_group: usize::MAX,
        });
        let idx = self.entries.len() - 1;
        if quiet {
            return idx;
        }
        if let Some(t) = twin {
            self.say(format!("{name} has exactly the same content as {t}: identical DNA."), pal().accent_ink);
        } else if changed {
            self.say(format!("{name} has changed since it was last read: new DNA."), pal().accent_2);
        } else {
            self.say(format!("Digitalprint ready for {name} ({}).", algo.label()), pal().good);
        }
        idx
    }

    fn open_file(&mut self, for_check: bool) {
        let d = rfd::AsyncFileDialog::new().set_title("Choose files to Digitalprint");
        self.ask(dialogs::Ask::Files, d, move |app, _, paths| app.open_paths(paths, for_check));
    }

    fn open_folder(&mut self, for_check: bool) {
        let d = rfd::AsyncFileDialog::new().set_title("Choose a folder or app to Digitalprint");
        self.ask(dialogs::Ask::Folders, d, move |app, _, paths| app.open_paths(paths, for_check));
    }

    /// The size for `key`, working it out in the background the first time
    /// it is asked for (`job` is only called then). None while running.
    fn probe(&mut self, ctx: &egui::Context, key: String, job: impl FnOnce() -> Box<dyn FnOnce() -> Result<u64, String> + Send>) -> Option<Result<u64, String>> {
        if let Some(slot) = self.probes.get(&key) {
            return slot.lock().ok().and_then(|g| g.clone());
        }
        let slot: ProbeSlot = Arc::new(std::sync::Mutex::new(None));
        self.probes.insert(key, slot.clone());
        let work = job();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = work();
            if let Ok(mut g) = slot.lock() {
                *g = Some(r);
            }
            ctx.request_repaint();
        });
        None
    }

    /// The app's icon as a texture (made the first time it is needed).
    fn app_icon(&mut self, ctx: &egui::Context) -> Option<egui::TextureId> {
        if self.icon_tex.is_none() {
            self.icon_tex = crate::appicon::texture(ctx);
        }
        self.icon_tex.as_ref().map(|t| t.id())
    }

    fn save_current(&mut self) {
        let Some(i) = self.current else { return };
        let e = &self.entries[i];
        let mut opts = self.settings.export_options();
        opts.style = e.style;
        let ext = opts.format.ext();
        let default = format!("{}.dna.{ext}", e.analysis.name);
        let d = rfd::AsyncFileDialog::new().set_title("Save Digitalprint picture").set_file_name(&default).add_filter(opts.format.label(), &[ext]);
        self.ask_one(dialogs::Ask::Save, d, move |app, _, mut path| {
            if export::Format::from_path(&path) != Some(opts.format) {
                let mut name = path.file_name().map(|n| n.to_os_string()).unwrap_or_default();
                name.push(format!(".{ext}"));
                path.set_file_name(name);
            }
            // Drawing big pictures takes a while, so it happens in the background.
            app.queue.push_back(Task::Export { idx: i, path, opts });
        });
    }

    fn load_check(&mut self, ctx: &egui::Context, path: PathBuf) {
        match export::load_digitalprint(&path) {
            Ok(l) => {
                let img = egui::ColorImage::from_rgba_unmultiplied([l.width, l.height], &l.rgba);
                let tex = ctx.load_texture(
                    "check",
                    img,
                    TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR },
                );
                let candidates = l.candidates();
                // Prefer an entry whose DNA already matches; otherwise the one on screen.
                let against = l
                    .hash
                    .as_ref()
                    .and_then(|h| {
                        self.entries
                            .iter()
                            .position(|e| candidates.iter().any(|a| e.analysis.hash_of(*a) == Some(h.as_slice())))
                    })
                    .or(self.current);
                let state = View::Check(CheckState {
                    file_name: file_name(&path),
                    saved_name: l.name,
                    saved_version: l.version,
                    created: l.created,
                    named_algo: l.algo,
                    candidates,
                    hash: l.hash,
                    tex,
                    aspect: l.height as f32 / l.width.max(1) as f32,
                    style: l.style.unwrap_or_default(),
                    against,
                    tried: Vec::new(),
                });
                // Each check gets its own tab (or fills the empty one).
                self.show_in_tab(state, against);
            }
            Err(e) => self.say(format!("Couldn't open that picture: {e}"), pal().bad),
        }
    }

    fn check_status(&self, c: &CheckState) -> CheckStatus {
        let Some(hash) = &c.hash else { return CheckStatus::NoDna };
        let Some(e) = c.against.and_then(|i| self.entries.get(i)) else { return CheckStatus::NeedFile };
        for a in &c.candidates {
            if e.analysis.hash_of(*a) == Some(hash.as_slice()) {
                return CheckStatus::Match(*a);
            }
        }
        if c.candidates.iter().any(|a| e.analysis.hash_of(*a).is_none()) {
            CheckStatus::Working
        } else {
            CheckStatus::NoMatch
        }
    }

    /// Work out any hash a check still needs.
    fn drive_check(&mut self) {
        let View::Check(c) = &self.view else { return };
        let Some(idx) = c.against else { return };
        let Some(e) = self.entries.get(idx) else { return };
        if c.hash.is_none() || c.tried.contains(&idx) {
            return;
        }
        let missing: Vec<Algo> = c.candidates.iter().copied().filter(|a| e.analysis.hash_of(*a).is_none()).collect();
        if missing.is_empty() || matches!(self.check_status(c), CheckStatus::Match(_)) {
            return;
        }
        self.queue.push_back(Task::Hashes { idx, algos: missing });
        if let View::Check(c) = &mut self.view {
            c.tried.push(idx);
        }
    }

    fn central(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        let busy = self.job.is_some();
        let mut pressed: Option<u8> = None;

        match &self.view {
            View::Compare(j) if self.current.is_some() && *j < self.entries.len() => {
                let ea = &self.entries[self.current.unwrap()];
                let eb = &self.entries[*j];
                let (a, b) = (&ea.analysis, &eb.analysis);
                let (verdict, color) = if a.algo != b.algo {
                    match (a.hash_of(b.algo), b.hash_of(a.algo)) {
                        (Some(x), _) if x == b.digest.as_slice() => {
                            (format!("Identical content: both have the same {} hash.", b.algo.label()), pal().good)
                        }
                        (_, Some(x)) if x == a.digest.as_slice() => {
                            (format!("Identical content: both have the same {} hash.", a.algo.label()), pal().good)
                        }
                        _ => (
                            format!(
                                "These were made with different hash types ({} and {}), so the pictures always differ. \
                                 Redraw one with the other's hash type to compare the content.",
                                a.algo.label(),
                                b.algo.label()
                            ),
                            pal().warn,
                        ),
                    }
                } else {
                    let diff = dna::bases_of(&a.digest).iter().zip(dna::bases_of(&b.digest).iter()).filter(|(x, y)| x != y).count();
                    if diff == 0 {
                        ("Identical DNA: these have exactly the same content.".to_string(), pal().good)
                    } else {
                        (format!("Different DNA: {diff} of {} bases differ.", a.digest.len() * 4), pal().bad)
                    }
                };
                let items = [digitalprint_shown(ea, None), digitalprint_shown(eb, None)];
                pressed = show_items_with_buttons(ui, rect, Some((&verdict, color)), &[], &items);
            }
            View::Check(c) => {
                let status = self.check_status(c);
                let against = c.against.and_then(|i| self.entries.get(i));
                let saved_label = c.saved_name.clone().unwrap_or_else(|| c.file_name.clone());
                let (verdict, color) = match (&status, against) {
                    (CheckStatus::NoDna, _) => ("This picture has no Zanbaq data inside, so it can't be checked.".to_string(), pal().bad),
                    (CheckStatus::NeedFile, _) => (
                        format!("This is the saved Digitalprint of \"{saved_label}\". Choose the file to check it against."),
                        pal().accent_ink,
                    ),
                    (CheckStatus::Working, Some(e)) => (format!("Checking {}…", e.analysis.name), pal().accent_ink),
                    (CheckStatus::Match(a), Some(e)) => {
                        (format!("Match: this picture is the Digitalprint of {} ({}).", e.analysis.name, a.label()), pal().good)
                    }
                    (CheckStatus::NoMatch, Some(e)) => (
                        format!("No match: {} doesn't have the content this picture was made from.", e.analysis.name),
                        pal().bad,
                    ),
                    _ => (String::new(), pal().muted),
                };

                // What hash the picture uses, and how we know.
                let used = match (&status, c.named_algo) {
                    (_, Some(a)) => format!("Hash used: {} (stored in the picture)", a.label()),
                    (CheckStatus::Match(a), None) => format!("Hash used: {} (detected by checking)", a.label()),
                    _ if c.hash.is_none() => "Hash used: none found".to_string(),
                    _ => format!(
                        "Hash used: one of {} (found by checking a file)",
                        c.candidates.iter().map(|a| a.label()).collect::<Vec<_>>().join(", ")
                    ),
                };
                let mut lines = vec![(format!("Saved picture: {}", c.file_name), pal().muted, false, 12.5), (used, pal().accent_2, false, 12.5)];
                if let Some(h) = &c.hash {
                    lines.push((dna::to_hex(h), pal().muted, true, 12.0));
                }
                let mut when = Vec::new();
                if let Some(t) = &c.created {
                    when.push(format!("Saved {t}"));
                }
                if let Some(v) = &c.saved_version {
                    when.push(format!("made with Zanbaq v{v}"));
                }
                if !when.is_empty() {
                    lines.push((when.join(" · "), pal().muted, false, 12.0));
                }
                let mut items = vec![Shown { tex: &c.tex, aspect: c.aspect, title: saved_label, lines }];
                if let Some(e) = against {
                    let show_algo = match &status {
                        CheckStatus::Match(a) => Some(*a),
                        _ => c.candidates.iter().copied().find(|a| e.analysis.hash_of(*a).is_some()),
                    };
                    items.push(digitalprint_shown(e, show_algo));
                }
                let buttons = [("Check against a file…", 1u8), ("Check against a folder or app…", 2u8)];
                pressed = show_items_with_buttons(ui, rect, Some((&verdict, color)), &buttons, &items);
            }
            _ => {
                if let Some(i) = self.current {
                    layout_items(ui, rect, &[entry_shown(&self.entries[i], None)]);
                } else if !busy {
                    self.welcome_body(ui, rect.shrink(24.0), false);
                }
            }
        }
        match pressed {
            Some(0) => self.back_from_view(),
            Some(1) => self.open_file(true),
            Some(2) => self.open_folder(true),
            _ => {}
        }

        self.overlays(ui, rect);
    }

    /// Reading progress, and the hint shown while files are dragged over the window.
    fn overlays(&mut self, ui: &mut egui::Ui, rect: Rect) {
        // Reading progress.
        if let Some(job) = &self.job {
            let frac = job.progress.fraction();
            let w = 460.0f32.min(rect.width() - 40.0);
            let r = Rect::from_center_size(rect.center(), Vec2::new(w, 130.0));
            let painter = ui.painter();
            painter.rect_filled(rect, CornerRadius::ZERO, veil(170));
            painter.rect_filled(r, CornerRadius::same(14), pal().card);
            painter.rect_stroke(r, CornerRadius::same(14), Stroke::new(1.0, pal().border), StrokeKind::Inside);
            let t = job.started.elapsed().as_secs_f32();
            draw_helix(painter, Rect::from_min_size(r.min + Vec2::new(18.0, 22.0), Vec2::new(40.0, 40.0)), t * 3.0, 1.0);
            let galley = ui.ctx().fonts_mut(|f| f.layout(job.title.clone(), FontId::proportional(15.0), pal().text, w - 100.0));
            let title_h = galley.size().y;
            painter.galley(r.min + Vec2::new(72.0, 18.0), galley, pal().text);
            let done = job.progress.done.load(Ordering::Relaxed);
            let total = job.progress.total.load(Ordering::Relaxed);
            painter.text(
                r.min + Vec2::new(72.0, 24.0 + title_h),
                egui::Align2::LEFT_TOP,
                // Small totals count steps (Dataprint packing), big ones bytes read.
                if total <= 64 {
                    format!("Step {} of {} · {:.0}%", done.min(total), total, frac * 100.0)
                } else {
                    format!("{} of {} · {:.0}%", short_size(done), short_size(total), frac * 100.0)
                },
                FontId::proportional(12.0),
                pal().muted,
            );
            let bar = Rect::from_min_size(Pos2::new(r.min.x + 18.0, r.max.y - 30.0), Vec2::new(w - 120.0, 8.0));
            painter.rect_filled(bar, CornerRadius::same(4), pal().border);
            let mut fill = bar;
            fill.set_width(bar.width() * frac.max(0.02));
            painter.rect_filled(fill, CornerRadius::same(4), pal().accent);
            let cancel = Rect::from_min_size(Pos2::new(r.max.x - 90.0, r.max.y - 42.0), Vec2::new(72.0, 28.0));
            if ui.put(cancel, small_button("Cancel")).clicked() {
                job.progress.cancel.store(true, Ordering::Relaxed);
            }
            ui.ctx().request_repaint();
        }

        // Files being dragged over the window.
        if ui.ctx().input(|i| !i.raw.hovered_files.is_empty()) {
            let painter = ui.painter();
            painter.rect_filled(rect, CornerRadius::ZERO, veil(225));
            let a = pal().accent;
            painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(a.r(), a.g(), a.b(), 28));
            dashed_rect(painter, rect.shrink(24.0), Stroke::new(2.0, pal().accent));
            let text = if matches!(self.view, View::Check(_)) {
                "Drop to check it against the saved picture"
            } else {
                "Drop to read its DNA"
            };
            painter.text(rect.center(), egui::Align2::CENTER_CENTER, text, FontId::proportional(26.0), pal().text);
        }
    }

    fn screenshot_tick(&mut self, ctx: &egui::Context) {
        // Let a window that just opened finish fading in.
        if !self.show_save {
            self.save_opened = None;
        } else if self.save_opened.is_none() {
            self.save_opened = Some(Instant::now());
        }
        let ready = self.job.is_none()
            && self.queue.is_empty()
            && self.save_opened.map(|t| t.elapsed().as_secs_f32() > 0.6).unwrap_or(true)
            && self.show_dataprint_on_start.is_none()
            && !self.show_save_on_start
            && panels::menu_shot_settled()
            && self.probes.values().all(|p| p.lock().map(|g| g.is_some()).unwrap_or(true));
        let Some(shot) = &mut self.shot else { return };
        shot.frames += 1;
        ctx.request_repaint();
        ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
        if shot.done.load(Ordering::Relaxed) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if !shot.requested && ((shot.frames >= 120 && ready) || shot.frames > 3000) {
            shot.requested = true;
            let path = shot.path.clone();
            let done = shot.done.clone();
            let ctx2 = ctx.clone();
            ctx.request_screenshot(move |img| {
                let rgba: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
                if let Some(dir) = path.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                if let Err(e) = export::write_png(&path, img.resolution(), &rgba, &[], &[]) {
                    eprintln!("Couldn't save screenshot: {e}");
                }
                done.store(true, Ordering::Relaxed);
                ctx2.request_repaint();
            });
        }
    }
}

impl eframe::App for DnaApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // Dropped files and folders. A dropped .png while checking is a saved Digitalprint.
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect()
        });
        if !dropped.is_empty() {
            let for_check = matches!(self.view, View::Check(_));
            self.open_paths(dropped, for_check);
        }

        if let Some(p) = self.pending_check.take() {
            self.load_check(&ctx, p);
        }
        // Test hook: show the current item as Dataprint straight away (used to picture it).
        if let Some(m) = self.show_dataprint_on_start {
            if let Some(i) = self.current.filter(|_| self.job.is_none() && self.queue.is_empty()) {
                self.show_dataprint_on_start = None;
                self.entries[i].holds_file = true;
                self.queue.push_back(Task::Dataprint { idx: i, mode: m });
            }
        }
        if self.show_save_on_start && self.current.is_some() && self.job.is_none() && self.queue.is_empty() && self.show_dataprint_on_start.is_none() {
            self.show_save_on_start = false;
            if std::env::var_os("ZANBAQ_HOLDS").is_some() {
                // For screenshots: the item's Digitalprint as Deep Dataprint.
                if let Some(i) = self.current {
                    self.entries[i].holds_file = true;
                }
            }
            self.show_save = true;
        }
        self.tab_shortcuts(&ctx);
        self.poll_job(&ctx);
        self.poll_dialog(&ctx);
        self.drive_check();
        self.start_next(&ctx);

        if self.is_welcome() {
            // Nothing open: the welcome screen fills the window.
            egui::CentralPanel::default().frame(egui::Frame::new().fill(pal().bg)).show(ui, |ui| {
                let rect = ui.max_rect();
                self.welcome_screen(ui);
                self.overlays(ui, rect);
            });
        } else {
            self.main_interface(ui);
        }

        if self.show_save {
            self.save_window(&ctx);
        }
        if self.show_about {
            self.about(&ctx);
        }
        if self.show_keys {
            self.keys_window(&ctx);
        }
        if self.unlock.is_some() {
            self.unlock_window(&ctx);
        }
        if self.show_update {
            self.update_window(&ctx);
        }
        let title = self.window_title();
        if title != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
        self.screenshot_tick(&ctx);
        // A file window asked for, or work queued, during this frame starts
        // on the next one straight away, without waiting for another click
        // or mouse move.
        if self.dialog.is_some() || (self.job.is_none() && !self.queue.is_empty()) {
            ctx.request_repaint();
        }
    }
}

impl DnaApp {
    /// Top bar, tabs, details, collection and the main view.
    fn main_interface(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("top")
            .frame(egui::Frame::new().fill(pal().panel).inner_margin(Margin::symmetric(16, 10)).stroke(Stroke::new(1.0, pal().border)))
            .show(ui, |ui| self.top_bar(ui));

        egui::Panel::top("tabs")
            .frame(egui::Frame::new().fill(pal().panel).inner_margin(Margin { left: 12, right: 12, top: 6, bottom: 0 }))
            .show(ui, |ui| self.tab_bar(ui));

        egui::Panel::bottom("status")
            .frame(egui::Frame::new().fill(pal().panel).inner_margin(Margin::symmetric(16, 5)))
            .show(ui, |ui| self.status_bar(ui));

        egui::Panel::bottom("collection")
            .frame(egui::Frame::new().fill(pal().panel).inner_margin(Margin::symmetric(16, 10)).stroke(Stroke::new(1.0, pal().border)))
            .show(ui, |ui| self.collection(ui));

        egui::Panel::left("details")
            .resizable(true)
            .default_size(370.0)
            .size_range(300.0..=560.0)
            .frame(egui::Frame::new().fill(pal().panel).inner_margin(Margin::symmetric(14, 10)).stroke(Stroke::new(1.0, pal().border)))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.details(ui));
            });

        egui::CentralPanel::default().frame(egui::Frame::new().fill(pal().bg)).show(ui, |ui| self.central(ui));
    }
}
