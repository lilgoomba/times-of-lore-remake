//! The Times of Lore NES soundtrack, played from the player's own ROM.
//!
//! The crate holds no music. It runs the cartridge's sound driver (PRG
//! bank 0, entry points `$8000` init and `$8003` per-frame play) on a small
//! 6502 core and a 2A03 APU model, exactly as the console's NMI does, and
//! produces PCM samples. See `docs/nes-music.md`.

pub mod apu;
pub mod cpu;
pub mod player;
pub mod songs;

pub use player::{Driver, DriverError};
pub use songs::{find as find_song, Song, SONGS};

use std::path::Path;

/// Errors from [`load_driver`].
#[derive(Debug)]
pub enum LoadError {
    Io(std::io::Error),
    Header(tol_rom::ines::HeaderError),
    /// The ROM has no PRG bank 0.
    NoBank,
    Driver(DriverError),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Io(e) => write!(f, "{e}"),
            LoadError::Header(e) => write!(f, "{e}"),
            LoadError::NoBank => write!(f, "the ROM has no PRG-ROM"),
            LoadError::Driver(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for LoadError {}

/// Build a [`Driver`] from a parsed ROM.
pub fn driver_from_rom(rom: &tol_rom::Rom, sample_rate: u32) -> Result<Driver, LoadError> {
    let bank0 = rom.prg_bank(0).ok_or(LoadError::NoBank)?;
    Driver::new(bank0, sample_rate).map_err(LoadError::Driver)
}

/// Load a ROM file and build a [`Driver`].
pub fn load_driver(path: &Path, sample_rate: u32) -> Result<Driver, LoadError> {
    let rom = tol_rom::Rom::load(path)
        .map_err(LoadError::Io)?
        .map_err(LoadError::Header)?;
    driver_from_rom(&rom, sample_rate)
}
