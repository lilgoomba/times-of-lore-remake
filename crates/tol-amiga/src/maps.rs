//! Top-down map graphics and map data in `ALLDATA.CRN` (decompressed).
//!
//! The Amiga game keeps its top-down maps in `ALLDATA.CRN`:
//!
//! - two banks of 8x8 tiles with 4 planes, one byte per plane per row
//!   (32 bytes per tile): bank A at `0x16A80` (256 tiles: outdoor terrain
//!   and building interiors) and bank B at `0x1CA80` (64 tiles: grey
//!   stone dungeons);
//! - 13 map pieces (buildings, dungeons) with 2 or 3 layers each; each
//!   cell of a piece is a 4x4 block of 8x8 tiles;
//! - the outdoor world, stored as a 5-level tree of 4x4 blocks that ends
//!   in 8x8 tile indices (1024x1024 tiles);
//! - an 8x8 1bpp font at `0x16848`.
//!
//! The offsets come from the memory layout that `AM-GAME` builds at
//! start-up (code `$4F0`-`$5B0`).

use crate::graphics::IndexedImage;

/// Start of 8x8 tile bank A in decompressed `ALLDATA.CRN`.
pub const MAP_TILES_A: usize = 0x16A80;
/// Start of 8x8 tile bank B in decompressed `ALLDATA.CRN`.
pub const MAP_TILES_B: usize = 0x1CA80;
/// Bytes per 8x8 tile (8 rows x 4 planes x 1 byte).
pub const MAP_TILE_BYTES: usize = 32;
/// Tiles in bank A.
pub const MAP_TILES_A_COUNT: usize = 256;
/// Tiles in bank B.
pub const MAP_TILES_B_COUNT: usize = 64;

/// 8x8 font, first glyph = character code `0x61 - 1` (the glyph before
/// 'a'), at this offset of decompressed `ALLDATA.CRN`.
pub const FONT_OFFSET: usize = 0x16848;
/// Bytes per 8x8 font glyph.
pub const FONT_GLYPH_BYTES: usize = 8;
/// Number of glyphs decoded from the font area.
pub const FONT_GLYPHS: usize = 64;
/// Character code of the first font glyph.
pub const FONT_FIRST_CODE: u8 = 0x60;

/// Header of the map data block (16 big-endian long offsets relative to
/// this header).
pub const MAP_HEADER: usize = 0x23EC0;
/// Number of map pieces referenced from the header (entries 0..13).
pub const MAP_PIECE_COUNT: usize = 13;

fn be32(d: &[u8], o: usize) -> Option<usize> {
    let b = d.get(o..o + 4)?;
    Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
}

/// Decodes `count` 8x8 map tiles starting at byte `offset`.
///
/// Layout: per row, 4 bytes = planes 0..3 (bit 7 = leftmost pixel).
pub fn decode_map_tiles(
    data: &[u8],
    offset: usize,
    count: usize,
) -> Result<Vec<IndexedImage>, String> {
    let end = offset + count * MAP_TILE_BYTES;
    if end > data.len() {
        return Err(format!(
            "map tiles at {offset:#x}..{end:#x} exceed data ({} bytes)",
            data.len()
        ));
    }
    let mut out = Vec::with_capacity(count);
    for t in 0..count {
        let s = &data[offset + t * MAP_TILE_BYTES..offset + (t + 1) * MAP_TILE_BYTES];
        let mut img = IndexedImage::new(8, 8);
        for y in 0..8 {
            for x in 0..8 {
                let mut v = 0u8;
                for p in 0..4 {
                    if s[y * 4 + p] & (0x80 >> x) != 0 {
                        v |= 1 << p;
                    }
                }
                img.px[y * 8 + x] = v;
            }
        }
        out.push(img);
    }
    Ok(out)
}

/// Decodes the 8x8 1bpp font (pixel value 1 = ink, 0 = background).
pub fn decode_font(data: &[u8]) -> Result<Vec<IndexedImage>, String> {
    let end = FONT_OFFSET + FONT_GLYPHS * FONT_GLYPH_BYTES;
    if end > data.len() {
        return Err("font area exceeds data".into());
    }
    let mut out = Vec::with_capacity(FONT_GLYPHS);
    for g in 0..FONT_GLYPHS {
        let s = &data[FONT_OFFSET + g * FONT_GLYPH_BYTES..][..FONT_GLYPH_BYTES];
        let mut img = IndexedImage::new(8, 8);
        for (y, row) in s.iter().enumerate() {
            for x in 0..8 {
                img.px[y * 8 + x] = (row >> (7 - x)) & 1;
            }
        }
        out.push(img);
    }
    Ok(out)
}

