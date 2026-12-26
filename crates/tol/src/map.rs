//! The map screen (a Remastered feature, `map` in the settings): the
//! world drawn small from the player's own tiles, where the hero is, and
//! where the current quest leads (docs/map.md).
//!
//! M (keyboard) or the map button (Back by default) opens and
//! closes it; the game stands still meanwhile. LB/RB or -/+ change the
//! zoom, the D-pad, stick or arrow keys pan, and B, Esc or Start close it.

use crate::game::Facing;
use crate::menu::Nav;
use crate::world::{Frame, Inside, Overworld};
use crate::Game;

/// The outdoor world starts here: tiles x < 256 of the 2048-wide map
/// hold the dungeons and the tower top (drawn with the second tile bank).
pub const LAND_X0: i64 = 256;
/// Playable height of the world, in tiles.
pub const LAND_H: i64 = 1536;
/// Explored-mode chunks are this many tiles square.
pub const CHUNK: i64 = 32;
pub const CHUNKS_X: usize = 2048 / CHUNK as usize;
pub const CHUNKS_Y: usize = LAND_H as usize / CHUNK as usize;

/// Tiles per map pixel at each zoom: the whole world, then closer.
pub const ZOOMS: [i64; 3] = [8, 4, 2];

/// Illustrated map: magnification of the fitted whole picture at each
/// zoom level.
pub const ART_ZOOMS: [f64; 3] = [1.0, 2.0, 3.0];

/// The map screen while it is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapView {
    /// Index into [`ZOOMS`]; interiors ignore it.
    pub zoom: usize,
    /// Centre of the view, in tiles.
    pub centre: (i64, i64),
    /// Frames drawn, for the blinking markers.
    pub frames: u32,
    /// Show the interior the player is in (false: the overworld with the
    /// building marked).
    pub interior: bool,
}

/// Terrain classes of the overview, from a tile's average colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Terrain {
    Water,
    Shallow,
    Sand,
    Desert,
    Grass,
    Forest,
    Road,
    Mountain,
    Rock,
    Building,
}

impl Terrain {
    /// Classify an average colour (and whether the tile blocks).
    pub fn classify([r, g, b]: [u8; 3], solid: bool) -> Terrain {
        let (r, g, b) = (i32::from(r), i32::from(g), i32::from(b));
        if b > r + 40 && b > g + 20 {
            return if b > 170 && g > 130 {
                Terrain::Shallow
            } else {
                Terrain::Water
            };
        }
        if r > 170 && g > 110 && b < 130 {
            return if solid {
                Terrain::Sand
            } else {
                Terrain::Desert
            };
        }
        let grey = (r - g).abs() < 28 && (g - b).abs() < 28 && (r - b).abs() < 28;
        if grey {
            return if !solid {
                Terrain::Road
            } else if r > 95 {
                Terrain::Mountain
            } else {
                Terrain::Rock
            };
        }
        if g > r && g >= b {
            return if solid {
                Terrain::Forest
            } else {
                Terrain::Grass
            };
        }
        if r > g && r > b {
            return Terrain::Building;
        }
        Terrain::Grass
    }

    /// The overview colour of the class: flat and distinct.
    pub fn colour(self) -> [u8; 3] {
        match self {
            Terrain::Water => [28, 64, 150],
            Terrain::Shallow => [60, 110, 190],
            Terrain::Sand => [222, 196, 120],
            Terrain::Desert => [214, 170, 84],
            Terrain::Grass => [86, 140, 52],
            Terrain::Forest => [34, 84, 30],
            Terrain::Road => [176, 168, 150],
            Terrain::Mountain => [128, 120, 112],
            Terrain::Rock => [84, 78, 74],
            Terrain::Building => [150, 96, 60],
        }
    }
}

/// Dungeon entrances on the outdoor map (doors outside any building).
pub const DUNGEON_WEST: (i64, i64) = (864, 925);
pub const DUNGEON_EAST: (i64, i64) = (1096, 1170);
/// The tower (building slot 6).
pub const TOWER_SLOT: usize = 6;

/// The area of a position on the map west of the land: the two dungeon
/// mazes and the tower top, by their rows.
pub fn area_at(tx: i64, ty: i64) -> Option<u8> {
    if tx >= LAND_X0 {
        return None;
    }
    Some(if tx >= 192 && ty >= 1216 {
        9 // the tower top
    } else if ty < 1137 {
        2 // the upper (western) maze
    } else {
        3 // the lower (eastern) maze
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terrain_classes() {
        assert_eq!(Terrain::classify([0, 109, 218], false), Terrain::Water);
        assert_eq!(Terrain::classify([245, 172, 62], false), Terrain::Desert);
        assert_eq!(Terrain::classify([176, 168, 150], false), Terrain::Road);
        assert_eq!(Terrain::classify([128, 120, 112], true), Terrain::Mountain);
        assert_eq!(Terrain::classify([34, 84, 30], true), Terrain::Forest);
        assert_eq!(Terrain::classify([86, 140, 52], false), Terrain::Grass);
    }

    #[test]
    fn dungeon_areas_by_row() {
        assert_eq!(area_at(300, 700), None);
        assert_eq!(area_at(109, 1109), Some(2));
        assert_eq!(area_at(172, 1157), Some(3));
        assert_eq!(area_at(41, 1156), Some(3));
        assert_eq!(area_at(221, 1236), Some(9));
        assert_eq!(area_at(600, 600), None);
    }
}

/// A place the quest marker can point to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// A person (object slot): followed as they walk their day.
    Person(usize),
    /// An item (type): where it lies, or who carries it.
    Item(u8),
    /// A building (placement slot), marked at its middle.
    Building(usize),
}

/// The current objective.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Objective {
    /// Short text, written for the map ("Current quest: ...").
    pub text: &'static str,
    pub target: Option<Target>,
}

const PRIOR: usize = 0x08;
const REGENT: usize = 0x00;
const CHIEFTAIN: usize = 0x33;
const BLACK_ASP: usize = 0x35;
const WARDEN: usize = 0x24;
const SPY: usize = 0x22;
const PRISON_GUARD: usize = 0x3A;
const PRINCE: usize = 0x3C;
const FRIAR: usize = 0x2B;
const LYCHE: usize = 0x34;
const ARCHMAGE: usize = 0x10;
const ACOLYTE: usize = 0x37;
const GREY_ABBOT: usize = 0x36;
const GREEN_KEY: u8 = 0x1B;
const PRISON_SLOT: usize = 14;

fn obj(text: &'static str, target: Target) -> Objective {
    Objective {
        text,
        target: Some(target),
    }
}

impl Game {
    fn owner_of(&self, ty: u8) -> Option<i16> {
        self.items
            .slots
            .iter()
            .find(|s| crate::items::base_type(s.ty) == ty)
            .map(|s| s.owner)
    }

    fn gone(&self, slot: usize) -> bool {
        self.people
            .by_slot(slot)
            .map_or(true, |i| self.people.list[i].gone)
    }

