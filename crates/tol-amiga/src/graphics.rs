//! Decoding of the Amiga graphics formats found on the Times of Lore disk.
//!
//! **Pictures** (`AMERICAN.GRA`: 11 intro screens, `AMER_END.DAT`: 5 ending
//! screens, `TOL.PIC`: the in-game screen frame). Each decompressed
//! picture chunk is 128 bytes of header followed by 32000 bytes of bitmap:
//! 320 x 200 pixels, 4 bitplanes (16 colours). The bitplanes are
//! **word-interleaved**: within each scanline, 2 bytes of plane 0, 2 bytes
//! of plane 1, 2 bytes of plane 2, 2 bytes of plane 3, then the next 16
//! pixels, and so on (20 groups of 8 bytes per line, 160 bytes per line).
//! The header holds 16 big-endian colour words (`0x0RGB`, 4 bits per gun)
//! at offset 4.
//!
//! **Sprite cells** (`CHARACT0..2.ST`: the three player characters,
//! `ALLDATA.CRN`: the first 132 cells). A cell is 32 x 32 pixels, stored as
//! 32 rows of 20 bytes: for each row, 4 bytes of plane 0, then 4 bytes each
//! of planes 1-4. Plane 0 is a **mask**: 1 = transparent, 0 = sprite pixel.
//! Planes 1-4 are colour bits 0-3.

pub type Rgb = [u8; 3];

pub const SCREEN_W: usize = 320;
pub const SCREEN_H: usize = 200;
pub const PICTURE_HEADER: usize = 128;
pub const PICTURE_BITMAP: usize = SCREEN_W / 8 * 4 * SCREEN_H; // 32000
pub const SPRITE_CELL_W: usize = 32;
pub const SPRITE_CELL_H: usize = 32;
pub const SPRITE_ROW_BYTES: usize = 20;
pub const SPRITE_CELL_BYTES: usize = SPRITE_ROW_BYTES * SPRITE_CELL_H; // 640

/// Converts an Amiga 12-bit colour word (`0x0RGB`) to 8-bit RGB.
pub fn amiga_rgb(word: u16) -> Rgb {
    let r = ((word >> 8) & 0xf) as u8;
    let g = ((word >> 4) & 0xf) as u8;
    let b = (word & 0xf) as u8;
    [r * 17, g * 17, b * 17]
}

/// The in-game 16-colour palette stored in `AM-GAME` (code offset
/// `$C1E`, copied to the copper list by the routine at `$446`). The game
/// converts it from Atari ST 3-bit-per-gun form to Amiga 4-bit form
/// (`c -> 2c+1` for `c > 0`) before use.
pub const GAME_PALETTE_ST: [u16; 16] = [
    0x000, 0x532, 0x753, 0x025, 0x036, 0x544, 0x322, 0x433, 0x222, 0x444, 0x777, 0x120, 0x030,
    0x240, 0x752, 0x530,
];

/// Expands an Atari ST colour word (3 bits per gun) to Amiga 4-bit form.
pub fn st_to_amiga_colour(w: u16) -> u16 {
    let mut out = 0;
    for sh in [0, 4, 8] {
        let mut c = (w >> sh) & 7;
        if c != 0 {
            c = c * 2 + 1;
        }
        out |= c << sh;
    }
    out
}

pub fn game_palette() -> [Rgb; 16] {
    let mut p = [[0u8; 3]; 16];
    for (i, w) in GAME_PALETTE_ST.iter().enumerate() {
        p[i] = amiga_rgb(st_to_amiga_colour(*w));
    }
    p
}

/// An indexed image; `transparent[i]` marks pixels not drawn (sprite mask).
#[derive(Debug, Clone)]
pub struct IndexedImage {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
    pub transparent: Vec<bool>,
}

impl IndexedImage {
    pub fn new(w: usize, h: usize) -> Self {
        IndexedImage {
            w,
            h,
            px: vec![0; w * h],
            transparent: vec![false; w * h],
        }
    }

    /// Renders to RGB; transparent pixels get `bg`.
    pub fn to_rgb(&self, pal: &[Rgb], bg: Rgb) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.w * self.h * 3);
        for i in 0..self.w * self.h {
            let c = if self.transparent[i] {
                bg
            } else {
                pal.get(self.px[i] as usize)
                    .copied()
                    .unwrap_or([255, 0, 255])
            };
            out.extend_from_slice(&c);
        }
        out
    }
}

