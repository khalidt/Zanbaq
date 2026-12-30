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

//! Folder archives for Dataprint: a folder or app bundle turned into one
//! stream of bytes, and back.
//!
//! Everything needed to rebuild the folder exactly is kept: every file's
//! bytes, every sub-folder (empty ones too), symbolic links (app bundles and
//! frameworks rely on them), permission bits (so programs inside apps stay
//! runnable) and modification times. Entries are sorted, so the same folder
//! always gives the same archive.
//!
//! Layout: "DDAR1\n", entry count (u32), then per entry:
//! kind (u8: 0 folder, 1 file, 2 link), mode (u32), mtime seconds (i64),
//! path (u16 length + UTF-8 bytes, '/'-separated, relative), then for a file
//! its size (u64) and bytes, for a link its target (u16 length + bytes).
//!
//! Restoring is careful: paths can't climb out of the destination ("..",
//! absolute paths), nothing is written through a link, links are made last,
//! and existing folders are never overwritten unless asked.

use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

pub const MAGIC: &[u8; 6] = b"DDAR1\n";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub files: u64,
    pub folders: u64,
    pub links: u64,
    /// Sockets, pipes and devices, which can't be stored.
    pub skipped: u64,
    /// Bytes of file contents.
    pub bytes: u64,
}

impl Summary {
    pub fn describe(&self) -> String {
        let mut s = format!(
            "{} file{}, {} folder{}",
            self.files,
            if self.files == 1 { "" } else { "s" },
            self.folders,
            if self.folders == 1 { "" } else { "s" }
        );
        if self.links > 0 {
            s.push_str(&format!(", {} link{}", self.links, if self.links == 1 { "" } else { "s" }));
        }
        if self.skipped > 0 {
            s.push_str(&format!(" ({} special item{} skipped)", self.skipped, if self.skipped == 1 { "" } else { "s" }));
        }
        s
    }
}

#[cfg(unix)]
fn mode_of(meta: &std::fs::Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o7777
}

#[cfg(not(unix))]
fn mode_of(meta: &std::fs::Metadata) -> u32 {
    if meta.is_dir() {
        0o755
    } else if meta.permissions().readonly() {
        0o444
    } else {
        0o644
    }
}

#[cfg(unix)]
fn name_bytes(name: &std::ffi::OsStr) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    name.as_bytes().to_vec()
}

#[cfg(not(unix))]
fn name_bytes(name: &std::ffi::OsStr) -> Vec<u8> {
    name.to_string_lossy().into_owned().into_bytes()
}

