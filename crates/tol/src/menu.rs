//! On-screen menus: a stack of pages, each a list of items. The game
//! (`main.rs`) builds the pages and carries out the actions; this module
//! only handles moving the cursor and drawing.

use crate::save::Slot;
use crate::world::Frame;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// The Amiga icon bar: talk, examine, inventory, drop, take, use,
    /// give, game options.
    Command,
    /// Game options / pause (Start).
    Pause,
    Save,
    Load,
    Travel,
    Settings,
    /// The inn menu when no innkeeper is in reach (lodging only).
    Inn,
    /// Choose an item or person for a command.
    Pick(Pick),
    /// Talking to the person in this object slot.
    Talk(usize),
    /// "Ask about": the keywords this person knows about.
    Topics(usize),
    /// Answer the person's question.
    Reply(usize),
    /// The main menu.
    Title,
    /// New game: choose the hero.
    NewGame,
    /// Settings > Controller: rebind the buttons, dead zone, rumble.
    Gamepad,
    /// Pause menu: the quest journal and clue log.
    Journal,
    /// Pause menu: the full conversation log.
    Log,
    /// After "You collapse, dead.": the Amiga's game options, which is
    /// the only way on (load the saved game).
    Death,
}

/// What a [`Page::Pick`] list is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Take,
    Drop,
    Use,
    Give,
    /// Give the item in this slot: choose the person.
    GiveTo(usize),
    Talk,
    /// Examine: an item slot, a person ([`EXAMINE_PERSON`] + slot) or
    /// the surroundings ([`EXAMINE_PLACE`]).
    Examine,
}

pub const EXAMINE_PERSON: usize = 0x1000;
pub const EXAMINE_PLACE: usize = 0x2000;

/// A conversation choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Say {
    Chitchat,
    Question,
    Topics,
    Ask(usize),
    Yes,
    No,
    Buy,
    Lodge,
    Provisions,
    /// Ask for the news (keyword 0 of the game's "ask", `$A8B6`).
    News,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Close,
    Open(Page),
    /// A command icon (`talk`, `examine`, ...).
    Command(&'static str),
    SaveTo(Slot),
    LoadFrom(Slot),
    TravelTo(&'static str),
    /// Cycle a setting (`settings::ENTRIES` key).
    Setting(&'static str),
    ClassicPreset,
    RemasteredPreset,
    Lodge,
    /// An entry of a [`Page::Pick`] list (item slot or person slot).
    Pick(Pick, usize),
    /// A conversation choice with the person in this object slot.
    Say(usize, Say),
    Quit,
    /// Main menu: carry on from the newest save.
    Continue,
    /// Main menu: the new-game intro (story, hero choice).
    Intro,
    /// Main menu: a new game with this character (0-2).
    NewGame(usize),
    /// Pause menu: back to the main menu.
    ToTitle,
    /// Controller page: wait for a button for this `pad_*` setting.
    Rebind(&'static str),
    /// Controller page: the default buttons, dead zone and rumble.
    ResetPad,
    /// Death menu: show the score.
    DeathScore,
    /// Death menu: load the saved game and come back to life.
    DeathLoad,
}

#[derive(Debug, Clone)]
pub struct Item {
    pub label: String,
    /// Shown right-aligned (a setting's value, a slot's contents).
    pub value: String,
    pub action: Action,
    pub enabled: bool,
    /// One line shown under the menu when the item is selected.
    pub help: String,
}

impl Item {
    pub fn new(label: impl Into<String>, action: Action) -> Item {
        Item {
            label: label.into(),
            value: String::new(),
            action,
            enabled: true,
            help: String::new(),
        }
    }
    pub fn value(mut self, v: impl Into<String>) -> Item {
        self.value = v.into();
        self
    }
    pub fn help(mut self, h: impl Into<String>) -> Item {
        self.help = h.into();
        self
    }
    pub fn enabled(mut self, e: bool) -> Item {
        self.enabled = e;
        self
    }
}

#[derive(Debug, Clone)]
pub struct Screen {
    pub page: Page,
    pub title: String,
    pub items: Vec<Item>,
    pub sel: usize,
    /// First visible item (for long lists).
    pub top: usize,
}

/// What the player pressed while a menu is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nav {
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Back,
}

/// What the game should do after a key press in a menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    None,
    /// Run the selected item's action; `dir` is -1 for Left on a
    /// setting, else 1.
    Act(Action, i32),
    /// The last page was closed.
    Closed,
}

#[derive(Debug, Clone, Default)]
pub struct Menu {
    pub stack: Vec<Screen>,
    /// Top-left corner for the main menu's first page (instead of the
    /// middle of the frame), and no darkening behind it.
    pub at: Option<(usize, usize)>,
    /// Top edge of the conversation box: the menu goes above it, and the
    /// box is not darkened.
    pub above: Option<usize>,
    /// The button prompts shown at the bottom of the box ("A select  B
    /// back"), for the keyboard or the pad in use.
    pub hint: Option<String>,
    /// Where the top page was last drawn, for the mouse: the box
    /// (x, y, w, h), the first visible item and the visible rows.
    pub layout: Option<Layout>,
}

/// Where a menu page was drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
    pub top: usize,
    pub rows: usize,
    /// Extra pixels below the title when the scroll counter has its own line.
    pub head: usize,
}

