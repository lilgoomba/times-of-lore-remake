//! The placed people: townsfolk, guards, innkeepers and the people of
//! the story, where they stand, how they move, and what they say. The
//! people table, names and conversation scripts are read from the
//! player's own `AM-GAME` at runtime (docs/npcs.md); nothing is stored
//! here.

use std::collections::BTreeSet;
use tol_amiga::objects::{Line, Objects, Offer, Talk};

/// Kind of the innkeepers (class bits 0-4 = 1).
pub const INNKEEPER: u8 = 1;
/// Talk reach (`$B33C`): centres within 4 tiles, same building and layer.
pub const TALK_REACH: i64 = 4;
/// Main-loop updates between steps of a wandering person.
const WANDER_UPDATES: u64 = 8;
/// The Amiga moves and animates a quarter of the 72 people each update
/// (`$3082`: 18 slots), so each person every 4 updates.
const PEOPLE_PER_PASS: u64 = 4;
/// How far from home a person wanders, in tiles.
const WANDER_RANGE: i64 = 3;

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
    /// AI state (`$1165C`): 0, 1 (fighting) and 4 (walking) animate
    /// (`$3958`); 2 (standing) and 3 do not.
    pub state: i16,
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
                })
                .collect(),
            names: o.names.clone(),
            kind_cells: o.kind_cells.clone(),
            kind_frames: o.kind_frames.clone(),
            keywords: Vec::new(),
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

    /// One main-loop update (`$3082`). A quarter of the people are seen
    /// to each update: those in an animating state step their frame,
    /// wrapping at the kind's frame count (`$3958`). Everyone but the
    /// innkeepers also wanders slowly near home (a stand-in for the
    /// schedules, docs/npcs.md), stepping a frame per step.
    /// `open(x, y)` says whether a 3x3 body can stand with its top-left
    /// at (x, y).
    pub fn update(
        &mut self,
        update: u64,
        rand: &mut impl FnMut() -> u16,
        open: impl Fn(&Person, i64, i64) -> bool,
    ) {
        for q in self.list.iter_mut() {
            if !q.gone
                && (q.slot as u64) % PEOPLE_PER_PASS == update % PEOPLE_PER_PASS
                && matches!(q.state, 0 | 1 | 4)
            {
                q.frame = q.frame.wrapping_add(1);
            }
        }
        if update % WANDER_UPDATES != 0 {
            return;
        }
        for i in 0..self.list.len() {
            let p = self.list[i];
            if p.gone || p.kind == INNKEEPER || matches!(p.state, 0 | 1) {
                continue;
            }
            let r = rand();
            if r & 3 != 0 {
                continue;
            }
            let (dx, dy, dir) = match (r >> 2) & 3 {
                0 => (0, 1, 0),
                1 => (0, -1, 1),
                2 => (1, 0, 3),
                _ => (-1, 0, 2),
            };
            let (nx, ny) = (p.x + dx, p.y + dy);
            if (nx - p.home.0).abs() > WANDER_RANGE || (ny - p.home.1).abs() > WANDER_RANGE {
                continue;
            }
            let q = &mut self.list[i];
            q.dir = dir;
            if open(&p, nx, ny) {
                q.x = nx;
                q.y = ny;
                if q.state != 4 {
                    q.frame = q.frame.wrapping_add(1);
                }
            }
        }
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

    #[test]
    fn wandering_stays_near_home() {
        let mut p = People::new(&objects());
        let mut r = 0u16;
        let mut rand = || {
            r = r.wrapping_mul(25173).wrapping_add(13849);
            r
        };
        for t in 0..5000 {
            p.update(t, &mut rand, |_, _, _| true);
        }
        let q = p.list[1];
        assert!((q.x - 30).abs() <= 3 && (q.y - 10).abs() <= 3);
        assert_eq!((p.list[0].x, p.list[0].y), (10, 10), "innkeepers stay put");
    }
}
