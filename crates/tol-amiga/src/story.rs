//! The story: where `AM-GAME` keeps the quest state and the code that
//! runs the plot (conversation actions, gifts, quest items, doors, the
//! capture and the victory). The remake runs these small routines on its
//! own copy of the game's memory with the [`crate::m68k`] interpreter, so
//! the plot is the player's own game, not a copy of it.
//!
//! Every address here is found by matching the code that uses it, in
//! the ADF and the WHDLoad builds alike. Nothing here is game data. See
//! `docs/quests.md` for what each piece does.

use crate::m68k::{Bus, Cpu, Hooks, Stop};
use crate::objects::{game_string, node_string};
use crate::program::CODE_START;

fn be16(d: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*d.get(o)?, *d.get(o + 1)?]))
}

fn be32(d: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_be_bytes([
        *d.get(o)?,
        *d.get(o + 1)?,
        *d.get(o + 2)?,
        *d.get(o + 3)?,
    ]))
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

fn find(code: &[u8], pat: &str, what: &str) -> Result<usize, String> {
    find_all(code, pat)
        .into_iter()
        .next()
        .ok_or_else(|| format!("AM-GAME: {what} not found (unknown build)"))
}

/// The branch target of a `beq.w`/`bra.w` whose opcode is at `at`.
fn branch_w(code: &[u8], at: usize) -> Option<u32> {
    let d = be16(code, at + 2)? as i16 as i64;
    Some((at as i64 + 2 + d) as u32)
}

/// Item types the plot uses (`$B864` order).
pub const URN: u8 = 0x27;
pub const TABLET: u8 = 0x1D;
pub const MEDALLION: u8 = 0x1E;
pub const CONFESSION: u8 = 0x20;
pub const NOTE: u8 = 0x22;
pub const HOLY_WATER: u8 = 0x19;
pub const SPHERE: u8 = 0x1F;

/// Addresses of the game state in the ADF build; [`Story::var`] moves
/// them to the build at hand (the WHDLoad build keeps the same layout a
/// little higher).
pub mod adf {
    /// The state block saved as `SAVEGAME.DAT`.
    pub const BLOCK: u32 = 0x111F0;
    pub const BLOCK_END: u32 = 0x12886;
    /// Per object slot (72): alive / hit points (byte, 0 = absent,
    /// `$FF` = cannot be hurt).
    pub const ALIVE: u32 = 0x112B4;
    pub const FLOOR: u32 = 0x11344;
    pub const BUILDING: u32 = 0x1138C;
    /// Tile x and y (words).
    pub const X: u32 = 0x113D4;
    pub const Y: u32 = 0x11464;
    /// On screen (byte, >= 0 visible).
    pub const ON_SCREEN: u32 = 0x11614;
    /// Behaviour (byte, 1 = fighting).
    pub const STATE: u32 = 0x1165C;
    pub const FACING: u32 = 0x116A4;
    pub const KIND: u32 = 0x116EC;
    /// Respawn countdown after death.
    pub const RESPAWN: u32 = 0x1177C;
    /// Angry with the player (will not talk).
    pub const ANGRY: u32 = 0x117C4;
    /// Conversation: greeted (bit 7) and question asked.
    pub const GREETED: u32 = 0x120CC;
    pub const ASKED: u32 = 0x1211C;
    /// Aggression class: 3 fights on sight, 2 fights when angry, 1 never.
    pub const CLASS: u32 = 0x1216C;
    /// Items (48 words each): type, x, y, owner, building, floor.
    pub const ITEM_TYPE: u32 = 0x11B58;
    pub const ITEM_X: u32 = 0x11A98;
    pub const ITEM_Y: u32 = 0x11AF8;
    pub const ITEM_OWNER: u32 = 0x11BB8;
    pub const ITEM_BUILDING: u32 = 0x11C18;
    pub const ITEM_FLOOR: u32 = 0x11C78;
    /// The pack: item types in order and the count.
    pub const PACK: u32 = 0x11248;
    pub const PACK_COUNT: u32 = 0x11260;
    /// Door locks per map piece (byte; `$FF` = open).
    pub const LOCKS: u32 = 0x111FE;
    /// View origin (the player stands at +11, +6) and the view.
    pub const VIEW_X: u32 = 0x111FA;
    pub const VIEW_Y: u32 = 0x111FC;
    pub const PLAYER_FLOOR: u32 = 0x11262;
    pub const PLAYER_BUILDING: u32 = 0x11264;
    /// Quest stage (0 until the Prior's task, 1 accepted, 2 under way).
    pub const QUEST: u32 = 0x11216;
    /// Story flag bits.
    pub const FLAGS: u32 = 0x11238;
    pub const SCORE: u32 = 0x1123A;
    pub const GOLD: u32 = 0x11240;
    pub const FOOD: u32 = 0x11242;
    /// The game hour (byte, 0-15).
    pub const HOUR: u32 = 0x11244;
    pub const HEALTH: u32 = 0x12498;
    /// The Black Asp's confession has been taken.
    pub const CONFESSED: u32 = 0x12884;
}

