//! The Amiga music: `M_TUNE1` (the title), `M_TUNE2` (the eight story
//! pages of the intro) and `M_TUNE3` (the ending). Each file holds the
//! sampled instruments followed by one or more 15-instrument
//! Soundtracker modules. Where each module and its instruments are is
//! not in the files: `AM-START` and `AM-END` pass it to their replayer
//! (`$2304`: `lea SAMPLES(pc),a0; movea.l TUNE(pc),a1; movea.l a1,a5;
//! adda.l #MODULE,a1; bsr INIT`). [`songs`] finds those calls and cuts
//! the songs out of the player's own files at run time.
//!
//! [`Player`] is that replayer (`$238C`, called every 50 Hz frame),
//! written out in Rust, and [`Paula`] the four sound channels it drives.
//! See `docs/sound.md`. No game code or data is in this file.

use crate::objects::{be16, be32, find};
use crate::program::CODE_START;

/// PAL Paula clock: a channel plays `PAULA_CLOCK / period` bytes a second.
pub const PAULA_CLOCK: f64 = 3_546_895.0;

/// One module and its instruments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Song {
    /// The module: 20-byte title, 15 instruments of 30 bytes, the song
    /// length (`$1D6`), the positions (`$1D8`) and the patterns (`$258`).
    pub module: Vec<u8>,
    /// Instrument data by number (1-15; 0 is empty). Their first four
    /// bytes are cleared, as the replayer's start does.
    pub samples: Vec<Vec<i8>>,
    /// The note periods the arpeggio steps through (`$295A`).
    pub periods: Vec<u16>,
}

/// One instrument's header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Instrument {
    /// Length in words.
    len: u16,
    volume: u16,
    /// Loop start, in bytes.
    repeat: u16,
    /// Loop length in words (1: no loop).
    replen: u16,
}

impl Song {
    fn instrument(&self, n: usize) -> Option<Instrument> {
        if !(1..=15).contains(&n) {
            return None;
        }
        let o = 20 + 30 * (n - 1) + 22;
        let w = |k| be16(&self.module, o + k);
        Some(Instrument {
            len: w(0)?,
            volume: w(2)?,
            repeat: w(4)?,
            replen: w(6)?,
        })
    }

    pub fn length(&self) -> usize {
        self.module.get(0x1D6).copied().unwrap_or(0) as usize
    }

    fn pattern(&self, pos: usize) -> usize {
        self.module.get(0x1D8 + pos).copied().unwrap_or(0) as usize
    }

    /// Checks a module and cuts its instruments out of `file`.
    fn new(file: &[u8], module: usize, offsets: &[usize], periods: &[u16]) -> Option<Song> {
        let m = file.get(module..)?;
        let len = *m.get(0x1D6)? as usize;
        if len == 0 || len > 128 {
            return None;
        }
        let patterns = m.get(0x1D8..0x1D8 + 128)?.iter().take(len).max().copied()? as usize + 1;
        let end = 0x258 + patterns * 1024;
        if end > m.len() || patterns > 64 {
            return None;
        }
        let mut song = Song {
            module: m[..end].to_vec(),
            samples: vec![Vec::new()],
            periods: periods.to_vec(),
        };
        for (i, &off) in offsets.iter().enumerate().take(15) {
            let ins = song.instrument(i + 1)?;
            let bytes = ins.len as usize * 2;
            let mut s: Vec<i8> = file
                .get(off..off + bytes)?
                .iter()
                .map(|&b| b as i8)
                .collect();
            for b in s.iter_mut().take(4) {
                *b = 0;
            }
            song.samples.push(s);
        }
        Some(song)
    }
}

