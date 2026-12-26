//! The story in play: the quest state machine of `AM-GAME`, run on the
//! remake's model of the game's memory (docs/quests.md).
//!
//! The remake keeps a copy of the program image ([`Machine`]) whose state
//! block holds everything the plot needs: who is alive and where, what
//! they own, the conversation records the scripts re-point, the quest
//! stage and flag bits, the door locks. Before a script runs, the live
//! game (people, items, the pack, gold, health, score, where the player
//! is) is written into that memory; afterwards it is read back, so the
//! game's own code decides every quest step. Saves keep the bytes that
//! differ from a freshly set-up game.

use crate::Game;
use tol_amiga::objects::{Objects, Talk, OWNER_MAP, OWNER_PLAYER, OWNER_POOL};
use tol_amiga::story::{adf, Machine, Outcome};

/// Byte 7 of the greeted flags: the greeting has been said.
const GREETED_BIT: u8 = 0x80;
/// People within this many tiles of the player count as on screen.
pub(crate) const SCREEN: (i64, i64) = (12, 8);
/// How often a fighting person steps and strikes (ticks).
const CHASE_TICKS: u64 = 10;
const STRIKE_TICKS: u64 = 40;
/// Damage of a person's blow (`$365C`).
const BLOW: i32 = 2;
/// The health the dungeon leaves you with (`$5864`).
const JAIL_HEALTH: i32 = 15;
/// The capture area that leaves you outside rather than in a cell.
const DAZED_AREA: u16 = 10;

/// The plot state.
#[derive(Debug, Clone)]
pub struct Plot {
    pub m: Machine,
    /// The memory right after the new-game set-up (saves are kept as
    /// the difference).
    fresh: Vec<u8>,
    fresh_map: Vec<u8>,
    /// The game has been won (the Medallion is taken).
    pub won: bool,
    /// The game hour the hourly checks last ran in.
    pub hour: Option<u8>,
}

impl Plot {
    /// A new game: the program image set up as `AM-GAME`'s new-game code
    /// does (`$1486`).
    pub fn new(prog: &[u8], alldata: &[u8], o: &Objects) -> Result<Plot, String> {
        let mut m = Machine::new(prog, alldata, o.text_base, o.talk_table)?;
        // Hit points: the table the game uses by default (`$BCB4`).
        let hp = m.story.hit_points[1];
        for s in 0..tol_amiga::objects::OBJECT_SLOTS {
            let v = m.r8(hp + s as u32);
            m.set_slot8(adf::ALIVE, s, if v == 0 { 0xFF } else { v });
            m.set_slot8(adf::ON_SCREEN, s, 0xFF);
        }
        for n in &o.npcs {
            m.set_slot16(adf::X, n.slot, n.x as u16);
            m.set_slot16(adf::Y, n.slot, n.y as u16);
            m.set_slot8(adf::FLOOR, n.slot, n.layer as u8);
            m.set_slot8(adf::BUILDING, n.slot, n.building as u8);
            m.set_slot8(adf::KIND, n.slot, n.kind);
            m.set_slot8(adf::FACING, n.slot, n.dir);
            m.set_slot8(adf::STATE, n.slot, n.state as u8);
        }
        for (i, it) in o.items.iter().enumerate() {
            write_item(
                &mut m,
                i,
                it.ty,
                it.x,
                it.y,
                it.layer,
                it.building,
                it.owner,
            );
        }
        // The prison guards and the Prince are not there yet ($15C4).
        for s in 0x3A..0x40 {
            m.set_slot8(adf::ALIVE, s, 0);
        }
        let out = m.run_init();
        if let Some(e) = out.error {
            return Err(format!("story set-up: {e}"));
        }
        let fresh = m.mem.clone();
        let fresh_map = m.map.clone();
        Ok(Plot {
            m,
            fresh,
            fresh_map,
            won: false,
            hour: None,
        })
    }

    pub fn talk(&self, slot: usize) -> Option<Talk> {
        self.m.talk(slot)
    }
    pub fn greeted(&self, slot: usize) -> bool {
        self.m.slot8(adf::GREETED, slot) & GREETED_BIT != 0
    }
    pub fn set_greeted(&mut self, slot: usize) {
        let v = self.m.slot8(adf::GREETED, slot) | GREETED_BIT;
        self.m.set_slot8(adf::GREETED, slot, v);
    }
    pub fn asked(&self, slot: usize) -> bool {
        self.m.slot8(adf::ASKED, slot) != 0
    }
    pub fn set_asked(&mut self, slot: usize) {
        self.m.set_slot8(adf::ASKED, slot, 1);
    }
    /// Fighting the player (`$1165C` = 1).
    pub fn fighting(&self, slot: usize) -> bool {
        self.m.slot8(adf::STATE, slot) == 1
    }
    /// Turns hostile on sight (`$8F40`): class 3, or class 2 when angry.
    pub fn hostile_on_sight(&self, slot: usize) -> bool {
        let c = self.m.slot8(adf::CLASS, slot);
        c >= 3 && c != 0xFF || c == 2 && self.m.slot8(adf::ANGRY, slot) != 0
    }
    /// Door lock of map piece `piece`: `None` = open.
    pub fn lock(&self, piece: usize) -> Option<u8> {
        let v = self.m.r8(self.m.story.var(adf::LOCKS) + piece as u32);
        (v & 0x80 == 0).then_some(v)
    }

    /// The save text: changed bytes of memory and map data as
    /// `offset:hex` runs.
    pub fn save_text(&self) -> (String, String) {
        (
            diff(&self.fresh, &self.m.mem),
            diff(&self.fresh_map, &self.m.map),
        )
    }

    /// Back to the fresh set-up, then the saved changes.
    pub fn load_text(&mut self, mem: &str, map: &str) -> Result<(), String> {
        self.m.mem = self.fresh.clone();
        self.m.map = self.fresh_map.clone();
        patch(&mut self.m.mem, mem)?;
        patch(&mut self.m.map, map)?;
        self.won = self.m.r16(self.m.story.victory) != 0;
        Ok(())
    }

    /// The map byte at `off` as the game starts.
    pub fn fresh_map_byte(&self, off: usize) -> u8 {
        self.fresh_map.get(off).copied().unwrap_or(0)
    }