/// A routine the remake provides itself instead of running the game's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Native {
    /// `$B108`: the player learns the keyword at node offset d4.
    Learn,
    /// `$B0D8`: forgets it.
    Forget,
    /// `$8880`: a message (string pointer on the stack, d0 / d1 fill
    /// the `*`).
    Print,
    /// `$9B8A`: clears the message line.
    Clear,
    /// `$10ECE`: a sound effect (number on the stack).
    Sound,
    /// `$7C1E`: teleport to area d0.
    Teleport,
}

/// Where the story lives in one build of `AM-GAME`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Story {
    /// Start of the state block; the ADF build has it at `$111F0`.
    pub block: u32,
    pub block_end: u32,
    /// The conversation action dispatcher (`$AFC8`, action in d4).
    pub action: u32,
    /// Gifts that matter: item type, receiver slot, handler (`$A088`).
    pub gifts: Vec<(u8, u8, u32)>,
    /// Use handlers of the Holy Water and the Sphere (`$9C30`).
    pub uses: Vec<(u8, u32)>,
    /// Take handlers of the Tablet and the Medallion (`$A462`).
    pub takes: Vec<(u8, u32)>,
    /// The story part of taking an item (`$A448`..`$A472`, type in d4):
    /// the Confession, the Tablet and the Medallion.
    pub take: (u32, u32),
    /// Striking a person (`$427E`, slot in d0): hit points, death, and
    /// the crime that turns people hostile.
    pub hit: u32,
    /// Leaving a building (`$7AAC`).
    pub exit: u32,
    /// Touching a door inside a building (`$76E4`) and the general door
    /// path it falls through to (`$7718`, entering or leaving).
    pub door: u32,
    pub door_general: u32,
    /// Long holding the map header pointer (`$1262`), set to the remake's
    /// map before running the door code.
    pub map_pointer: u32,
    /// Capture (`$53BA`, area to be taken to) and victory (`$53B8`).
    pub capture: u32,
    pub victory: u32,
    /// Messages of the capture: overpowered, dazed (area 10), the
    /// dungeon.
    pub capture_text: [u32; 3],
    /// The area a guard drags the player to (`$3678`: 7) and the guards
    /// who do (`$364A`: slots 0x21, 0x23, 0x26).
    pub guard_area: u16,
    pub guards: [u8; 3],
    /// The story pokes at the end of the new-game set-up (`$1632`..
    /// `$1666`).
    pub init: (u32, u32),
    /// Starting hit points per slot, by difficulty (`$BCB4`).
    pub hit_points: [u32; 3],
    /// Natively provided routines.
    pub natives: Vec<(u32, Native)>,
    /// Routines far from the hooks that are still run: the pack
    /// (add, remove, has), sending a person home, making one hostile,
    /// adding to the score and killing a person.
    pub run: Vec<u32>,
    /// `$4360`: kill person d0.
    pub kill: u32,
    /// The hourly spy check (`$2770`): after the Confession, from hour
    /// 11 the spy answers "Spying" with action 9 and carries the Note.
    pub night: u32,
}

