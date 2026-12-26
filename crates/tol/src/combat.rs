//! Monsters, melee, the monster missile, player health and score, with
//! the rules decoded from the Amiga program `AM-GAME` (see
//! `docs/combat.md`; addresses below are its code addresses). Positions
//! are map tiles; a body is 3x3 tiles around its centre tile, like the
//! player's. Runs at 50 ticks per second. Needs no game data: the
//! constants here are small rule tables written down with their source.

use crate::game::Facing;

/// Player health: starts and is capped at 99 (`$5670`).
pub const MAX_HEALTH: i32 = 99;
/// The player is dead at this health or below (`$5888`).
pub const DEAD_AT: i32 = 15;
/// Health is kept in quarter points so Remastered damage (x0.75) stays
/// exact; Classic always moves in whole points.
const Q: i32 = 4;
/// Monster table size (`$12408`..: 8 slots, ids 0x10 + i).
pub const MAX_MONSTERS: usize = 8;
/// ALLDATA cell of the star shown on a struck body (`$53C8`, `$12478`).
pub const STAR_CELL: usize = 94;
/// ALLDATA cells 65-68: remains, then a gravestone (type 16 at `$2DA0`).
pub const DEATH_CELL: usize = 65;
/// Passes per monster death-animation frame: the remains counter
/// (`$12488`) advances every 4th pass (`$16D8`, `$1A70`).
pub const DEATH_FRAME_TICKS: u32 = 4;
/// Ticks (50 Hz frames) per frame of the player's death animation: the
/// death loop (`$5924`) waits one frame (`$BC6`) and advances the
/// remains (`$D02`, cells 65-68) every 8 loops (`$6D14`).
pub const PLAYER_DEATH_FRAME_TICKS: u32 = 8;
/// Ticks of one game hour (`$11247` x `$11246` x 4 = 10 x 256 x 4).
pub const HOUR_TICKS: u64 = 10 * 256 * 4;
/// Hour at the start: a new game runs the clock a quarter hour at a
/// time from 0 until hour 6 (`$56EC`).
pub const START_HOUR: u64 = 6;
/// Monster type of townsfolk (spawn kind 12).
pub const TOWNSFOLK: u8 = 9;
const SLIME: u8 = 5;

/// Spawn kind -> monster type (`$4D6A`).
const KIND_TYPE: [u8; 13] = [18, 18, 19, 19, 20, 18, 4, 20, 4, 5, 5, 11, 9];
/// Spawn kind -> index into the hit-point table (`$4D84`).
const KIND_HP: [usize; 13] = [2, 2, 3, 3, 4, 2, 0, 4, 0, 1, 1, 5, 6];
/// Hit points per character (`$BCB8` -> `$166F9`, `$16700`, `$16707`).
const HP_TABLES: [[u8; 7]; 3] = [
    [4, 2, 1, 2, 2, 4, 3],
    [4, 2, 2, 3, 3, 4, 3],
    [3, 2, 1, 2, 2, 3, 2],
];
/// Per spawn level (`$4DEC` with `$4E12`, `$4E18`, `$4E1E`): highest
/// roll that spawns, cooldown base, monster limit.
const LEVEL_CHANCE: [i32; 5] = [88, 120, 152, 168, 200];
const LEVEL_COOLDOWN: [i32; 5] = [72, 56, 40, 24, 8];
const LEVEL_MAX: [usize; 5] = [2, 2, 3, 4, 4];
/// Score thresholds of the spawn levels (`$4DB2`: "0050", "0200", ...).
const LEVEL_SCORE: [u32; 4] = [50, 200, 900, 2000];
/// Region of each 256x256-tile square, row-major by (y >> 8, x >> 8);
/// -1 = none (`$4E42`).
#[rustfmt::skip]
const REGIONS: [i8; 64] = [
    -1, -1, 10, -1,  6, 15, -1, -1,
    -1, -1,  9, -1, -1, -1, -1, 13,
    -1, -1,  0,  8, -1,  1, -1, -1,
    -1, -1,  2, -1,  3,  4, 14, -1,
    11, -1,  7, -1, -1, -1, -1, -1,
    -1, -1, -1, 12, -1, -1, -1,  5,
    -1, -1, -1, -1, -1, -1, -1, -1,
    -1, -1, -1, -1, -1, -1, -1, -1,
];
/// Townsfolk window per region (`$4E82`, `$4EA2`).
const REGION_MIN: [i32; 16] = [
    1, 112, 160, 160, 64, 21, 32, 48, 128, 192, 208, 208, 176, 255, 208, 208,
];
const REGION_MAX: [i32; 16] = [224, 16, 0, 32, 32, 224, 64, 96, 0, 0, 0, 0, 0, 0, 0, 0];
/// Score per monster type (`$418E`; 16 and more count as tens).
const SCORE: [u8; 31] = [
    0, 0, 0, 0, 4, 3, 0, 0, 0, 0, 0, 2, 0, 3, 3, 0, 0, 0, 4, 3, 4, 0, 0, 0, 0, 5, 4, 4, 0, 0, 16,
];
/// Animation frames per type (`$2D80`).
const FRAMES: [u8; 31] = [
    4, 5, 3, 3, 1, 2, 1, 1, 1, 2, 2, 2, 1, 1, 1, 1, 4, 1, 2, 2, 2, 1, 5, 6, 1, 2, 2, 1, 1, 2, 2,
];
/// First sprite cell per type and direction (down, up, left, right)
/// (`$2DA0`); the numbers are ALLDATA cells.
const SPRITE_BASE: [[u8; 4]; 31] = [
    [1, 5, 13, 9],
    [17; 4],
    [22; 4],
    [25; 4],
    [28, 29, 31, 30],
    [32; 4],
    [34; 4],
    [35; 4],
    [36; 4],
    [37, 43, 41, 39],
    [45, 51, 49, 47],
    [53, 55, 57, 59],
    [61; 4],
    [62; 4],
    [63; 4],
    [64; 4],
    [65; 4],
    [69; 4],
    [70, 72, 74, 76],
    [78, 82, 84, 80],
    [86, 88, 90, 92],
    [142; 4],
    [95; 4],
    [142; 4],
    [103, 104, 106, 105],
    [107, 111, 113, 109],
    [115, 121, 119, 117],
    [123; 4],
    [94; 4],
    [124, 130, 128, 126],
    [133, 135, 139, 137],
];

