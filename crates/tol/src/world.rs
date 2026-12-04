//! The Amiga outdoor world: map tiles, collision and the player sprites,
//! all read from the user's Amiga files (`ALLDATA.CRN`, `CHARACT*.ST`).

use tol_amiga::bytekiller::decompress;
use tol_amiga::graphics::{game_palette, sprite_cell_count};
use tol_amiga::maps::{tile_attributes, world_tile_index, MapTiles, ATTR_SOLID};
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
    /// Amiga 8x8 map tiles, bank A (outdoor), as RGB.
    tiles_a: Vec<[[u8; 3]; 64]>,
    /// Per-tile attribute table (bit 0 = solid).
    attr: [u8; 256],
    alldata: Vec<u8>,
    /// Sprite cells of the player characters (`CHARACT0-2.ST`).
    pub players: Vec<Vec<Sprite>>,
}

impl Overworld {
    pub fn load(amiga: &AmigaSource) -> Result<Overworld, String> {
        let raw = amiga.read("ALLDATA.CRN")?;
        let alldata = decompress(raw).map_err(|e| format!("ALLDATA.CRN: {e}"))?;
        let tiles = MapTiles::load(&alldata)?;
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
        let attr = tile_attributes(&alldata)?;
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
            attr,
            alldata,
            players,
        })
    }

    /// World size in pixels (the playable part).
    pub fn size(&self) -> (usize, usize) {
        (
            tol_amiga::maps::WORLD_TILES * TILE,
            tol_amiga::maps::WORLD_PLAYABLE_HEIGHT * TILE,
        )
    }

    /// Map tile at tile coordinates, or `None` outside the playable world.
    pub fn tile(&self, tx: i64, ty: i64) -> Option<u8> {
        let (w, h) = self.size();
        if tx < 0 || ty < 0 || tx >= (w / TILE) as i64 || ty >= (h / TILE) as i64 {
            return None;
        }
        world_tile_index(&self.alldata, tx as usize, ty as usize).ok()
    }

    fn draw_tile(&self, f: &mut Frame, t: u8, x: i64, y: i64) {
        let Some(px) = self.tiles_a.get(t as usize) else {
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
    pub fn render(&self, cam_x: i64, cam_y: i64, f: &mut Frame) {
        f.px.fill(0);
        let tx0 = cam_x.div_euclid(8);
        let ty0 = cam_y.div_euclid(8);
        let ox = cam_x - tx0 * 8;
        let oy = cam_y - ty0 * 8;
        for row in 0..=(f.h as i64 / 8 + 1) {
            for col in 0..=(f.w as i64 / 8 + 1) {
                if let Some(t) = self.tile(tx0 + col, ty0 + row) {
                    self.draw_tile(f, t, col * 8 - ox, row * 8 - oy);
                }
            }
        }
    }

    /// Whether world pixel (x, y) is walkable: its 8x8 map tile does not
    /// have the solid bit in the Amiga tile attribute table.
    pub fn walkable(&self, x: i64, y: i64) -> bool {
        match self.tile(x.div_euclid(8), y.div_euclid(8)) {
            Some(t) => self.attr[t as usize] & ATTR_SOLID == 0,
            None => false,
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