/// Every song a program starts, in the order of its code, from whichever
/// of `files` holds it (each call names its file only by a pointer, so
/// the module is looked for in each file and must check out).
pub fn songs(prog: &[u8], files: &[&[u8]]) -> Result<Vec<(usize, Song)>, String> {
    let code = prog.get(CODE_START..).ok_or("program too short")?;
    let missing = |w: &str| format!("music {w} not found");
    // The period table: `lea TABLE,a0; move.w (a0,d0.w),d2; cmp.w (a0),d1`.
    let t = find(code, "41 f9 ?? ?? ?? ?? 34 30 00 00 b2 50").ok_or_else(|| missing("periods"))?;
    let table = be32(code, t + 2).ok_or_else(|| missing("periods"))?;
    let periods: Vec<u16> = (0..48)
        .map_while(|i| be16(code, table + 2 * i).filter(|&p| p != 0))
        .collect();
    if periods.len() < 12 {
        return Err(missing("periods"));
    }
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = code
        .get(from..)
        .and_then(|c| find(c, "41 fa ?? ?? 22 7a ?? ?? 2a 49 d3 fc"))
    {
        let p = from + i;
        from = p + 2;
        let list = (p + 2) as i64 + be16(code, p + 2).map(|v| v as i16 as i64).unwrap_or(0);
        let module = be32(code, p + 12).ok_or_else(|| missing("module"))?;
        let mut offsets = Vec::new();
        let mut q = list as usize;
        while let Some(v) = be32(code, q) {
            if v == 0xFFFF_FFFF || offsets.len() >= 15 {
                break;
            }
            offsets.push(v);
            q += 4;
        }
        if let Some((f, s)) = files
            .iter()
            .enumerate()
            .find_map(|(f, file)| Song::new(file, module, &offsets, &periods).map(|s| (f, s)))
        {
            out.push((f, s));
        }
    }
    if out.is_empty() {
        return Err(missing("songs"));
    }
    Ok(out)
}

/// Where a channel reads: an instrument and a byte offset in it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ptr {
    pub sample: usize,
    pub offset: usize,
}

/// One Paula channel: the registers the replayer writes, and the DMA
/// that plays them.
#[derive(Debug, Clone, Copy, Default)]
struct Channel {
    lc: Ptr,
    len: u16,
    per: u16,
    vol: u16,
    on: bool,
    cur: Ptr,
    left: usize,
    pos: f64,
}

/// The four channels. As on the Amiga, turning DMA on latches the start
/// and length; when the block has played, the channel starts again from
/// whatever start and length are set by then (the loop).
#[derive(Debug, Clone, Default)]
pub struct Paula {
    ch: [Channel; 4],
}

impl Paula {
    fn dma(&mut self, mask: u16, on: bool) {
        for (i, c) in self.ch.iter_mut().enumerate() {
            if mask & (1 << i) == 0 {
                continue;
            }
            if on && !c.on {
                c.cur = c.lc;
                c.left = c.len.max(1) as usize * 2;
                c.pos = 0.0;
            }
            c.on = on;
        }
    }

    /// Byte writes put the byte in both halves of the register; Paula
    /// reads 7 bits, and 64 or more is full volume.
    fn volume(v: u16) -> u16 {
        (v & 0x7F).min(64)
    }

    /// Adds `out.len()` samples at `rate` Hz, scaled by `gain`.
    pub fn render(&mut self, song: &Song, out: &mut [f32], rate: f64, gain: f32) {
        for c in self.ch.iter_mut() {
            if !c.on || c.per == 0 {
                continue;
            }
            let step = PAULA_CLOCK / c.per as f64 / rate;
            let level = Self::volume(c.vol) as f32 / 64.0 * gain;
            for o in out.iter_mut() {
                let data = song
                    .samples
                    .get(c.cur.sample)
                    .map(|s| s.as_slice())
                    .unwrap_or(&[]);
                let i = c.pos as usize;
                let s = data.get(c.cur.offset + i).copied().unwrap_or(0);
                *o += s as f32 / 128.0 * level;
                c.pos += step;
                while c.pos as usize >= c.left {
                    c.pos -= c.left as f64;
                    c.cur = c.lc;
                    c.left = c.len.max(1) as usize * 2;
                }
            }
        }
    }
}

/// The replayer's state for one channel (`$27E2 + 26 × n`).
#[derive(Debug, Clone, Copy, Default)]
struct Voice {
    /// The row's note: period, instrument and command, parameter.
    note: [u8; 4],
    ptr: Ptr,
    len: u16,
    repeat: Ptr,
    replen: u16,
    period: u16,
    volume: u16,
    /// The slide target period (`$16`).
    slide: u16,
    /// The `E` command's parameter, kept while it runs (`$18`).
    e: u16,
}