    /// The current quest step and where it leads, from the story state
    /// (docs/quests.md, docs/map.md).
    pub(crate) fn objective(&self) -> Objective {
        use tol_amiga::objects::OWNER_PLAYER;
        use tol_amiga::story::{adf, URN};
        let none = |text| Objective { text, target: None };
        let Some(plot) = &self.plot else {
            return none("No quest information");
        };
        let quest = plot.m.var16(adf::QUEST);
        let held = |ty: u8| self.items.has(ty);
        let given_to = |ty: u8, who: usize| self.owner_of(ty) == Some(who as i16);
        if plot.won || self.owner_of(tol_amiga::story::MEDALLION) == Some(OWNER_PLAYER) {
            return none("The quest is complete: the Medallion is yours");
        }
        match quest {
            0 => {
                return obj(
                    "Speak with the Prior at the Eralan inn",
                    Target::Person(PRIOR),
                )
            }
            1 => {
                return obj(
                    "You accepted the Prior's task: leave the inn",
                    Target::Person(CHIEFTAIN),
                )
            }
            _ => {}
        }
        // 2. The Urn.
        if !given_to(URN, PRIOR) {
            if held(URN) {
                return obj("Take the Urn back to the Prior", Target::Person(PRIOR));
            }
            if self.gone(CHIEFTAIN) {
                return obj("Take the Urn from the fallen chieftain", Target::Item(URN));
            }
            return obj(
                "Find the Urn: defeat the orc chieftain in the north",
                Target::Person(CHIEFTAIN),
            );
        }
        // 3. The Tablet.
        if !given_to(tol_amiga::story::TABLET, REGENT) {
            if held(tol_amiga::story::TABLET) {
                return obj(
                    "Bring the Tablet of Truth to the Regent at Eralan castle",
                    Target::Person(REGENT),
                );
            }
            return obj(
                "See the Regent at Eralan castle, then find the Tablet in Ganestor's keep",
                Target::Item(tol_amiga::story::TABLET),
            );
        }
        // 4. The Confession.
        if plot.m.var16(adf::CONFESSED) == 0 && !given_to(tol_amiga::story::CONFESSION, WARDEN) {
            if held(tol_amiga::story::CONFESSION) {
                return obj(
                    "Give the Black Asp's Confession to the Warden of Ganestor",
                    Target::Person(WARDEN),
                );
            }
            return obj(
                "Ask the Black Asp about the High King",
                Target::Person(BLACK_ASP),
            );
        }
        // 5. The spy and the Note.
        if !given_to(tol_amiga::story::NOTE, WARDEN) {
            if held(tol_amiga::story::NOTE) {
                return obj("Take the spy's Note to the Warden", Target::Person(WARDEN));
            }
            if self.gone(SPY) {
                return obj(
                    "Take the Note from the spy",
                    Target::Item(tol_amiga::story::NOTE),
                );
            }
            if plot.hostile_on_sight(SPY) {
                return obj("Defeat the unmasked spy", Target::Person(SPY));
            }
            return obj(
                "Follow the spy in Ganestor and ask him about spying after 11",
                Target::Person(SPY),
            );
        }
        // 6. The prison and the Prince.
        let inside_prison = self
            .state
            .inside
            .is_some_and(|i| self.world.placements.list[i.placement].slot == PRISON_SLOT);
        let prince_done = held(tol_amiga::story::HOLY_WATER)
            || self.gone(LYCHE)
            || held(crate::items::WHITE_KEY)
            || (held(GREEN_KEY) && !inside_prison && self.prince_visited);
        if !prince_done {
            if !self.gone(PRISON_GUARD) && !held(GREEN_KEY) {
                return obj(
                    "Beat the prison guards for the Green Key",
                    Target::Person(PRISON_GUARD),
                );
            }
            if held(GREEN_KEY) && !inside_prison {
                return obj(
                    "Open the prison east of Hampton with the Green Key",
                    Target::Building(PRISON_SLOT),
                );
            }
            return obj(
                "Speak with the Prince in the prison",
                Target::Person(PRINCE),
            );
        }
        // 7. Holy Water, the Lyche, the Archmage.
        if !self.gone(LYCHE) {
            if held(tol_amiga::story::HOLY_WATER) {
                return obj(
                    "Use the Holy Water on the Lyche in the dungeon",
                    Target::Person(LYCHE),
                );
            }
            return obj(
                "Buy Holy Water from the Friar in Rhyder",
                Target::Person(FRIAR),
            );
        }
        if !held(crate::items::WHITE_KEY) && !self.gone(GREY_ABBOT) {
            return obj("Climb the tower to the Archmage", Target::Person(ARCHMAGE));
        }
        // 8. The temple, the Sphere, the Grey Abbot, the Medallion.
        if !self.gone(GREY_ABBOT) {
            if held(tol_amiga::story::SPHERE) {
                return obj(
                    "Use the Sphere on the Grey Abbot in the temple",
                    Target::Person(GREY_ABBOT),
                );
            }
            if !self.gone(ACOLYTE) {
                return obj(
                    "In the temple, the acolyte carries the key to the inner sanctum",
                    Target::Person(ACOLYTE),
                );
            }
            return obj(
                "Take the Sphere in the temple",
                Target::Item(tol_amiga::story::SPHERE),
            );
        }
        obj(
            "Take the Medallion",
            Target::Item(tol_amiga::story::MEDALLION),
        )
    }

    /// Where a target is, in tiles of the map (world tiles; dungeons and
    /// the tower top west of the land).
    pub(crate) fn target_tile(&self, t: Target) -> Option<(i64, i64)> {
        match t {
            Target::Person(slot) => {
                let p = &self.people.list[self.people.by_slot(slot)?];
                if p.gone {
                    return None;
                }
                Some((p.x + 1, p.y + 1))
            }
            Target::Item(ty) => {
                let s = self
                    .items
                    .slots
                    .iter()
                    .find(|s| crate::items::base_type(s.ty) == ty)?;
                use tol_amiga::objects::{OWNER_DROPPED, OWNER_MAP};
                if s.x >= 0 && (s.owner == OWNER_MAP || s.owner == OWNER_DROPPED) {
                    return Some((i64::from(s.x), i64::from(s.y)));
                }
                if s.owner >= 0 && s.owner < 0x7F {
                    return self.target_tile(Target::Person(s.owner as usize));
                }
                // Not placed (e.g. dropped with its carrier): where the
                // carrier stood, or where the item started.
                let carrier = match ty {
                    t if t == tol_amiga::story::URN => Some(CHIEFTAIN),
                    tol_amiga::story::NOTE => Some(SPY),
                    tol_amiga::story::SPHERE | tol_amiga::story::MEDALLION => Some(GREY_ABBOT),
                    _ => None,
                };
                if let Some(c) = carrier {
                    if let Some(i) = self.people.by_slot(c) {
                        let p = &self.people.list[i];
                        let (x, y) = if p.gone { p.home } else { (p.x, p.y) };
                        return Some((x + 1, y + 1));
                    }
                }
                None
            }
            Target::Building(slot) => {
                let i = self
                    .world
                    .placements
                    .list
                    .iter()
                    .position(|p| p.slot == slot)?;
                let p = &self.world.placements.list[i];
                let (w, h) = self.world.piece_size(i);
                Some((p.x as i64 + w as i64 / 2, p.y as i64 + h as i64 / 2))
            }
        }
    }
}

/// Explored chunks of the world (fog of war), one bit each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Explored {
    bits: Vec<u8>,
}

impl Default for Explored {
    fn default() -> Explored {
        Explored {
            bits: vec![0; (CHUNKS_X * CHUNKS_Y).div_ceil(8)],
        }
    }
}

impl Explored {
    fn index(cx: i64, cy: i64) -> Option<usize> {
        if cx < 0 || cy < 0 || cx >= CHUNKS_X as i64 || cy >= CHUNKS_Y as i64 {
            return None;
        }
        Some(cy as usize * CHUNKS_X + cx as usize)
    }

    pub fn get(&self, cx: i64, cy: i64) -> bool {
        Self::index(cx, cy).is_some_and(|i| {
            self.bits
                .get(i / 8)
                .is_some_and(|b| b & (1 << (i % 8)) != 0)
        })
    }

    fn set(&mut self, cx: i64, cy: i64) {
        if let Some(i) = Self::index(cx, cy) {
            self.bits[i / 8] |= 1 << (i % 8);
        }
    }

    /// Marks the chunk of tile (tx, ty) and those around it.
    pub fn visit(&mut self, tx: i64, ty: i64) {
        let (cx, cy) = (tx.div_euclid(CHUNK), ty.div_euclid(CHUNK));
        for dy in -1..=1 {
            for dx in -1..=1 {
                self.set(cx + dx, cy + dy);
            }
        }
    }

    /// Whether the chunk holding tile (tx, ty) has been explored.
    pub fn seen(&self, tx: i64, ty: i64) -> bool {
        self.get(tx.div_euclid(CHUNK), ty.div_euclid(CHUNK))
    }

    pub fn to_hex(&self) -> String {
        if self.bits.iter().all(|&b| b == 0) {
            return String::new();
        }
        self.bits.iter().map(|b| format!("{b:02x}")).collect()
    }

    pub fn from_hex(s: &str) -> Explored {
        let mut e = Explored::default();
        for (i, b) in e.bits.iter_mut().enumerate() {
            if let Some(h) = s.get(i * 2..i * 2 + 2) {
                *b = u8::from_str_radix(h, 16).unwrap_or(0);
            }
        }
        e
    }
}

/// A rectangle of the map in tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x0: i64,
    pub y0: i64,
    pub x1: i64,
    pub y1: i64,
}

/// The dungeon areas west of the land (tiles), by area number.
pub fn area_rect(area: u8) -> Option<Area> {
    Some(match area {
        2 => Area {
            x0: 0,
            y0: 1016,
            x1: 256,
            y1: 1137,
        },
        3 => Area {
            x0: 0,
            y0: 1137,
            x1: 192,
            y1: 1284,
        },
        9 => Area {
            x0: 192,
            y0: 1216,
            x1: 256,
            y1: 1284,
        },
        _ => return None,
    })
}

impl Game {
    /// Marks the player's surroundings as explored (outdoors and in the
    /// dungeons; buildings are always shown).
    pub(crate) fn explore_here(&mut self) {
        if self.state.inside.is_none() {
            let (tx, ty) = self.player.tile();
            self.explored.visit(tx, ty);
        }
    }
}

/// A place on the overworld map for a position anywhere on the map:
/// positions in the dungeons and on the tower top become the entrance
/// or the tower that leads there.
pub fn overworld_of(tx: i64, ty: i64, tower: (i64, i64)) -> ((i64, i64), Option<u8>) {
    match area_at(tx, ty) {
        Some(2) => (DUNGEON_WEST, Some(2)),
        Some(3) => (DUNGEON_EAST, Some(3)),
        Some(9) => (tower, Some(9)),
        _ => ((tx, ty), None),
    }
}

/// The overview image of the whole map, one pixel per tile, built once
/// from the player's tiles.
#[derive(Debug, Clone, Default)]
pub struct Overview {
    pub px: Vec<[u8; 3]>,
}

