//! The overworld, drawn with the Amiga's 8x8 map tiles.
//!
//! Two layouts are available:
//!
//! - [`Layout::Amiga`]: the Amiga outdoor world from `ALLDATA.CRN`, drawn
//!   from its own tree. It is the better-looking original map, but it is
//!   not the NES map (see `docs/overworld.md`).
//! - [`Layout::Nes`]: the NES overworld layout, each 16x16 NES metatile
//!   drawn with a 2x2 group of Amiga tiles that belongs to the same
//!   terrain. Collision always comes from the NES metatile flags.
//! - [`Layout::NesOriginal`]: the NES overworld with the NES tiles and
//!   palette, for comparison.

use tol_amiga::bytekiller::decompress;
use tol_amiga::graphics::{game_palette, sprite_cell_count};
use tol_amiga::maps::{tile_attributes, world_tile_index, MapTiles, ATTR_SOLID};
use tol_amiga::source::AmigaSource;
use tol_rom::ines::Rom;
use tol_rom::world::NesWorld;

use crate::translate::{amiga_terrain, nes_terrain, GroupTable, Terrain};
use std::collections::HashMap;

/// Size of an 8x8 tile in pixels.
pub const TILE: usize = 8;
/// Size of a metatile (one NES collision cell) in pixels.
pub const CELL: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Amiga,
    Nes,
    NesOriginal,
}

impl Layout {
    pub fn name(self) -> &'static str {
        match self {
            Layout::Amiga => "Amiga world, Amiga tiles",
            Layout::Nes => "NES world, Amiga tiles",
            Layout::NesOriginal => "NES world, NES tiles",
        }
    }

    pub fn needs_nes(self) -> bool {
        self != Layout::Amiga
    }

    pub fn next(self) -> Layout {
        match self {
            Layout::Amiga => Layout::Nes,
            Layout::Nes => Layout::NesOriginal,
            Layout::NesOriginal => Layout::Amiga,
        }
    }
}

/// One NES 16x16 background metatile, RGB.
pub type NesMeta = [[u8; 3]; 256];

/// The NES overworld drawn with its own tiles: country and special-area sheets.
pub struct NesTiles {
    pub country: Vec<NesMeta>,
    /// Special-area sheets: 0 = forest and crater (set 2), 1 = desert (set 3).
    pub area: [Vec<NesMeta>; 2],
    pub terrain: Vec<Terrain>,
    /// For each super-block: 0 country, 1 or 2 = area sheet index + 1.
    pub sheet: [[u8; 32]; 32],
}

/// An RGB framebuffer.
#[derive(Clone)]
pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

impl Frame {
    pub fn new(w: usize, h: usize) -> Frame {
        Frame {
            w,
            h,
            px: vec![0; w * h * 3],
        }
    }

    pub fn fill_rect(&mut self, x: usize, y: usize, w: usize, h: usize, c: [u8; 3]) {
        for yy in y..(y + h).min(self.h) {
            for xx in x..(x + w).min(self.w) {
                let i = (yy * self.w + xx) * 3;
                self.px[i..i + 3].copy_from_slice(&c);
            }
        }
    }

    pub fn put(&mut self, x: usize, y: usize, c: [u8; 3]) {
        if x < self.w && y < self.h {
            let i = (y * self.w + x) * 3;
            self.px[i..i + 3].copy_from_slice(&c);
        }
    }

    pub fn text(&mut self, x: usize, y: usize, s: &str, c: [u8; 3]) {
        let mut cx = x;
        for ch in s.chars() {
            let g = crate::romfont::glyph(ch);
            for (row, bits) in g.iter().enumerate() {
                for col in 0..crate::romfont::GLYPH_W {
                    if bits & (0x10 >> col) != 0 {
                        self.put(cx + col, y + row, c);
                    }
                }
            }
            cx += crate::romfont::GLYPH_W + 1;
        }
    }

    pub fn save_png(&self, path: &std::path::Path) -> Result<(), String> {
        let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut enc =
            png::Encoder::new(std::io::BufWriter::new(file), self.w as u32, self.h as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().map_err(|e| e.to_string())?;
        w.write_image_data(&self.px).map_err(|e| e.to_string())
    }
}

/// A 32x32 Amiga sprite cell.
#[derive(Clone)]
pub struct Sprite {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u8; 3]>,
    pub transparent: Vec<bool>,
}

impl Sprite {
    /// One past the lowest row with an opaque pixel (the feet line).
    pub fn bottom(&self) -> usize {
        (0..self.h)
            .rev()
            .find(|&y| (0..self.w).any(|x| !self.transparent[y * self.w + x]))
            .map_or(self.h, |y| y + 1)
    }
}