impl Story {
    /// Finds the story code in a decompressed `AM-GAME`.
    pub fn from_program(prog: &[u8]) -> Result<Story, String> {
        let code = prog
            .get(CODE_START..)
            .ok_or("AM-GAME too short for its header")?;
        let a32 = |at: usize| be32(code, at).ok_or("AM-GAME truncated");
        // The block: `lea BLOCK,a1; move.l #END,d7` with END - BLOCK the
        // save size.
        let block = find_all(code, "43 f9 ?? ?? ?? ?? 2e 3c")
            .into_iter()
            .find_map(|at| {
                let (s, e) = (be32(code, at + 2)?, be32(code, at + 8)?);
                (e.checked_sub(s)? == adf::BLOCK_END - adf::BLOCK).then_some((s, e))
            })
            .ok_or("AM-GAME: state block not found")?;
        let action = find(code, "4a 04 67 ?? 0c 04 00 02 67", "action dispatcher")? as u32;
        // Gifts: `lea ITEMS,a0; lea RECEIVERS,a1` ... `lea HANDLERS,a0`.
        let g = find(
            code,
            "d4 42 d4 42 41 f9 ?? ?? ?? ?? 20 70 20 00 4e d0",
            "gift table",
        )?;
        let handlers = a32(g + 6)? as usize;
        let lists = find_all(&code[g.saturating_sub(0x80)..g], "41 f9 ?? ?? ?? ?? 43 f9")
            .last()
            .map(|&o| g.saturating_sub(0x80) + o)
            .ok_or("AM-GAME: gift lists not found")?;
        let (items, recv) = (a32(lists + 2)? as usize, a32(lists + 8)? as usize);
        let mut gifts = Vec::new();
        for i in 0..8 {
            let it = *code.get(items + i).ok_or("AM-GAME truncated")?;
            if it == 0xFF || items + i >= recv {
                break;
            }
            let r = *code.get(recv + i).ok_or("AM-GAME truncated")?;
            gifts.push((it, r, a32(handlers + 4 * i)?));
        }
        let mut uses = Vec::new();
        for ty in [HOLY_WATER, SPHERE] {
            let at = find(code, &format!("0c 00 00 {ty:02x} 67 00"), "use handler")?;
            uses.push((ty, branch_w(code, at + 4).ok_or("AM-GAME truncated")?));
        }
        let mut takes = Vec::new();
        for ty in [TABLET, MEDALLION] {
            let at = find(code, &format!("0c 44 00 {ty:02x} 67 00"), "take handler")?;
            takes.push((ty, branch_w(code, at + 4).ok_or("AM-GAME truncated")?));
        }
        let take = find(code, &format!("0c 44 00 {CONFESSION:02x} 66"), "take story")?;
        let take_end = take + find(&code[take..], "0c 44 00 17", "take story end")?;
        let hit = find(
            code,
            "41 f9 ?? ?? ?? ?? 4a 30 00 00 67 f2 48 78 00 13",
            "strike person",
        )? as u32;
        let m = find(
            code,
            "4a 79 ?? ?? ?? ?? 66 2c 4a 79 ?? ?? ?? ?? 66 04",
            "main loop flags",
        )?;
        let (capture, victory) = (a32(m + 2)?, a32(m + 10)?);
        let after = &code[m..(m + 0x80).min(code.len())];
        let pea = find(after, "48 79", "capture message")?;
        let leas = find_all(after, "41 f9");
        if leas.len() < 2 {
            return Err("AM-GAME: capture messages not found".into());
        }
        let capture_text = [
            a32(m + pea + 2)?,
            a32(m + leas[0] + 2)?,
            a32(m + leas[1] + 2)?,
        ];
        let gc = find(
            code,
            "0c 00 00 ?? 67 ?? 0c 00 00 ?? 67 ?? 0c 00 00 ?? 67 ?? 55 79",
            "guard capture",
        )?;
        let guards = [code[gc + 3], code[gc + 9], code[gc + 15]];
        let ga = gc + 6 + 6 + 6 + code[gc + 17] as usize;
        let guard_area = be16(code, ga + 2).ok_or("AM-GAME truncated")?;
        let exit = find(
            code,
            "48 78 00 08 4e b9 ?? ?? ?? ?? 58 8f 33 fc 00 03",
            "exit",
        )? as u32;
        let door = find(
            code,
            "42 39 ?? ?? ?? ?? 33 fc 00 01 ?? ?? ?? ?? 30 39 ?? ?? ?? ?? 6b",
            "door",
        )?;
        let door_general = door + find(&code[door..], "74 01 70 ff 61 00", "door path")?;
        let mp = door + find(&code[door..], "20 79 ?? ?? ?? ?? d1 e8", "map pointer")?;
        let map_pointer = a32(mp + 2)?;
        let init = find(
            code,
            "42 79 ?? ?? ?? ?? 33 fc ff ff ?? ?? ?? ?? 33 fc ?? ?? ?? ?? ?? ?? 33 fc ff ff",
            "story set-up",
        )?;
        let init_end = init + find(&code[init..], "41 f9", "story set-up end")?;
        let hp = find(
            code,
            "23 fc ?? ?? ?? ?? ?? ?? ?? ?? 23 fc ?? ?? ?? ?? ?? ?? ?? ?? 0c 00 00 02",
            "hit point tables",
        )?;
        let hp_var = a32(hp + 6)?;
        let sel: Vec<u32> = find_all(
            &code[hp..(hp + 0x60).min(code.len())],
            &format!(
                "23 fc ?? ?? ?? ?? {:02x} {:02x} {:02x} {:02x}",
                hp_var >> 24,
                (hp_var >> 16) & 0xFF,
                (hp_var >> 8) & 0xFF,
                hp_var & 0xFF
            ),
        )
        .into_iter()
        .filter_map(|o| be32(code, hp + o + 2))
        .collect();
        if sel.len() < 3 {
            return Err("AM-GAME: hit point tables not found".into());
        }
        // The title screen picks the first table for the easy game, the
        // second for normal and the third for hard.
        let hit_points = [sel[0], sel[1], sel[2]];
        let r = |pat: &str, what: &str| find(code, pat, what).map(|a| a as u32);
        let learn = r("48 e7 08 e0 4a 44 6b 1e", "learn")?;
        let forget = r("48 e7 08 e0 4a 44 6b 22", "forget")?;
        let print = r("48 e7 21 90 2e 2f 00 14", "print")?;
        let clear = r("48 e7 ff fe 70 ff 72 ff 48 79", "clear")?;
        let sound = r("48 e7 e0 f0 20 2f 00 20 22 3c", "sound")?;
        let teleport = r("48 e7 ff fe 33 c0", "teleport")?;
        let kill = r("2f 0e 3e 00 41 f9", "kill")?;
        let has = r("28 2f 00 04 30 39 ?? ?? ?? ?? 67 10", "has item")?;
        let remove = r("48 e7 c0 80 30 39", "remove item")?;
        let add = r("02 44 00 ff 0c 44 00 17", "add item")?;
        let restore = r("48 e7 ff fe 32 00 d2 41", "send home")?;
        let score = r("48 e7 f0 00 16 10 d6 00", "score")?;
        let hostile = r(
            "49 f9 ?? ?? ?? ?? 4b f9 ?? ?? ?? ?? 0c 34 00 01 00 00 67",
            "hostile",
        )?;
        // `$902C`: the kind a struck person turns into when it fights.
        let fight_kind = r("2f 07 7e 00 1e 34 00 00 1e 3b", "fighting kind")?;
        let night = r(
            "48 e7 f8 c0 30 3c ?? ?? 72 7f 74 ff 76 ff 08 39 00 04",
            "spy schedule",
        )?;
        Ok(Story {
            night,
            block: block.0,
            block_end: block.1,
            action,
            gifts,
            uses,
            takes,
            take: (take as u32, take_end as u32),
            hit,
            exit,
            door: door as u32,
            door_general: door_general as u32,
            map_pointer,
            capture,
            victory,
            capture_text,
            guard_area,
            guards,
            init: (init as u32, init_end as u32),
            hit_points,
            natives: vec![
                (learn, Native::Learn),
                (forget, Native::Forget),
                (print, Native::Print),
                (clear, Native::Clear),
                (sound, Native::Sound),
                (teleport, Native::Teleport),
            ],
            run: vec![
                has,
                has + 4,
                remove,
                remove - 4,
                add,
                restore,
                score,
                hostile,
                kill,
                fight_kind,
            ],
            kill,
        })
    }