/// How far beyond the land the player can walk (in tiles) the terrain is
/// kept as it is: the shore, the mountain rim and whatever the game's
/// camera could show.
pub const KEEP_MARGIN: u16 = 24;

/// Cleans up the parts of the outdoor map that the player can never
/// reach or see. The outdoor world is a tree of blocks, and the blocks
/// outside the playable land (past the western sea, behind the northern,
/// eastern and southern mountains) point at reused or unused data: the
/// western sea and the east are a jumble of land, roads and rooms, and
/// the north-east and east have blocky copied patches. Those areas are
/// found from reachability, not from fixed positions:
///
/// 1. flood-fill the tiles the player can walk on, starting in the
///    middle of the land;
/// 2. keep everything within [`KEEP_MARGIN`] tiles of that land (shores,
///    mountain rims);
/// 3. split the rest into connected areas; an area that touches the
///    west edge is the western sea, one that touches the north, east or
///    south edge is border land, and an enclosed one (the middle of a
///    lake) is kept;
/// 4. in the western sea everything becomes water, in the border land
///    everything becomes mountain, except mountain and rock that joins
///    up with the mountain rim around the land.
fn clean_unseen(
    px: &mut [[u8; 3]],
    terrain: &[Terrain],
    walk: &[bool],
    width: usize,
    height: usize,
) {
    let x0 = LAND_X0 as usize;
    let idx = |x: usize, y: usize| y * width + x;
    // 1. Reachable land.
    let mut seen = vec![false; width * height];
    let mut queue = std::collections::VecDeque::new();
    let (cx, cy) = (1150usize, 760usize);
    'seed: for r in 0..200usize {
        for y in cy.saturating_sub(r)..(cy + r).min(height) {
            for x in cx.saturating_sub(r)..(cx + r).min(width) {
                if x >= x0 && walk[idx(x, y)] {
                    seen[idx(x, y)] = true;
                    queue.push_back((x, y));
                    break 'seed;
                }
            }
        }
    }
    if queue.is_empty() {
        return;
    }
    let neighbours = |x: usize, y: usize| {
        let mut n = [(0usize, 0usize); 4];
        let mut k = 0;
        if x > x0 {
            n[k] = (x - 1, y);
            k += 1;
        }
        if x + 1 < width {
            n[k] = (x + 1, y);
            k += 1;
        }
        if y > 0 {
            n[k] = (x, y - 1);
            k += 1;
        }
        if y + 1 < height {
            n[k] = (x, y + 1);
            k += 1;
        }
        (n, k)
    };
    while let Some((x, y)) = queue.pop_front() {
        let (n, k) = neighbours(x, y);
        for &(nx, ny) in &n[..k] {
            let j = idx(nx, ny);
            if walk[j] && !seen[j] {
                seen[j] = true;
                queue.push_back((nx, ny));
            }
        }
    }
    // 2. Distance (in steps) from the reachable land.
    let mut dist = vec![u16::MAX; width * height];
    for i in 0..width * height {
        if seen[i] {
            dist[i] = 0;
            queue.push_back((i % width, i / width));
        }
    }
    while let Some((x, y)) = queue.pop_front() {
        let d = dist[idx(x, y)];
        if d >= KEEP_MARGIN {
            continue;
        }
        let (n, k) = neighbours(x, y);
        for &(nx, ny) in &n[..k] {
            let j = idx(nx, ny);
            if dist[j] > d + 1 {
                dist[j] = d + 1;
                queue.push_back((nx, ny));
            }
        }
    }
    let far = |i: usize| dist[i] > KEEP_MARGIN;
    // Mountain and rock joined to the rim around the land (8-connected).
    let rocky = |i: usize| matches!(terrain[i], Terrain::Mountain | Terrain::Rock);
    let mut keep = vec![false; width * height];
    for y in 0..height {
        for x in x0..width {
            let i = idx(x, y);
            if rocky(i) && !far(i) {
                keep[i] = true;
                queue.push_back((x, y));
            }
        }
    }
    while let Some((x, y)) = queue.pop_front() {
        for dy in -1i64..=1 {
            for dx in -1i64..=1 {
                let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                if nx < x0 as i64 || ny < 0 || nx >= width as i64 || ny >= height as i64 {
                    continue;
                }
                let j = idx(nx as usize, ny as usize);
                if rocky(j) && !keep[j] {
                    keep[j] = true;
                    queue.push_back((nx as usize, ny as usize));
                }
            }
        }
    }
    // 3. Connected areas of the far tiles.
    let mut comp = vec![false; width * height];
    for sy in 0..height {
        for sx in x0..width {
            let s = idx(sx, sy);
            if !far(s) || comp[s] {
                continue;
            }
            let mut cells = Vec::new();
            let mut west = false;
            let mut edge = false;
            comp[s] = true;
            queue.push_back((sx, sy));
            while let Some((x, y)) = queue.pop_front() {
                cells.push(idx(x, y));
                west |= x == x0;
                edge |= y == 0 || y + 1 == height || x + 1 == width;
                let (n, k) = neighbours(x, y);
                for &(nx, ny) in &n[..k] {
                    let j = idx(nx, ny);
                    if far(j) && !comp[j] {
                        comp[j] = true;
                        queue.push_back((nx, ny));
                    }
                }
            }
            if !west && !edge {
                // Enclosed far component (e.g. the middle of a lake beyond
                // KEEP_MARGIN from reachable land). Unused Amiga world-tree
                // blocks in the middle of large lakes can contain stray grass
                // rings; if the visible rim surrounding this component is
                // water, fill the enclosed centre cleanly with water.
                let mut water_rim = 0usize;
                let mut other_rim = 0usize;
                for &ci in &cells {
                    let (cx, cy) = (ci % width, ci / width);
                    let (n, k) = neighbours(cx, cy);
                    for &(nx, ny) in &n[..k] {
                        let j = idx(nx, ny);
                        if !far(j) {
                            if matches!(terrain[j], Terrain::Water | Terrain::Shallow) {
                                water_rim += 1;
                            } else {
                                other_rim += 1;
                            }
                        }
                    }
                }
                if water_rim > other_rim {
                    for i in cells {
                        px[i] = Terrain::Water.colour();
                    }
                }
                continue;
            }
            // 4.
            for i in cells {
                if keep[i] {
                    continue;
                }
                px[i] = if west {
                    Terrain::Water.colour()
                } else {
                    BORDER_COLOUR
                };
            }
        }
    }
}

/// Colour of the border land beyond the mountains.
const BORDER_COLOUR: [u8; 3] = [112, 106, 100];

impl Overview {
    pub fn build(w: &Overworld) -> Overview {
        let (width, height) = (2048usize, LAND_H as usize);
        let mut px = vec![[0u8; 3]; width * height];
        let mut terrain = vec![Terrain::Grass; width * height];
        let mut walk = vec![false; width * height];
        for y in 0..LAND_H {
            for x in 0..2048i64 {
                let dungeon = x < LAND_X0;
                let (t, from_piece) = w.tile_with_bank(x, y, None).unwrap_or((0, false));
                let i = (y * 2048 + x) as usize;
                if dungeon {
                    // The dungeons, as stored, with the dungeon tiles.
                    let c = w.tile_colour(t, true);
                    px[i] = [
                        (c[0] as u16 * 3 / 4) as u8,
                        (c[1] as u16 * 3 / 4) as u8,
                        (c[2] as u16 * 3 / 4) as u8,
                    ];
                } else {
                    let solid = w.tile_solid(t);
                    let tr = Terrain::classify(w.tile_colour(t, from_piece), solid);
                    terrain[i] = tr;
                    px[i] = tr.colour();
                    walk[i] = !solid;
                }
            }
        }
        clean_unseen(&mut px, &terrain, &walk, width, height);
        Overview { px }
    }

    pub fn at(&self, x: i64, y: i64) -> [u8; 3] {
        if x < 0 || y < 0 || x >= 2048 || y >= LAND_H || self.px.is_empty() {
            return [0, 0, 0];
        }
        self.px[(y * 2048 + x) as usize]
    }
}

/// A view of the map on the screen: map pixel (sx, sy) shows tile
/// `origin + s * scale`.
#[derive(Debug, Clone)]
pub struct Projection {
    pub origin: (f64, f64),
    pub scale: f64,
    pub at: (i64, i64),
    /// Illustrated map: tiles are first warped to picture pixels, and
    /// `origin` and `scale` are in picture pixels.
    pub warp: Option<crate::mapart::Warp>,
}

impl Projection {
    /// Screen position of a tile's centre.
    pub fn to_screen(&self, tx: i64, ty: i64) -> (i64, i64) {
        if let Some(w) = &self.warp {
            let (ix, iy) = w.map(tx as f64 + 0.5, ty as f64 + 0.5);
            return (
                self.at.0 + ((ix - self.origin.0) / self.scale).floor() as i64,
                self.at.1 + ((iy - self.origin.1) / self.scale).floor() as i64,
            );
        }
        (
            self.at.0 + ((tx as f64 + 0.5 - self.origin.0) / self.scale).floor() as i64,
            self.at.1 + ((ty as f64 + 0.5 - self.origin.1) / self.scale).floor() as i64,
        )
    }
}