pub struct Overworld {
    /// Amiga 8x8 map tiles, bank A (outdoor), as RGB 8x8.
    tiles_a: Vec<[[u8; 3]; 64]>,
    amiga_attr: [u8; 256],
    alldata: Vec<u8>,
    pub nes: Option<NesWorld>,
    pub nes_tiles: Option<NesTiles>,
    pub groups: GroupTable,
    /// Sprite cells of the Amiga player characters (`CHARACT0-2.ST`).
    pub players: Vec<Vec<Sprite>>,
}

fn blit16(f: &mut Frame, t: &NesMeta, x: i64, y: i64) {
    for ty in 0..16i64 {
        let yy = y + ty;
        if yy < 0 || yy >= f.h as i64 {
            continue;
        }
        for tx in 0..16i64 {
            let xx = x + tx;
            if xx < 0 || xx >= f.w as i64 {
                continue;
            }
            let i = (yy as usize * f.w + xx as usize) * 3;
            f.px[i..i + 3].copy_from_slice(&t[(ty * 16 + tx) as usize]);
        }
    }
}

/// NES background palette set used for the overworld.
const NES_OVERWORLD_PALETTE: usize = 0;
/// Light green NES colour (colour 3 of the green sub-palette).
const NES_LIGHT_GREEN: u8 = 0x39;

/// Decodes the 256 NES metatiles with background sheet `set` of PRG bank 1
/// (0-127) and the font sheet (128-255), with background palette set 0.
fn nes_metatiles(rom: &Rom, set: usize) -> Result<Vec<(NesMeta, usize)>, String> {
    let sheets = tol_rom::chr::tile_sheets(rom);
    let sheet = |s: usize| {
        sheets
            .iter()
            .find(|t| t.bank == 1 && t.set == s)
            .map(|t| t.data.clone())
            .ok_or(format!("NES: bank 1 set {s} not found"))
    };
    let font = sheet(0)?;
    let mut chr = sheet(set)?;
    chr.resize(128 * 16, 0);
    chr.extend_from_slice(&font);
    chr.resize(256 * 16, 0);
    let w = NesWorld::from_rom(rom)?;
    let pals = tol_rom::palette::palette_sets(rom);
    let pal = *pals
        .get(NES_OVERWORLD_PALETTE)
        .ok_or("NES: no palette sets")?;
    let mut out = Vec::with_capacity(256);
    for m in 0..256 {
        let sub_i = w.palettes[m] & 3;
        let mut sub = pal.sub(sub_i as usize);
        sub[0] = pal.sub(0)[0];
        let cols = tol_rom::palette::rgb4(sub);
        let mut px = [[0u8; 3]; 256];
        let mut light = 0usize;
        for (q, &t) in w.metatiles[m].iter().enumerate() {
            let t = t as usize;
            let tile = tol_rom::chr::decode_tile(&chr[t * 16..t * 16 + 16]);
            let (cx, cy) = ((q & 1) * 8, (q >> 1) * 8);
            for yy in 0..8 {
                for xx in 0..8 {
                    let v = tile[yy * 8 + xx] as usize;
                    px[(cy + yy) * 16 + cx + xx] = cols[v];
                    if v == 3 && (sub[3] & 0x3F) == NES_LIGHT_GREEN {
                        light += 1;
                    }
                }
            }
        }
        out.push((px, light * 100 / 256));
    }
    Ok(out)
}

fn build_nes_tiles(rom: &Rom, w: &NesWorld) -> Result<NesTiles, String> {
    let mut sets = Vec::new();
    for s in 1..=3 {
        sets.push(nes_metatiles(rom, s)?);
    }
    let terrain = (0..256)
        .map(|m| {
            nes_terrain(
                w.palettes[m],
                w.flags[m] & tol_rom::world::FLAG_WALK != 0,
                sets[0][m].1,
            )
        })
        .collect();
    let mut sheet = [[0u8; 32]; 32];
    for &(x, y) in &w.areas {
        for dx in 0..2usize {
            for dy in 0..2usize {
                let (sx, sy) = ((x as usize).wrapping_sub(dx), (y as usize).wrapping_sub(dy));
                if sx < 32 && sy < 32 {
                    sheet[sy][sx] = if y < 0x16 { 1 } else { 2 };
                }
            }
        }
    }
    let mut it = sets
        .into_iter()
        .map(|v| v.into_iter().map(|x| x.0).collect::<Vec<_>>());
    let country = it.next().unwrap_or_default();
    let t2 = it.next().unwrap_or_default();
    let t3 = it.next().unwrap_or_default();
    Ok(NesTiles {
        country,
        area: [t2, t3],
        terrain,
        sheet,
    })
}