    /// An ADF-build state address (see [`adf`]) in this build.
    pub fn var(&self, adf_addr: u32) -> u32 {
        adf_addr.wrapping_add(self.block.wrapping_sub(adf::BLOCK))
    }

    /// The native routine at `pc`, if any.
    pub fn native(&self, pc: u32) -> Option<Native> {
        self.natives.iter().find(|n| n.0 == pc).map(|n| n.1)
    }
}

/// Where the remake maps the map data (`ALLDATA.CRN`) for the door code.
pub const MAP_BASE: u32 = 0x0100_0000;
/// The interpreter's stack.
const STACK_TOP: u32 = 0x0200_0000;
const STACK_SIZE: u32 = 0x1000;
/// Instructions allowed per run.
const MAX_STEPS: usize = 200_000;
/// Calls this close to the routine being run are part of it; farther
/// ones are drawing, sound and bank switching, which the remake does
/// itself, unless listed in [`Story::run`].
const LOCAL: u32 = 0x400;

/// What a run of the game's code asked for.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outcome {
    /// Messages printed, `*` filled in.
    pub messages: Vec<String>,
    pub learned: Vec<String>,
    pub forgot: Vec<String>,
    /// An area teleport (`$7C1E`).
    pub teleport: Option<u16>,
    pub sounds: Vec<u16>,
    /// Bytes of the map data changed (offsets in `ALLDATA.CRN`).
    pub map_edits: Vec<(usize, u8)>,
    /// How the run ended (`None`: it returned normally or hit a stop).
    pub error: Option<String>,
    /// The run reached one of its stop addresses.
    pub stopped: bool,
}