/// Top-left of the map area and its size, for a frame.
pub fn map_area(f: &Frame) -> (i64, i64, i64, i64) {
    (2, 11, f.w as i64 - 4, f.h as i64 - 11 - 35)
}

const WHITE: [u8; 3] = [255, 255, 255];
const GOLD: [u8; 3] = [255, 220, 90];
const QUEST: [u8; 3] = [255, 70, 220];
const PANEL: [u8; 3] = [12, 10, 20];

impl Game {
    /// Opens the map, or closes it if it is open.
    pub(crate) fn toggle_map(&mut self) {
        if self.map.is_some() {
            self.map = None;
            return;
        }
        if !self.settings.map
            || self.title
            || self.intro.is_some()
            || self.ending.is_some()
            || self.menu.is_open()
            || self.combat.dead.is_some()
        {
            return;
        }
        self.explore_here();
        let centre = self.player.tile();
        self.map = Some(MapView {
            zoom: 1,
            centre,
            frames: 0,
            interior: true,
        });
    }

    /// Keys and buttons while the map is open. Returns true if handled.
    pub(crate) fn map_nav(&mut self, n: Nav) -> bool {
        let Some(mut m) = self.map else { return false };
        match n {
            Nav::Back => {
                self.map = None;
                return true;
            }
            Nav::Left => m.centre.0 -= 24,
            Nav::Right => m.centre.0 += 24,
            Nav::Up => m.centre.1 -= 24,
            Nav::Down => m.centre.1 += 24,
            Nav::Confirm => m.interior = !m.interior,
        }
        m.centre.0 = m.centre.0.clamp(0, 2047);
        m.centre.1 = m.centre.1.clamp(0, LAND_H - 1);
        self.map = Some(m);
        true
    }

