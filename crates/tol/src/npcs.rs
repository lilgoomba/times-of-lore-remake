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
/// Ticks between steps of a wandering person.
const WANDER_TICKS: u64 = 25;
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
    pub talk: Vec<Option<Talk>>,
    pub kind_cells: Vec<[u16; 4]>,
    /// Keywords the player has learned (`$12842`).
    pub keywords: Vec<String>,
    /// Quest and conversation flags (see `SaveGame::flags`).
    pub flags: BTreeSet<String>,
}

/// What a line of conversation does besides being said
/// (`$AFC8`, the action codes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Deed {
    None,
    /// Action 0: the king's quest is accepted (`$11216`).
    Quest,
    /// Action 2: the player receives this item (the Confession).
    GiveItem(u8),
    /// Action 8: the person now sells something.
    Unlock,
    /// A plot action not built yet (4, 5, 6, 9).
    Plot(u16),
}

pub fn deed(action: Option<u16>) -> Deed {
    match action {
        None => Deed::None,
        Some(0) => Deed::Quest,
        Some(2) => Deed::GiveItem(32),
        Some(7) => Deed::GiveItem(26),
        Some(8) => Deed::Unlock,
        Some(a) => Deed::Plot(a),
    }
}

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
                })
                .collect(),
            names: o.names.clone(),
            talk: o.talk.clone(),
            kind_cells: o.kind_cells.clone(),
            keywords: Vec::new(),
            flags: BTreeSet::new(),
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

    /// Slow wandering near home for everyone but innkeepers.
    /// `open(x, y)` says whether a 3x3 body can stand with its top-left
    /// at (x, y).
    pub fn update(
        &mut self,
        tick: u64,
        rand: &mut impl FnMut() -> u16,
        open: impl Fn(&Person, i64, i64) -> bool,
    ) {
        if tick % WANDER_TICKS != 0 {
            return;
        }
        for i in 0..self.list.len() {
            let p = self.list[i];
            if p.gone || p.kind == INNKEEPER {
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
                q.frame = q.frame.wrapping_add(1);
            }
        }
    }

    fn learn(&mut self, line: &Line) {
        if let Some(k) = &line.learn {
            if !self.keywords.contains(k) {
                self.keywords.push(k.clone());
            }
        }
    }

    /// Start talking (`$1B54`): the greeting the first time, then the
    /// chitchat line. Returns the line said.
    pub fn greet(&mut self, slot: usize) -> Option<(String, Deed)> {
        let t = self.talk.get(slot)?.as_ref()?;
        let first = !self.flags.contains(&format!("greeted:{slot}"));
        let line = if first {
            t.greeting.clone().or_else(|| t.chitchat.clone())
        } else {
            t.chitchat.clone().or_else(|| t.greeting.clone())
        }?;
        self.flags.insert(format!("greeted:{slot}"));
        self.learn(&line);
        Some((line.text.clone(), deed(line.action)))
    }

    /// The person's yes/no question, unless an action replaced it.
    pub fn question(&self, slot: usize) -> Option<String> {
        if self.flags.contains(&format!("unlocked:{slot}")) {
            return None;
        }
        Some(
            self.talk
                .get(slot)?
                .as_ref()?
                .question
                .as_ref()?
                .text
                .clone(),
        )
    }

    /// The reply to yes or no.
    pub fn answer(&mut self, slot: usize, yes: bool) -> Option<(String, Deed)> {
        let q = self.talk.get(slot)?.as_ref()?.question.clone()?;
        if let Some(k) = &q.learn {
            if !self.keywords.contains(k) {
                self.keywords.push(k.clone());
            }
        }
        let line = if yes { q.yes } else { q.no };
        self.learn(&line);
        let d = deed(line.action);
        if d == Deed::Unlock {
            self.flags.insert(format!("unlocked:{slot}"));
        }
        Some((line.text, d))
    }

    /// Keywords this person can answer that the player knows.
    pub fn topics(&self, slot: usize) -> Vec<String> {
        let Some(Some(t)) = self.talk.get(slot) else {
            return Vec::new();
        };
        t.topics
            .iter()
            .filter(|tp| self.keywords.contains(&tp.keyword))
            .map(|tp| tp.keyword.clone())
            .collect()
    }

    /// "Ask about <keyword>" (`$A784`).
    pub fn ask(&mut self, slot: usize, keyword: &str) -> Option<(String, Deed)> {
        let t = self.talk.get(slot)?.as_ref()?;
        let line = t
            .topics
            .iter()
            .find(|tp| tp.keyword == keyword)?
            .answer
            .clone();
        self.learn(&line);
        Some((line.text.clone(), deed(line.action)))
    }

    /// What the person sells now.
    pub fn offer(&self, slot: usize) -> Option<Offer> {
        let t = self.talk.get(slot)?.as_ref()?;
        if self.flags.contains(&format!("unlocked:{slot}")) {
            return t.unlock_offer.clone().or_else(|| t.offer.clone());
        }
        t.offer.clone()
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
            offer: None,
            unlock_offer: Some(Offer {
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
        let mut p = People::new(&objects());
        assert_eq!(p.topics(6), Vec::<String>::new());
        assert_eq!(p.greet(6).unwrap().0, "hello");
        assert_eq!(
            p.greet(6).unwrap().0,
            "busy",
            "greeting once, then chitchat"
        );
        assert_eq!(p.topics(6), vec!["Topic A".to_string()]);
        assert_eq!(p.ask(6, "Topic A").unwrap().0, "north");
        assert!(p.keywords.contains(&"Topic B".to_string()));
        assert!(p.offer(6).is_none());
        assert_eq!(p.question(6).as_deref(), Some("boots?"));
        assert_eq!(p.answer(6, true).unwrap(), ("good".into(), Deed::Unlock));
        assert_eq!(p.offer(6).unwrap().price, 77);
        assert!(p.question(6).is_none());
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
