//! The victory: the five ending pictures of `AMER_END.DAT` (the Amiga
//! `AM-END` program shows them after the Medallion is taken; their text
//! is part of the pictures), read from the player's own disk, with the
//! Amiga's own ending songs (`M_TUNE3`).

use crate::world::Frame;
use crate::Game;

/// How long each picture stays before the next (ticks, 50 per second).
pub const PICTURE_TICKS: u32 = 50 * 12;

/// The slideshow in progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Ending {
    pub picture: usize,
    pub ticks: u32,
}

/// Decodes the ending pictures as RGB frames (none if the file is
/// missing or unreadable).
pub fn load_pictures(src: &tol_amiga::source::AmigaSource) -> Vec<Frame> {
    load_pictures_from(src, "AMER_END.DAT")
}

/// The pictures of a picture file (`AMER_END.DAT`, `AMERICAN.GRA`), as RGB.
pub fn load_pictures_from(src: &tol_amiga::source::AmigaSource, name: &str) -> Vec<Frame> {
    use tol_amiga::graphics::{decode_picture, PICTURE_HEADER};
    let Ok(raw) = src.read(name) else {
        return Vec::new();
    };
    let (_, streams) = tol_amiga::bytekiller::split_streams(raw);
    streams
        .iter()
        .filter_map(|s| decode_picture(&s.data, PICTURE_HEADER).ok())
        .map(|p| {
            let mut f = Frame::new(p.image.w, p.image.h);
            for (i, &c) in p.image.px.iter().enumerate() {
                f.px[i * 3..i * 3 + 3].copy_from_slice(&p.palette[c as usize & 15]);
            }
            f
        })
        .collect()
}

impl Game {
    pub(crate) fn start_ending(&mut self) {
        self.menu.close();
        self.state.dialogue = None;
        self.ending = Some(Ending::default());
        self.sound(crate::audio::sfx::MAGIC);
    }

    /// Next picture; after the last, back to the world.
    pub(crate) fn ending_next(&mut self) {
        let n = self.world.endings.len();
        if let Some(e) = &mut self.ending {
            e.picture += 1;
            e.ticks = 0;
            if e.picture >= n {
                self.ending = None;
                self.state
                    .say("The Medallion is yours. Albion is at peace once more.");
            }
        }
    }

    pub(crate) fn ending_tick(&mut self) {
        let Some(e) = &mut self.ending else { return };
        e.ticks += 1;
        if e.ticks >= PICTURE_TICKS {
            self.ending_next();
        }
    }

    /// The current picture, scaled to fit the frame.
    pub(crate) fn draw_ending(&self, f: &mut Frame) {
        f.fill_rect(0, 0, f.w, f.h, [0, 0, 0]);
        let Some(e) = self.ending else { return };
        let Some(p) = self.world.endings.get(e.picture) else {
            let t = "Victory! The Medallion is yours.";
            f.text(
                f.w.saturating_sub(t.len() * 8) / 2,
                f.h / 2,
                t,
                [255, 230, 150],
            );
            return;
        };
        draw_picture(f, p);
    }
}

/// Draws `p` as large as fits, centred, keeping the aspect ratio
/// (nearest neighbour). Returns where it went and the scale.
pub(crate) fn draw_picture(f: &mut Frame, p: &Frame) -> (usize, usize, f64) {
    let s = (f.w as f64 / p.w as f64).min(f.h as f64 / p.h as f64);
    let (w, h) = ((p.w as f64 * s) as usize, (p.h as f64 * s) as usize);
    let (x0, y0) = ((f.w - w) / 2, (f.h - h) / 2);
    for y in 0..h {
        let sy = (y as f64 / s) as usize;
        for x in 0..w {
            let sx = (x as f64 / s) as usize;
            let si = (sy.min(p.h - 1) * p.w + sx.min(p.w - 1)) * 3;
            let di = ((y0 + y) * f.w + x0 + x) * 3;
            f.px[di..di + 3].copy_from_slice(&p.px[si..si + 3]);
        }
    }
    (x0, y0, s)
}