/// Points for killing a monster type (`$4172`).
pub fn score_points(ty: u8) -> u32 {
    let v = SCORE.get(ty as usize).copied().unwrap_or(0) as u32;
    if v >= 16 {
        (v >> 4) * 10
    } else {
        v
    }
}

/// The game's random generator (`$2D34`): `d3 = d3 * 0x649 + 0x29`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rng(pub u16);

impl Default for Rng {
    /// The seed on disk (`$2D4A`).
    fn default() -> Rng {
        Rng(0xF5A8)
    }
}

impl Rng {
    pub fn next(&mut self) -> u16 {
        self.0 = self.0.wrapping_mul(0x649).wrapping_add(0x29);
        self.0
    }
    fn byte(&mut self) -> i32 {
        (self.next() & 0xFF) as i32
    }
}

/// Monster directions in the game's order (`$12438`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Down = 0,
    Up = 1,
    Left = 2,
    Right = 3,
}

impl Dir {
    fn from_index(i: u16) -> Dir {
        match i & 3 {
            0 => Dir::Down,
            1 => Dir::Up,
            2 => Dir::Left,
            _ => Dir::Right,
        }
    }
    fn delta(self) -> (i64, i64) {
        match self {
            Dir::Down => (0, 1),
            Dir::Up => (0, -1),
            Dir::Left => (-1, 0),
            Dir::Right => (1, 0),
        }
    }
}

/// The rules that differ between Classic and Remastered.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rules {
    /// Multiplies the spawn chance (Remastered 0.6).
    pub spawn_rate: f32,
    /// Multiplies damage to the player (Remastered 0.75).
    pub monster_damage: f32,
    /// Monsters throw missiles (Remastered: no).
    pub missiles: bool,
    /// Outdoor spawn level follows the score (Remastered: no, level 0).
    pub score_ramp: bool,
    /// The first strike at a townsperson only warns.
    pub protect_townsfolk: bool,
    /// Right-facing attacks reach as far as the other directions (the
    /// Amiga code never shifts the probe for "right").
    pub fix_right_reach: bool,
    /// Multiplies damage from the surroundings (Remastered 0.5).
    pub trap_damage: f32,
}

impl Rules {
    #[cfg(test)]
    pub fn classic() -> Rules {
        Rules {
            spawn_rate: 1.0,
            monster_damage: 1.0,
            missiles: true,
            score_ramp: true,
            protect_townsfolk: false,
            fix_right_reach: false,
            trap_damage: 1.0,
        }
    }
}

/// Ground the monsters walk on.
pub trait Ground {
    /// Whether tile (tx, ty) is open ground.
    fn open(&self, tx: i64, ty: i64) -> bool;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Monster {
    /// Centre tile.
    pub x: i64,
    pub y: i64,
    /// Centre tile before the last step (for smooth drawing).
    pub prev: (i64, i64),
    pub kind: u8,
    pub ty: u8,
    pub dir: Dir,
    pub hp: u8,
    pub frame: u8,
    /// Updates left showing the hit star.
    pub flash: u8,
    /// Ticks since death, while the remains show.
    pub dying: Option<u32>,
}

impl Monster {
    fn covers(&self, tx: i64, ty: i64) -> bool {
        (tx - self.x).abs() <= 1 && (ty - self.y).abs() <= 1
    }
    fn alive(&self) -> bool {
        self.dying.is_none() && self.hp > 0
    }
    /// Showing the hit star (`$12478`): drawn in place of the monster
    /// (`$25F6`), for two passes.
    pub fn struck(&self) -> bool {
        self.dying.is_none() && self.flash > 0
    }
    /// The ALLDATA sprite cell to draw.
    pub fn cell(&self) -> usize {
        if let Some(t) = self.dying {
            return DEATH_CELL + ((t / DEATH_FRAME_TICKS) as usize).min(3);
        }
        let t = self.ty as usize;
        let frames = FRAMES.get(t).copied().unwrap_or(1).max(1);
        SPRITE_BASE
            .get(t)
            .map_or(0, |b| b[self.dir as usize] as usize)
            + (self.frame % frames) as usize
    }
}

/// The one missile in flight (`$11D00`..).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Missile {
    pub x: i64,
    pub y: i64,
    pub dir: Dir,
    pub steps: u8,
    pub from_type: u8,
}

/// Item icon drawn for a monster missile (`$1948`-`$1992`). The
/// missile is item slot 24 (`$11B88`), drawn with the other items.
/// A type 18 thrower uses an arrow for the direction it flies: down
/// `$23`, up `$29`, left `$25`, right `$2A`; every other thrower (type
/// 20, townsfolk after a crime, NPC objects) throws the rock `$26`.
pub fn missile_icon(from_type: u8, dir: Dir) -> usize {
    if from_type != 18 {
        return 0x26;
    }
    match dir {
        Dir::Down => 0x23,
        Dir::Up => 0x29,
        Dir::Left => 0x25,
        Dir::Right => 0x2A,
    }
}

/// Longest missile flight in tiles (`$185C`).
const MISSILE_STEPS: u8 = 12;

/// What the per-tick update reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Message(String),
    PlayerHit,
    MonsterHit,
    MonsterKilled(u8),
    /// A killed monster dropped something at this tile (`$41DC`).
    Dropped(i64, i64),
    Died,
}

/// The result of pressing attack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strike {
    /// Nothing in reach: the player swings (or would throw a weapon).
    Swing,
    /// A monster lost a hit point; `true` if it died.
    Hit { slot: usize, killed: bool },
    /// Protect townsfolk: the first strike at a townsperson only warns.
    Warned,
}

/// What the game tells the combat update each tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ctx {
    /// The player's centre tile.
    pub player: (i64, i64),
    pub outdoors: bool,
    /// Whether monsters may spawn here.
    pub spawns: bool,
    /// Inside a town with the Safe towns setting: only townsfolk spawn.
    pub safe_town: bool,
    /// No direction held (regeneration).
    pub still: bool,
    /// Player character 0-2 (monster hit points).
    pub character: usize,
    /// Expanded view size in tiles `(w, h)` when playing in 2x view so
    /// monsters spawn just outside the visible edges and do not pop out
    /// on screen. `None` uses the Amiga original's window bounds.
    pub view_tiles: Option<(i64, i64)>,
}

