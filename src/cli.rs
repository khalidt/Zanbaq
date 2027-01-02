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

//! The command line: every feature of the window, without the window.

use crate::dna::{self, Algo, Analysis, Progress};
use crate::export::{self, ExportOptions, Format, LabelOptions};
use crate::settings::Settings;
use crate::dataprint;
use crate::looks::{Backdrop, Tone};
use crate::styles::Style;
use std::collections::HashMap;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Duration;

const VERSION: &str = env!("CARGO_PKG_VERSION");

pub const COMMANDS: [&str; 22] = [
    "digitalprint", "fp", "export", "hash", "info", "check", "verify", "compare", "algorithms", "hashes", "styles", "config", "help",
    "encode", "dataprint", "pack", "decode", "recover", "unpack", "update", "version", "keys",
];

pub fn is_command(s: &str) -> bool {
    COMMANDS.contains(&s) || matches!(s, "-h" | "--help" | "-V" | "--version")
}

const HELP: &str = "\
Zanbaq - Visualizing the DNA of the Digital Content.
Turn any file, folder or app into a unique visual Digitalprint.

USAGE
  zanbaq                                     open the window
  zanbaq [PATH ...]                          open the window and read these items
  zanbaq <COMMAND> [OPTIONS] ...             use it from the command line

COMMANDS
  digitalprint PATH... (also: fp)           save Digitalprint pictures (PNG or SVG)
  hash PATH...                             print hashes, like shasum / md5
  info PATH...                             size, type, entropy, hash and DNA sequence
  check SAVED [PATH] (also: verify)        read a saved Digitalprint; with PATH, check if it still matches
  compare PATH_A PATH_B                    are two items identical?
  algorithms (also: hashes)                list every hash type
  styles                                   list the 47 visual styles
  encode PATH... (also: dataprint, pack)   Dataprint: pack a whole file, folder or app into a picture
  decode PICTURE... (also: recover)        Dataprint: get the exact file, folder or app back
  keys [COMMAND]                           keys for encrypted Dataprints (zanbaq help keys)
  config                                   show or change saved settings
  update [--check]                         check for a newer version and install it
  version (also: --version)                print the version
  help [COMMAND]                           help for a command

COMMON OPTIONS
  -H, --hash NAME      hash type, e.g. SHA-256, SHA-512, SHA3-256, BLAKE3, MD5 (default: your saved default)
      --json           print results as JSON
  -q, --quiet          no progress messages
  -V, --version        print the version

WINDOW OPTIONS
  --check SAVED [PATH]        open the window on a saved Digitalprint and check PATH against it
  --screenshot OUT.png [PATH] draw the window, save a picture of it and exit

EXIT CODES
  0 success / match / identical    1 no match / different    2 error
";

fn help_for(cmd: &str) -> &'static str {
    match cmd {
        "digitalprint" | "fp" | "export" => "\
zanbaq digitalprint PATH... [OPTIONS]
Save the Digitalprint picture of each file, folder or app.

  -o, --output FILE     where to save (only with one PATH); the extension picks the format
  -d, --out-dir DIR     folder to save into, as NAME.dna.png / NAME.dna.svg (default: current folder)
  -f, --format FORMAT   png or svg (default: saved setting)
  -s, --size SIZE       pixels per side: 256, 512, 1024, 2048, 4096, 8192 or any size from
                        128 to 16384 (also 1k, 2k, 4k, 8k). For SVG it is only the
                        display size: SVG stays sharp at any size.
      --small-file      PNG with at most 256 colours: several times smaller (default)
      --full-colour     PNG with every colour kept (bigger file)
  -H, --hash NAME       hash type to draw from
  -b, --background BG   original (the style's own), black, gray, white or transparent
      --tone TONE       color, grayscale or bw (black and white)
      --style STYLE     visual style: classic, helix, mosaic, barcode, constellation,
                        rings, sunburst, maze, mandala, pixel, topography, binary,
                        scatter, bubbles, heatmap, waveform, circuit, tartan,
                        spiral, honeycomb, stained-glass, skyline, qr-code, and 20 more
                        (see: zanbaq styles)
      --label LIST      what to write underneath: any of name,hash,time,app, or all / none
      --plain           the picture only, nothing written underneath (same as --label none)
      --json, -q

Example: zanbaq digitalprint report.pdf -f svg --label name,hash
         zanbaq fp *.zip -d prints -s 4k -H SHA-512",
        "hash" => "\
zanbaq hash PATH... [-H NAME[,NAME...]] [--all] [--json]
Print the hash of each item (default: your saved default hash type).
  --all   every hash type at once",
        "info" => "\
zanbaq info PATH... [-H NAME] [--all] [--json]
Show the type, size, number of files, entropy, hash and DNA sequence.
  --all   also list every hash type",
        "check" | "verify" => "\
zanbaq check SAVED.png|SAVED.svg [PATH] [--json]
Read a saved Digitalprint picture: its name, hash type, hash and when it was saved.
With PATH, also check whether PATH still has the same content. The hash type is
read from the picture; if the picture doesn't say, every hash type of the right
length is tried. Exit code 0 = match, 1 = no match.",
        "compare" => "\
zanbaq compare PATH_A PATH_B [-H NAME] [--json]
Compare two items. Exit code 0 = identical content, 1 = different.",
        "encode" | "dataprint" | "pack" => "\
zanbaq encode FILE_OR_FOLDER... [OPTIONS]
Dataprint: pack the whole file into a PNG picture, so the exact file can be
recovered later with `zanbaq decode`. The bytes are compressed first
(Zstandard, after delta normalisation when it helps; already-compact files are
stored as is), laid out in a square picture with sides in steps of 64 pixels,
and protected by a CRC-32 and its SHA-256. Keep the picture as PNG at the size
it was saved.

Any file type works (the bytes are stored, whatever the extension). Folders
and apps work too: every file, sub-folder, link and permission inside is kept.
Any size works. Over 64 MB, the input is streamed (memory stays modest) into
one Deep Dataprint picture: a PNG with four 16-bit channels, 8 bytes a pixel (a
16384 × 16384 picture holds 2 GB). Or, with --big split, into a numbered set
of pictures in the chosen look (NAME.dataprint.part001.png, part002…, up to
64 MB each); keep them in one folder, and decoding any one finds the rest. Already-compressed files
(jpg, png, mp4, zip…) stay about their own size.

  -o, --output FILE     where to save (only with one FILE)
  -d, --out-dir DIR     folder to save into, as NAME.dataprint.png
      --mode LOOK       one of 46 looks. Pixel looks: bases (DNA colours,
                        default), binary, gray, color, pastel, ocean, sunset,
                        forest, lavender, mint, rose, aurora, ember, nordic.
                        Art shapes: orbit, iris, hexgem, prism, helix, echo,
                        mosaic, sunburst, maze, mandala, topography, tartan,
                        spiral, honeycomb, glass, skyline, bubbles, burst,
                        tunnel, dot-bloom, lily-gold, lily-line. Digital
                        signal: circuit, chip, scope,
                        waveform, spectrum, radar, terminal, barcode,
                        wave-mesh, binary-shapes.
                        (Shapes take files that pack to 8 MB or less.)
      --scale N         enlarge 1 (own size), 2, 4 or 8 times; still recoverable
  -f, --format png|svg  picture type (or end the -o name in .svg); an SVG holds
                        the exact PNG and also recovers
      --big one|split   for inputs over 64 MB: one Deep Dataprint picture (default)
                        or a set of pictures in the chosen look
      --style STYLE     a Digitalprint style instead of a Dataprint look: makes a
                        Deep Dataprint picture (any size) that shows the item's
                        Digitalprint in that style and holds the whole item
      --deep-look sharp|light|data
                        how a Deep Dataprint picture shows its picture (the
                        Digitalprint, or for big inputs the Dataprint look): sharp
                        or light in the top bits of each channel, or data only
      --pack fast|smallest
                        fast (default): Zstandard, quick; smallest: Zstandard,
                        xz and Brotli race and the smallest wins (slower)
      --json, -q

ENCRYPTION (optional)
      --encrypt         encrypt the data inside the picture (asks for a
                        password unless --to is given)
      --password        unlock with a password (asked twice, at least 8
                        characters; or set ZANBAQ_PASSWORD). Argon2id protects it.
      --to KEY          also (or only) unlock with a key: one of yours or a
                        contact's, by name or fingerprint; repeat for several.
                        Hybrid post-quantum: X25519 + ML-KEM-768.
      --cipher NAME     xchacha20-poly1305 (default), aes-256-gcm,
                        chacha20-poly1305, aes-256-gcm-siv, aes-256-ocb3,
                        deoxys-ii-256 or ascon-aead128
An encrypted picture shows nothing about the item on the outside (no name,
no hash). Encrypted items over 64 MB are saved as one Deep Dataprint picture.",
        "decode" | "recover" | "unpack" => "\
zanbaq decode PICTURE... [OPTIONS]
Dataprint: read a picture (PNG or SVG) made by `encode` or saved from the window
and write the exact original file, or rebuild the folder or app with everything
inside it. Its size and SHA-256 are checked; a damaged or changed picture is
refused.

  -o, --output PATH     where to write (only with one PICTURE); default: the original name
  -d, --out-dir DIR     folder to write into
      --force           replace a file, or restore into a folder that already exists
      --json, -q
An encrypted picture is unlocked with a matching key from `zanbaq keys` when
there is one; otherwise the password is asked for (or read from ZANBAQ_PASSWORD).",
        "keys" => "\
zanbaq keys [COMMAND]
Keys for encrypted Dataprints: hybrid post-quantum key pairs (X25519 +
ML-KEM-768). Share your public key; anyone with it can encrypt a Dataprint
only you can open. Keys live in the keys folder next to the settings.

  zanbaq keys                         list your keys and contacts
  zanbaq keys new NAME                make a new key pair
  zanbaq keys public NAME [-o FILE]   print (or save) a key's public key to share
  zanbaq keys add NAME KEY|FILE       add a contact's public key
  zanbaq keys forget NAME             take one of your keys or a contact off this computer
  zanbaq keys backup NAME -o FILE     save a password-protected backup of your key
  zanbaq keys restore FILE            bring back a key from a backup",
        "styles" => "\
zanbaq styles [--json]
List the visual styles. Use one with: zanbaq digitalprint FILE --style mosaic",
        "update" => "\
zanbaq update [--check]
Look for a newer version of Zanbaq on GitHub (khalidt/Zanbaq) and
install it in place of this program. The download is checked against the
release's SHA-256 checksums before it is installed.
  --check   only say whether a newer version is available",
        "algorithms" | "hashes" => "\
zanbaq algorithms [--json]
List every hash type, its size, family, and which one is the default.",
        "config" => "\
zanbaq config [OPTIONS]
Without options, show the saved settings. Options change them:
  --default-hash NAME   hash type for new Digitalprints
  --label LIST          default label: name,hash,time,app, all or none
  --format FORMAT       default picture type: png or svg
  --size SIZE           default picture size, e.g. 2048 or 4k
  --background BG       default background: original, black, gray, white or transparent
  --tone TONE           default colour: color, grayscale or bw
  --mode LOOK           default Dataprint look: bases, binary, gray, color, pastel, ocean, sunset, forest, lavender, mint, rose, aurora, ember, nordic, an art shape (orbit, iris, hexgem, prism, helix, echo, mosaic, sunburst, maze, mandala, topography, tartan, spiral, honeycomb, glass, skyline, bubbles, burst, tunnel, dot-bloom, lily-gold, lily-line) or a digital-signal shape (circuit, chip, scope, waveform, spectrum, radar, terminal, barcode, wave-mesh, binary-shapes)
  --file-scale N        default Dataprint enlargement: 1, 2, 4 or 8
  --file-pack P         default Dataprint packing: fast or smallest
  --file-big B          big inputs (over 64 MB): one (Deep Dataprint picture) or split
  --file-deep-look L    how Deep Dataprint pictures look: sharp, light or data
  --style STYLE         default visual style (see: zanbaq styles)
  --reset               go back to the original settings",
        _ => HELP,
    }
}

