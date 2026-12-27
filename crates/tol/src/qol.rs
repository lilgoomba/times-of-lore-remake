//! The game's menus and the quality-of-life features built on them:
//! saving and loading (save anywhere, quick save, the inn save), fast
//! travel, the settings menu and the Amiga command icons. See
//! docs/nes-qol.md for which NES change each one comes from.

use crate::game::Facing;
use crate::menu::{Action, Item, Nav, Outcome, Page};
use crate::save::{play_time, SaveGame, Slot};
use crate::settings::{self, FastTravel, ENTRIES};
use crate::travel::{self, TOWNS};
use crate::world::Inside;
use crate::{Game, WorldTerrain};

/// The building piece type of inns (Eralan's inn and the Last Hope Inn).
const INN_PIECE: usize = 1;

pub fn parse_slot(s: &str) -> Result<Slot, String> {
    match s.to_ascii_lowercase().as_str() {
        "quick" => Ok(Slot::Quick),
        "inn" => Ok(Slot::Inn),
        n => n
            .parse::<u8>()
            .ok()
            .filter(|n| (1..=crate::save::SLOTS).contains(n))
            .map(Slot::Numbered)
            .ok_or_else(|| format!("slot must be 1-{}, quick or inn", crate::save::SLOTS)),
    }
}

pub fn parse_page(s: &str) -> Result<Page, String> {
    Ok(match s {
        "command" => Page::Command,
        "pause" => Page::Pause,
        "save" => Page::Save,
        "load" => Page::Load,
        "travel" => Page::Travel,
        "settings" => Page::Settings,
        "inn" => Page::Inn,
        "title" => Page::Title,
        "newgame" => Page::NewGame,
        "controller" | "gamepad" => Page::Gamepad,
        "journal" => Page::Journal,
        "log" => Page::Log,
        _ => {
            return Err(format!(
                "unknown menu {s:?} (command, pause, save, load, travel, settings, controller, inn, title, newgame)"
            ))
        }
    })
}

impl Game {
    /// Whether the world stands still: always in the game-options pages;
    /// in the command menu only with `pause_in_menus` (NES QoL item 1;
    /// on the Amiga only people stop there, monsters keep going).
    pub(crate) fn world_paused(&self) -> bool {
        match self.menu.stack.first() {
            None => false,
            Some(s) if matches!(s.page, Page::Command | Page::Inn) => self.settings.pause_in_menus,
            Some(_) => true,
        }
    }

    pub(crate) fn in_inn(&self) -> bool {
        self.state
            .inside
            .is_some_and(|i| self.world.placements.list[i.placement].piece == INN_PIECE)
    }

