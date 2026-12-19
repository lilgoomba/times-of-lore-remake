//! Game controllers, without SDL: the buttons and their names (the names
//! of SDL's controller mappings, `gamecontrollerdb.txt`), what each one
//! does (the `[gamepad]` settings, rebindable in the menu), the stick's
//! dead zone and eight directions, the menu key repeat, the rumble
//! patterns and the button names shown in prompts for each pad family.
//! `main.rs` turns SDL events into these.

use crate::game::Input;
use crate::menu::Nav;

/// A controller button (SDL's standard layout, positional names: `a` is
/// the bottom face button, except on Nintendo pads where SDL reports the
/// button labelled A). The triggers count as buttons past half travel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Button {
    A,
    B,
    X,
    Y,
    Back,
    Guide,
    Start,
    LeftStick,
    RightStick,
    LeftShoulder,
    RightShoulder,
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
    Misc1,
    Paddle1,
    Paddle2,
    Paddle3,
    Paddle4,
    Touchpad,
    LeftTrigger,
    RightTrigger,
}

/// Every button with its mapping name.
pub const BUTTONS: &[(Button, &str)] = &[
    (Button::A, "a"),
    (Button::B, "b"),
    (Button::X, "x"),
    (Button::Y, "y"),
    (Button::Back, "back"),
    (Button::Guide, "guide"),
    (Button::Start, "start"),
    (Button::LeftStick, "leftstick"),
    (Button::RightStick, "rightstick"),
    (Button::LeftShoulder, "leftshoulder"),
    (Button::RightShoulder, "rightshoulder"),
    (Button::DPadUp, "dpup"),
    (Button::DPadDown, "dpdown"),
    (Button::DPadLeft, "dpleft"),
    (Button::DPadRight, "dpright"),
    (Button::Misc1, "misc1"),
    (Button::Paddle1, "paddle1"),
    (Button::Paddle2, "paddle2"),
    (Button::Paddle3, "paddle3"),
    (Button::Paddle4, "paddle4"),
    (Button::Touchpad, "touchpad"),
    (Button::LeftTrigger, "lefttrigger"),
    (Button::RightTrigger, "righttrigger"),
];

impl Button {
    pub fn name(self) -> &'static str {
        BUTTONS.iter().find(|b| b.0 == self).map_or("?", |b| b.1)
    }

    pub fn from_name(s: &str) -> Option<Button> {
        let s = s.trim().to_ascii_lowercase();
        BUTTONS.iter().find(|b| b.1 == s).map(|b| b.0)
    }

    /// The D-pad: always movement and menu navigation, never rebound.
    pub fn dpad(self) -> Option<Nav> {
        Some(match self {
            Button::DPadUp => Nav::Up,
            Button::DPadDown => Nav::Down,
            Button::DPadLeft => Nav::Left,
            Button::DPadRight => Nav::Right,
            _ => return None,
        })
    }
}

/// What a button does in the game (the `[gamepad]` settings).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Attack; in menus, select.
    Attack,
    /// The command icon bar; in menus, back.
    Command,
    /// Pause / game options; in menus, back.
    Pause,
    Inventory,
    Talk,
    Take,
    QuickSave,
    QuickLoad,
    /// The map screen.
    Map,
}

/// The actions in menu order, with their setting key and label.
pub const ACTIONS: &[(Action, &str, &str)] = &[
    (Action::Attack, "pad_attack", "Attack / select"),
    (Action::Command, "pad_command", "Command menu / back"),
    (Action::Pause, "pad_pause", "Pause / game options"),
    (Action::Inventory, "pad_inventory", "Inventory"),
    (Action::Talk, "pad_talk", "Talk"),
    (Action::Take, "pad_take", "Take"),
    (Action::QuickSave, "pad_quick_save", "Quick save"),
    (Action::QuickLoad, "pad_quick_load", "Quick load"),
    (Action::Map, "pad_map", "Map"),
];