    /// Map bytes that differ from the fresh map (to replay on load).
    pub fn map_edits(&self) -> Vec<(usize, u8)> {
        self.m
            .map
            .iter()
            .zip(&self.fresh_map)
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, (a, _))| (i, *a))
            .collect()
    }
}

#[allow(clippy::too_many_arguments)]
fn write_item(m: &mut Machine, i: usize, ty: u8, x: i16, y: i16, floor: i16, b: i16, owner: i16) {
    m.set_slot16(adf::ITEM_TYPE, i, ty as u16);
    m.set_slot16(adf::ITEM_X, i, x as u16);
    m.set_slot16(adf::ITEM_Y, i, y as u16);
    m.set_slot16(adf::ITEM_FLOOR, i, floor as u16);
    m.set_slot16(adf::ITEM_BUILDING, i, b as u16);
    m.set_slot16(adf::ITEM_OWNER, i, owner as u16);
}

fn diff(a: &[u8], b: &[u8]) -> String {
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if a.get(i) == Some(&b[i]) {
            i += 1;
            continue;
        }
        let s = i;
        while i < b.len()
            && (a.get(i) != Some(&b[i]) || (i + 1 < b.len() && a.get(i + 1) != Some(&b[i + 1])))
        {
            i += 1;
        }
        let mut run = format!("{s:x}:");
        for v in &b[s..i] {
            run.push_str(&format!("{v:02x}"));
        }
        out.push(run);
    }
    out.join(",")
}

fn patch(d: &mut [u8], t: &str) -> Result<(), String> {
    for run in t.split(',').map(str::trim).filter(|r| !r.is_empty()) {
        let (o, hex) = run.split_once(':').ok_or("story: expected offset:hex")?;
        let o = usize::from_str_radix(o, 16).map_err(|e| format!("story: {e}"))?;
        if hex.len() % 2 != 0 || o + hex.len() / 2 > d.len() {
            return Err("story: bad run".into());
        }
        for k in 0..hex.len() / 2 {
            d[o + k] = u8::from_str_radix(&hex[2 * k..2 * k + 2], 16)
                .map_err(|e| format!("story: {e}"))?;
        }
    }
    Ok(())
}

/// Score as the game's six ASCII digits.
fn score_digits(s: u32) -> [u8; 6] {
    let t = format!("{:06}", s.min(999_999));
    let mut d = [b'0'; 6];
    d.copy_from_slice(t.as_bytes());
    d
}

/// The temple's building slot (`$12EC`: `$11264` = `$2E`).
const TEMPLE: i16 = 0x2E;
/// The temple skeletons, object slots `$3D`..`$3F`.
const SKELETONS: std::ops::Range<usize> = 0x3D..0x40;
/// Saved copies of people made hostile by `$8FB8`.
const SAVED_X: u32 = 0x1220C;
const SAVED_Y: u32 = 0x1229C;
const SAVED_STATE: u32 = 0x1232C;
const SAVED_KIND: u32 = 0x12374;
const SAVED_FACING: u32 = 0x123BC;
const HOSTILE_FLAG: u32 = 0x121BC;

impl Game {
    /// People made hostile by a crime go back to where they were, and to
    /// their old state and kind, once they are off screen (`$33C0` ->
    /// `$348E`, flag `$121BC`).
    fn restore_offscreen_fighters(&mut self) {
        if self.plot.is_none() {
            return;
        }
        let (b, f) = self.view_key();
        let (px, py) = self.player.tile();
        let plot = self.plot.as_mut().unwrap();
        for p in self.people.list.iter_mut() {
            let s = p.slot;
            if plot.m.slot8(HOSTILE_FLAG, s) == 0 {
                continue;
            }
            let (cx, cy) = p.centre();
            let seen = p.here(b, f) && (cx - px).abs() <= SCREEN.0 && (cy - py).abs() <= SCREEN.1;
            if seen && !p.gone {
                continue;
            }
            plot.m.set_slot8(HOSTILE_FLAG, s, 0);
            let (x, y) = (
                plot.m.slot16(SAVED_X, s) as i16 as i64,
                plot.m.slot16(SAVED_Y, s) as i16 as i64,
            );
            p.x = x;
            p.y = y;
            p.home = (x, y);
            p.state = plot.m.slot8(SAVED_STATE, s) as i16;
            p.kind = plot.m.slot8(SAVED_KIND, s);
            p.dir = plot.m.slot8(SAVED_FACING, s) & 3;
            plot.m.set_slot16(adf::X, s, x as u16);
            plot.m.set_slot16(adf::Y, s, y as u16);
            plot.m.set_slot8(adf::STATE, s, p.state as u8);
            plot.m.set_slot8(adf::KIND, s, p.kind);
        }
    }

    /// Dead people with a respawn count (`$1AB6`, every 4th pass): a
    /// negative count (`$82`..) counts up and at `$85` the person is back
    /// with 4 hit points; a positive one (4 after a death, `$4360`)
    /// counts down to 0, after which the temple skeletons may return.
    fn skeleton_respawn_timer(&mut self) {
        let update = self.play_ticks / crate::game::UPDATE_TICKS;
        if update % 4 != 0 {
            return;
        }
        let Some(plot) = self.plot.as_mut() else {
            return;
        };
        for s in 0..tol_amiga::objects::OBJECT_SLOTS {
            if plot.m.slot8(adf::ALIVE, s) != 0 {
                continue;
            }
            let r = plot.m.slot8(adf::RESPAWN, s);
            if r == 0 {
                continue;
            }
            if r & 0x80 != 0 {
                let r = r.wrapping_add(1);
                if r == 0x85 {
                    plot.m.set_slot8(adf::ALIVE, s, 4);
                    plot.m.set_slot8(adf::RESPAWN, s, 0);
                } else {
                    plot.m.set_slot8(adf::RESPAWN, s, r);
                }
            } else {
                plot.m.set_slot8(adf::RESPAWN, s, r - 1);
            }
        }
        for p in self.people.list.iter_mut() {
            p.gone = plot.m.slot8(adf::ALIVE, p.slot) == 0;
        }
    }

