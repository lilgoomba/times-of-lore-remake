//! Items, people and dungeons in play: the command icons (take, drop,
//! use, give, talk, examine, inventory), conversations and shops, the
//! innkeepers, the thrown dagger and axe, and the teleports between the
//! outdoor map, buildings and the dungeons. See docs/items.md and
//! docs/npcs.md for the decoded rules.

use crate::game::{self, Facing, Player};
use crate::items::{self, base_type, Effect, Flight, Taken, ThrowRules};

/// How long the hit star stays on a struck person (`$11734` = 2).
const PERSON_FLASH: u8 = 2;
use crate::menu::{Action, Item, Page, Pick, Say};
use crate::npcs::{Memory, People, INNKEEPER};
use crate::world::{Frame, Inside};
use crate::{audio, combat, Game, WorldTerrain};
use tol_amiga::maps::Attr;
use tol_amiga::objects::AreaKind;
use tol_amiga::story;

/// Lodging and provisions cost (`$AC6A`, `$AC42`).
pub const LODGING_GOLD: u16 = 10;
/// Dungeon areas on the outdoor map (`$111F2` = 2 or 3).
pub const DUNGEONS: [u8; 2] = [2, 3];
/// The tower-top area (`$111F4`).
pub const TOWER_TOP: u8 = 9;
/// Object slots of the Lyche and the Grey Abbot, whose presence drains
/// health (`$B3CC`).
pub const DRAINERS: [usize; 2] = [0x34, 0x36];
/// Walk-over pickup reach (QoL item 10), pixels from the body centre.
const WALK_OVER: i64 = 10;
/// How long a line of dialogue stays, per character (ticks), and at least.
const DIALOGUE_TICKS_PER_CHAR: u32 = 4;
const DIALOGUE_MIN_TICKS: u32 = 200;
/// Brown Potion dash length in tiles (`$9E9A`).
const DASH_TILES: i64 = 125;

impl Game {
    /// The current view as the game's (building slot or -1, floor).
    pub(crate) fn view_key(&self) -> (i16, i16) {
        match self.state.inside {
            Some(ins) => (
                self.world.placements.list[ins.placement].slot as i16,
                (ins.layer ^ 3) as i16,
            ),
            None => (-1, 3),
        }
    }

    pub(crate) fn item_name(&self, ty: u8) -> String {
        self.world
            .objects
            .item_names
            .get(base_type(ty) as usize)
            .filter(|n| !n.is_empty())
            .cloned()
            .unwrap_or_else(|| format!("item {ty}"))
    }

    /// A conversation line, shown in the dialogue box.
    pub(crate) fn speak(&mut self, who: &str, text: &str) {
        let t = format!("{who}: {text}");
        self.note_clue(&t);
        let ticks = (t.len() as u32 * DIALOGUE_TICKS_PER_CHAR).max(DIALOGUE_MIN_TICKS);
        self.state.dialogue = Some((t, ticks));
    }

    fn rand(&mut self) -> u16 {
        self.combat.rng.next()
    }

    fn reachable_items(&self) -> Vec<usize> {
        let (b, f) = self.view_key();
        self.items.reachable(self.player.x, self.player.y, b, f)
    }

    fn people_near(&self) -> Vec<usize> {
        let (b, f) = self.view_key();
        self.people
            .near(self.player.tile(), b, f)
            .into_iter()
            .map(|i| self.people.list[i].slot)
            .collect()
    }

    /// The entries of a pick list.
    pub(crate) fn pick_items(&self, pick: Pick) -> (String, Vec<Item>) {
        let item = |s: usize| {
            let ty = self.items.slots[s].ty;
            Item::new(self.item_name(ty), Action::Pick(pick, s))
        };
        let person = |slot: usize| Item::new(self.people.name(slot), Action::Pick(pick, slot));
        let (title, mut v): (&str, Vec<Item>) = match pick {
            Pick::Take => (
                "Take what?",
                self.reachable_items().into_iter().map(item).collect(),
            ),
            Pick::Drop => (
                "Drop what?",
                self.items.pack.iter().map(|&s| item(s)).collect(),
            ),
            Pick::Use => (
                "Use what?",
                self.items.pack.iter().map(|&s| item(s)).collect(),
            ),
            Pick::Give => (
                "Give what?",
                self.items.pack.iter().map(|&s| item(s)).collect(),
            ),
            Pick::Examine => {
                let mut v: Vec<Item> = self.items.pack.iter().map(|&s| item(s)).collect();
                v.extend(self.reachable_items().into_iter().map(item));
                v.extend(self.people_near().into_iter().map(|slot| {
                    Item::new(
                        self.people.name(slot),
                        Action::Pick(pick, crate::menu::EXAMINE_PERSON + slot),
                    )
                }));
                v.push(Item::new(
                    "Surroundings",
                    Action::Pick(pick, crate::menu::EXAMINE_PLACE),
                ));
                ("Examine what?", v)
            }
            Pick::GiveTo(_) | Pick::Talk => (
                if pick == Pick::Talk {
                    "Who do you want to speak to?"
                } else {
                    "Give it to whom?"
                },
                self.people_near().into_iter().map(person).collect(),
            ),
        };
        v.push(Item::new("Never mind", Action::Close));
        (title.into(), v)
    }

    /// The conversation state: the story memory, or the starting
    /// records without it.
    pub(crate) fn mem(&self) -> &dyn Memory {
        match &self.plot {
            Some(p) => p,
            None => &self.talk_flags,
        }
    }

    /// Runs `f` on the people and the conversation state.
    pub(crate) fn converse<R>(&mut self, f: impl FnOnce(&mut People, &mut dyn Memory) -> R) -> R {
        let Game {
            people,
            plot,
            talk_flags,
            ..
        } = self;
        match plot.as_mut() {
            Some(p) => f(people, p),
            None => f(people, talk_flags),
        }
    }