    /// Left click on the map at logical frame point (`x`, `y`): on a
    /// town's marker, fast travel there (when fast travel is allowed);
    /// anywhere else, close the map.
    pub(crate) fn map_click(&mut self, x: i64, y: i64) {
        let Some(m) = self.map else { return };
        let (fw, fh) = self.settings.view.frame_size();
        let f = Frame::new(fw, fh);
        let (ax, ay, aw, ah) = map_area(&f);
        let interior = self.inside_building().is_some_and(|_| m.interior)
            || self.state.dungeon.is_some_and(|_| m.interior);
        if !interior {
            let art = if self.use_original_map() {
                self.map_art.clone()
            } else {
                None
            };
            let warp = art.as_ref().and_then(|a| {
                crate::mapart::Warp::new(a.kind.landmarks(), a.picture.w, a.picture.h)
            });
            let scale = if self.state.inside.is_some() || self.state.dungeon.is_some() {
                ZOOMS[m.zoom.max(1)]
            } else {
                ZOOMS[m.zoom]
            };
            let whole = m.zoom == 0 && self.state.inside.is_none() && self.state.dungeon.is_none();
            let scale = if whole {
                ((2048 - LAND_X0) as f64 / aw as f64).max(LAND_H as f64 / ah as f64)
            } else {
                scale as f64
            };
            let centre = if whole {
                ((2048 + LAND_X0) as f64 / 2.0, LAND_H as f64 / 2.0)
            } else {
                (m.centre.0 as f64, m.centre.1 as f64)
            };
            let mut origin = (
                centre.0 - aw as f64 * scale / 2.0,
                centre.1 - ah as f64 * scale / 2.0,
            );
            if !whole {
                origin.0 = origin.0.clamp(
                    LAND_X0 as f64,
                    (2048.0 - aw as f64 * scale).max(LAND_X0 as f64),
                );
                origin.1 = origin
                    .1
                    .clamp(0.0, (LAND_H as f64 - ah as f64 * scale).max(0.0));
            }
            let mut proj = Projection {
                origin,
                scale,
                at: (ax, ay),
                warp: None,
            };
            if let (Some(a), Some(w)) = (&art, &warp) {
                let (pw, ph) = (a.picture.w as f64, a.picture.h as f64);
                let fit = (pw / aw as f64).max(ph / ah as f64);
                let level = if whole { 0 } else { m.zoom.max(1) };
                let ipp = fit / ART_ZOOMS[level];
                let centre = if whole {
                    (pw / 2.0, ph / 2.0)
                } else {
                    w.map(m.centre.0 as f64, m.centre.1 as f64)
                };
                let place = |c: f64, size: f64, span: f64| {
                    if size <= span * ipp {
                        (size - span * ipp) / 2.0
                    } else {
                        (c - span / 2.0 * ipp).clamp(0.0, size - span * ipp)
                    }
                };
                proj = Projection {
                    origin: (
                        place(centre.0, pw, aw as f64),
                        place(centre.1, ph, ah as f64),
                    ),
                    scale: ipp,
                    at: (ax, ay),
                    warp: Some(w.clone()),
                };
            }
            let mut best: Option<(i64, &'static str)> = None;
            for t in crate::travel::TOWNS {
                let Some((tx, ty)) = crate::travel::area_centre(&self.world, t) else {
                    continue;
                };
                let (sx, sy) = proj.to_screen(tx, ty);
                let d = (sx - x).abs().max((sy - y).abs());
                if d <= 8 && best.map_or(true, |(bd, _)| d < bd) {
                    best = Some((d, t.id));
                }
            }
            if let Some((_, id)) = best {
                if self.settings.fast_travel != crate::settings::FastTravel::Off {
                    self.map = None;
                    self.travel_to(id);
                    return;
                }
            }
        }
        self.map = None;
    }

    /// Zoom in (`dir` > 0) or out.
    pub(crate) fn map_zoom(&mut self, dir: i32) {
        if let Some(m) = &mut self.map {
            m.zoom = (m.zoom as i32 + dir).clamp(0, ZOOMS.len() as i32 - 1) as usize;
            if dir != 0 && m.zoom == 0 {
                // Whole world: no panning needed.
            }
        }
    }

    fn overview(&self) -> &Overview {
        self.world
            .overview
            .get_or_init(|| Overview::build(&self.world))
    }

    fn tower_tile(&self) -> (i64, i64) {
        self.target_tile(Target::Building(TOWER_SLOT))
            .unwrap_or((1112, 344))
    }

    /// The building the player is in, if any.
    fn inside_building(&self) -> Option<Inside> {
        self.state.inside
    }

    pub(crate) fn draw_map(&mut self, f: &mut Frame) {
        let Some(mut m) = self.map else { return };
        m.frames = m.frames.wrapping_add(1);
        self.map = Some(m);
        f.fill_rect(0, 0, f.w, f.h, PANEL);
        let (ax, ay, aw, ah) = map_area(f);
        let blink = (m.frames / 15) % 2 == 0;
        let player = self.player.tile();
        let objective = self.objective();
        let target = objective.target.and_then(|t| self.target_tile(t));
        let tower = self.tower_tile();

        let inside = self.inside_building().filter(|_| m.interior);
        let dungeon = self.state.dungeon.filter(|_| m.interior);
        let mut quest_screen: Option<(i64, i64)> = None;
        let mut edge_from: Option<(i64, i64)> = None;
        let title;

        if let Some(ins) = inside {
            // The interior: the current floor of the building.
            let p = &self.world.placements.list[ins.placement];
            let (pw, ph) = self.world.piece_size(ins.placement);
            let scale = ((pw as f64 / aw as f64).max(ph as f64 / ah as f64)).max(0.25);
            let proj = Projection {
                origin: (
                    pw as f64 / 2.0 - aw as f64 * scale / 2.0,
                    ph as f64 / 2.0 - ah as f64 * scale / 2.0,
                ),
                scale,
                at: (ax, ay),
                warp: None,
            };
            for sy in 0..ah {
                for sx in 0..aw {
                    let lx = (proj.origin.0 + (sx as f64 + 0.5) * scale).floor() as i64;
                    let ly = (proj.origin.1 + (sy as f64 + 0.5) * scale).floor() as i64;
                    if lx < 0 || ly < 0 || lx >= pw as i64 || ly >= ph as i64 {
                        continue;
                    }
                    let t = self
                        .world
                        .piece_tile(ins.placement, ins.layer, lx as usize, ly as usize)
                        .unwrap_or(0);
                    let c = self.world.tile_colour(t, true);
                    f.put((ax + sx) as usize, (ay + sy) as usize, c);
                }
            }
            let local = |t: (i64, i64)| (t.0 - p.x as i64, t.1 - p.y as i64);
            let (px, py) = proj.to_screen_local(local(player));
            if blink {
                marker(f, px, py, self.player.facing, WHITE);
            }
            // The objective: inside this building on this floor, or the
            // way out.
            if let Some(t) = target {
                let slot = p.slot as i16;
                let here = self.target_in_building(objective.target, ins);
                if let Some(tl) = here {
                    let (qx, qy) = proj.to_screen_local(local(tl));
                    quest_screen = Some((qx, qy));
                } else {
                    // Toward the exit: the way the player came in.
                    let _ = (slot, t);
                    let exit = self.building_exit_tile(ins);
                    if let Some(e) = exit {
                        let (ex, ey) = proj.to_screen_local(local(e));
                        arrow_marker(f, ex, ey, GOLD);
                    }
                }
            }
            let floor = (ins.layer as i64 ^ 3) + 1;
            title = format!("Map - {} (floor {floor})", self.place_name());
        } else if let Some(d) = dungeon.and_then(area_rect).map(|r| (dungeon.unwrap(), r)) {
            let (area, r) = d;
            let (rw, rh) = (r.x1 - r.x0, r.y1 - r.y0);
            let scale = (rw as f64 / aw as f64).max(rh as f64 / ah as f64);
            let proj = Projection {
                origin: (
                    r.x0 as f64 + rw as f64 / 2.0 - aw as f64 * scale / 2.0,
                    r.y0 as f64 + rh as f64 / 2.0 - ah as f64 * scale / 2.0,
                ),
                scale,
                at: (ax, ay),
                warp: None,
            };
            let ov = self.overview().clone();
            for sy in 0..ah {
                for sx in 0..aw {
                    let tx = (proj.origin.0 + (sx as f64 + 0.5) * scale).floor() as i64;
                    let ty = (proj.origin.1 + (sy as f64 + 0.5) * scale).floor() as i64;
                    if tx < r.x0 || ty < r.y0 || tx >= r.x1 || ty >= r.y1 {
                        continue;
                    }
                    f.put((ax + sx) as usize, (ay + sy) as usize, ov.at(tx, ty));
                }
            }
            let (px, py) = proj.to_screen(player.0, player.1);
            if blink {
                marker(f, px, py, self.player.facing, WHITE);
            }
            if let Some(t) = target {
                if area_at(t.0, t.1) == Some(area) {
                    quest_screen = Some(proj.to_screen(t.0, t.1));
                } else {
                    // The way out: the stairs.
                    if let Some(st) = self.area_exit(area) {
                        let (ex, ey) = proj.to_screen(st.0, st.1);
                        arrow_marker(f, ex, ey, GOLD);
                    }
                }
            }
            title = match area {
                9 => "Map - the tower top".to_string(),
                2 => "Map - the western dungeon".to_string(),
                _ => "Map - the eastern dungeon".to_string(),
            };
        } else {
            // The overworld.
            let art = if self.use_original_map() {
                self.map_art.clone()
            } else {
                None
            };
            let warp = art.as_ref().and_then(|a| {
                crate::mapart::Warp::new(a.kind.landmarks(), a.picture.w, a.picture.h)
            });
            let scale = if self.state.inside.is_some() || self.state.dungeon.is_some() {
                ZOOMS[m.zoom.max(1)]
            } else {
                ZOOMS[m.zoom]
            };
            let whole = m.zoom == 0 && self.state.inside.is_none() && self.state.dungeon.is_none();
            let scale = if whole {
                ((2048 - LAND_X0) as f64 / aw as f64).max(LAND_H as f64 / ah as f64)
            } else {
                scale as f64
            };
            let centre = if whole {
                ((2048 + LAND_X0) as f64 / 2.0, LAND_H as f64 / 2.0)
            } else {
                (m.centre.0 as f64, m.centre.1 as f64)
            };
            let mut origin = (
                centre.0 - aw as f64 * scale / 2.0,
                centre.1 - ah as f64 * scale / 2.0,
            );
            if !whole {
                origin.0 = origin.0.clamp(
                    LAND_X0 as f64,
                    (2048.0 - aw as f64 * scale).max(LAND_X0 as f64),
                );
                origin.1 = origin
                    .1
                    .clamp(0.0, (LAND_H as f64 - ah as f64 * scale).max(0.0));
            }
            let mut proj = Projection {
                origin,
                scale,
                at: (ax, ay),
                warp: None,
            };
            // The illustrated map is viewed in its own pixels: the whole
            // picture fitted into the map area (letterboxed, never
            // cropped), then 2x and 3x that size.
            let art_view = match (&art, &warp) {
                (Some(a), Some(w)) => {
                    let (pw, ph) = (a.picture.w as f64, a.picture.h as f64);
                    let fit = (pw / aw as f64).max(ph / ah as f64);
                    let level = if whole { 0 } else { m.zoom.max(1) };
                    let ipp = fit / ART_ZOOMS[level];
                    let centre = if whole {
                        (pw / 2.0, ph / 2.0)
                    } else {
                        w.map(m.centre.0 as f64, m.centre.1 as f64)
                    };
                    let place = |c: f64, size: f64, span: f64| {
                        if size <= span * ipp {
                            (size - span * ipp) / 2.0
                        } else {
                            (c - span / 2.0 * ipp).clamp(0.0, size - span * ipp)
                        }
                    };
                    let o = (
                        place(centre.0, pw, aw as f64),
                        place(centre.1, ph, ah as f64),
                    );
                    proj = Projection {
                        origin: o,
                        scale: ipp,
                        at: (ax, ay),
                        warp: Some(w.clone()),
                    };
                    Some((o, ipp))
                }
                _ => None,
            };
            let ov = self.overview().clone();
            let fog = self.settings.map_explored_only;
            if let (Some(a), Some(w), Some((o, ipp))) = (&art, &warp, art_view) {
                // Picture pixels covered by one screen pixel.
                let n = (ipp.round() as i64).clamp(1, 4);
                for sy in 0..ah {
                    for sx in 0..aw {
                        let ix = o.0 + (sx as f64 + 0.5) * ipp;
                        let iy = o.1 + (sy as f64 + 0.5) * ipp;
                        if ix < 0.0
                            || iy < 0.0
                            || ix >= a.picture.w as f64
                            || iy >= a.picture.h as f64
                        {
                            continue;
                        }
                        let mut c = if n > 1 {
                            let mut acc = [0u32; 3];
                            for j in 0..n {
                                for i in 0..n {
                                    let px = ix + ((i as f64 + 0.5) / n as f64 - 0.5) * ipp;
                                    let py = iy + ((j as f64 + 0.5) / n as f64 - 0.5) * ipp;
                                    let c = a.picture.sample(px, py);
                                    for k in 0..3 {
                                        acc[k] += c[k] as u32;
                                    }
                                }
                            }
                            [
                                (acc[0] / (n * n) as u32) as u8,
                                (acc[1] / (n * n) as u32) as u8,
                                (acc[2] / (n * n) as u32) as u8,
                            ]
                        } else {
                            a.picture.sample(ix, iy)
                        };
                        if fog || self.map_check {
                            let (tx, ty) = w.unmap(ix, iy);
                            let (tx, ty) = (tx.floor() as i64, ty.floor() as i64);
                            if fog && !self.explored.seen(tx, ty) {
                                c = [22, 20, 30];
                            } else if self.map_check
                                && (sx + sy) % 2 == 0
                                && (LAND_X0..2048).contains(&tx)
                                && (0..LAND_H).contains(&ty)
                            {
                                c = ov.at(tx, ty);
                            }
                        }
                        f.put((ax + sx) as usize, (ay + sy) as usize, c);
                    }
                }
            }
            for sy in 0..ah {
                if art_view.is_some() {
                    break;
                }
                for sx in 0..aw {
                    let tx = (origin.0 + (sx as f64 + 0.5) * scale).floor() as i64;
                    let ty = (origin.1 + (sy as f64 + 0.5) * scale).floor() as i64;
                    if !(LAND_X0..2048).contains(&tx) || !(0..LAND_H).contains(&ty) {
                        continue;
                    }
                    let c = if fog && !self.explored.seen(tx, ty) {
                        [22, 20, 30]
                    } else if let (Some(art), Some(warp)) = (&art, &warp) {
                        // The middle of this pixel, and of the one to the
                        // right and below, to average the picture over
                        // the pixel when it is shrunk.
                        let cx = origin.0 + (sx as f64 + 0.5) * scale;
                        let cy = origin.1 + (sy as f64 + 0.5) * scale;
                        let (ix, iy) = warp.map(cx, cy);
                        let (rx, ry) = warp.map(cx + scale, cy);
                        let (bx, by) = warp.map(cx, cy + scale);
                        let step = ((rx - ix).hypot(ry - iy)).max((bx - ix).hypot(by - iy));
                        let n = (step.round() as i64).clamp(1, 4);
                        let mut acc = [0u32; 3];
                        for j in 0..n {
                            for i in 0..n {
                                let ox = (i as f64 + 0.5) / n as f64 - 0.5;
                                let oy = (j as f64 + 0.5) / n as f64 - 0.5;
                                let px = ix + ox * (rx - ix) + oy * (bx - ix);
                                let py = iy + ox * (ry - iy) + oy * (by - iy);
                                let c = if px < 0.0
                                    || py < 0.0
                                    || px >= art.picture.w as f64
                                    || py >= art.picture.h as f64
                                {
                                    PANEL
                                } else {
                                    art.picture.sample(px, py)
                                };
                                for k in 0..3 {
                                    acc[k] += c[k] as u32;
                                }
                            }
                        }
                        [
                            (acc[0] / (n * n) as u32) as u8,
                            (acc[1] / (n * n) as u32) as u8,
                            (acc[2] / (n * n) as u32) as u8,
                        ]
                    } else if scale > 1.5 {
                        // Shrunk: average the tiles this pixel covers, so
                        // forests and shores stay even instead of speckled.
                        let x0 = (origin.0 + sx as f64 * scale).floor() as i64;
                        let x1 = (origin.0 + (sx + 1) as f64 * scale).floor() as i64;
                        let y0 = (origin.1 + sy as f64 * scale).floor() as i64;
                        let y1 = (origin.1 + (sy + 1) as f64 * scale).floor() as i64;
                        let mut acc = [0u32; 3];
                        let mut n = 0u32;
                        for ty in y0..y1.max(y0 + 1) {
                            for tx in x0..x1.max(x0 + 1) {
                                if !(LAND_X0..2048).contains(&tx) || !(0..LAND_H).contains(&ty) {
                                    continue;
                                }
                                let c = ov.at(tx, ty);
                                for k in 0..3 {
                                    acc[k] += c[k] as u32;
                                }
                                n += 1;
                            }
                        }
                        if n == 0 {
                            continue;
                        }
                        [(acc[0] / n) as u8, (acc[1] / n) as u8, (acc[2] / n) as u8]
                    } else {
                        ov.at(tx, ty)
                    };
                    f.put((ax + sx) as usize, (ay + sy) as usize, c);
                }
            }
            // Check overlay: the generated overview, half transparent.
            if self.map_check && art_view.is_none() {
                for sy in 0..ah {
                    for sx in 0..aw {
                        let tx = (origin.0 + (sx as f64 + 0.5) * scale).floor() as i64;
                        let ty = (origin.1 + (sy as f64 + 0.5) * scale).floor() as i64;
                        if !(LAND_X0..2048).contains(&tx) || !(0..LAND_H).contains(&ty) {
                            continue;
                        }
                        if (sx + sy) % 2 == 0 {
                            f.put((ax + sx) as usize, (ay + sy) as usize, ov.at(tx, ty));
                        }
                    }
                }
            }
            if self.map_check {
                let mut spots: Vec<(i64, i64)> = Vec::new();
                for t in crate::travel::TOWNS {
                    if let Some(b) = crate::travel::area_centre(&self.world, t) {
                        spots.push(b);
                    }
                }
                spots.push(tower);
                for t in [Target::Building(46), Target::Building(PRISON_SLOT)] {
                    spots.extend(self.target_tile(t));
                }
                spots.push(DUNGEON_WEST);
                spots.push(DUNGEON_EAST);
                for (tx, ty) in spots {
                    let (sx, sy) = proj.to_screen(tx, ty);
                    for k in -4..=4i64 {
                        if k.abs() > 1 {
                            put(f, sx + k, sy, [255, 0, 0]);
                            put(f, sx, sy + k, [255, 0, 0]);
                        }
                    }
                }
            }
            // Labels.
            let mut labels: Vec<((i64, i64), &str)> = Vec::new();
            // The illustration has its own names for the towns.
            if art.is_none() {
                for t in crate::travel::TOWNS {
                    if let Some(b) = crate::travel::area_centre(&self.world, t) {
                        labels.push((b, t.name));
                    }
                }
            }
            // On the illustration these labels would cover the art.
            if art.is_none() || self.settings.map_labels {
                labels.push((tower, "Tower"));
                if let Some(t) = self.target_tile(Target::Building(46)) {
                    labels.push((t, "Temple"));
                }
                if let Some(t) = self.target_tile(Target::Building(PRISON_SLOT)) {
                    labels.push((t, "Shadowpeak"));
                }
                labels.push((DUNGEON_WEST, "W dungeon"));
                labels.push((DUNGEON_EAST, "E dungeon"));
            }
            let mut placed: Vec<(i64, i64, i64, i64)> = Vec::new();
            for ((tx, ty), name) in labels {
                if fog && !self.explored.seen(tx, ty) {
                    continue;
                }
                let (sx, sy) = proj.to_screen(tx, ty);
                if sx < ax || sx >= ax + aw || sy < ay || sy >= ay + ah {
                    continue;
                }
                let w = name.len() as i64 * 6;
                let xc = (sx - w / 2).clamp(ax, ax + aw - w);
                // Below the spot, or above it if that would overlap.
                let hit = |x: i64, y: i64| {
                    placed
                        .iter()
                        .any(|&(a, b, c, d)| x < c && a < x + w && y < d && b < y + 8)
                };
                let fits = |x: i64, y: i64| {
                    !hit(x, y) && x >= ax && x + w <= ax + aw && y >= ay && y + 8 <= ay + ah
                };
                let side = w / 2 + 4;
                let Some((x, y)) = [
                    (xc, sy + 3),
                    (xc, sy - 10),
                    (xc, sy + 12),
                    (xc, sy - 19),
                    (xc + side, sy - 3),
                    (xc - side, sy - 3),
                ]
                .into_iter()
                .find(|&(x, y)| fits(x, y)) else {
                    continue;
                };
                placed.push((x, y, x + w, y + 8));
                for (ox, oy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    f.text(
                        (x + ox).max(0) as usize,
                        (y + oy).max(0) as usize,
                        name,
                        [0, 0, 0],
                    );
                }
                f.text(x as usize, y as usize, name, [240, 240, 220]);
            }
            // Player: in a building or dungeon, its place on the map.
            let (pt, _) = if let Some(ins) = self.state.inside {
                let p = &self.world.placements.list[ins.placement];
                let (w, h) = self.world.piece_size(ins.placement);
                ((p.x as i64 + w as i64 / 2, p.y as i64 + h as i64 / 2), None)
            } else {
                overworld_of(player.0, player.1, tower)
            };
            let (px, py) = proj.to_screen(pt.0, pt.1);
            if blink {
                marker(f, px, py, self.player.facing, WHITE);
            }
            if let Some(t) = target {
                let (qt, _) = overworld_of(t.0, t.1, tower);
                let (qx, qy) = proj.to_screen(qt.0, qt.1);
                quest_screen = Some((qx, qy));
                edge_from = Some((px, py));
            }
            title = if whole {
                "Map - Albareth".to_string()
            } else if art_view.is_some() {
                format!("Map - nearby (x{})", m.zoom.max(1))
            } else {
                format!("Map - nearby (x{})", 8 / ZOOMS[m.zoom.max(1)] * 2)
            };
        }

        // The quest marker, or an arrow at the edge if it is off screen.
        if let Some((qx, qy)) = quest_screen {
            let inside_view = qx >= ax + 3 && qx < ax + aw - 3 && qy >= ay + 3 && qy < ay + ah - 3;
            if inside_view {
                quest_marker(f, qx, qy, blink);
            } else {
                let cx = qx.clamp(ax + 5, ax + aw - 6);
                let cy = qy.clamp(ay + 5, ay + ah - 6);
                edge_arrow(f, cx, cy, qx - cx, qy - cy);
                let _ = edge_from;
            }
        }

        // Header and footer.
        f.text(4, 2, &title, GOLD);
        let quest_line = if objective.target.is_some() {
            format!("Current quest: {}", objective.text)
        } else {
            format!("Quest: {}", objective.text)
        };
        let cols = (f.w - 8) / 6;
        let mut lines: Vec<String> = vec![String::new()];
        for word in quest_line.split(' ') {
            let cur = lines.last_mut().unwrap();
            if !cur.is_empty() && cur.chars().count() + 1 + word.chars().count() > cols {
                lines.push(word.to_string());
            } else {
                if !cur.is_empty() {
                    cur.push(' ');
                }
                cur.push_str(word);
            }
        }
        lines.truncate(2);
        f.fill_rect(0, f.h - 34, f.w, 34, PANEL);
        let top = if lines.len() > 1 { f.h - 32 } else { f.h - 28 };
        for (i, l) in lines.iter().enumerate() {
            f.text(4, top + i * 9, l, QUEST);
        }
        let hints = self.map_hint();
        let hy = f.h - 10;
        f.text(4, hy, &hints, [170, 170, 190]);
        if f.w >= 384 {
            // Legend, right-aligned on the hint line when there is room.
            let legend: [(&str, u8); 3] = [("you", 0), ("quest", 1), ("exit", 2)];
            let total: i64 = legend
                .iter()
                .map(|(t, _)| 10 + t.len() as i64 * 6 + 6)
                .sum();
            let mut lx = f.w as i64 - 2 - total;
            for (t, kind) in legend {
                let cy = hy as i64 + 3;
                match kind {
                    0 => marker(f, lx + 3, cy, Facing::Right, WHITE),
                    1 => quest_marker(f, lx + 3, cy, true),
                    _ => arrow_marker(f, lx + 3, cy, GOLD),
                }
                f.text((lx + 9) as usize, hy, t, [200, 200, 210]);
                lx += 10 + t.len() as i64 * 6 + 6;
            }
        }
    }

    fn map_hint(&self) -> String {
        use crate::controls::Prompt;
        let back = self.prompt(Prompt::Back);
        let map = match self.device {
            crate::pad::Device::Keyboard => self
                .settings
                .keys
                .map
                .split(',')
                .next()
                .unwrap_or("M")
                .trim()
                .to_string(),
            crate::pad::Device::Pad(_) => {
                let fam = self.prompt_family().unwrap_or(crate::pad::Family::Xbox);
                self.settings
                    .pad
                    .get(crate::pad::Action::Map)
                    .first()
                    .map_or("Back".to_string(), |&b| fam.label(b).to_string())
            }
        };
        let zoom = match self.device {
            crate::pad::Device::Keyboard => "-/+ zoom",
            crate::pad::Device::Pad(_) => "LB/RB zoom",
        };
        let style = if self.map_art.is_none() {
            String::new()
        } else {
            match self.device {
                crate::pad::Device::Keyboard => "  V style".to_string(),
                crate::pad::Device::Pad(_) => {
                    let fam = self.prompt_family().unwrap_or(crate::pad::Family::Xbox);
                    format!("  {} style", fam.label(crate::pad::Button::LeftTrigger))
                }
            }
        };
        let hint = format!("{zoom}  arrows pan{style}  {map}/{back} close");
        hint.chars()
            .take((self.settings.view.frame_size().0 - 8) / 6)
            .collect()
    }
}

impl Projection {
    fn to_screen_local(&self, t: (i64, i64)) -> (i64, i64) {
        self.to_screen(t.0, t.1)
    }
}

/// The player marker: a white dot with a spike toward the facing.
fn marker(f: &mut Frame, x: i64, y: i64, facing: Facing, c: [u8; 3]) {
    for dy in -1..=1 {
        for dx in -1..=1 {
            put(f, x + dx, y + dy, c);
        }
    }
    let (dx, dy) = match facing {
        Facing::Up => (0, -1),
        Facing::Down => (0, 1),
        Facing::Left => (-1, 0),
        Facing::Right => (1, 0),
    };
    for k in 2..=4 {
        put(f, x + dx * k, y + dy * k, c);
        if dx == 0 {
            put(f, x - (4 - k) / 2, y + dy * k, c);
        }
    }
    for dy in -2..=2i64 {
        for dx in -2..=2i64 {
            if (dx.abs() == 2 || dy.abs() == 2) && (dx == 0 || dy == 0 || dx.abs() == dy.abs()) {
                put(f, x + dx, y + dy, [0, 0, 0]);
            }
        }
    }
}

fn quest_marker(f: &mut Frame, x: i64, y: i64, blink: bool) {
    let c = if blink { QUEST } else { GOLD };
    for k in -3..=3i64 {
        put(f, x + k, y, c);
        put(f, x, y + k, c);
    }
    for k in -1..=1i64 {
        put(f, x + k, y + k, c);
        put(f, x + k, y - k, c);
    }
}

fn arrow_marker(f: &mut Frame, x: i64, y: i64, c: [u8; 3]) {
    for dy in -2..=2i64 {
        for dx in -2..=2i64 {
            if dx.abs() + dy.abs() <= 2 {
                put(f, x + dx, y + dy, c);
            }
        }
    }
}

/// An arrow at (x, y) pointing along (dx, dy).
fn edge_arrow(f: &mut Frame, x: i64, y: i64, dx: i64, dy: i64) {
    let (sx, sy) = (dx.signum(), dy.signum());
    for k in -3..=3i64 {
        let (px, py) = (x + sx * k, y + sy * k);
        put(f, px, py, QUEST);
        // wings
        if k < 2 {
            put(f, px - sy, py - sx, QUEST);
            put(f, px + sy, py + sx, QUEST);
        }
    }
}

fn put(f: &mut Frame, x: i64, y: i64, c: [u8; 3]) {
    if x >= 0 && y >= 0 {
        f.put(x as usize, y as usize, c);
    }
}

/// Where a quest target is: tile, building slot (-1 outdoors) and layer.
type Located = ((i64, i64), i16, i16);

impl Game {
    fn locate(&self, t: Target) -> Option<Located> {
        match t {
            Target::Person(slot) => {
                let p = &self.people.list[self.people.by_slot(slot)?];
                if p.gone {
                    return None;
                }
                Some(((p.x + 1, p.y + 1), p.building, p.layer))
            }
            Target::Item(ty) => {
                let s = self
                    .items
                    .slots
                    .iter()
                    .find(|s| crate::items::base_type(s.ty) == ty)?;
                use tol_amiga::objects::{OWNER_DROPPED, OWNER_MAP};
                if s.x >= 0 && (s.owner == OWNER_MAP || s.owner == OWNER_DROPPED) {
                    return Some(((i64::from(s.x), i64::from(s.y)), s.building, s.layer));
                }
                if s.owner >= 0 && s.owner < 0x7F {
                    return self.locate(Target::Person(s.owner as usize));
                }
                None
            }
            Target::Building(slot) => self.target_tile(t).map(|p| (p, slot as i16, 0)),
        }
    }