/// One map piece (a building or dungeon) with its layers.
#[derive(Debug, Clone)]
pub struct MapPiece {
    /// Index in the header table (0..13).
    pub index: usize,
    /// Offset of the piece in `ALLDATA.CRN`.
    pub offset: usize,
    /// Width in 4x4-tile blocks.
    pub width: usize,
    /// Height in 4x4-tile blocks.
    pub height: usize,
    /// Layers, each `width * height` block indices (row-major).
    pub layers: Vec<Vec<u8>>,
}

/// Reads the 16-entry offset table at [`MAP_HEADER`].
pub fn map_header_offsets(data: &[u8]) -> Result<[usize; 16], String> {
    let mut out = [0usize; 16];
    for (i, o) in out.iter_mut().enumerate() {
        *o = be32(data, MAP_HEADER + 4 * i).ok_or("ALLDATA.CRN too short for map header")?;
    }
    Ok(out)
}

/// Parses the 13 map pieces.
pub fn map_pieces(data: &[u8]) -> Result<Vec<MapPiece>, String> {
    let hdr = map_header_offsets(data)?;
    let mut out = Vec::new();
    for (i, &rel) in hdr.iter().enumerate().take(MAP_PIECE_COUNT) {
        let o = MAP_HEADER + rel;
        let h = data
            .get(o..o + 3)
            .ok_or_else(|| format!("map piece {i} header out of range"))?;
        let (width, height, nlayers) = (h[0] as usize, h[1] as usize, h[2] as usize);
        let mut layers = Vec::new();
        for l in 0..nlayers {
            let s = o + 3 + l * width * height;
            let layer = data
                .get(s..s + width * height)
                .ok_or_else(|| format!("map piece {i} layer {l} out of range"))?;
            layers.push(layer.to_vec());
        }
        out.push(MapPiece {
            index: i,
            offset: o,
            width,
            height,
            layers,
        });
    }
    Ok(out)
}

/// Offset of the table of 4x4-tile blocks (16 tile indices each).
pub fn block_table_offset(data: &[u8]) -> Result<usize, String> {
    let hdr = map_header_offsets(data)?;
    Ok(MAP_HEADER + hdr[15])
}

/// Returns the 16 tile indices of 4x4-tile block `index`.
pub fn block_tiles(data: &[u8], index: usize) -> Result<[u8; 16], String> {
    let o = block_table_offset(data)? + index * 16;
    let s = data
        .get(o..o + 16)
        .ok_or_else(|| format!("block {index} out of range"))?;
    let mut out = [0u8; 16];
    out.copy_from_slice(s);
    Ok(out)
}

/// Which 8x8 tile bank a tile index refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileBank {
    A,
    B,
}

/// The tile set used to draw maps.
pub struct MapTiles {
    pub a: Vec<IndexedImage>,
    pub b: Vec<IndexedImage>,
}

impl MapTiles {
    pub fn load(data: &[u8]) -> Result<Self, String> {
        Ok(MapTiles {
            a: decode_map_tiles(data, MAP_TILES_A, MAP_TILES_A_COUNT)?,
            b: decode_map_tiles(data, MAP_TILES_B, MAP_TILES_B_COUNT)?,
        })
    }

    fn get(&self, bank: TileBank, t: u8) -> &IndexedImage {
        match bank {
            TileBank::B if (t as usize) < self.b.len() => &self.b[t as usize],
            _ => &self.a[t as usize % self.a.len().max(1)],
        }
    }
}

fn blit8(dst: &mut IndexedImage, ox: usize, oy: usize, t: &IndexedImage) {
    for y in 0..8 {
        for x in 0..8 {
            let (dx, dy) = (ox + x, oy + y);
            if dx < dst.w && dy < dst.h {
                dst.px[dy * dst.w + dx] = t.px[y * 8 + x];
            }
        }
    }
}