struct Args {
    pos: Vec<String>,
    opts: HashMap<&'static str, Vec<String>>,
    flags: Vec<&'static str>,
}

impl Args {
    fn one(&self, k: &str) -> Option<&str> {
        self.opts.get(k).and_then(|v| v.last()).map(|s| s.as_str())
    }
    fn has(&self, k: &str) -> bool {
        self.flags.contains(&k)
    }
}

fn parse(raw: &[String]) -> Result<Args, String> {
    const VALUED: [(&str, &str); 12] = [
        ("-b", "background"),
        ("--background", "background"),
        ("-o", "output"),
        ("--output", "output"),
        ("-d", "out-dir"),
        ("--out-dir", "out-dir"),
        ("-f", "format"),
        ("--format", "format"),
        ("-s", "size"),
        ("--size", "size"),
        ("-H", "hash"),
        ("--hash", "hash"),
    ];
    const MORE_VALUED: [&str; 15] = ["label", "default-hash", "style", "tone", "mode", "scale", "file-scale", "pack", "file-pack", "big", "file-big", "deep-look", "file-deep-look", "to", "cipher"];
    const FLAGS: [(&str, &str); 14] = [
        ("--encrypt", "encrypt"),
        ("--password", "password"),
        ("--all", "all"),
        ("--json", "json"),
        ("--plain", "plain"),
        ("-q", "quiet"),
        ("--quiet", "quiet"),
        ("--reset", "reset"),
        ("--no-label", "plain"),
        ("--force", "force"),
        ("--small-file", "small-file"),
        ("--full-colour", "full-colour"),
        ("--full-color", "full-colour"),
        ("--check", "check-only"),
    ];
    let mut a = Args { pos: Vec::new(), opts: HashMap::new(), flags: Vec::new() };
    let mut it = raw.iter();
    let mut only_paths = false;
    while let Some(s) = it.next() {
        if only_paths || !s.starts_with('-') || s == "-" {
            a.pos.push(s.clone());
            continue;
        }
        if s == "--" {
            only_paths = true;
            continue;
        }
        let (key, inline) = match s.split_once('=') {
            Some((k, v)) if k.starts_with("--") => (k, Some(v.to_string())),
            _ => (s.as_str(), None),
        };
        let name = VALUED
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, n)| *n)
            .or_else(|| MORE_VALUED.iter().find(|n| key == format!("--{n}")).copied());
        if let Some(n) = name {
            let v = match inline {
                Some(v) => v,
                None => it.next().cloned().ok_or(format!("{key} needs a value"))?,
            };
            a.opts.entry(n).or_default().push(v);
        } else if let Some((_, n)) = FLAGS.iter().find(|(k, _)| *k == key) {
            a.flags.push(n);
        } else {
            return Err(format!("Unknown option {s}. Try: zanbaq help"));
        }
    }
    Ok(a)
}

fn algo_of(name: &str) -> Result<Algo, String> {
    Algo::from_label(name).ok_or_else(|| {
        let all: Vec<&str> = Algo::ALL.iter().map(|a| a.label()).collect();
        format!("Unknown hash \"{name}\". Choose one of: {}", all.join(", "))
    })
}

fn algos_of(a: &Args, s: &Settings) -> Result<Vec<Algo>, String> {
    if a.has("all") {
        return Ok(Algo::ALL.to_vec());
    }
    let mut out = Vec::new();
    for v in a.opts.get("hash").into_iter().flatten() {
        for part in v.split(',').filter(|p| !p.trim().is_empty()) {
            let x = algo_of(part)?;
            if !out.contains(&x) {
                out.push(x);
            }
        }
    }
    if out.is_empty() {
        out.push(s.default_algo);
    }
    Ok(out)
}

