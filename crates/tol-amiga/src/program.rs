//! Game data that lives in the main program `AM-GAME` rather than in
//! `ALLDATA.CRN`: where the buildings and dungeons (the map pieces) are
//! placed on the outdoor world, which layer is shown inside, and which
//! doors are locked.
//!
//! The ADF and the WHDLoad release contain different builds of `AM-GAME`
//! with the tables at different addresses, so they are found by matching
//! the code that uses them (absolute operands are wildcards) and reading
//! the addresses from the instructions. Code addresses are relative to
//! the start of the code (file offset `$1C` of the decompressed program).
//! See `docs/amiga-notes.md`, "Buildings and entrances".

use crate::maps::MAP_PIECE_COUNT;

/// Offset of the code in a decompressed `AM-GAME` (`bra.b $1c` header).
pub const CODE_START: usize = 0x1C;
/// Piece type of an unused placement slot.
pub const PLACEMENT_UNUSED: u16 = 127;
/// Maximum number of placements read (the game has 47 slots).
const MAX_PLACEMENTS: usize = 128;

/// One building or dungeon placed on the outdoor world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    /// Slot number (what the game stores as the "current building").
    pub slot: usize,
    /// Map piece (header entry 0..13 of `ALLDATA.CRN`).
    pub piece: usize,
    /// Top-left corner on the world, in 8x8 tiles.
    pub x: usize,
    pub y: usize,
}

/// Placement tables read from `AM-GAME`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placements {
    pub list: Vec<Placement>,
    /// Per piece: the layer shown when the player enters (the game sets
    /// its floor variable to this value XOR 3; layer = floor XOR 3).
    pub entry_layer: [u8; MAP_PIECE_COUNT],
    /// Per piece: item needed to open the door, or `None` if the door is
    /// not locked (table bytes with bit 7 set).
    pub lock_item: [Option<u8>; MAP_PIECE_COUNT],
}

fn be16(d: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*d.get(o)?, *d.get(o + 1)?]))
}

fn be32(d: &[u8], o: usize) -> Option<usize> {
    Some(u32::from_be_bytes([*d.get(o)?, *d.get(o + 1)?, *d.get(o + 2)?, *d.get(o + 3)?]) as usize)
}

/// Finds `pat` in `code`; `None` bytes in the pattern match anything.
/// Returns the offset of the first match (only even offsets: 68000 code).
fn find(code: &[u8], pat: &[Option<u8>]) -> Option<usize> {
    if pat.len() > code.len() {
        return None;
    }
    (0..=code.len() - pat.len()).step_by(2).find(|&i| {
        pat.iter()
            .zip(&code[i..])
            .all(|(p, c)| p.map_or(true, |p| p == *c))
    })
}

/// Builds a pattern from hex text; `??` is a wildcard byte.
fn pattern(s: &str) -> Vec<Option<u8>> {
    s.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).ok())
        .collect()
}

/// The placement routine (`$4F64` in the ADF build):
/// `lea L,a2; moveq #0,d0; move.b X,d0; add.w d0,d0; add.w d0,d0;
/// movea.l (a2,d0.w),a0`, then later `lea TYPES,a1` and `lea POS,a1`.
const PAT_PLACE: &str = "45 f9 ?? ?? ?? ?? 70 00 10 39 ?? ?? ?? ?? d0 40 d0 40 20 72 00 00";
/// `lea TYPES,a1; move.w (a1,d5.w),d6`
const PAT_TYPES: &str = "43 f9 ?? ?? ?? ?? 3c 31 50 00";
/// `lea POS,a1; move.w (a1,d5.w),d0; move.w 2(a1,d5.w),d1`
const PAT_POS: &str = "43 f9 ?? ?? ?? ?? 30 31 50 00 32 31 50 02";
/// Door handler (`$77DC`): `add.w d0,d0; lea TYPES,a0; move.w (a0,d0.w),d0;
/// lea LOCKS,a0; moveq #0,d4; move.b (a0,d0.w),d4`
const PAT_LOCKS: &str = "d0 40 41 f9 ?? ?? ?? ?? 30 30 00 00 41 f9 ?? ?? ?? ?? 78 00 18 30 00 00";
/// Door handler (`$782A`): `add.w d0,d0; lea LAYERS,a0; move.w (a0,d0.w),FLOOR`
const PAT_LAYERS: &str = "d0 40 41 f9 ?? ?? ?? ?? 33 f0 00 00";

