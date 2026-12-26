//! The Amiga world: the outdoor map with the buildings and dungeons (map
//! pieces) placed on it, tile attributes and the player sprites, all read
//! from the user's Amiga files (`ALLDATA.CRN`, `AM-GAME`, `CHARACT*.ST`).

use tol_amiga::bytekiller::decompress;
use tol_amiga::graphics::{game_palette, sprite_cell_count};
use tol_amiga::maps::{
    block_tiles, interior_tile_attributes, map_pieces, tile_attributes, world_tile_index, MapPiece,
    MapTiles,
};
use tol_amiga::program::{Placement, Placements};
use tol_amiga::source::AmigaSource;

/// Size of an 8x8 map tile in pixels.
pub const TILE: usize = 8;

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

    /// Alpha-blends a solid rectangle onto the frame (`alpha` in 0..=255).
    pub fn fill_rect_alpha(
        &mut self,
        x: usize,
        y: usize,
        w: usize,
        h: usize,
        c: [u8; 3],
        alpha: u8,
    ) {
        let a = alpha as u16;
        let inv = 255 - a;
        for yy in y..(y.saturating_add(h)).min(self.h) {
            for xx in x..(x.saturating_add(w)).min(self.w) {
                let i = (yy * self.w + xx) * 3;
                for k in 0..3 {
                    self.px[i + k] =
                        ((self.px[i + k] as u16 * inv + c[k] as u16 * a + 127) / 255) as u8;
                }
            }
        }
    }

    pub fn put(&mut self, x: usize, y: usize, c: [u8; 3]) {
        if x < self.w && y < self.h {
            let i = (y * self.w + x) * 3;
            self.px[i..i + 3].copy_from_slice(&c);
        }
    }

    /// Alpha-blends `c` onto pixel (x, y) with `alpha` in 0..=255.
    pub fn blend_put(&mut self, x: usize, y: usize, c: [u8; 3], alpha: u8) {
        if x < self.w && y < self.h {
            let i = (y * self.w + x) * 3;
            let a = alpha as u16;
            let inv = 255 - a;
            for k in 0..3 {
                self.px[i + k] =
                    ((self.px[i + k] as u16 * inv + c[k] as u16 * a + 127) / 255) as u8;
            }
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

/// The building the player is in: an index into [`Overworld::placements`]
/// and the layer of its map piece that is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Inside {
    pub placement: usize,
    pub layer: usize,
}

type Rgb8x8 = [[u8; 3]; 64];

fn rgb_tiles(tiles: &[tol_amiga::graphics::IndexedImage]) -> Vec<Rgb8x8> {
    let pal = game_palette();
    tiles
        .iter()
        .map(|t| {
            let mut px = [[0u8; 3]; 64];
            for (d, s) in px.iter_mut().zip(&t.px) {
                *d = pal[*s as usize & 15];
            }
            px
        })
        .collect()
}

pub struct Overworld {
    /// 8x8 map tiles, bank A and bank B, as RGB.
    tiles_a: Vec<Rgb8x8>,
    tiles_b: Vec<Rgb8x8>,
    /// Tile attribute tables outdoors and inside buildings.
    attr_out: [u8; 256],
    attr_in: [u8; 256],
    alldata: Vec<u8>,
    /// The decompressed `AM-GAME` (the story code runs on a copy).
    pub prog: Vec<u8>,
    pieces: Vec<MapPiece>,
    /// For each piece, whether each tile on layer 0 lies inside the
    /// building's enclosed roof footprint (not reachable from the piece's
    /// outer border via open tiles).
    piece_roof: Vec<Vec<bool>>,
    /// Block table: 16 tile indices per 4x4-tile block.
    blocks: Vec<[u8; 16]>,
    /// Buildings and dungeons placed on the world (from `AM-GAME`).
    pub placements: Placements,
    /// Sprite cells of the player characters (`CHARACT0-2.ST`).
    pub players: Vec<Vec<Sprite>>,
    /// The 32x32 sprite cells of `ALLDATA.CRN` (monsters, NPCs, the
    /// candle, the hit star...), numbered as the game's sprite numbers.
    pub cells: Vec<Sprite>,
    /// Items, people, conversations and areas from `AM-GAME`.
    pub objects: tol_amiga::objects::Objects,
    /// The people's daily schedules (`$1E56`).
    pub schedules: tol_amiga::schedules::Schedules,
    /// Rumours, item descriptions, inn beds, time-of-day messages.
    pub lore: tol_amiga::lore::Lore,
    /// The sound effects (`g14a6`); empty if the file is missing.
    pub sounds: tol_amiga::sounds::Sounds,
    /// The ending pictures (`AMER_END.DAT`), as RGB.
    pub endings: Vec<Frame>,
    /// The map screen's overview, built on first use.
    pub overview: std::cell::OnceCell<crate::map::Overview>,
    /// The intro pictures (`AMERICAN.GRA`), as RGB.
    pub intro: Vec<Frame>,
    /// The Amiga screen frame (`TOL.PIC`), 320x200 RGB, if the file is there.
    pub screen_frame: Option<Frame>,
    /// The icon bar's hand pointer (`ALLDATA.CRN` sprite cell 0).
    pub menu_pointer: Option<Sprite>,
    /// The Amiga songs (`M_TUNE1-3`); empty if they could not be read.
    pub tunes: crate::audio::Tunes,
    /// The 8x8 item icons (`None` = transparent).
    pub icons: Vec<[Option<[u8; 3]>; 64]>,
    /// Animated tiles (water, fire, torches): first tile and, per frame,
    /// the RGB image of each (`$90A6`). Empty if not found.
    anim_first: usize,
    anim: Vec<Vec<Rgb8x8>>,
    /// The animation frame shown (0-7), stepped by the game.
    pub anim_frame: std::cell::Cell<usize>,
}

impl Overworld {
    pub fn load(amiga: &AmigaSource) -> Result<Overworld, String> {
        let raw = amiga.read("ALLDATA.CRN")?;
        let alldata = decompress(raw).map_err(|e| format!("ALLDATA.CRN: {e}"))?;
        let tiles = MapTiles::load(&alldata)?;
        let prog = decompress(amiga.read("AM-GAME")?).map_err(|e| format!("AM-GAME: {e}"))?;
        let placements = Placements::from_program(&prog)?;
        let pieces = map_pieces(&alldata)?;
        // Every block a piece uses, and the rest of the table too: the
        // story's map edits switch pieces to other blocks.
        let nblocks = pieces
            .iter()
            .flat_map(|p| p.layers.iter().flatten())
            .map(|&b| b as usize + 1)
            .max()
            .unwrap_or(0);
        let mut blocks = (0..nblocks)
            .map(|b| block_tiles(&alldata, b))
            .collect::<Result<Vec<_>, _>>()?;
        while blocks.len() < 256 {
            match block_tiles(&alldata, blocks.len()) {
                Ok(b) => blocks.push(b),
                Err(_) => break,
            }
        }
        let pal = game_palette();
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
        let ncells =
            tol_amiga::graphics::ALLDATA_EXTRA_CELLS_END / tol_amiga::graphics::SPRITE_CELL_BYTES;
        let mut cells = Vec::new();
        for i in 0..ncells {
            let Ok(img) = tol_amiga::graphics::decode_sprite_cell(&alldata, i) else {
                break;
            };
            cells.push(Sprite {
                w: img.w,
                h: img.h,
                px: img.px.iter().map(|&c| pal[c as usize & 15]).collect(),
                transparent: img.transparent.clone(),
            });
        }
        let objects = tol_amiga::objects::Objects::from_program(&prog)?;
        let schedules = tol_amiga::schedules::Schedules::from_program(&prog)?;
        let lore = tol_amiga::lore::Lore::from_program(
            &prog,
            objects.text_base,
            objects.item_names.len(),
        )?;
        let sounds = match amiga
            .read("g14a6")
            .and_then(|s| tol_amiga::sounds::Sounds::from_files(&prog, s))
        {
            Ok(s) => s,
            Err(e) => {
                eprintln!("tol: no sound effects: {e}");
                tol_amiga::sounds::Sounds::default()
            }
        };
        let icons = tol_amiga::objects::item_icons(&alldata)
            .iter()
            .map(|ic| {
                let mut o = [None; 64];
                for (d, s) in o.iter_mut().zip(ic.iter()) {
                    *d = s.map(|c| pal[c as usize & 15]);
                }
                o
            })
            .collect();
        let screen_frame = amiga
            .read("TOL.PIC")
            .ok()
            .and_then(|raw| decompress(raw).ok())
            .and_then(|d| tol_amiga::graphics::decode_picture(&d, 0).ok())
            .filter(|p| (p.image.w, p.image.h) == (320, 200))
            .map(|p| {
                let pal = game_palette();
                let mut f = Frame::new(p.image.w, p.image.h);
                for (i, &c) in p.image.px.iter().enumerate() {
                    f.px[i * 3..i * 3 + 3].copy_from_slice(&pal[c as usize & 15]);
                }
                f
            });
        let endings = crate::ending::load_pictures(amiga);
        let intro = crate::ending::load_pictures_from(amiga, "AMERICAN.GRA");
        let tunes = crate::audio::Tunes::load(amiga).unwrap_or_else(|e| {
            eprintln!("tol: no music: {e}");
            crate::audio::Tunes::default()
        });
        let (anim_first, anim) = match tol_amiga::maps::tile_animation(
            prog.get(tol_amiga::program::CODE_START..).unwrap_or(&[]),
            &alldata,
        ) {
            Ok(a) => {
                let src = rgb_tiles(&a.sources);
                let frames = (0..a.frames.len())
                    .map(|f| {
                        (0..a.frames[f].len())
                            .map(|k| {
                                let b = a.frames[f][k];
                                let mut px = src[(b & 0x7F) as usize];
                                if b & 0x80 != 0 {
                                    for r in 0..4 {
                                        for c in 0..8 {
                                            px.swap(r * 8 + c, (7 - r) * 8 + c);
                                        }
                                    }
                                }
                                px
                            })
                            .collect()
                    })
                    .collect();
                (a.first as usize, frames)
            }
            Err(e) => {
                eprintln!("tile animation: {e}");
                (0, Vec::new())
            }
        };
        let attr_out = tile_attributes(&alldata)?;
        let piece_roof = pieces
            .iter()
            .map(|pc| compute_piece_roof(pc, &blocks, &attr_out))
            .collect();
        let menu_pointer = tol_amiga::graphics::menu_pointer(&alldata)
            .ok()
            .map(|img| Sprite {
                w: img.w,
                h: img.h,
                px: img.px.iter().map(|&c| pal[c as usize & 15]).collect(),
                transparent: img.transparent.clone(),
            });
        Ok(Overworld {
            overview: std::cell::OnceCell::new(),
            screen_frame,
            menu_pointer,
            intro,
            tunes,
            anim_first,
            anim,
            anim_frame: std::cell::Cell::new(0),
            endings,
            objects,
            schedules,
            lore,
            sounds,
            icons,
            tiles_a: rgb_tiles(&tiles.a),
            tiles_b: rgb_tiles(&tiles.b),
            attr_out,
            attr_in: interior_tile_attributes(&alldata)?,
            alldata,
            prog,
            piece_roof,
            pieces,
            blocks,
            placements,
            players,
            cells,
        })
    }

    /// The decompressed `ALLDATA.CRN`.
    pub fn alldata(&self) -> &[u8] {
        &self.alldata
    }

    /// A story map edit: byte `off` of `ALLDATA.CRN` (inside a map
    /// piece's block layers) becomes `v`. Returns whether a piece block
    /// actually changed.
    pub fn edit_map(&mut self, off: usize, v: u8) -> bool {
        let mut changed = false;
        if let Some(b) = self.alldata.get_mut(off) {
            *b = v;
        }
        for pc in &mut self.pieces {
            let n = pc.width * pc.height;
            let start = pc.offset + 3;
            if off >= start && off < start + n * pc.layers.len() {
                let (l, i) = ((off - start) / n, (off - start) % n);
                if pc.layers[l][i] != v {
                    pc.layers[l][i] = v;
                    changed = true;
                }
            }
        }
        changed
    }

    /// Whether tile (tx, ty) lies in the last block row of its placement
    /// (where the entrance doors are).
    pub fn in_entrance_row(&self, tx: i64, ty: i64) -> bool {
        let Some(i) = self.placement_at(tx, ty) else {
            return true;
        };
        let p = &self.placements.list[i];
        let (_, h) = self.placement_size(i);
        ty as usize >= p.y + h.saturating_sub(4)
    }

    /// World size in pixels (the playable part).
    pub fn size(&self) -> (usize, usize) {
        (
            tol_amiga::maps::WORLD_TILES * TILE,
            tol_amiga::maps::WORLD_PLAYABLE_HEIGHT * TILE,
        )
    }

    fn piece(&self, p: &Placement) -> Option<&MapPiece> {
        self.pieces.get(p.piece)
    }

    /// Size of a placement in tiles.
    pub fn placement_size(&self, i: usize) -> (usize, usize) {
        self.placements
            .list
            .get(i)
            .and_then(|p| self.piece(p))
            .map_or((0, 0), |pc| (pc.width * 4, pc.height * 4))
    }

    /// Whether outdoor tile `(tx, ty)` lies inside a building's enclosed
    /// layer-0 roof footprint (so outdoor serfs and monsters must not
    /// spawn on or walk onto it even though its roof tiles use `Attr::Open`).
    pub fn is_roof(&self, tx: i64, ty: i64) -> bool {
        let Some(i) = self.placement_at(tx, ty) else {
            return false;
        };
        let p = &self.placements.list[i];
        let Some(pc) = self.piece(p) else {
            return false;
        };
        let Some(roof) = self.piece_roof.get(p.piece) else {
            return false;
        };
        let (lx, ly) = (tx as usize - p.x, ty as usize - p.y);
        let w = pc.width * 4;
        roof.get(ly * w + lx).copied().unwrap_or(false)
    }

    /// Placement (index into `placements.list`) covering tile (tx, ty).
    pub fn placement_at(&self, tx: i64, ty: i64) -> Option<usize> {
        if tx < 0 || ty < 0 {
            return None;
        }
        let (tx, ty) = (tx as usize, ty as usize);
        self.placements.list.iter().position(|p| {
            self.piece(p).is_some_and(|pc| {
                tx >= p.x && ty >= p.y && tx < p.x + pc.width * 4 && ty < p.y + pc.height * 4
            })
        })
    }

    /// Number of layers of the piece of placement `i`.
    pub fn layers(&self, i: usize) -> usize {
        self.placements
            .list
            .get(i)
            .and_then(|p| self.piece(p))
            .map_or(0, |pc| pc.layers.len())
    }

    /// The average colour of map tile `t`, from bank A, or bank B for
    /// tiles 64-127 when `bank_b` (interiors, dungeons).
    pub fn tile_colour(&self, t: u8, bank_b: bool) -> [u8; 3] {
        let px = match t {
            64..=127 if bank_b => self.tiles_b.get(t as usize - 64),
            _ => self.tiles_a.get(t as usize),
        };
        let Some(px) = px else { return [0, 0, 0] };
        let mut sum = [0u32; 3];
        for p in px.iter() {
            for k in 0..3 {
                sum[k] += p[k] as u32;
            }
        }
        [
            (sum[0] / 64) as u8,
            (sum[1] / 64) as u8,
            (sum[2] / 64) as u8,
        ]
    }

    /// Whether map tile `t` blocks outdoors.
    pub fn tile_solid(&self, t: u8) -> bool {
        self.attr_out[t as usize] & 1 != 0
    }

    /// A map piece's layer tile at local tile (lx, ly).
    pub fn piece_tile(&self, placement: usize, layer: usize, lx: usize, ly: usize) -> Option<u8> {
        let p = self.placements.list.get(placement)?;
        let pc = self.piece(p)?;
        let layer = layer.min(pc.layers.len().checked_sub(1)?);
        if lx >= pc.width * 4 || ly >= pc.height * 4 {
            return None;
        }
        let b = *pc.layers[layer].get((ly / 4) * pc.width + lx / 4)? as usize;
        self.blocks.get(b).map(|blk| blk[(ly % 4) * 4 + lx % 4])
    }

    /// Size of a placement's map piece, in tiles.
    pub fn piece_size(&self, placement: usize) -> (usize, usize) {
        self.placements
            .list
            .get(placement)
            .and_then(|p| self.piece(p))
            .map_or((0, 0), |pc| (pc.width * 4, pc.height * 4))
    }

    /// Map tile at tile coordinates, or `None` outside the playable world.
    /// Inside a placement the tile comes from its map piece: layer 0 (the
    /// outside view, roofs) unless it is the building the player is in.
    pub fn tile(&self, tx: i64, ty: i64, inside: Option<Inside>) -> Option<u8> {
        self.tile_with_bank(tx, ty, inside).map(|(t, _)| t)
    }

    /// Like [`Overworld::tile`], also returning whether the tile came from a
    /// building map piece (whose tiles 64-127 belong to Bank B, even on
    /// layer 0 of open-top keeps such as Ganestor's castle, the prison and
    /// the temple).
    pub fn tile_with_bank(&self, tx: i64, ty: i64, inside: Option<Inside>) -> Option<(u8, bool)> {
        let (w, h) = self.size();
        if tx < 0 || ty < 0 || tx >= (w / TILE) as i64 || ty >= (h / TILE) as i64 {
            return None;
        }
        if let Some(i) = self.placement_at(tx, ty) {
            let p = &self.placements.list[i];
            let pc = self.piece(p)?;
            let layer = match inside {
                Some(ins) if ins.placement == i => ins.layer.min(pc.layers.len() - 1),
                _ => 0,
            };
            let (lx, ly) = (tx as usize - p.x, ty as usize - p.y);
            let b = *pc.layers[layer].get((ly / 4) * pc.width + lx / 4)? as usize;
            return self
                .blocks
                .get(b)
                .map(|blk| (blk[(ly % 4) * 4 + lx % 4], true));
        }
        world_tile_index(&self.alldata, tx as usize, ty as usize)
            .ok()
            .map(|t| (t, false))
    }

    /// Whether the outdoor tile at (tx, ty) is a lit fire: one of the
    /// animated tiles 160-191 (`$90A6`) whose picture is mostly warm
    /// flame colours (the braziers, camp fires and torches), rather
    /// than water, surf or stars.
    pub fn is_fire(&self, tx: i64, ty: i64) -> bool {
        let Some(t) = self.tile(tx, ty, None) else {
            return false;
        };
        if !(160..=191).contains(&t) {
            return false;
        }
        let Some(px) = self.tiles_a.get(t as usize) else {
            return false;
        };
        let warm = px
            .iter()
            .filter(|c| c[0] >= 180 && c[1] >= 80 && c[2] < 120 && c[0] > c[2] + 80)
            .count();
        warm >= 6
    }

    /// Attribute of the tile at (tx, ty); off the map counts as blocked.
    pub fn attr(&self, tx: i64, ty: i64, inside: Option<Inside>) -> u8 {
        self.attr_view(tx, ty, inside, false)
    }

    /// [`Overworld::attr`] in a dungeon too: the dungeons are parts of
    /// the outdoor map shown with the second tile bank (`$95B6`), so they
    /// use the interior attributes.
    pub fn attr_view(&self, tx: i64, ty: i64, inside: Option<Inside>, dungeon: bool) -> u8 {
        let table = if inside.is_some() || dungeon {
            &self.attr_in
        } else {
            &self.attr_out
        };
        self.tile(tx, ty, inside).map_or(1, |t| table[t as usize])
    }

    fn draw_tile(&self, f: &mut Frame, t: u8, x: i64, y: i64, inside: bool) {
        // Inside, tiles 64-127 come from bank B (the game swaps them in).
        let k = (t as usize).wrapping_sub(self.anim_first);
        let anim = self
            .anim
            .get(self.anim_frame.get() % self.anim.len().max(1))
            .and_then(|fr| fr.get(k));
        let px = match t {
            _ if anim.is_some() => anim,
            64..=127 if inside => self.tiles_b.get(t as usize - 64),
            _ => self.tiles_a.get(t as usize),
        };
        let Some(px) = px else {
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
                f.px[i..i + 3].copy_from_slice(&px[(ty * 8 + tx) as usize]);
            }
        }
    }

    /// Draws the world so that world pixel (cam_x, cam_y) is at the
    /// top-left corner of `f`.
    /// With `dungeon`, the outdoor map is shown with the dungeon tile bank.
    pub fn render_view(
        &self,
        cam_x: i64,
        cam_y: i64,
        inside: Option<Inside>,
        dungeon: bool,
        f: &mut Frame,
    ) {
        f.px.fill(0);
        let tx0 = cam_x.div_euclid(8);
        let ty0 = cam_y.div_euclid(8);
        let ox = cam_x - tx0 * 8;
        let oy = cam_y - ty0 * 8;
        // Inside a building, only draw the building's own interior footprint
        // so surrounding outdoor tiles are not drawn with bank B (especially
        // noticeable in expanded 2x views where the viewport is larger than
        // most interiors).
        let building_bounds = inside.and_then(|ins| {
            let p = self.placements.list.get(ins.placement)?;
            let (pw, ph) = self.piece_size(ins.placement);
            Some((
                p.x as i64,
                p.y as i64,
                p.x as i64 + pw as i64,
                p.y as i64 + ph as i64,
            ))
        });
        for row in 0..=(f.h as i64 / 8 + 1) {
            let ty = ty0 + row;
            for col in 0..=(f.w as i64 / 8 + 1) {
                let tx = tx0 + col;
                if let Some((bx0, by0, bx1, by1)) = building_bounds {
                    if tx < bx0 || ty < by0 || tx >= bx1 || ty >= by1 {
                        continue;
                    }
                }
                if let Some((t, from_piece)) = self.tile_with_bank(tx, ty, inside) {
                    self.draw_tile(
                        f,
                        t,
                        col * 8 - ox,
                        row * 8 - oy,
                        inside.is_some() || dungeon || from_piece,
                    );
                }
            }
        }
    }

    /// Draws an 8x8 item icon with its top-left at (x, y).
    pub fn draw_icon(&self, f: &mut Frame, icon: usize, x: i64, y: i64) {
        let Some(ic) = self.icons.get(icon) else {
            return;
        };
        for (i, c) in ic.iter().enumerate() {
            let (xx, yy) = (x + (i % 8) as i64, y + (i / 8) as i64);
            if let Some(c) = c {
                if xx >= 0 && yy >= 0 && (xx as usize) < f.w && (yy as usize) < f.h {
                    let d = (yy as usize * f.w + xx as usize) * 3;
                    f.px[d..d + 3].copy_from_slice(c);
                }
            }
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

/// Flood-fills layer 0 of a map piece from its outer border through
/// outdoor-open tiles (`attr_out & !8 == 0`); any tile not reached is
/// inside the building's wall/roof footprint.
fn compute_piece_roof(pc: &MapPiece, blocks: &[[u8; 16]], attr_out: &[u8; 256]) -> Vec<bool> {
    let (w, h) = (pc.width * 4, pc.height * 4);
    let mut outside = vec![false; w * h];
    let Some(layer0) = pc.layers.first() else {
        return outside;
    };
    let is_open = |lx: usize, ly: usize| {
        let b = layer0[(ly / 4) * pc.width + lx / 4] as usize;
        let t = blocks.get(b).map_or(0, |blk| blk[(ly % 4) * 4 + lx % 4]);
        (attr_out[t as usize] & !0x08) == 0
    };
    let mut q = std::collections::VecDeque::new();
    for lx in 0..w {
        for &ly in &[0, h.saturating_sub(1)] {
            if is_open(lx, ly) && !outside[ly * w + lx] {
                outside[ly * w + lx] = true;
                q.push_back((lx, ly));
            }
        }
    }
    for ly in 0..h {
        for &lx in &[0, w.saturating_sub(1)] {
            if is_open(lx, ly) && !outside[ly * w + lx] {
                outside[ly * w + lx] = true;
                q.push_back((lx, ly));
            }
        }
    }
    while let Some((x, y)) = q.pop_front() {
        for (nx, ny) in [
            (x.wrapping_sub(1), y),
            (x + 1, y),
            (x, y.wrapping_sub(1)),
            (x, y + 1),
        ] {
            if nx < w && ny < h && !outside[ny * w + nx] && is_open(nx, ny) {
                outside[ny * w + nx] = true;
                q.push_back((nx, ny));
            }
        }
    }
    outside.into_iter().map(|out| !out).collect()
}