impl Menu {
    pub fn is_open(&self) -> bool {
        !self.stack.is_empty()
    }

    pub fn top(&self) -> Option<&Screen> {
        self.stack.last()
    }

    pub fn push(&mut self, page: Page, title: impl Into<String>, items: Vec<Item>) {
        let sel = items.iter().position(|i| i.enabled).unwrap_or(0);
        self.stack.push(Screen {
            page,
            title: title.into(),
            items,
            sel,
            top: 0,
        });
    }

    /// Replaces the items of the top page (after a change), keeping the
    /// cursor.
    pub fn refresh(&mut self, items: Vec<Item>) {
        if let Some(s) = self.stack.last_mut() {
            s.sel = s.sel.min(items.len().saturating_sub(1));
            s.items = items;
        }
    }

    pub fn close(&mut self) {
        self.stack.clear();
    }

    pub fn nav(&mut self, n: Nav) -> Outcome {
        let Some(s) = self.stack.last_mut() else {
            return Outcome::None;
        };
        let len = s.items.len();
        match n {
            Nav::Up | Nav::Down if len > 0 => {
                let d = if n == Nav::Up { len - 1 } else { 1 };
                for _ in 0..len {
                    s.sel = (s.sel + d) % len;
                    if s.items[s.sel].enabled {
                        break;
                    }
                }
                Outcome::None
            }
            Nav::Left | Nav::Right => match s.items.get(s.sel) {
                Some(i) if i.enabled && matches!(i.action, Action::Setting(_)) => {
                    Outcome::Act(i.action.clone(), if n == Nav::Left { -1 } else { 1 })
                }
                _ => Outcome::None,
            },
            Nav::Confirm => match s.items.get(s.sel) {
                Some(i) if i.enabled => Outcome::Act(i.action.clone(), 1),
                _ => Outcome::None,
            },
            Nav::Back => {
                self.stack.pop();
                if self.stack.is_empty() {
                    Outcome::Closed
                } else {
                    Outcome::None
                }
            }
            _ => Outcome::None,
        }
    }

    /// The item under (`x`, `y`) in the coordinates of the frame the
    /// menu was drawn in, if it is on a visible row. `None` outside the
    /// box.
    pub fn row_at(&self, x: i64, y: i64) -> Option<usize> {
        let l = self.layout?;
        let s = self.stack.last()?;
        if x < l.x as i64 || x >= (l.x + l.w) as i64 {
            return None;
        }
        for r in 0..l.rows {
            let ry = (l.y + 18 + l.head + r * 10) as i64;
            if y >= ry - 2 && y < ry + 8 {
                let item = l.top + r;
                return (item < s.items.len()).then_some(item);
            }
        }
        None
    }

    /// Whether (`x`, `y`) is inside the menu box last drawn.
    pub fn in_box(&self, x: i64, y: i64) -> bool {
        self.layout.is_some_and(|l| {
            x >= l.x as i64 && y >= l.y as i64 && x < (l.x + l.w) as i64 && y < (l.y + l.h) as i64
        })
    }