#[derive(Debug, Clone)]
pub struct Combat {
    pub monsters: [Option<Monster>; MAX_MONSTERS],
    pub missile: Option<Missile>,
    pub rng: Rng,
    /// Spawn cooldown (`$4EC6`).
    pub cooldown: i32,
    health_q: i32,
    pub score: u32,
    /// Frame counter (`$27EC`).
    pub counter: u32,
    /// Ticks of the player's hit star left (`$53C8`).
    pub player_flash: u8,
    /// Coarse square (x >> 8, y >> 8 of the view origin) of a crime
    /// against townsfolk (`$1287F`).
    pub crime: Option<(i64, i64)>,
    /// Ticks played (day clock).
    pub clock: u64,
    /// Ticks since the player died.
    pub dead: Option<u32>,
    /// Protect townsfolk: (slot, ticks left) after a warning.
    warned: Option<(usize, u32)>,
    /// White Scroll (`$4446`): monster updates left frozen.
    pub frozen: u32,
    /// Ring (`$11268`/`$1126A`): updates left in which monsters wander
    /// instead of chasing.
    pub calm: u32,
    pub rules: Rules,
}

impl Combat {
    pub fn new(rules: Rules) -> Combat {
        Combat {
            monsters: [None; MAX_MONSTERS],
            missile: None,
            rng: Rng::default(),
            cooldown: 0,
            health_q: MAX_HEALTH * Q,
            score: 0,
            counter: 0,
            player_flash: 0,
            crime: None,
            clock: 0,
            dead: None,
            warned: None,
            frozen: 0,
            calm: 0,
            rules,
        }
    }

    /// Health in whole points (rounded up).
    pub fn health(&self) -> i32 {
        (self.health_q + Q - 1) / Q
    }

    pub fn set_health(&mut self, h: i32) {
        self.health_q = h.clamp(0, MAX_HEALTH) * Q;
    }

    /// Lines the candle has burned down out of 65 (`$8B92`).
    pub fn candle_burned(&self) -> i32 {
        ((MAX_HEALTH - self.health().clamp(DEAD_AT, MAX_HEALTH)) * 100) / 157
    }

    /// The game hour, 0-15.
    pub fn hour(&self) -> u64 {
        (START_HOUR + self.clock / HOUR_TICKS) % 16
    }

    /// Night lowers the townsfolk roll (`$11236` = 0x30).
    pub fn night(&self) -> bool {
        let h = self.hour();
        !(3..=12).contains(&h)
    }

    /// Clears monsters and the missile (after loading or dying).
    pub fn clear_field(&mut self) {
        self.monsters = [None; MAX_MONSTERS];
        self.missile = None;
        self.warned = None;
        self.crime = None;
    }

    /// Back to life after death, at full health.
    #[cfg(test)]
    pub fn revive(&mut self) {
        self.clear_field();
        self.dead = None;
        self.player_flash = 0;
        self.set_health(MAX_HEALTH);
    }

    pub fn count(&self) -> usize {
        self.monsters
            .iter()
            .flatten()
            .filter(|m| m.dying.is_none())
            .count()
    }

    /// Spawn level (`$4DB2`): 4 indoors, else by score (or 0 without the
    /// score ramp).
    pub fn level(&self, outdoors: bool) -> usize {
        if !outdoors {
            4
        } else if !self.rules.score_ramp {
            0
        } else {
            LEVEL_SCORE.iter().filter(|&&s| self.score >= s).count()
        }
    }

    /// Highest roll that spawns at a level (`$4E24`), scaled by the
    /// Remastered spawn rate.
    pub fn spawn_chance(&self, level: usize) -> i32 {
        (LEVEL_CHANCE[level.min(4)] as f32 * self.rules.spawn_rate) as i32
    }

    /// Damage from the surroundings rather than a monster (the drain
    /// near the Lyche and the Grey Abbot, `$B3D8`), scaled by the
    /// difficulty's trap multiplier (NES QoL item 14).
    pub fn hazard(&mut self, points: i32) -> Vec<Event> {
        let mut ev = Vec::new();
        if self.dead.is_some() {
            return ev;
        }
        let q = ((points * Q) as f32 * self.rules.trap_damage).round() as i32;
        self.health_q -= q.max(1);
        self.player_flash = 2;
        ev.push(Event::PlayerHit);
        ev
    }

    fn damage_player(&mut self, points: i32, ev: &mut Vec<Event>) {
        let q = ((points * Q) as f32 * self.rules.monster_damage).round() as i32;
        self.health_q -= q.max(1);
        self.player_flash = 2;
        ev.push(Event::PlayerHit);
    }

    /// One pass of the Amiga main loop for the combat world (`$16BA`
    /// and friends): the game calls it every [`crate::game::UPDATE_TICKS`]
    /// ticks (the death timer, every tick).
    pub fn tick(&mut self, ctx: Ctx, ground: &impl Ground) -> Vec<Event> {
        let mut ev = Vec::new();
        if let Some(t) = &mut self.dead {
            *t += 1;
            return ev;
        }
        self.counter = self.counter.wrapping_add(1);
        self.clock += 1;
        // The Amiga draws random numbers in many places each frame (NPC
        // objects, scripts), a varying number of times. The spawner only
        // looks at the low bits, which on their own repeat every 256
        // draws, so without those other users it can loop forever on
        // failed tries. Stand-in: 1-4 extra draws per tick, chosen by the
        // high bits.
        let extra = 1 + (self.rng.0 >> 14);
        for _ in 0..extra {
            self.rng.next();
        }
        self.player_flash = self.player_flash.saturating_sub(1);
        if let Some((_, t)) = &mut self.warned {
            *t = t.saturating_sub(1);
            if *t == 0 {
                self.warned = None;
            }
        }
        // The crime is forgotten once the view leaves its row and column
        // of coarse squares (`$1776`).
        if let Some((cx, cy)) = self.crime {
            let (sx, sy) = coarse(ctx.player);
            if sx != cx && sy != cy {
                self.crime = None;
            }
        }
        for m in self.monsters.iter_mut() {
            if let Some(mm) = m {
                // The hit star (`$12478`) counts down each time the
                // monster list is built for drawing (`$25F2`), once per
                // pass, so it shows for two passes.
                mm.flash = mm.flash.saturating_sub(1);
                if let Some(t) = &mut mm.dying {
                    *t += 1;
                    if *t >= 4 * DEATH_FRAME_TICKS {
                        *m = None;
                    }
                }
            }
        }
        if self.counter & 3 == 1 {
            if ctx.spawns {
                self.spawn(ctx, ground);
            } else {
                self.despawn(ctx);
            }
            if self.frozen > 0 {
                self.frozen -= 1;
            } else {
                self.update_monsters(ctx, ground, &mut ev);
            }
            self.calm = self.calm.saturating_sub(1);
        }
        self.step_missile(ctx, ground, &mut ev);
        if self.counter & 0x3F == 0 && ctx.still {
            self.health_q = (self.health_q + 2 * Q).min(MAX_HEALTH * Q);
        }
        if self.health() <= DEAD_AT {
            self.dead = Some(0);
            self.missile = None;
            ev.push(Event::Message("You collapse, dead.".into()));
            ev.push(Event::Died);
        }
        ev
    }

