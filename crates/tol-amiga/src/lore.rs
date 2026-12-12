//! What the game says about the world outside the conversation scripts:
//! the rumours told at the inns and around the kingdom (`$A8B6`), the
//! item descriptions (`$9FBC`), the beds at the inns (`$AC6A`) and the
//! time-of-day messages (`$26FE`). Found through the code that uses
//! them and read from the player's own `AM-GAME` at run time; see
//! `docs/npcs.md` and `docs/items.md`.

use crate::objects::{be16, be32, find, game_string};
use crate::program::CODE_START;

/// A bed at an inn (`$ADA6`, `$ADB4`): the lodging sets the view to
/// (x - 17, y - 5), so the player's centre tile is (x - 6, y + 1); after
/// the night they step out to (x - 10, y + 3) (`$AD74`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bed {
    /// Object slot of the innkeeper.
    pub innkeeper: u8,
    pub x: i16,
    pub y: i16,
}

impl Bed {
    /// The player's centre tile in bed.
    pub fn sleep(&self) -> (i64, i64) {
        (self.x as i64 - 17 + 11, self.y as i64 - 5 + 6)
    }
    /// The player's centre tile on waking.
    pub fn wake(&self) -> (i64, i64) {
        let (x, y) = self.sleep();
        (x - 4, y + 2)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lore {
    /// The eight rumours (`$A902`, offsets from the text base).
    pub rumours: Vec<String>,
    /// Region of the world by 256-tile square of the view's top-left
    /// (`$4E42`, 8 per row): an index into [`Lore::region_rumours`], or
    /// -1 where nobody has news.
    pub regions: Vec<i8>,
    /// Per region: the rumours known there (bit n = rumour n, `$A8F2`).
    pub region_rumours: Vec<u8>,
    /// The player's question (`$DF60`).
    pub news_question: String,
    /// The replies when there is no news (`$BB60`).
    pub no_news: Vec<String>,
    /// Innkeepers (`$AD9E`) and their beds.
    pub beds: Vec<Bed>,
    /// Per item type: the description (`$B914`); empty if none.
    pub descriptions: Vec<String>,
    /// The tablet (type `$1D`) before and after it has spoken (`$9F98`,
    /// flag bit 3 of the story byte at `tablet_flag`).
    pub tablet: (String, String),
    pub tablet_flag: u32,
    /// The time-of-day messages and the hours they are announced at
    /// (3, 7 and 13).
    pub day: Vec<(u8, String)>,
    /// Where a new game starts (`$5A34`); `None` if not found.
    pub start: Option<Start>,
}

/// The new game's start (`$5A34`, `$5664`): upstairs in the Eralan inn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Start {
    /// The view's top-left tile (`$111FA`, `$111FC`).
    pub view: (u16, u16),
    /// The floor (`$11262`, 3 = outdoors).
    pub floor: u16,
    /// The building (placement slot, `$11264`).
    pub building: u16,
    /// The way in for the leaving count (`$111F8`: 0 up, 2 down, 4 left,
    /// 6 right) and the count (`$111F6`).
    pub way_in: u16,
    pub exit_count: u16,
    /// The clock runs a quarter hour at a time until this hour (`$56FE`).
    pub hour: u8,
}

impl Start {
    /// The player's centre tile (the view is 11 tiles left of and 6 above
    /// the player, as with the inn's beds).
    pub fn centre(&self) -> (i64, i64) {
        (self.view.0 as i64 + 11, self.view.1 as i64 + 6)
    }