    /// Draws the top page in a box in the middle of the frame.
    pub fn draw(&mut self, f: &mut Frame) {
        let Some(s) = self.stack.last_mut() else {
            return;
        };
        const CW: usize = 6;
        const LH: usize = 10;
        let place = self
            .at
            .filter(|_| matches!(s.page, Page::Title | Page::NewGame));
        let above = self.above.filter(|_| place.is_none());
        let max_rows = match above {
            Some(a) => (a.saturating_sub(12 + 26) / LH).max(2),
            None => (f.h.saturating_sub(50) / LH).max(3),
        };
        if s.sel < s.top {
            s.top = s.sel;
        }
        if s.sel >= s.top + max_rows {
            s.top = s.sel + 1 - max_rows;
        }
        let rows = s.items.len().min(max_rows);
        let label_w = s.items.iter().map(|i| i.label.len()).max().unwrap_or(0);
        let value_w = s.items.iter().map(|i| i.value.len()).max().unwrap_or(0);
        let hint = self.hint.as_deref().filter(|h| !h.is_empty());
        let counter = (s.items.len() > rows).then(|| format!("{}/{}", s.sel + 1, s.items.len()));
        let inner = (label_w + if value_w > 0 { value_w + 2 } else { 0 })
            .max(s.title.len())
            .max(hint.map_or(0, str::len))
            .max(16);
        let w = (inner * CW + 20).min(f.w - 4);
        // Keep the title clear of the scroll counter. When both fit on the
        // title row the counter stays there; otherwise it gets its own line
        // under the title, and the title uses the full width of the box.
        let counter_on_title = counter.as_ref().map_or(true, |c| {
            (s.title.chars().count() + c.len() + 1) * CW + 16 <= w
        });
        let head = if counter.is_some() && !counter_on_title {
            LH
        } else {
            0
        };
        let h = rows * LH + 24 + head + if hint.is_some() { LH } else { 0 };
        let (x0, y0) = match (place, above) {
            (Some((x, y)), _) => (x.min(f.w.saturating_sub(w)), y.min(f.h.saturating_sub(h))),
            (None, Some(a)) => ((f.w - w) / 2, a.saturating_sub(h + 2).max(10)),
            (None, None) => ((f.w - w) / 2, (f.h.saturating_sub(h + 12)) / 2),
        };
        self.layout = Some(Layout {
            x: x0,
            y: y0,
            w,
            h,
            top: s.top,
            rows,
            head,
        });
        if place.is_none() && above.is_none() {
            dim(f);
        }
        if place.is_some() {
            f.fill_rect_alpha(x0 + 2, y0 + 2, w, h, [0, 0, 0], 115);
            f.fill_rect_alpha(x0, y0, w, h, [14, 12, 26], 215);
            border(f, x0, y0, w, h, [215, 185, 100]);
        } else {
            f.fill_rect(x0, y0, w, h, [24, 20, 36]);
            border(f, x0, y0, w, h, [200, 170, 90]);
        }
        let title_room = match &counter {
            Some(c) if counter_on_title => w.saturating_sub(16 + (c.len() + 1) * CW) / CW,
            _ => w.saturating_sub(16) / CW,
        };
        if head > 0 && s.title.chars().count() > title_room {
            // The extra line under the title can hold the rest of a long
            // title, with the scroll counter at its right.
            let lines = crate::play::wrap(&s.title, title_room);
            let first = lines.first().cloned().unwrap_or_default();
            f.text(
                x0 + 8,
                y0 + 5,
                &fit_title(&first, title_room),
                [255, 220, 120],
            );
            let rest = lines[1..].join(" ");
            let rest_room = match &counter {
                Some(c) => w.saturating_sub(16 + (c.len() + 1) * CW) / CW,
                None => title_room,
            };
            f.text(
                x0 + 8,
                y0 + 5 + LH,
                &fit_title(&rest, rest_room),
                [255, 220, 120],
            );
        } else {
            let title = fit_title(&s.title, title_room);
            f.text(x0 + 8, y0 + 5, &title, [255, 220, 120]);
        }
        for (row, i) in s.items.iter().enumerate().skip(s.top).take(rows) {
            let y = y0 + 18 + head + (row - s.top) * LH;
            let selected = row == s.sel;
            if selected {
                f.fill_rect(x0 + 3, y - 2, w - 6, LH, [70, 55, 100]);
                f.text(x0 + 4, y, ">", [255, 255, 255]);
            }
            let c = if !i.enabled {
                [110, 110, 110]
            } else if selected {
                [255, 255, 255]
            } else {
                [210, 210, 210]
            };
            f.text(x0 + 12, y, &i.label, c);
            if !i.value.is_empty() {
                let vx = x0 + w - 8 - i.value.len() * CW;
                f.text(vx, y, &i.value, if i.enabled { [150, 220, 255] } else { c });
            }
        }
        if let Some(t) = hint {
            let tx = x0 + w.saturating_sub(t.len() * CW) / 2;
            f.fill_rect(x0 + 3, y0 + h - LH - 4, w - 6, 1, [70, 60, 90]);
            f.text(tx, y0 + h - LH - 1, t, [150, 150, 175]);
        }
        if let Some(more) = &counter {
            if counter_on_title {
                f.text(x0 + w - 8 - more.len() * CW, y0 + 5, more, [160, 160, 160]);
            } else {
                f.text(
                    x0 + w - 8 - more.len() * CW,
                    y0 + 5 + LH,
                    more,
                    [160, 160, 160],
                );
            }
        }
        if let Some(i) = s.items.get(s.sel) {
            if !i.help.is_empty() {
                let y = (y0 + h + 4).min(f.h - 9);
                if place.is_some() {
                    // Over title art: wrap the help under the box with a dark translucent backing.
                    let max = (f.w.saturating_sub(x0 + 4) / CW).max(8);
                    let mut lines = Vec::new();
                    let mut line = String::new();
                    for word in i.help.split(' ') {
                        if !line.is_empty() && line.len() + 1 + word.len() > max {
                            lines.push(std::mem::take(&mut line));
                        }
                        if !line.is_empty() {
                            line.push(' ');
                        }
                        line.push_str(word);
                    }
                    if !line.is_empty() {
                        lines.push(line);
                    }
                    let text_w = lines.iter().map(|l| l.len() * CW).max().unwrap_or(0);
                    let box_h = lines.len() * 9 + 2;
                    let top = y.min(f.h.saturating_sub(box_h + 1));
                    f.fill_rect_alpha(
                        x0.saturating_sub(2),
                        top.saturating_sub(1),
                        (text_w + 4).min(f.w.saturating_sub(x0.saturating_sub(2))),
                        box_h,
                        [10, 8, 18],
                        195,
                    );
                    for (k, l) in lines.iter().enumerate() {
                        f.text(x0, top + k * 9, l, [235, 225, 175]);
                    }
                } else {
                    let max = (f.w - 8) / CW;
                    let mut help = i.help.clone();
                    help.truncate(max);
                    f.fill_rect(0, y - 1, f.w, 9, [0, 0, 0]);
                    f.text(4, y, &help, [200, 200, 160]);
                }
            }
        }
    }
}