fn label_of(list: &str) -> Result<LabelOptions, String> {
    let mut l = LabelOptions { name: false, hash: false, time: false, credit: false };
    for part in list.split(',').map(|p| p.trim().to_ascii_lowercase()) {
        match part.as_str() {
            "" => {}
            "all" => l = LabelOptions::default(),
            "none" | "off" => l = LabelOptions { name: false, hash: false, time: false, credit: false },
            "name" => l.name = true,
            "hash" => l.hash = true,
            "time" | "date" | "timestamp" => l.time = true,
            "app" | "credit" => l.credit = true,
            other => return Err(format!("Unknown label part \"{other}\". Use name, hash, time, app, all or none.")),
        }
    }
    Ok(l)
}

fn size_of(s: &str) -> Result<usize, String> {
    let t = s.trim().to_ascii_lowercase();
    let n = if let Some(k) = t.strip_suffix('k') {
        k.parse::<usize>().map(|k| k * 1024)
    } else {
        t.parse::<usize>()
    }
    .map_err(|_| format!("\"{s}\" isn't a size. Use a number like 2048, or 1k, 2k, 4k, 8k."))?;
    if !(export::MIN_SIZE..=export::MAX_SIZE).contains(&n) {
        return Err(format!("Size must be between {} and {}.", export::MIN_SIZE, export::MAX_SIZE));
    }
    Ok(n)
}

fn style_of(s: &str) -> Result<Style, String> {
    Style::from_name(s).ok_or_else(|| {
        let all: Vec<&str> = Style::ALL.iter().map(|x| x.id()).collect();
        format!("Unknown style \"{s}\". Choose one of: {}", all.join(", "))
    })
}

fn styles(a: &Args) -> Result<i32, String> {
    let s = Settings::load();
    if a.has("json") {
        let items: Vec<String> = Style::ALL
            .iter()
            .map(|x| format!("{{\"id\":{},\"name\":{},\"about\":{},\"default\":{}}}", js(x.id()), js(x.label()), js(x.about()), *x == s.style))
            .collect();
        println!("[{}]", items.join(","));
        return Ok(0);
    }
    for x in Style::ALL {
        let mark = if x == s.style { "  (default)" } else { "" };
        println!("{:<14} {}{mark}", x.id(), x.about());
    }
    Ok(0)
}

fn background_of(s: &str) -> Result<Backdrop, String> {
    Backdrop::from_name(s).ok_or_else(|| format!("Unknown background \"{s}\". Use original, black, gray, white or transparent."))
}

fn tone_of(s: &str) -> Result<Tone, String> {
    Tone::from_name(s).ok_or_else(|| format!("Unknown tone \"{s}\". Use color, grayscale or bw."))
}

fn mode_of(s: &str) -> Result<dataprint::Mode, String> {
    dataprint::Mode::from_name(s).ok_or_else(|| format!("Unknown Dataprint look \"{s}\". Use bases, binary, gray, color, pastel, ocean, sunset, forest, lavender, mint, rose, aurora, ember, nordic, an art shape (orbit, iris, hexgem, prism, helix, echo, mosaic, sunburst, maze, mandala, topography, tartan, spiral, honeycomb, glass, skyline, bubbles, burst, tunnel, dot-bloom, lily-gold, lily-line) or a digital-signal shape (circuit, chip, scope, waveform, spectrum, radar, terminal, barcode, wave-mesh, binary-shapes)."))
}

fn pack_of(v: &str) -> Result<dataprint::Effort, String> {
    dataprint::Effort::from_name(v).ok_or_else(|| format!("Unknown packing \"{v}\". Use fast or smallest."))
}

fn scale_of(v: &str) -> Result<usize, String> {
    v.trim()
        .trim_end_matches(['x', '×'])
        .parse::<usize>()
        .ok()
        .filter(|k| dataprint::SCALES.contains(k))
        .ok_or_else(|| format!("Unknown scale \"{v}\". Use 1, 2, 4 or 8."))
}