fn mtime(meta: &std::fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// One thing found inside the folder.
struct Item {
    kind: u8,
    mode: u32,
    mtime: i64,
    rel: Vec<u8>,
    path: PathBuf,
    size: u64,
    target: Vec<u8>,
}

/// A folder walked and ready to be written as an archive: names, sizes and
/// links are known, file contents are read only while writing.
pub struct Plan {
    items: Vec<Item>,
    pub summary: Summary,
}

impl Plan {
    /// Walk a folder (or app bundle), in sorted order.
    pub fn new(root: &Path) -> Result<Plan, String> {
        let mut items = Vec::new();
        let mut sum = Summary::default();
        let mut stack: Vec<(PathBuf, Vec<u8>)> = vec![(root.to_path_buf(), Vec::new())];
        while let Some((dir, rel)) = stack.pop() {
            let mut entries: Vec<(Vec<u8>, std::fs::DirEntry)> = std::fs::read_dir(&dir)
                .map_err(|e| format!("Couldn't open the folder {}: {e}", dir.display()))?
                .filter_map(|e| e.ok())
                .map(|e| (name_bytes(&e.file_name()), e))
                .collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            let mut subdirs = Vec::new();
            for (name, entry) in entries {
                let path = entry.path();
                let meta = std::fs::symlink_metadata(&path).map_err(|e| format!("Couldn't read {}: {e}", path.display()))?;
                let mut rel_path = rel.clone();
                if !rel_path.is_empty() {
                    rel_path.push(b'/');
                }
                rel_path.extend_from_slice(&name);
                if rel_path.len() > u16::MAX as usize {
                    return Err("A path inside the folder is too long to store.".into());
                }
                let ft = meta.file_type();
                let kind = if ft.is_symlink() {
                    2u8
                } else if ft.is_dir() {
                    0
                } else if ft.is_file() {
                    1
                } else {
                    sum.skipped += 1;
                    continue;
                };
                let mut item = Item {
                    kind,
                    mode: mode_of(&meta),
                    // A link's own time can't be set portably, so it isn't kept.
                    mtime: if kind == 2 { 0 } else { mtime(&meta) },
                    rel: rel_path.clone(),
                    path: path.clone(),
                    size: 0,
                    target: Vec::new(),
                };
                match kind {
                    0 => {
                        sum.folders += 1;
                        subdirs.push((path, rel_path));
                    }
                    1 => {
                        item.size = meta.len();
                        sum.files += 1;
                        sum.bytes += meta.len();
                    }
                    _ => {
                        let target = std::fs::read_link(&path).map_err(|e| format!("Couldn't read the link {}: {e}", path.display()))?;
                        item.target = name_bytes(target.as_os_str());
                        if item.target.len() > u16::MAX as usize {
                            return Err("A link inside the folder is too long to store.".into());
                        }
                        sum.links += 1;
                    }
                }
                items.push(item);
            }
            // Depth-first in sorted order: push in reverse so the first is next.
            stack.extend(subdirs.into_iter().rev());
        }
        Ok(Plan { items, summary: sum })
    }

    /// Size of the archive this plan writes.
    pub fn archive_len(&self) -> u64 {
        let mut n = MAGIC.len() as u64 + 4;
        for it in &self.items {
            n += 1 + 4 + 8 + 2 + it.rel.len() as u64;
            n += match it.kind {
                1 => 8 + it.size,
                2 => 2 + it.target.len() as u64,
                _ => 0,
            };
        }
        n
    }

    /// Write the archive, reading each file as it goes.
    pub fn write_to(&self, w: &mut impl Write) -> Result<(), String> {
        let io = |e: std::io::Error| e.to_string();
        let count = u32::try_from(self.items.len()).map_err(|_| "This folder holds too many items.".to_string())?;
        w.write_all(MAGIC).map_err(io)?;
        w.write_all(&count.to_le_bytes()).map_err(io)?;
        for it in &self.items {
            let mut head = Vec::with_capacity(16 + it.rel.len());
            head.push(it.kind);
            head.extend_from_slice(&it.mode.to_le_bytes());
            head.extend_from_slice(&it.mtime.to_le_bytes());
            head.extend_from_slice(&(it.rel.len() as u16).to_le_bytes());
            head.extend_from_slice(&it.rel);
            match it.kind {
                1 => head.extend_from_slice(&it.size.to_le_bytes()),
                2 => {
                    head.extend_from_slice(&(it.target.len() as u16).to_le_bytes());
                    head.extend_from_slice(&it.target);
                }
                _ => {}
            }
            w.write_all(&head).map_err(io)?;
            if it.kind == 1 {
                let f = std::fs::File::open(&it.path).map_err(|e| format!("Couldn't read {}: {e}", it.path.display()))?;
                let copied = std::io::copy(&mut f.take(it.size), w).map_err(|e| format!("Couldn't read {}: {e}", it.path.display()))?;
                if copied != it.size {
                    return Err(format!("{} changed while it was being read; try again.", it.path.display()));
                }
            }
        }
        Ok(())
    }
}

/// Pack a folder (or app bundle) into one archive in memory.
#[cfg_attr(not(test), allow(dead_code))]
pub fn archive(root: &Path) -> Result<(Vec<u8>, Summary), String> {
    let plan = Plan::new(root)?;
    let mut out = Vec::with_capacity(plan.archive_len() as usize);
    plan.write_to(&mut out)?;
    Ok((out, plan.summary))
}

pub fn is_archive(data: &[u8]) -> bool {
    data.starts_with(MAGIC)
}

/// A relative path from the archive, refused if it could escape.
fn safe_rel(path: &[u8]) -> Result<PathBuf, String> {
    let text = String::from_utf8_lossy(path);
    let mut out = PathBuf::new();
    for part in text.split('/') {
        let p = Path::new(part);
        match p.components().next() {
            Some(Component::Normal(_)) if p.components().count() == 1 && !part.contains('\\') => out.push(part),
            _ => return Err(format!("The folder inside the picture has an unsafe path ({text}), so it was refused.")),
        }
    }
    if out.as_os_str().is_empty() {
        return Err("The folder inside the picture has an empty path.".into());
    }
    Ok(out)
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
}

#[cfg(not(unix))]
fn set_mode(path: &Path, mode: u32) {
    if mode & 0o222 == 0 {
        if let Ok(meta) = std::fs::metadata(path) {
            let mut p = meta.permissions();
            p.set_readonly(true);
            let _ = std::fs::set_permissions(path, p);
        }
    }
}

fn set_time(path: &Path, secs: i64) {
    if secs <= 0 {
        return;
    }
    let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs as u64);
    if let Ok(f) = std::fs::File::options().write(true).open(path).or_else(|_| std::fs::File::open(path)) {
        let _ = f.set_modified(t);
    }
}

