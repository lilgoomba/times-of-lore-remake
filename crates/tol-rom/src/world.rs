//! The NES overworld map: a four-level tree in PRG bank 2.
//!
//! Reconstructed from the map reader at CPU `$CD53` (fixed bank) and the
//! collision code in bank 2 (`$AA66`). See `docs/rom-notes.md`, section
//! "Overworld map". Coordinates are in 8x8 tiles unless named otherwise;
//! the world is 1024 x 1024 tiles (512 x 512 metatiles of 16x16 pixels).

use crate::chr::{tile_sheets, TILE_BYTES};
use crate::ines::Rom;
use crate::palette::{palette_sets, rgb4, Rgb};

/// PRG bank holding the map tables.
pub const MAP_BANK: usize = 2;
/// 32 x 32 bytes: one super-block number per 256 x 256 pixel area.
pub const TOP_MAP: u16 = 0x8000;
/// 256 super-blocks of 4 x 4 block numbers (each block is 64 x 64 px).
pub const SUPER_BLOCKS: u16 = 0x8400;
/// 256 blocks of 4 x 4 metatile numbers (each metatile is 16 x 16 px).
pub const BLOCKS: u16 = 0x9400;
/// 256 metatiles of 2 x 2 CHR tile numbers, row-major (TL, TR, BL, BR).
pub const METATILES: u16 = 0xA400;
/// One background sub-palette number (0-3) per metatile.
pub const METATILE_PALETTES: u16 = 0xA800;
/// One flag byte per metatile; bit 0 = the player can walk on it.
pub const METATILE_FLAGS: u16 = 0xA900;

/// Bank and address of the list of super-block corners where the
/// background uses a special-area tile sheet instead of the country one
/// (bank 6, routine `$8713`). Each entry is two bytes, x then y. The 41
/// corners form three areas: the north-west forest (super-blocks 6-9,
/// 5-8), a red crater-like site (12-14, 19-21) and the desert with its
/// ruins (18-21, 22-25).
pub const AREA_TABLE_BANK: usize = 6;
pub const AREA_TABLE: u16 = 0x8796;
pub const AREA_TABLE_LEN: usize = 41;

/// World size in 8x8 tiles.
pub const WORLD_TILES: usize = 1024;
/// World size in 16x16 metatiles.
pub const WORLD_METATILES: usize = 512;
/// Size of one super-block in metatiles.
pub const SUPER_BLOCK_METATILES: usize = 16;

/// Flag bit 0: walkable.
pub const FLAG_WALK: u8 = 0x01;
/// Flag bit 1: set on open ground and water, clear on trees, walls and
/// roofs. Probably "missiles / sight pass"; not confirmed.
pub const FLAG_OPEN: u8 = 0x02;

/// The decoded map tables. No game data is embedded; this is built from
/// the player's ROM.
#[derive(Debug, Clone)]
pub struct NesWorld {
    pub top: Vec<u8>,
    pub super_blocks: Vec<u8>,
    pub blocks: Vec<u8>,
    pub metatiles: Vec<[u8; 4]>,
    pub palettes: Vec<u8>,
    pub flags: Vec<u8>,
    /// Super-block corners (x, y) of the special areas (forest, crater,
    /// desert) that use their own background sheet.
    pub areas: Vec<(u8, u8)>,
}

impl NesWorld {
    /// Build from the raw 16 KiB bank 2 and the special-area list.
    pub fn from_bank(bank2: &[u8], areas: Vec<(u8, u8)>) -> Result<NesWorld, String> {
        if bank2.len() < 0x4000 {
            return Err(format!("map bank is {} bytes, need 16384", bank2.len()));
        }
        let at =
            |a: u16, n: usize| bank2[(a - 0x8000) as usize..(a - 0x8000) as usize + n].to_vec();
        let mt = at(METATILES, 1024);
        Ok(NesWorld {
            top: at(TOP_MAP, 1024),
            super_blocks: at(SUPER_BLOCKS, 4096),
            blocks: at(BLOCKS, 4096),
            metatiles: mt.chunks(4).map(|c| [c[0], c[1], c[2], c[3]]).collect(),
            palettes: at(METATILE_PALETTES, 256).iter().map(|p| p & 3).collect(),
            flags: at(METATILE_FLAGS, 256),
            areas,
        })
    }

    /// Read the tables from the player's ROM.
    pub fn from_rom(rom: &Rom) -> Result<NesWorld, String> {
        let bank2 = rom.prg_bank(MAP_BANK).ok_or("ROM has no PRG bank 2")?;
        let mut areas = Vec::with_capacity(AREA_TABLE_LEN);
        for i in 0..AREA_TABLE_LEN {
            let a = AREA_TABLE + 2 * i as u16;
            let x = rom.cpu_read(AREA_TABLE_BANK, a).ok_or("area table")?;
            let y = rom.cpu_read(AREA_TABLE_BANK, a + 1).ok_or("area table")?;
            areas.push((x, y));
        }
        NesWorld::from_bank(bank2, areas)
    }

    /// Metatile number at metatile coordinates (wraps at the world edge,
    /// like the 6502 code, which masks the coordinates).
    pub fn metatile_at(&self, mx: usize, my: usize) -> u8 {
        let (tx, ty) = (mx * 2, my * 2);
        let s = self.top[((ty >> 5) & 31) * 32 + ((tx >> 5) & 31)] as usize;
        let b = self.super_blocks[s * 16 + ((ty >> 3) & 3) * 4 + ((tx >> 3) & 3)] as usize;
        self.blocks[b * 16 + ((ty >> 1) & 3) * 4 + ((tx >> 1) & 3)]
    }

