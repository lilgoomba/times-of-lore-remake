//! Tests that build their own tiny ROM images: no game data needed.

use tol_rom::chr::{decode_block, decode_tile, tile_sheets};
use tol_rom::ines::{Header, Mirroring, Rom};
use tol_rom::verify::{identify, Verification};

/// Build a NES 2.0 image with 8 PRG banks; `fill(bank, offset_in_bank)`
/// gives each byte.
fn make_rom(header: [u8; 16], fill: impl Fn(usize, usize) -> u8) -> Vec<u8> {
    let mut v = header.to_vec();
    for bank in 0..8 {
        for off in 0..0x4000 {
            v.push(fill(bank, off));
        }
    }
    v
}

const NES2_UNROM: [u8; 16] = [
    b'N', b'E', b'S', 0x1A, 0x08, 0x00, 0x21, 0x08, 0x00, 0x00, 0x00, 0x07, 0, 0, 0, 0,
];

#[test]
fn parses_nes2_unrom_header() {
    let h = Header::parse(&NES2_UNROM).unwrap();
    assert!(h.nes2);
    assert_eq!(h.mapper, 2);
    assert_eq!(h.prg_rom_size, 128 * 1024);
    assert_eq!(h.chr_rom_size, 0);
    assert_eq!(h.chr_ram_size, 8 * 1024);
    assert_eq!(h.mirroring, Mirroring::Vertical);
    assert!(!h.battery);
}

#[test]
fn parses_plain_ines_header() {
    let mut hdr = NES2_UNROM;
    hdr[7] = 0x00; // plain iNES, mapper high nibble 0
    hdr[6] = 0x20; // mapper low nibble 2, horizontal mirroring
    let h = Header::parse(&hdr).unwrap();
    assert!(!h.nes2);
    assert_eq!(h.mapper, 2);
    assert_eq!(h.mirroring, Mirroring::Horizontal);
    assert_eq!(h.chr_ram_size, 0);
}

#[test]
fn rejects_bad_files() {
    assert!(Header::parse(b"abc").is_err());
    assert!(Header::parse(&[0; 16]).is_err());
    let mut short = NES2_UNROM.to_vec();
    short.extend_from_slice(&[0; 100]);
    assert!(Rom::parse(short).is_err());
}

#[test]
fn synthetic_rom_is_not_the_known_dump() {
    let rom = Rom::parse(make_rom(NES2_UNROM, |_, _| 0)).unwrap();
    assert_eq!(identify(&rom), Verification::CompatibleLayout);
}

/// Lay out a graphics bank: $8002 -> first-level table at $8010, whose
/// entry 0 points to a block-pointer table at $8020 with one block at $8100.
fn graphics_bank(stream: &[u8]) -> impl Fn(usize, usize) -> u8 + '_ {
    move |bank, off| {
        if bank != 3 {
            return 0xFF;
        }
        let put16 =
            |addr: usize| -> Option<[u8; 2]> { Some([(addr & 0xFF) as u8, (addr >> 8) as u8]) };
        match off {
            0x002..=0x003 => put16(0x8010).unwrap()[off - 0x002],
            0x010..=0x011 => put16(0x8020).unwrap()[off - 0x010],
            0x020..=0x021 => put16(0x8100).unwrap()[off - 0x020],
            0x022..=0x023 => 0xFF,
            o if (0x100..0x100 + stream.len()).contains(&o) => stream[o - 0x100],
            _ => 0xFF,
        }
    }
}

#[test]
fn decodes_control_zero_as_48_literals_and_ramp_tail() {
    let mut stream = vec![0x00];
    stream.extend((0..48).map(|i| 0x80 | (i as u8 & 0x3F)));
    let rom = Rom::parse(make_rom(NES2_UNROM, graphics_bank(&stream))).unwrap();
    let (out, used) = decode_block(&rom, 3, 0x8100);
    assert_eq!(used, 49);
    for (i, &b) in out.iter().enumerate().take(48) {
        assert_eq!(b, 0x80 | (i as u8 & 0x3F));
    }
    for (i, &b) in out.iter().enumerate().skip(48) {
        assert_eq!(b, i as u8, "tail keeps the initial ramp");
    }
}

#[test]
fn decodes_masked_chunks() {
    // Control byte 0b1010_0000: chunks 0 and 2 masked, others literal.
    // Chunk 0 mask 0b1111_1111: keep ramp.
    // Chunk 2 mask 0b1010_1010: keep ramp on even positions, literal on odd.
    let mut stream = vec![0b1010_0000];
    stream.push(0xFF); // mask for chunk 0
    stream.extend([0xA1; 8]); // chunk 1 literal
    stream.push(0b1010_1010); // mask for chunk 2
    stream.extend([0xB1, 0xB2, 0xB3, 0xB4]); // literals for odd positions
    stream.extend([0xC0; 8]); // chunk 3
    stream.extend([0xC1; 8]); // chunk 4
    stream.extend([0xC2; 8]); // chunk 5
    stream.extend([0xC3; 8]); // chunk 6
    stream.extend([0xC4; 8]); // chunk 7
    let rom = Rom::parse(make_rom(NES2_UNROM, graphics_bank(&stream))).unwrap();
    let (out, used) = decode_block(&rom, 3, 0x8100);
    assert_eq!(&out[0..8], &[0, 1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(&out[8..16], &[0xA1; 8]);
    assert_eq!(&out[16..24], &[16, 0xB1, 18, 0xB2, 20, 0xB3, 22, 0xB4]);
    assert_eq!(&out[24..32], &[0xC0; 8]);
    assert_eq!(&out[56..64], &[0xC4; 8]);
    assert_eq!(used, stream.len());
}

#[test]
fn finds_sheets_through_pointer_tables() {
    let stream = [0x00u8; 49];
    let rom = Rom::parse(make_rom(NES2_UNROM, graphics_bank(&stream))).unwrap();
    let sheets = tile_sheets(&rom);
    assert_eq!(sheets.len(), 1);
    assert_eq!(sheets[0].bank, 3);
    assert_eq!(sheets[0].block_count(), 1);
    assert_eq!(sheets[0].tile_count(), 4);
}

#[test]
fn decodes_2bpp_tile_planes() {
    // Row 0: low plane 0b1010_0000, high plane 0b1100_0000 -> pixels 3,2,1,0...
    let mut tile = [0u8; 16];
    tile[0] = 0b1010_0000;
    tile[8] = 0b1100_0000;
    let px = decode_tile(&tile);
    assert_eq!(&px[0..4], &[3, 2, 1, 0]);
}