fn encode(a: &Args) -> Result<i32, String> {
    need(a, 1, "encode")?;
    let s = Settings::load();
    let mode = match a.one("mode") {
        Some(m) => mode_of(m)?,
        None => s.file_mode,
    };
    let effort = match a.one("pack") {
        Some(v) => pack_of(v)?,
        None => s.file_pack,
    };
    let scale = match a.one("scale") {
        Some(v) => scale_of(v)?,
        None => s.file_scale,
    };
    let output = a.one("output").map(PathBuf::from);
    if output.is_some() && a.pos.len() > 1 {
        return Err("--output works with one file; use --out-dir for several.".into());
    }
    let dir = PathBuf::from(a.one("out-dir").unwrap_or("."));
    if a.one("out-dir").is_some() {
        std::fs::create_dir_all(&dir).map_err(|e| format!("Can't make folder {}: {e}", dir.display()))?;
    }
    let quiet = a.has("quiet") || a.has("json");
    let seal = seal_spec(a, &s)?;
    let lock_note = seal.as_ref().map(|s| format!(" · encrypted ({})", s.cipher.label())).unwrap_or_default();
    let mut json = Vec::new();
    let mut failed = false;
    for input in &a.pos {
        let path = PathBuf::from(input);
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| input.clone());
        let want_svg = matches!(a.one("format"), Some(f) if f.eq_ignore_ascii_case("svg"))
            || output.as_ref().and_then(|o| o.extension()).map(|e| e.eq_ignore_ascii_case("svg")).unwrap_or(false);
        // Too big for one picture: a numbered set is written straight here.
        let set_out = crate::dataparts::PartOut {
            base: match &output {
                Some(o) => o.with_extension(""),
                None => dir.join(format!("{name}.dataprint")),
            },
            svg: want_svg,
        };
        // Big inputs: one Deep Dataprint picture, or (with --big split, or when SVG
        // is asked for) a set of pictures in the chosen look.
        let big = dataprint::input_size(&path).map(|n| n > dataprint::BIG).unwrap_or(false);
        let split = match a.one("big") {
            Some(v) if v.eq_ignore_ascii_case("split") || v.eq_ignore_ascii_case("set") => true,
            Some(v) if v.eq_ignore_ascii_case("one") || v.eq_ignore_ascii_case("deep") => false,
            Some(v) => return Err(format!("Unknown --big \"{v}\". Use one or split.")),
            None => (s.big_split || want_svg) && seal.is_none(),
        };
        if split && big && seal.is_some() {
            return Err("A set of pictures can't be encrypted. Leave out --big split: encrypted big items are saved as one Deep Dataprint picture.".into());
        }
        // One rule, as in the window: the visual style chosen is what the
        // picture shows. A Digitalprint style (--style) makes a Deep Dataprint
        // picture of that Digitalprint, at any size; a Dataprint look (--mode)
        // packs the file into that look, and big files become Deep Dataprint
        // pictures showing that same look.
        let digitalprint = a.one("style").is_some();
        if (big && !split) || digitalprint {
            let out = match &output {
                Some(o) => o.with_extension("png"),
                None if digitalprint => dir.join(format!("{name}.deep-dataprint.png")),
                None => dir.join(format!("{name}.dataprint.png")),
            };
            let look = match a.one("deep-look") {
                Some(v) => crate::dataprint_deep::DeepLook::from_name(v).ok_or(format!("Unknown --deep-look \"{v}\". Use sharp, light or data."))?,
                None => s.deep_look,
            };
            let style = match a.one("style") {
                Some(v) => style_of(v)?,
                None => s.style,
            };
            match with_progress(&format!("Packing {name}"), quiet, |p| {
                let visual = if look == crate::dataprint_deep::DeepLook::Data {
                    None
                } else if digitalprint {
                    // The item's own Digitalprint, in the chosen visual style.
                    let analysis = dna::analyze(&path, &[s.default_algo], p)?;
                    crate::dataprint_deep::digitalprint_visual(&analysis, style, look)
                } else {
                    // The Dataprint look, as its preview shows it.
                    let preview = dataprint::preview_big(&path, mode, effort, None)?;
                    let (w, _, rgba) = dataprint::preview(&preview, 2048);
                    crate::dataprint_deep::image_visual(crate::render::Art { size: w, rgba }, look)
                };
                crate::dataprint_deep::encode(&path, effort, &out, Some(p), visual.as_ref(), seal.as_ref())
            }) {
                Ok(info) => {
                    let pct = info.picture_bytes as f64 / info.original.max(1) as f64 * 100.0;
                    if a.has("json") {
                        json.push(format!(
                            "{{\"input\":{},\"output\":{},\"look\":\"deep\",\"width\":{},\"height\":{},\"file_bytes\":{},\"packed_bytes\":{},\"picture_bytes\":{}}}",
                            js(input),
                            js(&out.display().to_string()),
                            info.side,
                            info.side,
                            info.original,
                            info.packed,
                            info.picture_bytes
                        ));
                    } else {
                        println!("{}  →  {}", name, out.display());
                        println!(
                            "  {}×{} Deep Dataprint picture (4 × 16-bit channels) · {} {} → picture {} ({pct:.0}%) · Zstandard compression{lock_note}",
                            info.side,
                            info.side,
                            match &info.folder {
                                Some(f) => format!("folder ({})", f.describe()),
                                None => "file".to_string(),
                            },
                            dna::human_size(info.original),
                            dna::human_size(info.picture_bytes)
                        );
                    }
                }
                Err(e) => {
                    eprintln!("{input}: {e}");
                    failed = true;
                }
            }
            continue;
        }
        let enc = match with_progress(&format!("Packing {name}"), quiet, |p| {
            if big {
                crate::dataparts::encode_stream(&path, mode, effort, Some(p), Some(set_out))
            } else {
                // Encrypted pictures can't be a set, so nothing is written yet.
                dataprint::encode_to(&path, mode, effort, Some(p), if seal.is_some() { None } else { Some(set_out) })
            }
        }) {
            Ok(e) => match &seal {
                Some(_) if e.parts.is_some() => {
                    eprintln!("{input}: too big to encrypt into one {} picture. Use a pixel look (such as --mode bases) or --style for a Deep Dataprint picture.", mode.label());
                    failed = true;
                    continue;
                }
                Some(spec) => match e.sealed(spec) {
                    Ok(s) => s,
                    Err(err) => {
                        eprintln!("{input}: {err}");
                        failed = true;
                        continue;
                    }
                },
                None => e,
            },
            Err(e) => {
                eprintln!("{input}: {e}");
                failed = true;
                continue;
            }
        };
        if let Some(parts) = &enc.parts {
            let pct = enc.picture_bytes as f64 / enc.original.max(1) as f64 * 100.0;
            if a.has("json") {
                let files: Vec<String> = parts.files.iter().map(|f| js(&f.display().to_string())).collect();
                json.push(format!(
                    "{{\"input\":{},\"outputs\":[{}],\"look\":{},\"parts\":{},\"file_bytes\":{},\"packed_bytes\":{},\"picture_bytes\":{},\"method\":{},\"sha256\":{}}}",
                    js(input),
                    files.join(","),
                    js(mode.id()),
                    parts.files.len(),
                    enc.original,
                    enc.payload,
                    enc.picture_bytes,
                    js(enc.method.label()),
                    js(&dna::to_hex(&enc.sha256))
                ));
            } else {
                println!("{}  →  {} picture{}", name, parts.files.len(), if parts.files.len() == 1 { "" } else { "s" });
                for f in &parts.files {
                    println!("    {}", f.display());
                }
                println!(
                    "  {} {} → {} pictures, {} in all ({pct:.0}%) · {} · keep all the pictures together to recover it",
                    match &enc.folder {
                        Some(f) => format!("folder ({})", f.describe()),
                        None => "file".to_string(),
                    },
                    dna::human_size(enc.original),
                    parts.files.len(),
                    dna::human_size(enc.picture_bytes),
                    enc.method.label()
                );
            }
            continue;
        }
        // Pictures too big to enlarge that much get the largest that fits.
        let k = scale.min(enc.max_scale());
        let svg = matches!(a.one("format"), Some(f) if f.eq_ignore_ascii_case("svg"))
            || output.as_ref().and_then(|o| o.extension()).map(|e| e.eq_ignore_ascii_case("svg")).unwrap_or(false);
        let ext = if svg { "svg" } else { "png" };
        let out = match &output {
            Some(o) if o.extension().is_none() => o.with_extension(ext),
            Some(o) => o.clone(),
            None if k > 1 => dir.join(format!("{name}.dataprint@{k}x.{ext}")),
            None => dir.join(format!("{name}.dataprint.{ext}")),
        };
        // An SVG holds the 1× PNG and shows it k times bigger.
        let png = if svg {
            Ok(enc.svg_at(k).into_bytes())
        } else {
            enc.png_at(k)
        };
        let png = match png {
            Ok(p) => p,
            Err(e) => {
                eprintln!("{input}: {e}");
                failed = true;
                continue;
            }
        };
        if let Err(e) = std::fs::write(&out, &png) {
            eprintln!("{input}: couldn't save {}: {e}", out.display());
            failed = true;
            continue;
        }
        let pct = png.len() as f64 / enc.original.max(1) as f64 * 100.0;
        if a.has("json") {
            json.push(format!(
                "{{\"input\":{},\"output\":{},\"look\":{},\"scale\":{},\"width\":{},\"height\":{},\"file_bytes\":{},\"packed_bytes\":{},\"picture_bytes\":{},\"method\":{},\"sha256\":{},\"folder\":{},\"encrypted\":{}}}",
                js(input),
                js(&out.display().to_string()),
                js(mode.id()),
                k,
                enc.width * k,
                enc.height * k,
                enc.original,
                enc.payload,
                png.len(),
                js(enc.method.label()),
                js(&dna::to_hex(&enc.sha256)),
                enc.folder.map(|f| format!("{{\"files\":{},\"folders\":{},\"links\":{},\"skipped\":{}}}", f.files, f.folders, f.links, f.skipped)).unwrap_or("null".into()),
                enc.encrypted.map(|c| js(c.id())).unwrap_or("null".into())
            ));
        } else {
            println!("{}  →  {}", name, out.display());
            println!(
                "  {}×{} {} {}{} · {} {} → picture {} ({pct:.0}%) · {}{lock_note}",
                enc.width * k,
                enc.height * k,
                mode.label(),
                ext.to_uppercase(),
                if k > 1 { format!(" (enlarged {k}×)") } else { String::new() },
                match &enc.folder {
                    Some(f) => format!("folder ({})", f.describe()),
                    None => "file".to_string(),
                },
                dna::human_size(enc.original),
                dna::human_size(png.len() as u64),
                enc.method.label()
            );
        }
    }
    if a.has("json") {
        println!("[{}]", json.join(","));
    }
    Ok(if failed { 2 } else { 0 })
}