    /// The conversation menu for person `slot`.
    pub(crate) fn talk_items(&self, slot: usize) -> (String, Vec<Item>) {
        let say = |l: &str, s: Say| Item::new(l, Action::Say(slot, s));
        let mem = self.mem();
        let mut v = Vec::new();
        // Only people with something more to say offer chitchat.
        if self.people.greeting_due(mem, slot) || self.people.has_chitchat(mem, slot) {
            v.push(say("Start chitchat", Say::Chitchat));
        }
        if self.people.question(mem, slot).is_some() {
            v.push(say("Ask question", Say::Question));
        }
        if !self.people.topics(mem, slot).is_empty() {
            v.push(say("Ask about...", Say::Topics));
        }
        // Keyword 0 of the game's "ask" (`$A762`): the news.
        if mem.talk(slot).is_some() || self.is_innkeeper(slot) {
            v.push(say("Ask for news", Say::News));
        }
        if let Some(o) = self.people.offer(mem, slot) {
            v.push(say(&format!("Buy {}", o.label), Say::Buy).value(format!("{} gold", o.price)));
        }
        if self.is_innkeeper(slot) {
            v.push(
                say("Ask for lodging", Say::Lodge)
                    .value(format!("{LODGING_GOLD} gold"))
                    .help("rest, heal and save the game at the inn"),
            );
            v.push(say("Buy provisions", Say::Provisions).value(format!("{LODGING_GOLD} gold")));
        }
        v.push(Item::new("Goodbye", Action::Close));
        (self.people.name(slot), v)
    }

    pub(crate) fn topic_items(&self, slot: usize) -> (String, Vec<Item>) {
        let mut v: Vec<Item> = self
            .people
            .topics(self.mem(), slot)
            .into_iter()
            .enumerate()
            .map(|(i, k)| Item::new(k, Action::Say(slot, Say::Ask(i))))
            .collect();
        v.push(Item::new("Never mind", Action::Close));
        ("Ask about".into(), v)
    }

    pub(crate) fn reply_items(&self, slot: usize) -> (String, Vec<Item>) {
        (
            "Reply".into(),
            vec![
                Item::new("Yes", Action::Say(slot, Say::Yes)),
                Item::new("No", Action::Say(slot, Say::No)),
            ],
        )
    }

    fn is_innkeeper(&self, slot: usize) -> bool {
        self.people
            .by_slot(slot)
            .is_some_and(|i| self.people.list[i].kind == INNKEEPER)
    }

    /// A command icon.
    pub(crate) fn command(&mut self, c: &str) {
        self.menu.close();
        match c {
            "talk" => match self.people_near().as_slice() {
                [] if self.in_inn() => self.open_menu(Page::Inn),
                [] => self.state.say("There is no one close enough to talk to."),
                [one] => {
                    let one = *one;
                    self.start_talk(one)
                }
                _ => self.open_menu(Page::Pick(Pick::Talk)),
            },
            "examine" => self.examine(),
            "inventory" => self.inventory(),
            "take" => match self.reachable_items().as_slice() {
                [] => self.state.say("There is nothing here to take."),
                [one] => {
                    let one = *one;
                    self.take(one)
                }
                _ => self.open_menu(Page::Pick(Pick::Take)),
            },
            "drop" | "use" | "give" if self.items.pack.is_empty() => {
                self.state.say("You are not carrying anything.")
            }
            "drop" => self.open_menu(Page::Pick(Pick::Drop)),
            "use" => self.open_menu(Page::Pick(Pick::Use)),
            "give" => self.open_menu(Page::Pick(Pick::Give)),
            "wait" => self.wait_until_change(),
            _ => {}
        }
    }

    /// Passes time until the next transition between day (hour 3) and
    /// night (hour 13), updating hourly story events (such as the Ganestor
    /// spy) and catching up NPC schedules.
    pub(crate) fn wait_until_change(&mut self) {
        if self.hostile_monster_near() || self.fighting_npc_on_screen() {
            self.state.say("Not while enemies are near!");
            return;
        }
        let cur = self.combat.hour();
        let to_night = !self.combat.night();
        let target = if to_night { 13u64 } else { 3u64 };
        let delta = (target + 16 - cur) % 16;
        let delta = if delta == 0 { 16 } else { delta };
        let base_hour = self.combat.clock / crate::combat::HOUR_TICKS;
        for step in 1..=delta {
            self.combat.clock = (base_hour + step) * crate::combat::HOUR_TICKS;
            self.plot_hour();
        }
        self.combat.clear_field();
        self.people_catch_up();
        self.state.say(if to_night {
            "You wait until nightfall."
        } else {
            "You wait until daybreak."
        });
    }

    /// Whether a hostile monster is on the field. The daytime townsfolk
    /// the spawner puts in the towns (monster type 9, spawn kind 12)
    /// wander peacefully while there is no crime, so they do not count;
    /// after a crime they chase the player and do.
    fn hostile_monster_near(&self) -> bool {
        self.combat.monsters.iter().flatten().any(|m| {
            m.dying.is_none() && (m.ty != crate::combat::TOWNSFOLK || self.combat.crime.is_some())
        })
    }

    /// Whether any hostile/fighting placed person is currently on screen.
    fn fighting_npc_on_screen(&self) -> bool {
        let Some(plot) = &self.plot else {
            return false;
        };
        let (b, f) = self.view_key();
        let (px, py) = self.player.tile();
        self.people.list.iter().any(|p| {
            if p.gone || !p.here(b, f) || !plot.fighting(p.slot) {
                return false;
            }
            let (cx, cy) = p.centre();
            (cx - px).abs() <= 14 && (cy - py).abs() <= 10
        })
    }