/// The replayer (`$238C`): one call a frame. Speed 6 to start; the row
/// is read on tick 0 and the effects run on the others.
#[derive(Debug, Clone)]
pub struct Player {
    voices: [Voice; 4],
    speed: u32,
    tick: u32,
    pos: usize,
    row: usize,
    pub paula: Paula,
}

impl Player {
    pub fn new() -> Player {
        Player {
            voices: [Voice::default(); 4],
            speed: 6,
            tick: 0,
            pos: 0,
            row: 0,
            paula: Paula::default(),
        }
    }

    /// The position in the song and the row.
    pub fn at(&self) -> (usize, usize) {
        (self.pos, self.row)
    }

    pub fn frame(&mut self, song: &Song) {
        self.tick += 1;
        if self.tick == self.speed {
            self.tick = 0;
            self.next_row(song);
            return;
        }
        for c in 0..4 {
            if self.voices[c].note[3] != 0 {
                self.effects(song, c);
            }
        }
    }

    fn effects(&mut self, song: &Song, c: usize) {
        let tick = self.tick;
        let v = &mut self.voices[c];
        let ch = &mut self.paula.ch[c];
        if v.e != 0 {
            let p = v.e as u8;
            if p >> 4 != 0 {
                v.volume = (v.volume + (p >> 4) as u16).min(64);
            } else {
                v.volume = v.volume.saturating_sub((p & 15) as u16);
            }
            ch.vol = v.volume;
        }
        let param = v.note[3];
        match v.note[2] & 15 {
            0 | 3 | 4 | 5 => {
                let n = match tick {
                    1 | 4 => Some(param >> 4),
                    2 | 5 => Some(param & 15),
                    3 => None,
                    _ => return,
                };
                ch.per = match n {
                    None => v.period,
                    Some(n) => {
                        let t = &song.periods;
                        match t.iter().position(|&p| p == v.period) {
                            Some(i) => t.get(i + n as usize).copied().unwrap_or(v.period),
                            None => v.period,
                        }
                    }
                };
            }
            1 | 6 | 7 | 8 => {
                v.slide = v.slide.saturating_sub(param as u16).max(0x71);
                ch.per = v.slide;
            }
            2 | 9 | 10 | 11 => {
                v.slide = (v.slide + param as u16).min(0x358);
                ch.per = v.slide;
            }
            13 => {
                if param >> 4 != 0 {
                    v.volume = (v.volume + (param >> 4) as u16).min(64);
                } else {
                    v.volume = v.volume.saturating_sub((param & 15) as u16);
                }
                ch.vol = v.volume;
            }
            _ => {}
        }
    }

    fn next_row(&mut self, song: &Song) {
        let base = 0x258 + song.pattern(self.pos) * 1024 + self.row;
        let mut start = 0u16;
        for c in 0..4 {
            let o = base + 4 * c;
            let note: [u8; 4] = match song.module.get(o..o + 4) {
                Some(b) => [b[0], b[1], b[2], b[3]],
                None => [0; 4],
            };
            let v = &mut self.voices[c];
            let ch = &mut self.paula.ch[c];
            v.note = note;
            let ins = (note[2] >> 4) as usize;
            if let Some(i) = song.instrument(ins).filter(|_| ins < song.samples.len()) {
                v.ptr = Ptr {
                    sample: ins,
                    offset: 0,
                };
                v.len = i.len;
                v.volume = i.volume;
                v.replen = i.replen;
                if i.repeat != 0 {
                    v.ptr.offset += i.repeat as usize;
                    v.len = i.replen;
                }
                v.repeat = v.ptr;
                ch.vol = v.volume;
            }
            let period = u16::from_be_bytes([note[0], note[1]]);
            if period != 0 {
                v.period = period;
                self.paula.dma(1 << c, false);
                let ch = &mut self.paula.ch[c];
                ch.lc = v.ptr;
                ch.len = v.len;
                ch.per = period;
                start |= 1 << c;
                v.slide = period;
            }
            let ch = &mut self.paula.ch[c];
            let (cmd, param) = (note[2] & 15, note[3]);
            if cmd == 14 {
                v.e = u16::from_be_bytes([note[2], note[3]]);
                continue;
            }
            if param == 0 {
                v.e = 0;
            }
            match cmd {
                15 if param & 15 != 0 => {
                    self.tick = 0;
                    self.speed = (param & 15) as u32;
                }
                12 => ch.vol = u16::from_be_bytes([param, param]),
                _ => {}
            }
        }
        self.paula.dma(start, true);
        for (v, ch) in self.voices.iter().zip(self.paula.ch.iter_mut()) {
            if v.replen == 1 {
                ch.lc = v.repeat;
                ch.len = 1;
            }
        }
        self.row += 16;
        if self.row == 0x400 {
            self.row = 0;
            self.pos += 1;
            if self.pos >= song.length() {
                self.pos = 0;
            }
        }
    }
}