fn decode(a: &Args) -> Result<i32, String> {
    need(a, 1, "decode")?;
    let output = a.one("output").map(PathBuf::from);
    if output.is_some() && a.pos.len() > 1 {
        return Err("--output works with one picture; use --out-dir for several.".into());
    }
    let dir = PathBuf::from(a.one("out-dir").unwrap_or("."));
    if a.one("out-dir").is_some() {
        std::fs::create_dir_all(&dir).map_err(|e| format!("Can't make folder {}: {e}", dir.display()))?;
    }
    let mut json = Vec::new();
    let mut failed = false;
    let ring = crate::keys::Keyring::load();
    let mut password: Option<zeroize::Zeroizing<String>> = std::env::var("ZANBAQ_PASSWORD").ok().map(zeroize::Zeroizing::new);
    for input in &a.pos {
        let mut tries = 0;
        let opened = loop {
            let unlock = crate::seal::Unlock { password: password.as_deref().map(|s| s.as_str()), keys: &ring.mine };
            match dataprint::open_with(Path::new(input), &unlock) {
                Err(e) if (e == crate::seal::NEEDS_PASSWORD || e == crate::seal::WRONG_PASSWORD) && tries < 3 && std::io::stdin().is_terminal() => {
                    if e == crate::seal::WRONG_PASSWORD {
                        eprintln!("{e}");
                    }
                    tries += 1;
                    match rpassword::prompt_password(format!("Password for {input}: ")) {
                        Ok(p) => password = Some(zeroize::Zeroizing::new(p)),
                        Err(err) => break Err(err.to_string()),
                    }
                }
                r => break r,
            }
        };
        let opened = match opened {
            Ok(o) => o,
            Err(e) => {
                eprintln!("{input}: {e}");
                failed = true;
                continue;
            }
        };
        let rec = match opened.streamed() {
            Err(r) => r,
            Ok(set) => {
                // A set of pictures: stream them back into the file or folder.
                let out = output.clone().unwrap_or_else(|| dir.join(set.name()));
                if out.exists() && !a.has("force") {
                    eprintln!("{input}: {} already exists. Use --force to replace it, or -o to choose another name.", out.display());
                    failed = true;
                    continue;
                }
                let quiet = a.has("quiet") || a.has("json");
                let force = a.has("force");
                match with_progress(&format!("Recovering {}", set.name()), quiet, |p| set.restore(&out, force, Some(p))) {
                    Ok(folder) => {
                        if a.has("json") {
                            json.push(format!(
                                "{{\"picture\":{},\"output\":{},\"name\":{},\"from\":{},\"bytes\":{},\"sha256\":{},\"verified\":true,\"folder\":{}}}",
                                js(input),
                                js(&out.display().to_string()),
                                js(set.name()),
                                js(&set.describe()),
                                set.original(),
                                js(&dna::to_hex(&set.sha256())),
                                folder.map(|f| format!("{{\"files\":{},\"folders\":{},\"links\":{}}}", f.files, f.folders, f.links)).unwrap_or("null".into())
                            ));
                        } else {
                            println!("{}  →  {}", input, out.display());
                            println!(
                                "  recovered {} ({}) from {} · SHA-256 verified",
                                set.name(),
                                match &folder {
                                    Some(f) => format!("folder: {}", f.describe()),
                                    None => dna::human_size(set.original()),
                                },
                                set.describe()
                            );
                        }
                    }
                    Err(e) => {
                        eprintln!("{input}: {e}");
                        failed = true;
                    }
                }
                continue;
            }
        };
        let out = output.clone().unwrap_or_else(|| dir.join(&rec.name));
        if out.exists() && !a.has("force") {
            eprintln!("{input}: {} already exists. Use --force to replace it, or -o to choose another name.", out.display());
            failed = true;
            continue;
        }
        // A folder or app is rebuilt with everything inside it.
        let written = if rec.folder {
            crate::folderpack::restore(&rec.data, &out, a.has("force")).map(Some)
        } else {
            std::fs::write(&out, &rec.data).map(|_| None).map_err(|e| format!("couldn't write {}: {e}", out.display()))
        };
        let folder = match written {
            Ok(f) => f,
            Err(e) => {
                eprintln!("{input}: {e}");
                failed = true;
                continue;
            }
        };
        if a.has("json") {
            json.push(format!(
                "{{\"picture\":{},\"output\":{},\"name\":{},\"look\":{},\"scale\":{},\"bytes\":{},\"sha256\":{},\"verified\":true,\"folder\":{}}}",
                js(input),
                js(&out.display().to_string()),
                js(&rec.name),
                js(rec.mode.id()),
                rec.scale,
                rec.data.len(),
                js(&dna::to_hex(&rec.sha256)),
                folder.map(|f| format!("{{\"files\":{},\"folders\":{},\"links\":{}}}", f.files, f.folders, f.links)).unwrap_or("null".into())
            ));
        } else {
            println!("{}  →  {}", input, out.display());
            println!(
                "  recovered {} ({}) · {} look{}, {}{} · SHA-256 verified",
                rec.name,
                match &folder {
                    Some(f) => format!("folder: {}", f.describe()),
                    None => dna::human_size(rec.data.len() as u64),
                },
                rec.mode.label(),
                if rec.scale > 1 { format!(" at {}×", rec.scale) } else { String::new() },
                rec.method.label(),
                rec.encrypted.map(|c| format!(" · decrypted ({})", c.label())).unwrap_or_default()
            );
        }
    }
    if a.has("json") {
        println!("[{}]", json.join(","));
    }
    Ok(if failed { 2 } else { 0 })
}

/// A password from ZANBAQ_PASSWORD, or asked for (twice, when making one).
fn ask_password(new: bool) -> Result<zeroize::Zeroizing<String>, String> {
    let p = match std::env::var("ZANBAQ_PASSWORD") {
        Ok(p) => zeroize::Zeroizing::new(p),
        Err(_) => {
            if !std::io::stdin().is_terminal() {
                return Err("A password is needed: run this in a terminal, or set ZANBAQ_PASSWORD.".into());
            }
            let p = zeroize::Zeroizing::new(rpassword::prompt_password("Password: ").map_err(|e| e.to_string())?);
            if new {
                let q = zeroize::Zeroizing::new(rpassword::prompt_password("Repeat the password: ").map_err(|e| e.to_string())?);
                if *p != *q {
                    return Err("The passwords don't match.".into());
                }
            }
            p
        }
    };
    if new && p.chars().count() < 8 {
        return Err("Use a password of at least 8 characters (a few unrelated words work well).".into());
    }
    Ok(p)
}

/// What --encrypt, --password, --to and --cipher ask for.
fn seal_spec(a: &Args, s: &Settings) -> Result<Option<crate::seal::Spec>, String> {
    let to: Vec<String> = a.opts.get("to").cloned().unwrap_or_default();
    if !a.has("encrypt") && !a.has("password") && to.is_empty() && a.one("cipher").is_none() {
        return Ok(None);
    }
    let cipher = match a.one("cipher") {
        Some(c) => crate::seal::Cipher::from_name(c).ok_or(format!("Unknown --cipher \"{c}\". Use one of: {}.", crate::seal::Cipher::names()))?,
        None => s.seal_cipher,
    };
    let ring = crate::keys::Keyring::load();
    let mut recipients = Vec::new();
    for t in &to {
        let r = ring.find(t).ok_or(format!("No key called \"{t}\". See them with: zanbaq keys"))?;
        recipients.push(r.public);
    }
    let password = if a.has("password") || to.is_empty() { Some(ask_password(true)?) } else { None };
    Ok(Some(crate::seal::Spec { cipher, password, recipients }))
}