    pub(crate) fn do_pick(&mut self, pick: Pick, n: usize) {
        self.menu.close();
        match pick {
            Pick::Take => self.take(n),
            Pick::Drop => {
                let (tx, ty) = self.player.tile();
                let (b, f) = self.view_key();
                let name = self.item_name(self.items.slots[n].ty);
                self.items.drop_at(n, tx - 1, ty - 1, b, f);
                self.state.say(format!("You drop the {name}."));
            }
            Pick::Use => self.use_slot(n),
            Pick::Give => match self.people_near().as_slice() {
                [] => self.state.say("There is no one here to give it to."),
                [one] => {
                    let one = *one;
                    self.give(n, one)
                }
                _ => self.open_menu(Page::Pick(Pick::GiveTo(n))),
            },
            Pick::GiveTo(item) => self.give(item, n),
            Pick::Talk => self.start_talk(n),
            Pick::Examine => self.examine_one(n),
        }
    }

    /// Examine (`$9FBC` for items): what is carried, lying in reach,
    /// the people nearby and the surroundings; with only the surroundings
    /// to look at, they are described at once.
    fn examine(&mut self) {
        if self.items.pack.is_empty()
            && self.reachable_items().is_empty()
            && self.people_near().is_empty()
        {
            self.examine_one(crate::menu::EXAMINE_PLACE);
        } else {
            self.open_menu(Page::Pick(Pick::Examine));
        }
    }

    pub(crate) fn examine_one(&mut self, n: usize) {
        use crate::menu::{EXAMINE_PERSON, EXAMINE_PLACE};
        let t = if n >= EXAMINE_PLACE {
            self.describe_place()
        } else if n >= EXAMINE_PERSON {
            self.describe_person(n - EXAMINE_PERSON)
        } else {
            self.describe_item(self.items.slots[n].ty)
        };
        self.state.say(t);
    }

    /// An item's description (`$B914`); the tablet's changes once it has
    /// spoken (`$9F98`).
    pub(crate) fn describe_item(&self, ty: u8) -> String {
        let lore = &self.world.lore;
        let name = self.item_name(ty);
        if base_type(ty) == items::TABLET {
            let spoken = self.plot.as_ref().is_some_and(|p| {
                let a = lore.tablet_flag;
                p.m.r8(a) & 8 != 0
            });
            return if spoken {
                lore.tablet.1.clone()
            } else {
                lore.tablet.0.clone()
            };
        }
        match lore.descriptions.get(ty as usize).filter(|d| !d.is_empty()) {
            Some(d) => d.clone(),
            None => format!("It is the {name}."),
        }
    }

    /// A person: their name and what they are doing, from the people
    /// table and their schedule.
    pub(crate) fn describe_person(&self, slot: usize) -> String {
        let name = self.people.name(slot);
        let Some(p) = self.people.by_slot(slot).map(|i| self.people.list[i]) else {
            return format!("You see the {name}.");
        };
        let doing = if self.plot.as_ref().is_some_and(|pl| pl.fighting(slot)) {
            "means you harm"
        } else {
            match p.state {
                crate::npcs::WALKING => "is on the way somewhere",
                crate::npcs::WANDERING => "is strolling about",
                _ if p.kind == INNKEEPER => "keeps the inn",
                _ => "stands here",
            }
        };
        let mut t = format!("The {name} {doing}.");
        if let Some(o) = self.people.offer(self.mem(), slot) {
            t += &format!(" They sell {} for {} gold.", o.label, o.price);
        }
        t
    }

    /// The surroundings: where the player is, the time of day as the game
    /// announces it (`$26FE`), and what lies about.
    pub(crate) fn describe_place(&self) -> String {
        let mut t = format!("You are in {}.", self.place_name());
        if let Some(d) = self.world.lore.time_of_day(self.combat.hour() as u8) {
            t += " ";
            t += d;
        }
        let items: Vec<String> = self
            .reachable_items()
            .iter()
            .map(|&s| self.item_name(self.items.slots[s].ty))
            .collect();
        let people: Vec<String> = self
            .people_near()
            .iter()
            .map(|&s| self.people.name(s))
            .collect();
        if !items.is_empty() {
            t += &format!(" On the ground: {}.", items.join(", "));
        }
        if !people.is_empty() {
            t += &format!(" Nearby: {}.", people.join(", "));
        }
        t
    }

    /// The news (`$A8B6`): a rumour known in this part of the kingdom
    /// (`$4E2A`, `$A8F2`) chosen at random; innkeepers always have one,
    /// others only when the draw finds one, else one of the two "no news"
    /// replies (`$A828`).
    pub(crate) fn news(&mut self, slot: usize) -> String {
        let lore = &self.world.lore;
        let innkeeper = lore.beds.iter().any(|b| b.innkeeper as usize == slot);
        let (tx, ty) = self.player.tile();
        let known = lore.region(tx, ty).map_or(0, |r| lore.rumours_at(r));
        if known != 0 {
            loop {
                let bit = (self.rand() & 7) as usize;
                if known & (1 << bit) != 0 {
                    return self.world.lore.rumours[bit].clone();
                }
                if !innkeeper {
                    break;
                }
            }
        }
        let k = (self.rand() >> 2 & 1) as usize;
        self.world
            .lore
            .no_news
            .get(k)
            .cloned()
            .unwrap_or_else(|| "...".into())
    }

    fn inventory(&mut self) {
        let names: Vec<String> = self
            .items
            .held()
            .iter()
            .map(|&t| self.item_name(t))
            .collect();
        let mut m = format!("Gold {}, food {}. ", self.items.gold, self.items.food);
        if names.is_empty() {
            m += "Your pack is empty.";
        } else {
            m += &names.join(", ");
            if self.items.boots {
                m += " (boots on)";
            }
        }
        self.state.say(m);
    }