impl Default for Player {
    fn default() -> Self {
        Player::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A module with one instrument and one pattern.
    fn song(notes: &[(usize, usize, [u8; 4])]) -> Song {
        let mut m = vec![0u8; 0x258 + 1024];
        // Instrument 1: 32 words, volume 64, no loop.
        m[42..50].copy_from_slice(&[0, 32, 0, 64, 0, 0, 0, 1]);
        m[0x1D6] = 1;
        for &(row, ch, n) in notes {
            let o = 0x258 + row * 16 + ch * 4;
            m[o..o + 4].copy_from_slice(&n);
        }
        Song {
            module: m,
            samples: vec![
                Vec::new(),
                (0..64)
                    .map(|i| {
                        if i < 4 {
                            0
                        } else if i % 8 < 4 {
                            100
                        } else {
                            -100
                        }
                    })
                    .collect(),
            ],
            periods: vec![428, 404, 381, 360, 339, 320, 302, 285],
        }
    }

    fn render(s: &Song, p: &mut Player, frames: usize) -> f32 {
        let mut total = 0.0;
        for _ in 0..frames {
            p.frame(s);
            let mut buf = vec![0.0; 882];
            p.paula.render(s, &mut buf, 44100.0, 1.0);
            total += buf.iter().map(|x| x * x).sum::<f32>();
        }
        total
    }

    #[test]
    fn a_note_plays_after_the_first_row_and_stops_without_a_loop() {
        // Row 0: period 428, instrument 1.
        let s = song(&[(0, 0, [0x01, 0xAC, 0x10, 0x00])]);
        let mut p = Player::new();
        assert_eq!(render(&s, &mut p, 5), 0.0, "the first row is on frame 6");
        assert!(render(&s, &mut p, 1) > 0.0, "the note sounds");
        // 64 bytes at 8287 Hz is 7.7 ms; after that the 2-byte loop of
        // cleared bytes is silent.
        assert_eq!(render(&s, &mut p, 3), 0.0);
        assert_eq!(p.at(), (0, 16));
    }

    #[test]
    fn speed_volume_slides_and_rows() {
        // F02: speed 2; C20: volume 32; D01 slides down on the other ticks.
        let s = song(&[
            (0, 0, [0x01, 0xAC, 0x1F, 0x02]),
            (1, 1, [0x01, 0xAC, 0x1C, 0x20]),
            (2, 1, [0x00, 0x00, 0x0D, 0x01]),
        ]);
        let mut p = Player::new();
        for _ in 0..6 {
            p.frame(&s);
        }
        assert_eq!(p.speed, 2);
        p.frame(&s);
        p.frame(&s);
        assert_eq!(p.at(), (0, 32));
        assert_eq!(p.paula.ch[1].vol & 0x7F, 0x20);
        p.frame(&s);
        p.frame(&s);
        p.frame(&s);
        assert_eq!(p.voices[1].volume, 63, "D01 from the instrument's 64");
        // 64 rows later the song starts again.
        for _ in 0..200 {
            p.frame(&s);
        }
        assert!(p.at().0 == 0);
    }

    #[test]
    fn arpeggio_steps_through_the_period_table() {
        let s = song(&[(0, 0, [0x01, 0xAC, 0x10, 0x37])]);
        let mut p = Player::new();
        let mut seen = Vec::new();
        for _ in 0..12 {
            p.frame(&s);
            seen.push(p.paula.ch[0].per);
        }
        assert_eq!(&seen[5..11], &[428, 360, 285, 428, 360, 285]);
    }
}
