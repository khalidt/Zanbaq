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

//! Zanbaq: turn any file, folder or app into a unique visual Digitalprint.
//!
//! Usage:
//!   zanbaq [PATH ...]                    open the window (optionally reading PATHs)
//!   zanbaq <COMMAND> ...                 command line (see `zanbaq help`):
//!       Digitalprint, hash, info, check, compare, algorithms, config, help
//!   zanbaq --check saved.png [PATH]      open the window on a saved Digitalprint
//!   zanbaq --screenshot out.png [PATH]   draw ~120 frames, save the window as PNG, exit
//!   zanbaq --version

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod appicon;
mod cli;
mod dna;
mod export;
mod dataart;
mod dataart2;
mod dataart3;
mod dataprint_deep;
mod dataprint;
mod filepack;
mod dataparts;
mod folderpack;
mod keys;
mod label;
mod looks;
mod recent;
mod render;
mod seal;
mod settings;
mod styles;
mod styles2;
mod styles3;
mod styles4;
mod styles5;
mod styles6;
mod styles7;
mod styles8;
mod styles9;
mod styles10;
mod update;
mod svg;
mod widgets;

use eframe::egui;
use std::path::PathBuf;

/// On Windows the app has no console of its own; borrow the terminal it was started from.
fn attach_console() {
    #[cfg(windows)]
    unsafe {
        windows_sys::Win32::System::Console::AttachConsole(windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS);
    }
}

fn main() -> eframe::Result<()> {
    let raw: Vec<String> = std::env::args().skip(1).collect();

    // Command line use.
    if let Some(first) = raw.first() {
        if cli::is_command(first) {
            attach_console();
            std::process::exit(cli::run(&raw));
        }
        if first == "--version" || first == "-V" {
            attach_console();
            println!("Zanbaq v{}", app::VERSION);
            return Ok(());
        }
        if !first.starts_with('-') && !std::path::Path::new(first).exists() {
            attach_console();
            eprintln!("\"{first}\" isn't a command or an existing file, folder or app. Try: zanbaq help");
            std::process::exit(2);
        }
        if first == "--export" {
            // Older spelling: --export OUT [options] PATH
            attach_console();
            let mut args = vec!["digitalprint".to_string(), "-o".to_string()];
            args.extend(raw[1..].iter().cloned());
            std::process::exit(cli::run(&args));
        }
    }

    // The window.
    let mut screenshot: Option<PathBuf> = None;
    let mut check: Option<PathBuf> = None;
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut args = raw.into_iter();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--screenshot" => screenshot = args.next().map(PathBuf::from),
            "--check" => check = args.next().map(PathBuf::from),
            _ if a.starts_with('-') => {
                attach_console();
                eprintln!("Unknown option {a}. Try: zanbaq help");
                std::process::exit(2);
            }
            _ => paths.push(PathBuf::from(a)),
        }
    }

    // For the screenshot check, show this program's own DNA if nothing was given.
    if screenshot.is_some() && paths.is_empty() && check.is_none() && std::env::var_os("ZANBAQ_WELCOME").is_none() {
        if let Ok(exe) = std::env::current_exe() {
            paths.push(exe);
        }
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(format!("Zanbaq v{}", app::VERSION))
        .with_inner_size([1320.0, 860.0])
        .with_min_inner_size([1120.0, 640.0])
        .with_drag_and_drop(true);
    // The app's icon for the window, the Dock and the taskbar.
    if let Some(icon) = appicon::icon_data() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let mut options = eframe::NativeOptions::default();

    if screenshot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
        #[cfg(target_os = "macos")]
        {
            options.event_loop_builder = Some(Box::new(|builder| {
                use winit::platform::macos::EventLoopBuilderExtMacOS;
                builder.with_activate_ignoring_other_apps(false);
            }));
        }
        options.run_and_return = true;
    }
    options.viewport = viewport;

    eframe::run_native(
        "Zanbaq",
        options,
        Box::new(move |cc| Ok(Box::new(app::DnaApp::new(cc, paths, screenshot, check)))),
    )
}
