//! Finds the Amiga game files in the user's own ADF image or in a folder
//! (for example the `data` folder of a WHDLoad install).

use crate::adf::Adf;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct GameFile {
    /// Path inside the disk or folder.
    pub path: String,
    /// File name only.
    pub name: String,
    pub size: usize,
    pub data: Result<Vec<u8>, String>,
}

#[derive(Debug)]
pub struct AmigaSource {
    pub origin: PathBuf,
    pub kind: &'static str,
    pub volume_name: Option<String>,
    pub files: Vec<GameFile>,
}

impl AmigaSource {
    /// Opens an ADF file or a folder.
    pub fn open(path: &Path) -> Result<AmigaSource, String> {
        if path.is_dir() {
            Self::open_dir(path)
        } else {
            let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
            Self::open_adf(path, &data)
        }
    }

    fn open_adf(path: &Path, data: &[u8]) -> Result<AmigaSource, String> {
        let adf = Adf::parse(data).map_err(|e| format!("{}: {e}", path.display()))?;
        let files = adf
            .entries()
            .into_iter()
            .filter(|e| !e.is_dir)
            .map(|e| GameFile {
                name: e.path.rsplit('/').next().unwrap_or("").to_string(),
                path: e.path,
                size: e.size as usize,
                data: e.data,
            })
            .collect();
        Ok(AmigaSource {
            origin: path.to_path_buf(),
            kind: "ADF (AmigaDOS OFS)",
            volume_name: Some(adf.volume_name),
            files,
        })
    }

    fn open_dir(path: &Path) -> Result<AmigaSource, String> {
        let mut files = Vec::new();
        collect(path, path, &mut files, 0)?;
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(AmigaSource {
            origin: path.to_path_buf(),
            kind: "folder",
            volume_name: None,
            files,
        })
    }

    /// Finds a file by name, case-insensitively, anywhere in the source.
    pub fn file(&self, name: &str) -> Option<&GameFile> {
        self.files
            .iter()
            .find(|f| f.name.eq_ignore_ascii_case(name))
    }

    /// Contents of a file by name.
    pub fn read(&self, name: &str) -> Result<&[u8], String> {
        match self.file(name) {
            Some(f) => f.data.as_deref().map_err(|e| format!("{name}: {e}")),
            None => Err(format!("{name} not found")),
        }
    }
}

fn collect(root: &Path, dir: &Path, out: &mut Vec<GameFile>, depth: usize) -> Result<(), String> {
    if depth > 6 {
        return Ok(());
    }
    let rd = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for ent in rd.flatten() {
        let p = ent.path();
        if p.is_dir() {
            collect(root, &p, out, depth + 1)?;
        } else if p.is_file() {
            let rel = p
                .strip_prefix(root)
                .unwrap_or(&p)
                .to_string_lossy()
                .replace('\\', "/");
            let data = std::fs::read(&p).map_err(|e| e.to_string());
            let size = data.as_ref().map(|d| d.len()).unwrap_or(0);
            out.push(GameFile {
                name: p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default(),
                path: rel,
                size,
                data,
            });
        }
    }
    Ok(())
}

/// Standard search locations for the Amiga files when no path is given:
/// `$TOL_AMIGA`, then `$XDG_DATA_HOME/times-of-lore-remake/amiga/`,
/// `~/.local/share/times-of-lore-remake/amiga/`, the folder of the program
/// (or AppImage) and the current folder. Looks for `*.adf` files there.
pub fn locate(explicit: Option<&Path>) -> (Option<PathBuf>, Vec<PathBuf>) {
    if let Some(p) = explicit {
        return (Some(p.to_path_buf()), vec![p.to_path_buf()]);
    }
    let mut dirs = Vec::new();
    if let Ok(p) = std::env::var("TOL_AMIGA") {
        let p = PathBuf::from(p);
        if p.is_file() || is_game_dir(&p) {
            return (Some(p.clone()), vec![p]);
        }
        dirs.push(p);
    }
    if let Ok(x) = std::env::var("XDG_DATA_HOME") {
        dirs.push(PathBuf::from(x).join("times-of-lore-remake/amiga"));
    } else if let Ok(h) = std::env::var("HOME") {
        dirs.push(PathBuf::from(h).join(".local/share/times-of-lore-remake/amiga"));
    }
    if std::env::var_os("APPIMAGE").is_none() {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(d) = exe.parent() {
                dirs.push(d.to_path_buf());
            }
        }
    } else if let Some(app) = std::env::var_os("APPIMAGE") {
        if let Some(d) = Path::new(&app).parent() {
            dirs.push(d.to_path_buf());
        }
    }
    dirs.push(PathBuf::from("."));
    for d in &dirs {
        if is_game_dir(d) {
            return (Some(d.clone()), dirs.clone());
        }
        if let Ok(rd) = std::fs::read_dir(d) {
            let mut adfs: Vec<PathBuf> = rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.is_file()
                        && p.extension()
                            .map(|x| x.eq_ignore_ascii_case("adf"))
                            .unwrap_or(false)
                })
                .collect();
            adfs.sort();
            if let Some(a) = adfs.into_iter().next() {
                return (Some(a), dirs.clone());
            }
        }
    }
    (None, dirs)
}

fn is_game_dir(d: &Path) -> bool {
    if !d.is_dir() {
        return false;
    }
    fn has(d: &Path, depth: usize) -> bool {
        if depth > 3 {
            return false;
        }
        let Ok(rd) = std::fs::read_dir(d) else {
            return false;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_file()
                && p.file_name()
                    .map(|n| n.to_string_lossy().eq_ignore_ascii_case("AMERICAN.GRA"))
                    .unwrap_or(false)
            {
                return true;
            }
            if p.is_dir() && has(&p, depth + 1) {
                return true;
            }
        }
        false
    }
    has(d, 0)
}