    /// The temple skeletons (`$12EC`, every pass while the player is in
    /// building `$2E`): each dead skeleton (slots `$3D`..`$3F`) whose
    /// respawn count is 0 may be placed on a random spot of the view
    /// (x view + 0..20, y view + 0..14) on the player's floor, if
    /// `(rand >> 6) & $7F >= $32`, the spot is inside the temple and
    /// nobody stands within 3 tiles. It comes back a few passes later
    /// (respawn count `$82`).
    fn temple_skeletons(&mut self) {
        let (b, f) = self.view_key();
        if b != TEMPLE || self.plot.is_none() {
            return;
        }
        let (px, py) = self.player.tile();
        let (vx, vy) = (px - 11, py - 6);
        for s in SKELETONS {
            let plot = self.plot.as_ref().unwrap();
            if plot.m.slot8(adf::ALIVE, s) != 0 || plot.m.slot8(adf::RESPAWN, s) != 0 {
                continue;
            }
            let r = self.combat.rng.next();
            if (r >> 6) & 0x7F < 0x32 {
                continue;
            }
            let mut x = 0;
            for _ in 0..64 {
                x = (self.combat.rng.next() >> 3) & 0x1F;
                if x <= 0x14 {
                    break;
                }
            }
            let mut y = 0;
            for _ in 0..64 {
                y = (self.combat.rng.next() >> 2) & 0x1F;
                if y <= 0x0E {
                    break;
                }
            }
            let (x, y) = (vx + x as i64, vy + y as i64);
            // The body's centre is one tile right and down.
            let (cx, cy) = (x + 1, y + 1);
            let inside_temple = self
                .world
                .placement_at(cx, cy)
                .is_some_and(|i| self.world.placements.list[i].slot == TEMPLE as usize);
            if !inside_temple || self.state.inside.is_none() {
                continue;
            }
            let ins = self.state.inside;
            let open = (-1..=1).all(|dy| {
                (-1..=1).all(|dx| {
                    tol_amiga::maps::Attr::from_value(self.world.attr(cx + dx, cy + dy, ins))
                        == tol_amiga::maps::Attr::Open
                })
            });
            if !open {
                continue;
            }
            if (px - cx).abs() <= 3 && (py - cy).abs() <= 3 {
                continue;
            }
            let busy = self.people.list.iter().any(|p| {
                let (ox, oy) = p.centre();
                !p.gone && p.here(b, f) && (ox - cx).abs() <= 3 && (oy - cy).abs() <= 3
            });
            if busy {
                continue;
            }
            let plot = self.plot.as_mut().unwrap();
            plot.m.set_slot16(adf::X, s, x as u16);
            plot.m.set_slot16(adf::Y, s, y as u16);
            plot.m.set_slot8(adf::FLOOR, s, f as u8);
            plot.m.set_slot8(adf::RESPAWN, s, 0x82);
            plot.m.set_slot8(adf::STATE, s, 2);
            if let Some(i) = self.people.by_slot(s) {
                let p = &mut self.people.list[i];
                p.x = x;
                p.y = y;
                p.home = (x, y);
                p.layer = f;
                p.building = b;
                p.state = 2;
            }
            self.sound(0x19);
        }
    }
}

impl Game {
    /// Writes the live game into the story memory.
    pub(crate) fn plot_sync_in(&mut self) {
        let (b, f) = self.view_key();
        let (px, py) = self.player.tile();
        let Some(plot) = self.plot.as_mut() else {
            return;
        };
        let m = &mut plot.m;
        for p in &self.people.list {
            m.set_slot16(adf::X, p.slot, p.x as u16);
            m.set_slot16(adf::Y, p.slot, p.y as u16);
            m.set_slot8(adf::FLOOR, p.slot, p.layer as u8);
            m.set_slot8(adf::BUILDING, p.slot, p.building as u8);
            if p.gone {
                m.set_slot8(adf::ALIVE, p.slot, 0);
            }
            let (cx, cy) = p.centre();
            let seen = p.here(b, f) && (cx - px).abs() <= SCREEN.0 && (cy - py).abs() <= SCREEN.1;
            m.set_slot8(adf::ON_SCREEN, p.slot, if seen { 0 } else { 0xFF });
        }
        for (i, s) in self.items.slots.iter().enumerate() {
            write_item(m, i, s.ty, s.x, s.y, s.layer, s.building, s.owner);
        }
        let held = self.items.held();
        for k in 0..crate::items::PACK_SIZE + 2 {
            m.set_slot16(adf::PACK, k, held.get(k).map_or(0, |&t| t as u16));
        }
        m.set_var16(adf::PACK_COUNT, held.len() as u16);
        m.set_var16(adf::GOLD, self.items.gold);
        m.set_var16(adf::FOOD, self.items.food);
        m.set_var16(adf::HEALTH, self.combat.health().max(0) as u16);
        let sc = m.story.var(adf::SCORE);
        for (k, d) in score_digits(self.combat.score).iter().enumerate() {
            m.w8(sc + k as u32, *d);
        }
        m.set_var16(adf::VIEW_X, (px - 11) as u16);
        m.set_var16(adf::VIEW_Y, (py - 6) as u16);
        m.set_var16(adf::PLAYER_FLOOR, f as u16);
        m.set_var16(adf::PLAYER_BUILDING, b as u16);
        let hr = m.story.var(adf::HOUR);
        m.w8(hr, self.combat.hour() as u8);
    }