    fn despawn(&mut self, ctx: Ctx) {
        let (min_x, min_y, max_x, max_y) = if let Some((tw, th)) = ctx.view_tiles {
            let (hx, hy) = (tw / 2 + 10, th / 2 + 10);
            (
                (ctx.player.0 - hx).max(0),
                (ctx.player.1 - hy).max(0),
                ctx.player.0 + hx,
                ctx.player.1 + hy,
            )
        } else {
            let (vx, vy) = view_origin(ctx.player);
            ((vx - 8).max(0), (vy - 8).max(0), vx + 0x20, vy + 0x16)
        };
        for m in self.monsters.iter_mut() {
            if let Some(mm) = m {
                let (x, y) = (mm.x - 1, mm.y - 1);
                if x < min_x || y < min_y || x > max_x || y > max_y {
                    *m = None;
                }
            }
        }
    }

    /// The spawner (`$4ABE`), every 4 ticks.
    fn spawn(&mut self, ctx: Ctx, ground: &impl Ground) {
        self.despawn(ctx);
        let level = self.level(ctx.outdoors);
        if self.count() >= LEVEL_MAX[level] {
            return;
        }
        if self.cooldown >= 0 {
            self.cooldown -= 5;
            return;
        }
        let (vx, vy) = view_origin(ctx.player);
        let region = region_at(vx, vy);
        let mut special = false;
        let mut normal = true;
        if ctx.outdoors {
            let r = self.rng.byte() - if self.night() { 0x30 } else { 0 };
            if r >= 0 {
                let r = (r - 10).max(0);
                let reg = region.unwrap_or(15) as usize;
                if r >= REGION_MIN[reg] {
                    if r > REGION_MAX[reg] || self.night() {
                        return;
                    }
                    special = true;
                    normal = false;
                }
            }
        }
        if normal {
            let r = self.rng.byte();
            if r > self.spawn_chance(level) || (ctx.outdoors && r > self.health()) {
                return;
            }
        }
        let kind = if special {
            12
        } else {
            let mut k;
            loop {
                k = (self.rng.next() & 7) as usize;
                if k < level + 4 {
                    break;
                }
            }
            if !ctx.outdoors {
                k = (k & 3) + 7;
            }
            if region == Some(13) && k & 3 == 0 {
                k = 11;
            }
            k
        };
        if ctx.safe_town && kind != 12 {
            return;
        }
        let side = self.rng.next() & 3;
        let (x, y) = if let Some((tw, th)) = ctx.view_tiles {
            let (hx, hy) = (tw / 2, th / 2);
            let span_x = tw.max(2) as u16;
            let span_y = th.max(2) as u16;
            let rx = (self.rng.next() % span_x) as i64 - hx;
            let ry = (self.rng.next() % span_y) as i64 - hy;
            match side {
                0 => (ctx.player.0 + rx, ctx.player.1 - hy - 2),
                1 => (ctx.player.0 + rx, ctx.player.1 + hy + 2),
                2 => (ctx.player.0 - hx - 2, ctx.player.1 + ry),
                _ => (ctx.player.0 + hx + 2, ctx.player.1 + ry),
            }
        } else {
            let mut dx;
            loop {
                dx = (self.rng.next() & 0x1F) as i64;
                if dx <= 0x1C {
                    break;
                }
            }
            let mut dy;
            loop {
                dy = (self.rng.next() & 0x1F) as i64;
                if dy <= 0x10 {
                    break;
                }
            }
            let (mut dx, mut dy) = (dx - 2, dy - 2);
            match side {
                0 => dy = -2,
                1 => dy = 14,
                2 => dx = -2,
                _ => dx = 26,
            }
            (vx + dx + 1, vy + dy + 1)
        };
        if !self.body_free(x, y, None, ctx.player, ground) {
            return;
        }
        let Some(slot) = self.monsters.iter().position(|m| m.is_none()) else {
            return;
        };
        let ch = ctx.character.min(2);
        self.monsters[slot] = Some(Monster {
            x,
            y,
            prev: (x, y),
            kind: kind as u8,
            ty: KIND_TYPE[kind],
            dir: Dir::from_index(side),
            hp: HP_TABLES[ch][KIND_HP[kind]],
            frame: 0,
            flash: 0,
            dying: None,
        });
        self.cooldown = (self.rng.next() & 7) as i32 + LEVEL_COOLDOWN[level];
    }

    fn occupied(&self, tx: i64, ty: i64, skip: Option<usize>) -> bool {
        self.monsters
            .iter()
            .enumerate()
            .any(|(i, m)| Some(i) != skip && m.is_some_and(|m| m.covers(tx, ty)))
    }

    fn body_free(
        &self,
        x: i64,
        y: i64,
        skip: Option<usize>,
        player: (i64, i64),
        g: &impl Ground,
    ) -> bool {
        (-1..=1).all(|dy| {
            (-1..=1).all(|dx| {
                let (tx, ty) = (x + dx, y + dy);
                g.open(tx, ty) && !self.occupied(tx, ty, skip) && !in_body(player, tx, ty)
            })
        })
    }

    /// The three tiles in front of a body.
    fn edge(x: i64, y: i64, d: Dir) -> [(i64, i64); 3] {
        let (ex, ey) = d.delta();
        let (cx, cy) = (x + 2 * ex, y + 2 * ey);
        if ex == 0 {
            [(cx - 1, cy), (cx, cy), (cx + 1, cy)]
        } else {
            [(cx, cy - 1), (cx, cy), (cx, cy + 1)]
        }
    }