/// Draws one layer of a map piece: each cell is a 4x4 block of 8x8 tiles,
/// so the result is `width * 32` by `height * 32` pixels.
pub fn render_piece_layer(
    data: &[u8],
    tiles: &MapTiles,
    piece: &MapPiece,
    layer: usize,
    bank: TileBank,
) -> Result<IndexedImage, String> {
    let cells = piece
        .layers
        .get(layer)
        .ok_or_else(|| format!("piece {} has no layer {layer}", piece.index))?;
    let mut img = IndexedImage::new(piece.width * 32, piece.height * 32);
    for cy in 0..piece.height {
        for cx in 0..piece.width {
            let block = block_tiles(data, cells[cy * piece.width + cx] as usize)?;
            for j in 0..4 {
                for i in 0..4 {
                    let t = tiles.get(bank, block[j * 4 + i]);
                    blit8(&mut img, (cx * 4 + i) * 8, (cy * 4 + j) * 8, t);
                }
            }
        }
    }
    Ok(img)
}

/// Offsets of the five levels of the outdoor world tree, from the top
/// (an 8x8 grid) down to the bottom (one entry per 8x8 tile).
pub const WORLD_LEVELS: [usize; 5] = [0x20A80, 0x20AC0, 0x20EC0, 0x21EC0, 0x22EC0];
/// Width and height of the outdoor world in 8x8 tiles: an 8x8 top grid,
/// then four levels of 4x4 (8 * 4^4 = 2048).
pub const WORLD_TILES: usize = 2048;

/// Map-header entry holding the 256-byte tile attribute table.
pub const TILE_ATTR_ENTRY: usize = 13;
/// Attribute bit 0: the tile blocks movement (trees, water, walls, roofs).
/// The game dispatches on the whole value, see [`Attr`]; for the values
/// in the outdoor table, bit 0 alone is the "blocked" test.
pub const ATTR_SOLID: u8 = 0x01;

/// Tile attribute values, as `AM-GAME` (`$7694`) dispatches on them when
/// the player moves onto three tiles that all have the same value (bit 3
/// is ignored).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attr {
    /// 0 (and 8): open ground, floor.
    Open,
    /// 1, 6, 7: blocked (trees, water, walls, furniture).
    Blocked,
    /// 2: a door or entrance; outdoors it enters the building whose
    /// placement contains the tile (`$76E4`).
    Door,
    /// 3: stairs; inside, the floor number goes up by one (`$796C`).
    StairsUp,
    /// 4: stairs; inside, the floor number goes down by one (`$7A2A`).
    StairsDown,
    /// 5: sets a short timer used when leaving a building (`$7AA0`).
    Exit,
}

impl Attr {
    pub fn from_value(v: u8) -> Attr {
        match v & 0x07 {
            0 => Attr::Open,
            2 => Attr::Door,
            3 => Attr::StairsUp,
            4 => Attr::StairsDown,
            5 => Attr::Exit,
            _ => Attr::Blocked,
        }
    }
}

/// Map-header entry whose first 64 bytes replace attributes 64-127 while
/// the second tile bank is swapped in (inside buildings and dungeons).
pub const TILE_ATTR_ALT_ENTRY: usize = 14;
/// Height in tiles of the playable outdoor land: the top six rows of the
/// 8x8 top grid. Below it (and in a few areas at the sides) the tree points
/// at unused, noisy data.
pub const WORLD_PLAYABLE_HEIGHT: usize = 1536;

/// Reads the tile attribute table (header entry 13; `AM-GAME` `$7688`
/// uses `table[tile] & 15`).
pub fn tile_attributes(data: &[u8]) -> Result<[u8; 256], String> {
    let hdr = map_header_offsets(data)?;
    let o = MAP_HEADER + hdr[TILE_ATTR_ENTRY];
    let t = data
        .get(o..o + 256)
        .ok_or("tile attribute table exceeds ALLDATA.CRN")?;
    let mut out = [0u8; 256];
    for (d, s) in out.iter_mut().zip(t) {
        *d = s & 0x0F;
    }
    Ok(out)
}

/// The attribute table used inside buildings: the game swaps tiles 64-127
/// of bank A with the 64 tiles of bank B when the player enters (`$9352`),
/// and attributes 64-127 with the first 64 bytes of header entry 14.
pub fn interior_tile_attributes(data: &[u8]) -> Result<[u8; 256], String> {
    let mut out = tile_attributes(data)?;
    let hdr = map_header_offsets(data)?;
    let o = MAP_HEADER + hdr[TILE_ATTR_ALT_ENTRY];
    let t = data
        .get(o..o + 64)
        .ok_or("alternate attribute table exceeds ALLDATA.CRN")?;
    for (d, s) in out[64..128].iter_mut().zip(t) {
        *d = s & 0x0F;
    }
    Ok(out)
}