/// The game's memory as the remake models it: the program image with
/// its state block, the map data, and a small stack.
#[derive(Debug, Clone)]
pub struct Machine {
    pub story: Story,
    pub mem: Vec<u8>,
    pub map: Vec<u8>,
    /// Offset of the map header in the map data.
    pub map_header: usize,
    pub text_base: usize,
    pub talk_table: usize,
}

struct View<'a> {
    mem: &'a mut Vec<u8>,
    map: &'a mut Vec<u8>,
    stack: &'a mut Vec<u8>,
    edits: &'a mut Vec<(usize, u8)>,
}

impl Bus for View<'_> {
    fn read8(&mut self, a: u32) -> u8 {
        if (a as usize) < self.mem.len() {
            self.mem[a as usize]
        } else if (MAP_BASE..MAP_BASE + self.map.len() as u32).contains(&a) {
            self.map[(a - MAP_BASE) as usize]
        } else if (STACK_TOP - STACK_SIZE..STACK_TOP).contains(&a) {
            self.stack[(a - (STACK_TOP - STACK_SIZE)) as usize]
        } else {
            0
        }
    }
    fn write8(&mut self, a: u32, v: u8) {
        if (a as usize) < self.mem.len() {
            self.mem[a as usize] = v;
        } else if (MAP_BASE..MAP_BASE + self.map.len() as u32).contains(&a) {
            let o = (a - MAP_BASE) as usize;
            if self.map[o] != v {
                self.map[o] = v;
                self.edits.push((o, v));
            }
        } else if (STACK_TOP - STACK_SIZE..STACK_TOP).contains(&a) {
            self.stack[(a - (STACK_TOP - STACK_SIZE)) as usize] = v;
        }
    }
}

struct Host<'a> {
    story: &'a Story,
    entry: u32,
    text_base: usize,
    out: &'a mut Outcome,
}

impl Host<'_> {
    fn text(&self, bus: &mut dyn Bus, a: u32) -> String {
        let mut v = Vec::new();
        for i in 0..2000 {
            let b = bus.read8(a.wrapping_add(i));
            if b == 0 {
                break;
            }
            v.push(b);
        }
        v.push(0);
        game_string(&v, 0).unwrap_or_default()
    }
}