/// Rebuild the folder at `dest` from an archive in memory.
pub fn restore(data: &[u8], dest: &Path, merge: bool) -> Result<Summary, String> {
    restore_from(&mut &data[..], dest, merge)
}

/// Is any folder between `dest` and `path` a link? (Never write through one.)
fn through_link(dest: &Path, rel: &Path) -> bool {
    let mut at = dest.to_path_buf();
    let parts: Vec<_> = rel.components().collect();
    for c in &parts[..parts.len().saturating_sub(1)] {
        at.push(c);
        if std::fs::symlink_metadata(&at).map(|m| m.file_type().is_symlink()).unwrap_or(false) {
            return true;
        }
    }
    false
}

/// Rebuild the folder at `dest` (which must not exist unless `merge`),
/// reading the archive as a stream, so folders of any size work. If it fails
/// part-way, a folder this call created is removed again.
pub fn restore_from(r: &mut impl Read, dest: &Path, merge: bool) -> Result<Summary, String> {
    if dest.exists() && !merge {
        return Err(format!("{} already exists.", dest.display()));
    }
    let fresh = !dest.exists();
    std::fs::create_dir_all(dest).map_err(|e| format!("Couldn't make {}: {e}", dest.display()))?;
    let result = restore_inner(r, dest, merge);
    if result.is_err() && fresh {
        let _ = std::fs::remove_dir_all(dest);
    }
    result
}

fn read_n(r: &mut impl Read, n: usize) -> Result<Vec<u8>, String> {
    let mut b = vec![0u8; n];
    r.read_exact(&mut b).map_err(|_| "The folder inside the picture is damaged.".to_string())?;
    Ok(b)
}

