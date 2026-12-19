//! Controller play: what a pad button does on each screen, the
//! Settings > Controller page (rebinding by pressing a button), the
//! rumble requests and the button prompts, which follow the device last
//! used (keyboard, or the pad's family). The SDL side is in `main.rs`;
//! the button and stick logic in `pad.rs`.

use crate::menu::{Action, Item, Page};
use crate::pad::{self, Button, Device, Family};
use crate::Game;

/// How long the rebind screen waits for a button (milliseconds).
pub const REBIND_WAIT_MS: u64 = 5000;

/// A prompt: which action's button or key to name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prompt {
    Confirm,
    Back,
    Change,
    Attack,
}

impl Game {
    /// A pad button went down (not the D-pad in menus: `main.rs` sends
    /// that through the key repeat as [`Nav`]).
    pub(crate) fn pad_button(&mut self, b: Button) {
        if let Some(a) = self.rebinding {
            if b.dpad().is_none() {
                self.rebinding = None;
                self.settings.pad.rebind(a, b);
                self.sound(crate::audio::sfx::CONFIRM);
                self.settings_changed();
            }
            return;
        }
        if self.map.is_some() {
            self.map_button(b);
            return;
        }
        if self.intro.is_some() || self.menu.is_open() {
            if let Some(n) = self.settings.pad.menu_nav(b) {
                self.menu_nav(n);
            }
            return;
        }
        if let Some(n) = b.dpad() {
            // Walking is the held state (main.rs); nothing to do here.
            let _ = n;
            return;
        }
        match self.settings.pad.action(b) {
            Some(pad::Action::Attack) => self.attack(),
            Some(pad::Action::Command) => self.open_menu(Page::Command),
            Some(pad::Action::Pause) => self.open_menu(Page::Pause),
            Some(pad::Action::Inventory) if self.ending.is_none() => self.command("inventory"),
            Some(pad::Action::Talk) if self.ending.is_none() => self.command("talk"),
            Some(pad::Action::Take) if self.ending.is_none() => self.command("take"),
            Some(pad::Action::QuickSave) if self.ending.is_none() => self.quick_save(),
            Some(pad::Action::QuickLoad) if self.ending.is_none() => self.quick_load(),
            Some(pad::Action::Map) => self.toggle_map(),
            _ => {}
        }
    }

    /// Starts waiting for a button for a `pad_*` setting.
    pub(crate) fn start_rebind(&mut self, key: &str) {
        self.rebinding = pad::Action::from_key(key);
        self.refresh_menu();
    }

    /// Stops waiting (Esc, or nothing pressed in time).
    pub(crate) fn cancel_rebind(&mut self) {
        if self.rebinding.take().is_some() {
            self.refresh_menu();
        }
    }

    pub(crate) fn reset_pad(&mut self) {
        let d = crate::settings::Settings::default();
        self.settings.pad = d.pad;
        self.settings.stick_deadzone = d.stick_deadzone;
        self.settings.rumble = d.rumble;
        self.settings.pad_prompts = d.pad_prompts;
        self.state.say("Controller: default buttons.");
        self.settings_changed();
    }

    /// A pad was unplugged: pause a game in progress (and the held
    /// buttons are released by `main.rs`).
    pub(crate) fn pad_lost(&mut self) {
        self.cancel_rebind();
        let playing =
            !self.title && self.intro.is_none() && self.ending.is_none() && !self.menu.is_open();
        if playing {
            self.open_menu(Page::Pause);
            self.state.say("Controller disconnected: paused.");
        }
    }

    /// The player was hit or died: ask for a rumble (taken by `main.rs`).
    pub(crate) fn rumble(&mut self, r: pad::Rumble) {
        if self.settings.rumble {
            // A death outranks a hit in the same tick.
            if self.rumble.map_or(true, |old| old.ms < r.ms) {
                self.rumble = Some(r);
            }
        }
    }

    /// The pad family whose names the prompts use, if a pad is in use.
    pub(crate) fn prompt_family(&self) -> Option<Family> {
        match self.device {
            Device::Keyboard => None,
            Device::Pad(f) => Some(Family::from_setting(self.settings.pad_prompts).unwrap_or(f)),
        }
    }

    /// The button or key to press for `p`, for the device in use.
    pub(crate) fn prompt(&self, p: Prompt) -> String {
        if let Some(f) = self.prompt_family() {
            let b = |a: pad::Action, fallback: Button| {
                let first = self
                    .settings
                    .pad
                    .get(a)
                    .first()
                    .copied()
                    .unwrap_or(fallback);
                f.label(first).to_string()
            };
            return match p {
                Prompt::Confirm | Prompt::Attack => b(pad::Action::Attack, Button::A),
                Prompt::Back => b(pad::Action::Command, Button::B),
                Prompt::Change => "D-pad".into(),
            };
        }
        let k = |list: &str| {
            let first = list.split(',').next().unwrap_or("").trim();
            match first {
                "Escape" => "Esc".to_string(),
                "Return" => "Enter".to_string(),
                other => other.to_string(),
            }
        };
        let keys = &self.settings.keys;
        match p {
            Prompt::Confirm => k(&keys.command),
            Prompt::Attack => k(&keys.attack),
            Prompt::Back => k(&keys.pause),
            Prompt::Change => "Left/Right".into(),
        }
    }