/// Shortens a menu title that is wider than the room left for it.
fn fit_title(title: &str, room: usize) -> String {
    let n = title.chars().count();
    if n <= room {
        return title.to_string();
    }
    if room == 0 {
        return String::new();
    }
    let mut out: String = title.chars().take(room - 1).collect();
    out.push('.');
    out
}

/// Darkens the whole frame (behind a menu).
pub fn dim(f: &mut Frame) {
    for p in f.px.iter_mut() {
        *p /= 2;
    }
}

fn border(f: &mut Frame, x: usize, y: usize, w: usize, h: usize, c: [u8; 3]) {
    f.fill_rect(x, y, w, 1, c);
    f.fill_rect(x, y + h - 1, w, 1, c);
    f.fill_rect(x, y, 1, h, c);
    f.fill_rect(x + w - 1, y, 1, h, c);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu() -> Menu {
        let mut m = Menu::default();
        m.push(
            Page::Pause,
            "Paused",
            vec![
                Item::new("Resume", Action::Close),
                Item::new("Save", Action::Open(Page::Save)).enabled(false),
                Item::new("View", Action::Setting("view")).value("full"),
            ],
        );
        m
    }

    #[test]
    fn skips_disabled_items() {
        let mut m = menu();
        assert_eq!(m.top().unwrap().sel, 0);
        m.nav(Nav::Down);
        assert_eq!(m.top().unwrap().sel, 2);
        m.nav(Nav::Down);
        assert_eq!(m.top().unwrap().sel, 0);
        m.nav(Nav::Up);
        assert_eq!(m.top().unwrap().sel, 2);
    }

    #[test]
    fn actions_and_back() {
        let mut m = menu();
        assert_eq!(m.nav(Nav::Confirm), Outcome::Act(Action::Close, 1));
        assert_eq!(m.nav(Nav::Left), Outcome::None);
        m.nav(Nav::Up);
        assert_eq!(m.nav(Nav::Left), Outcome::Act(Action::Setting("view"), -1));
        m.push(Page::Save, "Save", vec![]);
        assert_eq!(m.nav(Nav::Back), Outcome::None);
        assert_eq!(m.nav(Nav::Back), Outcome::Closed);
        assert!(!m.is_open());
    }

    #[test]
    fn draws_in_small_frames() {
        let mut m = menu();
        let mut f = Frame::new(176, 96);
        m.draw(&mut f);
        let mut f = Frame::new(384, 216);
        m.draw(&mut f);
        m.hint = Some("Cross select  Circle back  D-pad change".into());
        m.draw(&mut f);
        let mut f = Frame::new(176, 96);
        m.draw(&mut f);
    }

    fn rows_of(f: &Frame, color: [u8; 3]) -> Vec<usize> {
        let mut ys = Vec::new();
        for y in 0..f.h {
            for x in 0..f.w {
                let i = (y * f.w + x) * 3;
                if f.px[i..i + 3] == color {
                    ys.push(y);
                    break;
                }
            }
        }
        ys
    }

    #[test]
    fn long_title_does_not_share_the_counter_row() {
        let mut m = Menu::default();
        let items = (0..10)
            .map(|i| Item::new(format!("Item {i}"), Action::Close))
            .collect();
        m.push(Page::Pause, "Paused - Eralan, the inn  0:00", items);
        m.hint = Some("Enter select  Esc back".into());
        let mut f = Frame::new(176, 96);
        m.draw(&mut f);
        let l = m.layout.unwrap();
        assert_eq!(l.head, 10);
        let gold = rows_of(&f, [255, 220, 120]);
        let gray = rows_of(&f, [160, 160, 160]);
        assert!(!gold.is_empty() && !gray.is_empty());
        // The counter is gray and sits below every gold title pixel.
        let xs = |color: [u8; 3], y0: usize, y1: usize| {
            let mut out = Vec::new();
            for y in y0..y1.min(f.h) {
                for x in 0..f.w {
                    let i = (y * f.w + x) * 3;
                    if f.px[i..i + 3] == color {
                        out.push(x);
                    }
                }
            }
            out
        };
        let gold_second = xs([255, 220, 120], l.y + 14, l.y + 24);
        let gray_second = xs([160, 160, 160], l.y + 14, l.y + 24);
        assert!(!gold_second.is_empty(), "time missing");
        assert!(gold_second.iter().max() < gray_second.iter().min());
        let _ = (gold, gray);
        // Mouse rows follow the items down past the extra header line.
        let first = m.row_at((l.x + 20) as i64, (l.y + 18 + l.head) as i64);
        assert_eq!(first, Some(0));
    }

    #[test]
    fn short_title_keeps_the_counter_on_the_title_row() {
        let mut m = Menu::default();
        let items = (0..42)
            .map(|i| Item::new(format!("Item {i}"), Action::Close))
            .collect();
        m.push(Page::Settings, "Settings", items);
        let mut f = Frame::new(176, 96);
        m.draw(&mut f);
        assert_eq!(m.layout.unwrap().head, 0);
        let gold = rows_of(&f, [255, 220, 120]);
        let gray = rows_of(&f, [160, 160, 160]);
        assert!(gray.iter().any(|y| gold.contains(y)));
    }

    #[test]
    fn fit_title_marks_a_cut() {
        assert_eq!(fit_title("Settings", 10), "Settings");
        assert_eq!(fit_title("Paused - Last Hope Inn", 8), "Paused .");
        assert_eq!(fit_title("abc", 0), "");
    }
}
