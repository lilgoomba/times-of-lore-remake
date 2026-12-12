//! Items, people and conversations from `AM-GAME`: the item names and
//! starting placements, the placed people (townsfolk, guards, innkeepers,
//! bosses), their names, sprite cells and conversation scripts, plus the
//! 8x8 item icons in `ALLDATA.CRN`.
//!
//! Like [`crate::program`], every table is found by matching the code
//! that uses it, so both the ADF and the WHDLoad builds work. Nothing
//! here is game data: it is read from the player's own files at runtime.
//! See `docs/items.md` and `docs/npcs.md`.

use crate::program::CODE_START;

/// Number of item slots in the game (`$11B58`, 48 words).
pub const ITEM_SLOTS: usize = 48;
/// Number of object (person / monster) slots (`$113D4`, 72 words).
pub const OBJECT_SLOTS: usize = 72;
/// Number of item types with names (`$B864`, 43 pointers).
pub const ITEM_TYPES: usize = 43;
/// Offset of the 8x8 item icons in a decompressed `ALLDATA.CRN`
/// (`$538`: `addi.l #$16080,d0`); 50 icons of 40 bytes.
pub const ITEM_ICONS_OFFSET: usize = 0x16080;
pub const ITEM_ICON_COUNT: usize = 50;

/// Owner values in the item table.
pub const OWNER_MAP: i16 = -1;
pub const OWNER_POOL: i16 = 0x7F;
pub const OWNER_PLAYER: i16 = 0x80;
pub const OWNER_DROPPED: i16 = 0x81;

pub(crate) fn be16(d: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*d.get(o)?, *d.get(o + 1)?]))
}

pub(crate) fn be32(d: &[u8], o: usize) -> Option<usize> {
    Some(u32::from_be_bytes([*d.get(o)?, *d.get(o + 1)?, *d.get(o + 2)?, *d.get(o + 3)?]) as usize)
}

fn pattern(s: &str) -> Vec<Option<u8>> {
    s.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).ok())
        .collect()
}

fn find_all(code: &[u8], pat: &str) -> Vec<usize> {
    let pat = pattern(pat);
    if pat.len() > code.len() {
        return Vec::new();
    }
    (0..=code.len() - pat.len())
        .step_by(2)
        .filter(|&i| {
            pat.iter()
                .zip(&code[i..])
                .all(|(p, c)| p.map_or(true, |p| p == *c))
        })
        .collect()
}

pub(crate) fn find(code: &[u8], pat: &str) -> Option<usize> {
    find_all(code, pat).into_iter().next()
}

/// A zero-terminated game string at code address `a`. The game writes an
/// apostrophe as `@`; `$` ends a menu line.
pub fn game_string(code: &[u8], a: usize) -> Option<String> {
    let s = code.get(a..)?;
    let end = s.iter().position(|&b| b == 0)?;
    if end > 2000 {
        return None;
    }
    let s: String = s[..end]
        .iter()
        .filter(|&&b| b != b'$')
        .map(|&b| if b == b'@' { '\'' } else { b as char })
        .collect();
    Some(s)
}

/// One entry of the starting item table (`$2E98`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemInit {
    pub ty: u8,
    /// Tile position (x = -1: not on the map).
    pub x: i16,
    pub y: i16,
    pub layer: i16,
    /// Building slot, -1 = outdoors / any.
    pub building: i16,
    /// [`OWNER_MAP`], [`OWNER_POOL`], [`OWNER_PLAYER`] or a person slot.
    pub owner: i16,
}

/// One placed person (`$286A`, 9 words each).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NpcInit {
    pub slot: usize,
    /// Top-left tile of the 3x3 body (the centre is +1, +1).
    pub x: i16,
    pub y: i16,
    /// Class bits 0-4: the kind (sprite set; 1 = innkeeper).
    pub kind: u8,
    /// Class bits 5-6: facing (0 down, 1 up, 2 right, 3 left as in the
    /// sprite table order).
    pub dir: u8,
    pub layer: i16,
    pub building: i16,
    /// AI state word (`$1165C`): 2 = peaceful, 3 = hostile, 4 = other.
    pub state: i16,
}

