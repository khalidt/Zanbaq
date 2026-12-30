<p align="center">
  <img src="assets/Zanbaq.png" width="128" height="128" alt="Zanbaq icon">
</p>

<h1 align="center">Zanbaq</h1>

<p align="center">
  <strong>Visualizing the DNA of the Digital World.</strong>
</p>

<p align="center">
  Turn any file, folder or app into a unique visual Digitalprint, or into a picture that holds the whole thing.
</p>

<p align="center">
  <a href="#download">Download</a> ·
  <a href="#features">Features</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#command-line">Command line</a> ·
  <a href="#building-from-source">Build</a>
</p>

<p align="center">
  <img src="docs/media/demo.gif" width="880" alt="Zanbaq: the welcome screen, Digitalprints in several styles, Dataprint, the save window and the light theme">
</p>

## Contents

- [Overview](#overview)
- [Features](#features)
- [Screenshots](#screenshots)
- [Download](#download)
- [Quick start](#quick-start)
- [Digitalprint or Dataprint](#digitalprint-or-dataprint)
- [Updates](#updates)
- [Privacy](#privacy)
- [Command line](#command-line)
- [Settings and data](#settings-and-data)
- [Building from source](#building-from-source)
- [License](#license)

## Overview

Zanbaq reads every byte of an item, computes its hash and draws a picture from it. Two different items can never produce the same picture, so a saved Digitalprint lets you confirm at any time that a file has not changed.

With **Dataprint** the picture goes further: it contains the complete file, folder or app, and Zanbaq recovers the original exactly, byte for byte.

Zanbaq runs on macOS, Windows and Linux, and everything happens on your computer.

## Features

| | |
|---|---|
| **Digitalprints** | 46 styles, from the Classic emblem to Gold lily, Line lily, Poly lily, Wave mesh, Dot bloom, Circuit, Mosaic, QR code and Digitalprint card. Every style spells out the full hash; shapes and colours come from the hash and the content. |
| **15 hash types** | SHA-256 (default), MD5, SHA-1, SHA-2, SHA-3, BLAKE2s, BLAKE2b and BLAKE3. Results match standard tools such as `shasum`. |
| **Dataprint** | Pack a whole file, folder or app into a picture in one of 46 looks and recover it byte for byte. Folders and apps keep every file, folder, link and permission. |
| **Deep Dataprint** | One picture that shows the Digitalprint and holds an item of any size. Large items can also be saved as a set of pictures. |
| **Check and compare** | Check a saved Digitalprint against a file, or compare two items side by side. |
| **Flexible saving** | PNG from 256 to 8192 pixels or any custom size, SVG, five backgrounds, colour, grayscale or black and white, and an optional caption. |
| **Small files** | Dataprint compresses the content first (Zstandard, xz or Brotli). **Smaller file** makes Digitalprint PNGs several times smaller. |
| **Comfortable to use** | Tabs, recent items, drag and drop, light and dark themes. |
| **Automatic updates** | New versions from GitHub, verified by checksum before they are installed. |
| **Command line** | Every feature as the `zanbaq` command, with JSON output for scripts. |

## Screenshots

<p align="center">
  <img src="docs/media/screen-dark.png" width="49%" alt="A Digitalprint in the Wave mesh style, dark theme">
  <img src="docs/media/screen-light.png" width="49%" alt="The welcome screen with recent items, light theme">
</p>

All 46 Digitalprint styles, drawn from the same file:

<p align="center">
  <img src="docs/media/styles.png" width="880" alt="All 46 Digitalprint styles">
</p>

## Download

Download the latest version from the [Releases page](https://github.com/khalidt/Zanbaq/releases/latest).

| System | Download | Install |
|---|---|---|
| macOS 11 or later, Apple silicon and Intel | `Zanbaq-<version>-macos-universal.zip` | Unzip and move **Zanbaq.app** to Applications. |
| Windows 10 or later, 64-bit | `Zanbaq-<version>-windows-x86_64.zip` | Unzip and run `zanbaq.exe`. |
| Linux, 64-bit | `Zanbaq-<version>-linux-x86_64.tar.gz` | Unpack and run `./install.sh` to add Zanbaq to your applications menu, or run `./zanbaq` directly. |

Each release includes `SHA256SUMS.txt` with the checksum of every download.

The downloads are not signed with a paid developer certificate. The first time you open Zanbaq:

- **macOS:** if the system cannot verify the app, open **System Settings > Privacy & Security** and choose **Open Anyway**, or Control-click the app and choose **Open**.
- **Windows:** if SmartScreen appears, choose **More info**, then **Run anyway**.

## Quick start

1. Choose **Create Fileprint** and pick a file, or a folder or app, or drag items onto the window. Each item opens in its own tab.
2. Under **What should the picture hold?**, choose **Digitalprint** (a small picture that identifies the item) or **Dataprint** (a picture that holds the item's actual data).
3. Pick a style. The picture updates immediately, and **Make default** keeps the style for new items.
4. Choose **Save**. The save window shows the size of the item, the size of the picture and the difference.

More tasks:

| To | Do this |
|---|---|
| Get a file back from its image | **Recover from Fileprint**, then choose a Dataprint image |
| Check whether a file has changed | **Recover from Fileprint**, then choose a saved Digitalprint |
| Compare two items | Open both, then choose **Compare** in the collection strip |
| Use another hash type | **Default hash** in the top bar, or **Redraw with** for one item |
| Switch theme | The sun and moon icons in the top right corner |

Keyboard shortcuts: Cmd/Ctrl+O open, Cmd/Ctrl+T new tab, Cmd/Ctrl+W close tab, Ctrl+Tab next tab.

## Digitalprint or Dataprint

Zanbaq uses three terms:

- **Digitalprint** identifies a file, folder or app through its hash.
- **Dataprint** holds the item's actual data, so the item can be recovered exactly. A **Deep Dataprint** holds an item of any size in one picture that also shows its Digitalprint.
- **Fileprint** means either one: what you create with **Create Fileprint** and open with **Recover from Fileprint**.

| | Digitalprint | Dataprint |
|---|---|---|
| Contains the item | No, it identifies it | Yes, the complete item |
| Picture size | Set by the picture size you choose, not by the item | Follows the item after compression |
| Use it to | Prove a file is unchanged, label and share | Store, send or archive the item as a picture |
| Recovering the item | Not possible | Exact, byte for byte |

Keep Dataprint pictures as PNG or SVG files. Resizing, editing, taking a screenshot or converting to JPEG destroys the data inside.

## Updates

Zanbaq checks GitHub for a new version when it starts, at most once a day. When one is available, an **Update** button appears in the top bar. It shows what is new and installs the update after verifying the download against the release checksums. Turn automatic checks off, or check now, under **About > Updates**.

On the command line, `zanbaq update` installs the latest version and `zanbaq update --check` only reports whether one is available. If Zanbaq is installed in a folder it cannot write to, download the new version from the Releases page.

The latest release notes are in [CHANGELOG.md](CHANGELOG.md) and in the app under **About**.

## Privacy

Files are read and pictures are made entirely on your computer. Nothing about your files is ever sent anywhere. The only network request is the update check, which asks GitHub for the latest release information.

## Command line

Every feature is also available from a terminal as `zanbaq`. Run `zanbaq help` for the list of commands and `zanbaq help COMMAND` for details.

```
zanbaq [PATH ...]                         open the window, optionally reading items

zanbaq digitalprint PATH... [options]      save Digitalprint pictures (alias: fp)
    -o FILE | -d DIR                    output file (one item) or folder (several)
    -f png|svg                          picture type
    -s SIZE                             256, 512, 1024, 2048, 4096, 8192, or 128 to 16384
    --small-file | --full-colour        up to 256 colours (default) or every colour
    -H HASH                             hash type
    --style STYLE                       one of 46 styles (zanbaq styles lists them)
    --label name,hash,time,app | all | none
    -b original|black|gray|white|transparent
    --tone color|grayscale|bw
    --plain                             no caption

zanbaq encode PATH [options]              Dataprint: pack a file, folder or app into a picture
    -o OUT.png|OUT.svg | -d DIR
    --mode LOOK                         one of 46 looks (zanbaq help encode)
    --style STYLE                       a Deep Dataprint picture showing this Digitalprint style
    --scale 1|2|4|8                     enlarge the picture; it still recovers
    --pack fast|smallest                compression effort
    --big one|split                     over 64 MB: one Deep Dataprint picture or a set
zanbaq decode PICTURE [-o OUT] [--force]  recover the exact file, folder or app

zanbaq hash PATH... [-H md5,sha-256 | --all]    print hashes
zanbaq info PATH... [-H HASH] [--all]           type, size, entropy, hash and DNA sequence
zanbaq check SAVED.png|svg [PATH]               check PATH against a saved Digitalprint
zanbaq compare PATH_A PATH_B [-H HASH]          are two items identical?
zanbaq algorithms | styles                      list hash types or styles
zanbaq config [options]                         show or change saved settings
zanbaq update [--check]                         install the latest version, or only check
zanbaq version                                  print the version and license
```

Add `--json` for machine-readable output and `-q` to hide progress. Exit codes: `0` success, match or identical; `1` no match or different; `2` error.

Examples:

```
zanbaq fp report.pdf -f svg --label name,hash
zanbaq fp *.zip -d prints -s 512 -H SHA-512
zanbaq check report.pdf.dna.svg report.pdf && echo unchanged
zanbaq hash --all installer.dmg --json
zanbaq encode contract.pdf --mode ocean --scale 4
zanbaq decode contract.pdf.dataprint.png -o restored.pdf
```

## Settings and data

| System | Folder |
|---|---|
| macOS | `~/Library/Application Support/Zanbaq` |
| Windows | `%APPDATA%\Zanbaq` |
| Linux | `~/.config/zanbaq` |

The folder holds the settings, the recent list and its thumbnails. Set the `ZANBAQ_HOME` environment variable to use another folder, for example for a portable copy.

## Building from source

Install [Rust](https://rustup.rs) (stable), then build and test:

```
cargo build --release
cargo test --release
```

The program is written to `target/release/zanbaq`. On Linux, install the X11, Wayland and OpenGL development packages first, for example on Ubuntu:

```
sudo apt-get install libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libx11-dev \
  libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev libgtk-3-dev
```

## License

Copyright (C) 2026 Khalid Alkhaldi.

Zanbaq is source-available under the [PolyForm Noncommercial License 1.0.0](LICENSE). You may use, study, change and share it for any noncommercial purpose, such as personal use, research, education, and use by charities and public institutions. **Commercial use is prohibited.** For commercial licensing, contact k.t.alkhaldi@gmail.com.

Zanbaq is provided as is, without any warranty.

Zanbaq is built with open-source libraries, each under its own permissive license (MIT, Apache 2.0, BSD and similar). Their names, licenses and copyright notices are listed in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt), which is also included in every download.