    fn take(&mut self, slot: usize) {
        let r = self.rand();
        let ty = self.items.slots[slot].ty;
        let name = self.item_name(ty);
        let taken = self.items.take(slot, r);
        if taken != Taken::TooMuch {
            self.sound(audio::sfx::TAKE);
        }
        match taken {
            Taken::TooMuch => self.state.say("You have too much already!"),
            Taken::Gold(g) => self.state.say(format!("You find {g} gold coins.")),
            Taken::Food => self.state.say("You add the food to your rations."),
            Taken::Item(t) => {
                self.state.say(format!("You pick up the {name}."));
                if [story::CONFESSION, story::TABLET, story::MEDALLION].contains(&t) {
                    self.plot_take(t);
                }
            }
        }
    }

    fn give(&mut self, item: usize, to: usize) {
        let ty = base_type(self.items.slots[item].ty);
        let name = self.item_name(ty);
        let who = self.people.name(to);
        self.items.give(item, to);
        // The gifts the story waits for run the game's own handler
        // (`$A088`), which says what happens.
        if !self.plot_gift(ty, to) {
            self.state.say(format!("You give the {name} to the {who}."));
        }
    }

    fn use_slot(&mut self, slot: usize) {
        let r = self.rand();
        let name = self.item_name(self.items.slots[slot].ty);
        match self.items.use_item(slot, r) {
            Effect::HealTo(h) => {
                self.combat.set_health(h);
                self.state
                    .say(format!("You drink the {name}. You feel fully restored."));
            }
            Effect::Heal(h) => {
                let n = (self.combat.health() + h).min(combat::MAX_HEALTH);
                self.combat.set_health(n);
                self.state
                    .say(format!("You drink the {name}. You feel better."));
            }
            Effect::Dash => self.dash(),
            Effect::Travel => {
                self.scroll_travel = true;
                self.open_menu(Page::Travel);
            }
            Effect::KillAll => {
                let ctx = self.combat_ctx(false);
                let ev = self.combat.kill_all(ctx);
                self.combat_events(ev);
                // People fighting you in view fall too.
                let foes = self.foes_in_view();
                for s in foes {
                    self.plot_kill(s);
                }
                self.state
                    .say(format!("You read the {name}. Your foes are struck down!"));
            }
            Effect::Freeze(t) => {
                self.combat.frozen = t;
                self.state
                    .say(format!("You read the {name}. Your foes stand frozen."));
            }
            Effect::Calm(t) => {
                self.combat.calm = t;
                self.state.say(format!(
                    "You put on the {name}. Your foes lose interest in you."
                ));
            }
            Effect::BootsOn => self
                .state
                .say("You put on the boots. You feel light on your feet."),
            Effect::Banish(_) if self.plot_use(base_type(self.items.slots[slot].ty)) => {}
            Effect::Banish(target) => {
                let (b, f) = self.view_key();
                let hit = self.people.list.iter().position(|p| {
                    p.slot == target && p.here(b, f) && {
                        let (cx, cy) = p.centre();
                        let (px, py) = self.player.tile();
                        (cx - px).abs() <= 12 && (cy - py).abs() <= 8
                    }
                });
                match hit {
                    Some(i) => {
                        self.people.list[i].gone = true;
                        self.items.remove(slot);
                        let who = self.people.name(target);
                        self.state.say(format!("The {who} is destroyed!"));
                    }
                    None => self.state.say("Nothing happens."),
                }
            }
            Effect::Chime => {
                self.state.chime = true;
                self.state.say("The chime rings out clearly.");
            }
            Effect::Nothing => self.state.say(format!("You can't use the {name} here.")),
        }
    }

    /// Brown Potion: rush ahead until something blocks the way.
    fn dash(&mut self) {
        let (dx, dy) = facing_delta(self.player.facing);
        let mut moved = 0;
        for _ in 0..DASH_TILES {
            let (tx, ty) = self.player.tile();
            let t = WorldTerrain {
                world: &self.world,
                state: &mut self.state.clone(),
                bodies: Vec::new(),
                npc_centres: Vec::new(),
                plot: None,
            };
            if !Player::fits(tx + dx, ty + dy, &t) {
                break;
            }
            self.player.x += dx * game::TILE_PX;
            self.player.y += dy * game::TILE_PX;
            moved += 1;
        }
        self.state.say(if moved > 0 {
            "You drink the potion and race ahead!"
        } else {
            "You drink the potion, but something blocks your way."
        });
    }

    /// Start talking: the greeting, or else the person's question
    /// (`$1B54`).
    pub(crate) fn start_talk(&mut self, slot: usize) {
        if slot == 0x3B || slot == 0x3C {
            self.prince_visited = true;
        }
        let who = self.people.name(slot);
        if self.plot.as_ref().is_some_and(|p| p.fighting(slot)) {
            self.state.say(format!("The {who} has no words for you."));
            return;
        }
        let due = self.people.greeting_due(self.mem(), slot);
        if let Some((text, act)) = due
            .then(|| self.converse(|p, m| p.greet(m, slot)))
            .flatten()
        {
            self.speak(&who, &text);
            self.open_menu(Page::Talk(slot));
            self.do_action(act);
        } else if let Some(q) = self.people.question(self.mem(), slot) {
            self.speak(&who, &q);
            self.open_menu(Page::Talk(slot));
            self.open_menu(Page::Reply(slot));
        } else if let Some((text, act)) = self.converse(|p, m| p.greet(m, slot)) {
            self.speak(&who, &text);
            self.open_menu(Page::Talk(slot));
            self.do_action(act);
        } else {
            self.speak(&who, "...");
            self.open_menu(Page::Talk(slot));
        }
    }

