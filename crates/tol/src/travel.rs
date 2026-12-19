//! Fast travel between the main locations (NES QoL items 11 and 15:
//! less walking, and the green scroll's teleport). Off in the Classic
//! settings; by default only places already visited can be chosen.
//!
//! The towns are groups of building placements from `AM-GAME`. Their
//! names come from matching the positions against the map that comes
//! with the game (the WHDLoad `Map` picture); see docs/nes-qol.md.

use crate::game::{nearest_free, Player, Terrain, TILE_PX};
use crate::world::Overworld;
use tol_amiga::maps::Attr;

pub struct Town {
    pub id: &'static str,
    pub name: &'static str,
    /// Placement slot numbers (`Placement::slot`) of its buildings.
    pub slots: &'static [usize],
    /// The building whose door the traveller arrives at.
    pub arrive_at: usize,
}

pub const TOWNS: &[Town] = &[
    Town {
        id: "eralan",
        name: "Eralan",
        slots: &[0, 1, 4, 20, 21, 22, 24, 27, 38],
        arrive_at: 0,
    },
    Town {
        id: "lankwell",
        name: "Lankwell",
        slots: &[2, 3, 23, 25, 26, 39, 44],
        arrive_at: 3,
    },
    Town {
        id: "rhyder",
        name: "Rhyder",
        slots: &[7, 8, 9, 29, 30],
        arrive_at: 29,
    },
    Town {
        id: "treela",
        name: "Treela",
        slots: &[10, 11, 31, 32],
        arrive_at: 10,
    },
    Town {
        id: "hampton",
        name: "Hampton",
        slots: &[12, 13, 33, 34],
        arrive_at: 33,
    },
    Town {
        // "canestor" was the id in earlier versions (saves, --travel).
        id: "ganestor",
        name: "Ganestor",
        slots: &[16, 17, 18, 35, 36, 42],
        arrive_at: 36,
    },
    Town {
        id: "lone-inn",
        name: "Last Hope Inn",
        slots: &[28],
        arrive_at: 28,
    },
];

/// How far around its buildings (in tiles) a town counts as visited.
const MARGIN: i64 = 24;

pub fn town(id: &str) -> Option<&'static Town> {
    let id = canonical_id(id);
    TOWNS.iter().find(|t| t.id == id)
}

/// Older ids that still mean the same town: "canestor" was the id of
/// Ganestor before the name was corrected.
pub fn canonical_id(id: &str) -> &str {
    match id {
        "canestor" => "ganestor",
        other => other,
    }
}

fn index_of_slot(w: &Overworld, slot: usize) -> Option<usize> {
    w.placements.list.iter().position(|p| p.slot == slot)
}

/// Bounding box (tiles) of a town's buildings, plus the margin.
pub fn area(w: &Overworld, t: &Town) -> Option<(i64, i64, i64, i64)> {
    let mut b: Option<(i64, i64, i64, i64)> = None;
    for &s in t.slots {
        let Some(i) = index_of_slot(w, s) else {
            continue;
        };
        let p = w.placements.list[i];
        let (pw, ph) = w.placement_size(i);
        let (x0, y0) = (p.x as i64, p.y as i64);
        let (x1, y1) = (x0 + pw as i64, y0 + ph as i64);
        b = Some(match b {
            None => (x0, y0, x1, y1),
            Some((a, c, d, e)) => (a.min(x0), c.min(y0), d.max(x1), e.max(y1)),
        });
    }
    b.map(|(a, c, d, e)| (a - MARGIN, c - MARGIN, d + MARGIN, e + MARGIN))
}

/// The town whose area contains tile (tx, ty).
pub fn town_at(w: &Overworld, tx: i64, ty: i64) -> Option<&'static Town> {
    TOWNS.iter().find(|t| {
        area(w, t).is_some_and(|(x0, y0, x1, y1)| (x0..x1).contains(&tx) && (y0..y1).contains(&ty))
    })
}

/// Where a traveller arrives: in front of the door of the town's
/// `arrive_at` building, on open ground (pixels, body centre).
pub fn arrival(w: &Overworld, t: &Town, terrain: &impl Terrain) -> Option<(i64, i64)> {
    let i = index_of_slot(w, t.arrive_at)?;
    let p = w.placements.list[i];
    let (pw, ph) = w.placement_size(i);
    let (x0, y0) = (p.x as i64, p.y as i64);
    let (x1, y1) = (x0 + pw as i64 - 1, y0 + ph as i64 - 1);
    let mut doors = Vec::new();
    for ty in y0..=y1 {
        for tx in x0..=x1 {
            if Attr::from_value(w.attr(tx, ty, None)) == Attr::Door {
                doors.push((tx, ty));
            }
        }
    }
    let (dx, dy) = *doors.get(doors.len() / 2)?;
    // Step out of the building, away from the edge the door is on.
    let (ox, oy) = if dx == x1 {
        (3, 0)
    } else if dx == x0 {
        (-3, 0)
    } else if dy == y1 {
        (0, 3)
    } else {
        (0, -3)
    };
    let (tx, ty) = (dx + ox, dy + oy);
    let px = tx * TILE_PX + TILE_PX / 2;
    let py = ty * TILE_PX + TILE_PX / 2;
    if Player::fits(tx, ty, terrain) {
        return Some((px, py));
    }
    nearest_free(px, py, 16, terrain)
}

/// The middle of a town's buildings, in tiles (for the map).
pub fn area_centre(w: &Overworld, t: &Town) -> Option<(i64, i64)> {
    let mut b: Option<(i64, i64, i64, i64)> = None;
    for &s in t.slots {
        let i = index_of_slot(w, s)?;
        let p = w.placements.list[i];
        let (pw, ph) = w.placement_size(i);
        let (x0, y0) = (p.x as i64, p.y as i64);
        let (x1, y1) = (x0 + pw as i64, y0 + ph as i64);
        b = Some(match b {
            None => (x0, y0, x1, y1),
            Some((a, c, d, e)) => (a.min(x0), c.min(y0), d.max(x1), e.max(y1)),
        });
    }
    b.map(|(a, c, d, e)| ((a + d) / 2, (c + e) / 2))
}
