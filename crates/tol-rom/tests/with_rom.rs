//! Checks that need the user's own ROM. Set `TOL_ROM` to the ROM file;
//! without it these tests skip themselves (CI has no ROM).

use std::path::PathBuf;
use tol_rom::chr::tile_sheets;
use tol_rom::ines::Rom;
use tol_rom::palette::palette_sets;
use tol_rom::verify::{hashes, identify, Verification, TOL_USA};

fn rom() -> Option<Rom> {
    let Some(p) = std::env::var_os("TOL_ROM") else {
        eprintln!("skipped: TOL_ROM is not set");
        return None;
    };
    let p = PathBuf::from(p);
    let path = if p.is_dir() {
        p.join("Times of Lore (USA).nes")
    } else {
        p
    };
    Some(Rom::parse(std::fs::read(path).expect("read TOL_ROM")).expect("parse ROM"))
}

#[test]
fn known_usa_dump_verifies() {
    let Some(rom) = rom() else { return };
    let h = hashes(&rom);
    if h.prg_crc32 != TOL_USA.prg_crc32 {
        eprintln!(
            "TOL_ROM is not the known USA dump (PRG CRC32 {:08X}); skipping",
            h.prg_crc32
        );
        return;
    }
    assert_eq!(identify(&rom), Verification::Known(&TOL_USA));
    assert_eq!(h.prg_sha1, TOL_USA.prg_sha1);
    assert!(rom.header.nes2);
    assert_eq!(rom.header.mapper, 2);
}

#[test]
fn tile_sheets_and_palettes_are_found() {
    let Some(rom) = rom() else { return };
    if hashes(&rom).prg_crc32 != TOL_USA.prg_crc32 {
        return;
    }
    let sheets = tile_sheets(&rom);
    assert_eq!(sheets.len(), 22);
    let total: usize = sheets.iter().map(|s| s.block_count()).sum();
    assert_eq!(total, 664);
    assert_eq!(palette_sets(&rom).len(), 16);
    // All palette entries are valid NES colour indices.
    for p in palette_sets(&rom) {
        assert!(p.0.iter().all(|&c| c < 0x40));
    }
}