impl Hooks for Host<'_> {
    fn native(&mut self, cpu: &mut Cpu, bus: &mut dyn Bus, pc: u32) -> bool {
        if let Some(n) = self.story.native(pc) {
            match n {
                Native::Learn | Native::Forget => {
                    let off = cpu.d[4] as u16;
                    if off & 0x8000 == 0 {
                        let mut v = Vec::new();
                        for i in 0..80u32 {
                            v.push(bus.read8(self.text_base as u32 + off as u32 + i));
                        }
                        if let Some(k) = node_string(&v, 0, 0) {
                            if n == Native::Learn {
                                self.out.learned.push(k);
                            } else {
                                self.out.forgot.push(k);
                            }
                        }
                    }
                }
                Native::Print => {
                    let s = cpu.arg(bus, 0);
                    let mut t = self.text(bus, s);
                    let d0 = cpu.d[0];
                    if t.contains('*') {
                        let fill = if d0 >> 24 == 0xFE {
                            Some((d0 & 0xFFFF).to_string())
                        } else if d0 != 0xFFFF_FFFF && d0 != 0 {
                            Some(self.text(bus, d0)).filter(|f| !f.is_empty())
                        } else {
                            None
                        };
                        t = t.replacen('*', fill.as_deref().unwrap_or("item"), 1);
                    }
                    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
                    let t = t.replace(" .", ".");
                    if !t.is_empty() {
                        self.out.messages.push(t);
                    }
                }
                Native::Sound => self.out.sounds.push(cpu.arg(bus, 0) as u16),
                Native::Teleport => self.out.teleport = Some(cpu.d[0] as u16),
                Native::Clear => {}
            }
            return true;
        }
        if self.story.run.contains(&pc) {
            return false;
        }
        pc.abs_diff(self.entry) > LOCAL
    }
}

impl Machine {
    /// The program image (`prog`, a decompressed `AM-GAME`) with the
    /// map data (`alldata`, a decompressed `ALLDATA.CRN`).
    pub fn new(
        prog: &[u8],
        alldata: &[u8],
        text_base: usize,
        talk_table: usize,
    ) -> Result<Machine, String> {
        let story = Story::from_program(prog)?;
        let mut mem = prog[CODE_START..].to_vec();
        if mem.len() < story.block_end as usize {
            mem.resize(story.block_end as usize, 0);
        }
        Ok(Machine {
            story,
            mem,
            map: alldata.to_vec(),
            map_header: crate::maps::MAP_HEADER,
            text_base,
            talk_table,
        })
    }

    pub fn r8(&self, a: u32) -> u8 {
        self.mem.get(a as usize).copied().unwrap_or(0)
    }
    pub fn r16(&self, a: u32) -> u16 {
        be16(&self.mem, a as usize).unwrap_or(0)
    }
    pub fn w8(&mut self, a: u32, v: u8) {
        if let Some(b) = self.mem.get_mut(a as usize) {
            *b = v;
        }
    }
    pub fn w16(&mut self, a: u32, v: u16) {
        let a = a as usize;
        if a + 2 <= self.mem.len() {
            self.mem[a..a + 2].copy_from_slice(&v.to_be_bytes());
        }
    }
    /// A per-slot byte array (ADF address) at slot `i`.
    pub fn slot8(&self, arr: u32, i: usize) -> u8 {
        self.r8(self.story.var(arr) + i as u32)
    }
    pub fn set_slot8(&mut self, arr: u32, i: usize, v: u8) {
        let a = self.story.var(arr) + i as u32;
        self.w8(a, v);
    }
    /// A per-slot word array (ADF address) at slot `i`.
    pub fn slot16(&self, arr: u32, i: usize) -> u16 {
        self.r16(self.story.var(arr) + 2 * i as u32)
    }
    pub fn set_slot16(&mut self, arr: u32, i: usize, v: u16) {
        let a = self.story.var(arr) + 2 * i as u32;
        self.w16(a, v);
    }
    pub fn var16(&self, adf_addr: u32) -> u16 {
        self.r16(self.story.var(adf_addr))
    }
    pub fn set_var16(&mut self, adf_addr: u32, v: u16) {
        let a = self.story.var(adf_addr);
        self.w16(a, v);
    }