    /// The objective's tile if it is in building `ins` on the shown floor.
    fn target_in_building(&self, t: Option<Target>, ins: Inside) -> Option<(i64, i64)> {
        let (tile, bldg, layer) = self.locate(t?)?;
        let slot = self.world.placements.list[ins.placement].slot as i16;
        if bldg != slot {
            return None;
        }
        // Layer -1 means "any floor" in the object tables.
        if layer >= 0 && layer as usize != ins.layer && self.world.layers(ins.placement) > 1 {
            let _ = layer;
            return None;
        }
        Some(tile)
    }

    /// Exit or stairs tiles of a placement's floor, in world tiles.
    fn floor_tiles_with(&self, ins: Inside, want: &[tol_amiga::maps::Attr]) -> Vec<(i64, i64)> {
        let p = &self.world.placements.list[ins.placement];
        let (w, h) = self.world.piece_size(ins.placement);
        let mut out = Vec::new();
        for ly in 0..h as i64 {
            for lx in 0..w as i64 {
                let (tx, ty) = (p.x as i64 + lx, p.y as i64 + ly);
                let a = tol_amiga::maps::Attr::from_value(self.world.attr_view(
                    tx,
                    ty,
                    Some(ins),
                    false,
                ));
                if want.contains(&a) {
                    out.push((tx, ty));
                }
            }
        }
        out
    }