/// A decoded picture: bitmap plus its own palette.
#[derive(Debug, Clone)]
pub struct Picture {
    pub image: IndexedImage,
    pub palette: [Rgb; 16],
}

/// Decodes one decompressed picture chunk (128-byte header + 32000-byte
/// word-interleaved bitmap). `TOL.PIC` has no header: pass it with
/// `header_len = 0`; its palette then comes back black and the caller can
/// use [`game_palette`].
pub fn decode_picture(chunk: &[u8], header_len: usize) -> Result<Picture, String> {
    if chunk.len() < header_len + PICTURE_BITMAP {
        return Err(format!(
            "picture too short: {} bytes (need {})",
            chunk.len(),
            header_len + PICTURE_BITMAP
        ));
    }
    let mut palette = [[0u8; 3]; 16];
    if header_len >= 4 + 32 {
        let words: Vec<u16> = (0..16)
            .map(|i| u16::from_be_bytes([chunk[4 + 2 * i], chunk[5 + 2 * i]]))
            .collect();
        // The pictures carry Atari ST palettes (3 bits per gun, every
        // nibble 0-7); the game expands them like the in-game palette
        // (`c -> 2c+1`), so white is `$FFF`, not `$777`.
        let st = words.iter().all(|w| w & 0x888 == 0);
        for (p, &w) in palette.iter_mut().zip(&words) {
            *p = amiga_rgb(if st { st_to_amiga_colour(w) } else { w });
        }
    }
    let bm = &chunk[header_len..header_len + PICTURE_BITMAP];
    let mut image = IndexedImage::new(SCREEN_W, SCREEN_H);
    let bpr = SCREEN_W / 8; // 40
    let stride = bpr * 4; // 160
    for y in 0..SCREEN_H {
        let line = &bm[y * stride..(y + 1) * stride];
        for u in 0..bpr / 2 {
            for p in 0..4 {
                for k in 0..2 {
                    let b = line[(u * 4 + p) * 2 + k];
                    for bit in 0..8 {
                        if b & (0x80 >> bit) != 0 {
                            let x = (u * 2 + k) * 8 + bit;
                            image.px[y * SCREEN_W + x] |= 1 << p;
                        }
                    }
                }
            }
        }
    }
    Ok(Picture { image, palette })
}

/// Number of 32x32 sprite cells in a decompressed sprite file.
pub fn sprite_cell_count(data: &[u8]) -> usize {
    data.len() / SPRITE_CELL_BYTES
}

/// Decodes sprite cell `index`.
pub fn decode_sprite_cell(data: &[u8], index: usize) -> Result<IndexedImage, String> {
    let start = index * SPRITE_CELL_BYTES;
    if start + SPRITE_CELL_BYTES > data.len() {
        return Err(format!("sprite cell {index} out of range"));
    }
    let cell = &data[start..start + SPRITE_CELL_BYTES];
    let mut img = IndexedImage::new(SPRITE_CELL_W, SPRITE_CELL_H);
    for y in 0..SPRITE_CELL_H {
        let row = &cell[y * SPRITE_ROW_BYTES..(y + 1) * SPRITE_ROW_BYTES];
        for x in 0..SPRITE_CELL_W {
            let bit = 0x80 >> (x % 8);
            let plane = |p: usize| row[p * 4 + x / 8] & bit != 0;
            let i = y * SPRITE_CELL_W + x;
            img.transparent[i] = plane(0);
            let mut v = 0u8;
            for p in 1..5 {
                if plane(p) {
                    v |= 1 << (p - 1);
                }
            }
            img.px[i] = v;
        }
    }
    Ok(img)
}

/// The part of `ALLDATA.CRN` that holds the main set of 32x32 sprite
/// cells (NPCs, small monsters, items): 132 cells.
pub const ALLDATA_SPRITE_BYTES: usize = 0x14A00;

/// `ALLDATA.CRN` continues with more 32x32 cells in the same row format
/// from [`ALLDATA_SPRITE_BYTES`] up to here (26 cells; the first ones are
/// large monster portraits/heads), followed by zeros up to `0x1CA80`.
pub const ALLDATA_EXTRA_CELLS_END: usize = 0x18B00;