    fn find(code: &[u8]) -> Option<Start> {
        // `move.w #F,FLOOR; clr.w BUILDING (or move.w #B); move.w
        // #COUNT,EXIT; move.w #WAY,WAYIN; jsr; move.w #X,VIEWX; move.w
        // #Y,VIEWY`.
        let p = find(
            code,
            "33 fc ?? ?? ?? ?? ?? ?? 42 79 ?? ?? ?? ?? 33 fc ?? ?? ?? ?? ?? ?? 33 fc ?? ?? ?? ?? ?? ?? 4e b9 ?? ?? ?? ?? 33 fc ?? ?? ?? ?? ?? ?? 33 fc ?? ?? ?? ?? ?? ??",
        )?;
        let w = |o: usize| be16(code, p + o);
        // The quarter-hour loop before it: `cmpi.b #H,HOUR; bne.b`.
        let h = find(code, "4e b9 ?? ?? ?? ?? 0c 39 00 ?? ?? ?? ?? ?? 66 e4")?;
        Some(Start {
            floor: w(2)?,
            building: 0,
            exit_count: w(16)?,
            way_in: w(24)?,
            view: (w(38)?, w(46)?),
            hour: *code.get(h + 9)?,
        })
    }
}

impl Lore {
    pub fn from_program(prog: &[u8], text_base: usize, item_types: usize) -> Result<Lore, String> {
        let code = prog.get(CODE_START..).ok_or("AM-GAME too short")?;
        let missing = |w: &str| format!("AM-GAME: {w} not found");
        let at = |pat: &str, w: &str| find(code, pat).ok_or_else(|| missing(w));
        let long = |o: usize, w: &str| be32(code, o).ok_or_else(|| missing(w));
        let text = |a: usize, w: &str| game_string(code, a).ok_or_else(|| missing(w));
        let mut l = Lore::default();

        // `$A8B6`: `jsr REGION; tst.w d7; bmi; jsr RAND; andi.w #7,d3;
        // moveq #0,d0; bset d3,d0; and.b MASKS(pc,d7.w),d0; beq;
        // add.w d3,d3; move.w RUMOURS(pc,d3.w),-(a7)`.
        let r = at(
            "4e b9 ?? ?? ?? ?? 4a 47 6b 00 ?? ?? 4e b9 ?? ?? ?? ?? 02 43 00 07 70 00 07 c0 c0 3b 70 20 67 00 00 0a d6 43 3f 3b 30 26",
            "rumour table",
        )?;
        let masks = r + 0x1A + 2 + 0x20;
        let offs = r + 0x24 + 2 + 0x26;
        for k in 0..8 {
            let o = be16(code, offs + 2 * k).ok_or_else(|| missing("rumour table"))?;
            l.rumours.push(text(text_base + o as usize, "rumour")?);
        }
        l.region_rumours = code
            .get(masks..masks + 16)
            .ok_or_else(|| missing("rumour regions"))?
            .to_vec();
        // `$4E2A`: `moveq #0,d7; move.b VIEW_Y,d7; lsl.w #3,d7; add.b
        // VIEW_X,d7; move.b REGIONS(pc,d7.w),d7`.
        let g = at(
            "7e 00 1e 39 ?? ?? ?? ?? e7 4f de 39 ?? ?? ?? ?? 1e 3b 70 06",
            "region table",
        )?;
        let regions = g + 0x10 + 2 + 6;
        l.regions = code
            .get(regions..regions + 56)
            .ok_or_else(|| missing("region table"))?
            .iter()
            .map(|&b| b as i8)
            .collect();
        // `$A92C`: `lea QUESTION,a0; lea KEYWORDS,a1; move.l (a1,d1.w),d0`.
        let q = at(
            "41 f9 ?? ?? ?? ?? 43 f9 ?? ?? ?? ?? 20 31 10 00 72 ff 2f 08",
            "news question",
        )?;
        l.news_question = text(long(q + 2, "news question")?, "news question")?;
        // `$A8A2`: `lea REPLIES,a1; move.l (a1,d3.w),-(a7)` (d3 = 0 or 4).
        let n = at("43 f9 ?? ?? ?? ?? 2f 31 30 00", "no-news replies")?;
        let t = long(n + 2, "no-news replies")?;
        for k in 0..2 {
            l.no_news
                .push(text(long(t + 4 * k, "no-news replies")?, "no-news reply")?);
        }
        // `$A57C`: `lea INNKEEPERS,a0; moveq #6,d7` and `$AC86`: `lea
        // INNKEEPERS,a0; lea BED_X,a1; lea BED_Y,a2`.
        let b = at(
            "41 f9 ?? ?? ?? ?? 43 f9 ?? ?? ?? ?? 45 f9 ?? ?? ?? ?? 32 19 34 1a b0 18 66 f8 04 41",
            "inn beds",
        )?;
        let (ik, bx, by) = (
            long(b + 2, "inn beds")?,
            long(b + 8, "inn beds")?,
            long(b + 14, "inn beds")?,
        );
        let count = at(
            "41 f9 ?? ?? ?? ?? 7e 06 b0 18 67 06 51 cf ff fa",
            "innkeepers",
        )
        .ok()
        .and_then(|p| code.get(p + 7).map(|&c| c as usize + 1))
        .unwrap_or(7);
        for k in 0..count {
            l.beds.push(Bed {
                innkeeper: *code.get(ik + k).ok_or_else(|| missing("innkeepers"))?,
                x: be16(code, bx + 2 * k).ok_or_else(|| missing("inn beds"))? as i16,
                y: be16(code, by + 2 * k).ok_or_else(|| missing("inn beds"))? as i16,
            });
        }
        // `$9FCC`: `cmpi.b #$1D,d0; beq TABLET; add.w d0,d0; add.w d0,d0;
        // lea DESCRIPTIONS,a0; move.l (a0,d0.w),-(a7)`.
        let d = at(
            "0c 00 00 1d 67 ?? d0 40 d0 40 41 f9 ?? ?? ?? ?? 2f 30 00 00",
            "item descriptions",
        )?;
        let table = long(d + 12, "item descriptions")?;
        for ty in 0..item_types {
            let a = long(table + 4 * ty, "item descriptions")?;
            l.descriptions
                .push(game_string(code, a).unwrap_or_default().trim().to_string());
        }
        // `$9F98`: `lea SLAB,a0; move.b FLAG,d0; andi.b #8,d0; beq; lea
        // SPOKEN,a0`.
        let tb = at(
            "41 f9 ?? ?? ?? ?? 10 39 ?? ?? ?? ?? 02 00 00 08 67 06 41 f9",
            "tablet text",
        )?;
        l.tablet = (
            text(long(tb + 2, "tablet text")?, "tablet text")?,
            text(long(tb + 20, "tablet text")?, "tablet text")?,
        );
        l.tablet_flag = long(tb + 8, "tablet text")? as u32;
        // `$26FE`: `cmpi.b #3,HOUR; bne; tst.w SAID; bne; pea MORNING` and
        // the same for midday (+$1A) and night (+$36).
        let y = at(
            "0c 39 00 03 ?? ?? ?? ?? 66 10 4a 79 ?? ?? ?? ?? 66 08 48 79",
            "time of day",
        )?;
        for (k, o) in [(0usize, 0x14usize), (1, 0x30), (2, 0x4C)] {
            let hour = *code
                .get(y + [3, 0x1D, 0x39][k])
                .ok_or_else(|| missing("time of day"))?;
            l.day
                .push((hour, text(long(y + o, "time of day")?, "time of day")?));
        }
        l.start = Start::find(code);
        Ok(l)
    }

    /// The region at the player's centre tile (`$4E2A` reads the high
    /// bytes of the view's top-left, which is 11 tiles left and 6 up).
    pub fn region(&self, tx: i64, ty: i64) -> Option<usize> {
        let (vx, vy) = (tx - 11, ty - 6);
        if vx < 0 || vy < 0 {
            return None;
        }
        let i = (vy >> 8) as usize * 8 + (vx >> 8) as usize;
        let r = *self.regions.get(i)?;
        (r >= 0).then_some(r as usize)
    }

    /// The rumours known in a region.
    pub fn rumours_at(&self, region: usize) -> u8 {
        self.region_rumours.get(region).copied().unwrap_or(0)
    }

    /// The time-of-day message for an hour (the last one announced).
    pub fn time_of_day(&self, hour: u8) -> Option<&str> {
        let mut best = self.day.last()?;
        for d in &self.day {
            if d.0 <= hour {
                best = d;
            }
        }
        Some(&best.1)
    }
}
