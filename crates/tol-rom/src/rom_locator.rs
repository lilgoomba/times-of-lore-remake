//! Find the user's ROM without a path argument.
//!
//! Search order:
//! 1. the `TOL_ROM` environment variable (a file, or a folder containing one)
//! 2. `$XDG_DATA_HOME/times-of-lore-remake/` (default
//!    `~/.local/share/times-of-lore-remake/`)
//! 3. the folder holding the executable (or the AppImage, via `$APPIMAGE`)
//! 4. the current folder
//!
//! In a folder, `Times of Lore (USA).nes` is tried first, then any `*.nes`
//! file whose PRG-ROM matches the known USA dump, then any other `*.nes`.

use crate::ines::Rom;
use crate::verify::{identify, Verification};
use std::path::{Path, PathBuf};

pub const APP_DIR_NAME: &str = "times-of-lore-remake";
pub const PREFERRED_NAME: &str = "Times of Lore (USA).nes";

/// Data directory for this app (`$XDG_DATA_HOME/times-of-lore-remake`).
pub fn data_dir() -> Option<PathBuf> {
    if let Some(x) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(x).join(APP_DIR_NAME));
    }
    std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(|h| PathBuf::from(h).join(".local/share").join(APP_DIR_NAME))
}

/// Folders searched when no ROM path is given, in order.
pub fn search_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(d) = data_dir() {
        dirs.push(d);
    }
    if let Some(app) = std::env::var_os("APPIMAGE").filter(|v| !v.is_empty()) {
        if let Some(p) = Path::new(&app).parent() {
            dirs.push(p.to_path_buf());
        }
    }
    // Inside a mounted AppImage the executable lives in the read-only
    // mount; the AppImage's own folder was added above instead.
    let in_appimage = std::env::var_os("APPIMAGE").is_some_and(|v| !v.is_empty());
    if !in_appimage {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(p) = exe.parent() {
                dirs.push(p.to_path_buf());
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        dirs.push(cwd);
    }
    dirs.dedup();
    dirs
}

fn is_nes(p: &Path) -> bool {
    p.extension()
        .map(|e| e.eq_ignore_ascii_case("nes"))
        .unwrap_or(false)
}

fn candidates_in(dir: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    let preferred = dir.join(PREFERRED_NAME);
    if preferred.is_file() {
        v.push(preferred);
    }
    if let Ok(rd) = std::fs::read_dir(dir) {
        let mut rest: Vec<PathBuf> = rd
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.is_file() && is_nes(p) && !v.contains(p))
            .collect();
        rest.sort();
        // Known dumps first.
        let (known, other): (Vec<_>, Vec<_>) = rest
            .into_iter()
            .partition(|p| matches!(Rom::load(p), Ok(Ok(r)) if identify(&r) == Verification::Known(&crate::verify::TOL_USA)));
        v.extend(known);
        v.extend(other);
    }
    v
}

/// Result of a search: the ROM path if found, and where we looked.
#[derive(Debug, Clone)]
pub struct Search {
    pub found: Option<PathBuf>,
    pub searched: Vec<PathBuf>,
}

/// Locate a ROM. `explicit` is a path given on the command line.
pub fn locate(explicit: Option<&Path>) -> Search {
    if let Some(p) = explicit {
        if p.is_dir() {
            return Search {
                found: candidates_in(p).into_iter().next(),
                searched: vec![p.to_path_buf()],
            };
        }
        return Search {
            found: Some(p.to_path_buf()),
            searched: vec![p.to_path_buf()],
        };
    }
    let mut searched = Vec::new();
    if let Some(env) = std::env::var_os("TOL_ROM").filter(|v| !v.is_empty()) {
        let p = PathBuf::from(env);
        if p.is_dir() {
            searched.push(p.clone());
            if let Some(f) = candidates_in(&p).into_iter().next() {
                return Search {
                    found: Some(f),
                    searched,
                };
            }
        } else {
            return Search {
                found: Some(p.clone()),
                searched: vec![p],
            };
        }
    }
    for d in search_dirs() {
        searched.push(d.clone());
        if let Some(f) = candidates_in(&d).into_iter().next() {
            return Search {
                found: Some(f),
                searched,
            };
        }
    }
    Search {
        found: None,
        searched,
    }
}