impl Action {
    pub fn from_key(k: &str) -> Option<Action> {
        ACTIONS.iter().find(|a| a.1 == k).map(|a| a.0)
    }
}

/// The buttons of every action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bindings {
    pub list: Vec<(Action, Vec<Button>)>,
}

impl Default for Bindings {
    /// A attack, B command menu, Start pause (the NES layout), Back
    /// (View / Share / -) map, RT inventory, X talk, Y take, the shoulders
    /// quick save and quick load. LT is free.
    fn default() -> Bindings {
        use Button as B;
        let d = |a| match a {
            Action::Attack => vec![B::A],
            Action::Command => vec![B::B],
            Action::Pause => vec![B::Start],
            Action::Inventory => vec![B::RightTrigger],
            Action::Talk => vec![B::X],
            Action::Take => vec![B::Y],
            Action::QuickSave => vec![B::LeftShoulder],
            Action::QuickLoad => vec![B::RightShoulder],
            Action::Map => vec![B::Back],
        };
        Bindings {
            list: ACTIONS.iter().map(|&(a, _, _)| (a, d(a))).collect(),
        }
    }
}

impl Bindings {
    pub fn get(&self, a: Action) -> &[Button] {
        self.list
            .iter()
            .find(|l| l.0 == a)
            .map_or(&[], |l| l.1.as_slice())
    }

    /// The setting value: mapping names, comma separated (`a,x`).
    pub fn value(&self, a: Action) -> String {
        let v: Vec<&str> = self.get(a).iter().map(|b| b.name()).collect();
        if v.is_empty() {
            "none".into()
        } else {
            v.join(",")
        }
    }

    /// Sets an action from a setting value (`none` for no button).
    pub fn set(&mut self, a: Action, v: &str) -> Result<(), String> {
        let mut list = Vec::new();
        for n in v.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            if n.eq_ignore_ascii_case("none") {
                continue;
            }
            let b = Button::from_name(n).ok_or_else(|| {
                format!("{n:?} is not a button (a, b, x, y, back, start, leftshoulder, ...)")
            })?;
            if b.dpad().is_some() {
                return Err("the D-pad always moves; it cannot be bound".into());
            }
            if !list.contains(&b) {
                list.push(b);
            }
        }
        if let Some(l) = self.list.iter_mut().find(|l| l.0 == a) {
            l.1 = list;
        }
        Ok(())
    }

    /// The action of a button (the first that has it).
    pub fn action(&self, b: Button) -> Option<Action> {
        self.list.iter().find(|l| l.1.contains(&b)).map(|l| l.0)
    }

    /// After loading a settings file: an action the file does not set
    /// keeps its default button, but an older file may have given that
    /// button to another action (files from before `pad_map` existed
    /// have `pad_inventory = back`, and the map is on Back by default).
    /// Such a default would be a silent duplicate, and the action listed
    /// first would win. So the unset action gives the button up: the map
    /// moves to RT if nothing else has it, and any other action, or the
    /// map when RT is taken too, is left unbound.
    pub fn resolve_defaults(&mut self, given: &[Action], warnings: &mut Vec<String>) {
        for &(a, key, _) in ACTIONS {
            if given.contains(&a) {
                continue;
            }
            let taken = |l: &[(Action, Vec<Button>)], b: Button| {
                l.iter().any(|x| x.0 != a && x.1.contains(&b))
            };
            let mine = self.get(a).to_vec();
            if !mine.iter().any(|&b| taken(&self.list, b)) {
                continue;
            }
            let mut kept: Vec<Button> = mine
                .iter()
                .copied()
                .filter(|&b| !taken(&self.list, b))
                .collect();
            if kept.is_empty()
                && a == Action::Map
                && !self
                    .list
                    .iter()
                    .any(|x| x.1.contains(&Button::RightTrigger))
            {
                kept.push(Button::RightTrigger);
            }
            let other = self
                .list
                .iter()
                .find(|x| x.0 != a && mine.iter().any(|b| x.1.contains(b)))
                .map(|x| x.0);
            let name = |x: Action| ACTIONS.iter().find(|e| e.0 == x).map_or("", |e| e.1);
            warnings.push(format!(
                "{key} is not set, and its default button is used by {}; {key} = {}",
                other.map_or("another action", name),
                if kept.is_empty() {
                    "none".to_string()
                } else {
                    kept.iter().map(|b| b.name()).collect::<Vec<_>>().join(",")
                }
            ));
            if let Some(l) = self.list.iter_mut().find(|l| l.0 == a) {
                l.1 = kept;
            }
        }
    }

    /// Binds `b` to `a` alone (the rebind screen). If another action had
    /// `b`, it loses it, and gets `a`'s old first button if it is left
    /// with none (the two swap), so nothing becomes unreachable.
    pub fn rebind(&mut self, a: Action, b: Button) {
        let old = self.get(a).first().copied();
        for l in self.list.iter_mut() {
            if l.0 == a {
                l.1 = vec![b];
            } else if l.1.contains(&b) {
                l.1.retain(|&x| x != b);
                if l.1.is_empty() {
                    if let Some(o) = old.filter(|&o| o != b) {
                        l.1.push(o);
                    }
                }
            }
        }
    }

    /// What a button does in a menu: the attack buttons select, the
    /// command and pause buttons go back, the shoulders change a value
    /// (like Left/Right), and the D-pad moves.
    pub fn menu_nav(&self, b: Button) -> Option<Nav> {
        if let Some(n) = b.dpad() {
            return Some(n);
        }
        match self.action(b) {
            Some(Action::Attack) => Some(Nav::Confirm),
            Some(Action::Command | Action::Pause) => Some(Nav::Back),
            _ => match b {
                Button::LeftShoulder => Some(Nav::Left),
                Button::RightShoulder => Some(Nav::Right),
                _ => None,
            },
        }
    }
}