    pub(crate) fn do_say(&mut self, slot: usize, s: Say) {
        let who = self.people.name(slot);
        match s {
            Say::Chitchat => {
                if let Some((t, a)) = self.converse(|p, m| p.greet(m, slot)) {
                    self.speak(&who, &t);
                    self.do_action(a);
                }
            }
            Say::Question => {
                if let Some(q) = self.people.question(self.mem(), slot) {
                    self.speak(&who, &q);
                    self.open_menu(Page::Reply(slot));
                    return;
                }
            }
            Say::Topics => {
                self.open_menu(Page::Topics(slot));
                return;
            }
            Say::Ask(i) => {
                let k = self.people.topics(self.mem(), slot).get(i).cloned();
                if let Some(k) = &k {
                    if !self.journal_asked.iter().any(|a| a == k) {
                        self.journal_asked.push(k.clone());
                    }
                }
                if let Some((t, a)) = k.and_then(|k| self.converse(|p, m| p.ask(m, slot, &k))) {
                    self.speak(&who, &t);
                    self.menu.close();
                    self.do_action(a);
                } else {
                    self.menu.close();
                }
            }
            Say::Yes | Say::No => {
                let yes = s == Say::Yes;
                self.menu.close();
                if let Some((t, a)) = self.converse(|p, m| p.answer(m, slot, yes)) {
                    self.speak(&who, &t);
                    self.do_action(a);
                }
            }
            Say::Buy => {
                if let Some(o) = self.people.offer(self.mem(), slot) {
                    if self.items.gold < o.price {
                        self.speak(&who, &o.text);
                        self.state.say(format!("You need {} gold coins.", o.price));
                    } else if self.items.has(o.item) {
                        self.state.say("You have one already.");
                    } else if self.items.receive(o.item) {
                        self.items.gold -= o.price;
                        let name = self.item_name(o.item);
                        self.state
                            .say(format!("You pay {} gold coins for the {name}.", o.price));
                    } else {
                        self.state.say("You have too much already!");
                    }
                }
            }
            Say::Lodge => {
                self.menu.close();
                self.lodge();
                return;
            }
            Say::News => {
                let t = self.news(slot);
                self.speak(&who, &t);
            }
            Say::Provisions => {
                if self.items.gold < LODGING_GOLD {
                    self.state.say("You don't have enough gold.");
                } else {
                    self.items.gold -= LODGING_GOLD;
                    self.items.food += 1;
                    self.state
                        .say(format!("You buy provisions for {LODGING_GOLD} gold coins."));
                }
            }
        }
        if self.ending.is_none() {
            self.refresh_menu();
        }
    }

    /// A conversation action (`$AFC8`): the game's own code runs it.
    /// Without the story memory, only the item gifts are done.
    fn do_action(&mut self, a: Option<u16>) {
        let Some(n) = a else { return };
        if self.plot.is_some() {
            self.plot_action(n);
            return;
        }
        let ty = match n {
            2 => story::CONFESSION,
            7 => items::WHITE_KEY,
            _ => return,
        };
        if self.items.receive(ty) {
            let n = self.item_name(ty);
            self.state.say(format!("You receive the {n}."));
        }
    }

    /// Whether an innkeeper is in reach (the inn's lodging needs one).
    pub(crate) fn innkeeper_near(&self) -> Option<usize> {
        self.people_near()
            .into_iter()
            .find(|&s| self.is_innkeeper(s))
    }

    /// Lodging (`$AC6A`): pay, sleep, heal, save. Returns false if the
    /// player could not pay.
    pub(crate) fn pay_lodging(&mut self) -> bool {
        if self.items.gold < LODGING_GOLD {
            self.state.say("You don't have enough gold for a room.");
            return false;
        }
        self.items.gold -= LODGING_GOLD;
        if self.items.sleep(self.settings.boots_stay_on) {
            self.state.say("Your boots come off for the night.");
        }
        true
    }

    /// A scripted command (`--do`): talk, take, examine, inventory,
    /// use:TYPE, drop:TYPE, say:N (choose menu entry N), attack, wait:N.
    pub(crate) fn run_action(&mut self, a: &str) {
        let (cmd, arg) = a.split_once(':').unwrap_or((a, ""));
        let n: usize = arg.parse().unwrap_or(0);
        let slot_of = |g: &Game, ty: usize| {
            g.items
                .pack
                .iter()
                .copied()
                .find(|&s| base_type(g.items.slots[s].ty) as usize == ty)
        };
        match cmd {
            "talk" | "take" | "examine" | "inventory" => self.command(cmd),
            "use" | "drop" => {
                if let Some(s) = slot_of(self, n) {
                    let pick = if cmd == "use" { Pick::Use } else { Pick::Drop };
                    self.do_pick(pick, s);
                }
            }
            "say" => {
                if let Some(top) = self.menu.stack.last_mut() {
                    top.sel = n.min(top.items.len().saturating_sub(1));
                }
                self.menu_nav(crate::menu::Nav::Confirm);
            }
            // Testing the map screen: map, mapin, mapout, mapworld.
            "map" => self.toggle_map(),
            "mapstyle" => self.toggle_map_style(),
            "mapcheck" => self.map_check = !self.map_check,
            "mapin" => self.map_zoom(1),
            "mapout" => self.map_zoom(-1),
            "mapworld" => {
                self.toggle_map();
                if let Some(m) = &mut self.map {
                    m.interior = false;
                }
            }
            "attack" => {
                self.attack = 0;
                self.attack();
            }
            "wait" => {
                for _ in 0..n {
                    self.tick(crate::game::Input::default());
                }
            }
            "wait_time" => self.wait_until_change(),
            // Testing menus: move the cursor to entry n.
            "sel" => {
                if let Some(top) = self.menu.stack.last_mut() {
                    top.sel = n.min(top.items.len().saturating_sub(1));
                }
            }
            // For screenshots of the victory pictures.
            "ending" => self.start_ending(),
            "next" if self.ending.is_some() => self.ending_next(),
            _ => eprintln!("tol: unknown --do command {a:?}"),
        }
    }