    /// Reads the story memory back into the live game.
    /// `before`: item owners and x before a script that can kill (their
    /// belongings dropped at death then lie on the map); empty otherwise.
    pub(crate) fn plot_sync_out(&mut self, before: &[(i16, i16)]) {
        let Some(plot) = self.plot.as_ref() else {
            return;
        };
        let m = &plot.m;
        for p in self.people.list.iter_mut() {
            p.gone = m.slot8(adf::ALIVE, p.slot) == 0;
            let (x, y) = (
                m.slot16(adf::X, p.slot) as i16 as i64,
                m.slot16(adf::Y, p.slot) as i16 as i64,
            );
            if (x, y) != (p.x, p.y) {
                p.x = x;
                p.y = y;
                p.home = (x, y);
            }
            p.layer = m.slot8(adf::FLOOR, p.slot) as i8 as i16;
            p.building = m.slot8(adf::BUILDING, p.slot) as i8 as i16;
            p.kind = m.slot8(adf::KIND, p.slot);
        }
        let n = self.items.slots.len();
        for (i, s) in self.items.slots.iter_mut().enumerate() {
            s.ty = m.slot16(adf::ITEM_TYPE, i) as u8;
            s.x = m.slot16(adf::ITEM_X, i) as i16;
            s.y = m.slot16(adf::ITEM_Y, i) as i16;
            s.layer = m.slot16(adf::ITEM_FLOOR, i) as i16;
            s.building = m.slot16(adf::ITEM_BUILDING, i) as i16;
            // Owner words are -1 or 0..0xFF; anything else is a stray
            // byte write (action 7 at `$B0A6` writes into the wrong
            // array) and is ignored.
            let w = m.slot16(adf::ITEM_OWNER, i);
            if w == 0xFFFF || w <= 0xFF {
                s.owner = w as i16;
            }
            // A person's belongings dropped at their death lie on the map.
            if s.owner == OWNER_POOL && s.x >= 0 && before.get(i).is_some_and(|b| b.0 != s.owner) {
                s.owner = OWNER_MAP;
            }
        }
        // The pack, in the game's order.
        let count = (m.var16(adf::PACK_COUNT) as usize).min(crate::items::PACK_SIZE + 2);
        let types: Vec<u8> = (0..count).map(|k| m.slot16(adf::PACK, k) as u8).collect();
        let mut pack = Vec::new();
        for t in types {
            let old = self.items.pack.iter().copied().find(|&s| {
                !pack.contains(&s) && crate::items::base_type(self.items.slots[s].ty) == t
            });
            let any = (0..n).find(|&s| {
                !pack.contains(&s)
                    && self.items.slots[s].owner == OWNER_PLAYER
                    && self.items.slots[s].ty == t
            });
            // A script that only adds to the pack list (`$AF56`, the
            // White Key of action 7) gets the first item of that type.
            let spare = || {
                (0..n).find(|&s| {
                    !pack.contains(&s)
                        && crate::items::base_type(self.items.slots[s].ty) == t
                        && self.items.slots[s].owner != OWNER_PLAYER
                })
            };
            if let Some(s) = old.or(any).or_else(spare) {
                self.items.slots[s].owner = OWNER_PLAYER;
                self.items.slots[s].x = -1;
                pack.push(s);
            }
        }
        for s in self.items.pack.clone() {
            if !pack.contains(&s) && self.items.slots[s].owner == OWNER_PLAYER {
                // Used up or handed over by the script.
                self.items.remove(s);
            }
        }
        self.items.pack = pack;
        if !self.items.has(crate::items::BOOTS) {
            self.items.boots = false;
        }
        self.items.gold = m.var16(adf::GOLD);
        self.items.food = m.var16(adf::FOOD);
        let h = m.var16(adf::HEALTH) as i16 as i32;
        if h != self.combat.health() {
            self.combat
                .set_health(h.clamp(1, crate::combat::MAX_HEALTH));
        }
        let sc = m.story.var(adf::SCORE);
        let digits: String = (0..6).map(|k| m.r8(sc + k) as char).collect();
        if let Ok(s) = digits.trim().parse::<u32>() {
            self.combat.score = s.min(999_999);
        }
    }

    /// Runs a piece of the game's story code: sync in, run, sync out,
    /// then carry out what it asked for. Returns the outcome.
    pub(crate) fn plot_run(&mut self, f: impl FnOnce(&mut Machine) -> Outcome) -> Option<Outcome> {
        self.plot_run_with(true, f)
    }

    fn plot_run_with(
        &mut self,
        drops: bool,
        f: impl FnOnce(&mut Machine) -> Outcome,
    ) -> Option<Outcome> {
        self.plot.as_ref()?;
        self.plot_sync_in();
        let before: Vec<(i16, i16)> = if drops {
            self.items.slots.iter().map(|s| (s.owner, s.x)).collect()
        } else {
            Vec::new()
        };
        let out = f(&mut self.plot.as_mut()?.m);
        if let Some(e) = &out.error {
            eprintln!("tol: story code stopped: {e}");
        }
        self.plot_sync_out(&before);
        self.plot_apply(&out);
        Some(out)
    }

    pub(crate) fn plot_apply(&mut self, out: &Outcome) {
        for k in &out.learned {
            if !self.people.keywords.contains(k) {
                self.people.keywords.push(k.clone());
            }
        }
        for k in &out.forgot {
            self.people.keywords.retain(|x| x != k);
        }
        if !out.messages.is_empty() {
            self.state.say(out.messages.join(" "));
        }
        let mut map_changed = false;
        for &(o, v) in &out.map_edits {
            if self.world.edit_map(o, v) {
                map_changed = true;
            }
        }
        if map_changed {
            self.sound(crate::audio::sfx::DOOR);
            if out.messages.is_empty() {
                self.state.say("Click! A hidden passage opens.");
            }
        }
        if let Some(a) = out.teleport {
            self.state.area = Some(a as u8);
        }
        self.plot_flags();
    }

    /// The main loop's checks (`$5802`): captured, or the game is won.
    pub(crate) fn plot_flags(&mut self) {
        let Some(plot) = self.plot.as_mut() else {
            return;
        };
        let s = plot.m.story.clone();
        let cap = plot.m.r16(s.capture);
        if cap != 0 {
            plot.m.w16(s.capture, 0);
            let first = plot.m.message(s.capture_text[0]).unwrap_or_default();
            let (second, health) = if cap == DAZED_AREA {
                (plot.m.message(s.capture_text[1]), None)
            } else {
                (plot.m.message(s.capture_text[2]), Some(JAIL_HEALTH))
            };
            let text = format!(
                "{} {}",
                first.replace(" .", "."),
                second.unwrap_or_default()
            );
            if let Some(h) = health {
                self.combat.set_health(h);
            }
            self.state.dialogue = Some((text.trim().to_string(), 400));
            self.state.area = Some(cap as u8);
        }
        if !plot.won && plot.m.r16(s.victory) != 0 {
            plot.won = true;
            self.start_ending();
        }
    }