    /// The prompts under the open menu.
    pub(crate) fn menu_hint(&self) -> String {
        let (ok, back) = (self.prompt(Prompt::Confirm), self.prompt(Prompt::Back));
        if self.rebinding.is_some() {
            let cancel = if self.device == Device::Keyboard {
                format!("{back} cancels")
            } else {
                "wait 5 s to cancel".into()
            };
            return format!("Press the new button ({cancel})");
        }
        match self.menu.top().map(|s| s.page) {
            Some(Page::Title) => format!("{ok} select"),
            Some(Page::Settings | Page::Gamepad) => {
                format!(
                    "{} change  {ok} select  {back} back",
                    self.prompt(Prompt::Change)
                )
            }
            _ => format!("{ok} select  {back} back"),
        }
    }

    /// Settings > Controller.
    pub(crate) fn gamepad_items(&self) -> (String, Vec<Item>) {
        let s = &self.settings;
        let fam = self.prompt_family().unwrap_or(match self.device {
            Device::Pad(f) => f,
            Device::Keyboard => self
                .pad_name
                .as_deref()
                .map_or(Family::Xbox, Family::from_name),
        });
        let mut items = Vec::new();
        for &(a, key, label) in pad::ACTIONS {
            let value = if self.rebinding == Some(a) {
                "press a button...".to_string()
            } else {
                let v: Vec<&str> = s.pad.get(a).iter().map(|&b| fam.label(b)).collect();
                if v.is_empty() {
                    "none".into()
                } else {
                    v.join(", ")
                }
            };
            items.push(
                Item::new(label, Action::Rebind(key))
                    .value(value)
                    .help("select, then press the new button"),
            );
        }
        for key in ["stick_deadzone", "rumble", "pad_prompts"] {
            let e = crate::settings::ENTRIES
                .iter()
                .find(|e| e.key == key)
                .expect("entry");
            let mut v = s.get(key).unwrap_or_default();
            if key == "stick_deadzone" {
                v.push('%');
            }
            items.push(
                Item::new(e.label, Action::Setting(key))
                    .value(v)
                    .help(e.help),
            );
        }
        items.push(
            Item::new("Reset to defaults", Action::ResetPad)
                .help("A attack, B command, Start pause, Back inventory, X talk, Y take, LB/RB quick save/load"),
        );
        let title = match &self.pad_name {
            Some(n) => format!("Controller: {}", n.chars().take(28).collect::<String>()),
            None => "Controller (none connected)".into(),
        };
        (title, items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Overworld;

    fn game() -> Option<Game> {
        let path = std::env::var_os("TOL_AMIGA")?;
        let src = tol_amiga::source::AmigaSource::open(std::path::Path::new(&path)).ok()?;
        let mut g = Game::new(
            Overworld::load(&src).unwrap(),
            &crate::Args::default(),
            crate::settings::Settings::default(),
        );
        g.saves = None;
        g.settings_path = None;
        g.device = Device::Pad(Family::Xbox);
        Some(g)
    }

    /// Moves the cursor with the D-pad to the item labelled `label`.
    fn go_to(g: &mut Game, label: &str) {
        for _ in 0..40 {
            let s = g.menu.top().expect("a menu");
            if s.items[s.sel].label == label {
                return;
            }
            g.pad_button(Button::DPadDown);
        }
        panic!("no {label:?} in {:?}", g.menu.top().map(|s| &s.title));
    }

    fn page(g: &Game) -> Option<Page> {
        g.menu.top().map(|s| s.page)
    }

    #[test]
    fn whole_game_with_only_a_controller() {
        let Some(mut g) = game() else { return };
        // Main menu -> intro -> skip -> hero choice -> the Barbarian.
        g.show_title();
        assert_eq!(g.menu_hint(), "A select");
        go_to(&mut g, "New game");
        g.pad_button(Button::A);
        assert_eq!(g.intro.map(|i| i.page), Some(0));
        g.pad_button(Button::A);
        assert_eq!(g.intro.map(|i| i.page), Some(1));
        g.pad_button(Button::B);
        assert_eq!(g.intro.map(|i| i.page), Some(crate::intro::CHOOSE));
        g.pad_button(Button::DPadRight);
        g.pad_button(Button::DPadRight);
        g.pad_button(Button::A);
        g.pad_button(Button::A);
        assert!(g.intro.is_none() && !g.title);
        assert_eq!(g.character, 2);
        // Play: Back opens the map and closes it again, RT shows the
        // inventory, X talks, Y takes.
        assert!(g.map.is_none());
        g.pad_button(Button::Back);
        assert!(g.map.is_some(), "Back opens the map");
        g.pad_button(Button::Back);
        assert!(g.map.is_none(), "Back closes the map");
        g.state.message = None;
        g.pad_button(Button::RightTrigger);
        assert!(
            g.state
                .message
                .as_ref()
                .is_some_and(|(m, _)| m.starts_with("Gold")),
            "RT shows the inventory: {:?}",
            g.state.message
        );
        assert!(g.map.is_none(), "RT is not the map any more");
        g.state.message = None;
        g.pad_button(Button::X);
        g.menu.close();
        g.pad_button(Button::Y);
        g.menu.close();
        g.pad_button(Button::LeftShoulder);
        // B: the command icon bar; B again closes it.
        g.pad_button(Button::B);
        assert_eq!(page(&g), Some(Page::Command));
        assert_eq!(g.menu_hint(), "A select  B back");
        g.pad_button(Button::B);
        assert!(!g.menu.is_open());
        // Start: pause -> Settings -> Controller.
        g.pad_button(Button::Start);
        assert_eq!(page(&g), Some(Page::Pause));
        go_to(&mut g, "Settings");
        g.pad_button(Button::A);
        assert_eq!(page(&g), Some(Page::Settings));
        // A value changes with the D-pad or the shoulders.
        go_to(&mut g, "Music volume");
        g.pad_button(Button::DPadLeft);
        assert_eq!(g.settings.music_volume, 70);
        g.pad_button(Button::RightShoulder);
        assert_eq!(g.settings.music_volume, 80);
        go_to(&mut g, "Controller");
        g.pad_button(Button::A);
        assert_eq!(page(&g), Some(Page::Gamepad));
        // Rebind attack to X: talk takes A.
        go_to(&mut g, "Attack / select");
        g.pad_button(Button::A);
        assert_eq!(g.rebinding, Some(pad::Action::Attack));
        assert!(g.menu_hint().starts_with("Press the new button"));
        assert_eq!(g.menu.top().unwrap().items[0].value, "press a button...");
        g.pad_button(Button::DPadDown);
        assert!(g.rebinding.is_some(), "the D-pad is not bindable");
        g.pad_button(Button::X);
        assert_eq!(g.rebinding, None);
        assert_eq!(g.settings.pad.get(pad::Action::Attack), [Button::X]);
        assert_eq!(g.settings.pad.get(pad::Action::Talk), [Button::A]);
        assert_eq!(g.menu.top().unwrap().items[0].value, "X");
        assert_eq!(g.menu_hint(), "D-pad change  X select  B back");
        // The rebound button selects in menus now.
        go_to(&mut g, "Stick dead zone");
        g.pad_button(Button::RightShoulder);
        assert_eq!(g.settings.stick_deadzone, 30);
        // A rebind can be abandoned.
        go_to(&mut g, "Take");
        g.pad_button(Button::X);
        assert!(g.rebinding.is_some());
        g.cancel_rebind();
        assert_eq!(g.settings.pad.get(pad::Action::Take), [Button::Y]);
        go_to(&mut g, "Reset to defaults");
        g.pad_button(Button::X);
        assert_eq!(g.settings.pad, pad::Bindings::default());
        assert_eq!(g.settings.stick_deadzone, 25);
        // PlayStation names; the keyboard's when it is used.
        g.device = Device::Pad(Family::PlayStation);
        assert_eq!(g.menu.top().unwrap().items.len(), pad::ACTIONS.len() + 4);
        g.refresh_menu();
        assert_eq!(g.menu.top().unwrap().items[0].value, "Cross");
        assert_eq!(g.menu_hint(), "D-pad change  Cross select  Circle back");
        g.settings.pad_prompts = "nintendo";
        g.refresh_menu();
        assert_eq!(g.menu.top().unwrap().items[2].value, "+");
        g.device = Device::Keyboard;
        assert_eq!(g.menu_hint(), "Left/Right change  Enter select  Esc back");
        // B backs out of every page.
        g.device = Device::Pad(Family::Xbox);
        for _ in 0..3 {
            g.pad_button(Button::B);
        }
        assert!(!g.menu.is_open());
        let mut f = crate::world::Frame::new(320, 200);
        g.draw(&mut f);
        // Unplugged while playing: paused.
        g.pad_lost();
        assert_eq!(page(&g), Some(Page::Pause));
        // Rumble on a hit and on death, unless switched off.
        g.menu.close();
        g.combat_events(vec![crate::combat::Event::PlayerHit]);
        assert_eq!(g.rumble.take(), Some(pad::RUMBLE_HIT));
        g.combat_events(vec![
            crate::combat::Event::PlayerHit,
            crate::combat::Event::Died,
        ]);
        assert_eq!(g.rumble.take(), Some(pad::RUMBLE_DEATH));
        g.settings.rumble = false;
        g.combat_events(vec![crate::combat::Event::PlayerHit]);
        assert_eq!(g.rumble, None);
    }

    #[test]
    fn ending_with_a_controller() {
        let Some(mut g) = game() else { return };
        g.start_ending();
        let n = g.world.endings.len();
        for _ in 0..n {
            assert!(g.ending.is_some());
            g.pad_button(Button::A);
        }
        assert!(g.ending.is_none(), "A steps through the pictures");
    }
}