fn keys(a: &Args) -> Result<i32, String> {
    let mut ring = crate::keys::Keyring::load();
    let sub = a.pos.first().map(|s| s.as_str()).unwrap_or("list");
    let arg = |i: usize, what: &str| a.pos.get(i).cloned().ok_or(format!("Say which {what}. See: zanbaq help keys"));
    let find = |ring: &crate::keys::Keyring, w: &str| ring.find(w).ok_or(format!("No key called \"{w}\". See them with: zanbaq keys"));
    match sub {
        "list" | "ls" => {
            if a.has("json") {
                let list: Vec<String> = ring
                    .recipients()
                    .iter()
                    .map(|r| format!("{{\"name\":{},\"fingerprint\":{},\"mine\":{}}}", js(&r.name), js(&r.public.fingerprint()), r.mine))
                    .collect();
                println!("[{}]", list.join(","));
                return Ok(0);
            }
            println!("Your keys ({}):", ring.mine.len());
            for k in &ring.mine {
                println!("  {:<24} {}   made {}", k.name, k.public.fingerprint(), k.created);
            }
            println!("Contacts ({}):", ring.contacts.len());
            for c in &ring.contacts {
                println!("  {:<24} {}   added {}", c.name, c.public.fingerprint(), c.added);
            }
            if ring.mine.is_empty() {
                println!("Make a key with: zanbaq keys new \"My key\"");
            }
            Ok(0)
        }
        "new" | "create" => {
            let name = a.pos.get(1).cloned().unwrap_or_else(|| "My key".into());
            let k = ring.create(&name)?;
            println!("Made the key \"{}\" ({}).", k.name, k.public.fingerprint());
            println!("Share its public key with: zanbaq keys public \"{}\"", k.name);
            println!("Back it up with: zanbaq keys backup \"{}\" -o key-backup.txt", k.name);
            Ok(0)
        }
        "public" | "show" => {
            let r = find(&ring, &arg(1, "key")?)?;
            match a.one("output") {
                Some(o) => {
                    std::fs::write(o, format!("{}\n", r.public.to_text())).map_err(|e| e.to_string())?;
                    println!("Saved the public key of \"{}\" ({}) to {o}.", r.name, r.public.fingerprint());
                }
                None => println!("{}", r.public.to_text()),
            }
            Ok(0)
        }
        "add" | "import" => {
            let name = arg(1, "name")?;
            let key = arg(2, "public key (or file)")?;
            let text = if Path::new(&key).is_file() { std::fs::read_to_string(&key).map_err(|e| e.to_string())? } else { key };
            let added = ring.add_contact(&name, &text)?;
            println!("Added the contact \"{added}\".");
            Ok(0)
        }
        "forget" | "remove" | "delete" | "rm" => {
            let r = find(&ring, &arg(1, "key")?)?;
            let id = r.public.id();
            if r.mine {
                ring.remove_mine(&id)?;
                println!("Took your key \"{}\" off this computer. Dataprints encrypted only for it can't be opened here any more.", r.name);
            } else {
                ring.remove_contact(&id)?;
                println!("Took the contact \"{}\" off this computer.", r.name);
            }
            Ok(0)
        }
        "backup" | "export" => {
            let r = find(&ring, &arg(1, "key")?)?;
            let k = ring.mine.iter().find(|k| k.public.id() == r.public.id()).ok_or("Only your own keys can be backed up.")?;
            let out = a.one("output").ok_or("Say where to save it: -o FILE")?;
            let pw = ask_password(true)?;
            std::fs::write(out, k.backup(&pw)?).map_err(|e| e.to_string())?;
            println!("Saved a password-protected backup of \"{}\" to {out}.", k.name);
            Ok(0)
        }
        "restore" => {
            let file = arg(1, "backup file")?;
            let text = std::fs::read_to_string(&file).map_err(|e| format!("Couldn't read {file}: {e}"))?;
            let pw = ask_password(false)?;
            let name = ring.import_backup(&text, &pw)?;
            println!("Restored the key \"{name}\".");
            Ok(0)
        }
        other => Err(format!("Unknown keys command \"{other}\". See: zanbaq help keys")),
    }
}

fn label_text(l: &LabelOptions) -> String {
    let mut v = Vec::new();
    for (on, n) in [(l.name, "name"), (l.hash, "hash"), (l.time, "time"), (l.credit, "app")] {
        if on {
            v.push(n);
        }
    }
    if v.is_empty() {
        "none".into()
    } else {
        v.join(",")
    }
}

/// JSON string.
fn js(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn hashes_json(a: &Analysis) -> String {
    let items: Vec<String> = a.hashes.iter().map(|(al, d)| format!("{}:{}", js(al.label()), js(&dna::to_hex(d)))).collect();
    format!("{{{}}}", items.join(","))
}

/// Run `f` while showing a progress line on stderr (when it's a terminal).
fn with_progress<T: Send>(what: &str, quiet: bool, f: impl FnOnce(&Progress) -> T + Send) -> T {
    let progress = Progress::default();
    let show = !quiet && std::io::stderr().is_terminal();
    std::thread::scope(|s| {
        let p = &progress;
        let h = s.spawn(move || f(p));
        let mut shown = false;
        while !h.is_finished() {
            std::thread::sleep(Duration::from_millis(120));
            if show && p.total.load(Ordering::Relaxed) > 0 {
                eprint!("\r{what} {:>3.0}%", p.fraction() * 100.0);
                shown = true;
            }
        }
        if shown {
            eprint!("\r{}\r", " ".repeat(what.chars().count() + 6));
        }
        h.join().expect("worker thread")
    })
}

fn read(path: &Path, algos: &[Algo], quiet: bool) -> Result<Analysis, String> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string());
    with_progress(&format!("Reading {name}"), quiet, |p| dna::analyze(path, algos, p))
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn need(a: &Args, n: usize, cmd: &str) -> Result<(), String> {
    if a.pos.len() < n {
        Err(format!("Not enough items given.\n\n{}", help_for(cmd)))
    } else {
        Ok(())
    }
}

/// Run a command; returns the exit code.
pub fn run(raw: &[String]) -> i32 {
    let (cmd, rest) = match raw.first().map(|s| s.as_str()) {
        Some("-h") | Some("--help") | None => ("help", &raw[raw.len().min(1)..]),
        Some(c) => (c, &raw[1..]),
    };
    let result = parse(rest).and_then(|a| match cmd {
        "digitalprint" | "fp" | "export" => digitalprint(&a),
        "hash" => hash(&a),
        "info" => info(&a),
        "check" | "verify" => check(&a),
        "compare" => compare(&a),
        "algorithms" | "hashes" => algorithms(&a),
        "styles" => styles(&a),
        "encode" | "dataprint" | "pack" => encode(&a),
        "decode" | "recover" | "unpack" => decode(&a),
        "keys" => keys(&a),
        "config" => config(&a),
        "update" => update(&a),
        "version" | "-V" | "--version" => {
            println!("Zanbaq {VERSION}");
            println!("Copyright (C) 2026 Khalid Alkhaldi. License: PolyForm Noncommercial 1.0.0 (commercial use is prohibited).");
            println!("Provided as is, without any warranty. Source: https://github.com/khalidt/Zanbaq");
            Ok(0)
        }
        _ => {
            match a.pos.first() {
                Some(c) => println!("{}", help_for(c)),
                None => print!("{HELP}"),
            }
            Ok(0)
        }
    });
    match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{e}");
            2
        }
    }
}