    /// Tries to move monster `i` one tile: `Some(true)` = bumped the
    /// player, `Some(false)` = stepped, `None` = blocked.
    fn try_move(
        &mut self,
        i: usize,
        d: Dir,
        ctx: Ctx,
        g: &impl Ground,
        bump: bool,
    ) -> Option<bool> {
        let m = self.monsters[i]?;
        if let Some(mm) = &mut self.monsters[i] {
            mm.dir = d;
        }
        let edge = Self::edge(m.x, m.y, d);
        if bump && edge.iter().any(|&(tx, ty)| in_body(ctx.player, tx, ty)) {
            return Some(true);
        }
        let free = edge.iter().all(|&(tx, ty)| {
            g.open(tx, ty) && !self.occupied(tx, ty, Some(i)) && !in_body(ctx.player, tx, ty)
        });
        if !free {
            return None;
        }
        let (ex, ey) = d.delta();
        if let Some(mm) = &mut self.monsters[i] {
            mm.x += ex;
            mm.y += ey;
        }
        Some(false)
    }

    /// The monster update (`$478E`), every 4 ticks.
    fn update_monsters(&mut self, ctx: Ctx, g: &impl Ground, ev: &mut Vec<Event>) {
        for i in 0..MAX_MONSTERS {
            let Some(m) = self.monsters[i] else { continue };
            if let Some(mm) = &mut self.monsters[i] {
                mm.prev = (mm.x, mm.y);
            }
            if !m.alive() {
                continue;
            }
            if (m.ty == TOWNSFOLK && self.crime.is_none()) || self.calm > 0 {
                self.wander(i, ctx, g);
            } else {
                let thrower = m.ty == 18 || m.ty == 20 || m.ty == TOWNSFOLK;
                if thrower && self.missile.is_none() && self.rules.missiles {
                    let r = self.rng.next() & 0x7FFF;
                    if r >= 0x7400 {
                        let (ex, ey) = m.dir.delta();
                        self.missile = Some(Missile {
                            x: m.x + 2 * ex,
                            y: m.y + 2 * ey,
                            dir: m.dir,
                            steps: 0,
                            from_type: m.ty,
                        });
                        continue;
                    }
                }
                if self.chase(i, ctx, g) {
                    let pts = 3;
                    self.damage_player(pts, ev);
                    if m.ty == SLIME {
                        self.monsters[i] = None;
                        continue;
                    }
                }
            }
            if let Some(mm) = &mut self.monsters[i] {
                let n = FRAMES.get(mm.ty as usize).copied().unwrap_or(1).max(1);
                mm.frame = (mm.frame + 1) % n;
            }
        }
    }

    /// `$4920`: close the vertical gap first, then the horizontal one.
    /// Returns whether the monster bumped the player.
    fn chase(&mut self, i: usize, ctx: Ctx, g: &impl Ground) -> bool {
        let Some(m) = self.monsters[i] else {
            return false;
        };
        let (dx, dy) = (m.x - ctx.player.0, m.y - ctx.player.1);
        if dy != 0 {
            if dy > 0 {
                if let Some(b) = self.try_move(i, Dir::Up, ctx, g, true) {
                    return b;
                }
            }
            if let Some(b) = self.try_move(i, Dir::Down, ctx, g, true) {
                return b;
            }
        }
        if dx == 0 {
            return false;
        }
        if dx > 0 {
            if let Some(b) = self.try_move(i, Dir::Left, ctx, g, true) {
                return b;
            }
        }
        self.try_move(i, Dir::Right, ctx, g, true).unwrap_or(false)
    }

    /// `$487A`: walk straight; when blocked, turn to a random
    /// perpendicular direction.
    fn wander(&mut self, i: usize, ctx: Ctx, g: &impl Ground) {
        let Some(m) = self.monsters[i] else { return };
        if self.try_move(i, m.dir, ctx, g, false).is_none() {
            let r = self.rng.next() & 2;
            let d = match m.dir {
                Dir::Up | Dir::Down => [Dir::Left, Dir::Right][(r / 2) as usize],
                _ => [Dir::Up, Dir::Down][(r / 2) as usize],
            };
            if let Some(mm) = &mut self.monsters[i] {
                mm.dir = d;
            }
        }
    }

    /// The missile (`$1852`), every tick.
    fn step_missile(&mut self, ctx: Ctx, g: &impl Ground, ev: &mut Vec<Event>) {
        let Some(mut ms) = self.missile else { return };
        if ms.steps >= MISSILE_STEPS {
            self.missile = None;
            return;
        }
        ms.steps += 1;
        let (ex, ey) = ms.dir.delta();
        ms.x += ex;
        ms.y += ey;
        self.missile = None;
        if in_body(ctx.player, ms.x, ms.y) {
            self.damage_player(3, ev);
            return;
        }
        let hit = self
            .monsters
            .iter()
            .position(|m| m.is_some_and(|m| m.alive() && m.covers(ms.x, ms.y)));
        if let Some(slot) = hit {
            self.hit_monster(slot, ctx, ev);
            return;
        }
        if !g.open(ms.x, ms.y) {
            return;
        }
        self.missile = Some(ms);
    }

    /// The tiles the attack probe reads (`$B3EE`), in the game's order.
    pub fn probe(&self, player: (i64, i64), facing: Facing) -> [(i64, i64); 6] {
        let (x, y) = player;
        let row = |r: i64| [(x - 1, r), (x, r), (x + 1, r)];
        let col = |c: i64| [(c, y - 1), (c, y), (c, y + 1)];
        let join = |a: [(i64, i64); 3], b: [(i64, i64); 3]| [a[0], a[1], a[2], b[0], b[1], b[2]];
        match facing {
            Facing::Up => join(row(y - 3), row(y - 2)),
            Facing::Down => join(row(y + 2), row(y + 3)),
            Facing::Left => join(col(x - 2), col(x - 3)),
            Facing::Right if self.rules.fix_right_reach => join(col(x + 2), col(x + 3)),
            Facing::Right => join(col(x + 1), col(x + 2)),
        }
    }

    /// The attack button (`$5F42`): one hit point off the first monster
    /// in reach.
    pub fn attack(&mut self, ctx: Ctx, facing: Facing) -> (Strike, Vec<Event>) {
        let mut ev = Vec::new();
        if self.dead.is_some() {
            return (Strike::Swing, ev);
        }
        let target = self.probe(ctx.player, facing).iter().find_map(|&(tx, ty)| {
            self.monsters
                .iter()
                .position(|m| m.is_some_and(|m| m.alive() && m.covers(tx, ty)))
        });
        let Some(slot) = target else {
            return (Strike::Swing, ev);
        };
        let ty = self.monsters[slot].map_or(0, |m| m.ty);
        if ty == TOWNSFOLK
            && self.rules.protect_townsfolk
            && self.crime.is_none()
            && self.warned.map(|(s, _)| s) != Some(slot)
        {
            self.warned = Some((slot, 100));
            ev.push(Event::Message(
                "A townsperson! Strike again to attack.".into(),
            ));
            return (Strike::Warned, ev);
        }
        let killed = self.hit_monster(slot, ctx, &mut ev);
        (Strike::Hit { slot, killed }, ev)
    }