/// Collects the 2x2 Amiga groups on the even tile grid of the playable
/// outdoor area and classifies them.
fn build_group_table(
    alldata: &[u8],
    tiles_a_idx: &[Vec<u8>],
    attr: &[u8; 256],
) -> Result<GroupTable, String> {
    let mut counts: HashMap<[u8; 4], (Terrain, usize)> = HashMap::new();
    let h = tol_amiga::maps::WORLD_PLAYABLE_HEIGHT;
    // The Amiga interiors are stored at the left and right edges of the
    // world; skip them (they use other tile sets).
    for ty in (0..h).step_by(2) {
        for tx in (320..1820).step_by(2) {
            let mut g = [0u8; 4];
            for (i, (dx, dy)) in [(0, 0), (1, 0), (0, 1), (1, 1)].iter().enumerate() {
                g[i] = world_tile_index(alldata, tx + dx, ty + dy)?;
            }
            if g.contains(&0x7F) {
                continue;
            }
            let mut px = Vec::with_capacity(256);
            let mut solid = false;
            for (i, &(dx, dy)) in [(0, 0), (1, 0), (0, 1), (1, 1)].iter().enumerate() {
                let _ = (dx, dy);
                solid |= attr[g[i] as usize] & ATTR_SOLID != 0;
                if let Some(t) = tiles_a_idx.get(g[i] as usize) {
                    px.extend_from_slice(t);
                }
            }
            let e = counts
                .entry(g)
                .or_insert_with(|| (amiga_terrain(&px, solid), 0));
            e.1 += 1;
        }
    }
    Ok(GroupTable::from_counts(&counts))
}

impl Overworld {
    pub fn load(amiga: &AmigaSource, rom: Option<&Rom>) -> Result<Overworld, String> {
        let raw = amiga.read("ALLDATA.CRN")?;
        let alldata = decompress(raw).map_err(|e| format!("ALLDATA.CRN: {e}"))?;
        let tiles = MapTiles::load(&alldata)?;
        let tiles_a_idx: Vec<Vec<u8>> = tiles.a.iter().map(|t| t.px.clone()).collect();
        let pal = game_palette();
        let tiles_a = tiles
            .a
            .iter()
            .map(|t| {
                let mut px = [[0u8; 3]; 64];
                for (d, s) in px.iter_mut().zip(&t.px) {
                    *d = pal[*s as usize & 15];
                }
                px
            })
            .collect();
        let amiga_attr = tile_attributes(&alldata)?;

        let groups = build_group_table(&alldata, &tiles_a_idx, &amiga_attr)?;

        let mut nes = None;
        let mut nes_tiles = None;
        if let Some(r) = rom {
            let w = NesWorld::from_rom(r)?;
            nes_tiles = Some(build_nes_tiles(r, &w)?);
            nes = Some(w);
        }

        let mut players = Vec::new();
        for n in 0..3 {
            let Ok(d) = amiga.read(&format!("CHARACT{n}.ST")) else {
                continue;
            };
            let Ok(d) = decompress(d) else { continue };
            let mut cells = Vec::new();
            for i in 0..sprite_cell_count(&d) {
                let img = tol_amiga::graphics::decode_sprite_cell(&d, i)?;
                cells.push(Sprite {
                    w: img.w,
                    h: img.h,
                    px: img.px.iter().map(|&c| pal[c as usize & 15]).collect(),
                    transparent: img.transparent.clone(),
                });
            }
            if !cells.is_empty() {
                players.push(cells);
            }
        }
        Ok(Overworld {
            tiles_a,
            amiga_attr,
            alldata,
            nes,
            nes_tiles,
            groups,
            players,
        })
    }

    pub fn has_nes(&self) -> bool {
        self.nes.is_some()
    }

    /// World size in pixels.
    pub fn size(&self, layout: Layout) -> (usize, usize) {
        match layout {
            Layout::Amiga => (
                tol_amiga::maps::WORLD_TILES * TILE,
                tol_amiga::maps::WORLD_PLAYABLE_HEIGHT * TILE,
            ),
            _ => (
                tol_rom::world::WORLD_TILES * TILE,
                tol_rom::world::WORLD_TILES * TILE,
            ),
        }
    }

    fn draw_amiga_tile(&self, f: &mut Frame, t: u8, x: i64, y: i64) {
        let Some(tile) = self.tiles_a.get(t as usize) else {
            return;
        };
        for ty in 0..8i64 {
            let yy = y + ty;
            if yy < 0 || yy >= f.h as i64 {
                continue;
            }
            for tx in 0..8i64 {
                let xx = x + tx;
                if xx < 0 || xx >= f.w as i64 {
                    continue;
                }
                let i = (yy as usize * f.w + xx as usize) * 3;
                f.px[i..i + 3].copy_from_slice(&tile[(ty * 8 + tx) as usize]);
            }
        }
    }