    /// Per-tick updates of items, people and areas.
    pub(crate) fn tick_objects(&mut self) {
        self.state.held = self.items.held();
        let (b, f) = self.view_key();
        // People wander.
        let update = self.amiga_update();
        let passes = self.play_ticks / crate::game::UPDATE_TICKS;
        if let Some(plot) = &self.plot {
            for p in self.people.list.iter_mut() {
                p.state = plot.m.slot8(story::adf::STATE, p.slot) as i8 as i16;
            }
        }
        let mut rng = self.combat.rng;
        if update {
            // The hit star on a person lasts two of its updates, as the
            // Amiga counts it down (`$2444`).
            let group = (passes % crate::npcs::PEOPLE_PER_PASS) as usize;
            for p in self.people.list.iter_mut() {
                if p.slot / crate::npcs::SLOTS_PER_PASS == group {
                    p.flash = p.flash.saturating_sub(1);
                }
            }
            let hour = self.combat.hour() as u8;
            let ground = PeopleGround {
                world: &self.world,
                view: self.view_key(),
                player: self.player.tile(),
            };
            let mut people = std::mem::take(&mut self.people);
            people.update(passes, hour, &mut || rng.next(), &ground);
            self.people = people;
            if let Some(plot) = self.plot.as_mut() {
                for p in &self.people.list {
                    plot.m.set_slot8(story::adf::STATE, p.slot, p.state as u8);
                    plot.m.set_slot8(story::adf::KIND, p.slot, p.kind);
                }
            }
        }
        self.combat.rng = rng;
        // Walk-over pickup (QoL item 10).
        if self.settings.quick_pickup && self.combat.dead.is_none() {
            let over: Vec<usize> = self
                .items
                .reachable(self.player.x, self.player.y, b, f)
                .into_iter()
                .filter(|&s| {
                    let it = self.items.slots[s];
                    (it.x as i64 * 8 + 4 - self.player.x).abs() <= WALK_OVER
                        && (it.y as i64 * 8 + 4 - self.player.y).abs() <= WALK_OVER
                })
                .collect();
            if let Some(&s) = over.first() {
                if self.items.pack.len() < items::PACK_SIZE
                    || matches!(self.items.slots[s].ty, items::GOLD | items::FOOD)
                {
                    self.take(s);
                }
            }
        }
        // The thrown weapon: one tile every other pass.
        if self.items.thrown.is_some() && update && passes % 2 == 0 {
            let rules = ThrowRules {
                dagger_returns: self.settings.dagger_returns,
                axe_never_sticks: self.settings.axe_never_sticks,
            };
            let ctx = self.combat_ctx(false);
            let mut events = Vec::new();
            let combat = &mut self.combat;
            let world = &self.world;
            let inside = self.state.inside;
            let dungeon = self.state.dungeon.is_some();
            let mut person_tile = None;
            let flight = self.items.step_thrown(
                rules,
                self.player.tile(),
                b,
                f,
                |x, y| Attr::from_value(world.attr_view(x, y, inside, dungeon)) == Attr::Blocked,
                |x, y| match combat.hit_at((x, y), ctx) {
                    Some((_, ev)) => {
                        events.extend(ev);
                        true
                    }
                    None => {
                        person_tile = Some((x, y));
                        false
                    }
                },
            );
            self.combat_events(events);
            if let (Some((x, y)), false) = (person_tile, matches!(flight, Flight::Stuck)) {
                if self.thrown_hits_person(x, y, b, f) {
                    self.stop_thrown_on_person(rules, b, f);
                }
            }
            match flight {
                Flight::Stuck => self.state.say("The axe sticks fast in the tree."),
                Flight::Landed | Flight::Returned | Flight::Flying => {}
            }
        }
        // The Lyche and the Grey Abbot drain 3 health every 4 frames from
        // anyone within 4 tiles (`$B3D8`); NES QoL item 14 halves it.
        if update && passes % 4 == 0 && self.combat.dead.is_none() {
            let near = self.people_near();
            if near.iter().any(|&s| DRAINERS.contains(&s)) {
                let ev = self.combat.hazard(3);
                self.combat_events(ev);
                if self.state.message.is_none() {
                    self.state.say("A deathly chill drains your life!");
                }
            }
        }
        if let Some(n) = self.state.area.take() {
            self.enter_area(n as usize);
        }
        if let Some((_, t)) = &mut self.state.dialogue {
            *t = t.saturating_sub(1);
            if *t == 0 {
                self.state.dialogue = None;
            }
        }
    }

    /// A monster's drop.
    pub(crate) fn monster_drop(&mut self, x: i64, y: i64) {
        if self.state.inside.is_some() || self.state.dungeon.is_some() {
            return;
        }
        let r = self.rand();
        if self.items.drop_from_monster(x, y, r).is_some() {
            self.state.say("Something was dropped.");
        }
    }

    /// Attack with nothing in reach: throw the axe or dagger, or strike
    /// a person in the way.
    pub(crate) fn swing(&mut self) {
        let (tx, ty) = self.player.tile();
        let (dx, dy) = facing_delta(self.player.facing);
        let (b, f) = self.view_key();
        // A person right in front.
        let target = (2..=3).find_map(|d| {
            let (x, y) = (tx + dx * d, ty + dy * d);
            self.people
                .list
                .iter()
                .position(|p| p.here(b, f) && (x - p.x - 1).abs() <= 1 && (y - p.y - 1).abs() <= 1)
        });
        if let Some(i) = target {
            let slot = self.people.list[i].slot;
            let who = self.people.name(slot);
            let fighting = self.plot.as_ref().is_some_and(|p| p.fighting(slot));
            if self.settings.protect_townspeople && !fighting {
                self.state
                    .say(format!("You hold back from striking the {who}."));
            } else if self.plot_hit(slot) {
                self.people.list[i].flash = PERSON_FLASH;
                if self.people.list[i].gone {
                    self.state.say(format!("You strike down the {who}!"));
                } else if self.state.message.is_none() {
                    self.state.say(format!("You strike the {who}."));
                }
            } else {
                self.people.list[i].gone = true;
                self.state.say(format!("You strike down the {who}!"));
            }
            return;
        }
        if self.items.throw(tx, ty, dx, dy) {
            self.sound(audio::sfx::THROW);
        }
    }

