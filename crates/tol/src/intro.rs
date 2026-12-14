//! The new-game intro, as `AM-START` plays it after the title: the story
//! pages (`AMERICAN.GRA` pictures 0-6, each with its own `M_TUNE2` song),
//! the hero choice (picture 7: Left/Right moves the highlight, fire
//! chooses), then the chosen hero's page (pictures 8-10, in silence), and
//! the game starts upstairs in the Eralan inn. The text is part of the
//! pictures, read from the player's own disk.
//!
//! Confirm (Space, Return, pad A) turns the page; Esc or B/Start skips
//! the story to the hero choice, and from there goes back to the main
//! menu.

use crate::audio::Place;
use crate::menu::{Nav, Page};
use crate::world::Frame;
use crate::Game;

/// The page with the hero choice.
pub const CHOOSE: usize = 7;
/// The last page (the Barbarian's).
pub const LAST: usize = CHOOSE + 3;

/// The highlight of the hero choice, in picture pixels. The Amiga moves
/// its two highlight sprites 48 pixels per hero (`$966`, `$9A2`: 24 steps
/// of `SPRxPOS`, from `$8878` at `$82A`); here a frame around the hero:
/// the Knight's is at x 82-134, y 14-108.
const HIGHLIGHT: (usize, usize, usize, usize) = (82, 14, 52, 94);
const HERO_STEP: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Intro {
    /// 0-6 story, 7 the hero choice, 8-10 the chosen hero.
    pub page: usize,
    /// The highlighted hero (`$C4C`: 0 Knight, 1 Valkyrie, 2 Barbarian).
    pub hero: usize,
}

impl Intro {
    /// The music: each story page has its own song, the hero choice keeps
    /// page 7's; the hero's page is silent (`$8EC` stops the replayer).
    pub fn place(&self) -> Place {
        if self.page <= CHOOSE {
            Place::Story(self.page as u8)
        } else {
            Place::Game
        }
    }
}

impl Game {
    /// "New game" on the main menu. Without the intro pictures, the
    /// main menu's own hero list.
    pub(crate) fn start_intro(&mut self) {
        if self.world.intro.len() > LAST {
            self.intro = Some(Intro::default());
        } else {
            self.open_menu(Page::NewGame);
        }
    }

    /// Jumps to a page (`--menu intro:N`).
    pub(crate) fn intro_page(&mut self, n: usize) {
        if let Some(i) = &mut self.intro {
            i.page = n.min(LAST);
            if i.page > CHOOSE {
                i.hero = i.page - CHOOSE - 1;
            }
        }
    }

    pub(crate) fn intro_nav(&mut self, n: Nav) {
        let Some(mut i) = self.intro else { return };
        match (n, i.page) {
            (Nav::Confirm, p) if p < CHOOSE => i.page += 1,
            (Nav::Confirm, CHOOSE) => i.page = CHOOSE + 1 + i.hero,
            (Nav::Confirm, _) => {
                self.intro = None;
                self.menu.close();
                self.new_game(i.hero);
                return;
            }
            (Nav::Back, p) if p < CHOOSE => i.page = CHOOSE,
            (Nav::Back, CHOOSE) => {
                self.intro = None;
                return;
            }
            (Nav::Back, _) => i.page = CHOOSE,
            (Nav::Left | Nav::Up, CHOOSE) => i.hero = i.hero.saturating_sub(1),
            (Nav::Right | Nav::Down, CHOOSE) => i.hero = (i.hero + 1).min(2),
            _ => {}
        }
        self.intro = Some(i);
    }

    pub(crate) fn draw_intro(&self, f: &mut Frame) {
        f.fill_rect(0, 0, f.w, f.h, [0, 0, 0]);
        let Some(i) = self.intro else { return };
        let Some(p) = self.world.intro.get(i.page) else {
            return;
        };
        let (x0, y0, s) = crate::ending::draw_picture(f, p);
        if i.page == CHOOSE {
            let (hx, hy, hw, hh) = HIGHLIGHT;
            let px = |v: usize| (v as f64 * s) as usize;
            let x = x0 + px(hx + HERO_STEP * i.hero);
            let (y, w, h) = (y0 + px(hy), px(hw), px(hh));
            let c = [255, 230, 120];
            for t in 0..s.max(1.0) as usize {
                f.fill_rect(x + t, y, 1, h, c);
                f.fill_rect(x + w - 1 - t, y, 1, h, c);
                f.fill_rect(x, y + t, w, 1, c);
                f.fill_rect(x, y + h - 1 - t, w, 1, c);
            }
        }
        // A hint under the picture when there is room.
        let bottom = y0 + (p.h as f64 * s) as usize;
        if f.h >= bottom + 10 {
            use crate::controls::Prompt;
            let (ok, back) = (self.prompt(Prompt::Attack), self.prompt(Prompt::Back));
            let hint = match i.page {
                CHOOSE => format!(
                    "{} choose   {ok} select   {back} back",
                    self.prompt(Prompt::Change)
                ),
                p if p < CHOOSE => format!("{ok} next   {back} skip"),
                _ => format!("{ok} begin   {back} back"),
            };
            f.text(
                f.w.saturating_sub(hint.len() * 6) / 2,
                bottom + (f.h - bottom).saturating_sub(8) / 2,
                &hint,
                [150, 140, 170],
            );
        }
    }
}
