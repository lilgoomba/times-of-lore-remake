//! iNES and NES 2.0 header parsing.

use std::fmt;

/// Size of the iNES header in bytes.
pub const HEADER_LEN: usize = 16;
/// PRG-ROM bank size used by the header's size field (16 KiB).
pub const PRG_BANK: usize = 16 * 1024;
/// CHR-ROM bank size used by the header's size field (8 KiB).
pub const CHR_BANK: usize = 8 * 1024;

const MAGIC: [u8; 4] = [b'N', b'E', b'S', 0x1A];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeaderError {
    TooShort { len: usize },
    BadMagic,
    Truncated { expected: usize, len: usize },
}

impl fmt::Display for HeaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HeaderError::TooShort { len } => {
                write!(
                    f,
                    "file is {len} bytes, shorter than the 16-byte iNES header"
                )
            }
            HeaderError::BadMagic => write!(f, "not an iNES ROM: missing the 'NES\\x1a' signature"),
            HeaderError::Truncated { expected, len } => {
                write!(
                    f,
                    "ROM is truncated: header describes {expected} bytes, file has {len}"
                )
            }
        }
    }
}

impl std::error::Error for HeaderError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mirroring {
    Horizontal,
    Vertical,
    FourScreen,
}

impl fmt::Display for Mirroring {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Mirroring::Horizontal => "horizontal",
            Mirroring::Vertical => "vertical",
            Mirroring::FourScreen => "four-screen",
        })
    }
}

/// Parsed cartridge header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// True when bytes 7 bits 2-3 equal 2 (NES 2.0 format).
    pub nes2: bool,
    pub prg_rom_size: usize,
    pub chr_rom_size: usize,
    /// NES 2.0 only: volatile CHR-RAM in bytes (0 for plain iNES).
    pub chr_ram_size: usize,
    /// NES 2.0 only: battery-backed CHR-RAM in bytes.
    pub chr_nvram_size: usize,
    pub mapper: u16,
    pub submapper: u8,
    pub mirroring: Mirroring,
    pub battery: bool,
    pub trainer: bool,
}

fn ram_shift(n: u8) -> usize {
    if n == 0 {
        0
    } else {
        64usize << n
    }
}

impl Header {
    pub fn parse(data: &[u8]) -> Result<Header, HeaderError> {
        if data.len() < HEADER_LEN {
            return Err(HeaderError::TooShort { len: data.len() });
        }
        if data[..4] != MAGIC {
            return Err(HeaderError::BadMagic);
        }
        let f6 = data[6];
        let f7 = data[7];
        let nes2 = f7 & 0x0C == 0x08;
        let mut mapper = ((f6 >> 4) as u16) | ((f7 & 0xF0) as u16);
        let mut submapper = 0;
        let mut prg = data[4] as usize * PRG_BANK;
        let mut chr = data[5] as usize * CHR_BANK;
        let mut chr_ram = 0;
        let mut chr_nvram = 0;
        if nes2 {
            mapper |= ((data[8] & 0x0F) as u16) << 8;
            submapper = data[8] >> 4;
            // Size MSB nibbles. (Exponent-notation sizes, nibble 0xF, are not
            // used by any Times of Lore dump; they are treated as plain.)
            prg += ((data[9] & 0x0F) as usize) << 8 << 14;
            chr += ((data[9] >> 4) as usize) << 8 << 13;
            chr_ram = ram_shift(data[11] & 0x0F);
            chr_nvram = ram_shift(data[11] >> 4);
        }
        let mirroring = if f6 & 0x08 != 0 {
            Mirroring::FourScreen
        } else if f6 & 0x01 != 0 {
            Mirroring::Vertical
        } else {
            Mirroring::Horizontal
        };
        Ok(Header {
            nes2,
            prg_rom_size: prg,
            chr_rom_size: chr,
            chr_ram_size: chr_ram,
            chr_nvram_size: chr_nvram,
            mapper,
            submapper,
            mirroring,
            battery: f6 & 0x02 != 0,
            trainer: f6 & 0x04 != 0,
        })
    }

    /// Offset of PRG-ROM in the file.
    pub fn prg_offset(&self) -> usize {
        HEADER_LEN + if self.trainer { 512 } else { 0 }
    }
}

/// A loaded ROM image: the header and the PRG-ROM bytes.
#[derive(Debug, Clone)]
pub struct Rom {
    pub header: Header,
    /// Whole file, header included.
    pub file: Vec<u8>,
}

impl Rom {
    pub fn parse(file: Vec<u8>) -> Result<Rom, HeaderError> {
        let header = Header::parse(&file)?;
        let expected = header.prg_offset() + header.prg_rom_size + header.chr_rom_size;
        if file.len() < expected {
            return Err(HeaderError::Truncated {
                expected,
                len: file.len(),
            });
        }
        Ok(Rom { header, file })
    }

    pub fn load(path: &std::path::Path) -> std::io::Result<Result<Rom, HeaderError>> {
        Ok(Rom::parse(std::fs::read(path)?))
    }

    /// PRG-ROM bytes (without header/trainer).
    pub fn prg(&self) -> &[u8] {
        let start = self.header.prg_offset();
        &self.file[start..start + self.header.prg_rom_size]
    }

    /// Number of 16 KiB PRG banks.
    pub fn prg_banks(&self) -> usize {
        self.header.prg_rom_size / PRG_BANK
    }

    /// One 16 KiB PRG bank.
    pub fn prg_bank(&self, bank: usize) -> Option<&[u8]> {
        let prg = self.prg();
        let start = bank.checked_mul(PRG_BANK)?;
        prg.get(start..start + PRG_BANK)
    }

    /// Read a byte through the UNROM CPU map with `bank` in $8000-$BFFF and
    /// the last bank fixed at $C000-$FFFF.
    pub fn cpu_read(&self, bank: usize, addr: u16) -> Option<u8> {
        let addr = addr as usize;
        if addr >= 0xC000 {
            let last = self.prg_banks().checked_sub(1)?;
            self.prg().get(last * PRG_BANK + addr - 0xC000).copied()
        } else if addr >= 0x8000 {
            self.prg_bank(bank).map(|b| b[addr - 0x8000])
        } else {
            None
        }
    }

    /// Read a little-endian word through the CPU map.
    pub fn cpu_read16(&self, bank: usize, addr: u16) -> Option<u16> {
        let lo = self.cpu_read(bank, addr)? as u16;
        let hi = self.cpu_read(bank, addr.wrapping_add(1))? as u16;
        Some(lo | (hi << 8))
    }
}
