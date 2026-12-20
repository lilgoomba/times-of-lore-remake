//! The placed people: townsfolk, guards, innkeepers and the people of
//! the story, where they stand, how they move, and what they say. The
//! people table, names and conversation scripts are read from the
//! player's own `AM-GAME` at runtime (docs/npcs.md); nothing is stored
//! here.

use std::collections::BTreeSet;
use tol_amiga::objects::{Line, Objects, Offer, Talk};
use tol_amiga::schedules::{Op, Point, Schedules};

/// Kind of the innkeepers (class bits 0-4 = 1).
pub const INNKEEPER: u8 = 1;
/// Talk reach (`$B33C`): centres within 4 tiles, same building and layer.
pub const TALK_REACH: i64 = 4;
/// The Amiga moves and animates a quarter of the 72 people each update
/// (`$3082`: 18 slots in a row), so each person every 4 updates; the
/// schedules run every 4 updates too (`$16BA`).
pub const PEOPLE_PER_PASS: u64 = 4;
pub const SLOTS_PER_PASS: usize = 18;
/// How far from where they started a wandering person may stray, in
/// tiles. The Amiga has no limit (`$36A4`); tol keeps wanderers in
/// their part of town.
const WANDER_RANGE: i64 = 12;
/// Sub-tile step of a wandering person, in pixels (`$370E`).
const WANDER_STEP: i8 = 4;

/// Kinds whose frames are idle poses rather than walk or fight frames,
/// seen from above with one base cell for every facing: the innkeeper
/// (kind 1, cells 17-21: wiping a mug behind the bar) and two townsfolk
/// (kinds 2 and 3, cells 22-24 and 25-27: arms moving). The Amiga only
/// steps these frames while the person fights or walks, so standing
/// people stay on frame 0; `idle_animations` plays them anyway.
pub const IDLE_KINDS: &[u8] = &[1, 2, 3];
/// Updates each idle frame is shown (the world updates about 17 times a
/// second).
pub const IDLE_FRAME_UPDATES: u64 = 8;

/// The idle frame of a standing person of an idle kind, `None` for
/// other people. Each person starts at its own point in the cycle.
pub fn idle_frame(p: &Person, frames: usize, update: u64) -> Option<usize> {
    if p.state != STANDING || !IDLE_KINDS.contains(&p.kind) || frames < 2 {
        return None;
    }
    Some(((update / IDLE_FRAME_UPDATES + p.slot as u64) % frames as u64) as usize)
}

/// Kind of the castle guards, with one front-facing cell (123).
pub const CASTLE_GUARD: u8 = 27;
/// Kind of the guards that have walk frames (cells 115-122).
pub const GUARD_WITH_WALK_FRAMES: usize = 26;

/// AI states (`$1165C`).
pub const WALKING: i16 = 0;
pub const STANDING: i16 = 2;
pub const WANDERING: i16 = 4;

/// What the people need to know about the map.
pub trait Ground {
    /// Raw tile attribute at (x, y) on the person's own map (their
    /// building and floor, or outdoors).
    fn attr(&self, p: &Person, x: i64, y: i64) -> u8;
    /// The building slot and its entry floor (people-table value) of a
    /// tile, `None` outdoors.
    fn building(&self, x: i64, y: i64) -> Option<(i16, i16)>;
    /// On screen (`$11614` >= 0).
    fn visible(&self, p: &Person) -> bool;
    /// Something else stands there (the player).
    fn occupied(&self, p: &Person, x: i64, y: i64) -> bool;
}

