//! Clean-room reader for the Amiga release of *Times of Lore* (1988,
//! Origin Systems / Imagitec Design).
//!
//! - [`adf`]: read-only AmigaDOS OFS floppy image (ADF) reader
//! - [`bytekiller`]: the ByteKiller decompressor used by every compressed
//!   data file on the disk
//! - [`graphics`]: pictures (word-interleaved 4-plane screens) and 32x32
//!   sprite cells (4 colour planes + mask)
//! - [`maps`]: top-down map graphics and data in `ALLDATA.CRN`: 8x8 map
//!   tiles, map pieces, the outdoor world tree and the 8x8 font
//! - [`objects`]: items, people and conversations in `AM-GAME`, item icons
//! - [`program`]: building placements and door data in `AM-GAME`
//! - [`source`]: opens either an ADF or a folder of extracted / WHDLoad
//!   files and finds the game files by name
//!
//! No game data is included; the caller supplies their own disk image.

pub mod adf;
pub mod assets;
pub mod bytekiller;
pub mod graphics;
pub mod lore;
pub mod m68k;
pub mod maps;
pub mod music;
pub mod objects;
pub mod program;
pub mod schedules;
pub mod sounds;
pub mod source;
pub mod story;

#[cfg(test)]
pub(crate) mod testutil;