/// The stick's eight directions, as the Amiga joystick: inside the dead
/// zone (`deadzone` percent of full travel, measured on the stick's
/// distance from centre so a worn stick does not drift) nothing, outside
/// it the nearest of eight 45-degree sectors.
pub fn stick_dir(x: i16, y: i16, deadzone: u8) -> Input {
    let (fx, fy) = (f64::from(x) / 32767.0, f64::from(y) / 32767.0);
    let mag = fx.hypot(fy);
    if mag < f64::from(deadzone.clamp(1, 95)) / 100.0 {
        return Input::default();
    }
    let sector = (fy.atan2(fx) / std::f64::consts::FRAC_PI_4).round() as i32;
    const DIRS: [(i32, i32); 8] = [
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
    ];
    let (dx, dy) = DIRS[sector.rem_euclid(8) as usize];
    Input { dx, dy }
}

/// The menu direction of the stick: only well past the dead zone (at
/// least half travel), and only the main axis.
pub fn stick_nav(x: i16, y: i16, deadzone: u8) -> Option<Nav> {
    let d = stick_dir(x, y, deadzone.max(50));
    match (d.dx, d.dy) {
        (0, 0) => None,
        _ if x.unsigned_abs() >= y.unsigned_abs() => {
            Some(if x < 0 { Nav::Left } else { Nav::Right })
        }
        _ => Some(if y < 0 { Nav::Up } else { Nav::Down }),
    }
}

/// Key repeat for menu navigation with the D-pad or stick: the first
/// press at once, then after [`Repeat::DELAY`] every [`Repeat::RATE`].
#[derive(Debug, Clone, Copy, Default)]
pub struct Repeat {
    held: Option<(Nav, u64)>,
}

impl Repeat {
    pub const DELAY: u64 = 350;
    pub const RATE: u64 = 90;

    /// The direction held now (`None` when released) at time `now_ms`;
    /// returns the navigation to do, if any.
    pub fn update(&mut self, dir: Option<Nav>, now_ms: u64) -> Option<Nav> {
        match (dir, self.held) {
            (None, _) => {
                self.held = None;
                None
            }
            (Some(d), Some((h, next))) if d == h => {
                if now_ms >= next {
                    self.held = Some((d, now_ms + Self::RATE));
                    Some(d)
                } else {
                    None
                }
            }
            (Some(d), _) => {
                self.held = Some((d, now_ms + Self::DELAY));
                Some(d)
            }
        }
    }