pub const TILE16_W: usize = 16;
pub const TILE16_H: usize = 16;
/// 16x16 tile, 5 planes, tile-planar: 32 bytes per plane.
pub const TILE16_BYTES: usize = 32 * 5;

/// Decodes a block of 16x16 tiles in the tile-planar 5-plane format used
/// by `ZDATA.PRG` (the dungeon / building wall tiles of the 3D view): each
/// tile is 160 bytes = 5 planes x 32 bytes, each plane 16 rows x 2 bytes.
/// The colour is taken from planes `colour_planes` (bit `k` = plane
/// `colour_planes[k]`). In `ZDATA.PRG` planes 1-3 carry most of the
/// picture while planes 0 and 4 are sparse; the exact meaning of planes 0
/// and 4 is not confirmed yet.
pub fn decode_tile16_block(data: &[u8], colour_planes: [usize; 4]) -> Vec<IndexedImage> {
    let n = data.len() / TILE16_BYTES;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = &data[i * TILE16_BYTES..(i + 1) * TILE16_BYTES];
        let mut img = IndexedImage::new(TILE16_W, TILE16_H);
        for y in 0..TILE16_H {
            for x in 0..TILE16_W {
                let bit = 0x80 >> (x % 8);
                let plane = |p: usize| t[p * 32 + y * 2 + x / 8] & bit != 0;
                let mut v = 0u8;
                for (k, &p) in colour_planes.iter().enumerate() {
                    if p < 5 && plane(p) {
                        v |= 1 << k;
                    }
                }
                img.px[y * TILE16_W + x] = v;
            }
        }
        out.push(img);
    }
    out
}

/// Section boundaries of `ZDATA.PRG`: 12 big-endian longs at the start of
/// the decompressed file (offsets relative to the file start). Duplicate
/// entries are collapsed. Returns `(start, end)` pairs.
pub fn zdata_sections(data: &[u8]) -> Vec<(usize, usize)> {
    if data.len() < 48 {
        return Vec::new();
    }
    let mut offs: Vec<usize> = (0..12)
        .map(|i| u32::from_be_bytes(data[4 * i..4 * i + 4].try_into().unwrap()) as usize)
        .collect();
    offs.dedup();
    let mut out = Vec::new();
    for w in offs.windows(2) {
        if w[0] <= w[1] && w[1] <= data.len() {
            out.push((w[0], w[1]));
        }
    }
    out
}

/// The command icon bar's pointer: sprite cell 0 of `ALLDATA.CRN`, a
/// hand pointing left. `AM-GAME` draws it as sprite slot 0 (frame
/// `$CFE` = 0) at x = icon * 36 + 30, y = `$B0` = 176 (`$5BE8`,
/// `$6204`), so the fingertip sits on the chosen icon and the wrist
/// runs off the bottom of the 200-line screen. It has one frame.
pub const MENU_POINTER_CELL: usize = 0;

/// Where the Amiga puts the pointer's top-left corner for icon `icon`
/// (0-7, left to right) on the 320x200 screen.
pub const MENU_POINTER_X0: usize = 30;
pub const MENU_POINTER_STEP: usize = 36;
pub const MENU_POINTER_Y: usize = 176;

