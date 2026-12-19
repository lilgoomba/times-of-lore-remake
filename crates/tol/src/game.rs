//! Game logic that needs no game data: player movement with the Amiga
//! game's tile collision rule, and the camera. Units are world pixels;
//! the game runs at a fixed 50 ticks per second, like the PAL Amiga.

use tol_amiga::maps::Attr;

/// Logical screen size (the Amiga's low-resolution screen).
pub const VIEW_W: usize = 320;
pub const VIEW_H: usize = 200;

/// Fixed update rate.
pub const TICKS_PER_SECOND: u32 = 50;
/// 50 Hz ticks per pass of the Amiga main loop (`$56EC`): it waits for
/// the next frame, then draws the 176x96 map window column by column
/// (`$6E3E`), which takes longer than a frame, so the world (monsters,
/// people, missiles, tile animation, the clock) moves about every third
/// frame. See docs/amiga-notes.md.
pub const UPDATE_TICKS: u64 = 3;
/// Walking speed in milli-pixels per tick: the Amiga moves the player
/// 4 pixels per main-loop pass (`$6184`), so 4/3 pixel per tick.
pub const WALK_PACE: i64 = 4000 / UPDATE_TICKS as i64;
/// Walking speed of [`Player::new`] (2 pixels per tick).
pub const SPEED: i64 = 2;
/// The walk ramp (Remastered, NES-style momentum): the first step is at
/// half speed, full speed after this many ticks of walking.
pub const RAMP_TICKS: u32 = 40;
/// Pixels walked per frame of the walk cycle.
pub const WALK_FRAME_PX: u32 = 6;
/// The player's body is 3x3 map tiles (24x24 pixels) around the tile
/// that contains its centre, as in `AM-GAME` (`$44D8` fills a 5x5 grid
/// of attributes around the player; the move code tests the three
/// tiles of the leading edge).
/// Map tile size in pixels.
pub const TILE_PX: i64 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Facing {
    Down,
    Up,
    Left,
    Right,
}

/// Movement input: each axis -1, 0 or 1.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Input {
    pub dx: i32,
    pub dy: i32,
}

/// What the player walks on: the tile attributes, and the game's
/// reaction to doors and stairs.
pub trait Terrain {
    /// Attribute value of the map tile at tile coordinates (tx, ty).
    fn attr(&self, tx: i64, ty: i64) -> u8;
    /// Called when the player moves onto a row of door or stairs tiles;
    /// returns whether the move goes ahead.
    fn trigger(&mut self, attr: Attr, tx: i64, ty: i64) -> bool;
}

/// Terrain without collision (`--free`).
pub struct Free;

