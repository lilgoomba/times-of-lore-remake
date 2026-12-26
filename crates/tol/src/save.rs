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
    /// Item slots (type, x, y, layer, building, owner); empty in saves
    /// from before items: the starting table is used.
    pub items: Vec<[i16; 6]>,
    /// Carried item slots, in order.
    pub pack: Vec<usize>,
    pub gold: u16,
    pub food: u16,
    /// The hunger counter (`$1A6E`); `None` in older saves (a fresh one).
    pub hunger: Option<i32>,
    pub boots: bool,
    /// Green Scroll and Brown Potion uses left.
    pub charges: (u8, u8),
    /// The dungeon area (2 or 3, or 9 for the tower top) the player is in.
    pub dungeon: Option<u8>,
    /// Object slots of people who are gone (killed, banished).
    pub gone: Vec<usize>,
    /// Conversation keywords the player knows.
    pub keywords: Vec<String>,
    /// Conversation state of saves from before the story memory: slots
    /// that have greeted, offers unlocked, quest flags (`name` or
    /// `name:slot`). Read for old saves, no longer written.
    pub flags: Vec<String>,
    /// The story memory: bytes of the game's memory and of the map data
    /// that differ from a new game (`offset:hex` runs). Empty in older
    /// saves.
    pub story: (String, String),
    /// Explored map chunks (hex, one bit each); empty in older saves.
    pub explored: String,
    /// The Prince has been spoken to.
    pub prince: bool,
    /// The day clock (ticks since hour 6); `None` in older saves, which
    /// kept the hour only in the story memory.
    pub clock: Option<u64>,
    /// Journal: lines heard in conversation, oldest first. Empty in
    /// older saves.
    pub journal_clues: Vec<String>,
    /// Journal: keywords already asked about. Empty in older saves.
    pub journal_asked: Vec<String>,
    /// Where each placed person is in its schedule: one entry per
    /// person, `slot:x:y:home_x:home_y:kind:dir:layer:building:gone:
    /// frame:state:pc:has_target:tx:ty:tlayer:tbuilding:steps:sub_x:sub_y`.
    /// Empty in older saves, which start the schedules over and catch up
    /// to the saved hour.
    pub people: Vec<Vec<i64>>,
    /// The hour the people's schedules were last run for. `None` in
    /// older saves.
    pub people_hour: Option<u8>,
    /// Conversation log: every line said in conversation, as
    /// "speaker: text", oldest first. Empty in older saves.
    pub conversation: Vec<String>,
}