    /// The way out of the building toward the objective: a door or exit
    /// on the ground floor, otherwise stairs toward the ground floor.
    pub(crate) fn building_exit_tile(&self, ins: Inside) -> Option<(i64, i64)> {
        use tol_amiga::maps::Attr;
        let p = &self.world.placements.list[ins.placement];
        let ground = (self.world.placements.entry_layer[p.piece] as usize)
            .min(self.world.layers(ins.placement).saturating_sub(1));
        let want: &[Attr] = if ins.layer == ground {
            &[Attr::Door, Attr::Exit]
        } else if ins.layer < ground {
            &[Attr::StairsDown]
        } else {
            &[Attr::StairsUp]
        };
        let mut tiles = self.floor_tiles_with(ins, want);
        if tiles.is_empty() {
            // Some floors have no stairs of that kind: the upstairs of
            // the Ganestor inn (layer 0) is left through its doors.
            tiles = self.floor_tiles_with(
                ins,
                &[Attr::Door, Attr::Exit, Attr::StairsUp, Attr::StairsDown],
            );
        }
        let here = self.player.tile();
        tiles
            .into_iter()
            .min_by_key(|t| (t.0 - here.0).abs() + (t.1 - here.1).abs())
    }

    /// The stairs out of a dungeon area, nearest to the player.
    fn area_exit(&self, area: u8) -> Option<(i64, i64)> {
        let r = area_rect(area)?;
        let mut best: Option<(i64, (i64, i64))> = None;
        let here = self.player.tile();
        for ty in r.y0..r.y1 {
            for tx in r.x0..r.x1 {
                let a = tol_amiga::maps::Attr::from_value(self.world.attr_view(tx, ty, None, true));
                if matches!(
                    a,
                    tol_amiga::maps::Attr::StairsUp | tol_amiga::maps::Attr::StairsDown
                ) {
                    let d = (tx - here.0).abs() + (ty - here.1).abs();
                    if best.map_or(true, |(bd, _)| d < bd) {
                        best = Some((d, (tx, ty)));
                    }
                }
            }
        }
        best.map(|(_, t)| t)
    }
}

impl Game {
    /// Whether `k` is the map key.
    pub(crate) fn is_map_key(&self, k: sdl2::keyboard::Keycode) -> bool {
        key_list(&self.settings.keys.map).contains(&k)
    }

