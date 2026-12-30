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

//! Build step: on Windows, give the program its icon and product details.

fn main() {
    println!("cargo:rerun-if-changed=assets/Zanbaq.ico");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/Zanbaq.ico");
        res.set("ProductName", "Zanbaq");
        res.set("FileDescription", "Zanbaq");
        res.set("LegalCopyright", "Copyright (C) 2026 Khalid Alkhaldi. PolyForm Noncommercial 1.0.0");
        if let Err(e) = res.compile() {
            println!("cargo:warning=The Windows icon could not be added: {e}");
        }
    }
}
