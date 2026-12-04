//! Identify a ROM against the known Times of Lore dumps.
//!
//! Hashes are recorded both for the whole file (16-byte header + PRG) and
//! for the PRG-ROM alone, because ROM databases such as No-Intro list the
//! headerless CRC32.

use crate::crc32::crc32;
use crate::ines::{Header, Rom};
use sha1::{Digest, Sha1};

/// A dump this project knows about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnownRom {
    pub name: &'static str,
    pub file_crc32: u32,
    pub file_sha1: &'static str,
    pub prg_crc32: u32,
    pub prg_sha1: &'static str,
}

/// Times of Lore (USA), NES-5T-USA, Toho, May 1991. No-Intro CRC 0F86FEB4
/// (headerless).
pub const TOL_USA: KnownRom = KnownRom {
    name: "Times of Lore (USA)",
    file_crc32: 0x5763_46D1,
    file_sha1: "47ff2f298a87baaed33719437fcf4be9ec8cbf82",
    prg_crc32: 0x0F86_FEB4,
    prg_sha1: "31c77ef1b9a5e8a4df131f07f198a455f5af5fc5",
};

pub const KNOWN_ROMS: &[KnownRom] = &[TOL_USA];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hashes {
    pub file_crc32: u32,
    pub file_sha1: String,
    pub prg_crc32: u32,
    pub prg_sha1: String,
}

fn sha1_hex(data: &[u8]) -> String {
    let mut h = Sha1::new();
    h.update(data);
    h.finalize().iter().fold(String::new(), |mut s, b| {
        use std::fmt::Write;
        let _ = write!(s, "{b:02x}");
        s
    })
}

pub fn hashes(rom: &Rom) -> Hashes {
    Hashes {
        file_crc32: crc32(&rom.file),
        file_sha1: sha1_hex(&rom.file),
        prg_crc32: crc32(rom.prg()),
        prg_sha1: sha1_hex(rom.prg()),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verification {
    /// PRG-ROM matches a known dump exactly.
    Known(&'static KnownRom),
    /// The header looks like Times of Lore (UNROM, 128 KiB PRG, CHR-RAM)
    /// but the contents differ (another region, a hack, a bad dump).
    CompatibleLayout,
    /// Not a Times of Lore cartridge layout.
    Unknown,
}

/// Expected cartridge layout of the USA release: mapper 2 (UNROM), 128 KiB
/// PRG-ROM, no CHR-ROM.
pub fn layout_matches(h: &Header) -> bool {
    h.mapper == 2 && h.prg_rom_size == 128 * 1024 && h.chr_rom_size == 0
}

pub fn identify(rom: &Rom) -> Verification {
    let hs = hashes(rom);
    for k in KNOWN_ROMS {
        if hs.prg_crc32 == k.prg_crc32 && hs.prg_sha1 == k.prg_sha1 {
            return Verification::Known(k);
        }
    }
    if layout_matches(&rom.header) {
        Verification::CompatibleLayout
    } else {
        Verification::Unknown
    }
}