    pub fn reset(&mut self) {
        self.held = None;
    }
}

/// A rumble: low and high frequency motor strength, milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rumble {
    pub low: u16,
    pub high: u16,
    pub ms: u32,
}

/// A short knock when the player is hit.
pub const RUMBLE_HIT: Rumble = Rumble {
    low: 0x6000,
    high: 0x9000,
    ms: 140,
};
/// A long, heavy one when the player dies.
pub const RUMBLE_DEATH: Rumble = Rumble {
    low: 0xFFFF,
    high: 0xC000,
    ms: 700,
};

/// The pad family, for the button names in prompts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Xbox,
    PlayStation,
    Nintendo,
}

impl Family {
    /// From the controller name SDL reports ("PS5 Controller", "Nintendo
    /// Switch Pro Controller", "Xbox Series X Controller", "Steam Deck").
    /// Anything else gets the Xbox names (Steam Deck, 8BitDo in X-input
    /// mode and most PC pads are labelled that way).
    pub fn from_name(name: &str) -> Family {
        let n = name.to_ascii_lowercase();
        let has = |w: &[&str]| w.iter().any(|w| n.contains(w));
        if has(&[
            "ps3",
            "ps4",
            "ps5",
            "playstation",
            "dualshock",
            "dualsense",
            "sony",
        ]) {
            Family::PlayStation
        } else if has(&[
            "nintendo",
            "switch",
            "joy-con",
            "joycon",
            "pro controller",
            "wii u",
        ]) {
            Family::Nintendo
        } else {
            Family::Xbox
        }
    }

    /// The `pad_prompts` setting: `auto` (`None`) or a family.
    pub fn from_setting(s: &str) -> Option<Family> {
        match s {
            "xbox" => Some(Family::Xbox),
            "playstation" => Some(Family::PlayStation),
            "nintendo" => Some(Family::Nintendo),
            _ => None,
        }
    }

    /// What is printed on the button.
    pub fn label(self, b: Button) -> &'static str {
        use Button as B;
        match (self, b) {
            (Family::PlayStation, B::A) => "Cross",
            (Family::PlayStation, B::B) => "Circle",
            (Family::PlayStation, B::X) => "Square",
            (Family::PlayStation, B::Y) => "Triangle",
            (Family::PlayStation, B::Back) => "Share",
            (Family::PlayStation, B::Start) => "Options",
            (Family::PlayStation, B::Guide) => "PS",
            (Family::PlayStation, B::LeftShoulder) => "L1",
            (Family::PlayStation, B::RightShoulder) => "R1",
            (Family::PlayStation, B::LeftTrigger) => "L2",
            (Family::PlayStation, B::RightTrigger) => "R2",
            (Family::PlayStation, B::LeftStick) => "L3",
            (Family::PlayStation, B::RightStick) => "R3",
            (Family::PlayStation, B::Misc1) => "Mic",
            (Family::Nintendo, B::Back) => "-",
            (Family::Nintendo, B::Start) => "+",
            (Family::Nintendo, B::Guide) => "Home",
            (Family::Nintendo, B::LeftShoulder) => "L",
            (Family::Nintendo, B::RightShoulder) => "R",
            (Family::Nintendo, B::LeftTrigger) => "ZL",
            (Family::Nintendo, B::RightTrigger) => "ZR",
            (Family::Nintendo, B::Misc1) => "Capture",
            (_, B::A) => "A",
            (_, B::B) => "B",
            (_, B::X) => "X",
            (_, B::Y) => "Y",
            (_, B::Back) => "View",
            (_, B::Start) => "Menu",
            (_, B::Guide) => "Guide",
            (_, B::LeftShoulder) => "LB",
            (_, B::RightShoulder) => "RB",
            (_, B::LeftTrigger) => "LT",
            (_, B::RightTrigger) => "RT",
            (_, B::LeftStick) => "LS",
            (_, B::RightStick) => "RS",
            (_, B::Misc1) => "Share",
            (_, B::DPadUp) => "Up",
            (_, B::DPadDown) => "Down",
            (_, B::DPadLeft) => "Left",
            (_, B::DPadRight) => "Right",
            (_, B::Paddle1) => "P1",
            (_, B::Paddle2) => "P2",
            (_, B::Paddle3) => "P3",
            (_, B::Paddle4) => "P4",
            (_, B::Touchpad) => "Touchpad",
        }
    }
}