/// A line of conversation: text, a keyword it teaches, an action code.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Line {
    pub text: String,
    pub learn: Option<String>,
    pub action: Option<u16>,
}

/// A yes/no question the person asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub text: String,
    pub learn: Option<String>,
    pub yes: Line,
    pub no: Line,
}

/// An answer to "ask about <keyword>".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Topic {
    pub keyword: String,
    pub answer: Line,
}

/// Something the person sells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub text: String,
    pub label: String,
    pub price: u16,
    pub item: u8,
}

/// A person's conversation script (`$11F8C` points to these records of
/// five node offsets: greeting, chitchat, question, topics, offer).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Talk {
    pub greeting: Option<Line>,
    pub chitchat: Option<Line>,
    pub question: Option<Question>,
    pub topics: Vec<Topic>,
    pub offer: Option<Offer>,
}

/// Number of areas (`$7C84`: `andi.w #$f,d0`).
pub const AREAS: usize = 16;

/// Where an area teleport (`$7C1E`) puts the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AreaKind {
    /// Table byte `$FF`: the outdoor map (areas 2 and 3 are the dungeons
    /// there, drawn with the second tile bank).
    Outdoors,
    /// `$FE`: the special area (the tower top; no monsters).
    Special,
    /// A building slot and floor (`slot | floor << 6`).
    Building { slot: usize, floor: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub kind: AreaKind,
    /// View origin (`$87F2`); the player's centre is +11, +6.
    pub view: (i16, i16),
}

/// Everything read from `AM-GAME` for items and people.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Objects {
    pub item_names: Vec<String>,
    pub items: Vec<ItemInit>,
    pub npcs: Vec<NpcInit>,
    /// Per kind: the base sprite cell for each of the 4 facings.
    pub kind_cells: Vec<[u16; 4]>,
    /// Animation frames per kind (`$2D80`, used by `$3958`); empty if
    /// the table was not found.
    pub kind_frames: Vec<u8>,
    /// Per object slot: the name ("Person A", "Innkeeper").
    pub names: Vec<String>,
    /// Per object slot: the conversation script, if any, as the game
    /// starts (story events re-point them; see [`read_talk`]).
    pub talk: Vec<Option<Talk>>,
    /// Code addresses of the conversation text base (`$D2D0`) and the
    /// per-slot record pointer table (`$11F8C`).
    pub text_base: usize,
    pub talk_table: usize,
    /// The 16 teleport areas (dungeons, tunnels, the tower top).
    pub areas: Vec<Area>,
    /// Starting gold, food portions, Green Scroll travels and Brown
    /// Potion dashes (the preset game state at `$11240`, `$11242`,
    /// `$11230`, `$11232`).
    pub start: Start,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Start {
    pub gold: u16,
    pub food: u16,
    pub scroll: u16,
    pub potion: u16,
}

struct Text<'a> {
    code: &'a [u8],
    base: usize,
}

/// The conversation record of object `slot` in a memory image `mem`
/// (code addresses): `talk_table` holds one long per slot pointing at a
/// record of five node offsets from `text_base`. Story events rewrite
/// records, pointers and nodes, so the remake reads them from its model
/// of the game's memory each time.
pub fn read_talk(mem: &[u8], text_base: usize, talk_table: usize, slot: usize) -> Option<Talk> {
    let rec = be32(mem, talk_table + 4 * slot)?;
    if rec == 0 || rec + 10 > mem.len() {
        return None;
    }
    let text = Text {
        code: mem,
        base: text_base,
    };
    let f = |i: usize| be16(mem, rec + 2 * i).unwrap_or(0xFFFF);
    Some(Talk {
        greeting: text.line(f(0)),
        chitchat: text.line(f(1)),
        question: text.question(f(2)),
        topics: text.topics(f(3)),
        offer: text.offer(f(4)),
    })
}

/// The string at node offset `off` from the text base (keywords).
pub fn node_string(mem: &[u8], text_base: usize, off: u16) -> Option<String> {
    Text {
        code: mem,
        base: text_base,
    }
    .s(off)
}

