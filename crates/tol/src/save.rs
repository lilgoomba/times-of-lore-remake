//! Saved games: numbered slots (save anywhere), a quick-save slot, and
//! the inn slot (the Amiga game saves when you take lodging at an inn,
//! and "Load game" goes back to that save).
//!
//! Files are small text files (`key = value`) in
//! `$XDG_DATA_HOME/times-of-lore-remake/saves/`. They hold only the
//! player's state, never game data.

use std::path::{Path, PathBuf};

/// Number of numbered slots.
pub const SLOTS: u8 = 8;
const MAGIC: &str = "tol-save 1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Numbered(u8),
    Quick,
    Inn,
}

impl Slot {
    pub fn file_name(self) -> String {
        match self {
            Slot::Numbered(n) => format!("slot-{n}.sav"),
            Slot::Quick => "quick.sav".into(),
            Slot::Inn => "inn.sav".into(),
        }
    }
    pub fn label(self) -> String {
        match self {
            Slot::Numbered(n) => format!("Slot {n}"),
            Slot::Quick => "Quick save".into(),
            Slot::Inn => "Inn".into(),
        }
    }
    /// Every slot, in menu order.
    pub fn all() -> Vec<Slot> {
        let mut v = vec![Slot::Inn, Slot::Quick];
        v.extend((1..=SLOTS).map(Slot::Numbered));
        v
    }
}

/// The player's state. Grows as the game gets inventory, quests etc.;
/// unknown keys in a file are ignored and missing ones get defaults.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaveGame {
    /// Body centre in world pixels.
    pub x: i64,
    pub y: i64,
    /// 0 down, 1 up, 2 left, 3 right.
    pub facing: u8,
    pub character: usize,
    /// The building (its placement slot number in `AM-GAME`) and layer.
    pub inside: Option<(usize, usize)>,
    /// Ids of the towns visited (for fast travel).
    pub visited: Vec<String>,
    /// Ticks of play (50 per second).
    pub play_ticks: u64,
    /// A short description of the place, for the slot list.
    pub place: String,
    /// Player health (0 in saves from before combat: full health).
    pub health: i32,
    pub score: u32,
}

impl SaveGame {
    pub fn to_text(&self) -> String {
        let mut s = format!("{MAGIC}\n");
        s += &format!("x = {}\ny = {}\nfacing = {}\n", self.x, self.y, self.facing);
        s += &format!("character = {}\n", self.character);
        if let Some((b, l)) = self.inside {
            s += &format!("inside = {b},{l}\n");
        }
        s += &format!("visited = {}\n", self.visited.join(","));
        s += &format!("play_ticks = {}\n", self.play_ticks);
        s += &format!("place = {}\n", self.place.replace('\n', " "));
        s += &format!("health = {}\nscore = {}\n", self.health, self.score);
        s
    }

    pub fn from_text(t: &str) -> Result<SaveGame, String> {
        let mut lines = t.lines();
        if lines.next().map(str::trim) != Some(MAGIC) {
            return Err("not a Times of Lore remake save file".into());
        }
        let mut g = SaveGame::default();
        let num = |k: &str, v: &str| v.parse::<i64>().map_err(|e| format!("{k}: {e}"));
        for line in lines {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "x" => g.x = num(k, v)?,
                "y" => g.y = num(k, v)?,
                "facing" => g.facing = num(k, v)?.clamp(0, 3) as u8,
                "character" => g.character = num(k, v)?.clamp(0, 2) as usize,
                "inside" => {
                    let (b, l) = v.split_once(',').ok_or("inside: expected b,l")?;
                    g.inside = Some((num(k, b)? as usize, num(k, l)? as usize));
                }
                "visited" => {
                    g.visited = v
                        .split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(String::from)
                        .collect()
                }
                "play_ticks" => g.play_ticks = num(k, v)?.max(0) as u64,
                "place" => g.place = v.to_string(),
                "health" => g.health = num(k, v)?.clamp(0, 99) as i32,
                "score" => g.score = num(k, v)?.clamp(0, 9999) as u32,
                _ => {}
            }
        }
        Ok(g)
    }
}

/// Play time as h:mm.
pub fn play_time(ticks: u64) -> String {
    let m = ticks / 50 / 60;
    format!("{}:{:02}", m / 60, m % 60)
}

/// Where the save files live.
#[derive(Debug, Clone)]
pub struct SaveDir(pub PathBuf);

impl SaveDir {
    pub fn default_dir() -> Option<SaveDir> {
        crate::settings::data_dir().map(|d| SaveDir(d.join("saves")))
    }
    pub fn path(&self, slot: Slot) -> PathBuf {
        self.0.join(slot.file_name())
    }
    pub fn write(&self, slot: Slot, g: &SaveGame) -> Result<(), String> {
        std::fs::create_dir_all(&self.0).map_err(|e| format!("{}: {e}", self.0.display()))?;
        let p = self.path(slot);
        // Write a temporary file first so a crash never leaves half a save.
        let tmp = p.with_extension("tmp");
        std::fs::write(&tmp, g.to_text()).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &p).map_err(|e| format!("{}: {e}", p.display()))
    }
    pub fn read(&self, slot: Slot) -> Result<SaveGame, String> {
        read_file(&self.path(slot))
    }
    /// Whether a slot has a save.
    pub fn exists(&self, slot: Slot) -> bool {
        self.path(slot).is_file()
    }
}

pub fn read_file(p: &Path) -> Result<SaveGame, String> {
    let t = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
    SaveGame::from_text(&t).map_err(|e| format!("{}: {e}", p.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> SaveGame {
        SaveGame {
            x: 5300,
            y: 4900,
            facing: 2,
            character: 1,
            inside: Some((4, 1)),
            visited: vec!["eralan".into(), "lankwell".into()],
            play_ticks: 50 * 60 * 75,
            place: "Eralan".into(),
            health: 57,
            score: 123,
        }
    }

    #[test]
    fn text_round_trip() {
        let g = sample();
        assert_eq!(SaveGame::from_text(&g.to_text()).unwrap(), g);
        let outdoors = SaveGame {
            inside: None,
            visited: vec![],
            ..sample()
        };
        assert_eq!(SaveGame::from_text(&outdoors.to_text()).unwrap(), outdoors);
        assert!(SaveGame::from_text("hello").is_err());
        assert_eq!(play_time(50 * 60 * 75), "1:15");
    }

    #[test]
    fn slots_on_disk() {
        let d = std::env::temp_dir().join(format!("tol-saves-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let dir = SaveDir(d.clone());
        assert!(!dir.exists(Slot::Numbered(3)));
        dir.write(Slot::Numbered(3), &sample()).unwrap();
        dir.write(Slot::Inn, &sample()).unwrap();
        assert!(dir.exists(Slot::Numbered(3)) && dir.exists(Slot::Inn));
        assert_eq!(dir.read(Slot::Numbered(3)).unwrap(), sample());
        assert!(dir.read(Slot::Quick).is_err());
        assert_eq!(Slot::all().len(), 2 + SLOTS as usize);
        let _ = std::fs::remove_dir_all(&d);
    }
}