    /// A thrown dagger or axe reaching tile (x, y): a person there is
    /// struck as by a melee blow (`$5D4E` → `$6B96` finds the occupant,
    /// `$4032` sends people, ids `$80` and up, to `$427E`). A
    /// townsperson is spared while Protect townsfolk is on and they are
    /// not fighting, as with a melee blow. Returns whether someone was
    /// there, so the weapon stops.
    fn thrown_hits_person(&mut self, x: i64, y: i64, b: i16, f: i16) -> bool {
        let Some(i) = self
            .people
            .list
            .iter()
            .position(|p| p.here(b, f) && (x - p.x - 1).abs() <= 1 && (y - p.y - 1).abs() <= 1)
        else {
            return false;
        };
        let slot = self.people.list[i].slot;
        let who = self.people.name(slot);
        let fighting = self.plot.as_ref().is_some_and(|p| p.fighting(slot));
        if self.settings.protect_townspeople && !fighting {
            if self.state.message.is_none() {
                self.state
                    .say(format!("You hold back from striking the {who}."));
            }
            return true;
        }
        if self.plot_hit(slot) {
            self.people.list[i].flash = PERSON_FLASH;
            if self.people.list[i].gone {
                self.state.say(format!("You strike down the {who}!"));
            } else if self.state.message.is_none() {
                self.state.say(format!("You strike the {who}."));
            }
        } else {
            self.people.list[i].gone = true;
            self.state.say(format!("You strike down the {who}!"));
        }
        true
    }

    /// A thrown weapon that reached a person stops there: the axe turns
    /// back, the dagger comes back (Remastered) or lands on that tile.
    fn stop_thrown_on_person(&mut self, rules: ThrowRules, b: i16, f: i16) {
        let Some(mut t) = self.items.thrown else {
            return;
        };
        if t.returning {
            return;
        }
        let axe = crate::items::base_type(self.items.slots[t.slot].ty) == crate::items::AXE;
        if axe {
            t.returning = true;
            self.items.thrown = Some(t);
        } else if rules.dagger_returns {
            self.items.thrown = None;
            let s = &mut self.items.slots[t.slot];
            s.owner = tol_amiga::objects::OWNER_PLAYER;
            s.x = -1;
            self.items.pack.push(t.slot);
        } else {
            self.items.thrown = None;
            let s = &mut self.items.slots[t.slot];
            s.owner = tol_amiga::objects::OWNER_MAP;
            s.x = t.x as i16;
            s.y = t.y as i16;
            s.building = b;
            s.layer = f;
        }
    }

    /// Area teleport (`$7C1E`): stairs and doors to dungeons, tunnels and
    /// the tower top.
    pub(crate) fn enter_area(&mut self, n: usize) {
        let Some(a) = self.world.objects.areas.get(n).copied() else {
            return;
        };
        let (tx, ty) = (a.view.0 as i64 + 11, a.view.1 as i64 + 6);
        self.player.x = tx * game::TILE_PX + 4;
        self.player.y = ty * game::TILE_PX + 4;
        self.player.walk = 0;
        self.state.dungeon = None;
        match a.kind {
            AreaKind::Outdoors => {
                self.state.inside = None;
                if DUNGEONS.contains(&(n as u8)) {
                    self.state.dungeon = Some(n as u8);
                }
            }
            AreaKind::Special => {
                self.state.inside = None;
                self.state.dungeon = Some(TOWER_TOP);
            }
            AreaKind::Building { slot, floor } => {
                let placement = self
                    .world
                    .placements
                    .list
                    .iter()
                    .position(|p| p.slot == slot);
                self.state.inside = placement.map(|i| Inside {
                    placement: i,
                    layer: ((floor ^ 3) as usize).min(self.world.layers(i).saturating_sub(1)),
                });
            }
        }
        self.combat.clear_field();
        self.items.thrown = None;
    }

    /// Items on the ground, the thrown weapon.
    pub(crate) fn draw_items(&self, f: &mut Frame, cx: i64, cy: i64) {
        let (b, fl) = self.view_key();
        for s in &self.items.slots {
            if s.visible_in(b, fl) {
                self.world
                    .draw_icon(f, s.ty as usize, s.x as i64 * 8 - cx, s.y as i64 * 8 - cy);
            }
        }
        if let Some(t) = self.items.thrown {
            let base = base_type(self.items.slots[t.slot].ty) as usize;
            let frame = (self.play_ticks / 2 % 8) as usize;
            self.world
                .draw_icon(f, base + frame, t.x * 8 - cx, t.y * 8 - cy);
        }
    }

    /// The hit star (cell `$5E`), centred on a body whose centre is at
    /// screen (`mx`, `bottom` = its feet line), drawn over the body.
    pub(crate) fn draw_strike(&self, f: &mut Frame, mx: i64, bottom: i64) {
        if let Some(s) = self.world.cells.get(crate::combat::STAR_CELL) {
            self.world
                .draw_sprite(f, s, mx - s.w as i64 / 2, bottom - s.bottom() as i64, false);
        }
    }