impl Text<'_> {
    fn s(&self, off: u16) -> Option<String> {
        if off & 0x8000 != 0 {
            return None;
        }
        game_string(self.code, self.base + off as usize)
    }
    fn w(&self, off: u16, i: usize) -> Option<u16> {
        be16(self.code, self.base + off as usize + 2 * i)
    }
    fn line(&self, off: u16) -> Option<Line> {
        if off & 0x8000 != 0 {
            return None;
        }
        let t = self.w(off, 0)?;
        Some(Line {
            text: self.s(t)?,
            learn: self.w(off, 1).and_then(|k| self.s(k)),
            action: self.w(off, 2).filter(|a| a & 0x8000 == 0),
        })
    }
    /// A reply to yes or no: text, keyword learned, keyword forgotten,
    /// action.
    fn reply(&self, off: u16) -> Option<Line> {
        if off & 0x8000 != 0 {
            return None;
        }
        Some(Line {
            text: self.s(self.w(off, 0)?)?,
            learn: self.w(off, 1).and_then(|k| self.s(k)),
            action: self.w(off, 3).filter(|a| a & 0x8000 == 0),
        })
    }
    fn question(&self, off: u16) -> Option<Question> {
        if off & 0x8000 != 0 {
            return None;
        }
        let t = self.w(off, 0)?;
        Some(Question {
            text: self.s(t)?,
            learn: self.w(off, 1).and_then(|k| self.s(k)),
            yes: self.reply(self.w(off, 3)?).unwrap_or_default(),
            no: self.reply(self.w(off, 4)?).unwrap_or_default(),
        })
    }
    fn offer(&self, off: u16) -> Option<Offer> {
        if off & 0x8000 != 0 {
            return None;
        }
        Some(Offer {
            text: self.s(self.w(off, 0)?)?,
            label: self.s(self.w(off, 2)?)?,
            price: self.w(off, 3)?,
            item: u8::try_from(self.w(off, 4)?).ok()?,
        })
    }
    fn topics(&self, off: u16) -> Vec<Topic> {
        let mut v = Vec::new();
        if off & 0x8000 != 0 {
            return v;
        }
        let n = self.w(off, 0).unwrap_or(0).min(40) as usize + 1;
        for i in 0..n {
            let e = off as usize + 2 + 8 * i;
            let Ok(e) = u16::try_from(e) else { break };
            let (Some(kw), Some(text)) = (self.w(e, 2), self.w(e, 0)) else {
                break;
            };
            let keyword = self
                .s(kw)
                .filter(|k| k.len() <= 40 && k.bytes().all(|b| (0x20..0x7F).contains(&b)));
            if let (Some(keyword), Some(t)) = (keyword, self.s(text)) {
                v.push(Topic {
                    keyword,
                    answer: Line {
                        text: t,
                        learn: self.w(e, 1).and_then(|k| self.s(k)),
                        action: self.w(e, 3).filter(|a| a & 0x8000 == 0),
                    },
                });
            }
        }
        v
    }
}

/// Pointer table of `n` longs at `a` turned into strings.
fn string_table(code: &[u8], a: usize, n: usize) -> Result<Vec<String>, String> {
    (0..n)
        .map(|i| {
            let p = be32(code, a + 4 * i).ok_or("AM-GAME: name table cut short")?;
            Ok(game_string(code, p).unwrap_or_default())
        })
        .collect()
}