    /// A key while the map is open.
    pub(crate) fn map_key(&mut self, k: sdl2::keyboard::Keycode, repeat: bool) {
        use sdl2::keyboard::Keycode as K;
        let keys = KeyLists {
            up: key_list(&self.settings.keys.up),
            down: key_list(&self.settings.keys.down),
            left: key_list(&self.settings.keys.left),
            right: key_list(&self.settings.keys.right),
            attack: key_list(&self.settings.keys.attack),
            command: key_list(&self.settings.keys.command),
            pause: key_list(&self.settings.keys.pause),
        };
        if self.is_map_key(k) {
            if !repeat {
                self.map = None;
            }
            return;
        }
        let n = if keys.up.contains(&k) {
            Some(Nav::Up)
        } else if keys.down.contains(&k) {
            Some(Nav::Down)
        } else if keys.left.contains(&k) {
            Some(Nav::Left)
        } else if keys.right.contains(&k) {
            Some(Nav::Right)
        } else if keys.pause.contains(&k) || keys.command.contains(&k) || k == K::Escape {
            Some(Nav::Back)
        } else if keys.attack.contains(&k) {
            Some(Nav::Confirm)
        } else {
            None
        };
        if let Some(n) = n {
            self.map_nav(n);
            return;
        }
        if repeat {
            return;
        }
        match k {
            K::Minus | K::KpMinus => self.map_zoom(-1),
            K::Equals | K::Plus | K::KpPlus => self.map_zoom(1),
            K::V => self.toggle_map_style(),
            _ => {}
        }
    }

    /// A pad button while the map is open. Returns true if handled.
    pub(crate) fn map_button(&mut self, b: crate::pad::Button) -> bool {
        use crate::pad::{Action, Button};
        if self.map.is_none() {
            return false;
        }
        let act = self.settings.pad.action(b);
        if act == Some(Action::Map)
            || act == Some(Action::Command)
            || act == Some(Action::Pause)
            || b == Button::B
            || b == Button::Start
        {
            self.map = None;
            return true;
        }
        match b {
            Button::LeftShoulder => self.map_zoom(-1),
            Button::RightShoulder => self.map_zoom(1),
            Button::LeftTrigger => self.toggle_map_style(),
            _ => {
                if let Some(n) = b.dpad() {
                    self.map_nav(n);
                } else if act == Some(Action::Attack) {
                    self.map_nav(Nav::Confirm);
                }
            }
        }
        true
    }
}

struct KeyLists {
    up: Vec<sdl2::keyboard::Keycode>,
    down: Vec<sdl2::keyboard::Keycode>,
    left: Vec<sdl2::keyboard::Keycode>,
    right: Vec<sdl2::keyboard::Keycode>,
    attack: Vec<sdl2::keyboard::Keycode>,
    command: Vec<sdl2::keyboard::Keycode>,
    pause: Vec<sdl2::keyboard::Keycode>,
}

/// SDL key names separated by commas.
pub fn key_list(list: &str) -> Vec<sdl2::keyboard::Keycode> {
    list.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .filter_map(sdl2::keyboard::Keycode::from_name)
        .collect()
}

/// Centre of the quest compass HUD widget (radius 6), placed to the left
/// of the health candle (centred at `w - 10`, saucer spanning
/// `w - 16..=w - 4`) and below the 9-pixel status bar so it never
/// overlaps either.
pub(crate) fn quest_compass_centre(w: usize) -> (i64, i64) {
    (w as i64 - 28, 18)
}

impl Game {
    /// The optional compass on the play screen: a small arrow at the
    /// right edge pointing toward the current objective.
    pub(crate) fn draw_compass(&mut self, f: &mut Frame) {
        if !self.settings.quest_compass || !self.settings.map || self.menu.is_open() {
            return;
        }
        let Some(t) = self.objective().target.and_then(|t| self.target_tile(t)) else {
            return;
        };
        let tower = self.tower_tile();
        let (goal, _) = overworld_of(t.0, t.1, tower);
        let from = if let Some(ins) = self.state.inside {
            let p = &self.world.placements.list[ins.placement];
            let (w, h) = self.world.piece_size(ins.placement);
            (p.x as i64 + w as i64 / 2, p.y as i64 + h as i64 / 2)
        } else {
            overworld_of(self.player.tile().0, self.player.tile().1, tower).0
        };
        let (dx, dy) = (goal.0 - from.0, goal.1 - from.1);
        let len = ((dx * dx + dy * dy) as f64).sqrt();
        let (cx, cy) = quest_compass_centre(f.w);
        for dy2 in -6..=6i64 {
            for dx2 in -6..=6i64 {
                if dx2 * dx2 + dy2 * dy2 <= 36 {
                    put(f, cx + dx2, cy + dy2, [20, 16, 28]);
                }
            }
        }
        if len < 6.0 {
            quest_marker(f, cx, cy, true);
            return;
        }
        let (ux, uy) = (dx as f64 / len, dy as f64 / len);
        for k in -4..=4 {
            let x = cx + (ux * k as f64).round() as i64;
            let y = cy + (uy * k as f64).round() as i64;
            put(f, x, y, QUEST);
            if k < 3 {
                put(f, x + (uy.round() as i64), y - (ux.round() as i64), QUEST);
                put(f, x - (uy.round() as i64), y + (ux.round() as i64), QUEST);
            }
        }
    }
}

#[cfg(test)]
mod mapping_tests {
    use super::*;

    #[test]
    fn marker_coordinates_map_to_the_screen() {
        // Whole world: land x 256..2048, y 0..1536 in a 316x162 area.
        let scale = (1792.0f64 / 316.0).max(1536.0 / 162.0);
        let p = Projection {
            origin: (1152.0 - 316.0 * scale / 2.0, 768.0 - 1536.0 / 2.0),
            scale,
            at: (2, 11),
            warp: None,
        };
        let (cx, cy) = p.to_screen(1151, 767);
        assert!((cx - (2 + 158)).abs() <= 1, "{cx}");
        assert!((cy - (11 + 81)).abs() <= 1, "{cy}");
        // One screen pixel is `scale` tiles.
        let (ax, _) = p.to_screen(1151 + scale.round() as i64 * 10, 767);
        assert!((ax - cx - 10).abs() <= 1);
        // Closer zoom: 2 tiles per pixel, centred on the player.
        let p = Projection {
            origin: (600.0 - 100.0, 500.0 - 50.0),
            scale: 2.0,
            at: (2, 11),
            warp: None,
        };
        assert_eq!(p.to_screen(600, 500), (2 + 50, 11 + 25));
        assert_eq!(p.to_screen(590, 490), (2 + 45, 11 + 20));
    }

    #[test]
    fn dungeon_positions_map_to_their_entrances() {
        let tower = (1112, 344);
        assert_eq!(overworld_of(109, 1109, tower), (DUNGEON_WEST, Some(2)));
        assert_eq!(overworld_of(41, 1156, tower), (DUNGEON_EAST, Some(3)));
        assert_eq!(overworld_of(221, 1236, tower), (tower, Some(9)));
        assert_eq!(overworld_of(700, 600, tower), ((700, 600), None));
    }

    #[test]
    fn explored_chunks_round_trip_through_hex() {
        let mut e = Explored::default();
        assert_eq!(e.to_hex(), "");
        assert!(!e.seen(600, 600));
        e.visit(600, 600);
        assert!(e.seen(600, 600));
        assert!(e.seen(600 - 32, 600 + 32), "neighbours are revealed too");
        assert!(!e.seen(600 + 96, 600));
        let hex = e.to_hex();
        assert_eq!(hex.len(), (CHUNKS_X * CHUNKS_Y).div_ceil(8) * 2);
        assert_eq!(Explored::from_hex(&hex), e);
        // Old saves have no explored data: nothing explored, no panic.
        assert_eq!(Explored::from_hex(""), Explored::default());
        assert_eq!(Explored::from_hex("zz"), Explored::default());
        // Edges of the map.
        let mut e = Explored::default();
        e.visit(0, 0);
        e.visit(2047, 1535);
        assert!(e.seen(0, 0) && e.seen(2047, 1535));
    }

    #[test]
    fn map_key_lists() {
        use sdl2::keyboard::Keycode;
        assert_eq!(key_list("M"), vec![Keycode::M]);
        assert_eq!(key_list("M, Tab"), vec![Keycode::M, Keycode::Tab]);
        assert!(key_list("").is_empty());
    }
}

impl Game {
    /// Looks for the illustrated map among the player's files.
    pub(crate) fn load_map_art(&mut self, amiga: Option<&std::path::Path>) {
        let explicit = self.map_image_arg.clone().or_else(|| {
            let s = self.settings.map_image.trim();
            (!s.is_empty()).then(|| std::path::PathBuf::from(s))
        });
        let (art, notes) = crate::mapart::find(explicit.as_deref(), amiga);
        for n in notes {
            eprintln!("tol: {n}");
        }
        if let (Some(a), true) = (&art, std::env::var_os("TOL_MAP_VERBOSE").is_some()) {
            eprintln!("tol: illustrated map: {}", a.path.display());
        }
        self.map_art = art.map(std::rc::Rc::new);
    }

    /// Whether the map screen draws the illustration.
    pub(crate) fn use_original_map(&self) -> bool {
        self.settings.map_original && self.map_art.is_some()
    }

    /// Switches between the illustrated and the generated map.
    pub(crate) fn toggle_map_style(&mut self) {
        if self.map_art.is_some() {
            self.settings.map_original = !self.settings.map_original;
        }
    }
}