/// Decodes the icon bar's hand pointer from decompressed `ALLDATA.CRN`.
/// Fails if the data is too short or the cell is empty.
pub fn menu_pointer(alldata: &[u8]) -> Result<IndexedImage, String> {
    let img = decode_sprite_cell(alldata, MENU_POINTER_CELL)?;
    if img.transparent.iter().all(|&t| t) {
        return Err("menu pointer cell is empty".into());
    }
    Ok(img)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_conversions() {
        assert_eq!(amiga_rgb(0x0f80), [255, 136, 0]);
        assert_eq!(st_to_amiga_colour(0x753), 0xfb7);
        assert_eq!(st_to_amiga_colour(0x000), 0x000);
        assert_eq!(game_palette()[10], [255, 255, 255]);
    }

    #[test]
    fn picture_header_palette_and_word_interleave() {
        let mut chunk = vec![0u8; PICTURE_HEADER + PICTURE_BITMAP];
        chunk[4 + 2] = 0x0f; // colour 1 = red
                             // First scanline: unit 0 = planes 0,1,2,3 each 2 bytes.
        chunk[PICTURE_HEADER] = 0x80; // plane 0, pixel 0
        chunk[PICTURE_HEADER + 7] = 0x01; // plane 3, pixel 15
                                          // Second scanline: plane 1, pixel 1
        chunk[PICTURE_HEADER + 160 + 2] = 0x40;
        let p = decode_picture(&chunk, PICTURE_HEADER).unwrap();
        assert_eq!(p.image.px[0], 1);
        assert_eq!(p.image.px[15], 8);
        assert_eq!(p.image.px[SCREEN_W + 1], 2);
        assert_eq!(p.image.px[1], 0);
        assert_eq!(p.palette[1], [255, 0, 0]);
    }

    #[test]
    fn picture_without_header() {
        let chunk = vec![0u8; PICTURE_BITMAP];
        let p = decode_picture(&chunk, 0).unwrap();
        assert!(p.image.px.iter().all(|&v| v == 0));
        assert!(decode_picture(&chunk[..100], 0).is_err());
    }

    #[test]
    fn sprite_cell_mask_and_planes() {
        let mut cell = vec![0u8; 2 * SPRITE_CELL_BYTES];
        let base = SPRITE_CELL_BYTES;
        cell[base] = 0x80; // mask plane: pixel 0 transparent
        cell[base + 4] = 0x40; // colour plane 0, pixel 1
        cell[base + 16 + 3] = 0x01; // colour plane 3, pixel 31
        let img = decode_sprite_cell(&cell, 1).unwrap();
        assert!(img.transparent[0]);
        assert!(!img.transparent[1]);
        assert_eq!(img.px[1], 1);
        assert_eq!(img.px[31], 8);
        assert_eq!(sprite_cell_count(&cell), 2);
        assert!(decode_sprite_cell(&cell, 2).is_err());
    }

    #[test]
    fn tile16_tile_planar() {
        let mut d = vec![0u8; 2 * TILE16_BYTES];
        // tile 1: plane 2, row 3, pixel 9 -> colour bit 1 when planes [1,2,3,x]
        let t = TILE16_BYTES;
        d[t + 2 * 32 + 3 * 2 + 1] = 0x40;
        let tiles = decode_tile16_block(&d, [1, 2, 3, 4]);
        assert_eq!(tiles.len(), 2);
        assert_eq!(tiles[1].px[3 * 16 + 9], 2);
        assert_eq!(tiles[1].px[3 * 16 + 8], 0);
        assert!(tiles[0].px.iter().all(|&v| v == 0));
    }

    #[test]
    fn zdata_section_table() {
        let mut d = vec![0u8; 0x300];
        let offs: [u32; 12] = [
            0x30, 0x100, 0x200, 0x200, 0x280, 0x280, 0x300, 0x300, 0x300, 0x300, 0x300, 0x300,
        ];
        for (i, o) in offs.iter().enumerate() {
            d[4 * i..4 * i + 4].copy_from_slice(&o.to_be_bytes());
        }
        assert_eq!(
            zdata_sections(&d),
            vec![
                (0x30, 0x100),
                (0x100, 0x200),
                (0x200, 0x280),
                (0x280, 0x300)
            ]
        );
    }

    #[test]
    fn menu_pointer_decodes_cell_zero() {
        let mut data = vec![0u8; SPRITE_CELL_BYTES * 2];
        // Row 12: mask bit clear (opaque) for pixel 3, colour bit 0 set.
        let row = 12 * SPRITE_ROW_BYTES;
        data[row..row + 4].copy_from_slice(&0xffff_ffffu32.to_be_bytes());
        data[row] = 0xef;
        data[row + 4] = 0x10;
        let img = menu_pointer(&data).unwrap();
        assert_eq!((img.w, img.h), (32, 32));
        assert!(!img.transparent[12 * 32 + 3]);
        assert_eq!(img.px[12 * 32 + 3], 1);
        assert!(img.transparent[12 * 32 + 4]);
        // An empty cell or short data is an error.
        let mut empty = vec![0u8; SPRITE_CELL_BYTES];
        for y in 0..32 {
            let r = y * SPRITE_ROW_BYTES;
            empty[r..r + 4].copy_from_slice(&0xffff_ffffu32.to_be_bytes());
        }
        assert!(menu_pointer(&empty).is_err());
        assert!(menu_pointer(&data[..10]).is_err());
    }
}
