//! The main menu: Continue, New game (choose the hero), Load game,
//! Settings and Quit, over a picture from the player's own
//! `AMERICAN.GRA` (the intro's landscape), with the Amiga title song
//! (`M_TUNE1`). New game plays the intro (`intro.rs`); the hero list
//! here is only used when the intro pictures cannot be read.

use crate::menu::{Action, Item, Page};
use crate::save::{play_time, Slot};
use crate::world::Frame;
use crate::Game;

/// The intro picture with the landscape (`AMERICAN.GRA` picture 0) and
/// its framed scene: x, y, width, height.
const LANDSCAPE: (usize, usize) = (0, 0);
const SCENE: (usize, usize, usize, usize) = (16, 20, 172, 103);
/// The intro screen where the hero is chosen (`AMERICAN.GRA` picture 7)
/// and its framed scene of the three heroes.
const HERO_PICTURE: usize = 7;
const HERO_SCENE: (usize, usize, usize, usize) = (72, 12, 171, 98);
/// The heroes, in the game's character order (`CHARACT0-2`).
pub const HEROES: [(&str, &str); 3] = [
    ("Knight", "armoured and steady"),
    ("Valkyrie", "a warrior maiden from the north"),
    ("Barbarian", "raw strength from the wild lands"),
];

impl Game {
    /// Shows the main menu (at start-up, and "Quit to main menu").
    pub(crate) fn show_title(&mut self) {
        self.title = true;
        self.menu.close();
        self.state.dialogue = None;
        self.open_menu(Page::Title);
    }

    /// The newest save the player may go back to (with Classic rules,
    /// the inn save only).
    pub(crate) fn newest_save(&self) -> Option<Slot> {
        let d = self.saves.as_ref()?;
        let slots: Vec<Slot> = if self.settings.save_anywhere {
            Slot::all()
        } else {
            vec![Slot::Inn]
        };
        slots
            .into_iter()
            .filter(|&sl| d.read(sl).is_ok())
            .filter_map(|sl| {
                let t = std::fs::metadata(d.path(sl)).ok()?.modified().ok()?;
                Some((t, sl))
            })
            .max_by_key(|&(t, _)| t)
            .map(|(_, sl)| sl)
    }

    pub(crate) fn title_items(&self, page: Page) -> (String, Vec<Item>) {
        match page {
            Page::NewGame => (
                "Choose your hero".into(),
                HEROES
                    .iter()
                    .enumerate()
                    .map(|(i, (name, help))| Item::new(*name, Action::NewGame(i)).help(*help))
                    .collect(),
            ),
            _ => {
                let newest = self.newest_save();
                let cont = match newest.and_then(|sl| self.saves.as_ref()?.read(sl).ok()) {
                    Some(g) => Item::new("Continue", Action::Continue).help(format!(
                        "{} - {}",
                        g.place,
                        play_time(g.play_ticks)
                    )),
                    None => Item::new("Continue", Action::Continue)
                        .enabled(false)
                        .help("no saved game yet"),
                };
                let items = vec![
                    cont,
                    Item::new("New game", Action::Intro)
                        .help("start the adventure: choose your hero"),
                    Item::new("Load game", Action::Open(Page::Load)).help("choose a saved game"),
                    Item::new("Settings", Action::Open(Page::Settings)),
                    Item::new("Quit", Action::Quit),
                ];
                ("Main menu".into(), items)
            }
        }
    }

    /// Carries on from the newest save.
    pub(crate) fn continue_game(&mut self) {
        if let Some(sl) = self.newest_save() {
            self.load_from(sl);
            self.title = false;
            self.menu.close();
        }
    }

    /// A fresh game with hero `character`.
    pub(crate) fn new_game(&mut self, character: usize) {
        self.character = character.min(2);
        self.combat = crate::combat::Combat::new(crate::combat_rules(&self.settings));
        self.attack = 0;
        self.visited.clear();
        self.explored = crate::map::Explored::default();
        self.prince_visited = false;
        self.journal_clues.clear();
        self.conversation.clear();
        self.journal_asked.clear();
        self.map = None;
        self.play_ticks = 0;
        self.hunger = crate::HUNGER_START;
        self.state = crate::State::default();
        self.place_at_start();
        self.reset_objects();
        self.people_catch_up();
        self.update_visited();
        self.title = false;
        self.menu.close();
        self.state.say(format!(
            "{}: you wake upstairs in the Eralan inn.",
            HEROES[self.character].0
        ));
    }