impl Terrain for Free {
    fn attr(&self, _: i64, _: i64) -> u8 {
        0
    }
    fn trigger(&mut self, _: Attr, _: i64, _: i64) -> bool {
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Player {
    /// Centre of the body in world pixels.
    pub x: i64,
    pub y: i64,
    pub facing: Facing,
    /// Pixels walked since the player last stood still, for the walk
    /// animation.
    pub walk: u32,
    /// Speed in milli-pixels per tick.
    pub pace: i64,
    /// Whether to ramp up from half speed (NES-style momentum).
    pub ramp: bool,
    /// Ticks walked since the player last stood still (for the ramp).
    pub walking: u32,
    /// Milli-pixels carried over to the next tick.
    carry: i64,
}

/// The attribute shared by the three tiles at (tx, ty) + k * (sx, sy),
/// k = -1..=1, ignoring bit 3. When all three match, returns that
/// attribute; when they mix open ground with doorway/exit tiles (no
/// blocked tile, e.g. sliding sideways across a doorway threshold),
/// returns `Some(0)` so doorway alignment does not snag.
fn row_attr(t: &impl Terrain, tx: i64, ty: i64, sx: i64, sy: i64) -> Option<u8> {
    let v = [
        t.attr(tx - sx, ty - sy) & !0x08,
        t.attr(tx, ty) & !0x08,
        t.attr(tx + sx, ty + sy) & !0x08,
    ];
    if v[0] == v[1] && v[1] == v[2] {
        return Some(v[1]);
    }
    if v.iter()
        .all(|&a| matches!(Attr::from_value(a), Attr::Open | Attr::Door | Attr::Exit))
    {
        return Some(0);
    }
    None
}

impl Player {
    pub fn new(x: i64, y: i64) -> Player {
        Player {
            x,
            y,
            facing: Facing::Down,
            walk: 0,
            pace: SPEED * 1000,
            ramp: false,
            walking: 0,
            carry: 0,
        }
    }

    /// Tile containing the body centre.
    pub fn tile(&self) -> (i64, i64) {
        (self.x.div_euclid(TILE_PX), self.y.div_euclid(TILE_PX))
    }

    /// Whether a body centred on tile (tx, ty) stands on open ground.
    pub fn fits(tx: i64, ty: i64, t: &impl Terrain) -> bool {
        (-1..=1)
            .all(|dy| (-1..=1).all(|dx| Attr::from_value(t.attr(tx + dx, ty + dy)) == Attr::Open))
    }

    /// Moves one pixel along one axis. Crossing into a new tile column or
    /// row checks the three tiles of the body's new leading edge: they
    /// must share one attribute, which then decides (see [`Attr`]).
    fn nudge(&mut self, dx: i64, dy: i64, t: &mut impl Terrain) -> bool {
        let (ox, oy) = self.tile();
        let (nx, ny) = (self.x + dx, self.y + dy);
        let (tx, ty) = (nx.div_euclid(TILE_PX), ny.div_euclid(TILE_PX));
        if (tx, ty) != (ox, oy) {
            let (cx, cy, sx, sy) = if dx != 0 {
                (tx + dx, ty, 0, 1)
            } else {
                (tx, ty + dy, 1, 0)
            };
            let Some(a) = row_attr(t, cx, cy, sx, sy) else {
                // Wall levers (e.g. Ganestor inn basement, castle dungeon,
                // temple) are a single Attr::Door tile embedded in solid
                // Attr::Blocked wall tiles. Trigger the lever when bumped
                // while keeping movement blocked.
                for k in -1..=1 {
                    let (lx, ly) = (cx + k * sx, cy + k * sy);
                    if Attr::from_value(t.attr(lx, ly) & !0x08) == Attr::Door {
                        let prev = Attr::from_value(t.attr(lx - sx, ly - sy) & !0x08);
                        let next = Attr::from_value(t.attr(lx + sx, ly + sy) & !0x08);
                        if prev == Attr::Blocked && next == Attr::Blocked {
                            t.trigger(Attr::Door, lx, ly);
                            break;
                        }
                    }
                }
                return false;
            };
            let (ex, ey) = (cx, cy);
            let ok = match Attr::from_value(a) {
                Attr::Open => true,
                Attr::Blocked => false,
                Attr::Exit => {
                    t.trigger(Attr::Exit, ex, ey);
                    true
                }
                a @ (Attr::Door | Attr::StairsUp | Attr::StairsDown) => t.trigger(a, ex, ey),
            };
            if !ok {
                return false;
            }
        }
        self.x = nx;
        self.y = ny;
        true
    }

    /// Pixels to move this tick: the pace (ramped up from half speed
    /// with [`Player::ramp`]) plus what was carried over.
    fn pixels(&mut self) -> i64 {
        let pace = if self.ramp {
            let w = self.walking.min(RAMP_TICKS) as i64;
            self.pace * (RAMP_TICKS as i64 + w) / (2 * RAMP_TICKS as i64)
        } else {
            self.pace
        };
        self.walking = self.walking.saturating_add(1);
        self.carry += pace;
        let px = self.carry / 1000;
        self.carry %= 1000;
        px
    }

    /// Stands still: the walk cycle and the ramp start again.
    pub fn stop(&mut self) {
        self.walk = 0;
        self.walking = 0;
        self.carry = 0;
    }

    /// One tick of movement, each axis separately. Returns true if the
    /// player moved (or is walking but moves no whole pixel this tick).
    pub fn step(&mut self, input: Input, t: &mut impl Terrain) -> bool {
        let dx = input.dx.signum() as i64;
        let dy = input.dy.signum() as i64;
        if dx == 0 && dy == 0 {
            self.stop();
            return false;
        }
        self.facing = if dx < 0 {
            Facing::Left
        } else if dx > 0 {
            Facing::Right
        } else if dy < 0 {
            Facing::Up
        } else {
            Facing::Down
        };
        let px = self.pixels();
        if px == 0 {
            return self.walk > 0;
        }
        let mut moved = 0;
        for _ in 0..px {
            let mx = dx != 0 && self.nudge(dx, 0, t);
            let my = dy != 0 && self.nudge(0, dy, t);
            if mx || my {
                moved += 1;
            }
        }
        if moved > 0 {
            self.walk = self.walk.wrapping_add(moved);
        } else {
            self.walk = 0;
        }
        moved > 0
    }
}

impl Player {
    /// [`Player::step`] with corner assist (NES QoL item 9, a modern
    /// version): when a straight move is blocked but the way is open one
    /// or two tiles to the side (a corner, a gap, a doorway the body is
    /// not lined up with), the player slides sideways towards it instead
    /// of stopping dead. Diagonal moves already slide along walls.
    pub fn step_assisted(&mut self, input: Input, t: &mut impl Terrain, assist: bool) -> bool {
        let moved = self.step(input, t);
        if moved || !assist {
            return moved;
        }
        let dx = input.dx.signum() as i64;
        let dy = input.dy.signum() as i64;
        if (dx != 0) == (dy != 0) {
            return false;
        }
        let (tx, ty) = self.tile();
        let passable = |a: Option<u8>| a.is_some_and(|a| Attr::from_value(a) != Attr::Blocked);
        // Offsets (in tiles, across the direction of travel), nearest first;
        // on a tie, the side the body is already leaning to.
        let lean = if dx != 0 {
            self.y.rem_euclid(TILE_PX) >= TILE_PX / 2
        } else {
            self.x.rem_euclid(TILE_PX) >= TILE_PX / 2
        };
        let order: [i64; 4] = if lean { [1, -1, 2, -2] } else { [-1, 1, -2, 2] };
        for off in order {
            let open = if dx != 0 {
                // The edge column two tiles ahead, rows shifted by `off`,
                // and the column the body would slide through.
                passable(row_attr(t, tx + 2 * dx, ty + off, 0, 1))
                    && passable(row_attr(t, tx + dx, ty + off, 0, 1))
            } else {
                passable(row_attr(t, tx + off, ty + 2 * dy, 1, 0))
                    && passable(row_attr(t, tx + off, ty + dy, 1, 0))
            };
            if !open {
                continue;
            }
            let (sx, sy) = if dx != 0 {
                (0, off.signum())
            } else {
                (off.signum(), 0)
            };
            let mut moved = 0;
            for _ in 0..(self.pace / 1000).max(1) {
                if self.nudge(sx, sy, t) {
                    moved += 1;
                }
            }
            if moved > 0 {
                self.walk = self.walk.wrapping_add(moved);
                return true;
            }
        }
        false
    }
}

/// Top-left world pixel of a `view_w` x `view_h` view centred on (x, y),
/// kept inside a `world_w` x `world_h` world (centred if the world is
/// smaller than the view).
pub fn camera(x: i64, y: i64, world_w: i64, world_h: i64, view_w: i64, view_h: i64) -> (i64, i64) {
    let axis = |p: i64, world: i64, view: i64| {
        if world <= view {
            (world - view) / 2
        } else {
            (p - view / 2).clamp(0, world - view)
        }
    };
    (axis(x, world_w, view_w), axis(y, world_h, view_h))
}

/// Largest integer scale at which `w` x `h` fits into the window (at
/// least 1).
pub fn integer_scale(win_w: u32, win_h: u32, w: u32, h: u32) -> u32 {
    (win_w / w.max(1)).min(win_h / h.max(1)).max(1)
}

/// Largest aspect-preserving destination size for `w` x `h` inside a
/// `win_w` x `win_h` window (at least 1x1), used when anti-aliasing is
/// enabled so the frame fills the window cleanly without integer steps.
pub fn aspect_fit(win_w: u32, win_h: u32, w: u32, h: u32) -> (u32, u32) {
    let (w, h) = (w.max(1) as u64, h.max(1) as u64);
    let (ww, wh) = (win_w.max(1) as u64, win_h.max(1) as u64);
    if ww * h <= wh * w {
        (ww as u32, ((ww * h + w / 2) / w).max(1) as u32)
    } else {
        (((wh * w + h / 2) / h).max(1) as u32, wh as u32)
    }
}

/// Nearest tile centre to pixel (x, y) where the player's body stands
/// on open ground, searching outwards up to `radius` tiles.
pub fn nearest_free(x: i64, y: i64, radius: i64, t: &impl Terrain) -> Option<(i64, i64)> {
    let (cx, cy) = (x.div_euclid(TILE_PX), y.div_euclid(TILE_PX));
    let centre = |tx: i64, ty: i64| (tx * TILE_PX + TILE_PX / 2, ty * TILE_PX + TILE_PX / 2);
    for r in 0..=radius {
        let mut best: Option<(i64, i64, i64)> = None;
        for k in -r..=r {
            for (tx, ty) in [
                (cx + k, cy - r),
                (cx + k, cy + r),
                (cx - r, cy + k),
                (cx + r, cy + k),
            ] {
                if Player::fits(tx, ty, t) {
                    let d = (tx - cx).pow(2) + (ty - cy).pow(2);
                    if best.map_or(true, |b| d < b.2) {
                        best = Some((tx, ty, d));
                    }
                }
            }
        }
        if let Some((tx, ty, _)) = best {
            return Some(centre(tx, ty));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 40x40 tiles: a wall column at tx == 10, a door row at tx == 20
    /// (ty 10..=12), open elsewhere, blocked outside.
    struct Map {
        doors: u32,
        open_doors: bool,
    }

    impl Terrain for Map {
        fn attr(&self, tx: i64, ty: i64) -> u8 {
            if !(0..40).contains(&tx) || !(0..40).contains(&ty) || tx == 10 {
                1
            } else if tx == 20 && (10..=12).contains(&ty) {
                2
            } else if tx == 20 {
                1
            } else {
                0
            }
        }
        fn trigger(&mut self, a: Attr, _: i64, _: i64) -> bool {
            assert_eq!(a, Attr::Door);
            self.doors += 1;
            self.open_doors
        }
    }

    fn map() -> Map {
        Map {
            doors: 0,
            open_doors: true,
        }
    }

    #[test]
    fn walks_and_faces() {
        let mut m = map();
        let mut p = Player::new(44, 44);
        assert!(p.step(Input { dx: 1, dy: 0 }, &mut m));
        assert_eq!((p.x, p.y, p.facing), (46, 44, Facing::Right));
        assert!(p.step(Input { dx: 0, dy: -1 }, &mut m));
        assert_eq!((p.x, p.y, p.facing), (46, 42, Facing::Up));
        assert!(!p.step(Input::default(), &mut m));
        assert_eq!(p.walk, 0);
    }

    #[test]
    fn body_stops_two_tiles_before_a_wall() {
        let mut m = map();
        let mut p = Player::new(4 * 8 + 4, 100);
        for _ in 0..100 {
            p.step(Input { dx: 1, dy: 0 }, &mut m);
        }
        // Wall at tile 10: the body (tiles tx-1..=tx+1) stops with tx = 8.
        assert_eq!(p.tile().0, 8);
        assert_eq!(p.x, 8 * 8 + 7);
    }

    #[test]
    fn slides_along_walls_diagonally() {
        let mut m = map();
        let mut p = Player::new(60, 100);
        for _ in 0..40 {
            p.step(Input { dx: 1, dy: 1 }, &mut m);
        }
        assert_eq!(p.tile().0, 8);
        assert!(p.y > 150, "kept sliding down: {}", p.y);
    }

    #[test]
    fn doors_need_the_whole_body_aligned() {
        // Row ty = 11 lines the body (10..=12) up with the door.
        let mut m = map();
        let mut p = Player::new(16 * 8 + 4, 11 * 8 + 4);
        for _ in 0..40 {
            p.step(Input { dx: 1, dy: 0 }, &mut m);
        }
        assert!(m.doors > 0);
        assert!(p.tile().0 >= 20, "walked through: {:?}", p.tile());
        // One row lower, the edge mixes door and wall tiles: blocked.
        let mut m = map();
        let mut p = Player::new(16 * 8 + 4, 12 * 8 + 4);
        for _ in 0..40 {
            p.step(Input { dx: 1, dy: 0 }, &mut m);
        }
        assert_eq!(m.doors, 0);
        assert_eq!(p.tile().0, 18);
        // A refused door blocks.
        let mut m = Map {
            doors: 0,
            open_doors: false,
        };
        let mut p = Player::new(16 * 8 + 4, 11 * 8 + 4);
        for _ in 0..40 {
            p.step(Input { dx: 1, dy: 0 }, &mut m);
        }
        assert!(m.doors > 0);
        assert_eq!(p.tile().0, 18);
    }

    #[test]
    fn sideways_slide_across_exit_threshold_does_not_snag() {
        // A 3-tile exit mat (row 5, cols 4..=6) inside a wall: standing at
        // (5, 6) with the top edge touching row 5 (Exit) and rows 6..7 Open
        // must still allow sliding sideways across the threshold.
        struct Threshold;
        impl Terrain for Threshold {
            fn attr(&self, tx: i64, ty: i64) -> u8 {
                if ty == 5 && (4..=6).contains(&tx) {
                    5 // Attr::Exit
                } else if ty == 5 {
                    1 // wall
                } else {
                    0
                }
            }
            fn trigger(&mut self, _: Attr, _: i64, _: i64) -> bool {
                true
            }
        }
        let mut p = Player::new(6 * TILE_PX + 4, 6 * TILE_PX + 4);
        let mut m = Threshold;
        for _ in 0..8 {
            p.step_assisted(Input { dx: -1, dy: 0 }, &mut m, true);
        }
        assert_eq!(p.tile().0, 5, "should slide left across exit threshold");
    }

    #[test]
    fn corner_assist_lines_up_with_doors() {
        // One row too low for the door: blocked without assist (above),
        // slides up into line and walks through with it.
        let mut m = map();
        let mut p = Player::new(16 * 8 + 4, 12 * 8 + 4);
        for _ in 0..60 {
            p.step_assisted(Input { dx: 1, dy: 0 }, &mut m, true);
        }
        assert!(m.doors > 0);
        assert!(p.tile().0 >= 20, "walked through: {:?}", p.tile());
        // Without assist it is the plain rule.
        let mut m = map();
        let mut p = Player::new(16 * 8 + 4, 12 * 8 + 4);
        for _ in 0..60 {
            p.step_assisted(Input { dx: 1, dy: 0 }, &mut m, false);
        }
        assert_eq!(p.tile().0, 18);
        // Far from any opening, assist does nothing.
        let mut m = map();
        let mut p = Player::new(16 * 8 + 4, 30 * 8 + 4);
        for _ in 0..60 {
            p.step_assisted(Input { dx: 1, dy: 0 }, &mut m, true);
        }
        assert_eq!(p.tile(), (18, 30));
    }

    #[test]
    fn free_mode_ignores_terrain() {
        let mut p = Player::new(0, 0);
        for _ in 0..10 {
            p.step(Input { dx: -1, dy: -1 }, &mut Free);
        }
        assert_eq!((p.x, p.y), (-20, -20));
    }

    #[test]
    fn camera_centres_and_clamps() {
        assert_eq!(camera(1000, 1000, 4000, 4000, 320, 200), (840, 900));
        assert_eq!(camera(10, 10, 4000, 4000, 320, 200), (0, 0));
        assert_eq!(camera(3990, 3990, 4000, 4000, 320, 200), (3680, 3800));
        assert_eq!(camera(50, 50, 100, 100, 320, 200), (-110, -50));
    }

    #[test]
    fn scaling_is_integer() {
        assert_eq!(integer_scale(960, 600, 320, 200), 3);
        assert_eq!(integer_scale(1920, 1080, 320, 200), 5);
        assert_eq!(integer_scale(1000, 610, 320, 200), 3);
        assert_eq!(integer_scale(100, 100, 320, 200), 1);
        assert_eq!(aspect_fit(1920, 1080, 320, 200), (1728, 1080));
        assert_eq!(aspect_fit(1920, 1080, 384, 216), (1920, 1080));
        assert_eq!(aspect_fit(800, 800, 640, 400), (800, 500));
    }

    #[test]
    fn finds_free_spot() {
        let m = map();
        assert_eq!(nearest_free(44, 44, 8, &m), Some((44, 44)));
        let (x, _) = nearest_free(10 * 8, 100, 8, &m).unwrap();
        let tx = x / 8;
        assert!(tx <= 8 || tx >= 12, "outside the wall: {tx}");
        assert_eq!(nearest_free(-500, -500, 3, &m), None);
    }

    #[test]
    fn diagonal_walk_advances_animation_at_same_rate_as_cardinal() {
        for ramp in [false, true] {
            let mut p_card = Player::new(100, 100);
            let mut p_diag = Player::new(100, 100);
            p_card.ramp = ramp;
            p_diag.ramp = ramp;
            for _ in 0..60 {
                p_card.step(Input { dx: 1, dy: 0 }, &mut Free);
                p_diag.step(Input { dx: 1, dy: 1 }, &mut Free);
                assert_eq!(
                    p_diag.walk, p_card.walk,
                    "diagonal walk counter must match cardinal (ramp={ramp})"
                );
                assert_eq!(
                    (p_diag.walk / WALK_FRAME_PX) % 4,
                    (p_card.walk / WALK_FRAME_PX) % 4,
                    "diagonal walk animation frame must match cardinal (ramp={ramp})"
                );
            }
            assert!(p_diag.walk > 0);
        }
    }

    #[test]
    fn single_tile_wall_lever_triggers_when_bumped() {
        struct LeverWall {
            triggers: Vec<(i64, i64)>,
        }
        impl Terrain for LeverWall {
            fn attr(&self, tx: i64, ty: i64) -> u8 {
                if ty == 3 {
                    if tx == 10 {
                        2 // Attr::Door (1-tile lever)
                    } else {
                        1 // Attr::Blocked (solid wall)
                    }
                } else {
                    0
                }
            }
            fn trigger(&mut self, attr: Attr, tx: i64, ty: i64) -> bool {
                if attr == Attr::Door {
                    self.triggers.push((tx, ty));
                }
                false
            }
        }
        let mut wall = LeverWall {
            triggers: Vec::new(),
        };
        let mut p = Player::new(10 * TILE_PX + 4, 5 * TILE_PX + 4);
        for _ in 0..10 {
            p.step(Input { dx: 0, dy: -1 }, &mut wall);
        }
        assert!(
            wall.triggers.contains(&(10, 3)),
            "bumping 1-tile lever must trigger Attr::Door at (10, 3)"
        );
        assert_eq!(p.tile().1, 5, "player stays outside the solid wall");
    }
}