/// Looks up the outdoor-world tile index at tile coordinates `(x, y)`
/// (both 0..2048), as `AM-GAME` does at `$7604`: the top level is an 8x8
/// grid indexed by `x >> 8` and `y >> 8`; every lower level is indexed by
/// the previous index * 16 plus a 4x4 position taken from the next two
/// bits of x and y.
pub fn world_tile_index(data: &[u8], x: usize, y: usize) -> Result<u8, String> {
    let top = ((y >> 8) & 7) * 8 + ((x >> 8) & 7);
    let mut idx = *data
        .get(WORLD_LEVELS[0] + top)
        .ok_or("outdoor world tables exceed ALLDATA.CRN")? as usize;
    for (lvl, &base) in WORLD_LEVELS.iter().enumerate().skip(1) {
        let k = 4 - lvl; // bit pair: 3 = highest below the top ... 0 = lowest
        let dx = (x >> (2 * k)) & 3;
        let dy = (y >> (2 * k)) & 3;
        let pos = base + ((idx * 16 + dy * 4 + dx) & 0xFFF);
        idx = *data
            .get(pos)
            .ok_or("outdoor world tables exceed ALLDATA.CRN")? as usize;
    }
    Ok(idx as u8)
}

/// Renders the outdoor world (or a rectangle of it) with tile bank A.
/// `x0, y0, w, h` are in 8x8 tiles.
pub fn render_world(
    data: &[u8],
    tiles: &MapTiles,
    x0: usize,
    y0: usize,
    w: usize,
    h: usize,
) -> Result<IndexedImage, String> {
    let mut img = IndexedImage::new(w * 8, h * 8);
    for y in 0..h {
        for x in 0..w {
            let t = world_tile_index(data, x0 + x, y0 + y)?;
            blit8(&mut img, x * 8, y * 8, tiles.get(TileBank::A, t));
        }
    }
    Ok(img)
}

/// The animated map tiles (water, fire, torches): every main-loop pass
/// `AM-GAME` (`$90A6`) steps a frame counter through 8 frames and
/// copies, for each of 32 tiles of bank A starting at tile `first`, a
/// source tile chosen by that frame's table byte (bit 7: upside down).
#[derive(Debug, Clone)]
pub struct TileAnimation {
    /// First animated tile of bank A (`lea $1400(a1),a1`: tile 160).
    pub first: u8,
    /// Per frame, the source tile byte for each animated tile.
    pub frames: Vec<Vec<u8>>,
    /// The source tiles, as decoded 8x8 images.
    pub sources: Vec<IndexedImage>,
}

impl TileAnimation {
    /// The image of animated tile `first + k` in `frame`.
    pub fn tile(&self, frame: usize, k: usize) -> Option<(&IndexedImage, bool)> {
        let f = self.frames.get(frame % self.frames.len().max(1))?;
        let b = *f.get(k)?;
        Some((self.sources.get((b & 0x7F) as usize)?, b & 0x80 != 0))
    }
}

