//! Game logic that needs no game data: player movement with collision,
//! and the camera. Units are world pixels; the game runs at a fixed 50
//! ticks per second, like the PAL Amiga.

/// Logical screen size (the Amiga's low-resolution screen).
pub const VIEW_W: usize = 320;
pub const VIEW_H: usize = 200;
/// Fixed update rate.
pub const TICKS_PER_SECOND: u32 = 50;
/// Walking speed in pixels per tick.
pub const SPEED: i64 = 2;
/// The player's collision box around the feet point (x, y): `FOOT_W`
/// pixels wide, `FOOT_H` pixels tall, ending at y.
pub const FOOT_W: i64 = 12;
pub const FOOT_H: i64 = 6;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Player {
    /// Feet position in world pixels.
    pub x: i64,
    pub y: i64,
    pub facing: Facing,
    /// Counts ticks while walking, for the walk animation.
    pub walk: u32,
}

impl Player {
    pub fn new(x: i64, y: i64) -> Player {
        Player {
            x,
            y,
            facing: Facing::Down,
            walk: 0,
        }
    }

    /// Whether the feet box at (x, y) only touches walkable ground.
    pub fn fits(x: i64, y: i64, walkable: &impl Fn(i64, i64) -> bool) -> bool {
        let (l, r) = (x - FOOT_W / 2, x + FOOT_W / 2 - 1);
        let (t, b) = (y - FOOT_H, y - 1);
        walkable(l, t) && walkable(r, t) && walkable(l, b) && walkable(r, b)
    }

    /// One tick of movement. Each axis moves separately so the player
    /// slides along walls. Returns true if the player moved.
    pub fn step(&mut self, input: Input, walkable: &impl Fn(i64, i64) -> bool) -> bool {
        let dx = input.dx.signum() as i64;
        let dy = input.dy.signum() as i64;
        if dx == 0 && dy == 0 {
            self.walk = 0;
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
        let mut moved = false;
        for _ in 0..SPEED {
            if dx != 0 && Self::fits(self.x + dx, self.y, walkable) {
                self.x += dx;
                moved = true;
            }
            if dy != 0 && Self::fits(self.x, self.y + dy, walkable) {
                self.y += dy;
                moved = true;
            }
        }
        if moved {
            self.walk = self.walk.wrapping_add(1);
        } else {
            self.walk = 0;
        }
        moved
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

/// Nearest point to (x, y) where the player fits, searching outwards in
/// 8-pixel rings up to `radius` pixels.
pub fn nearest_free(
    x: i64,
    y: i64,
    radius: i64,
    walkable: &impl Fn(i64, i64) -> bool,
) -> Option<(i64, i64)> {
    if Player::fits(x, y, walkable) {
        return Some((x, y));
    }
    let mut r = 8;
    while r <= radius {
        let mut best: Option<(i64, i64, i64)> = None;
        let mut k = -r;
        while k <= r {
            for (px, py) in [
                (x + k, y - r),
                (x + k, y + r),
                (x - r, y + k),
                (x + r, y + k),
            ] {
                if Player::fits(px, py, walkable) {
                    let d = (px - x).pow(2) + (py - y).pow(2);
                    if best.map_or(true, |b| d < b.2) {
                        best = Some((px, py, d));
                    }
                }
            }
            k += 8;
        }
        if let Some((px, py, _)) = best {
            return Some((px, py));
        }
        r += 8;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 16-pixel grid world with a wall column at cells x == 5.
    fn wall(x: i64, y: i64) -> bool {
        x >= 0 && y >= 0 && x < 320 && y < 320 && x / 16 != 5
    }

    #[test]
    fn walks_and_faces() {
        let mut p = Player::new(40, 40);
        assert!(p.step(Input { dx: 1, dy: 0 }, &wall));
        assert_eq!((p.x, p.y, p.facing), (42, 40, Facing::Right));
        assert!(p.step(Input { dx: 0, dy: -1 }, &wall));
        assert_eq!((p.x, p.y, p.facing), (42, 38, Facing::Up));
        assert!(!p.step(Input::default(), &wall));
        assert_eq!(p.walk, 0);
    }

    #[test]
    fn stops_at_walls_and_slides() {
        let mut p = Player::new(60, 100);
        for _ in 0..50 {
            p.step(Input { dx: 1, dy: 1 }, &wall);
        }
        // Wall starts at x = 80; the box's right edge is x + 5.
        assert_eq!(p.x, 74);
        assert_eq!(p.y, 200, "kept sliding down along the wall");
        assert!(!p.step(Input { dx: 1, dy: 0 }, &wall));
    }

    #[test]
    fn world_edges_block() {
        let mut p = Player::new(8, 8);
        for _ in 0..20 {
            p.step(Input { dx: -1, dy: -1 }, &wall);
        }
        assert_eq!((p.x, p.y), (6, 6));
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
    }

    #[test]
    fn finds_free_spot() {
        assert_eq!(nearest_free(40, 40, 64, &wall), Some((40, 40)));
        let (x, _) = nearest_free(88, 100, 64, &wall).unwrap();
        assert!(x <= 74 || x >= 102, "outside the wall: {x}");
        assert_eq!(nearest_free(88, 100, 64, &|_, _| false), None);
    }
}