    /// One person.
    pub(crate) fn draw_person(&self, f: &mut Frame, i: usize, cx: i64, cy: i64) {
        let p = self.people.list[i];
        let (_, n) = self.people.cell(&p);
        let mut cell = self.people.sprite_cell(&p);
        if self.settings.idle_animations {
            let update = self.play_ticks / crate::game::UPDATE_TICKS;
            if let Some(f) = crate::npcs::idle_frame(&p, n, update) {
                cell = self.people.cell(&p).0 + f;
            }
        }
        if let Some(s) = self.world.cells.get(cell) {
            let mx = (p.x + 1) * game::TILE_PX + 4 + p.sub.0 as i64;
            let bottom = (p.y + 3) * game::TILE_PX + p.sub.1 as i64;
            self.world.draw_sprite(
                f,
                s,
                mx - cx - s.w as i64 / 2,
                bottom - cy - s.bottom() as i64,
                false,
            );
        }
        if p.flash > 0 {
            let mx = (p.x + 1) * game::TILE_PX + 4 + p.sub.0 as i64;
            let bottom = (p.y + 3) * game::TILE_PX + p.sub.1 as i64;
            self.draw_strike(f, mx - cx, bottom - cy);
        }
    }

    /// The dialogue box: the last line said, wrapped; a long speech is
    /// shown a page at a time while it stays up.
    /// Draws the conversation box; returns its top edge. With a menu
    /// of `menu_rows` items open (a reply, the topics) the box leaves
    /// room for it above (at least 4 rows of it).
    pub(crate) fn draw_dialogue(&self, f: &mut Frame, menu_rows: Option<usize>) -> Option<usize> {
        let (t, left) = self.state.dialogue.as_ref()?;
        let cols = (f.w.saturating_sub(12) / 8).max(10);
        let lines = wrap(t, cols);
        let mut room = (f.h.saturating_sub(70) / 9).max(3);
        if let Some(n) = menu_rows {
            let menu_h = n.clamp(2, 4) * 10 + 24 + 4;
            room = room.min((f.h.saturating_sub(24 + 10 + menu_h + 6) / 9).max(3));
        }
        let pages = lines.len().div_ceil(room).max(1);
        let total = (t.len() as u32 * DIALOGUE_TICKS_PER_CHAR).max(DIALOGUE_MIN_TICKS);
        let done = total.saturating_sub(*left) as usize;
        let page = (done * pages / total.max(1) as usize).min(pages - 1);
        let shown = &lines[page * room..((page + 1) * room).min(lines.len())];
        let h = shown.len() * 9 + 6;
        let y0 = f.h.saturating_sub(h + 24);
        f.fill_rect(2, y0, f.w - 4, h, [20, 16, 40]);
        f.fill_rect(2, y0, f.w - 4, 1, [200, 180, 120]);
        f.fill_rect(2, y0 + h - 1, f.w - 4, 1, [200, 180, 120]);
        for (k, l) in shown.iter().enumerate() {
            f.text(6, y0 + 3 + k * 9, l, [240, 230, 200]);
        }
        if pages > 1 {
            let m = format!("{}/{}", page + 1, pages);
            f.text(
                f.w.saturating_sub(m.len() * 8 + 6),
                y0 + h - 9,
                &m,
                [200, 180, 120],
            );
        }
        Some(y0)
    }
}

pub(crate) fn facing_delta(f: Facing) -> (i64, i64) {
    match f {
        Facing::Up => (0, -1),
        Facing::Down => (0, 1),
        Facing::Left => (-1, 0),
        Facing::Right => (1, 0),
    }
}

/// Word-wraps `t` to lines of at most `cols` characters.
pub fn wrap(t: &str, cols: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for w in t.split_whitespace() {
        if !line.is_empty() && line.len() + 1 + w.len() > cols {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(w);
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

/// The map as the people see it (`$398A`: their own building and floor).
pub(crate) struct PeopleGround<'a> {
    pub world: &'a crate::world::Overworld,
    /// The player's building and floor ([`Game::view_key`]).
    pub view: (i16, i16),
    pub player: (i64, i64),
}

impl crate::npcs::Ground for PeopleGround<'_> {
    fn attr(&self, p: &crate::npcs::Person, x: i64, y: i64) -> u8 {
        let w = self.world;
        let inside = (p.building >= 0)
            .then(|| {
                w.placements
                    .list
                    .iter()
                    .position(|pl| pl.slot as i16 == p.building)
            })
            .flatten()
            .map(|i| Inside {
                placement: i,
                layer: ((p.layer ^ 3).max(0) as usize).min(w.layers(i).saturating_sub(1)),
            });
        if inside.is_none() && w.is_roof(x, y) {
            return 1;
        }
        w.attr_view(x, y, inside, false)
    }
    fn building(&self, x: i64, y: i64) -> Option<(i16, i16)> {
        let w = self.world;
        let pl = &w.placements.list[w.placement_at(x, y)?];
        Some((
            pl.slot as i16,
            (w.placements.entry_layer[pl.piece] ^ 3) as i16,
        ))
    }
    fn visible(&self, p: &crate::npcs::Person) -> bool {
        let (cx, cy) = p.centre();
        p.here(self.view.0, self.view.1)
            && (cx - self.player.0).abs() <= crate::story::SCREEN.0
            && (cy - self.player.1).abs() <= crate::story::SCREEN.1
    }
    fn occupied(&self, p: &crate::npcs::Person, x: i64, y: i64) -> bool {
        p.here(self.view.0, self.view.1)
            && (x + 1 - self.player.0).abs() <= 2
            && (y + 1 - self.player.1).abs() <= 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_words() {
        assert_eq!(wrap("a bb ccc dddd", 6), vec!["a bb", "ccc", "dddd"]);
        assert!(wrap("", 5).is_empty());
    }
}
