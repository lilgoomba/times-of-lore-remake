//! CHR tile graphics.
//!
//! The Times of Lore cartridge uses CHR-RAM: there is no CHR-ROM, and the
//! tile patterns are stored compressed in PRG-ROM banks 1, 3 and 4. The
//! game's decompressor lives in the fixed bank (CPU `$E279`) and decodes one
//! *block* of 64 bytes = four 8x8 tiles per call. Blocks are grouped into
//! *sheets* of up to 32 blocks (128 tiles = 2 KiB of CHR) through two levels
//! of pointer tables at the start of each graphics bank.
//!
//! Compression (per block), reconstructed from the 6502 code:
//!
//! 1. The 64-byte output buffer is first filled with the ramp
//!    `00 01 02 ... 3F`. Bytes that the stream never writes keep that value.
//! 2. Read a control byte `C`.
//!    * `C == 0`: copy the next 48 bytes literally (the last 16 output
//!      bytes keep the ramp).
//!    * otherwise the 8 bits of `C`, MSB first, each describe an 8-byte
//!      chunk: `0` = 8 literal bytes; `1` = a mask byte follows whose 8
//!      bits, MSB first, say per byte `0` = literal, `1` = leave as is.

use crate::ines::Rom;

/// Bytes in one NES 8x8 2bpp tile.
pub const TILE_BYTES: usize = 16;
/// Bytes in one compressed block (four tiles).
pub const BLOCK_BYTES: usize = 64;
/// Maximum blocks in a sheet.
pub const MAX_BLOCKS_PER_SHEET: usize = 32;

/// PRG banks that hold graphics pointer tables.
pub const GRAPHICS_BANKS: [usize; 3] = [3, 1, 4];

/// CPU address of the pointer to the first-level table in a graphics bank.
const ROOT_PTR: u16 = 0x8002;
/// CPU address of the pointer to the palette table (bank 1).
pub const PALETTE_PTR: u16 = 0x8000;
/// PRG bank holding the palette table.
pub const PALETTE_BANK: usize = 1;

fn in_window(addr: u16) -> bool {
    (0x8000..0xC000).contains(&addr)
}

/// Decode one 64-byte block from `ptr` (CPU address) in PRG `bank`.
/// Returns the block and the number of compressed bytes consumed.
pub fn decode_block(rom: &Rom, bank: usize, ptr: u16) -> ([u8; BLOCK_BYTES], usize) {
    let mut out = [0u8; BLOCK_BYTES];
    for (i, b) in out.iter_mut().enumerate() {
        *b = i as u8;
    }
    let mut x = 0usize; // output position
    let mut y = 0u16; // input position

    let read = |y: u16| rom.cpu_read(bank, ptr.wrapping_add(y)).unwrap_or(0xFF);

    // Copies 8 literal bytes (subroutine $E2C6).
    let copy8 = |out: &mut [u8; BLOCK_BYTES], x: &mut usize, y: &mut u16| loop {
        out[*x] = read(*y);
        *x += 1;
        *y = y.wrapping_add(1);
        if *x & 7 == 0 {
            break;
        }
    };
    // Masked 8-byte chunk (subroutine $E2A3).
    let masked8 = |out: &mut [u8; BLOCK_BYTES], x: &mut usize, y: &mut u16| {
        let mut m = read(*y) as u16;
        *y = y.wrapping_add(1);
        loop {
            m <<= 1;
            if m & 0x100 == 0 {
                out[*x] = read(*y);
                *y = y.wrapping_add(1);
            }
            *x += 1;
            if *x & 7 == 0 {
                break;
            }
        }
    };

    let c = read(y);
    if c == 0 {
        y += 1;
        // jsr $E2C0 (3x), fall-through jsr $E2C3 (2x), fall-through $E2C6.
        for _ in 0..6 {
            copy8(&mut out, &mut x, &mut y);
        }
        return (out, y as usize);
    }
    y += 1;
    let mut cbits = c as u16;
    loop {
        cbits <<= 1;
        if cbits & 0x100 != 0 {
            masked8(&mut out, &mut x, &mut y);
        } else {
            copy8(&mut out, &mut x, &mut y);
        }
        if x >= BLOCK_BYTES {
            break;
        }
    }
    (out, y as usize)
}

