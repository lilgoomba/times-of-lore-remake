//! Portable mode: everything the game writes lives beside the program.
//!
//! The Windows portable ZIP ships a `portable.txt` marker next to
//! `tol.exe` (`--portable` does the same for one run), as the Ultima
//! engines' portable builds do. With it, the settings are
//! `<program folder>\settings.ini` and the saved games are in
//! `<program folder>\saves`. Nothing depends on the current folder, and
//! without the marker every path is the usual one. The Amiga files are
//! only ever read.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The marker file that turns portable mode on beside the program.
pub const MARKER: &str = "portable.txt";

static ROOT: OnceLock<Option<PathBuf>> = OnceLock::new();

/// Portable mode for a program in `exe_dir`: on when `forced`
/// (`--portable`) or when the marker sits beside the program.
pub fn detect(exe_dir: Option<&Path>, forced: bool) -> Option<PathBuf> {
    let root = exe_dir?;
    (forced || root.join(MARKER).is_file()).then(|| root.to_path_buf())
}

/// The folder of this program's executable (never the current folder).
/// Inside an AppImage the executable sits in a temporary mount, so the
/// AppImage's own folder is used instead.
fn program_dir() -> Option<PathBuf> {
    if let Some(app) = std::env::var_os("APPIMAGE").filter(|v| !v.is_empty()) {
        return Path::new(&app).parent().map(Path::to_path_buf);
    }
    let exe = std::env::current_exe().ok()?;
    let exe = exe.canonicalize().unwrap_or(exe);
    exe.parent().map(Path::to_path_buf)
}

/// Decides portable mode once, at start-up, before any settings or saves
/// are looked up.
pub fn init(forced: bool) {
    let _ = ROOT.set(detect(program_dir().as_deref(), forced));
}

/// The portable folder, when portable mode is on.
pub fn root() -> Option<&'static Path> {
    ROOT.get().and_then(|r| r.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tol-portable-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn marker_or_flag_turns_portable_mode_on() {
        let d = tmp("on");
        assert_eq!(detect(Some(&d), false), None, "no marker: normal paths");
        assert_eq!(detect(Some(&d), true), Some(d.clone()));
        std::fs::write(d.join(MARKER), b"").unwrap();
        assert_eq!(detect(Some(&d), false), Some(d.clone()));
        assert_eq!(detect(None, true), None);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_marker_in_the_current_folder_does_not_count() {
        let exe = tmp("exe");
        let cwd = tmp("cwd");
        std::fs::write(cwd.join(MARKER), b"").unwrap();
        assert_eq!(detect(Some(&exe), false), None);
        std::fs::remove_dir_all(&exe).unwrap();
        std::fs::remove_dir_all(&cwd).unwrap();
    }
}