    /// The story memory of a loaded game. Saves from before it start
    /// from a new game's memory with their greeted people, accepted quest
    /// and unlocked offers carried over.
    pub(crate) fn restore_plot(&mut self, g: &crate::save::SaveGame) {
        let Some(plot) = self.plot.as_mut() else {
            return;
        };
        for off in plot.map_edits().into_iter().map(|e| e.0) {
            let v = plot.fresh_map_byte(off);
            self.world.edit_map(off, v);
        }
        if let Err(e) = plot.load_text(&g.story.0, &g.story.1) {
            eprintln!("tol: saved story state ignored: {e}");
            let _ = plot.load_text("", "");
        }
        for (off, v) in plot.map_edits() {
            self.world.edit_map(off, v);
        }
        let old = g.story.0.is_empty() && g.story.1.is_empty();
        if old {
            for f in &g.flags {
                match f.split_once(':') {
                    Some(("greeted", n)) => {
                        if let Ok(n) = n.parse() {
                            plot.set_greeted(n);
                        }
                    }
                    Some(("unlocked", _)) => {
                        let _ = plot.m.run_action(8);
                    }
                    _ if f == "quest" => plot.m.set_var16(adf::QUEST, 1),
                    _ => {}
                }
            }
            // People positions and items come from the save itself.
            self.plot_sync_in();
            return;
        }
        // Items are in the save too; people come from the story memory.
        let before: Vec<(i16, i16)> = self.items.slots.iter().map(|s| (s.owner, s.x)).collect();
        let items = self.items.clone();
        self.plot_sync_out(&before);
        self.items = items;
    }

    /// Conversation action `n`.
    pub(crate) fn plot_action(&mut self, n: u16) {
        self.plot_run(|m| m.run_action(n));
    }

    /// Item `slot` was given to `to`: the game's gift handler, if the
    /// gift matters to the story.
    pub(crate) fn plot_gift(&mut self, ty: u8, to: usize) -> bool {
        let Some(h) = self.plot.as_ref().and_then(|p| p.m.gift(ty, to)) else {
            return false;
        };
        let mut d = [0u32; 8];
        d[0] = ty as u32;
        d[1] = to as u32;
        self.plot_run(|m| m.run(h, d, &[])).is_some()
    }

    /// The story part of taking item type `ty`.
    pub(crate) fn plot_take(&mut self, ty: u8) {
        self.plot_run(|m| m.run_take(ty));
    }

    /// Using the Holy Water or the Sphere: the game's handler. Returns
    /// whether the story handled it.
    pub(crate) fn plot_use(&mut self, ty: u8) -> bool {
        let Some(h) = self
            .plot
            .as_ref()
            .and_then(|p| p.m.story.uses.iter().find(|u| u.0 == ty).map(|u| u.1))
        else {
            return false;
        };
        let alive_before: Vec<bool> = self.people.list.iter().map(|p| !p.gone).collect();
        let out = self.plot_run(|m| m.run(h, [0; 8], &[]));
        let killed = self
            .people
            .list
            .iter()
            .zip(alive_before)
            .any(|(p, was)| was && p.gone);
        if out.is_some_and(|o| o.messages.is_empty()) && !killed {
            self.state.say("Nothing happens.");
        }
        true
    }

    /// The player strikes person `slot` (`$427E`).
    pub(crate) fn plot_hit(&mut self, slot: usize) -> bool {
        self.plot_run(|m| m.run_hit(slot)).is_some()
    }

    /// Person `slot` is killed (by the Brown Scroll, say).
    pub(crate) fn plot_kill(&mut self, slot: usize) {
        self.plot_run(|m| m.run_kill(slot));
    }

    /// Leaving a building (`$7AAC`).
    pub(crate) fn plot_exit(&mut self) {
        let Some(e) = self.plot.as_ref().map(|p| p.m.story.exit) else {
            return;
        };
        self.plot_run(|m| m.run(e, [0; 8], &[]));
    }

    /// People fighting the player within view.
    pub(crate) fn foes_in_view(&self) -> Vec<usize> {
        let Some(plot) = self.plot.as_ref() else {
            return Vec::new();
        };
        let (b, f) = self.view_key();
        let (px, py) = self.player.tile();
        self.people
            .list
            .iter()
            .filter(|p| {
                let (cx, cy) = p.centre();
                p.here(b, f)
                    && plot.fighting(p.slot)
                    && (cx - px).abs() <= SCREEN.0
                    && (cy - py).abs() <= SCREEN.1
            })
            .map(|p| p.slot)
            .collect()
    }

    /// A new game hour: at midnight people forget their greetings and
    /// grudges (`$267E`); every hour the spy check runs (`$2770`).
    pub(crate) fn plot_hour(&mut self) {
        let h = self.combat.hour() as u8;
        let Some(plot) = self.plot.as_mut() else {
            return;
        };
        if plot.hour == Some(h) {
            return;
        }
        let first = plot.hour.is_none();
        plot.hour = Some(h);
        if h == 0 && !first {
            for s in 0..tol_amiga::objects::OBJECT_SLOTS {
                plot.m.set_slot8(adf::GREETED, s, 0);
                plot.m.set_slot8(adf::ANGRY, s, 0);
            }
        }
        let e = plot.m.story.night;
        self.plot_run_with(false, |m| m.run(e, [0; 8], &[]));
    }