/// Tiles a walking person may step onto (`$337C`): open ground, doors,
/// the leaving tiles and attribute 8.
fn walkable(a: u8) -> bool {
    matches!(a, 0 | 2 | 5 | 8)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Person {
    pub slot: usize,
    /// Top-left tile of the 3x3 body.
    pub x: i64,
    pub y: i64,
    pub home: (i64, i64),
    pub kind: u8,
    pub dir: u8,
    pub layer: i16,
    pub building: i16,
    pub gone: bool,
    pub frame: u8,
    /// AI state (`$1165C`): 0 (walking to a route point), 1 (fighting)
    /// and 4 (wandering) animate (`$3958`); 2 (standing) and 3 do not.
    pub state: i16,
    /// Next schedule command (`$11D0C`).
    pub pc: usize,
    /// Route point being walked to (`$1180C`, `$11974`, `$1192C`).
    pub target: Option<Point>,
    /// Steps left before a wanderer turns (`$119BC`).
    pub steps: u8,
    /// Pixel offset of a wanderer within its tile (`$114F4`, `$1153C`).
    pub sub: (i8, i8),
    /// Draws left showing the hit star (`$11734`, set to 2 by a hit).
    pub flash: u8,
}

impl Person {
    pub fn centre(&self) -> (i64, i64) {
        (self.x + 1, self.y + 1)
    }
    pub fn here(&self, building: i16, layer: i16) -> bool {
        !self.gone
            && (self.building == building || self.building == -1 && building == -1)
            && (building == -1 || self.layer == layer)
    }
}

/// Everyone placed in the world, plus the conversation state.
#[derive(Debug, Clone, Default)]
pub struct People {
    pub list: Vec<Person>,
    pub names: Vec<String>,
    pub kind_cells: Vec<[u16; 4]>,
    /// Animation frames per kind (`$2D80`); empty = guess from the cells.
    pub kind_frames: Vec<u8>,
    /// Keywords the player has learned (`$12842`).
    pub keywords: Vec<String>,
    /// The daily schedules (`$1E56`).
    pub schedules: Schedules,
    /// The hour the schedules last ran at.
    pub hour: Option<u8>,
}

/// Where the conversation state lives: the story memory in play
/// ([`crate::story::Plot`]: records the scripts re-point, the greeted
/// and asked flags), or [`Flags`] without it.
pub trait Memory {
    fn talk(&self, slot: usize) -> Option<Talk>;
    fn greeted(&self, slot: usize) -> bool;
    fn set_greeted(&mut self, slot: usize);
    fn asked(&self, slot: usize) -> bool;
    fn set_asked(&mut self, slot: usize);
}

/// Conversation state without the story memory: the starting records.
#[derive(Debug, Clone, Default)]
pub struct Flags {
    pub talk: Vec<Option<Talk>>,
    pub greeted: BTreeSet<usize>,
    pub asked: BTreeSet<usize>,
}

impl Memory for Flags {
    fn talk(&self, slot: usize) -> Option<Talk> {
        self.talk.get(slot).cloned().flatten()
    }
    fn greeted(&self, slot: usize) -> bool {
        self.greeted.contains(&slot)
    }
    fn set_greeted(&mut self, slot: usize) {
        self.greeted.insert(slot);
    }
    fn asked(&self, slot: usize) -> bool {
        self.asked.contains(&slot)
    }
    fn set_asked(&mut self, slot: usize) {
        self.asked.insert(slot);
    }
}

impl Memory for crate::story::Plot {
    fn talk(&self, slot: usize) -> Option<Talk> {
        crate::story::Plot::talk(self, slot)
    }
    fn greeted(&self, slot: usize) -> bool {
        crate::story::Plot::greeted(self, slot)
    }
    fn set_greeted(&mut self, slot: usize) {
        crate::story::Plot::set_greeted(self, slot)
    }
    fn asked(&self, slot: usize) -> bool {
        crate::story::Plot::asked(self, slot)
    }
    fn set_asked(&mut self, slot: usize) {
        crate::story::Plot::set_asked(self, slot)
    }
}

/// A line said, and the action code it runs (`$AFC8`).
pub type Said = (String, Option<u16>);

impl People {
    pub fn new(o: &Objects) -> People {
        People {
            list: o
                .npcs
                .iter()
                .map(|n| Person {
                    slot: n.slot,
                    x: n.x as i64,
                    y: n.y as i64,
                    home: (n.x as i64, n.y as i64),
                    kind: n.kind,
                    dir: n.dir,
                    layer: n.layer,
                    building: n.building,
                    gone: false,
                    frame: 0,
                    state: n.state,
                    pc: 0,
                    target: None,
                    steps: 0,
                    sub: (0, 0),
                    flash: 0,
                })
                .collect(),
            names: o.names.clone(),
            kind_cells: o.kind_cells.clone(),
            kind_frames: o.kind_frames.clone(),
            keywords: Vec::new(),
            schedules: Schedules::default(),
            hour: None,
        }
    }

    pub fn name(&self, slot: usize) -> String {
        self.names
            .get(slot)
            .filter(|n| !n.is_empty())
            .cloned()
            .unwrap_or_else(|| "stranger".into())
    }

    /// Base sprite cell for a person, and how many walk frames follow it.
    pub fn cell(&self, p: &Person) -> (usize, usize) {
        let Some(c) = self.kind_cells.get(p.kind as usize) else {
            return (0, 1);
        };
        let base = c[(p.dir & 3) as usize] as usize;
        if let Some(&n) = self.kind_frames.get(p.kind as usize) {
            return (base, (n as usize).max(1));
        }
        let distinct = c.iter().collect::<BTreeSet<_>>().len();
        if distinct > 1 {
            return (base, 4);
        }
        let next = self
            .kind_cells
            .iter()
            .flat_map(|k| k.iter())
            .map(|&v| v as usize)
            .filter(|&v| v > base)
            .min()
            .unwrap_or(base + 1);
        (base, (next - base).clamp(1, 4))
    }

    /// The sprite cell drawn for a person, before any idle animation.
    ///
    /// The castle guards (kind 27) have one cell, a guard seen from the
    /// front, for every facing: the game never gave them walk frames,
    /// so a patrolling or wandering guard (the one in the basement of
    /// Ganestor's castle, slot `$26`) slides along without moving its
    /// legs or turning. While such a guard walks, wanders or fights it
    /// is drawn with the walk frames of the other guards (kind 26, the
    /// same figure in the same colours, two steps per facing) [tol].
    /// Standing guards keep their own cell.
    pub fn sprite_cell(&self, p: &Person) -> usize {
        let (base, n) = self.cell(p);
        let moving = matches!(p.state, WALKING | 1 | WANDERING);
        if p.kind == CASTLE_GUARD && moving && n <= 1 {
            if let Some(c) = self.kind_cells.get(GUARD_WITH_WALK_FRAMES) {
                let base = c[(p.dir & 3) as usize] as usize;
                let n = self
                    .kind_frames
                    .get(GUARD_WITH_WALK_FRAMES)
                    .map_or(2, |&n| (n as usize).max(1));
                return base + (p.frame as usize % n);
            }
        }
        base + (p.frame as usize % n.max(1))
    }

    /// People within talking reach of the player's centre tile.
    pub fn near(&self, player: (i64, i64), building: i16, layer: i16) -> Vec<usize> {
        (0..self.list.len())
            .filter(|&i| {
                let p = &self.list[i];
                let (cx, cy) = p.centre();
                p.here(building, layer)
                    && (cx - player.0).abs() <= TALK_REACH
                    && (cy - player.1).abs() <= TALK_REACH
            })
            .collect()
    }

    pub fn by_slot(&self, slot: usize) -> Option<usize> {
        self.list.iter().position(|p| p.slot == slot)
    }

    /// One main-loop update. Every 4 updates the schedules run
    /// (`$1E56`); each update a quarter of the people act (`$3082`):
    /// walkers step toward their route point (`$30FE`), wanderers stroll
    /// (`$36A4`), fighters animate. Standing people stay put.
    pub fn update(
        &mut self,
        update: u64,
        hour: u8,
        rand: &mut impl FnMut() -> u16,
        ground: &impl Ground,
    ) {
        if update % PEOPLE_PER_PASS == 0 {
            self.run_schedules(hour, false, ground);
        }
        let group = (update % PEOPLE_PER_PASS) as usize;
        for i in 0..self.list.len() {
            let p = self.list[i];
            if p.gone || p.slot / SLOTS_PER_PASS != group {
                continue;
            }
            match p.state {
                WALKING => self.walk(i, hour, ground),
                WANDERING => self.wander(i, rand, ground),
                1 => self.list[i].frame = p.frame.wrapping_add(1),
                _ => {}
            }
        }
    }

    /// Runs the schedules at `hour` (`$1E6E` for every slot). A new day
    /// (hour 0) starts every schedule over (`$266E`). `catch_up` (a new
    /// or loaded game, `$53A4`) puts people straight where this hour's
    /// commands send them.
    pub fn run_schedules(&mut self, hour: u8, catch_up: bool, ground: &impl Ground) {
        if hour == 0 && self.hour.is_some_and(|h| h != 0) {
            for p in self.list.iter_mut() {
                p.pc = 0;
                p.target = None;
            }
        }
        self.hour = Some(hour);
        for i in 0..self.list.len() {
            self.run(i, hour, catch_up, ground);
        }
    }

    /// Starts every schedule over and catches up to `hour`.
    pub fn catch_up(&mut self, hour: u8, ground: &impl Ground) {
        for p in self.list.iter_mut() {
            p.pc = 0;
            p.target = None;
            p.sub = (0, 0);
        }
        self.hour = Some(hour);
        for i in 0..self.list.len() {
            self.run(i, hour, true, ground);
        }
    }

    /// One person's schedule (`$1E6E`): commands for hours gone by are
    /// skipped, a later hour waits, this hour's commands run until one
    /// starts a walk.
    fn run(&mut self, i: usize, hour: u8, catch_up: bool, ground: &impl Ground) {
        let slot = self.list[i].slot;
        if self
            .schedules
            .scripts
            .get(slot)
            .map_or(true, |s| s.is_empty())
            || self.list[i].gone
        {
            return;
        }
        loop {
            let p = &self.list[i];
            if !catch_up && p.state == WALKING {
                return;
            }
            let Some(c) = self.schedules.scripts[slot].get(p.pc).copied() else {
                return;
            };
            if hour > c.hour {
                self.list[i].pc += 1;
                continue;
            }
            if hour < c.hour {
                return;
            }
            match c.op {
                Op::Class(class) => self.set_class(i, class),
                Op::Place(n) => {
                    if let Some(pl) = self.schedules.places.get(n as usize).copied() {
                        let q = &mut self.list[i];
                        q.x = pl.x as i64;
                        q.y = pl.y as i64;
                        q.home = (q.x, q.y);
                        q.sub = (0, 0);
                        // The Amiga leaves building and floor alone;
                        // tol settles them from the map.
                        let (b, l) = (q.building, q.layer);
                        match ground.building(q.x, q.y) {
                            Some((nb, _)) if nb == b => q.layer = l,
                            Some((nb, nl)) => (q.building, q.layer) = (nb, nl),
                            None => (q.building, q.layer) = (-1, 3),
                        }
                        self.set_class(i, pl.class);
                    }
                }
                Op::Walk(w) => {
                    let Some(pt) = self.schedules.points.get(&w).copied() else {
                        self.list[i].pc += 1;
                        continue;
                    };
                    let q = &mut self.list[i];
                    if catch_up {
                        // `$1FCE`: straight there.
                        q.target = None;
                        q.x = pt.x as i64;
                        q.y = pt.y as i64;
                        q.home = (q.x, q.y);
                        q.building = pt.building as i16;
                        q.layer = if pt.building < 0 { 3 } else { pt.layer as i16 };
                        q.frame = 0;
                        q.dir = 0;
                        q.sub = (0, 0);
                        q.state = STANDING;
                    } else if q.target.is_some() {
                        // Still on the way to the last point: try later.
                        return;
                    } else {
                        q.target = Some(pt);
                        q.sub = (0, 0);
                        q.state = WALKING;
                        q.frame = 0;
                        q.dir = 0;
                    }
                }
                Op::State(s) => {
                    let q = &mut self.list[i];
                    q.state = s as i16;
                    q.home = (q.x, q.y);
                    q.steps = 0;
                }
                Op::Nothing => {}
            }
            self.list[i].pc += 1;
        }
    }

    /// Command 1 (`$2036`): kind (bits 0-4) and facing (bits 5-6, in the
    /// game's down, up, left, right order); the person stands.
    fn set_class(&mut self, i: usize, class: u8) {
        let q = &mut self.list[i];
        q.kind = class & 0x1F;
        q.dir = (class >> 5) & 3;
        q.frame = 0;
        q.state = STANDING;
    }

    /// The new building and floor after a step (`$32B2`): the building
    /// whose placement holds the tile, on the route point's floor when it
    /// names a building, else the building's entry floor; outdoors floor 3.
    fn settle(q: &mut Person, ground: &impl Ground) {
        match ground.building(q.x, q.y) {
            Some((b, entry)) => {
                q.building = b;
                q.layer = match q.target {
                    Some(t) if t.building >= 0 => t.layer as i16,
                    _ => entry,
                };
            }
            None => {
                q.building = -1;
                q.layer = 3;
            }
        }
    }

    /// A walker's step toward the route point (`$30FE`): rows first, then
    /// columns, onto passable ground (`$337C`). Blocked on screen, they
    /// wait; off screen they are put at the point. There, they stand and
    /// the schedule goes on (`$3162`).
    fn walk(&mut self, i: usize, hour: u8, ground: &impl Ground) {
        let p = self.list[i];
        let Some(t) = p.target else {
            self.list[i].state = STANDING;
            return;
        };
        let (tx, ty) = (t.x as i64, t.y as i64);
        if (p.x, p.y) != (tx, ty) {
            let (dx, dy, dir) = if p.y != ty {
                (0, (ty - p.y).signum(), if ty > p.y { 0 } else { 1 })
            } else {
                ((tx - p.x).signum(), 0, if tx > p.x { 3 } else { 2 })
            };
            let edge: Vec<u8> = (0..3)
                .map(|k| {
                    let (ex, ey) = match (dx, dy) {
                        (0, 1) => (p.x + k, p.y + 3),
                        (0, _) => (p.x + k, p.y - 1),
                        (1, _) => (p.x + 3, p.y + k),
                        _ => (p.x - 1, p.y + k),
                    };
                    ground.attr(&p, ex, ey)
                })
                .collect();
            let free = edge.iter().all(|&a| a == edge[0] && walkable(a))
                && !ground.occupied(&p, p.x + dx, p.y + dy);
            let q = &mut self.list[i];
            if free {
                q.x += dx;
                q.y += dy;
                q.frame = if q.dir == dir {
                    q.frame.wrapping_add(1)
                } else {
                    0
                };
                q.dir = dir;
                Self::settle(q, ground);
            } else if ground.visible(&p) {
                q.dir = dir;
                return;
            } else {
                q.x = tx;
                q.y = ty;
                q.building = t.building as i16;
                q.layer = if t.building < 0 { 3 } else { t.layer as i16 };
            }
        }
        let q = &self.list[i];
        if (q.x, q.y) != (tx, ty) {
            return;
        }
        // Arrived: stand, and go on at once with the next command when
        // it is for the same hour as the walk, or for this hour.
        let q = &mut self.list[i];
        q.target = None;
        q.state = STANDING;
        q.home = (q.x, q.y);
        let script = &self.schedules.scripts[q.slot];
        let last =
            q.pc.checked_sub(1)
                .and_then(|k| script.get(k))
                .map(|c| c.hour);
        if let Some(next) = script.get(q.pc).map(|c| c.hour) {
            if Some(next) == last {
                self.run(i, next, false, ground);
            } else if next == hour {
                self.run(i, hour, false, ground);
            }
        }
    }

    /// A wanderer's half-tile step (`$36A4`): on along its facing while
    /// the edge ahead is open ground and steps are left, else a new count
    /// (7-15) and one of the three other directions, up to 5 tries.
    fn wander(&mut self, i: usize, rand: &mut impl FnMut() -> u16, ground: &impl Ground) {
        for _ in 0..5 {
            let p = self.list[i];
            let (dx, dy) = match p.dir {
                0 => (0, 1),
                1 => (0, -1),
                2 => (-1, 0),
                _ => (1, 0),
            };
            let free = p.steps > 0 && {
                let edge: Vec<u8> = (0..3)
                    .map(|k| match (dx, dy) {
                        (0, 1) => ground.attr(&p, p.x + k, p.y + 3),
                        (0, _) => ground.attr(&p, p.x + k, p.y - 1),
                        (1, _) => ground.attr(&p, p.x + 3, p.y + k),
                        _ => ground.attr(&p, p.x - 1, p.y + k),
                    })
                    .collect();
                edge.iter().all(|&a| a == 0)
                    && (p.x + dx - p.home.0).abs() <= WANDER_RANGE
                    && (p.y + dy - p.home.1).abs() <= WANDER_RANGE
                    && !ground.occupied(&p, p.x + dx, p.y + dy)
            };
            let q = &mut self.list[i];
            if free {
                q.steps -= 1;
                let (sx, sy) = (
                    q.sub.0 + dx as i8 * WANDER_STEP,
                    q.sub.1 + dy as i8 * WANDER_STEP,
                );
                q.sub = (sx.rem_euclid(8), sy.rem_euclid(8));
                if !(0..8).contains(&sx) {
                    q.x += dx;
                }
                if !(0..8).contains(&sy) {
                    q.y += dy;
                }
                q.frame = q.frame.wrapping_add(1);
                return;
            }
            let mut r = rand();
            while (r & 15) < 7 {
                r = rand();
            }
            q.steps = (r & 15) as u8;
            let mut d = rand() & 3;
            while d == 3 {
                d = rand() & 3;
            }
            // `$379E` and its siblings: the three directions other than
            // the current one.
            let others: Vec<u8> = (0..4).filter(|&k| k != q.dir).collect();
            q.dir = others[d as usize];
            q.frame = 0;
        }
        let q = &mut self.list[i];
        q.frame = q.frame.wrapping_add(1);
    }

    fn learn(&mut self, k: &Option<String>) {
        if let Some(k) = k {
            if !self.keywords.contains(k) {
                self.keywords.push(k.clone());
            }
        }
    }

    fn say(&mut self, line: &Line) -> Said {
        self.learn(&line.learn);
        (line.text.clone(), line.action)
    }

    /// Start talking (`$1B54`): the greeting the first time, then the
    /// chitchat line. Returns the line said.
    pub fn greet(&mut self, mem: &mut dyn Memory, slot: usize) -> Option<Said> {
        let t = mem.talk(slot)?;
        let line = if !mem.greeted(slot) {
            t.greeting.or(t.chitchat)
        } else {
            t.chitchat.or(t.greeting)
        }?;
        mem.set_greeted(slot);
        Some(self.say(&line))
    }

    /// Whether the person has a chitchat line (else only the greeting).
    pub fn has_chitchat(&self, mem: &dyn Memory, slot: usize) -> bool {
        mem.talk(slot).is_some_and(|t| t.chitchat.is_some())
    }

    /// Whether the greeting has not been said yet.
    pub fn greeting_due(&self, mem: &dyn Memory, slot: usize) -> bool {
        !mem.greeted(slot) && mem.talk(slot).is_some_and(|t| t.greeting.is_some())
    }

    /// The person's yes/no question, until it has been answered yes.
    pub fn question(&self, mem: &dyn Memory, slot: usize) -> Option<String> {
        if mem.asked(slot) {
            return None;
        }
        Some(mem.talk(slot)?.question?.text)
    }

    /// The reply to yes or no. A yes settles the question; after a no
    /// it can be asked again.
    pub fn answer(&mut self, mem: &mut dyn Memory, slot: usize, yes: bool) -> Option<Said> {
        let q = mem.talk(slot)?.question?;
        self.learn(&q.learn);
        if yes {
            mem.set_asked(slot);
        }
        let line = if yes { q.yes } else { q.no };
        Some(self.say(&line))
    }

    /// Keywords this person can answer that the player knows.
    pub fn topics(&self, mem: &dyn Memory, slot: usize) -> Vec<String> {
        let Some(t) = mem.talk(slot) else {
            return Vec::new();
        };
        t.topics
            .iter()
            .filter(|tp| self.keywords.contains(&tp.keyword))
            .map(|tp| tp.keyword.clone())
            .collect()
    }

    /// "Ask about <keyword>" (`$A784`). Once answered, the keyword is
    /// forgotten (`$B0D8`) before the answer's own keyword is learned
    /// (`$B108`) and its action runs, so each keyword is asked once
    /// unless someone tells it again.
    pub fn ask(&mut self, mem: &dyn Memory, slot: usize, keyword: &str) -> Option<Said> {
        let t = mem.talk(slot)?;
        let line = t
            .topics
            .iter()
            .find(|tp| tp.keyword == keyword)?
            .answer
            .clone();
        self.keywords.retain(|k| k != keyword);
        Some(self.say(&line))
    }

    /// What the person sells now.
    pub fn offer(&self, mem: &dyn Memory, slot: usize) -> Option<Offer> {
        mem.talk(slot)?.offer
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tol_amiga::objects::{NpcInit, Question, Topic};

    fn line(t: &str, learn: Option<&str>, action: Option<u16>) -> Line {
        Line {
            text: t.into(),
            learn: learn.map(String::from),
            action,
        }
    }

    fn objects() -> Objects {
        let npc = |slot, x, y, kind| NpcInit {
            slot,
            x,
            y,
            kind,
            dir: 0,
            layer: 1,
            building: 5,
            state: 2,
        };
        let mut talk = vec![None; 72];
        talk[6] = Some(Talk {
            greeting: Some(line("hello", Some("Topic A"), None)),
            chitchat: Some(line("busy", None, None)),
            question: Some(Question {
                text: "boots?".into(),
                learn: None,
                yes: line("good", None, Some(8)),
                no: line("ok", None, None),
            }),
            topics: vec![Topic {
                keyword: "Topic A".into(),
                answer: line("north", Some("Topic B"), None),
            }],
            offer: Some(Offer {
                text: "77 gold".into(),
                label: "Boots".into(),
                price: 77,
                item: 22,
            }),
        });
        let mut kind_cells = vec![[0u16; 4]; 32];
        kind_cells[0] = [1, 5, 13, 9];
        kind_cells[1] = [17; 4];
        kind_cells[2] = [22; 4];
        Objects {
            npcs: vec![npc(6, 10, 10, 1), npc(7, 30, 10, 2)],
            names: vec!["Person A".into(); 72],
            talk,
            kind_cells,
            ..Objects::default()
        }
    }

    #[test]
    fn conversation_flow() {
        let o = objects();
        let mut p = People::new(&o);
        let mut m = Flags {
            talk: o.talk.clone(),
            ..Flags::default()
        };
        assert_eq!(p.topics(&m, 6), Vec::<String>::new());
        assert!(p.has_chitchat(&m, 6) && p.greeting_due(&m, 6));
        assert_eq!(p.greet(&mut m, 6).unwrap().0, "hello");
        assert_eq!(
            p.greet(&mut m, 6).unwrap().0,
            "busy",
            "greeting once, then chitchat"
        );
        assert_eq!(p.topics(&m, 6), vec!["Topic A".to_string()]);
        assert_eq!(p.ask(&m, 6, "Topic A").unwrap().0, "north");
        assert!(p.keywords.contains(&"Topic B".to_string()));
        assert!(
            !p.keywords.contains(&"Topic A".to_string()),
            "an answered keyword is forgotten"
        );
        assert_eq!(p.question(&m, 6).as_deref(), Some("boots?"));
        assert_eq!(p.answer(&mut m, 6, false).unwrap(), ("ok".into(), None));
        assert!(p.question(&m, 6).is_some(), "asked again after a no");
        assert_eq!(p.answer(&mut m, 6, true).unwrap(), ("good".into(), Some(8)));
        assert_eq!(p.offer(&m, 6).unwrap().price, 77);
        assert!(p.question(&m, 6).is_none());
        assert!(!p.has_chitchat(&m, 7), "no record, no chitchat");
    }

    #[test]
    fn reach_and_cells() {
        let p = People::new(&objects());
        assert_eq!(p.near((11, 11), 5, 1), vec![0]);
        assert!(p.near((11, 11), 5, 2).is_empty(), "other floor");
        assert!(p.near((20, 11), 5, 1).is_empty());
        assert_eq!(p.cell(&p.list[0]), (17, 4));
        assert_eq!(p.cell(&p.list[1]), (22, 1), "last kind: one frame");
    }

    struct Flat {
        wall_x: i64,
        seen: bool,
    }
    impl Ground for Flat {
        fn attr(&self, _: &Person, x: i64, _: i64) -> u8 {
            u8::from(x == self.wall_x)
        }
        fn building(&self, _: i64, _: i64) -> Option<(i16, i16)> {
            None
        }
        fn visible(&self, _: &Person) -> bool {
            self.seen
        }
        fn occupied(&self, _: &Person, _: i64, _: i64) -> bool {
            false
        }
    }

    fn scheduled() -> People {
        use tol_amiga::schedules::Command;
        let mut p = People::new(&objects());
        let mut sc = Schedules {
            scripts: vec![Vec::new(); 72],
            ..Schedules::default()
        };
        let pt = |x, y| Point {
            x,
            y,
            layer: 3,
            building: -1,
        };
        sc.points.insert(0, pt(30, 20));
        sc.points.insert(8, pt(40, 20));
        sc.scripts[7] = vec![
            Command {
                hour: 5,
                op: Op::Walk(0),
            },
            Command {
                hour: 5,
                op: Op::Walk(8),
            },
            Command {
                hour: 5,
                op: Op::State(4),
            },
            Command {
                hour: 9,
                op: Op::Class(0x62),
            },
        ];
        p.schedules = sc;
        p
    }

    fn rng() -> impl FnMut() -> u16 {
        let mut r = 1u16;
        move || {
            r = r.wrapping_mul(25173).wrapping_add(13849);
            r
        }
    }

    #[test]
    fn schedules_walk_the_route_then_wander() {
        let mut p = scheduled();
        let g = Flat {
            wall_x: -9,
            seen: true,
        };
        let mut rand = rng();
        p.catch_up(4, &g);
        for t in 0..400 {
            p.update(t, 4, &mut rand, &g);
        }
        let q = p.list[1];
        assert_eq!((q.x, q.y, q.state), (30, 10, 2), "nothing before hour 5");
        assert_eq!(
            (p.list[0].x, p.list[0].y),
            (10, 10),
            "standing people stay put"
        );
        let mut reached_first = false;
        for t in 400..800 {
            p.update(t, 5, &mut rand, &g);
            let q = p.list[1];
            reached_first |= (q.x, q.y) == (30, 20);
            if q.state == WANDERING {
                break;
            }
        }
        let q = p.list[1];
        assert!(reached_first, "rows first, then on to the next point");
        assert_eq!((q.x, q.y, q.state), (40, 20, WANDERING));
        for t in 800..20_000 {
            p.update(t, 5, &mut rand, &g);
        }
        let q = p.list[1];
        assert!((q.x - 40).abs() <= WANDER_RANGE && (q.y - 20).abs() <= WANDER_RANGE);
        assert_ne!((q.x, q.y), (40, 20), "wanderers move");
        p.update(20_000, 9, &mut rand, &g);
        let q = p.list[1];
        assert_eq!(
            (q.kind, q.dir, q.state),
            (2, 3, STANDING),
            "class 0x62: kind 2 facing right"
        );
        // Catching up (a new or loaded game) runs the whole hour at once.
        p.catch_up(5, &g);
        let q = p.list[1];
        assert_eq!(
            (q.x, q.y, q.state),
            (40, 20, WANDERING),
            "catch-up: put at the last point"
        );
    }

    #[test]
    fn blocked_walkers_wait_on_screen_and_skip_off_screen() {
        let mut p = scheduled();
        let mut rand = rng();
        // A wall across the route: the walker waits while seen ...
        let g = Flat {
            wall_x: 35,
            seen: true,
        };
        p.list[1].y = 20;
        for t in 0..400 {
            p.update(t, 5, &mut rand, &g);
        }
        assert_eq!((p.list[1].x, p.list[1].state), (32, WALKING));
        // ... and is put at the point when out of sight.
        let g = Flat {
            wall_x: 35,
            seen: false,
        };
        for t in 400..800 {
            p.update(t, 5, &mut rand, &g);
        }
        assert_eq!(p.list[1].state, WANDERING);
    }
    #[test]
    fn idle_frames_cycle_for_standing_idle_kinds() {
        let mut p = Person {
            slot: 6,
            x: 0,
            y: 0,
            home: (0, 0),
            kind: INNKEEPER,
            dir: 0,
            layer: 1,
            building: 0,
            gone: false,
            frame: 0,
            state: STANDING,
            pc: 0,
            target: None,
            steps: 0,
            sub: (0, 0),
            flash: 0,
        };
        // The innkeeper: five frames, each held IDLE_FRAME_UPDATES.
        let seen: Vec<usize> = (0..5)
            .map(|k| idle_frame(&p, 5, k * IDLE_FRAME_UPDATES).unwrap())
            .collect();
        let mut sorted = seen.clone();
        sorted.sort();
        assert_eq!(sorted, [0, 1, 2, 3, 4], "{seen:?}");
        assert_eq!(idle_frame(&p, 5, 5 * IDLE_FRAME_UPDATES), Some(seen[0]));
        // Walking, fighting or wandering people keep their own frames.
        for st in [WALKING, 1, WANDERING, 3] {
            p.state = st;
            assert_eq!(idle_frame(&p, 5, 0), None);
        }
        p.state = STANDING;
        // Kinds with walk frames, and kinds with one frame, stay put.
        p.kind = 29;
        assert_eq!(idle_frame(&p, 2, 0), None);
        p.kind = 12;
        assert_eq!(idle_frame(&p, 1, 0), None);
        p.kind = 2;
        assert!(idle_frame(&p, 3, 0).is_some());
    }
}

#[cfg(test)]
mod castle_guard_tests {
    use super::*;

    #[test]
    fn moving_castle_guards_use_the_guards_walk_frames() {
        let mut kind_cells = vec![[0u16; 4]; 32];
        kind_cells[26] = [115, 121, 119, 117];
        kind_cells[27] = [123; 4];
        let mut kind_frames = vec![1u8; 32];
        kind_frames[26] = 2;
        let people = People {
            kind_cells,
            kind_frames,
            ..People::default()
        };
        let guard = |kind: u8, dir: u8, frame: u8, state: i16| Person {
            slot: 0x26,
            x: 0,
            y: 0,
            home: (0, 0),
            kind,
            dir,
            layer: 1,
            building: 18,
            gone: false,
            frame,
            state,
            pc: 0,
            target: None,
            steps: 0,
            sub: (0, 0),
            flash: 0,
        };
        // Standing: its own front-facing cell.
        assert_eq!(people.sprite_cell(&guard(27, 0, 0, STANDING)), 123);
        // Wandering, walking and fighting: the walk frames of its facing.
        for state in [WALKING, 1, WANDERING] {
            let seen: std::collections::BTreeSet<usize> = (0..4u8)
                .map(|f| people.sprite_cell(&guard(27, 3, f, state)))
                .collect();
            assert_eq!(seen, [117, 118].into_iter().collect(), "state {state}");
            assert_eq!(people.sprite_cell(&guard(27, 1, 1, state)), 122);
            assert_eq!(people.sprite_cell(&guard(27, 2, 0, state)), 119);
        }
        // Other kinds are unchanged.
        assert_eq!(people.sprite_cell(&guard(26, 0, 1, WALKING)), 116);
    }
}