impl Objects {
    /// Reads the tables from a decompressed `AM-GAME`.
    pub fn from_program(prog: &[u8]) -> Result<Objects, String> {
        let code = prog.get(CODE_START..).ok_or("AM-GAME too short")?;
        let missing = |what: &str| format!("AM-GAME: {what} not found (unknown build?)");
        let operand = |at: usize| be32(code, at + 2).ok_or("AM-GAME: bad operand".to_string());

        // Item names: `lea NAMES,a0; add.w d4,d4; add.w d4,d4; move.l (a0,d4.w),d0`.
        let n = find(code, "41 f9 ?? ?? ?? ?? d8 44 d8 44 20 30 40 00")
            .ok_or_else(|| missing("item names"))?;
        let item_names = string_table(code, operand(n)?, ITEM_TYPES)?;

        // Starting items: `lea INIT,a6; tst.w (a6); bmi ...`.
        let i = find(code, "4d f9 ?? ?? ?? ?? 4a 56 6b").ok_or_else(|| missing("item table"))?;
        let mut items = Vec::new();
        let mut a = operand(i)?;
        while items.len() < ITEM_SLOTS {
            let w: Vec<i16> = (0..6)
                .map(|k| be16(code, a + 2 * k).map(|v| v as i16))
                .collect::<Option<_>>()
                .ok_or("AM-GAME: item table cut short")?;
            if w[0] < 0 {
                break;
            }
            items.push(ItemInit {
                ty: w[0] as u8,
                x: w[1],
                y: w[2],
                layer: w[3],
                building: w[4],
                owner: w[5],
            });
            a += 12;
        }

        // People: `lea TABLE,a5; [lea ..,a6;] moveq #0,d0; moveq #0,d1;
        // move.w (a5)+,d0; cmpi.w #$7f,d0`.
        let loop_at =
            find(code, "70 00 72 00 30 1d 0c 40 00 7f").ok_or_else(|| missing("people table"))?;
        let lea = (loop_at.saturating_sub(12)..loop_at)
            .step_by(2)
            .find(|&k| code.get(k..k + 2) == Some(&[0x4b, 0xf9]))
            .ok_or_else(|| missing("people table"))?;
        let mut npcs = Vec::new();
        let mut a = operand(lea)?;
        while npcs.len() < OBJECT_SLOTS {
            let w: Vec<i16> = (0..9)
                .map(|k| be16(code, a + 2 * k).map(|v| v as i16))
                .collect::<Option<_>>()
                .ok_or("AM-GAME: people table cut short")?;
            if w[0] == 0x7F || w[0] < 0 || w[0] as usize >= OBJECT_SLOTS {
                break;
            }
            npcs.push(NpcInit {
                slot: w[0] as usize,
                x: w[1],
                y: w[2],
                kind: (w[3] & 0x1F) as u8,
                dir: ((w[3] >> 5) & 3) as u8,
                layer: w[4],
                building: w[5],
                state: w[6],
            });
            a += 18;
        }

        // Sprite cells per kind: `lea CELLS,a4; adda.w d3,a4; move.w (a4,d4.w),d4`.
        let k = find(code, "49 f9 ?? ?? ?? ?? d8 c3 38 34 40 00")
            .ok_or_else(|| missing("sprite table"))?;
        let ka = operand(k)?;
        let kind_cells = (0..32)
            .map(|kind| {
                let mut c = [0u16; 4];
                for (d, v) in c.iter_mut().enumerate() {
                    *v = be16(code, ka + kind * 8 + d * 2).unwrap_or(0);
                }
                c
            })
            .collect();

        // Frames per kind (`$3958`): `move.b (a0,d0.w),d3; lea FRAMES(pc),a0;
        // move.b (a0,d3.w),d3; lea FRAME,a0; addq.b #1,(a0,d0.w)`.
        let kind_frames = find(
            code,
            "16 30 00 00 41 fa ?? ?? 16 30 30 00 41 f9 ?? ?? ?? ?? 52 30 00 00",
        )
        .and_then(|f| {
            let d = be16(code, f + 6)? as i16 as isize;
            let base = (f as isize + 6 + d) as usize;
            code.get(base..base + 32).map(|t| t.to_vec())
        })
        .unwrap_or_default();

        // Names per object: `lea NAMES,a5; move.w d0,d5; add.w d5,d5 ...`.
        let nm = find(code, "4b f9 ?? ?? ?? ?? 3a 00 da 45 da 45")
            .ok_or_else(|| missing("person names"))?;
        let names = string_table(code, operand(nm)?, OBJECT_SLOTS)?;

        // Conversations: `lea TALK,a0; movea.l (a0,d2.w),a0; cmpa.l #0,a0`
        // and the text base `lea BASE,a0; adda.w d4,a0` after it.
        let t = find(code, "41 f9 ?? ?? ?? ?? 20 70 20 00 b1 fc")
            .ok_or_else(|| missing("conversation table"))?;
        let ta = operand(t)?;
        let window = &code[t..(t + 0x60).min(code.len())];
        let b = find(window, "41 f9 ?? ?? ?? ?? d0 c4").ok_or_else(|| missing("text base"))?;
        let base = be32(window, b + 2).ok_or("AM-GAME: bad operand")?;
        let talk = (0..OBJECT_SLOTS)
            .map(|slot| read_talk(code, base, ta, slot))
            .collect();
        // Areas: `lea KINDS,a0; move.b (a0,d0.w),d1; cmpi.b #$ff,d1` and
        // `lea VIEWS,a0; add.w d0,d0; add.w d0,d0; move.w (a0,d0.w),X;
        // move.w 2(a0,d0.w),Y`.
        let ak = find(code, "41 f9 ?? ?? ?? ?? 12 30 00 00 0c 01 00 ff")
            .ok_or_else(|| missing("area table"))?;
        let av = find(
            code,
            "41 f9 ?? ?? ?? ?? d0 40 d0 40 33 f0 00 00 ?? ?? ?? ?? 33 f0 00 02",
        )
        .ok_or_else(|| missing("area views"))?;
        let (ka, va) = (operand(ak)?, operand(av)?);
        let mut areas = Vec::with_capacity(AREAS);
        for n in 0..AREAS {
            let b = *code.get(ka + n).ok_or("AM-GAME: area table cut short")?;
            let x = be16(code, va + 4 * n).ok_or("AM-GAME: area views cut short")? as i16;
            let y = be16(code, va + 4 * n + 2).ok_or("AM-GAME: area views cut short")? as i16;
            let kind = match b {
                0xFF => AreaKind::Outdoors,
                0xFE => AreaKind::Special,
                b => AreaKind::Building {
                    slot: (b & 0x3F) as usize,
                    floor: b >> 6,
                },
            };
            areas.push(Area { kind, view: (x, y) });
        }
        // Gold: the shop's `move.w GOLD,d0; sub.w PRICE,d0; bmi` (`$AEB0`);
        // food is the next word. Travels: `subq.w #1,X; tst.w X` (`$9CA8`);
        // dashes are the next word.
        let g =
            find(code, "30 39 ?? ?? ?? ?? 90 79 ?? ?? ?? ?? 6b").ok_or_else(|| missing("gold"))?;
        let ga = operand(g)?;
        let sc = find_all(code, "53 79 ?? ?? ?? ?? 4a 79 ?? ?? ?? ??")
            .into_iter()
            .find(|&k| code.get(k + 2..k + 6) == code.get(k + 8..k + 12))
            .ok_or_else(|| missing("scroll charges"))?;
        let sa = operand(sc)?;
        let word = |a: usize| be16(code, a).ok_or("AM-GAME: game state cut short".to_string());
        let start = Start {
            gold: word(ga)?,
            food: word(ga + 2)?,
            scroll: word(sa)?,
            potion: word(sa + 2)?,
        };
        Ok(Objects {
            item_names,
            items,
            npcs,
            kind_cells,
            kind_frames,
            names,
            talk,
            text_base: base,
            talk_table: ta,
            areas,
            start,
        })
    }
}

