//! The sound effects: 8-bit signed samples in `g14a6` (not compressed),
//! played on Paula by `$10ECE` from a table of 27 entries in `AM-GAME`.
//! Both are read from the player's own files at run time; see
//! `docs/sound.md`.

use crate::objects::{be16, be32, find};
use crate::program::CODE_START;

/// PAL Paula clock: a sample plays at `PAULA_CLOCK / period` Hz.
pub const PAULA_CLOCK: f64 = 3_546_895.0;

/// One effect (`$11030 + 16 × n`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sound {
    /// Paula channel 0-3 (`$10F10`: `$A0`, `$B0`, `$C0`, `$D0`).
    pub channel: u8,
    /// The sample, repeated by Paula until `frames` run out.
    pub data: Vec<i8>,
    /// Paula period (`AUDxPER`).
    pub period: u16,
    /// 0-64 (`AUDxVOL`).
    pub volume: u8,
    /// How long it sounds, in 50 Hz frames (`$10F2E` counts them down).
    pub frames: u16,
}

impl Sound {
    /// Playback rate in Hz.
    pub fn rate(&self) -> f64 {
        PAULA_CLOCK / self.period.max(1) as f64
    }
}

/// The effects by number (the argument of `$10ECE`); `None` for the
/// silent entries (channel byte 0).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sounds {
    pub list: Vec<Option<Sound>>,
}

impl Sounds {
    pub fn from_files(prog: &[u8], samples: &[u8]) -> Result<Sounds, String> {
        let code = prog.get(CODE_START..).ok_or("AM-GAME too short")?;
        let missing = |w: &str| format!("AM-GAME: sound {w} not found");
        // `$10ED6`: `move.l #$DFF000,d1; move.b CHANNELS(pc,d0.w),d1;
        // tst.b d1; beq; movea.l d1,a0; lea TABLE,a2`.
        let p = find(
            code,
            "22 3c 00 df f0 00 12 3b 00 32 4a 01 67 26 20 41 45 f9",
        )
        .ok_or_else(|| missing("player"))?;
        let channels = p + 6 + 2 + 0x32;
        let table = be32(code, p + 18).ok_or_else(|| missing("table"))?;
        // `$10F98`: `moveq #0,d0; lea TABLE,a1; lea OFFSETS,a2; movea.l
        // SAMPLES,a0; adda.l (a2)+,a0; move.l a0,(a1); lea 16(a1),a1;
        // addq.w #1,d0; cmpi.w #COUNT,d0`.
        let q = find(
            code,
            "70 00 43 f9 ?? ?? ?? ?? 45 f9 ?? ?? ?? ?? 20 79 ?? ?? ?? ?? d1 da 22 88 43 e9 00 10 52 40 0c 40",
        )
        .ok_or_else(|| missing("offsets"))?;
        let offsets = be32(code, q + 10).ok_or_else(|| missing("offsets"))?;
        let count = be16(code, q + 32).ok_or_else(|| missing("count"))? as usize;
        let mut list = Vec::new();
        for n in 0..count.min(64) {
            let ch = *code.get(channels + n).ok_or_else(|| missing("channels"))?;
            let e = table + 16 * n;
            let w = |k: usize| be16(code, e + k).ok_or_else(|| missing("table"));
            let (len, period, volume, frames) = (w(4)?, w(6)?, w(8)?, w(10)?);
            let off = be32(code, offsets + 4 * n).ok_or_else(|| missing("offsets"))?;
            if ch == 0 || len == 0 || frames == 0 {
                list.push(None);
                continue;
            }
            let data = samples
                .get(off..off + 2 * len as usize)
                .ok_or("g14a6: sample cut short")?
                .iter()
                .map(|&b| b as i8)
                .collect();
            list.push(Some(Sound {
                channel: ((ch >> 4).wrapping_sub(0xA)) & 3,
                data,
                period,
                volume: volume.min(64) as u8,
                frames,
            }));
        }
        Ok(Sounds { list })
    }

    pub fn get(&self, n: usize) -> Option<&Sound> {
        self.list.get(n).and_then(|s| s.as_ref())
    }
}