    /// CHR tile number at 8x8 tile coordinates.
    pub fn tile_at(&self, tx: usize, ty: usize) -> u8 {
        let m = self.metatile_at(tx / 2, ty / 2) as usize;
        self.metatiles[m][(ty & 1) * 2 + (tx & 1)]
    }

    /// Whether the player may stand on the metatile.
    pub fn walkable(&self, mx: usize, my: usize) -> bool {
        self.flags[self.metatile_at(mx, my) as usize] & FLAG_WALK != 0
    }

    /// Background sheet (PRG bank 1 set) the game streams in for the
    /// super-block at (sx, sy): 1 = country, 2 = special areas with
    /// y < `$16` (forest, crater), 3 = the others (desert). The game picks it from the camera position
    /// rounded to the nearest super-block corner, so an entry (x, y)
    /// covers the four super-blocks that meet at that corner.
    pub fn bg_sheet(&self, sx: usize, sy: usize) -> usize {
        for &(x, y) in &self.areas {
            let (x, y) = (x as usize, y as usize);
            if (sx == x || sx + 1 == x) && (sy == y || sy + 1 == y) {
                return if y < 0x16 { 2 } else { 3 };
            }
        }
        1
    }
}

/// An RGB picture.
#[derive(Debug, Clone)]
pub struct RgbImage {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<Rgb>,
}

/// Render metatiles `(mx0, my0)` .. `+(w, h)` with the game's tiles and
/// background palette set 0. Tiles 0-127 come from the area's sheet in
/// bank 1 (CHR `$1000`), 128-255 from bank 1 set 0 (CHR `$1800`).
pub fn render_world(
    rom: &Rom,
    world: &NesWorld,
    mx0: usize,
    my0: usize,
    w: usize,
    h: usize,
) -> Result<RgbImage, String> {
    let sheets = tile_sheets(rom);
    let set = |s: usize| {
        sheets
            .iter()
            .find(|t| t.bank == 1 && t.set == s)
            .map(|t| t.data.clone())
            .ok_or(format!("bank 1 set {s} not found"))
    };
    let font = set(0)?;
    let mut chr = Vec::new();
    for s in 1..=3 {
        let mut c = set(s)?;
        c.resize(128 * TILE_BYTES, 0);
        c.extend_from_slice(&font);
        c.resize(256 * TILE_BYTES, 0);
        chr.push(c);
    }
    let pals = palette_sets(rom);
    let pal = pals.first().ok_or("no palette sets")?;
    let mut img = RgbImage {
        width: w * 16,
        height: h * 16,
        pixels: vec![[0; 3]; w * 16 * h * 16],
    };
    for y in 0..h * 2 {
        for x in 0..w * 2 {
            let (tx, ty) = (mx0 * 2 + x, my0 * 2 + y);
            let m = world.metatile_at(tx / 2, ty / 2) as usize;
            let sheet = world.bg_sheet(tx / 32, ty / 32);
            let t = world.metatiles[m][(ty & 1) * 2 + (tx & 1)] as usize;
            let mut sub = pal.sub(world.palettes[m] as usize);
            sub[0] = pal.sub(0)[0];
            let cols = rgb4(sub);
            let px = crate::chr::decode_tile(&chr[sheet - 1][t * TILE_BYTES..(t + 1) * TILE_BYTES]);
            for py in 0..8 {
                for pxx in 0..8 {
                    img.pixels[(y * 8 + py) * img.width + x * 8 + pxx] =
                        cols[px[py * 8 + pxx] as usize];
                }
            }
        }
    }
    Ok(img)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A synthetic bank: super-block 3 at top-map (1, 2); its block (2,1)
    /// is 5; block 5's metatile (3,0) is 7; metatile 7 = tiles 10-13.
    fn bank() -> Vec<u8> {
        let mut b = vec![0u8; 0x4000];
        b[2 * 32 + 1] = 3;
        b[0x0400 + 3 * 16 + 4 + 2] = 5;
        b[0x1400 + 5 * 16 + 3] = 7;
        b[0x2400 + 7 * 4..0x2400 + 7 * 4 + 4].copy_from_slice(&[10, 11, 12, 13]);
        b[0x2800 + 7] = 0x82;
        b[0x2900 + 7] = 3;
        b
    }

    #[test]
    fn tree_lookup() {
        let w = NesWorld::from_bank(&bank(), vec![]).unwrap();
        // top (1,2) -> metatile origin (16,32); block (2,1) -> +(8,4);
        // metatile (3,0) -> +(3,0).
        let (mx, my) = (16 + 8 + 3, 32 + 4);
        assert_eq!(w.metatile_at(mx, my), 7);
        assert_eq!(w.tile_at(mx * 2, my * 2), 10);
        assert_eq!(w.tile_at(mx * 2 + 1, my * 2), 11);
        assert_eq!(w.tile_at(mx * 2, my * 2 + 1), 12);
        assert_eq!(w.tile_at(mx * 2 + 1, my * 2 + 1), 13);
        assert_eq!(w.palettes[7], 2);
        assert!(w.walkable(mx, my));
        assert!(!w.walkable(0, 0));
        // Wraps like the 6502 code.
        assert_eq!(w.metatile_at(mx + WORLD_METATILES, my), 7);
    }

    #[test]
    fn area_sheets() {
        let w = NesWorld::from_bank(&bank(), vec![(6, 5), (12, 0x16)]).unwrap();
        assert_eq!(w.bg_sheet(5, 4), 2);
        assert_eq!(w.bg_sheet(6, 5), 2);
        assert_eq!(w.bg_sheet(7, 5), 1);
        assert_eq!(w.bg_sheet(11, 0x15), 3);
        assert_eq!(w.bg_sheet(0, 0), 1);
    }

    #[test]
    fn short_bank_is_rejected() {
        assert!(NesWorld::from_bank(&[0; 16], vec![]).is_err());
    }
}