/// What the player last used, for the prompts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Device {
    #[default]
    Keyboard,
    Pad(Family),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for &(b, n) in BUTTONS {
            assert_eq!(Button::from_name(n), Some(b));
            assert_eq!(b.name(), n);
        }
        assert_eq!(
            Button::from_name(" LeftShoulder "),
            Some(Button::LeftShoulder)
        );
        assert_eq!(Button::from_name("q"), None);
    }

    #[test]
    fn default_layout() {
        let b = Bindings::default();
        assert_eq!(b.action(Button::A), Some(Action::Attack));
        assert_eq!(b.action(Button::B), Some(Action::Command));
        assert_eq!(b.action(Button::Start), Some(Action::Pause));
        assert_eq!(b.action(Button::Back), Some(Action::Map));
        assert_eq!(b.value(Action::Map), "back");
        assert_eq!(b.action(Button::RightTrigger), Some(Action::Inventory));
        assert_eq!(b.value(Action::Inventory), "righttrigger");
        assert_eq!(b.action(Button::LeftShoulder), Some(Action::QuickSave));
        assert_eq!(b.action(Button::RightShoulder), Some(Action::QuickLoad));
        assert_eq!(b.action(Button::LeftTrigger), None);
        assert_eq!(b.menu_nav(Button::A), Some(Nav::Confirm));
        assert_eq!(b.menu_nav(Button::B), Some(Nav::Back));
        assert_eq!(b.menu_nav(Button::Start), Some(Nav::Back));
        assert_eq!(b.menu_nav(Button::DPadLeft), Some(Nav::Left));
        assert_eq!(b.menu_nav(Button::RightShoulder), Some(Nav::Right));
        assert_eq!(b.menu_nav(Button::X), None);
    }

    #[test]
    fn parse_and_print_settings() {
        let mut b = Bindings::default();
        b.set(Action::Attack, "a, righttrigger").unwrap();
        assert_eq!(b.value(Action::Attack), "a,righttrigger");
        assert_eq!(b.action(Button::RightTrigger), Some(Action::Attack));
        b.set(Action::Take, "none").unwrap();
        assert_eq!(b.value(Action::Take), "none");
        assert!(b.set(Action::Talk, "banana").is_err());
        assert!(b.set(Action::Talk, "dpup").is_err());
        assert_eq!(b.value(Action::Talk), "x", "unchanged after an error");
    }

    #[test]
    fn rebinding_swaps() {
        let mut b = Bindings::default();
        // Attack to B: the command menu loses B and takes A.
        b.rebind(Action::Attack, Button::B);
        assert_eq!(b.get(Action::Attack), [Button::B]);
        assert_eq!(b.get(Action::Command), [Button::A]);
        // A free button: nobody else changes.
        b.rebind(Action::Take, Button::LeftTrigger);
        assert_eq!(b.get(Action::Take), [Button::LeftTrigger]);
        assert_eq!(b.get(Action::Talk), [Button::X]);
        // Menus follow: B selects, A goes back.
        assert_eq!(b.menu_nav(Button::B), Some(Nav::Confirm));
        assert_eq!(b.menu_nav(Button::A), Some(Nav::Back));
    }

    #[test]
    fn stick_has_a_dead_zone_and_eight_directions() {
        assert_eq!(stick_dir(3000, -2500, 25), Input::default(), "no drift");
        assert_eq!(stick_dir(9000, 0, 25), Input { dx: 1, dy: 0 });
        assert_eq!(stick_dir(9000, 0, 30), Input::default());
        assert_eq!(stick_dir(0, 0, 0), Input::default(), "centre is still");
        assert_eq!(stick_dir(-30000, -29000, 25), Input { dx: -1, dy: -1 });
        assert_eq!(stick_dir(30000, 10000, 25), Input { dx: 1, dy: 0 });
        assert_eq!(stick_dir(30000, 14000, 25), Input { dx: 1, dy: 1 });
        assert_eq!(stick_dir(0, 32767, 25), Input { dx: 0, dy: 1 });
        assert_eq!(stick_dir(-32768, 0, 25), Input { dx: -1, dy: 0 });
        assert_eq!(stick_nav(12000, 0, 25), None, "menus need half travel");
        assert_eq!(stick_nav(-20000, 5000, 25), Some(Nav::Left));
        assert_eq!(stick_nav(5000, 30000, 25), Some(Nav::Down));
    }

    #[test]
    fn menus_with_synthetic_pad_buttons() {
        use crate::menu::{Action as Act, Item, Menu, Outcome, Page};
        let b = Bindings::default();
        let mut m = Menu::default();
        m.push(
            Page::Settings,
            "Settings",
            vec![
                Item::new("Controller", Act::Open(Page::Gamepad)),
                Item::new("View", Act::Setting("view")),
            ],
        );
        let mut press = |btn| b.menu_nav(btn).map(|n| m.nav(n));
        assert_eq!(press(Button::DPadDown), Some(Outcome::None));
        assert_eq!(
            press(Button::LeftShoulder),
            Some(Outcome::Act(Act::Setting("view"), -1))
        );
        assert_eq!(press(Button::DPadUp), Some(Outcome::None));
        assert_eq!(
            press(Button::A),
            Some(Outcome::Act(Act::Open(Page::Gamepad), 1))
        );
        assert_eq!(press(Button::Y), None);
        assert_eq!(press(Button::B), Some(Outcome::Closed));
    }

    #[test]
    fn menu_repeat() {
        let mut r = Repeat::default();
        assert_eq!(r.update(Some(Nav::Down), 0), Some(Nav::Down));
        assert_eq!(r.update(Some(Nav::Down), 100), None);
        assert_eq!(r.update(Some(Nav::Down), Repeat::DELAY), Some(Nav::Down));
        assert_eq!(r.update(Some(Nav::Down), Repeat::DELAY + 50), None);
        assert_eq!(
            r.update(Some(Nav::Down), Repeat::DELAY + Repeat::RATE),
            Some(Nav::Down)
        );
        assert_eq!(r.update(Some(Nav::Up), 600), Some(Nav::Up), "new direction");
        assert_eq!(r.update(None, 610), None);
        assert_eq!(r.update(Some(Nav::Up), 620), Some(Nav::Up), "pressed again");
    }

    #[test]
    fn families_and_labels() {
        assert_eq!(Family::from_name("PS5 Controller"), Family::PlayStation);
        assert_eq!(Family::from_name("PS4 Controller"), Family::PlayStation);
        assert_eq!(
            Family::from_name("Nintendo Switch Pro Controller"),
            Family::Nintendo
        );
        assert_eq!(Family::from_name("8BitDo Pro 2"), Family::Xbox);
        assert_eq!(Family::from_name("Steam Deck"), Family::Xbox);
        assert_eq!(Family::from_name("Xbox Series X Controller"), Family::Xbox);
        assert_eq!(Family::PlayStation.label(Button::A), "Cross");
        assert_eq!(Family::Nintendo.label(Button::Start), "+");
        assert_eq!(Family::Xbox.label(Button::LeftShoulder), "LB");
        for &(b, _) in BUTTONS {
            for f in [Family::Xbox, Family::PlayStation, Family::Nintendo] {
                assert!(!f.label(b).is_empty());
            }
        }
    }
}
