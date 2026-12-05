//! The seven songs of the NES driver (commands `$80`-`$86`) and where the
//! NES game plays them. See `docs/nes-music.md` for the evidence.

/// A song in the NES driver's command table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Song {
    /// Driver command byte.
    pub command: u8,
    /// Short name used on the command line and in settings.
    pub name: &'static str,
    /// Where the NES game plays it.
    pub used_for: &'static str,
}

/// Title screen.
pub const TITLE: Song = Song {
    command: 0x80,
    name: "title",
    used_for: "title screen (Start new game / Return to Times of Lore)",
};
/// Introduction and knight selection.
pub const INTRO: Song = Song {
    command: 0x81,
    name: "intro",
    used_for: "new-game introduction and character selection",
};
/// The outdoor world.
pub const OVERWORLD: Song = Song {
    command: 0x82,
    name: "overworld",
    used_for: "the outdoor world of Albareth",
};
/// Dungeons and caves.
pub const DUNGEON: Song = Song {
    command: 0x83,
    name: "dungeon",
    used_for: "dungeons and caves",
};
/// Towns and buildings.
pub const TOWN: Song = Song {
    command: 0x84,
    name: "town",
    used_for: "towns and buildings (the game starts in the inn)",
};
/// First part of the ending.
pub const ENDING: Song = Song {
    command: 0x85,
    name: "ending",
    used_for: "ending: the Medallion, the procession to Eralan",
};
/// Ending finale.
pub const FINALE: Song = Song {
    command: 0x86,
    name: "finale",
    used_for: "ending finale: the new High King",
};

pub const SONGS: [Song; 7] = [TITLE, INTRO, OVERWORLD, DUNGEON, TOWN, ENDING, FINALE];

/// Look a song up by name (case-insensitive) or command (`82`, `0x82`).
pub fn find(name: &str) -> Option<Song> {
    let n = name.trim().to_ascii_lowercase();
    let hex = n.trim_start_matches("0x").trim_start_matches('$');
    SONGS
        .iter()
        .copied()
        .find(|s| s.name == n || u8::from_str_radix(hex, 16).ok() == Some(s.command))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_the_driver_song_range() {
        for (i, s) in SONGS.iter().enumerate() {
            assert_eq!(s.command, 0x80 + i as u8);
        }
        assert_eq!(find("Overworld"), Some(OVERWORLD));
        assert_eq!(find("0x84"), Some(TOWN));
        assert_eq!(find("$86"), Some(FINALE));
        assert_eq!(find("nope"), None);
    }
}