    /// A thrown dagger or axe reaching tile (tx, ty): one hit point off
    /// the first monster there. `None` if nothing was hit.
    pub fn hit_at(&mut self, tile: (i64, i64), ctx: Ctx) -> Option<(bool, Vec<Event>)> {
        let slot = self
            .monsters
            .iter()
            .position(|m| m.is_some_and(|m| m.alive() && m.covers(tile.0, tile.1)))?;
        let mut ev = Vec::new();
        let killed = self.hit_monster(slot, ctx, &mut ev);
        Some((killed, ev))
    }

    /// Brown Scroll (`$40D8` for every monster): all monsters die,
    /// scoring as usual.
    pub fn kill_all(&mut self, ctx: Ctx) -> Vec<Event> {
        let mut ev = Vec::new();
        for slot in 0..MAX_MONSTERS {
            if self.monsters[slot].is_some_and(|m| m.alive()) {
                if let Some(m) = &mut self.monsters[slot] {
                    m.hp = 1;
                }
                self.hit_monster(slot, ctx, &mut ev);
            }
        }
        ev
    }

    /// `$4076`: one hit point off monster `slot`; returns whether it died.
    fn hit_monster(&mut self, slot: usize, ctx: Ctx, ev: &mut Vec<Event>) -> bool {
        let Some(m) = &mut self.monsters[slot] else {
            return false;
        };
        if m.ty == TOWNSFOLK {
            self.crime = Some(coarse(ctx.player));
        }
        m.hp = m.hp.saturating_sub(1);
        if m.hp > 0 {
            m.flash = 2;
            ev.push(Event::MonsterHit);
            return false;
        }
        // `$40D8`: score, remains (a slime just vanishes), maybe a drop.
        let ty = m.ty;
        let (mx, my) = (m.x, m.y);
        if ty == SLIME {
            self.monsters[slot] = None;
        } else {
            m.dying = Some(0);
            m.flash = 0;
        }
        self.score = (self.score + score_points(ty)).min(9999);
        ev.push(Event::MonsterKilled(ty));
        let r = self.rng.next() as i16;
        if r > 10000 && ty != 4 && ty != 20 && ctx.outdoors {
            self.rng.next();
            ev.push(Event::Dropped(mx, my));
        }
        true
    }

    /// Where to draw monster `m` this tick (pixel offset of its centre
    /// from the centre tile's centre), easing its last 1-tile step over
    /// the 4 updates between its moves; `sub` is the tick within the
    /// update (0 right after it, up to `per - 1`).
    pub fn draw_offset(&self, m: &Monster, sub: i64, per: i64) -> (i64, i64) {
        let per = per.max(1);
        // 0 right after the update that moved it.
        let phase = (self.counter.wrapping_sub(1) & 3) as i64 * per + sub.clamp(0, per - 1);
        let span = 4 * per;
        let left = span - 1 - phase;
        (
            (m.prev.0 - m.x) * 8 * left / span,
            (m.prev.1 - m.y) * 8 * left / span,
        )
    }
}

/// The game's view origin for a player centre tile (`$111FA` + 11, +6).
pub fn view_origin(player: (i64, i64)) -> (i64, i64) {
    (player.0 - 11, player.1 - 6)
}

fn coarse(player: (i64, i64)) -> (i64, i64) {
    let (vx, vy) = view_origin(player);
    (vx.max(0) >> 8, vy.max(0) >> 8)
}

/// Region of the view origin (`$4E2A`).
pub fn region_at(vx: i64, vy: i64) -> Option<u8> {
    let (cx, cy) = (vx.max(0) >> 8, vy.max(0) >> 8);
    if cx > 7 || cy > 7 {
        return None;
    }
    let r = REGIONS[(cy * 8 + cx) as usize];
    (r >= 0).then_some(r as u8)
}

