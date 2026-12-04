//! Clean-room reader for the NES (USA) release of *Times of Lore*.
//!
//! The crate never contains game data. It reads a ROM image that the player
//! supplies at runtime, checks it against the known dump, and decodes the
//! tile graphics that the original stores compressed in PRG-ROM (the
//! cartridge has CHR-RAM, no CHR-ROM). See `docs/rom-notes.md`.

pub mod chr;
pub mod crc32;
pub mod ines;
pub mod palette;
pub mod rom_locator;

pub mod verify;
pub mod world;

pub use chr::{TileSheet, TILE_BYTES};
pub use ines::{Header, Rom};
pub use verify::{identify, KnownRom, Verification};
pub use world::NesWorld;
