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

    /// Where the main menu's first page goes, beside the picture.
    pub(crate) fn title_layout(&self, f: &Frame) -> ((usize, usize), (usize, usize)) {
        let (_, _, w, _) = SCENE;
        let menu_w = 16 * 6 + 20;
        let gap = 10;
        let x0 = f.w.saturating_sub(w + gap + menu_w) / 2;
        let y0 = (f.h.saturating_sub(SCENE.3) / 2 + 12).min(f.h.saturating_sub(SCENE.3));
        ((x0, y0), (x0 + w + gap, y0 + 14))
    }

    pub(crate) fn draw_title(&mut self, f: &mut Frame) {
        f.fill_rect(0, 0, f.w, f.h, [14, 12, 24]);
        let hero_page = self.menu.top().is_some_and(|s| s.page == Page::NewGame);
        let (picture, scene) = if hero_page {
            (HERO_PICTURE, HERO_SCENE)
        } else {
            (LANDSCAPE.0, SCENE)
        };
        let ((px, py), at) = self.title_layout(f);
        match self.world.intro.get(picture) {
            Some(p) => blit(f, p, scene, px, py),
            None => f.fill_rect(px, py, scene.2, scene.3, [30, 40, 70]),
        }
        self.menu.at = Some(at);
        big_text(f, py.saturating_sub(26), "TIMES OF LORE", [255, 220, 120]);
        let sub = "Amiga graphics - NES improvements";
        f.text(
            f.w.saturating_sub(sub.len() * 6) / 2,
            py.saturating_sub(10),
            sub,
            [170, 160, 200],
        );
        self.menu.draw(f);
    }
}

/// Copies the `(x, y, w, h)` part of `p` to (dx, dy) of `f`.
fn blit(f: &mut Frame, p: &Frame, r: (usize, usize, usize, usize), dx: usize, dy: usize) {
    let (sx, sy, w, h) = r;
    for y in 0..h.min(p.h.saturating_sub(sy)) {
        for x in 0..w.min(p.w.saturating_sub(sx)) {
            let si = ((sy + y) * p.w + sx + x) * 3;
            f.put(dx + x, dy + y, [p.px[si], p.px[si + 1], p.px[si + 2]]);
        }
    }
}

/// Text at twice the size, centred.
fn big_text(f: &mut Frame, y: usize, s: &str, c: [u8; 3]) {
    let mut t = Frame::new(s.len() * 6, 8);
    t.text(0, 0, s, [255, 255, 255]);
    let x0 = f.w.saturating_sub(t.w * 2) / 2;
    for ty in 0..t.h {
        for tx in 0..t.w {
            if t.px[(ty * t.w + tx) * 3] != 0 {
                for (ox, oy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    f.put(x0 + tx * 2 + ox, y + ty * 2 + oy, c);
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
    fn big_text_draws_inside_small_frames() {
        let mut f = Frame::new(40, 20);
        big_text(&mut f, 2, "TIMES OF LORE", [255, 0, 0]);
        assert!(f.px.contains(&255));
    }
}