/// One sheet of tiles: up to 32 decoded blocks.
#[derive(Debug, Clone)]
pub struct TileSheet {
    /// PRG bank holding the sheet's pointer table and data.
    pub bank: usize,
    /// Index of the sheet in the bank's first-level table.
    pub set: usize,
    /// CPU address of the sheet's block-pointer table.
    pub table_addr: u16,
    /// CPU addresses of the compressed blocks.
    pub block_addrs: Vec<u16>,
    /// Decoded CHR data, 64 bytes per block.
    pub data: Vec<u8>,
}

impl TileSheet {
    pub fn block_count(&self) -> usize {
        self.block_addrs.len()
    }
    pub fn tile_count(&self) -> usize {
        self.data.len() / TILE_BYTES
    }
    /// Human-readable name, e.g. "PRG bank 3, set 0".
    pub fn name(&self) -> String {
        format!("PRG bank {}, set {}", self.bank, self.set)
    }
    /// Short note on how the game uses this sheet at boot, if known.
    pub fn note(&self) -> Option<&'static str> {
        match (self.bank, self.set) {
            (3, 0) => Some("loaded at boot into CHR $0800-$0FFF"),
            (1, 0) => Some("loaded at boot into CHR $1800-$1FFF"),
            _ => None,
        }
    }
}

/// Read the block-pointer table of one sheet.
fn sheet_blocks(rom: &Rom, bank: usize, table: u16) -> Vec<u16> {
    let mut v = Vec::new();
    for i in 0..MAX_BLOCKS_PER_SHEET {
        let Some(p) = rom.cpu_read16(bank, table.wrapping_add(2 * i as u16)) else {
            break;
        };
        if !in_window(p) {
            break;
        }
        v.push(p);
    }
    v
}

/// Decode every tile sheet reachable from the graphics banks' tables.
pub fn tile_sheets(rom: &Rom) -> Vec<TileSheet> {
    let mut sheets = Vec::new();
    for &bank in &GRAPHICS_BANKS {
        let Some(root) = rom.cpu_read16(bank, ROOT_PTR) else {
            continue;
        };
        if !in_window(root) {
            continue;
        }
        for set in 0..8usize {
            let Some(table) = rom.cpu_read16(bank, root.wrapping_add(2 * set as u16)) else {
                break;
            };
            if !in_window(table) {
                continue;
            }
            let block_addrs = sheet_blocks(rom, bank, table);
            if block_addrs.is_empty() {
                continue;
            }
            let mut data = Vec::with_capacity(block_addrs.len() * BLOCK_BYTES);
            for &p in &block_addrs {
                let (b, _) = decode_block(rom, bank, p);
                data.extend_from_slice(&b);
            }
            sheets.push(TileSheet {
                bank,
                set,
                table_addr: table,
                block_addrs,
                data,
            });
        }
    }
    sheets
}

/// Decode an 8x8 NES 2bpp tile into colour indices 0-3, row-major.
pub fn decode_tile(tile: &[u8]) -> [u8; 64] {
    let mut px = [0u8; 64];
    for y in 0..8 {
        let lo = tile[y];
        let hi = tile[y + 8];
        for x in 0..8 {
            let bit = 7 - x;
            px[y * 8 + x] = ((lo >> bit) & 1) | (((hi >> bit) & 1) << 1);
        }
    }
    px
}

/// Position of tile `t` (0-3) inside a 16x16 block, as (column, row) in
/// 8x8 tiles. The game stores the four tiles of a 16x16 metatile in column
/// order: top-left, bottom-left, top-right, bottom-right (the same order as
/// two 8x16 sprites side by side).
pub fn metatile_pos(t: usize) -> (usize, usize) {
    (t / 2, t % 2)
}