/// Finds the tile animation through its code in `AM-GAME` (decompressed,
/// from the code start) and reads its tables from `ALLDATA.CRN`.
pub fn tile_animation(code: &[u8], data: &[u8]) -> Result<TileAnimation, String> {
    use crate::objects::{be32, find};
    let missing = |w: &str| format!("AM-GAME: tile animation {w} not found");
    // `addq.w #2,d0; andi.w #$e,d0; move.w d0,CNT; lsl.w #4,d0;
    // movea.l TABLE,a0; adda.w d0,a0; movea.l TILES,a1; lea FIRST(a1),a1;
    // lea $2000(a1),a2; lea $2000(a2),a3; moveq #COUNT-1,d0`
    let r = find(
        code,
        "54 40 02 40 00 0e 33 c0 ?? ?? ?? ?? e9 48 20 79 ?? ?? ?? ?? d0 c0 22 79 ?? ?? ?? ?? 43 e9 ?? ?? 45 e9 20 00 47 ea 20 00 70",
    )
    .ok_or_else(|| missing("routine"))?;
    let table_var = be32(code, r + 16).ok_or_else(|| missing("table"))?;
    let first = (u16::from_be_bytes([code[r + 30], code[r + 31]]) as usize / MAP_TILE_BYTES) as u8;
    let count = code[r + 41] as usize + 1;
    // The source tiles: `movea.l SOURCES,a4` a little further on.
    let s =
        find(&code[r..(r + 0x60).min(code.len())], "28 79").ok_or_else(|| missing("sources"))?;
    let src_var = be32(code, r + s + 2).ok_or_else(|| missing("sources"))?;
    // The start-up code hands out both pointers from the map header:
    // `move.l d0,HDR; addi.l #A,d0; move.l d0,X; addi.l #B,d0;
    // move.l d0,TABLE; addi.l #C,d0; move.l d0,SOURCES`.
    let t = table_var as u32;
    let u = src_var as u32;
    let pat = format!(
        "23 c0 ?? ?? ?? ?? 06 80 ?? ?? ?? ?? 23 c0 ?? ?? ?? ?? 06 80 ?? ?? ?? ?? 23 c0 {} 06 80 ?? ?? ?? ?? 23 c0 {}",
        hex4(t),
        hex4(u)
    );
    let c = find(code, &pat).ok_or_else(|| missing("pointers"))?;
    let a = be32(code, c + 8).ok_or_else(|| missing("pointers"))?;
    let b = be32(code, c + 20).ok_or_else(|| missing("pointers"))?;
    let cc = be32(code, c + 32).ok_or_else(|| missing("pointers"))?;
    let table = MAP_HEADER + a + b;
    let sources = table + cc;
    let frames = (0..8)
        .map(|f| {
            data.get(table + f * 32..table + f * 32 + count)
                .map(|t| t.to_vec())
                .ok_or("tile animation table exceeds ALLDATA.CRN".to_string())
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(TileAnimation {
        first,
        frames,
        sources: decode_map_tiles(data, sources, 128)?,
    })
}

fn hex4(v: u32) -> String {
    let b = v.to_be_bytes();
    format!("{:02x} {:02x} {:02x} {:02x}", b[0], b[1], b[2], b[3])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blank_alldata() -> Vec<u8> {
        vec![0u8; 0x26500]
    }

    #[test]
    fn map_tile_row_planes() {
        let mut d = blank_alldata();
        // tile 0: row 0 plane 0 = 0x80 (pixel 0), row 0 plane 3 = 0x01 (pixel 7)
        d[MAP_TILES_A] = 0x80;
        d[MAP_TILES_A + 3] = 0x01;
        // row 7 plane 1 = 0xff
        d[MAP_TILES_A + 7 * 4 + 1] = 0xff;
        let t = decode_map_tiles(&d, MAP_TILES_A, 1).unwrap();
        assert_eq!(t[0].px[0], 1);
        assert_eq!(t[0].px[7], 8);
        assert_eq!(t[0].px[1], 0);
        assert!(t[0].px[7 * 8..8 * 8].iter().all(|&v| v == 2));
        assert!(decode_map_tiles(&d, d.len() - 8, 1).is_err());
    }

    #[test]
    fn font_bits() {
        let mut d = blank_alldata();
        d[FONT_OFFSET + 8] = 0b0100_0010; // glyph 1, row 0
        let f = decode_font(&d).unwrap();
        assert_eq!(f.len(), FONT_GLYPHS);
        assert_eq!(f[1].px[1], 1);
        assert_eq!(f[1].px[6], 1);
        assert_eq!(f[1].px[0], 0);
    }

    fn put_header(d: &mut [u8], entries: &[usize]) {
        for (i, e) in entries.iter().enumerate() {
            d[MAP_HEADER + 4 * i..MAP_HEADER + 4 * i + 4]
                .copy_from_slice(&(*e as u32).to_be_bytes());
        }
    }

    #[test]
    fn tile_attribute_table() {
        let mut d = blank_alldata();
        let mut entries = [0usize; 16];
        entries[TILE_ATTR_ENTRY] = 0x40;
        put_header(&mut d, &entries);
        d[MAP_HEADER + 0x40 + 9] = 0x31;
        let a = tile_attributes(&d).unwrap();
        assert_eq!(a[9], 1);
        assert_eq!(a[9] & ATTR_SOLID, ATTR_SOLID);
        assert_eq!(a[8], 0);
        entries[TILE_ATTR_ALT_ENTRY] = 0x140;
        put_header(&mut d, &entries);
        d[MAP_HEADER + 0x140 + 1] = 0x06;
        d[MAP_HEADER + 0x40 + 65] = 0x01;
        d[MAP_HEADER + 0x40 + 200] = 0x02;
        let i = interior_tile_attributes(&d).unwrap();
        assert_eq!((i[65], i[64], i[200], i[9]), (6, 0, 2, 1));
        entries[TILE_ATTR_ENTRY] = 0x10_0000;
        put_header(&mut d, &entries);
        assert!(tile_attributes(&d).is_err());
    }

    #[test]
    fn attribute_values() {
        assert_eq!(Attr::from_value(0), Attr::Open);
        assert_eq!(Attr::from_value(8), Attr::Open);
        assert_eq!(Attr::from_value(1), Attr::Blocked);
        assert_eq!(Attr::from_value(2), Attr::Door);
        assert_eq!(Attr::from_value(0x0A), Attr::Door);
        assert_eq!(Attr::from_value(3), Attr::StairsUp);
        assert_eq!(Attr::from_value(4), Attr::StairsDown);
        assert_eq!(Attr::from_value(5), Attr::Exit);
        assert_eq!(Attr::from_value(6), Attr::Blocked);
        assert_eq!(Attr::from_value(7), Attr::Blocked);
    }

    #[test]
    fn piece_layers_and_blocks() {
        let mut d = blank_alldata();
        // piece 0 at header+0x180: 2x1 blocks, 2 layers
        let p0 = 0x180;
        let o = MAP_HEADER + p0;
        d[o] = 2;
        d[o + 1] = 1;
        d[o + 2] = 2;
        d[o + 3..o + 5].copy_from_slice(&[1, 2]); // layer 0
        d[o + 5..o + 7].copy_from_slice(&[3, 4]); // layer 1
                                                  // block table at header+0x2000
        let bt = 0x2000;
        let entries = [p0, p0, p0, p0, p0, p0, p0, p0, p0, p0, p0, p0, p0, 0, 0, bt];
        put_header(&mut d, &entries);
        // block 1: all tile 5
        for k in 0..16 {
            d[MAP_HEADER + bt + 16 + k] = 5;
        }
        let pieces = map_pieces(&d).unwrap();
        assert_eq!(pieces[0].width, 2);
        assert_eq!(pieces[0].height, 1);
        assert_eq!(pieces[0].layers.len(), 2);
        assert_eq!(pieces[0].layers[0], vec![1, 2]);
        assert_eq!(pieces[0].layers[1], vec![3, 4]);
        assert_eq!(block_tiles(&d, 1).unwrap(), [5; 16]);

        // tile 5 in bank A: colour 7 everywhere
        for r in 0..8 {
            for p in 0..3 {
                d[MAP_TILES_A + 5 * 32 + r * 4 + p] = 0xff;
            }
        }
        let tiles = MapTiles::load(&d).unwrap();
        let img = render_piece_layer(&d, &tiles, &pieces[0], 0, TileBank::A).unwrap();
        assert_eq!((img.w, img.h), (64, 32));
        assert_eq!(img.px[0], 7); // block 1 -> tile 5
        assert_eq!(img.px[40], 0); // block 2 -> tile 0 (blank)
        assert!(render_piece_layer(&d, &tiles, &pieces[0], 2, TileBank::A).is_err());
    }

    #[test]
    fn world_tree_lookup() {
        let mut d = blank_alldata();
        // x: top 5, then bit pairs 2, 0, 3, 1; y: top 1, then 0, 0, 0, 0
        let x = (5 << 8) | 0b10_00_11_01;
        let y = 1 << 8;
        d[WORLD_LEVELS[0] + 8 + 5] = 7;
        d[WORLD_LEVELS[1] + 7 * 16 + 2] = 9;
        d[WORLD_LEVELS[2] + 9 * 16] = 3;
        d[WORLD_LEVELS[3] + 3 * 16 + 3] = 4;
        d[WORLD_LEVELS[4] + 4 * 16 + 1] = 42;
        assert_eq!(world_tile_index(&d, x, y).unwrap(), 42);
        assert_eq!(world_tile_index(&d, 0, 0).unwrap(), 0);
        // y bit pair 0 selects row: (x=1, y=2) at the lowest level
        d[WORLD_LEVELS[4] + 2 * 4 + 1] = 11;
        assert_eq!(world_tile_index(&d, 1, 2).unwrap(), 11);
    }
}