    /// Puts the player where a new game starts (`$5A34`): upstairs in
    /// the Eralan inn, facing up, with the leaving count of a night at
    /// the inn. Without the start in `AM-GAME`, the old outdoor start.
    pub(crate) fn place_at_start(&mut self) {
        use crate::game::{Facing, Player, TILE_PX};
        self.state.inside = None;
        self.state.exit = None;
        if let Some(st) = self.world.lore.start {
            let (cx, cy) = st.centre();
            self.player = Player::new(cx * TILE_PX + TILE_PX / 2, cy * TILE_PX + TILE_PX / 2);
            self.player.facing = Facing::Up;
            let slot = st.building as usize;
            if let Some(i) = self
                .world
                .placements
                .list
                .iter()
                .position(|p| p.slot == slot)
            {
                self.state.inside = Some(crate::world::Inside {
                    placement: i,
                    layer: (st.floor as usize ^ 3).min(self.world.layers(i).saturating_sub(1)),
                });
                let way = match st.way_in {
                    0 => Some(Facing::Up),
                    4 => Some(Facing::Left),
                    _ => None,
                };
                self.state.exit = way.map(|f| (f, st.exit_count as i32 * 4));
            }
            return;
        }
        let (x, y) = crate::DEFAULT_START;
        let (x, y) = crate::game::nearest_free(
            x,
            y,
            256,
            &crate::WorldTerrain {
                world: &self.world,
                state: &mut crate::State::default(),
                bodies: Vec::new(),
                npc_centres: Vec::new(),
                plot: None,
            },
        )
        .unwrap_or((x, y));
        self.player = Player::new(x, y);
    }

    /// Where the main menu box sits over the full-screen Amiga opening art:
    /// tucked slightly right of centre so the castle and mountains stay
    /// unobstructed on the left, and below the top title banner.
    pub(crate) fn title_menu_pos(&self, f: &Frame) -> (usize, usize) {
        let banner_bottom = title_banner_bounds(f).1;
        let menu_w = 16 * 6 + 20;
        let menu_h = 5 * 10 + 24 + 10;
        let mx = ((f.w * 2) / 3)
            .saturating_sub(menu_w / 2)
            .min(f.w.saturating_sub(menu_w + 8));
        let body_top = banner_bottom + 6;
        let my = body_top + f.h.saturating_sub(body_top + menu_h + 18) / 2;
        (mx, my)
    }

    pub(crate) fn draw_title(&mut self, f: &mut Frame) {
        let top_page = self.menu.top().map(|s| s.page);
        let hero_page = top_page == Some(Page::NewGame);
        let on_root = matches!(top_page, Some(Page::Title | Page::NewGame) | None);
        let (picture, scene) = if hero_page {
            (HERO_PICTURE, HERO_SCENE)
        } else {
            (LANDSCAPE.0, SCENE)
        };
        match self.world.intro.get(picture) {
            Some(p) => blit_cover(f, p, scene),
            None => draw_fallback_bg(f),
        }
        self.menu.at = Some(self.title_menu_pos(f));
        if on_root {
            let (banner_y, banner_bottom) = title_banner_bounds(f);
            let banner_h = banner_bottom.saturating_sub(banner_y);
            f.fill_rect_alpha(0, banner_y, f.w, banner_h, [10, 8, 20], 165);
            f.fill_rect_alpha(0, banner_y, f.w, 1, [215, 185, 100], 180);
            f.fill_rect_alpha(
                0,
                banner_bottom.saturating_sub(1),
                f.w,
                1,
                [215, 185, 100],
                180,
            );

            let scale = if f.w >= 500 { 3 } else { 2 };
            let title_y = banner_y + 5;
            scaled_text_shadow(f, title_y, "TIMES OF LORE", scale, [255, 224, 128]);
            let sub = "Amiga graphics - NES improvements";
            let sub_x = f.w.saturating_sub(sub.len() * 6) / 2;
            let sub_y = title_y + 8 * scale + 3;
            f.text(sub_x + 1, sub_y + 1, sub, [12, 10, 20]);
            f.text(sub_x, sub_y, sub, [220, 210, 238]);
        }
        self.menu.draw(f);
    }
}