    /// Runs the routine at `entry` with data registers `d` until it
    /// returns or reaches one of `stops`.
    pub fn run(&mut self, entry: u32, d: [u32; 8], stops: &[u32]) -> Outcome {
        let mut out = Outcome::default();
        let mp = self.story.map_pointer;
        let hdr = MAP_BASE + self.map_header as u32;
        let a = mp as usize;
        if a + 4 <= self.mem.len() {
            self.mem[a..a + 4].copy_from_slice(&hdr.to_be_bytes());
        }
        let mut stack = vec![0u8; STACK_SIZE as usize];
        let mut cpu = Cpu::new(STACK_TOP - 16);
        cpu.d = d;
        let story = self.story.clone();
        let mut edits = Vec::new();
        let stop = {
            let mut bus = View {
                mem: &mut self.mem,
                map: &mut self.map,
                stack: &mut stack,
                edits: &mut edits,
            };
            let mut host = Host {
                story: &story,
                entry,
                text_base: self.text_base,
                out: &mut out,
            };
            cpu.call(&mut bus, &mut host, entry, stops, MAX_STEPS)
        };
        out.map_edits = edits;
        match stop {
            Stop::Returned => {}
            Stop::At(_) => out.stopped = true,
            Stop::Limit => out.error = Some(format!("${entry:X}: no end")),
            Stop::Unknown { pc, op } => {
                out.error = Some(format!("${entry:X}: opcode {op:04X} at ${pc:X}"))
            }
        }
        out
    }

    /// The story part of the new-game set-up (`$1632`).
    pub fn run_init(&mut self) -> Outcome {
        let (s, e) = self.story.init;
        self.run(s, [0; 8], &[e])
    }

    /// The story side of taking item type `ty`.
    pub fn run_take(&mut self, ty: u8) -> Outcome {
        let mut d = [0; 8];
        d[4] = ty as u32;
        let (s, e) = self.story.take;
        self.run(s, d, &[e])
    }

    /// The player strikes person `slot`.
    pub fn run_hit(&mut self, slot: usize) -> Outcome {
        let mut d = [0; 8];
        d[0] = slot as u32;
        self.run(self.story.hit, d, &[])
    }

    /// Person `slot` dies (drops what they carried).
    pub fn run_kill(&mut self, slot: usize) -> Outcome {
        let mut d = [0; 8];
        d[0] = slot as u32;
        self.run(self.story.kill, d, &[])
    }

    /// Conversation action `n` (`$AFC8`).
    pub fn run_action(&mut self, n: u16) -> Outcome {
        let mut d = [0; 8];
        d[4] = n as u32;
        self.run(self.story.action, d, &[])
    }

    /// The handler of giving item type `ty` to slot `to`, if it matters.
    pub fn gift(&self, ty: u8, to: usize) -> Option<u32> {
        self.story
            .gifts
            .iter()
            .find(|g| g.0 == ty && g.1 as usize == to)
            .map(|g| g.2)
    }

    /// The conversation record of `slot` as it is now.
    pub fn talk(&self, slot: usize) -> Option<crate::objects::Talk> {
        crate::objects::read_talk(&self.mem, self.text_base, self.talk_table, slot)
    }

    /// A message string at a code address.
    pub fn message(&self, a: u32) -> Option<String> {
        game_string(&self.mem, a as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn branch_targets() {
        let c = [0x67, 0x00, 0x00, 0x10];
        assert_eq!(branch_w(&c, 0), Some(0x12));
        let c = [0x67, 0x00, 0xff, 0xfe];
        assert_eq!(branch_w(&c, 0), Some(0));
    }

    #[test]
    fn unknown_build_is_an_error() {
        assert!(Story::from_program(&[0u8; 0x400]).is_err());
    }

    #[test]
    fn vars_follow_the_block() {
        let s = Story {
            block: adf::BLOCK + 0x9E,
            block_end: adf::BLOCK_END + 0x9E,
            action: 0,
            gifts: vec![],
            uses: vec![],
            takes: vec![],
            take: (0, 0),
            hit: 0,
            exit: 0,
            door: 0,
            door_general: 0,
            map_pointer: 0,
            capture: 0,
            victory: 0,
            capture_text: [0; 3],
            guard_area: 7,
            guards: [0; 3],
            init: (0, 0),
            hit_points: [0; 3],
            natives: vec![(0x100, Native::Print)],
            run: vec![],
            kill: 0,
            night: 0,
        };
        assert_eq!(s.var(adf::QUEST), 0x11216 + 0x9E);
        assert_eq!(s.native(0x100), Some(Native::Print));
        assert_eq!(s.native(0x102), None);
    }
}
