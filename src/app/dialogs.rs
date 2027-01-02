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

//! Open and save windows that don't block the app.
//!
//! A blocking file window runs its own event loop inside the app's; on macOS
//! some events (like expanding the window) then reach the app at a moment it
//! can't take them, and it stops. So every open and save window is shown
//! without blocking (a sheet on macOS), checked once a frame, and what comes
//! next runs when the person has chosen.

use super::DnaApp;
use eframe::egui;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

/// Which kind of window to show.
#[derive(Clone, Copy)]
pub(super) enum Ask {
    File,
    Files,
    Folder,
    Folders,
    Save,
}

type Then = Box<dyn FnOnce(&mut DnaApp, &egui::Context, Vec<PathBuf>)>;

pub(super) struct Pending {
    fut: Pin<Box<dyn Future<Output = Vec<PathBuf>>>>,
    then: Then,
}

impl DnaApp {
    /// Show a file window; `then` gets the chosen paths (none if cancelled).
    pub(super) fn ask(&mut self, kind: Ask, d: rfd::AsyncFileDialog, then: impl FnOnce(&mut DnaApp, &egui::Context, Vec<PathBuf>) + 'static) {
        if self.dialog.is_some() || self.shot.is_some() {
            return;
        }
        let one = |h: Option<rfd::FileHandle>| h.map(|h| vec![h.path().to_path_buf()]).unwrap_or_default();
        let many = |h: Option<Vec<rfd::FileHandle>>| h.map(|v| v.into_iter().map(|h| h.path().to_path_buf()).collect()).unwrap_or_default();
        let fut: Pin<Box<dyn Future<Output = Vec<PathBuf>>>> = match kind {
            Ask::File => Box::pin(async move { one(d.pick_file().await) }),
            Ask::Files => Box::pin(async move { many(d.pick_files().await) }),
            Ask::Folder => Box::pin(async move { one(d.pick_folder().await) }),
            Ask::Folders => Box::pin(async move { many(d.pick_folders().await) }),
            Ask::Save => Box::pin(async move { one(d.save_file().await) }),
        };
        self.dialog = Some(Pending { fut, then: Box::new(then) });
    }

    /// One path from a window (the first chosen), or nothing if cancelled.
    pub(super) fn ask_one(&mut self, kind: Ask, d: rfd::AsyncFileDialog, then: impl FnOnce(&mut DnaApp, &egui::Context, PathBuf) + 'static) {
        self.ask(kind, d, move |app, ctx, paths| {
            if let Some(p) = paths.into_iter().next() {
                then(app, ctx, p);
            }
        });
    }

    /// Called every frame: finish the file window once it is closed.
    pub(super) fn poll_dialog(&mut self, ctx: &egui::Context) {
        let Some(p) = &mut self.dialog else { return };
        let mut cx = Context::from_waker(Waker::noop());
        match p.fut.as_mut().poll(&mut cx) {
            Poll::Ready(paths) => {
                if let Some(p) = self.dialog.take() {
                    (p.then)(self, ctx, paths);
                }
                ctx.request_repaint();
            }
            Poll::Pending => ctx.request_repaint_after(Duration::from_millis(60)),
        }
    }
}
