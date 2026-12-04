//! Coarse translation of the NES overworld into Amiga 2x2 tile groups.
//!
//! The two versions do not share tiles: the NES map is built from 16x16
//! metatiles, the Amiga map from 8x8 tiles grouped in 4x4 blocks, and the
//! two maps were drawn separately (see `docs/overworld.md`). As a first
//! step this module sorts both sides into a few terrain kinds and draws
//! every NES metatile with a 2x2 Amiga group of the same kind:
//!
//! - NES side: the metatile's sub-palette (blue / red / green), its
//!   walkable flag, and how much of it is the light green that the NES
//!   uses for the desert and clearings.
//! - Amiga side: the 2x2 groups found on the even tile grid of the Amiga
//!   outdoor world, by their colours and the Amiga solid attribute.
//!
//! Everything is computed at start-up from the player's files; no tile
//! numbers are hard-coded. Edges (shores, forest borders, walls) are not
//! matched yet, so the result looks blocky.

use std::collections::HashMap;

/// Terrain kinds shared by both versions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Terrain {
    Grass,
    Sand,
    Road,
    Trees,
    Water,
    Wall,
}

/// Colour family of an Amiga in-game palette index.
fn amiga_family(c: u8) -> usize {
    match c & 15 {
        3 | 4 => 0,   // blue: water
        11..=13 => 1, // greens
        2 | 14 => 2,  // orange: sand
        8..=10 => 3,  // grey / white: stone, rock
        _ => 4,       // browns, pinks, black: earth, shadows
    }
}

/// Classifies a 2x2 Amiga group from its 256 pixel colour indices and
/// whether any of its tiles is solid.
pub fn amiga_terrain(pixels: &[u8], solid: bool) -> Terrain {
    let mut f = [0usize; 5];
    for &p in pixels {
        f[amiga_family(p)] += 1;
    }
    let n = pixels.len().max(1);
    let share = |i: usize| f[i] * 100 / n;
    if share(0) >= 50 {
        return Terrain::Water;
    }
    if solid {
        if share(1) >= 50 {
            Terrain::Trees
        } else {
            Terrain::Wall
        }
    } else if share(2) >= 50 {
        Terrain::Sand
    } else if share(3) >= 40 {
        Terrain::Road
    } else {
        Terrain::Grass
    }
}

/// NES metatile terrain: `sub_palette` (0 blue, 1 red, 2 green on the
/// overworld palette), `walkable` (flag bit 0) and `light` = share in
/// percent of pixels with colour 3 of the green palette (light green).
pub fn nes_terrain(sub_palette: u8, walkable: bool, light: usize) -> Terrain {
    match (sub_palette & 3, walkable) {
        (0, _) => Terrain::Water,
        (1, true) => Terrain::Road,
        (1, false) => Terrain::Wall,
        (_, false) => Terrain::Trees,
        (_, true) if light >= 50 => Terrain::Sand,
        _ => Terrain::Grass,
    }
}

/// For each terrain, the most common Amiga groups of that kind (most
/// common first), as (TL, TR, BL, BR) tile numbers.
#[derive(Debug, Clone, Default)]
pub struct GroupTable {
    pub by_terrain: HashMap<Terrain, Vec<[u8; 4]>>,
}

/// Maximum number of variants kept per terrain.
pub const MAX_VARIANTS: usize = 8;

impl GroupTable {
    /// Builds the table from a list of observed groups with their
    /// classification and occurrence count.
    pub fn from_counts(counts: &HashMap<[u8; 4], (Terrain, usize)>) -> GroupTable {
        let mut by: HashMap<Terrain, Vec<([u8; 4], usize)>> = HashMap::new();
        for (g, &(t, n)) in counts {
            by.entry(t).or_default().push((*g, n));
        }
        let mut out = GroupTable::default();
        for (t, mut v) in by {
            v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            // Keep variants that are reasonably common, so rare edge pieces
            // do not show up in the middle of a field.
            let top = v.first().map(|x| x.1).unwrap_or(0);
            let kept: Vec<[u8; 4]> = v
                .iter()
                .filter(|x| x.1 * 4 >= top)
                .take(MAX_VARIANTS)
                .map(|x| x.0)
                .collect();
            out.by_terrain.insert(t, kept);
        }
        out
    }

    /// Group for terrain `t` at metatile (mx, my); falls back to grass and
    /// then to anything.
    pub fn pick(&self, t: Terrain, mx: usize, my: usize) -> [u8; 4] {
        let v = self
            .by_terrain
            .get(&t)
            .filter(|v| !v.is_empty())
            .or_else(|| {
                self.by_terrain
                    .get(&Terrain::Grass)
                    .filter(|v| !v.is_empty())
            })
            .or_else(|| self.by_terrain.values().find(|v| !v.is_empty()));
        match v {
            Some(v) => v[hash(mx, my) % v.len()],
            None => [0; 4],
        }
    }
}

/// Small position hash for picking variants.
pub fn hash(x: usize, y: usize) -> usize {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amiga_classes() {
        assert_eq!(amiga_terrain(&[4; 256], true), Terrain::Water);
        assert_eq!(amiga_terrain(&[12; 256], true), Terrain::Trees);
        assert_eq!(amiga_terrain(&[9; 256], true), Terrain::Wall);
        assert_eq!(amiga_terrain(&[14; 256], false), Terrain::Sand);
        assert_eq!(amiga_terrain(&[9; 256], false), Terrain::Road);
        let mut mixed = vec![12u8; 256];
        mixed[..100].fill(6);
        assert_eq!(amiga_terrain(&mixed, false), Terrain::Grass);
    }

    #[test]
    fn nes_classes() {
        assert_eq!(nes_terrain(0, false, 0), Terrain::Water);
        assert_eq!(nes_terrain(1, true, 0), Terrain::Road);
        assert_eq!(nes_terrain(1, false, 0), Terrain::Wall);
        assert_eq!(nes_terrain(2, false, 0), Terrain::Trees);
        assert_eq!(nes_terrain(2, true, 80), Terrain::Sand);
        assert_eq!(nes_terrain(2, true, 10), Terrain::Grass);
    }

    #[test]
    fn table_keeps_common_variants_and_falls_back() {
        let mut c = HashMap::new();
        c.insert([1, 1, 1, 1], (Terrain::Grass, 100));
        c.insert([2, 2, 2, 2], (Terrain::Grass, 50));
        c.insert([3, 3, 3, 3], (Terrain::Grass, 2)); // too rare
        c.insert([4, 4, 4, 4], (Terrain::Water, 10));
        let t = GroupTable::from_counts(&c);
        assert_eq!(t.by_terrain[&Terrain::Grass], vec![[1; 4], [2; 4]]);
        for y in 0..20 {
            assert_eq!(t.pick(Terrain::Water, 3, y), [4; 4]);
            assert_ne!(t.pick(Terrain::Grass, 3, y), [3; 4]);
            // No sand groups: falls back to grass.
            let g = t.pick(Terrain::Sand, 5, y);
            assert!(g == [1; 4] || g == [2; 4]);
        }
        assert_eq!(GroupTable::default().pick(Terrain::Road, 0, 0), [0; 4]);
    }
}