    /// The town around the player, if any.
    pub(crate) fn here(&self) -> Option<&'static travel::Town> {
        let (tx, ty) = self.player.tile();
        travel::town_at(&self.world, tx, ty)
    }

    pub(crate) fn update_visited(&mut self) {
        if let Some(t) = self.here() {
            if !self.visited.iter().any(|v| v == t.id) {
                self.visited.push(t.id.to_string());
                if self.settings.fast_travel != FastTravel::Off && self.visited.len() > 1 {
                    self.state.say(format!("{}: added to fast travel.", t.name));
                }
            }
        }
    }

    pub(crate) fn place_name(&self) -> String {
        let town = self.here().map(|t| t.name);
        match (self.state.inside, town) {
            (Some(_), Some(t)) if self.in_inn() => format!("{t}, the inn"),
            (Some(_), Some(t)) => format!("{t}, indoors"),
            (Some(_), None) => "indoors".into(),
            (None, Some(t)) => t.to_string(),
            (None, None) => "the wilds".into(),
        }
    }

    pub(crate) fn open_menu(&mut self, page: Page) {
        // Dead: the Amiga locks the icon bar on game options, so every
        // menu key opens the death choices.
        let page = if self.combat.dead.is_some() && matches!(page, Page::Pause | Page::Command) {
            Page::Death
        } else {
            page
        };
        if self.ending.is_some() && matches!(page, Page::Pause | Page::Command) {
            self.ending_next();
            return;
        }
        let (title, items) = self.page_items(page);
        self.menu.push(page, title, items);
    }

    pub(crate) fn refresh_menu(&mut self) {
        if let Some(page) = self.menu.top().map(|s| s.page) {
            let (_, items) = self.page_items(page);
            self.menu.refresh(items);
        }
    }

    fn slot_value(&self, slot: Slot) -> (String, bool) {
        let Some(dir) = &self.saves else {
            return ("no save folder".into(), false);
        };
        match dir.read(slot) {
            Ok(g) => (format!("{} {}", g.place, play_time(g.play_ticks)), true),
            Err(_) if dir.exists(slot) => ("damaged".into(), false),
            Err(_) => ("empty".into(), false),
        }
    }

    fn page_items(&self, page: Page) -> (String, Vec<Item>) {
        let s = &self.settings;
        match page {
            Page::Command if self.icon_bar_menu() => {
                // The original icon bar, left to right: Talk, Examine,
                // Inventory, Take, Drop, Give, Use, game options (disk).
                let talk = if self.innkeeper_near().is_some() {
                    "Talk to the innkeeper"
                } else {
                    "Talk"
                };
                let items = vec![
                    Item::new(talk, Action::Command("talk")),
                    Item::new("Examine", Action::Command("examine")),
                    Item::new("Inventory", Action::Command("inventory")),
                    Item::new("Take", Action::Command("take")),
                    Item::new("Drop", Action::Command("drop")),
                    Item::new("Give", Action::Command("give")),
                    Item::new("Use", Action::Command("use")),
                    Item::new("Game options", Action::Open(Page::Pause)),
                ];
                ("Command".into(), items)
            }
            Page::Command => {
                let talk = if self.innkeeper_near().is_some() {
                    "Talk to the innkeeper"
                } else {
                    "Talk"
                };
                let mut items = vec![
                    Item::new(talk, Action::Command("talk")),
                    Item::new("Examine", Action::Command("examine")),
                    Item::new("Inventory", Action::Command("inventory")),
                    Item::new("Drop", Action::Command("drop")),
                    Item::new("Take", Action::Command("take")),
                    Item::new("Use", Action::Command("use")),
                    Item::new("Give", Action::Command("give")),
                ];
                if s.save_anywhere || s.fast_travel != FastTravel::Off {
                    let wait_label = if self.combat.night() {
                        "Wait until day"
                    } else {
                        "Wait until night"
                    };
                    items.push(
                        Item::new(wait_label, Action::Command("wait"))
                            .help("pass time until nightfall or daybreak"),
                    );
                }
                items.push(Item::new("Game options", Action::Open(Page::Pause)));
                ("Command".into(), items)
            }
            Page::Pause => {
                let mut items = vec![Item::new("Resume", Action::Close)];
                items.push(if s.save_anywhere {
                    Item::new("Save game", Action::Open(Page::Save))
                } else {
                    Item::new("Save game", Action::Open(Page::Save))
                        .enabled(false)
                        .help("Classic rules: take lodging at an inn to save")
                });
                items.push(
                    Item::new("Load game", Action::Open(Page::Load))
                        .help("go back to a saved game"),
                );
                if self.icon_bar_menu() && (s.save_anywhere || s.fast_travel != FastTravel::Off) {
                    // The icon bar has only the eight original icons, so
                    // the Remastered wait is offered here instead.
                    let wait_label = if self.combat.night() {
                        "Wait until day"
                    } else {
                        "Wait until night"
                    };
                    items.push(
                        Item::new(wait_label, Action::Command("wait"))
                            .help("pass time until nightfall or daybreak"),
                    );
                }
                if s.fast_travel != FastTravel::Off {
                    items.push(
                        Item::new("Fast travel", Action::Open(Page::Travel))
                            .help("teleport to a main location"),
                    );
                }
                items.push(
                    Item::new("Journal", Action::Open(Page::Journal))
                        .help("quest objective, clues heard and keywords"),
                );
                items.push(
                    Item::new("Conversation log", Action::Open(Page::Log))
                        .help("reread everything people have said"),
                );
                items.push(Item::new("Settings", Action::Open(Page::Settings)));
                items.push(
                    Item::new("Quit to main menu", Action::ToTitle)
                        .help("unsaved progress is lost"),
                );
                items.push(Item::new("Quit", Action::Quit).help("close the game"));
                (
                    format!(
                        "Paused - {}  {}",
                        self.place_name(),
                        play_time(self.play_ticks)
                    ),
                    items,
                )
            }
            Page::Save => {
                let items = Slot::all()
                    .into_iter()
                    .filter(|&sl| sl != Slot::Inn)
                    .map(|sl| {
                        let (v, _) = self.slot_value(sl);
                        Item::new(sl.label(), Action::SaveTo(sl))
                            .value(v)
                            .enabled(self.saves.is_some())
                    })
                    .collect();
                ("Save game".into(), items)
            }
            Page::Load => {
                let items = Slot::all()
                    .into_iter()
                    .map(|sl| {
                        let (v, ok) = self.slot_value(sl);
                        let it = Item::new(sl.label(), Action::LoadFrom(sl))
                            .value(v)
                            .enabled(ok);
                        if sl == Slot::Inn {
                            it.help("your last night at an inn")
                        } else {
                            it
                        }
                    })
                    .collect();
                ("Load game".into(), items)
            }
            Page::Travel => {
                let here = self.here().map(|t| t.id);
                let items = TOWNS
                    .iter()
                    .map(|t| {
                        let known = s.fast_travel == FastTravel::All
                            || self.scroll_travel
                            || self.visited.iter().any(|v| v == t.id);
                        let label = if known { t.name } else { "???" };
                        let value = if here == Some(t.id) {
                            "here"
                        } else if known {
                            ""
                        } else {
                            "not visited"
                        };
                        Item::new(label, Action::TravelTo(t.id))
                            .value(value)
                            .enabled(known && here != Some(t.id))
                    })
                    .collect();
                ("Fast travel".into(), items)
            }
            Page::Settings => {
                let mut items = vec![
                    Item::new("Remastered defaults", Action::RemasteredPreset)
                        .help("Amiga game with all the NES improvements"),
                    Item::new("Classic (Amiga) rules", Action::ClassicPreset)
                        .help("every improvement off: the 1988 Amiga game"),
                ];
                items.push(
                    Item::new("Controller", Action::Open(Page::Gamepad))
                        .help("rebind the buttons, stick dead zone, rumble, button names"),
                );
                for e in ENTRIES.iter().filter(|e| e.section != "gamepad") {
                    let v = s.get(e.key).unwrap_or_default();
                    let editable = !e.options.is_empty();
                    let help = if editable {
                        e.help.to_string()
                    } else {
                        "change keys in settings.ini".into()
                    };
                    items.push(
                        Item::new(e.label, Action::Setting(e.key))
                            .value(v)
                            .help(help)
                            .enabled(editable),
                    );
                }
                ("Settings".into(), items)
            }
            Page::Inn => {
                let items = vec![
                    Item::new("Ask for lodging", Action::Lodge)
                        .value(format!("{} gold", crate::play::LODGING_GOLD))
                        .help("a night's rest; the game is saved at the inn"),
                    Item::new("Goodbye", Action::Close),
                ];
                ("Innkeeper".into(), items)
            }
            Page::Pick(p) => self.pick_items(p),
            Page::Talk(slot) => self.talk_items(slot),
            Page::Topics(slot) => self.topic_items(slot),
            Page::Reply(slot) => self.reply_items(slot),
            Page::Title | Page::NewGame => self.title_items(page),
            Page::Gamepad => self.gamepad_items(),
            Page::Journal => ("Journal".into(), self.journal_items()),
            Page::Log => ("Conversation log".into(), self.log_items()),
            Page::Death => ("You collapse, dead.".into(), self.death_items()),
        }
    }

    /// Whether the command menu is the original icon bar along the
    /// bottom of the TOL.PIC frame (Classic view with the frame on).
    pub(crate) fn icon_bar_menu(&self) -> bool {
        self.settings.amiga_frame
            && self.settings.view == settings::View::Classic
            && self.world.screen_frame.is_some()
    }

    /// A key press while the menu is open.
    pub(crate) fn menu_nav(&mut self, n: Nav) {
        if self.intro.is_some() {
            self.intro_nav(n);
            return;
        }
        // On the icon bar Left/Right (and the shoulders) walk along the
        // icons, like Up/Down.
        let n = if self.icon_bar_menu() && self.menu.top().is_some_and(|t| t.page == Page::Command)
        {
            match n {
                Nav::Left => Nav::Up,
                Nav::Right => Nav::Down,
                n => n,
            }
        } else {
            n
        };
        match self.menu.nav(n) {
            Outcome::Act(a, dir) => self.act(a, dir),
            Outcome::None | Outcome::Closed => {}
        }
        // The main menu cannot be closed, only left by its choices.
        if self.title && !self.menu.is_open() {
            self.open_menu(Page::Title);
        }
    }

    fn act(&mut self, a: Action, dir: i32) {
        match a {
            Action::Close => self.menu.close(),
            Action::Open(p) => self.open_menu(p),
            Action::Command(c) => self.command(c),
            Action::SaveTo(slot) => {
                self.save_to(slot);
                self.menu.close();
            }
            Action::LoadFrom(slot) => {
                self.load_from(slot);
                self.title = false;
                self.menu.close();
            }
            Action::TravelTo(id) => {
                self.travel_to(id);
                self.menu.close();
            }
            Action::Setting(key) => {
                self.settings.cycle(key, dir);
                self.settings_changed();
            }
            Action::ClassicPreset => {
                self.settings = self.settings.with_classic_rules();
                self.settings_changed();
            }
            Action::RemasteredPreset => {
                self.settings = self.settings.with_remastered_rules();
                self.settings_changed();
            }
            Action::Lodge => {
                self.menu.close();
                self.lodge();
            }
            Action::Pick(p, n) => self.do_pick(p, n),
            Action::Say(slot, s) => self.do_say(slot, s),
            Action::Quit => self.quit = true,
            Action::Continue => self.continue_game(),
            Action::NewGame(c) => self.new_game(c),
            Action::Intro => self.start_intro(),
            Action::ToTitle => {
                self.combat.dead = None;
                self.show_title();
            }
            Action::DeathScore => {
                self.state
                    .say(format!("Your score is {} points.", self.combat.score));
            }
            Action::DeathLoad => self.death_load(),
            Action::Rebind(key) => self.start_rebind(key),
            Action::ResetPad => self.reset_pad(),
        }
    }

    pub(crate) fn settings_changed(&mut self) {
        self.combat.rules = crate::combat_rules(&self.settings);
        if let Some(p) = &self.settings_path {
            if let Err(e) = settings::save(&self.settings, p) {
                self.state.say(format!("Settings not saved: {e}"));
            }
        }
        self.refresh_menu();
    }

    /// Lodging at an inn (`$AC6A`): pay 10 gold, sleep (health comes
    /// back, +2 a step through the night), and the game is saved at the
    /// inn. Classic rules take the boots off (NES QoL item 6 keeps them).
    pub(crate) fn lodge(&mut self) {
        if !self.in_inn() && self.innkeeper_near().is_none() {
            self.state.say("You can only take lodging at an inn.");
            return;
        }
        if !self.pay_lodging() {
            return;
        }
        let rested = match self.bed() {
            Some(bed) => {
                self.sleep_in(bed);
                "You sleep in the inn's bed until morning. The game is saved at the inn."
            }
            None => {
                self.combat.set_health(crate::combat::MAX_HEALTH);
                "You rest for the night. The game is saved at the inn."
            }
        };
        match self.write_slot(Slot::Inn) {
            Ok(()) => self.state.say(rested),
            Err(e) => self.state.say(format!("Could not save: {e}")),
        }
    }

    /// The bed of the innkeeper in reach, else of the inn the player is in.
    fn bed(&self) -> Option<tol_amiga::lore::Bed> {
        let beds = &self.world.lore.beds;
        if let Some(slot) = self.innkeeper_near() {
            if let Some(b) = beds.iter().find(|b| b.innkeeper as usize == slot) {
                return Some(*b);
            }
        }
        let here = self.state.inside?.placement;
        beds.iter()
            .find(|b| {
                let (x, y) = b.sleep();
                self.world.placement_at(x, y) == Some(here)
            })
            .copied()
    }

    /// The night at the inn (`$AC6A`): into bed, then a quarter hour at a
    /// time until hour 5, healing 2 each (to 99), the people catching up
    /// with their schedules (`$1E56` with `$53A4` set); then out of bed.
    pub(crate) fn sleep_in(&mut self, bed: tol_amiga::lore::Bed) {
        use crate::combat::{HOUR_TICKS, MAX_HEALTH};
        let quarter = HOUR_TICKS / 4;
        self.combat.clock -= self.combat.clock % HOUR_TICKS;
        let ground_people = |g: &mut Game, hour: u8| {
            let ground = crate::play::PeopleGround {
                world: &g.world,
                view: g.view_key(),
                player: g.player.tile(),
            };
            let mut people = std::mem::take(&mut g.people);
            people.run_schedules(hour, true, &ground);
            g.people = people;
        };
        loop {
            self.combat.clock += quarter;
            let h = self.combat.health();
            self.combat.set_health((h + 2).min(MAX_HEALTH));
            let hour = self.combat.hour() as u8;
            ground_people(self, hour);
            if hour == 5 {
                break;
            }
        }
        self.people_to_plot();
        let (wx, wy) = bed.wake();
        self.player.x = wx * crate::game::TILE_PX + crate::game::TILE_PX / 2;
        self.player.y = wy * crate::game::TILE_PX + crate::game::TILE_PX / 2;
        self.player.facing = crate::game::Facing::Down;
        self.player.stop();
        if let Some(i) = self.world.placement_at(wx, wy) {
            // `$AC6A` puts the player on floor 2 of the inn.
            let layer = 2usize ^ 3;
            self.state.inside = Some(Inside {
                placement: i,
                layer: layer.min(self.world.layers(i).saturating_sub(1)),
            });
        }
        if let Some((_, c)) = self.state.exit.as_mut() {
            *c = crate::BED_EXIT_PX;
        }
        self.state.dialogue = None;
    }

    /// Remember a line of conversation ("speaker: text") in the log.
    pub(crate) fn note_conversation(&mut self, line: &str) {
        let line = line.trim();
        if line.is_empty() || line.ends_with(": ...") {
            return;
        }
        if self.conversation.last().is_some_and(|l| l == line) {
            return;
        }
        self.conversation.push(line.to_string());
        const MAX: usize = 200;
        if self.conversation.len() > MAX {
            let drop = self.conversation.len() - MAX;
            self.conversation.drain(..drop);
        }
    }

    /// The conversation log as menu rows, long speeches wrapped.
    fn log_items(&self) -> Vec<Item> {
        let mut items = Vec::new();
        if self.conversation.is_empty() {
            items.push(Item::new("(nobody has said anything yet)", Action::Close).enabled(false));
        }
        let width = match self.settings.view {
            settings::View::Classic => 24,
            _ => 44,
        };
        for line in &self.conversation {
            for (n, part) in crate::play::wrap(line, width).into_iter().enumerate() {
                let text = if n == 0 { part } else { format!("  {part}") };
                items.push(Item::new(text, Action::Close));
            }
        }
        items.push(Item::new("Back", Action::Close));
        items
    }

    /// Remember a line heard in conversation for the journal.
    pub(crate) fn note_clue(&mut self, line: &str) {
        let line = line.trim();
        if line.is_empty() || line.ends_with(": ...") {
            return;
        }
        if self.journal_clues.iter().any(|c| c == line) {
            return;
        }
        self.journal_clues.push(line.to_string());
        const MAX: usize = 40;
        if self.journal_clues.len() > MAX {
            let drop = self.journal_clues.len() - MAX;
            self.journal_clues.drain(..drop);
        }
    }

    fn journal_items(&self) -> Vec<Item> {
        let mut items = Vec::new();
        // Same wrap width as the conversation log, so Classic's small
        // window does not clip a long objective or clue.
        let width = match self.settings.view {
            settings::View::Classic => 24,
            _ => 44,
        };
        let push_wrapped = |items: &mut Vec<Item>, text: &str, enabled: bool| {
            let parts = crate::play::wrap(text, width);
            if parts.is_empty() {
                items.push(Item::new(text, Action::Close).enabled(enabled));
                return;
            }
            for (n, part) in parts.into_iter().enumerate() {
                let line = if n == 0 { part } else { format!("  {part}") };
                items.push(Item::new(line, Action::Close).enabled(enabled));
            }
        };
        items.push(Item::new("Objective", Action::Close).enabled(false));
        push_wrapped(&mut items, self.objective().text, true);
        items.push(Item::new("Clues heard", Action::Close).enabled(false));
        if self.journal_clues.is_empty() {
            items.push(Item::new("(none yet)", Action::Close).enabled(false));
        } else {
            for c in &self.journal_clues {
                push_wrapped(&mut items, c, true);
            }
        }
        items.push(Item::new("Keywords not yet asked", Action::Close).enabled(false));
        if self.people.keywords.is_empty() {
            items.push(Item::new("(none)", Action::Close).enabled(false));
        } else {
            for k in &self.people.keywords {
                push_wrapped(&mut items, k, true);
            }
        }
        let asked: Vec<&String> = self
            .journal_asked
            .iter()
            .filter(|k| !self.people.keywords.contains(k))
            .collect();
        if !asked.is_empty() {
            items.push(Item::new("Keywords already asked", Action::Close).enabled(false));
            for k in asked {
                push_wrapped(&mut items, k, true);
            }
        }
        items.push(Item::new("Back", Action::Close));
        items
    }

    /// The choices after death. The Amiga locks its icon bar on game
    /// options, whose list is "score", "load game", "pause game"
    /// (`$DBAB`); only a successful load ends the death loop (`$AA8E`
    /// sets `$53BC`). Remastered adds a way back to the main menu.
    fn death_items(&self) -> Vec<Item> {
        let mut items = vec![Item::new("Score", Action::DeathScore).help("show your score")];
        let save = self.newest_save();
        let load = Item::new("Load game", Action::DeathLoad).help("go back to the saved game");
        items.push(match save {
            Some(_) => load,
            None => load.enabled(false).help("no saved game to load"),
        });
        items.push(
            Item::new("Pause game", Action::Close).help("stay here; a menu key opens this again"),
        );
        if self.settings.save_anywhere {
            items.push(Item::new("Main menu", Action::ToTitle).help("back to the main menu"));
        }
        items
    }

    /// Death menu "Load game": load the newest allowed save and revive.
    pub(crate) fn death_load(&mut self) {
        let Some(sl) = self.newest_save() else {
            self.state.say("There is no saved game.");
            return;
        };
        self.menu.close();
        self.load_from(sl);
        if self.combat.health() > crate::combat::DEAD_AT {
            self.combat.dead = None;
        }
    }

    pub(crate) fn snapshot(&self) -> SaveGame {
        let p = self.player;
        SaveGame {
            x: p.x,
            y: p.y,
            facing: match p.facing {
                Facing::Down => 0,
                Facing::Up => 1,
                Facing::Left => 2,
                Facing::Right => 3,
            },
            character: self.character,
            inside: self
                .state
                .inside
                .map(|i| (self.world.placements.list[i.placement].slot, i.layer)),
            visited: self.visited.clone(),
            play_ticks: self.play_ticks,
            place: self.place_name(),
            health: self.combat.health(),
            score: self.combat.score,
            items: self
                .items
                .slots
                .iter()
                .map(|s| [s.ty as i16, s.x, s.y, s.layer, s.building, s.owner])
                .collect(),
            pack: self.items.pack.clone(),
            gold: self.items.gold,
            food: self.items.food,
            hunger: Some(self.hunger),
            boots: self.items.boots,
            charges: (self.items.scroll_charges, self.items.potion_charges),
            dungeon: self.state.dungeon,
            gone: self
                .people
                .list
                .iter()
                .filter(|p| p.gone)
                .map(|p| p.slot)
                .collect(),
            keywords: self.people.keywords.clone(),
            flags: Vec::new(),
            story: self
                .plot
                .as_ref()
                .map(|p| p.save_text())
                .unwrap_or_default(),
            explored: self.explored.to_hex(),
            prince: self.prince_visited,
            clock: Some(self.combat.clock),
            journal_clues: self.journal_clues.clone(),
            journal_asked: self.journal_asked.clone(),
            conversation: self.conversation.clone(),
            people: self
                .people
                .list
                .iter()
                .map(|p| {
                    let t = p.target;
                    vec![
                        p.slot as i64,
                        p.x,
                        p.y,
                        p.home.0,
                        p.home.1,
                        p.kind as i64,
                        p.dir as i64,
                        p.layer as i64,
                        p.building as i64,
                        p.gone as i64,
                        p.frame as i64,
                        p.state as i64,
                        p.pc as i64,
                        t.is_some() as i64,
                        t.map_or(0, |t| t.x as i64),
                        t.map_or(0, |t| t.y as i64),
                        t.map_or(0, |t| t.layer as i64),
                        t.map_or(0, |t| t.building as i64),
                        p.steps as i64,
                        p.sub.0 as i64,
                        p.sub.1 as i64,
                    ]
                })
                .collect(),
            people_hour: self.people.hour,
        }
    }

    pub(crate) fn restore(&mut self, g: &SaveGame) {
        self.player.x = g.x;
        self.player.y = g.y;
        self.player.walk = 0;
        self.player.facing = match g.facing {
            1 => Facing::Up,
            2 => Facing::Left,
            3 => Facing::Right,
            _ => Facing::Down,
        };
        self.character = g.character.min(2);
        self.state.inside = g.inside.and_then(|(slot, layer)| {
            let i = self
                .world
                .placements
                .list
                .iter()
                .position(|p| p.slot == slot)?;
            Some(Inside {
                placement: i,
                layer: layer.min(self.world.layers(i).saturating_sub(1)),
            })
        });
        self.visited = g.visited.clone();
        self.play_ticks = g.play_ticks;
        // Older saves have no health (0): full health.
        self.combat
            .set_health(if g.health > crate::combat::DEAD_AT {
                g.health
            } else {
                crate::combat::MAX_HEALTH
            });
        self.combat.score = g.score.min(999_999);
        self.combat.clear_field();
        // Items and people; older saves have none: the starting state.
        self.reset_objects();
        if !g.items.is_empty() && g.items.len() == self.items.slots.len() {
            for (s, w) in self.items.slots.iter_mut().zip(&g.items) {
                *s = crate::items::Slot {
                    ty: w[0].clamp(0, 127) as u8,
                    x: w[1],
                    y: w[2],
                    layer: w[3],
                    building: w[4],
                    owner: w[5],
                };
            }
            self.items.pack = g
                .pack
                .iter()
                .copied()
                .filter(|&p| p < self.items.slots.len())
                .collect();
            self.items.gold = g.gold;
            self.items.food = g.food;
            self.items.boots = g.boots;
            self.items.scroll_charges = g.charges.0;
            self.items.potion_charges = g.charges.1;
        }
        for p in self.people.list.iter_mut() {
            p.gone = g.gone.contains(&p.slot);
        }
        self.people.keywords = g.keywords.clone();
        self.hunger = g.hunger.unwrap_or(crate::HUNGER_START);
        self.restore_plot(g);
        // The clock: saved directly, or (older saves) the hour kept in
        // the story memory, which the two AM-GAME builds store at
        // different addresses.
        if let Some(c) = g.clock {
            self.combat.clock = c;
        } else if let Some(h) = crate::story::saved_hour(&g.story.0) {
            let hour_ticks = crate::combat::HOUR_TICKS;
            self.combat.clock = (h as u64 + 16 - crate::combat::START_HOUR) % 16 * hour_ticks;
        }
        // Saves from before the drop fix can hold an unnamed item (43).
        self.items.remove_unnamed();
        self.explored = crate::map::Explored::from_hex(&g.explored);
        self.prince_visited = g.prince;
        self.journal_clues = g.journal_clues.clone();
        self.journal_asked = g.journal_asked.clone();
        self.conversation = g.conversation.clone();
        self.map = None;
        self.state.dungeon = g.dungeon.filter(|_| g.inside.is_none());
        if !self.restore_people(g) {
            // Older saves: start the schedules over and catch up.
            self.people_catch_up();
        }
        self.state.dialogue = None;
    }

    /// Puts every placed person back where the save left it, mid
    /// schedule. Returns false for older saves without that data.
    fn restore_people(&mut self, g: &SaveGame) -> bool {
        if g.people.is_empty() {
            return false;
        }
        let mut restored = 0;
        for r in &g.people {
            if r.len() != crate::save::PEOPLE_FIELDS {
                continue;
            }
            let Some(p) = self
                .people
                .list
                .iter_mut()
                .find(|p| p.slot == r[0] as usize)
            else {
                continue;
            };
            p.x = r[1];
            p.y = r[2];
            p.home = (r[3], r[4]);
            p.kind = r[5].clamp(0, 255) as u8;
            p.dir = r[6].clamp(0, 3) as u8;
            p.layer = r[7].clamp(-128, 127) as i16;
            p.building = r[8].clamp(-32768, 32767) as i16;
            p.gone = r[9] != 0 || g.gone.contains(&p.slot);
            p.frame = r[10].clamp(0, 255) as u8;
            p.state = r[11].clamp(-32768, 32767) as i16;
            p.pc = r[12].max(0) as usize;
            p.target = (r[13] != 0).then(|| tol_amiga::schedules::Point {
                x: r[14].clamp(-32768, 32767) as i16,
                y: r[15].clamp(-32768, 32767) as i16,
                layer: r[16].clamp(-128, 127) as i8,
                building: r[17].clamp(-128, 127) as i8,
            });
            p.steps = r[18].clamp(0, 255) as u8;
            p.sub = (r[19].clamp(-128, 127) as i8, r[20].clamp(-128, 127) as i8);
            restored += 1;
        }
        if restored == 0 {
            return false;
        }
        self.people.hour = Some(g.people_hour.unwrap_or(self.combat.hour() as u8));
        self.people_to_plot();
        true
    }

    fn write_slot(&mut self, slot: Slot) -> Result<(), String> {
        self.plot_sync_in();
        let dir = self.saves.as_ref().ok_or("no folder for saved games")?;
        dir.write(slot, &self.snapshot())
    }

    pub(crate) fn save_to(&mut self, slot: Slot) {
        if !self.settings.save_anywhere && slot != Slot::Inn {
            self.state
                .say("Classic rules: take lodging at an inn to save.");
            return;
        }
        match self.write_slot(slot) {
            Ok(()) => self.state.say(format!("Game saved: {}.", slot.label())),
            Err(e) => self.state.say(format!("Could not save: {e}")),
        }
    }

    pub(crate) fn load_from(&mut self, slot: Slot) {
        let r = self
            .saves
            .as_ref()
            .ok_or_else(|| "no folder for saved games".to_string())
            .and_then(|d| d.read(slot));
        match r {
            Ok(g) => {
                self.restore(&g);
                self.state.say(format!("Game loaded: {}.", slot.label()));
            }
            Err(e) => self.state.say(format!("Could not load: {e}")),
        }
    }

    /// F5: quick save (or, with classic rules, a reminder).
    pub(crate) fn quick_save(&mut self) {
        self.save_to(Slot::Quick);
    }

    /// F9: quick load; with classic rules the Amiga's "Load game",
    /// which goes back to the last inn.
    pub(crate) fn quick_load(&mut self) {
        let slot = if self.settings.save_anywhere {
            Slot::Quick
        } else {
            Slot::Inn
        };
        self.load_from(slot);
    }

    pub(crate) fn travel_to(&mut self, id: &str) {
        let Some(t) = travel::town(id) else { return };
        let scroll = std::mem::take(&mut self.scroll_travel);
        if self.settings.fast_travel == FastTravel::Off && !scroll {
            return;
        }
        if !scroll
            && self.settings.fast_travel == FastTravel::Visited
            && !self.visited.iter().any(|v| v == id)
        {
            self.state.say("You have not been there yet.");
            return;
        }
        let mut outdoors = crate::State::default();
        let dest = travel::arrival(
            &self.world,
            t,
            &WorldTerrain {
                world: &self.world,
                state: &mut outdoors,
                bodies: Vec::new(),
                npc_centres: Vec::new(),
                plot: None,
            },
        );
        match dest {
            Some((x, y)) => {
                self.player.x = x;
                self.player.y = y;
                self.player.walk = 0;
                self.state.inside = None;
                self.state.dungeon = None;
                self.state.say(format!("You travel to {}.", t.name));
            }
            None => self.state.say(format!("The way to {} is lost.", t.name)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classic_journal_lines_wrap_like_the_log() {
        let Some(path) = std::env::var_os("TOL_AMIGA") else {
            // The wrap itself is the same helper the log uses.
            let lines = crate::play::wrap("Speak with the Prior at the Eralan inn (home yet)", 24);
            assert!(lines.len() > 1);
            assert!(lines.iter().all(|l| l.chars().count() <= 24));
            return;
        };
        let src = tol_amiga::source::AmigaSource::open(std::path::Path::new(&path)).unwrap();
        let world = crate::world::Overworld::load(&src).unwrap();
        let mut settings = crate::settings::Settings::default();
        settings.view = settings::View::Classic;
        let mut g = Game::new(world, &crate::Args::default(), settings);
        g.journal_clues
            .push("Speak with the Prior at the Eralan inn about the missing Urn".into());
        let items = g.journal_items();
        // Continuation lines are indented by two spaces, as in the log.
        assert!(items.iter().all(|i| i.label.chars().count() <= 26));
        assert!(items
            .iter()
            .all(|i| i.label.trim_start().chars().count() <= 24));
        assert!(items.iter().any(|i| i.label.starts_with("  ")));
    }
}