fn in_body(c: (i64, i64), tx: i64, ty: i64) -> bool {
    (tx - c.0).abs() <= 1 && (ty - c.1).abs() <= 1
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Open;
    impl Ground for Open {
        fn open(&self, _: i64, _: i64) -> bool {
            true
        }
    }
    /// Open ground with a wall column at x = wall.
    struct Wall(i64);
    impl Ground for Wall {
        fn open(&self, tx: i64, _: i64) -> bool {
            tx != self.0
        }
    }

    fn ctx(p: (i64, i64)) -> Ctx {
        Ctx {
            player: p,
            outdoors: true,
            spawns: false,
            safe_town: false,
            still: false,
            character: 0,
            view_tiles: None,
        }
    }

    fn put(c: &mut Combat, slot: usize, kind: usize, x: i64, y: i64) {
        c.monsters[slot] = Some(Monster {
            x,
            y,
            prev: (x, y),
            kind: kind as u8,
            ty: KIND_TYPE[kind],
            dir: Dir::Down,
            hp: HP_TABLES[0][KIND_HP[kind]],
            frame: 0,
            flash: 0,
            dying: None,
        });
    }

    #[test]
    fn rng_matches_the_game() {
        let mut r = Rng::default();
        assert_eq!(r.next(), 0xF5A8u16.wrapping_mul(0x649).wrapping_add(0x29));
        let mut r = Rng(0);
        assert_eq!(r.next(), 0x29);
        assert_eq!(r.next(), 0x29u16.wrapping_mul(0x649).wrapping_add(0x29));
    }

    #[test]
    fn score_table_and_ramp() {
        assert_eq!(score_points(30), 10);
        assert_eq!(score_points(25), 5);
        assert_eq!(score_points(9), 0);
        let mut c = Combat::new(Rules::classic());
        assert_eq!(c.level(true), 0);
        c.score = 50;
        assert_eq!(c.level(true), 1);
        c.score = 899;
        assert_eq!(c.level(true), 2);
        c.score = 2000;
        assert_eq!(c.level(true), 4);
        assert_eq!(c.level(false), 4);
        c.rules.score_ramp = false;
        assert_eq!(c.level(true), 0);
    }

    #[test]
    fn regions() {
        assert_eq!(region_at(2 * 256 + 5, 2 * 256 + 5), Some(0));
        assert_eq!(region_at(7 * 256, 256), Some(13));
        assert_eq!(region_at(0, 0), None);
        assert_eq!(region_at(-5, -5), None);
    }

    #[test]
    fn monsters_chase_vertically_first() {
        let mut c = Combat::new(Rules::classic());
        put(&mut c, 0, 2, 20, 22);
        let p = (10, 10);
        for _ in 0..4 {
            c.tick(ctx(p), &Open);
        }
        let m = c.monsters[0].unwrap();
        assert_eq!((m.x, m.y, m.dir), (20, 21, Dir::Up));
        // 4 ticks per tile.
        for _ in 0..24 {
            c.tick(ctx(p), &Open);
        }
        assert_eq!(c.monsters[0].unwrap().y, 15);
        // Then down to the player's row, then sideways.
        for _ in 0..40 {
            c.tick(ctx(p), &Open);
        }
        let m = c.monsters[0].unwrap();
        assert_eq!((m.y, m.dir), (10, Dir::Left));
        assert!(m.x < 20);
    }

    #[test]
    fn bump_hurts_three_and_slime_vanishes() {
        let mut c = Combat::new(Rules::classic());
        put(&mut c, 0, 2, 10, 13); // directly below, edge touches the body
        c.tick(ctx((10, 10)), &Open);
        assert_eq!(c.health(), 96);
        put(&mut c, 1, 9, 13, 10); // slime to the right
        c.monsters[0] = None;
        for _ in 0..4 {
            c.tick(ctx((10, 10)), &Open);
        }
        assert_eq!(c.health(), 93);
        assert!(c.monsters[1].is_none());
    }

    #[test]
    fn remastered_damage_is_three_quarters() {
        let mut r = Rules::classic();
        r.monster_damage = 0.75;
        let mut c = Combat::new(r);
        put(&mut c, 0, 2, 10, 13);
        for _ in 0..16 {
            c.tick(ctx((10, 10)), &Open);
        }
        // 4 bumps of 2.25.
        assert_eq!(c.health(), 90);
    }

    #[test]
    fn standing_still_heals_two_every_64_ticks() {
        let mut c = Combat::new(Rules::classic());
        c.set_health(50);
        let mut k = ctx((10, 10));
        k.still = true;
        for _ in 0..64 {
            c.tick(k, &Open);
        }
        assert_eq!(c.health(), 52);
        k.still = false;
        for _ in 0..64 {
            c.tick(k, &Open);
        }
        assert_eq!(c.health(), 52);
    }

    #[test]
    fn death_at_fifteen() {
        let mut c = Combat::new(Rules::classic());
        c.set_health(18);
        put(&mut c, 0, 2, 10, 13);
        let ev = c.tick(ctx((10, 10)), &Open);
        assert!(ev.contains(&Event::Died));
        assert_eq!(c.dead, Some(0));
        c.revive();
        assert_eq!(c.health(), 99);
        assert!(c.monsters.iter().all(|m| m.is_none()));
    }

    #[test]
    fn attack_reach_and_kill() {
        let mut c = Combat::new(Rules::classic());
        put(&mut c, 0, 2, 10, 5); // body rows 4-6: 4 tiles above the centre
        let k = ctx((10, 10));
        assert_eq!(c.attack(k, Facing::Up).0, Strike::Swing);
        c.monsters[0].as_mut().unwrap().y = 6; // rows 5-7: within reach
        let hp = c.monsters[0].unwrap().hp;
        assert_eq!(hp, 2);
        assert_eq!(
            c.attack(k, Facing::Up).0,
            Strike::Hit {
                slot: 0,
                killed: false
            }
        );
        let (s, ev) = c.attack(k, Facing::Up);
        assert_eq!(
            s,
            Strike::Hit {
                slot: 0,
                killed: true
            }
        );
        assert!(ev.contains(&Event::MonsterKilled(19)));
        assert_eq!(c.score, 3);
        assert!(c.monsters[0].unwrap().dying.is_some());
        // The remains disappear after the death animation.
        for _ in 0..4 * DEATH_FRAME_TICKS {
            c.tick(k, &Open);
        }
        assert!(c.monsters[0].is_none());
    }

    #[test]
    fn right_reach_is_short_in_classic() {
        let mut c = Combat::new(Rules::classic());
        put(&mut c, 0, 2, 14, 10); // body columns 13-15
        let k = ctx((10, 10));
        assert_eq!(c.attack(k, Facing::Right).0, Strike::Swing);
        assert_eq!(c.attack(k, Facing::Left).0, Strike::Swing);
        c.monsters[0].as_mut().unwrap().x = 6; // columns 5-7, left reach 7-8
        assert!(matches!(c.attack(k, Facing::Left).0, Strike::Hit { .. }));
        c.rules.fix_right_reach = true;
        put(&mut c, 1, 2, 14, 10);
        assert!(matches!(
            c.attack(k, Facing::Right).0,
            Strike::Hit { slot: 1, .. }
        ));
    }

    #[test]
    fn protect_townsfolk_needs_a_second_press() {
        let mut r = Rules::classic();
        r.protect_townsfolk = true;
        let mut c = Combat::new(r);
        put(&mut c, 0, 12, 10, 13);
        let k = ctx((10, 10));
        assert_eq!(c.attack(k, Facing::Down).0, Strike::Warned);
        assert!(matches!(c.attack(k, Facing::Down).0, Strike::Hit { .. }));
        assert!(c.crime.is_some());
    }

    #[test]
    fn missile_flies_and_hurts() {
        let mut c = Combat::new(Rules::classic());
        c.missile = Some(Missile {
            x: 10,
            y: 4,
            dir: Dir::Down,
            steps: 0,
            from_type: 20,
        });
        let k = ctx((10, 10));
        for _ in 0..5 {
            c.tick(k, &Open);
        }
        assert!(c.missile.is_none());
        assert_eq!(c.health(), 96);
        // Walls stop it; it flies at most 12 tiles.
        c.missile = Some(Missile {
            x: 20,
            y: 4,
            dir: Dir::Right,
            steps: 0,
            from_type: 20,
        });
        c.tick(k, &Wall(23));
        c.tick(k, &Wall(23));
        assert!(c.missile.is_some());
        c.tick(k, &Wall(23));
        assert!(c.missile.is_none());
        c.missile = Some(Missile {
            x: 100,
            y: 4,
            dir: Dir::Right,
            steps: 0,
            from_type: 20,
        });
        for _ in 0..12 {
            c.tick(k, &Open);
        }
        assert!(c.missile.is_some());
        c.tick(k, &Open);
        assert!(c.missile.is_none());
    }

    #[test]
    fn spawner_respects_limits_and_rate() {
        let run = |rate: f32| {
            let mut r = Rules::classic();
            r.spawn_rate = rate;
            let mut c = Combat::new(r);
            let mut k = ctx((5 * 256 + 100, 6 * 256 + 50)); // no region
            k.spawns = true;
            let mut spawned = 0;
            for _ in 0..20000 {
                let before = c.count();
                c.tick(k, &Open);
                if c.count() > before {
                    spawned += 1;
                }
                assert!(c.count() <= 2);
                // Clear the field now and then so the limit doesn't cap.
                if c.count() == 2 {
                    c.monsters = [None; MAX_MONSTERS];
                }
            }
            spawned
        };
        assert!(run(1.0) > 0);
        assert!(run(0.6) > 0);
        let mut r = Rules::classic();
        assert_eq!(Combat::new(r).spawn_chance(0), 88);
        r.spawn_rate = 0.6;
        assert_eq!(Combat::new(r).spawn_chance(0), 52);
        assert_eq!(Combat::new(r).spawn_chance(4), 120);
    }

    #[test]
    fn spawns_appear_at_the_view_edge() {
        let mut c = Combat::new(Rules::classic());
        let p = (5 * 256 + 100, 6 * 256 + 50);
        let mut k = ctx(p);
        k.spawns = true;
        for _ in 0..5000 {
            c.tick(k, &Open);
            if c.count() > 0 {
                break;
            }
        }
        let m = c
            .monsters
            .iter()
            .flatten()
            .next()
            .expect("a monster spawned");
        let (vx, vy) = view_origin(p);
        let (dx, dy) = (m.prev.0 - vx - 1, m.prev.1 - vy - 1);
        assert!(dx == -2 || dx == 26 || dy == -2 || dy == 14, "{dx},{dy}");
        assert!((18..=20).contains(&m.ty));
    }

    #[test]
    fn no_missiles_in_remastered() {
        let mut r = Rules::classic();
        r.missiles = false;
        let mut c = Combat::new(r);
        put(&mut c, 0, 4, 10, 30); // skeleton
        for _ in 0..4000 {
            c.tick(ctx((10, 10)), &Wall(100));
            assert!(c.missile.is_none());
            if let Some(m) = &mut c.monsters[0] {
                m.y = 30;
            }
        }
    }

    #[test]
    fn expanded_2x_view_spawn_and_despawn_bounds() {
        let mut c = Combat::new(Rules::classic());
        let p = (300, 300);
        let mut ctx2x = ctx(p);
        ctx2x.spawns = true;
        ctx2x.view_tiles = Some((80, 50));
        for _ in 0..2000 {
            c.tick(ctx2x, &Open);
            if c.count() > 0 {
                break;
            }
        }
        let m = c
            .monsters
            .iter()
            .flatten()
            .next()
            .expect("a monster spawned in 2x view");
        let (dx, dy) = ((m.x - p.0).abs(), (m.y - p.1).abs());
        assert!(
            dx >= 40 || dy >= 25,
            "2x monster spawned visibly inside screen: dx={dx}, dy={dy}"
        );

        let mut inside_2x = *m;
        inside_2x.x = p.0 + 35;
        inside_2x.y = p.1 + 20;
        c.monsters[0] = Some(inside_2x);
        c.despawn(ctx2x);
        assert!(c.monsters[0].is_some(), "monster visible in 2x despawned");

        c.monsters[0].as_mut().unwrap().x = p.0 + 55;
        c.despawn(ctx2x);
        assert!(c.monsters[0].is_none(), "far monster failed to despawn");
    }

    #[test]
    fn candle_burns_down() {
        let mut c = Combat::new(Rules::classic());
        assert_eq!(c.candle_burned(), 0);
        c.set_health(15);
        assert_eq!(c.candle_burned(), 53);
    }

    #[test]
    fn missile_icons_follow_the_amiga_table() {
        // `$1948`: type 18 throws arrows by direction.
        assert_eq!(missile_icon(18, Dir::Down), 0x23);
        assert_eq!(missile_icon(18, Dir::Up), 0x29);
        assert_eq!(missile_icon(18, Dir::Left), 0x25);
        assert_eq!(missile_icon(18, Dir::Right), 0x2A);
        // `$198A`: everyone else throws the rock.
        for ty in [9, 10, 11, 20] {
            for d in [Dir::Down, Dir::Up, Dir::Left, Dir::Right] {
                assert_eq!(missile_icon(ty, d), 0x26);
            }
        }
    }

    #[test]
    fn hit_star_lasts_two_passes() {
        let mut c = Combat::new(Rules::classic());
        put(&mut c, 0, 2, 10, 6);
        c.monsters[0].as_mut().unwrap().hp = 5;
        c.monsters[0].as_mut().unwrap().flash = 2;
        let k = ctx((10, 10));
        assert!(c.monsters[0].unwrap().struck());
        c.tick(k, &Open);
        assert!(
            c.monsters[0].unwrap().struck(),
            "still shown on the next pass"
        );
        c.tick(k, &Open);
        assert!(!c.monsters[0].unwrap().struck(), "gone after two passes");
    }

    #[test]
    fn death_animation_is_four_frames_of_four_passes() {
        assert_eq!(DEATH_FRAME_TICKS, 4);
        let mut c = Combat::new(Rules::classic());
        put(&mut c, 0, 2, 10, 6);
        {
            let m = c.monsters[0].as_mut().unwrap();
            m.hp = 0;
            m.dying = Some(0);
        }
        let k = ctx((10, 10));
        for pass in 0..16u32 {
            let m = c.monsters[0].expect("remains stay for 16 passes");
            assert_eq!(m.cell(), DEATH_CELL + (pass / 4) as usize, "pass {pass}");
            c.tick(k, &Open);
        }
        assert!(c.monsters[0].is_none(), "slot freed after 16 passes");
        assert_eq!(PLAYER_DEATH_FRAME_TICKS, 8);
    }
}