    /// Fighting people: turn hostile on sight, chase, strike; guards
    /// drag the player off instead (`$8F40`, `$364A`).
    pub(crate) fn plot_tick(&mut self) {
        if self.plot.is_none() || self.combat.dead.is_some() {
            return;
        }
        self.plot_hour();
        if self.amiga_update() {
            self.restore_offscreen_fighters();
            self.skeleton_respawn_timer();
            self.temple_skeletons();
        }
        let (b, f) = self.view_key();
        let (px, py) = self.player.tile();
        let tick = self.play_ticks;
        let mut capture = None;
        let mut blows = 0;
        let world = &self.world;
        let state = &self.state;
        let plot = self.plot.as_mut().unwrap();
        for p in self.people.list.iter_mut() {
            if p.gone || !p.here(b, f) {
                continue;
            }
            let (cx, cy) = p.centre();
            let seen = (cx - px).abs() <= SCREEN.0 && (cy - py).abs() <= SCREEN.1;
            if !seen {
                continue;
            }
            if !plot.fighting(p.slot) && plot.hostile_on_sight(p.slot) {
                plot.m.set_slot8(adf::STATE, p.slot, 1);
            }
            if !plot.fighting(p.slot) {
                continue;
            }
            let (dx, dy) = ((px - cx).signum(), (py - cy).signum());
            let near = (px - cx).abs() <= 2 && (py - cy).abs() <= 2;
            if near {
                if tick % STRIKE_TICKS == 0 {
                    if plot.m.story.guards.contains(&(p.slot as u8)) {
                        capture = Some(plot.m.story.guard_area);
                    } else {
                        blows += 1;
                    }
                }
            } else if tick % CHASE_TICKS == 0 {
                let open = |x: i64, y: i64| {
                    (0..3).all(|ddy| {
                        (0..3).all(|ddx| {
                            tol_amiga::maps::Attr::from_value(world.attr_view(
                                x + ddx,
                                y + ddy,
                                state.inside,
                                state.dungeon.is_some(),
                            )) == tol_amiga::maps::Attr::Open
                        })
                    })
                };
                if dx != 0 && open(p.x + dx, p.y) {
                    p.x += dx;
                } else if dy != 0 && open(p.x, p.y + dy) {
                    p.y += dy;
                }
                p.dir = match (dx, dy) {
                    (_, 1) if dx == 0 => 0,
                    (_, -1) if dx == 0 => 1,
                    (1, _) => 3,
                    _ => 2,
                };
            }
        }
        if let Some(a) = capture {
            let c = plot.m.story.capture;
            plot.m.w16(c, a);
            self.plot_flags();
        } else if blows > 0 {
            let ev = self.combat.hazard(BLOW * blows);
            self.combat_events(ev);
        }
    }
}