/// Top and bottom y-coordinates of the title banner strip.
fn title_banner_bounds(f: &Frame) -> (usize, usize) {
    let scale = if f.w >= 500 { 3 } else { 2 };
    let y0 = if f.h >= 300 { 16 } else { 8 };
    let h = 5 + 8 * scale + 3 + 8 + 5;
    (y0, (y0 + h).min(f.h))
}

/// Scales the `(x, y, w, h)` crop of `p` to cover all of `f` (nearest
/// neighbour, preserving aspect ratio and centring the crop).
fn blit_cover(f: &mut Frame, p: &Frame, r: (usize, usize, usize, usize)) {
    let (sx0, sy0, sw, sh) = r;
    let sw = sw.min(p.w.saturating_sub(sx0));
    let sh = sh.min(p.h.saturating_sub(sy0));
    if f.w == 0 || f.h == 0 || sw == 0 || sh == 0 {
        return;
    }
    let scale = (f.w as f64 / sw as f64).max(f.h as f64 / sh as f64);
    let vis_w = f.w as f64 / scale;
    let vis_h = f.h as f64 / scale;
    let ox = sx0 as f64 + (sw as f64 - vis_w) * 0.5;
    let oy = sy0 as f64 + (sh as f64 - vis_h) * 0.5;
    let max_x = sx0 + sw - 1;
    let max_y = sy0 + sh - 1;
    for y in 0..f.h {
        let sy = ((oy + (y as f64 + 0.5) / scale) as usize).clamp(sy0, max_y);
        let row_src = sy * p.w;
        let row_dst = y * f.w;
        for x in 0..f.w {
            let sx = ((ox + (x as f64 + 0.5) / scale) as usize).clamp(sx0, max_x);
            let si = (row_src + sx) * 3;
            let di = (row_dst + x) * 3;
            f.px[di..di + 3].copy_from_slice(&p.px[si..si + 3]);
        }
    }
}

/// Graceful fallback background when Amiga intro art is not loaded.
fn draw_fallback_bg(f: &mut Frame) {
    let denom = f.h.max(1);
    for y in 0..f.h {
        let t = (y * 255) / denom;
        let c = [
            (14 + (t * 14) / 255) as u8,
            (12 + (t * 16) / 255) as u8,
            (26 + (t * 32) / 255) as u8,
        ];
        f.fill_rect(0, y, f.w, 1, c);
    }
}

/// Centred text drawn at integer `scale` with a crisp dark drop shadow.
fn scaled_text_shadow(f: &mut Frame, y: usize, s: &str, scale: usize, c: [u8; 3]) {
    let scale = scale.max(1);
    let mut t = Frame::new(s.len() * 6, 8);
    t.text(0, 0, s, [255, 255, 255]);
    let x0 = f.w.saturating_sub(t.w * scale) / 2;
    let shadow = [12, 10, 20];
    for (pass_c, off) in [(shadow, 1usize), (c, 0usize)] {
        for ty in 0..t.h {
            for tx in 0..t.w {
                if t.px[(ty * t.w + tx) * 3] != 0 {
                    for oy in 0..scale {
                        for ox in 0..scale {
                            f.put(
                                x0 + tx * scale + ox + off,
                                y + ty * scale + oy + off,
                                pass_c,
                            );
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hero_names_follow_the_character_order() {
        assert_eq!(HEROES.map(|h| h.0), ["Knight", "Valkyrie", "Barbarian"]);
    }

    #[test]
    fn scaled_text_draws_inside_small_frames() {
        let mut f = Frame::new(40, 20);
        scaled_text_shadow(&mut f, 2, "TIMES OF LORE", 2, [255, 0, 0]);
        assert!(f.px.contains(&255));
    }

    #[test]
    fn blit_cover_and_fallback_handle_all_view_sizes() {
        let mut src = Frame::new(320, 200);
        src.fill_rect(16, 20, 172, 103, [40, 120, 200]);
        for (w, h) in [(320, 200), (384, 216), (640, 400), (768, 432)] {
            let mut f = Frame::new(w, h);
            blit_cover(&mut f, &src, SCENE);
            assert_eq!(&f.px[..3], &[40, 120, 200]);
            let last = (w * h - 1) * 3;
            assert_eq!(&f.px[last..last + 3], &[40, 120, 200]);

            let mut fb = Frame::new(w, h);
            draw_fallback_bg(&mut fb);
            assert!(fb.px.iter().any(|&v| v > 0));
        }
    }
}