/// An 8x8 item icon: colour index per pixel, `None` = transparent.
pub type Icon = [Option<u8>; 64];

/// Decodes the item icons from a decompressed `ALLDATA.CRN`: 8 rows of
/// 5 bytes (mask, then planes 0-3). A pixel is drawn when its mask bit is
/// clear or its colour is not 0.
pub fn item_icons(alldata: &[u8]) -> Vec<Icon> {
    let mut v = Vec::new();
    for n in 0..ITEM_ICON_COUNT {
        let o = ITEM_ICONS_OFFSET + n * 40;
        let Some(b) = alldata.get(o..o + 40) else {
            break;
        };
        let mut icon = [None; 64];
        for row in 0..8 {
            let r = &b[row * 5..row * 5 + 5];
            for col in 0..8 {
                let bit = 7 - col;
                let mask = (r[0] >> bit) & 1;
                let c = (0..4).fold(0u8, |c, p| c | (((r[1 + p] >> bit) & 1) << p));
                if mask == 0 || c != 0 {
                    icon[row * 8 + col] = Some(c);
                }
            }
        }
        v.push(icon);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put16(v: &mut [u8], at: usize, x: u16) {
        v[at..at + 2].copy_from_slice(&x.to_be_bytes());
    }
    fn put32(v: &mut [u8], at: usize, x: u32) {
        v[at..at + 4].copy_from_slice(&x.to_be_bytes());
    }
    fn code(v: &mut [u8], at: usize, hex: &str) {
        for (i, b) in hex.split_whitespace().enumerate() {
            v[at + i] = u8::from_str_radix(b, 16).unwrap();
        }
    }
    fn put_str(v: &mut [u8], at: usize, s: &str) {
        v[at..at + s.len()].copy_from_slice(s.as_bytes());
        v[at + s.len()] = 0;
    }

    /// A fake program with every code fragment and small tables.
    fn fake() -> Vec<u8> {
        let mut c = vec![0u8; 0x8000];
        code(&mut c, 0x100, "41 f9 00 00 40 00 d8 44 d8 44 20 30 40 00");
        code(&mut c, 0x120, "4d f9 00 00 41 00 4a 56 6b 0e");
        code(
            &mut c,
            0x140,
            "4b f9 00 00 42 00 70 00 72 00 30 1d 0c 40 00 7f",
        );
        code(&mut c, 0x160, "49 f9 00 00 43 00 d8 c3 38 34 40 00");
        code(&mut c, 0x180, "4b f9 00 00 44 00 3a 00 da 45 da 45 26 f5");
        code(
            &mut c,
            0x1a0,
            "41 f9 00 00 48 00 20 70 20 00 b1 fc 00 00 00 00 41 f9 00 00 50 00 d0 c4",
        );
        code(&mut c, 0x1d0, "41 f9 00 00 47 00 12 30 00 00 0c 01 00 ff");
        code(
            &mut c,
            0x1e0,
            "41 f9 00 00 47 10 d0 40 d0 40 33 f0 00 00 00 01 11 fa 33 f0 00 02",
        );
        code(&mut c, 0x200, "30 39 00 00 47 80 90 79 00 00 47 90 6b 00");
        code(&mut c, 0x210, "53 79 00 00 47 84 4a 79 00 00 47 84");
        put16(&mut c, 0x4780, 78);
        put16(&mut c, 0x4782, 3);
        put16(&mut c, 0x4784, 2);
        put16(&mut c, 0x4786, 4);
        c[0x4700..0x4710].fill(0xFF);
        c[0x4700] = 0x64;
        c[0x4709] = 0xFE;
        put16(&mut c, 0x4710 + 8, 98);
        put16(&mut c, 0x4710 + 10, 1103);
        // Strings at 0x6000.., names table points at them.
        put_str(&mut c, 0x6000, "Item A");
        put_str(&mut c, 0x6010, "Person A");
        put_str(&mut c, 0x6020, "A line@s text.$");
        put_str(&mut c, 0x6040, "Topic A");
        put_str(&mut c, 0x6050, "Thing");
        for i in 0..ITEM_TYPES {
            put32(&mut c, 0x4000 + 4 * i, 0x6000);
        }
        // Items: dagger at 709,326, then end.
        for (k, w) in [6u16, 709, 326, 2, 40, 0xFFFF].iter().enumerate() {
            put16(&mut c, 0x4100 + 2 * k, *w);
        }
        put16(&mut c, 0x410C, 0xFFFF);
        // People: slot 6, innkeeper facing up, then the end marker.
        for (k, w) in [6u16, 588, 548, 1 | (1 << 5), 1, 0, 2, 0, 0]
            .iter()
            .enumerate()
        {
            put16(&mut c, 0x4200 + 2 * k, *w);
        }
        put16(&mut c, 0x4212, 0x7F);
        put16(&mut c, 0x4308, 17);
        for i in 0..OBJECT_SLOTS {
            put32(&mut c, 0x4400 + 4 * i, 0x6010);
        }
        // Slot 6's conversation record at 0x4A00 (text base 0x5000).
        put32(&mut c, 0x4800 + 4 * 6, 0x4A00);
        for (k, w) in [0x1610u16, 0xFFFF, 0xFFFF, 0x1620, 0x1640]
            .iter()
            .enumerate()
        {
            put16(&mut c, 0x4A00 + 2 * k, *w);
        }
        for (k, w) in [0x1020u16, 0x1040, 0xFFFF].iter().enumerate() {
            put16(&mut c, 0x6610 + 2 * k, *w);
        }
        // Topics: one entry (count - 1 = 0): text, learn, keyword, action.
        for (k, w) in [0u16, 0x1020, 0xFFFF, 0x1040, 0xFFFF].iter().enumerate() {
            put16(&mut c, 0x6620 + 2 * k, *w);
        }
        for (k, w) in [0x1020u16, 0xFFFF, 0x1050, 95, 14].iter().enumerate() {
            put16(&mut c, 0x6640 + 2 * k, *w);
        }
        let mut prog = vec![0u8; CODE_START];
        prog.extend(c);
        prog
    }

    #[test]
    fn reads_objects() {
        let o = Objects::from_program(&fake()).unwrap();
        assert_eq!(o.item_names.len(), ITEM_TYPES);
        assert_eq!(o.item_names[0], "Item A");
        assert_eq!(
            o.items,
            vec![ItemInit {
                ty: 6,
                x: 709,
                y: 326,
                layer: 2,
                building: 40,
                owner: -1
            }]
        );
        assert_eq!(o.npcs.len(), 1);
        assert_eq!((o.npcs[0].slot, o.npcs[0].kind, o.npcs[0].dir), (6, 1, 1));
        assert_eq!(o.kind_cells[1][0], 17);
        assert_eq!(o.names[6], "Person A");
        let t = o.talk[6].as_ref().unwrap();
        let g = t.greeting.as_ref().unwrap();
        assert_eq!(g.text, "A line's text.");
        assert_eq!(g.learn.as_deref(), Some("Topic A"));
        assert_eq!(t.topics.len(), 1);
        assert_eq!(t.topics[0].keyword, "Topic A");
        let off = t.offer.as_ref().unwrap();
        assert_eq!((off.label.as_str(), off.price, off.item), ("Thing", 95, 14));
        assert!(o.talk[0].is_none());
        assert_eq!(o.areas.len(), AREAS);
        assert_eq!(o.areas[0].kind, AreaKind::Building { slot: 36, floor: 1 });
        assert_eq!(o.areas[2].kind, AreaKind::Outdoors);
        assert_eq!(o.areas[2].view, (98, 1103));
        assert_eq!(o.areas[9].kind, AreaKind::Special);
        assert_eq!(
            o.start,
            Start {
                gold: 78,
                food: 3,
                scroll: 2,
                potion: 4
            }
        );
    }

    #[test]
    fn unknown_build_is_an_error() {
        assert!(Objects::from_program(&[0u8; 0x400]).is_err());
    }

    #[test]
    fn icon_mask_and_colour() {
        let mut d = vec![0xFFu8; ITEM_ICONS_OFFSET + 40];
        let o = ITEM_ICONS_OFFSET;
        d[o..o + 40].fill(0);
        d[o] = 0x7F; // row 0: only the leftmost pixel is opaque by mask
        for r in 1..8 {
            d[o + r * 5] = 0xFF;
        }
        d[o + 5 + 1] = 0x01; // row 1, col 7: colour 1
        let icons = item_icons(&d);
        assert_eq!(icons.len(), 1);
        assert_eq!(icons[0][0], Some(0));
        assert_eq!(icons[0][1], None);
        assert_eq!(icons[0][8 + 7], Some(1));
        assert_eq!(icons[0][8], None);
    }
}