    /// Draws the world so that world pixel (cam_x, cam_y) is at the
    /// top-left corner of `f`.
    pub fn render(&self, layout: Layout, cam_x: i64, cam_y: i64, f: &mut Frame) {
        f.px.fill(0);
        let (ww, wh) = self.size(layout);
        match layout {
            Layout::Amiga => {
                let tx0 = cam_x.div_euclid(8);
                let ty0 = cam_y.div_euclid(8);
                let ox = cam_x - tx0 * 8;
                let oy = cam_y - ty0 * 8;
                for row in 0..=(f.h as i64 / 8 + 1) {
                    for col in 0..=(f.w as i64 / 8 + 1) {
                        let (tx, ty) = (tx0 + col, ty0 + row);
                        if tx < 0 || ty < 0 || tx >= (ww / 8) as i64 || ty >= (wh / 8) as i64 {
                            continue;
                        }
                        let t =
                            world_tile_index(&self.alldata, tx as usize, ty as usize).unwrap_or(0);
                        self.draw_amiga_tile(f, t, col * 8 - ox, row * 8 - oy);
                    }
                }
            }
            Layout::Nes | Layout::NesOriginal => {
                let (Some(nes), Some(nt)) = (&self.nes, &self.nes_tiles) else {
                    return;
                };
                let mx0 = cam_x.div_euclid(16);
                let my0 = cam_y.div_euclid(16);
                let ox = cam_x - mx0 * 16;
                let oy = cam_y - my0 * 16;
                for row in 0..=(f.h as i64 / 16 + 1) {
                    for col in 0..=(f.w as i64 / 16 + 1) {
                        let (mx, my) = (mx0 + col, my0 + row);
                        if mx < 0 || my < 0 || mx >= 512 || my >= 512 {
                            continue;
                        }
                        let (mx, my) = (mx as usize, my as usize);
                        let m = nes.metatile_at(mx, my) as usize;
                        let x = col * 16 - ox;
                        let y = row * 16 - oy;
                        if layout == Layout::NesOriginal {
                            let sh = nt.sheet[(my / 16) & 31][(mx / 16) & 31];
                            let set = if sh == 0 {
                                &nt.country
                            } else {
                                &nt.area[sh as usize - 1]
                            };
                            blit16(f, &set[m], x, y);
                        } else {
                            let g = self.groups.pick(nt.terrain[m], mx, my);
                            self.draw_amiga_tile(f, g[0], x, y);
                            self.draw_amiga_tile(f, g[1], x + 8, y);
                            self.draw_amiga_tile(f, g[2], x, y + 8);
                            self.draw_amiga_tile(f, g[3], x + 8, y + 8);
                        }
                    }
                }
            }
        }
    }

    /// Whether the 16x16 cell containing world pixel (x, y) can be walked
    /// on. NES layouts: NES metatile flag bit 0. Amiga world: no 8x8 tile
    /// of the cell has the solid bit in the Amiga attribute table.
    pub fn walkable(&self, layout: Layout, x: i64, y: i64) -> bool {
        if x < 0 || y < 0 {
            return false;
        }
        let (ww, wh) = self.size(layout);
        if x >= ww as i64 || y >= wh as i64 {
            return false;
        }
        match layout {
            Layout::Amiga => {
                let (tx, ty) = ((x / 8) as usize & !1, (y / 8) as usize & !1);
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let t = world_tile_index(&self.alldata, tx + dx, ty + dy).unwrap_or(0);
                    if self.amiga_attr[t as usize] & ATTR_SOLID != 0 {
                        return false;
                    }
                }
                true
            }
            _ => self
                .nes
                .as_ref()
                .map(|n| n.walkable(x as usize / CELL, y as usize / CELL))
                .unwrap_or(true),
        }
    }

    pub fn draw_sprite(&self, f: &mut Frame, s: &Sprite, x: i64, y: i64, mirror: bool) {
        for sy in 0..s.h {
            let yy = y + sy as i64;
            if yy < 0 || yy >= f.h as i64 {
                continue;
            }
            for sx in 0..s.w {
                let src = if mirror { s.w - 1 - sx } else { sx };
                let i = sy * s.w + src;
                if s.transparent[i] {
                    continue;
                }
                let xx = x + sx as i64;
                if xx < 0 || xx >= f.w as i64 {
                    continue;
                }
                let d = (yy as usize * f.w + xx as usize) * 3;
                f.px[d..d + 3].copy_from_slice(&s.px[i]);
            }
        }
    }
}