/// The game hour recorded in a saved story memory (`offset:hex` runs),
/// for saves from before the clock was saved directly. The WHDLoad
/// build keeps the hour at `$112E2`, the ADF build at `$11244`; a save
/// only lists bytes that differ from a new game (hour 6).
pub(crate) fn saved_hour(story: &str) -> Option<u8> {
    const HOURS: [usize; 2] = [0x112E2, 0x11244];
    let mut hour = None;
    for run in story.split(',').map(str::trim).filter(|r| !r.is_empty()) {
        let Some((o, hex)) = run.split_once(':') else {
            continue;
        };
        let Ok(o) = usize::from_str_radix(o, 16) else {
            continue;
        };
        for &h in &HOURS {
            if h >= o && (h - o) * 2 + 2 <= hex.len() {
                if let Ok(v) = u8::from_str_radix(&hex[(h - o) * 2..(h - o) * 2 + 2], 16) {
                    hour = Some(v % 16);
                }
            }
        }
    }
    hour.or(Some(crate::combat::START_HOUR as u8))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diffs_round_trip() {
        let a = vec![0u8; 64];
        let mut b = a.clone();
        b[3] = 7;
        b[4] = 8;
        b[40] = 1;
        let t = diff(&a, &b);
        assert_eq!(t, "3:0708,28:01");
        let mut c = a.clone();
        patch(&mut c, &t).unwrap();
        assert_eq!(c, b);
        assert!(patch(&mut c, "3f:0102").is_err());
        assert_eq!(diff(&a, &a), "");
    }

    #[test]
    fn score_has_six_digits() {
        assert_eq!(&score_digits(1234), b"001234");
        assert_eq!(&score_digits(5_000_000), b"999999");
    }

    /// The whole main quest, start to finish, on the player's own game
    /// (`TOL_AMIGA`): every step is the game's own script.
    #[test]
    fn main_quest_with_amiga_files() {
        use crate::menu::{Pick, Say};
        use crate::world::{Inside, Overworld};
        use tol_amiga::story as st;
        let Some(path) = std::env::var_os("TOL_AMIGA") else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let src = tol_amiga::source::AmigaSource::open(std::path::Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let mut g = Game::new(
            world,
            &crate::Args::default(),
            crate::settings::Settings::default(),
        );
        g.saves = None;
        g.settings_path = None;
        assert!(g.plot.is_some(), "story memory set up");
        // Stand next to a person (below them) in their building.
        fn visit(g: &mut Game, slot: usize) {
            let i = g.people.by_slot(slot).expect("person placed");
            let p = g.people.list[i];
            assert!(!p.gone, "{slot:#x} is there");
            g.player.x = (p.x + 1) * 8 + 4;
            g.player.y = (p.y + 4) * 8 + 4;
            g.state.dungeon = None;
            g.state.inside = if p.building < 0 {
                None
            } else {
                let k = g
                    .world
                    .placements
                    .list
                    .iter()
                    .position(|q| q.slot as i16 == p.building)
                    .expect("building");
                Some(Inside {
                    placement: k,
                    layer: (p.layer ^ 3) as usize,
                })
            };
            g.menu.close();
        }
        fn quest(g: &Game) -> u16 {
            g.plot.as_ref().unwrap().m.var16(adf::QUEST)
        }
        fn item(g: &Game, ty: u8) -> usize {
            g.items.slots.iter().position(|s| s.ty == ty).expect("item")
        }
        fn take(g: &mut Game, ty: u8) {
            let s = item(g, ty);
            let it = g.items.slots[s];
            assert!(it.on_ground(), "{ty:#x} lies on the ground: {it:?}");
            g.do_pick(Pick::Take, s);
            assert!(g.items.has(ty), "took {ty:#x}");
        }
        fn give(g: &mut Game, ty: u8, to: usize) -> String {
            visit(g, to);
            let s = item(g, ty);
            g.do_pick(Pick::GiveTo(s), to);
            assert!(!g.items.has(ty), "gave {ty:#x}");
            g.state.message.clone().map(|m| m.0).unwrap_or_default()
        }
        fn ask(g: &mut Game, slot: usize, keyword: &str) {
            visit(g, slot);
            if !g.people.keywords.iter().any(|k| k == keyword) {
                g.people.keywords.push(keyword.into());
            }
            let i = g
                .people
                .topics(g.mem(), slot)
                .iter()
                .position(|k| k == keyword);
            let i = i.unwrap_or_else(|| panic!("{slot:#x} knows about {keyword}"));
            g.do_say(slot, Say::Ask(i));
        }
        // 1. The Prior's task.
        visit(&mut g, 8);
        g.do_pick(Pick::Talk, 8);
        g.do_say(8, Say::Yes);
        assert_eq!(quest(&g), 1, "the quest is accepted");
        g.plot_exit();
        assert_eq!(quest(&g), 2, "leaving the abbey starts it");
        // 2. The urn from the orc chieftain, back to the Prior.
        let gold = g.items.gold;
        g.plot_kill(0x33);
        take(&mut g, st::URN);
        let said = give(&mut g, st::URN, 8);
        assert!(g.items.gold > gold, "the Prior pays: {said}");
        assert_eq!(g.plot.as_ref().unwrap().lock(0), None, "the castle is open");
        // 3. The Regent's request, the Tablet from Ganestor.
        visit(&mut g, 0);
        g.do_pick(Pick::Talk, 0);
        g.do_say(0, Say::Yes);
        take(&mut g, st::TABLET);
        let said = give(&mut g, st::TABLET, 0);
        assert!(!said.is_empty());
        // 4. The Black Asp's confession, to the Warden.
        ask(&mut g, 0x35, "High King");
        assert!(g.items.has(st::CONFESSION), "the Asp confesses");
        give(&mut g, st::CONFESSION, 0x24);
        assert!(g.people.keywords.iter().any(|k| k == "Spying"));
        // 5. The spy, followed at night.
        g.combat.clock = crate::combat::HOUR_TICKS * 8;
        g.plot_tick();
        ask(&mut g, 0x22, "Spying");
        assert!(
            g.plot.as_ref().unwrap().hostile_on_sight(0x22),
            "the spy is unmasked"
        );
        g.plot_tick();
        assert!(g.plot.as_ref().unwrap().fighting(0x22), "the spy fights");
        g.plot_kill(0x22);
        take(&mut g, st::NOTE);
        give(&mut g, st::NOTE, 0x24);
        let guards = g.people.by_slot(0x3A).map(|i| g.people.list[i].gone);
        assert_eq!(guards, Some(false), "the prison guards appear");
        // 6. The Green Key opens the prison; the Prince sends you on.
        g.plot_kill(0x3A);
        take(&mut g, 0x1B);
        visit(&mut g, 0x3C);
        g.do_pick(Pick::Talk, 0x3C);
        // 7. Holy Water for the Lyche; the Archmage's White Key.
        g.items.gold = 500;
        visit(&mut g, 0x2B);
        g.do_say(0x2B, Say::Buy);
        assert!(g.items.has(st::HOLY_WATER), "bought holy water");
        visit(&mut g, 0x34);
        let hw = item(&g, st::HOLY_WATER);
        g.do_pick(Pick::Use, hw);
        assert!(
            g.people.list[g.people.by_slot(0x34).unwrap()].gone,
            "the Lyche is destroyed"
        );
        visit(&mut g, 16);
        g.do_pick(Pick::Talk, 16);
        assert!(
            g.items.has(crate::items::WHITE_KEY),
            "the Archmage gives the key"
        );
        // 8. The Grey Abbot and the Medallion.
        g.plot_kill(0x37);
        take(&mut g, 0x28);
        if !g.items.has(st::SPHERE) {
            assert!(g.items.receive(st::SPHERE));
        }
        visit(&mut g, 0x36);
        let sp = item(&g, st::SPHERE);
        g.do_pick(Pick::Use, sp);
        assert!(
            g.people.list[g.people.by_slot(0x36).unwrap()].gone,
            "the Abbot falls"
        );
        take(&mut g, st::MEDALLION);
        assert!(g.ending.is_some(), "victory");
        assert_eq!(g.place(), crate::audio::Place::Ending(0));
        // Saves keep the story.
        g.plot_sync_in();
        let saved = g.snapshot();
        assert!(!saved.story.0.is_empty());
        let mut h = Game::new(
            Overworld::load(&src).unwrap(),
            &crate::Args::default(),
            crate::settings::Settings::default(),
        );
        h.restore(&saved);
        assert_eq!(quest(&h), quest(&g));
        assert!(h.people.list[h.people.by_slot(0x36).unwrap()].gone);
        assert!(h.plot.as_ref().unwrap().won);
    }

    /// The optional side quests, each end to end on the player's own
    /// game (`TOL_AMIGA`), checked against the game's own data and plot
    /// code: the woodsman's dagger, the bootmaker, the axe seller, Prior
    /// Kane's holy water, the ring bearer and the green scroll.
    #[test]
    fn journal_records_talk_with_amiga_files() {
        use crate::menu::Pick;
        use crate::world::{Inside, Overworld};
        let Some(path) = std::env::var_os("TOL_AMIGA") else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let src = tol_amiga::source::AmigaSource::open(std::path::Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let mut g = Game::new(
            world,
            &crate::Args::default(),
            crate::settings::Settings::default(),
        );
        g.saves = None;
        g.settings_path = None;
        let slot = 8;
        let i = g.people.by_slot(slot).expect("Prior placed");
        let p = g.people.list[i];
        g.player.x = (p.x + 1) * 8 + 4;
        g.player.y = (p.y + 4) * 8 + 4;
        g.state.dungeon = None;
        if p.building >= 0 {
            let k = g
                .world
                .placements
                .list
                .iter()
                .position(|q| q.slot as i16 == p.building)
                .expect("building");
            g.state.inside = Some(Inside {
                placement: k,
                layer: p.layer.max(0) as usize,
            });
        }
        g.do_pick(Pick::Talk, slot);
        assert!(
            !g.journal_clues.is_empty(),
            "talking to the Prior records a clue: {:?}",
            g.journal_clues
        );
        let snap = g.snapshot();
        assert_eq!(snap.journal_clues, g.journal_clues);
        let text = snap.to_text();
        let back = crate::save::SaveGame::from_text(&text).unwrap();
        g.journal_clues.clear();
        g.restore(&back);
        assert_eq!(g.journal_clues, back.journal_clues);
        assert!(!g.journal_clues.is_empty());
    }

    #[test]
    fn side_quests_with_amiga_files() {
        use crate::menu::{Page, Pick, Say};
        use crate::world::{Inside, Overworld};
        let Some(path) = std::env::var_os("TOL_AMIGA") else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let src = tol_amiga::source::AmigaSource::open(std::path::Path::new(&path)).unwrap();
        fn fresh(src: &tol_amiga::source::AmigaSource) -> Game {
            let world = Overworld::load(src).unwrap();
            let mut g = Game::new(
                world,
                &crate::Args::default(),
                crate::settings::Settings::default(),
            );
            g.saves = None;
            g.settings_path = None;
            g.show_title();
            g.new_game(1);
            g.menu.close();
            g
        }
        fn visit(g: &mut Game, slot: usize) {
            let i = g.people.by_slot(slot).expect("person placed");
            let p = g.people.list[i];
            g.player.x = (p.x + 1) * 8 + 4;
            g.player.y = (p.y + 4) * 8 + 4;
            g.state.dungeon = None;
            g.state.inside = if p.building < 0 {
                None
            } else {
                let k = g
                    .world
                    .placements
                    .list
                    .iter()
                    .position(|q| q.slot as i16 == p.building)
                    .expect("building");
                Some(Inside {
                    placement: k,
                    layer: (p.layer ^ 3) as usize,
                })
            };
            g.menu.close();
        }
        fn stand_by_item(g: &mut Game, s: usize) {
            let it = g.items.slots[s];
            assert!(it.on_ground(), "item {s} lies on the ground: {it:?}");
            g.state.dungeon = None;
            g.state.inside = if it.building < 0 {
                None
            } else {
                let k = g
                    .world
                    .placements
                    .list
                    .iter()
                    .position(|q| q.slot as i16 == it.building)
                    .expect("building");
                Some(Inside {
                    placement: k,
                    layer: (it.layer ^ 3) as usize,
                })
            };
            g.player.x = it.x as i64 * 8 + 4;
            g.player.y = (it.y as i64 + 1) * 8 + 4;
            g.menu.close();
        }
        fn pack_slot(g: &Game, ty: u8) -> usize {
            g.items
                .pack
                .iter()
                .copied()
                .find(|&s| g.items.slots[s].ty == ty)
                .expect("in the pack")
        }

        // 1. The woodsman's house: the dagger lies there; take it.
        let mut g = fresh(&src);
        let dagger = g.items.slots.iter().position(|s| s.ty == 6).unwrap();
        assert_eq!(
            g.items.slots[dagger].building, 40,
            "the dagger is in the woodsman's house"
        );
        stand_by_item(&mut g, dagger);
        g.do_pick(Pick::Take, dagger);
        assert!(g.items.has(6), "took the dagger");

        // 2. The bootmaker: asks a question; yes unlocks the boots offer
        //    (action 8), 77 gold; wearing them doubles the walking speed.
        let mut g = fresh(&src);
        g.items.gold = 200;
        visit(&mut g, 19);
        g.do_pick(Pick::Talk, 19);
        assert!(
            g.people.offer(g.mem(), 19).is_none(),
            "no offer before the answer"
        );
        g.do_say(19, Say::Yes);
        let offer = g
            .people
            .offer(g.mem(), 19)
            .expect("boots offered after yes");
        assert_eq!((offer.item, offer.price), (22, 77));
        g.menu.close();
        g.do_say(19, Say::Buy);
        assert!(g.items.has(22), "bought the boots");
        assert_eq!(g.items.gold, 200 - 77);
        let boots = pack_slot(&g, 22);
        g.do_pick(Pick::Use, boots);
        assert!(g.items.boots, "the boots are worn");

        // 3. The axe seller: 95 gold for the magic axe.
        let mut g = fresh(&src);
        g.items.gold = 200;
        visit(&mut g, 47);
        let offer = g.people.offer(g.mem(), 47).expect("axe offered");
        assert_eq!((offer.item, offer.price), (14, 95));
        g.do_say(47, Say::Buy);
        assert!(g.items.has(14), "bought the axe");
        assert_eq!(g.items.gold, 200 - 95);
        // Too little gold: refused.
        let mut g = fresh(&src);
        g.items.gold = 10;
        visit(&mut g, 47);
        g.do_say(47, Say::Buy);
        assert!(
            !g.items.has(14) && g.items.gold == 10,
            "cannot afford the axe"
        );

        // 4. Prior Kane's holy water: 25 gold.
        let mut g = fresh(&src);
        g.items.gold = 100;
        visit(&mut g, 43);
        let offer = g.people.offer(g.mem(), 43).expect("holy water offered");
        assert_eq!((offer.item, offer.price), (25, 25));
        g.do_say(43, Say::Buy);
        assert!(g.items.has(25), "bought holy water");
        assert_eq!(g.items.gold, 75);

        // 5. The ring bearer (slot 67) carries the ring; killing them
        //    drops it, and using it is spent.
        let mut g = fresh(&src);
        let ring = g.items.slots.iter().position(|s| s.ty == 28).unwrap();
        assert_eq!(g.items.slots[ring].owner, 67, "the ring bearer has it");
        g.plot_kill(67);
        assert_eq!(g.items.slots[ring].owner, -1, "the ring drops");
        stand_by_item(&mut g, ring);
        g.do_pick(Pick::Take, ring);
        assert!(g.items.has(28), "took the ring");
        let s = pack_slot(&g, 28);
        g.do_pick(Pick::Use, s);
        assert!(!g.items.has(28), "the ring is used up");

        // 6. The green scroll lies in building 14; using it opens travel.
        let mut g = fresh(&src);
        let scroll = g.items.slots.iter().position(|s| s.ty == 3).unwrap();
        assert_eq!(g.items.slots[scroll].building, 14);
        stand_by_item(&mut g, scroll);
        g.do_pick(Pick::Take, scroll);
        assert!(g.items.has(3), "took the green scroll");
        let s = pack_slot(&g, 3);
        g.do_pick(Pick::Use, s);
        assert_eq!(g.menu.top().map(|t| t.page), Some(Page::Travel));
    }
}
