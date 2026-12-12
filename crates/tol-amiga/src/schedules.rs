//! The people's daily schedules (`$1E56`): a little script per object
//! slot that, hour by hour, moves a person to a place, changes their
//! sprite set, sends them walking along route points, or sets their AI
//! state. Found through the code that runs them, read from the
//! player's own `AM-GAME` at run time. See `docs/npcs.md`.

use crate::objects::{be16, be32, find, OBJECT_SLOTS};
use crate::program::CODE_START;

/// One schedule command: it runs when the game hour (0-15) is `hour`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Command {
    pub hour: u8,
    pub op: Op,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// Command 1, bit 7 clear (`$2036`): a new class (kind in bits 0-4,
    /// facing in bits 5-6); the person stands (state 2).
    Class(u8),
    /// Command 1, bit 7 set (`$208E`): jump to place `n` (x, y and class
    /// from three tables); the person stands.
    Place(u8),
    /// Commands 3 and 4 (`$1F3C`): walk to the route point at this byte
    /// offset (AI state 0 until there).
    Walk(u16),
    /// Command 7 (`$20E4`): set the AI state (4 = wander).
    State(u8),
    /// Commands 0, 2 and 5: nothing (`rts`).
    Nothing,
}

/// A route point (`$3D72` + offset, 8 bytes): top-left tile of the body,
/// floor (layer byte as in the people table) and building slot (-1 =
/// outdoors).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub x: i16,
    pub y: i16,
    pub layer: i8,
    pub building: i8,
}

/// A place for command 1 (`$39E2`, `$3A28`, `$399C`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub x: i16,
    pub y: i16,
    pub class: u8,
}

#[derive(Debug, Clone, Default)]
pub struct Schedules {
    /// Per object slot, the commands (empty = no schedule).
    pub scripts: Vec<Vec<Command>>,
    /// Route points by byte offset.
    pub points: std::collections::BTreeMap<u16, Point>,
    /// Places by number (0-63).
    pub places: Vec<Place>,
}

impl Schedules {
    pub fn from_program(prog: &[u8]) -> Result<Schedules, String> {
        let code = prog.get(CODE_START..).ok_or("AM-GAME too short")?;
        let missing = |w: &str| format!("AM-GAME: schedule {w} not found");
        // New day (`$266E`): `tst.b HOUR; bne; tst.b HOUR+1; bne; lea
        // CUR,a0; lea START,a1; ...`. The disk build copies every
        // pointer; the WHDLoad build saves a6 first and only resets people
        // that are off screen.
        let start = [
            ("66 ?? 41 f9 ?? ?? ?? ?? 43 f9 ?? ?? ?? ?? 45 f9 ?? ?? ?? ?? 47 f9 ?? ?? ?? ?? 49 f9 ?? ?? ?? ?? 70 47", 10),
            ("66 ?? 2f 0e 41 f9 ?? ?? ?? ?? 43 f9 ?? ?? ?? ?? 45 f9 ?? ?? ?? ?? 47 f9 ?? ?? ?? ?? 49 f9", 12),
        ]
        .iter()
        .find_map(|&(pat, at)| find(code, pat).and_then(|s| be32(code, s + at)))
        .ok_or_else(|| missing("start table"))?;
        // Walk (`$1F42`): `move.w (a3)+,d6; move.l a3,(a0,d7.w); lea ROUTE,a1; adda.w d6,a1`.
        let r = find(code, "3c 1b 21 8b 70 00 43 f9 ?? ?? ?? ?? d2 c6")
            .ok_or_else(|| missing("route table"))?;
        let route = be32(code, r + 8).ok_or_else(|| missing("route table"))?;
        // Place (`$2092`).
        let p = find(
            code,
            "02 43 00 3f d6 43 41 f9 ?? ?? ?? ?? 11 bc 00 02 00 00 d0 40 41 f9 ?? ?? ?? ?? 43 f9 ?? ?? ?? ?? 33 b0 30 00 00 00 41 f9 ?? ?? ?? ?? 43 f9 ?? ?? ?? ?? 33 b0 30 00 00 00 41 f9",
        )
        .ok_or_else(|| missing("places"))?;
        let (px, py, pc) = (
            be32(code, p + 22).ok_or_else(|| missing("places"))?,
            be32(code, p + 40).ok_or_else(|| missing("places"))?,
            be32(code, p + 58).ok_or_else(|| missing("places"))?,
        );
        let mut out = Schedules::default();
        let mut used_places = 0usize;
        for slot in 0..OBJECT_SLOTS {
            let a = be32(code, start + 4 * slot).ok_or_else(|| missing("start table"))?;
            let mut cmds = Vec::new();
            if a != 0 {
                let mut q = a;
                for _ in 0..256 {
                    let Some(&b) = code.get(q) else { break };
                    let (op, hour) = (b >> 4, b & 15);
                    if op == 6 {
                        break;
                    }
                    let arg = *code.get(q + 1).ok_or_else(|| missing("script"))?;
                    q += 2;
                    let op = match op {
                        1 if arg & 0x80 != 0 => {
                            used_places = used_places.max((arg & 0x3F) as usize + 1);
                            Op::Place(arg & 0x3F)
                        }
                        1 => Op::Class(arg),
                        3 | 4 => {
                            let w = be16(code, q).ok_or_else(|| missing("script"))?;
                            q += 2;
                            if let std::collections::btree_map::Entry::Vacant(e) =
                                out.points.entry(w)
                            {
                                let o = route + w as usize;
                                let x = be16(code, o).ok_or_else(|| missing("route point"))?;
                                let y = be16(code, o + 2).ok_or_else(|| missing("route point"))?;
                                let l = *code.get(o + 5).ok_or_else(|| missing("route point"))?;
                                let bl = *code.get(o + 7).ok_or_else(|| missing("route point"))?;
                                e.insert(Point {
                                    x: x as i16,
                                    y: y as i16,
                                    layer: l as i8,
                                    building: bl as i8,
                                });
                            }
                            Op::Walk(w)
                        }
                        7 => Op::State(arg),
                        _ => Op::Nothing,
                    };
                    cmds.push(Command { hour, op });
                }
            }
            out.scripts.push(cmds);
        }
        for i in 0..used_places {
            let w = |t: usize| be16(code, t + 2 * i).ok_or_else(|| missing("places"));
            out.places.push(Place {
                x: w(px)? as i16,
                y: w(py)? as i16,
                class: (w(pc)? & 0x3F) as u8,
            });
        }
        Ok(out)
    }
}