fn restore_inner(r: &mut impl Read, dest: &Path, merge: bool) -> Result<Summary, String> {
    let bad = || "The folder inside the picture is damaged.".to_string();
    if read_n(r, MAGIC.len())? != MAGIC {
        return Err(bad());
    }
    let count = u32::from_le_bytes(read_n(r, 4)?.try_into().unwrap());
    let mut sum = Summary::default();
    let mut links: Vec<(PathBuf, Vec<u8>)> = Vec::new();
    let mut dirs: Vec<(PathBuf, u32, i64)> = Vec::new();
    for _ in 0..count {
        let head = read_n(r, 15)?;
        let kind = head[0];
        let mode = u32::from_le_bytes(head[1..5].try_into().unwrap());
        let mtime = i64::from_le_bytes(head[5..13].try_into().unwrap());
        let plen = u16::from_le_bytes(head[13..15].try_into().unwrap()) as usize;
        let rel = safe_rel(&read_n(r, plen)?)?;
        if through_link(dest, &rel) {
            return Err(format!("The folder inside the picture would write through a link ({}), so it was refused.", rel.display()));
        }
        let path = dest.join(&rel);
        match kind {
            0 => {
                std::fs::create_dir_all(&path).map_err(|e| format!("Couldn't make {}: {e}", path.display()))?;
                dirs.push((path, mode, mtime));
                sum.folders += 1;
            }
            1 => {
                let size = u64::from_le_bytes(read_n(r, 8)?.try_into().unwrap());
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| format!("Couldn't make {}: {e}", parent.display()))?;
                }
                if std::fs::symlink_metadata(&path).map(|m| m.file_type().is_symlink()).unwrap_or(false) {
                    return Err(format!("{} is a link; it wasn't replaced.", path.display()));
                }
                let mut f = std::fs::File::create(&path).map_err(|e| format!("Couldn't write {}: {e}", path.display()))?;
                let copied = std::io::copy(&mut (&mut *r).take(size), &mut f).map_err(|e| format!("Couldn't write {}: {e}", path.display()))?;
                drop(f);
                if copied != size {
                    return Err(bad());
                }
                set_time(&path, mtime);
                set_mode(&path, mode);
                sum.files += 1;
                sum.bytes += size;
            }
            2 => {
                let n = u16::from_le_bytes(read_n(r, 2)?.try_into().unwrap()) as usize;
                links.push((rel, read_n(r, n)?));
            }
            _ => return Err(bad()),
        }
    }
    // Nothing may follow the last entry.
    let mut extra = [0u8; 1];
    if r.read(&mut extra).map_err(|_| bad())? != 0 {
        return Err(bad());
    }
    // Links last, so no file was written through one.
    for (rel, target) in links {
        if through_link(dest, &rel) {
            return Err(format!("The folder inside the picture would make a link through a link ({}), so it was refused.", rel.display()));
        }
        let path = dest.join(&rel);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let target = String::from_utf8_lossy(&target).into_owned();
        #[cfg(unix)]
        {
            if merge && std::fs::symlink_metadata(&path).map(|m| m.file_type().is_symlink()).unwrap_or(false) {
                let _ = std::fs::remove_file(&path);
            }
            std::os::unix::fs::symlink(&target, &path).map_err(|err| format!("Couldn't make the link {}: {err}", path.display()))?;
            sum.links += 1;
        }
        #[cfg(not(unix))]
        {
            // Links need special rights on Windows: keep the target as a note.
            let _ = std::fs::write(path.with_extension("link.txt"), &target);
            sum.skipped += 1;
        }
    }
    // Folder permissions and times, deepest first.
    for (path, mode, mtime) in dirs.iter().rev() {
        set_time(path, *mtime);
        set_mode(path, *mode);
    }
    let _ = merge;
    Ok(sum)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_round_trip() {
        let base = std::env::temp_dir().join(format!("zanbaq-folder-test-{}", std::process::id()));
        let src = base.join("My App.app");
        std::fs::create_dir_all(src.join("Contents/MacOS")).unwrap();
        std::fs::create_dir_all(src.join("Contents/Empty")).unwrap();
        std::fs::write(src.join("Contents/Info.plist"), b"<plist>hello</plist>").unwrap();
        std::fs::write(src.join("Contents/MacOS/run"), vec![7u8; 5000]).unwrap();
        #[cfg(unix)]
        {
            set_mode(&src.join("Contents/MacOS/run"), 0o755);
            std::os::unix::fs::symlink("MacOS/run", src.join("Contents/Current")).unwrap();
        }
        let (arc, sum) = archive(&src).unwrap();
        assert_eq!(sum.files, 2);
        assert_eq!(sum.folders, 3);
        let (arc2, _) = archive(&src).unwrap();
        assert_eq!(arc, arc2, "archives must be deterministic");
        let out = base.join("restored");
        restore(&arc, &out, false).unwrap();
        let (arc3, _) = archive(&out).unwrap();
        assert_eq!(arc, arc3, "restored folder must archive identically");
        assert!(restore(&arc, &out, false).is_err(), "won't overwrite");
        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn unsafe_paths_refused() {
        for p in ["../evil", "/etc/passwd", "a/../../b", "", "a//b"] {
            assert!(safe_rel(p.as_bytes()).is_err(), "{p}");
        }
        assert!(safe_rel(b"a/b c/d.txt").is_ok());
    }
}