fn list<T: ToString>(v: &[T], sep: &str) -> String {
    v.iter()
        .map(|x| x.to_string())
        .collect::<Vec<_>>()
        .join(sep)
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
        if !self.items.is_empty() {
            let it: Vec<String> = self.items.iter().map(|i| list(i, ":")).collect();
            s += &format!("items = {}\n", it.join(";"));
            s += &format!("pack = {}\n", list(&self.pack, ","));
        }
        s += &format!("gold = {}\nfood = {}\n", self.gold, self.food);
        if let Some(h) = self.hunger {
            s += &format!("hunger = {h}\n");
        }
        s += &format!("boots = {}\n", u8::from(self.boots));
        s += &format!("charges = {},{}\n", self.charges.0, self.charges.1);
        if let Some(d) = self.dungeon {
            s += &format!("dungeon = {d}\n");
        }
        if !self.explored.is_empty() {
            s += &format!("explored = {}\n", self.explored);
        }
        if self.prince {
            s += "prince = 1\n";
        }
        if let Some(c) = self.clock {
            s += &format!("clock = {c}\n");
        }
        s += &format!("gone = {}\n", list(&self.gone, ","));
        let clean = |v: &[String]| -> Vec<String> {
            v.iter().map(|k| k.replace([';', '\n'], " ")).collect()
        };
        s += &format!("keywords = {}\n", clean(&self.keywords).join(";"));
        if !self.journal_clues.is_empty() {
            s += &format!(
                "journal = {}
",
                clean(&self.journal_clues).join(";")
            );
        }
        if !self.journal_asked.is_empty() {
            s += &format!(
                "journal_asked = {}
",
                clean(&self.journal_asked).join(";")
            );
        }
        if !self.flags.is_empty() {
            s += &format!("flags = {}\n", clean(&self.flags).join(";"));
        }
        if !self.people.is_empty() {
            let rows: Vec<String> = self
                .people
                .iter()
                .map(|r| {
                    r.iter()
                        .map(|n| n.to_string())
                        .collect::<Vec<_>>()
                        .join(":")
                })
                .collect();
            s += &format!("people = {}\n", rows.join(";"));
        }
        if !self.conversation.is_empty() {
            s += &format!("conversation = {}\n", clean(&self.conversation).join(";"));
        }
        if let Some(h) = self.people_hour {
            s += &format!("people_hour = {h}\n");
        }
        if !self.story.0.is_empty() || !self.story.1.is_empty() {
            s += &format!("story = {}\n", self.story.0);
            s += &format!("story_map = {}\n", self.story.1);
        }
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
                        .map(|s| crate::travel::canonical_id(s).to_string())
                        .collect()
                }
                "play_ticks" => g.play_ticks = num(k, v)?.max(0) as u64,
                "place" => g.place = v.to_string(),
                "health" => g.health = num(k, v)?.clamp(0, 99) as i32,
                "score" => g.score = num(k, v)?.clamp(0, 999_999) as u32,
                "story" => g.story.0 = v.to_string(),
                "people" => {
                    g.people = v
                        .split(';')
                        .filter(|e| !e.trim().is_empty())
                        .filter_map(|e| {
                            let r: Vec<i64> = e
                                .split(':')
                                .filter_map(|n| n.trim().parse::<i64>().ok())
                                .collect();
                            (r.len() == PEOPLE_FIELDS).then_some(r)
                        })
                        .collect();
                }
                "conversation" => {
                    g.conversation = v
                        .split(';')
                        .map(str::trim)
                        .filter(|e| !e.is_empty())
                        .map(String::from)
                        .collect();
                }
                "people_hour" => g.people_hour = num(k, v).ok().map(|h| h.clamp(0, 15) as u8),
                "story_map" => g.story.1 = v.to_string(),
                "clock" => g.clock = Some(num(k, v)?.max(0) as u64),
                "items" => {
                    g.items = v
                        .split(';')
                        .filter(|e| !e.trim().is_empty())
                        .map(|e| {
                            let w: Vec<i16> = e
                                .split(':')
                                .map(|n| n.trim().parse::<i16>().map_err(|e| format!("items: {e}")))
                                .collect::<Result<_, _>>()?;
                            <[i16; 6]>::try_from(w)
                                .map_err(|_| "items: expected 6 numbers".to_string())
                        })
                        .collect::<Result<_, String>>()?
                }
                "pack" => {
                    g.pack = v
                        .split(',')
                        .filter(|e| !e.trim().is_empty())
                        .map(|e| num(k, e.trim()).map(|n| n.max(0) as usize))
                        .collect::<Result<_, _>>()?
                }
                "gold" => g.gold = num(k, v)?.clamp(0, 65535) as u16,
                "food" => g.food = num(k, v)?.clamp(0, 65535) as u16,
                "hunger" => g.hunger = Some(num(k, v)?.clamp(-1000, 1000) as i32),
                "boots" => g.boots = num(k, v)? != 0,
                "charges" => {
                    let (a, b) = v.split_once(',').ok_or("charges: expected a,b")?;
                    g.charges = (
                        num(k, a.trim())?.clamp(0, 255) as u8,
                        num(k, b.trim())?.clamp(0, 255) as u8,
                    );
                }
                "dungeon" => g.dungeon = Some(num(k, v)?.clamp(0, 15) as u8),
                "explored" => g.explored = v.to_string(),
                "prince" => g.prince = v == "1",
                "gone" => {
                    g.gone = v
                        .split(',')
                        .filter(|e| !e.trim().is_empty())
                        .map(|e| num(k, e.trim()).map(|n| n.max(0) as usize))
                        .collect::<Result<_, _>>()?
                }
                "journal" | "journal_asked" => {
                    let l: Vec<String> = v
                        .split(';')
                        .map(str::trim)
                        .filter(|e| !e.is_empty())
                        .map(String::from)
                        .collect();
                    if k == "journal" {
                        g.journal_clues = l;
                    } else {
                        g.journal_asked = l;
                    }
                }
                "keywords" | "flags" => {
                    let l: Vec<String> = v
                        .split(';')
                        .map(str::trim)
                        .filter(|e| !e.is_empty())
                        .map(String::from)
                        .collect();
                    if k == "keywords" {
                        g.keywords = l;
                    } else {
                        g.flags = l;
                    }
                }
                _ => {}
            }
        }
        Ok(g)
    }
}