impl Placements {
    /// Reads the tables from a decompressed `AM-GAME`.
    pub fn from_program(prog: &[u8]) -> Result<Placements, String> {
        let code = prog.get(CODE_START..).ok_or("AM-GAME too short")?;
        let missing = |what: &str| format!("AM-GAME: {what} not found (unknown build?)");
        let place = find(code, &pattern(PAT_PLACE)).ok_or_else(|| missing("placement code"))?;
        let window = &code[place..(place + 0x80).min(code.len())];
        let t = find(window, &pattern(PAT_TYPES)).ok_or_else(|| missing("placement types"))?;
        let p = find(window, &pattern(PAT_POS)).ok_or_else(|| missing("placement positions"))?;
        let types = be32(window, t + 2).ok_or("AM-GAME: bad operand")?;
        let pos = be32(window, p + 2).ok_or("AM-GAME: bad operand")?;
        let mut list = Vec::new();
        for slot in 0..MAX_PLACEMENTS {
            let piece = be16(code, types + 2 * slot).ok_or("AM-GAME: placement table cut short")?;
            if piece == 0xFFFF {
                break;
            }
            if piece == PLACEMENT_UNUSED || piece as usize >= MAP_PIECE_COUNT {
                continue;
            }
            let x = be16(code, pos + 4 * slot).ok_or("AM-GAME: position table cut short")?;
            let y = be16(code, pos + 4 * slot + 2).ok_or("AM-GAME: position table cut short")?;
            list.push(Placement {
                slot,
                piece: piece as usize,
                x: x as usize,
                y: y as usize,
            });
        }
        let l = find(code, &pattern(PAT_LOCKS)).ok_or_else(|| missing("door lock table"))?;
        let locks = be32(code, l + 14).ok_or("AM-GAME: bad operand")?;
        let e = find(code, &pattern(PAT_LAYERS)).ok_or_else(|| missing("entry layer table"))?;
        let layers = be32(code, e + 4).ok_or("AM-GAME: bad operand")?;
        let mut entry_layer = [0u8; MAP_PIECE_COUNT];
        let mut lock_item = [None; MAP_PIECE_COUNT];
        for i in 0..MAP_PIECE_COUNT {
            entry_layer[i] =
                be16(code, layers + 2 * i).ok_or("AM-GAME: layer table cut short")? as u8;
            let b = *code.get(locks + i).ok_or("AM-GAME: lock table cut short")?;
            lock_item[i] = (b & 0x80 == 0).then_some(b);
        }
        Ok(Placements {
            list,
            entry_layer,
            lock_item,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        pattern(s).into_iter().map(|b| b.unwrap_or(0)).collect()
    }

    fn put16(v: &mut Vec<u8>, at: usize, x: u16) {
        if v.len() < at + 2 {
            v.resize(at + 2, 0);
        }
        v[at..at + 2].copy_from_slice(&x.to_be_bytes());
    }

    /// A fake program with the three code fragments and the tables.
    fn fake() -> Vec<u8> {
        let mut code = vec![0u8; 0x100];
        code.extend(hex(
            "45 f9 00 00 30 00 70 00 10 39 00 00 7f 9e d0 40 d0 40 20 72 00 00 \
             43 f9 00 00 31 00 3c 31 50 00 4e 71 \
             43 f9 00 00 32 00 30 31 50 00 32 31 50 02",
        ));
        code.resize(0x200, 0);
        code.extend(hex(
            "d0 40 41 f9 00 00 31 00 30 30 00 00 41 f9 00 00 34 00 78 00 18 30 00 00",
        ));
        code.extend(hex("d0 40 41 f9 00 00 33 00 33 f0 00 00 00 01 12 62"));
        // Types: piece 3, unused, piece 0, end.
        for (i, t) in [3u16, 127, 0, 0xFFFF].iter().enumerate() {
            put16(&mut code, 0x3100 + 2 * i, *t);
        }
        for (i, (x, y)) in [(560u16, 544u16), (0, 0), (640, 560)].iter().enumerate() {
            put16(&mut code, 0x3200 + 4 * i, *x);
            put16(&mut code, 0x3202 + 4 * i, *y);
        }
        for i in 0..13 {
            put16(&mut code, 0x3300 + 2 * i, if i == 1 { 2 } else { 1 });
        }
        code.resize(0x3400 + 13, 0xFF);
        code[0x3400] = 0x7F;
        code[0x3400 + 12] = 0x21;
        let mut prog = vec![0u8; CODE_START];
        prog.extend(code);
        prog
    }

    #[test]
    fn reads_placements() {
        let p = Placements::from_program(&fake()).unwrap();
        assert_eq!(
            p.list,
            vec![
                Placement {
                    slot: 0,
                    piece: 3,
                    x: 560,
                    y: 544
                },
                Placement {
                    slot: 2,
                    piece: 0,
                    x: 640,
                    y: 560
                },
            ]
        );
        assert_eq!(p.entry_layer[0], 1);
        assert_eq!(p.entry_layer[1], 2);
        assert_eq!(p.lock_item[0], Some(0x7F));
        assert_eq!(p.lock_item[1], None);
        assert_eq!(p.lock_item[12], Some(0x21));
    }

    #[test]
    fn unknown_build_is_an_error() {
        assert!(Placements::from_program(&[0u8; 0x400]).is_err());
    }

    #[test]
    fn wildcard_search() {
        let code = [1, 2, 3, 4, 5, 6];
        assert_eq!(find(&code, &pattern("03 ?? 05")), Some(2));
        assert_eq!(
            find(&code, &pattern("02 03")),
            None,
            "odd offsets are skipped"
        );
    }
}