fn digitalprint(a: &Args) -> Result<i32, String> {
    need(a, 1, "digitalprint")?;
    let s = Settings::load();
    let algo = algos_of(a, &s)?[0];
    let output = a.one("output").map(PathBuf::from);
    if output.is_some() && a.pos.len() > 1 {
        return Err("--output works with one item; use --out-dir for several.".into());
    }
    let format = match a.one("format") {
        Some(f) => Format::from_name(f).ok_or(format!("Unknown format \"{f}\". Use png or svg."))?,
        None => output.as_deref().and_then(Format::from_path).unwrap_or(s.format),
    };
    let size = match a.one("size") {
        Some(v) => size_of(v)?,
        None => s.size,
    };
    let label = if a.has("plain") {
        LabelOptions { name: false, hash: false, time: false, credit: false }
    } else if let Some(l) = a.one("label") {
        label_of(l)?
    } else {
        s.label
    };
    let background = match a.one("background") {
        Some(b) => background_of(b)?,
        None => s.backdrop,
    };
    let tone = match a.one("tone") {
        Some(t) => tone_of(t)?,
        None => s.tone,
    };
    let style = match a.one("style") {
        Some(v) => style_of(v)?,
        None => s.style,
    };
    let compact = if a.has("full-colour") {
        false
    } else {
        a.has("small-file") || s.compact
    };
    let opts = ExportOptions { format, size, label, background, tone, style, compact };
    let dir = PathBuf::from(a.one("out-dir").unwrap_or("."));
    if a.one("out-dir").is_some() {
        std::fs::create_dir_all(&dir).map_err(|e| format!("Can't make folder {}: {e}", dir.display()))?;
    }
    let quiet = a.has("quiet") || a.has("json");
    let mut json = Vec::new();
    let mut failed = false;
    for input in &a.pos {
        let path = PathBuf::from(input);
        let analysis = match read(&path, &[algo], quiet) {
            Ok(x) => x,
            Err(e) => {
                eprintln!("{e}");
                failed = true;
                continue;
            }
        };
        let out = match &output {
            Some(o) if o.extension().is_none() => o.with_extension(format.ext()),
            Some(o) => o.clone(),
            None => dir.join(format!("{}.dna.{}", analysis.name, format.ext())),
        };
        let what = format!("Drawing {}", out.display());
        let saved = with_progress(&what, quiet || format == Format::Svg, |p| export::export(&out, &analysis, None, &opts, Some(p)));
        match saved {
            Ok((w, h)) => {
                if a.has("json") {
                    json.push(format!(
                        "{{\"input\":{},\"output\":{},\"format\":{},\"width\":{w},\"height\":{h},\"name\":{},\"kind\":{},\"bytes\":{},\"algorithm\":{},\"hash\":{},\"dna\":{}}}",
                        js(input),
                        js(&out.display().to_string()),
                        js(format.ext()),
                        js(&analysis.name),
                        js(analysis.kind.label()),
                        analysis.size,
                        js(analysis.algo.label()),
                        js(&analysis.hex()),
                        js(&analysis.sequence())
                    ));
                } else {
                    println!("{}  {}  ({})", analysis.hex(), analysis.name, analysis.algo.label());
                    let bytes = std::fs::metadata(&out).map(|m| crate::dna::human_size(m.len())).unwrap_or_default();
                    let small = if format == Format::Png && opts.compact { ", 256 colours" } else { "" };
                    println!(
                        "  saved {}  ({}, {w}×{h}, {bytes}{small}, style: {}, label: {}, background: {}, {})",
                        out.display(),
                        format.ext().to_uppercase(),
                        style.label(),
                        label_text(&label),
                        background.label(),
                        tone.label()
                    );
                }
            }
            Err(e) => {
                eprintln!("{}: couldn't save {}: {e}", input, out.display());
                failed = true;
            }
        }
    }
    if a.has("json") {
        println!("[{}]", json.join(","));
    }
    Ok(if failed { 2 } else { 0 })
}

fn hash(a: &Args) -> Result<i32, String> {
    need(a, 1, "hash")?;
    let s = Settings::load();
    let algos = algos_of(a, &s)?;
    let quiet = a.has("quiet") || a.has("json");
    let mut json = Vec::new();
    let mut failed = false;
    for input in &a.pos {
        match read(Path::new(input), &algos, quiet) {
            Ok(x) => {
                if a.has("json") {
                    json.push(format!("{{\"input\":{},\"hashes\":{}}}", js(input), hashes_json(&x)));
                } else {
                    for al in &algos {
                        let h = x.hash_of(*al).map(dna::to_hex).unwrap_or_default();
                        if algos.len() == 1 {
                            println!("{h}  {input}");
                        } else {
                            println!("{:<12} {h}  {input}", al.label());
                        }
                    }
                }
            }
            Err(e) => {
                eprintln!("{e}");
                failed = true;
            }
        }
    }
    if a.has("json") {
        println!("[{}]", json.join(","));
    }
    Ok(if failed { 2 } else { 0 })
}

fn info(a: &Args) -> Result<i32, String> {
    need(a, 1, "info")?;
    let s = Settings::load();
    let mut algos = algos_of(a, &Settings { default_algo: s.default_algo, ..s.clone() })?;
    if a.has("all") {
        // Draw from the chosen/default hash, list them all.
        let main = a.one("hash").and_then(Algo::from_label).unwrap_or(s.default_algo);
        algos.retain(|x| *x != main);
        algos.insert(0, main);
    }
    let quiet = a.has("quiet") || a.has("json");
    let mut json = Vec::new();
    let mut failed = false;
    for input in &a.pos {
        match read(Path::new(input), &algos, quiet) {
            Ok(x) => {
                if a.has("json") {
                    json.push(format!(
                        "{{\"input\":{},\"name\":{},\"kind\":{},\"bytes\":{},\"files\":{},\"entropy\":{:.4},\"algorithm\":{},\"hash\":{},\"dna\":{},\"hashes\":{}}}",
                        js(input),
                        js(&x.name),
                        js(x.kind.label()),
                        x.size,
                        x.files,
                        x.entropy,
                        js(x.algo.label()),
                        js(&x.hex()),
                        js(&x.sequence()),
                        hashes_json(&x)
                    ));
                    continue;
                }
                println!("{}", x.name);
                println!("  Type       {}", x.kind.label());
                println!("  Path       {}", x.path.display());
                println!("  Size       {}", dna::human_size(x.size));
                if x.kind != dna::Kind::File {
                    println!("  Files      {}", x.files);
                }
                println!("  Entropy    {:.2} bits/byte", x.entropy);
                println!("  {:<10} {}", x.algo.label(), x.hex());
                if let Some(w) = x.algo.warning() {
                    println!("             note: {w}");
                }
                println!("  DNA        {} bases", x.digest.len() * 4);
                for chunk in x.sequence().as_bytes().chunks(64) {
                    println!("             {}", String::from_utf8_lossy(chunk));
                }
                if x.hashes.len() > 1 {
                    println!("  All hashes");
                    for (al, d) in &x.hashes {
                        println!("    {:<12} {}", al.label(), dna::to_hex(d));
                    }
                }
                println!();
            }
            Err(e) => {
                eprintln!("{e}");
                failed = true;
            }
        }
    }
    if a.has("json") {
        println!("[{}]", json.join(","));
    }
    Ok(if failed { 2 } else { 0 })
}

fn check(a: &Args) -> Result<i32, String> {
    need(a, 1, "check")?;
    let pic = Path::new(&a.pos[0]);
    let l = export::load_digitalprint(pic).map_err(|e| format!("{}: {e}", pic.display()))?;
    let Some(hash) = l.hash.clone() else {
        if a.has("json") {
            println!("{{\"picture\":{},\"dna\":false}}", js(&a.pos[0]));
        } else {
            println!("{} has no Zanbaq data inside, so it can't be checked.", pic.display());
        }
        return Ok(2);
    };
    let candidates = l.candidates();
    let stored = l.algo.is_some();
    let quiet = a.has("quiet") || a.has("json");
    let mut verdict: Option<(bool, Option<Algo>, String)> = None;
    if let Some(target) = a.pos.get(1) {
        let x = read(Path::new(target), &candidates, quiet)?;
        let found = candidates.iter().copied().find(|al| x.hash_of(*al) == Some(hash.as_slice()));
        verdict = Some((found.is_some(), found, x.name.clone()));
    }
    let algo_text = match (&l.algo, &verdict) {
        (Some(al), _) => format!("{} (stored in the picture)", al.label()),
        (None, Some((_, Some(al), _))) => format!("{} (detected by checking)", al.label()),
        _ => format!("one of {}", candidates.iter().map(|x| x.label()).collect::<Vec<_>>().join(", ")),
    };
    if a.has("json") {
        let detected = l.algo.or(verdict.as_ref().and_then(|v| v.1));
        println!(
            "{{\"picture\":{},\"dna\":true,\"name\":{},\"algorithm\":{},\"algorithm_stored\":{stored},\"candidates\":[{}],\"hash\":{},\"saved\":{},\"version\":{},\"match\":{}}}",
            js(&a.pos[0]),
            l.name.as_deref().map(js).unwrap_or("null".into()),
            detected.map(|x| js(x.label())).unwrap_or("null".into()),
            candidates.iter().map(|x| js(x.label())).collect::<Vec<_>>().join(","),
            js(&dna::to_hex(&hash)),
            l.created.as_deref().map(js).unwrap_or("null".into()),
            l.version.as_deref().map(js).unwrap_or("null".into()),
            verdict.as_ref().map(|v| v.0.to_string()).unwrap_or("null".into())
        );
    } else {
        println!("Saved Fileprint    {}", pic.display());
        if let Some(n) = &l.name {
            println!("  Made from        {n}");
        }
        println!("  Hash type        {algo_text}");
        println!("  Hash             {}", dna::to_hex(&hash));
        if let Some(c) = &l.created {
            println!("  Saved            {c}");
        }
        if let Some(v) = &l.version {
            println!("  Made with        Zanbaq v{v}");
        }
        println!("  Picture          {}×{}", l.width, l.height);
        match &verdict {
            Some((true, al, name)) => println!("MATCH: {name} is the item this Digitalprint was made from ({}).", al.map(|x| x.label()).unwrap_or("")),
            Some((false, _, name)) => println!("NO MATCH: {name} doesn't have the content this Digitalprint was made from."),
            None => {}
        }
    }
    Ok(match verdict {
        Some((true, ..)) | None => 0,
        Some((false, ..)) => 1,
    })
}