/// Numbers stored for each person in a save's `people` line.
pub const PEOPLE_FIELDS: usize = 21;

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
            items: vec![[6, 709, 326, 2, 40, -1], [14, -1, -1, 3, -1, 128]],
            pack: vec![1],
            gold: 17,
            food: 2,
            hunger: Some(41),
            boots: true,
            charges: (2, 3),
            dungeon: Some(2),
            gone: vec![52],
            keywords: vec!["Topic A".into(), "Topic B".into()],
            flags: vec!["greeted:6".into()],
            story: ("3a:0102,1f0:ff".into(), "23ec4:17".into()),
            explored: "0003".into(),
            prince: true,
            clock: None,
            journal_clues: Vec::new(),
            journal_asked: Vec::new(),
            people: Vec::new(),
            people_hour: None,
            conversation: Vec::new(),
        }
    }

    #[test]
    fn journal_round_trip_and_old_saves() {
        let mut g = sample();
        g.journal_clues = vec!["Prior: seek the Urn".into(), "Innkeeper: a rumour".into()];
        g.journal_asked = vec!["High King".into()];
        let back = SaveGame::from_text(&g.to_text()).unwrap();
        assert_eq!(back.journal_clues, g.journal_clues);
        assert_eq!(back.journal_asked, g.journal_asked);
        let old = SaveGame::from_text("tol-save 1\nx = 10\ny = 20\nkeywords = Topic A\n").unwrap();
        assert!(old.journal_clues.is_empty() && old.journal_asked.is_empty());
        assert_eq!(old.keywords, ["Topic A"]);
    }

    #[test]
    fn old_saves_still_load() {
        let old = "tol-save 1\nx = 10\ny = 20\nfacing = 1\nhealth = 50\n";
        let g = SaveGame::from_text(old).unwrap();
        assert_eq!((g.x, g.y, g.health), (10, 20, 50));
        assert!(g.items.is_empty() && g.pack.is_empty());
        assert_eq!((g.gold, g.boots, g.dungeon), (0, false, None));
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

    #[test]
    fn explored_chunks_are_saved_and_old_saves_still_load() {
        let mut g = sample();
        g.explored = "00ff10".into();
        g.prince = true;
        let t = g.to_text();
        let back = SaveGame::from_text(&t).unwrap();
        assert_eq!(back.explored, "00ff10");
        assert!(back.prince);
        let old = "tol-save 1\nx = 10\ny = 20\nfacing = 1\nhealth = 50\n";
        let o = SaveGame::from_text(old).unwrap();
        assert_eq!(o.explored, "");
        assert!(!o.prince);
    }
    #[test]
    fn old_canestor_visited_id_loads_as_ganestor() {
        let g = SaveGame::from_text("tol-save 1\nvisited = eralan,canestor,lone-inn\n").unwrap();
        assert_eq!(g.visited, ["eralan", "ganestor", "lone-inn"]);
        assert_eq!(
            crate::travel::town("canestor").map(|t| t.name),
            Some("Ganestor")
        );
        assert_eq!(
            crate::travel::town("ganestor").map(|t| t.name),
            Some("Ganestor")
        );
    }
}