fn compare(a: &Args) -> Result<i32, String> {
    need(a, 2, "compare")?;
    let s = Settings::load();
    let algo = algos_of(a, &s)?[0];
    let quiet = a.has("quiet") || a.has("json");
    let x = read(Path::new(&a.pos[0]), &[algo], quiet)?;
    let y = read(Path::new(&a.pos[1]), &[algo], quiet)?;
    let diff = dna::bases_of(&x.digest).iter().zip(dna::bases_of(&y.digest).iter()).filter(|(p, q)| p != q).count();
    let total = x.digest.len() * 4;
    let same = x.digest == y.digest;
    if a.has("json") {
        println!(
            "{{\"a\":{},\"b\":{},\"algorithm\":{},\"hash_a\":{},\"hash_b\":{},\"identical\":{same},\"bases_different\":{diff},\"bases_total\":{total}}}",
            js(&a.pos[0]),
            js(&a.pos[1]),
            js(algo.label()),
            js(&x.hex()),
            js(&y.hex())
        );
    } else {
        println!("{}  {}", x.hex(), a.pos[0]);
        println!("{}  {}", y.hex(), a.pos[1]);
        if same {
            println!("IDENTICAL: same content ({}).", algo.label());
        } else {
            println!("DIFFERENT: {diff} of {total} DNA bases differ ({}).", algo.label());
        }
    }
    Ok(if same { 0 } else { 1 })
}

fn algorithms(a: &Args) -> Result<i32, String> {
    let s = Settings::load();
    if a.has("json") {
        let items: Vec<String> = Algo::ALL
            .iter()
            .map(|al| {
                format!(
                    "{{\"name\":{},\"bits\":{},\"family\":{},\"default\":{},\"secure\":{}}}",
                    js(al.label()),
                    al.bits(),
                    js(al.family()),
                    *al == s.default_algo,
                    al.warning().is_none()
                )
            })
            .collect();
        println!("[{}]", items.join(","));
        return Ok(0);
    }
    println!("{:<13} {:>5}  {:<7} NOTE", "HASH", "BITS", "FAMILY");
    for al in Algo::ALL {
        let mut note = String::new();
        if al == s.default_algo {
            note.push_str("default  ");
        }
        if al.warning().is_some() {
            note.push_str("older, less secure");
        }
        println!("{:<13} {:>5}  {:<7} {}", al.label(), al.bits(), al.family(), note.trim_end());
    }
    Ok(0)
}

fn update(a: &Args) -> Result<i32, String> {
    println!("Zanbaq {VERSION}: looking for a newer version…");
    let Some(rel) = crate::update::check()? else {
        println!("You have the latest version.");
        return Ok(0);
    };
    println!("Version {} is available: {}", rel.version, rel.page);
    if a.has("check-only") {
        return Ok(0);
    }
    if rel.program.is_none() {
        return Err("This release has no ready-made download for this computer. Get it from the release page.".into());
    }
    println!("Downloading and checking it…");
    let path = crate::update::install(&rel)?;
    println!("Installed version {} at {}. Start Zanbaq again to use it.", rel.version, path.display());
    Ok(0)
}

fn config(a: &Args) -> Result<i32, String> {
    let mut s = if a.has("reset") { Settings::default() } else { Settings::load() };
    let mut changed = a.has("reset");
    if let Some(h) = a.one("default-hash") {
        s.default_algo = algo_of(h)?;
        changed = true;
    }
    if let Some(l) = a.one("label") {
        s.label = label_of(l)?;
        changed = true;
    }
    if let Some(f) = a.one("format") {
        s.format = Format::from_name(f).ok_or(format!("Unknown format \"{f}\". Use png or svg."))?;
        changed = true;
    }
    if let Some(v) = a.one("size") {
        s.size = size_of(v)?;
        changed = true;
    }
    if let Some(v) = a.one("background") {
        s.backdrop = background_of(v)?;
        changed = true;
    }
    if let Some(v) = a.one("tone") {
        s.tone = tone_of(v)?;
        changed = true;
    }
    if let Some(v) = a.one("mode") {
        s.file_mode = mode_of(v)?;
        changed = true;
    }
    if let Some(v) = a.one("file-deep-look") {
        s.deep_look = crate::dataprint_deep::DeepLook::from_name(v).ok_or(format!("Unknown --file-deep-look \"{v}\". Use sharp, light or data."))?;
        changed = true;
    }
    if let Some(v) = a.one("file-big") {
        s.big_split = match v.to_ascii_lowercase().as_str() {
            "split" | "set" => true,
            "one" | "deep" => false,
            _ => return Err(format!("Unknown --file-big \"{v}\". Use one or split.")),
        };
        changed = true;
    }
    if let Some(v) = a.one("file-pack") {
        s.file_pack = pack_of(v)?;
        changed = true;
    }
    if let Some(v) = a.one("file-scale") {
        s.file_scale = scale_of(v)?;
        changed = true;
    }
    if let Some(v) = a.one("style") {
        s.style = style_of(v)?;
        changed = true;
    }
    if changed {
        s.save();
    }
    if a.has("json") {
        println!(
            "{{\"default_hash\":{},\"label\":{},\"format\":{},\"size\":{},\"background\":{},\"tone\":{},\"dataprint\":{},\"dataprint_scale\":{},\"dataprint_packing\":{},\"style\":{},\"file\":{}}}",
            js(s.default_algo.label()),
            js(&label_text(&s.label)),
            js(s.format.ext()),
            s.size,
            js(s.backdrop.id()),
            js(s.tone.id()),
            js(s.file_mode.id()),
            s.file_scale,
            js(s.file_pack.id()),
            js(s.style.id()),
            Settings::location().map(|p| js(&p.display().to_string())).unwrap_or("null".into())
        );
    } else {
        if changed {
            println!("Settings saved.");
        }
        println!("Default hash   {}", s.default_algo.label());
        println!("Label          {}", label_text(&s.label));
        println!("Format         {}", s.format.ext());
        println!("Size           {}", s.size);
        println!("Background     {}", s.backdrop.label());
        println!("Colour         {}", s.tone.label());
        println!("Dataprint look  {}", s.file_mode.label());
        println!("Dataprint scale {}×", s.file_scale);
        println!("Dataprint pack  {}", s.file_pack.label());
        println!("Style          {}", s.style.label());
        if let Some(p) = Settings::location() {
            println!("Stored in      {}", p.display());
        }
        println!("Zanbaq v{VERSION}");
    }
    Ok(0)
}
