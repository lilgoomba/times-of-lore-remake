//! Player settings, kept in `settings.ini` in the config folder
//! (`$XDG_CONFIG_HOME/times-of-lore-remake/`, normally
//! `~/.config/times-of-lore-remake/`).
//!
//! The defaults are the "Remastered" game: the Amiga original with the
//! quality-of-life changes of the NES version switched on (see
//! `docs/nes-qol.md`). `--classic` (or the settings menu) switches all of
//! them back to the Amiga behaviour.
//!
//! The file is a plain INI file: `[section]` headers, `key = value`
//! lines and `#` comments. Unknown keys are reported and ignored, so an
//! older or newer file still loads.

use std::path::{Path, PathBuf};

/// Difficulty preset. Remastered takes the NES changes (fewer, weaker
/// monsters without missiles, no score-based ramp, gentler traps);
/// Classic keeps the Amiga rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Difficulty {
    Remastered,
    Classic,
}

/// The numbers the monster, combat and trap code will use; see
/// [`Difficulty::rules`]. Not used yet: monsters, combat and traps are
/// not built (ROADMAP steps 4-6).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DifficultyRules {
    /// Multiplier on the random monster spawn rate (`$12F8`).
    pub spawn_rate: f32,
    /// Multiplier on the damage monsters deal.
    pub monster_damage: f32,
    /// Whether monsters may throw missiles (skeletons' daggers etc.).
    pub enemy_missiles: bool,
    /// Whether a rising score brings more and harder monsters.
    pub score_ramp: bool,
    /// Multiplier on the damage of dungeon pressure-plate traps.
    pub trap_damage: f32,
}

impl Difficulty {
    pub fn rules(self) -> DifficultyRules {
        match self {
            // NES QoL items 12, 13 and 14. The NES values are not
            // measured; these are sensible modern numbers.
            Difficulty::Remastered => DifficultyRules {
                spawn_rate: 0.6,
                monster_damage: 0.75,
                enemy_missiles: false,
                score_ramp: false,
                trap_damage: 0.5,
            },
            Difficulty::Classic => DifficultyRules {
                spawn_rate: 1.0,
                monster_damage: 1.0,
                enemy_missiles: true,
                score_ramp: true,
                trap_damage: 1.0,
            },
        }
    }
}

/// How much of the world is on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// The whole 320x200 screen (NES QoL item 2).
    Full,
    /// 384x216, 16:9.
    Wide,
    /// Expanded 2x view: 640x400 (double the tiles of Full).
    Full2x,
    /// Expanded 2x widescreen view: 768x432 (double the tiles of Wide).
    Wide2x,
    /// The Amiga's small play window (176x96, as cut out of `TOL.PIC`).
    Classic,
}

impl View {
    /// Size of the frame the game renders.
    pub fn frame_size(self) -> (usize, usize) {
        match self {
            View::Full | View::Classic => (320, 200),
            View::Wide => (384, 216),
            View::Full2x => (640, 400),
            View::Wide2x => (768, 432),
        }
    }
    /// Size of the part of the frame that shows the world.
    pub fn window(self) -> (usize, usize) {
        match self {
            View::Full => (320, 200),
            View::Wide => (384, 216),
            View::Full2x => (640, 400),
            View::Wide2x => (768, 432),
            View::Classic => (176, 96),
        }
    }
    /// Whether this view shows the expanded 2x tile area.
    pub fn is_expanded(self) -> bool {
        matches!(self, View::Full2x | View::Wide2x)
    }
    /// Initial SDL window size for a given `scale` setting. Expanded 2x
    /// views halve the multiplier (rounded up) so default `scale = 3`
    /// fits comfortably on a 1080p desktop (1280x800 / 1536x864).
    pub fn initial_window_size(self, scale: u32) -> (u32, u32) {
        let (vw, vh) = self.frame_size();
        let mult = if self.is_expanded() {
            scale.div_ceil(2).max(1)
        } else {
            scale.max(1)
        };
        (vw as u32 * mult, vh as u32 * mult)
    }
}

/// Upscaling / anti-aliasing filter when presenting the pixel-art frame.
/// Optional CRT look (`crt` in `[video]`).
#[allow(clippy::enum_variant_names)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Crt {
    #[default]
    Off,
    /// Dark lines between the pixel rows.
    Scanlines,
    /// Scanlines, a little warmth and a soft vignette.
    Crt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AntiAliasing {
    /// Crisp nearest-neighbour pixels with integer scaling.
    Off,
    /// Sharp-bilinear: 2x nearest prescale + linear filter, aspect-fitted.
    Sharp,
    /// Smooth bilinear filtering, aspect-fitted.
    Smooth,
}

/// Fast travel between the main locations (NES QoL items 11 and 15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FastTravel {
    Off,
    /// Only to places already visited (the default).
    Visited,
    /// To every main location.
    All,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    // [game]
    pub difficulty: Difficulty,
    pub fast_travel: FastTravel,
    pub save_anywhere: bool,
    pub pause_in_menus: bool,
    pub corner_assist: bool,
    pub quick_pickup: bool,
    pub dagger_returns: bool,
    pub boots_stay_on: bool,
    pub axe_never_sticks: bool,
    pub protect_townspeople: bool,
    pub walk_ramp: bool,
    pub safe_towns: bool,
    /// Standing innkeepers and townsfolk whose sprite set has idle
    /// frames play them (the Amiga leaves them on one frame). On in
    /// both the Remastered and the Classic presets.
    pub idle_animations: bool,
    // [video]
    pub view: View,
    pub anti_aliasing: AntiAliasing,
    /// The authentic Amiga screen frame (`TOL.PIC`) around the Classic
    /// view's small window, from the player's own files.
    pub amiga_frame: bool,
    /// Optional scanlines / CRT look.
    pub crt: Crt,
    pub fullscreen: bool,
    pub scale: u32,
    // [audio]: music = the Amiga tunes (M_TUNE1-3: title, intro, ending;
    // audio::Jukebox); sfx_volume is for the Amiga sound effects (audio::Sfx)
    pub music: bool,
    pub music_volume: u8,
    pub sfx_volume: u8,
    pub footsteps: bool,
    // [keys]: SDL key names, comma separated
    pub keys: Keys,
    // [gamepad]: controller mapping names (crate::pad), dead zone, rumble
    pub pad: crate::pad::Bindings,
    /// Percent of full stick travel ignored around the centre.
    pub stick_deadzone: u8,
    pub rumble: bool,
    /// `auto` (from the connected pad), `xbox`, `playstation`, `nintendo`.
    pub pad_prompts: &'static str,
    // [map]
    /// The map screen (off in Classic).
    pub map: bool,
    /// false: the whole map; true: only explored chunks.
    pub map_explored_only: bool,
    /// A small arrow on the play screen pointing to the quest.
    pub quest_compass: bool,
    /// The illustrated map when one is found (else the generated one).
    pub map_original: bool,
    /// A map picture given by the player (`map_image`), if any.
    pub map_image: String,
    /// Show the added Tower/Temple/Prison/dungeon labels on the
    /// illustrated map.
    pub map_labels: bool,
}

/// Keyboard bindings as SDL key names (e.g. `Up`, `W`, `Space`,
/// `Return`, `F5`). The gamepad has its own, [`crate::pad::Bindings`]
/// (the `[gamepad]` section, `pad_*` keys).
#[derive(Debug, Clone, PartialEq)]
pub struct Keys {
    pub up: String,
    pub down: String,
    pub left: String,
    pub right: String,
    pub attack: String,
    pub command: String,
    pub pause: String,
    pub quick_save: String,
    pub quick_load: String,
    /// The map screen (M).
    pub map: String,
}

impl Default for Keys {
    fn default() -> Keys {
        Keys {
            up: "Up,W".into(),
            down: "Down,S".into(),
            left: "Left,A".into(),
            right: "Right,D".into(),
            attack: "Space,Left Ctrl".into(),
            command: "Return,Tab".into(),
            pause: "Escape,P".into(),
            quick_save: "F5".into(),
            quick_load: "F9".into(),
            map: "M".into(),
        }
    }
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            difficulty: Difficulty::Remastered,
            fast_travel: FastTravel::Visited,
            save_anywhere: true,
            pause_in_menus: true,
            corner_assist: true,
            quick_pickup: true,
            dagger_returns: true,
            boots_stay_on: true,
            axe_never_sticks: true,
            protect_townspeople: true,
            walk_ramp: true,
            safe_towns: true,
            idle_animations: true,
            view: View::Full,
            anti_aliasing: AntiAliasing::Off,
            amiga_frame: false,
            crt: Crt::Off,
            fullscreen: false,
            scale: 3,
            music: true,
            music_volume: 80,
            sfx_volume: 80,
            footsteps: true,
            keys: Keys::default(),
            pad: crate::pad::Bindings::default(),
            stick_deadzone: 25,
            rumble: true,
            pad_prompts: "auto",
            map: true,
            map_explored_only: false,
            quest_compass: false,
            map_original: true,
            map_image: String::new(),
            map_labels: false,
        }
    }
}

/// One setting as shown in the menu and stored in the file.
pub struct Entry {
    pub section: &'static str,
    pub key: &'static str,
    pub label: &'static str,
    /// The values the menu cycles through; empty = free text (keys).
    pub options: &'static [&'static str],
    pub help: &'static str,
}

const ON_OFF: &[&str] = &["on", "off"];
const VOLUME: &[&str] = &[
    "0", "10", "20", "30", "40", "50", "60", "70", "80", "90", "100",
];

pub const ENTRIES: &[Entry] = &[
    Entry { section: "game", key: "difficulty", label: "Difficulty", options: &["remastered", "classic"], help: "remastered: fewer, weaker monsters, no missiles, no score ramp, gentler traps (NES); classic: Amiga" },
    Entry { section: "game", key: "fast_travel", label: "Fast travel", options: &["visited", "all", "off"], help: "teleport between the main towns: visited ones only, all, or off (Amiga)" },
    Entry { section: "game", key: "save_anywhere", label: "Save anywhere", options: ON_OFF, help: "off: save only by lodging at an inn (Amiga)" },
    Entry { section: "game", key: "pause_in_menus", label: "Pause in menus", options: ON_OFF, help: "the whole game stops while a menu is open (NES); off: only people stop" },
    Entry { section: "game", key: "corner_assist", label: "Corner assist", options: ON_OFF, help: "slide around corners and into doorways instead of stopping dead" },
    Entry { section: "game", key: "quick_pickup", label: "Quick pickup", options: ON_OFF, help: "walk over items to pick them up (needs items, not built yet)" },
    Entry { section: "game", key: "dagger_returns", label: "Dagger returns", options: ON_OFF, help: "a thrown dagger comes back by itself (needs combat)" },
    Entry { section: "game", key: "boots_stay_on", label: "Boots stay on", options: ON_OFF, help: "magic boots are kept on after sleeping (needs items)" },
    Entry { section: "game", key: "axe_never_sticks", label: "Axe never sticks", options: ON_OFF, help: "the magic axe never gets stuck in trees (needs combat)" },
    Entry { section: "game", key: "protect_townspeople", label: "Protect townsfolk", options: ON_OFF, help: "townspeople are hard to hit by accident (needs NPCs and combat)" },
    Entry { section: "game", key: "walk_ramp", label: "Walk ramp", options: ON_OFF, help: "start walking at half speed and pick up speed (NES); off: full speed at once (Amiga). Not with the boots" },
    Entry { section: "game", key: "safe_towns", label: "Safe towns", options: ON_OFF, help: "no monsters appear inside towns; off: they can, mostly at night (Amiga)" },
    Entry { section: "game", key: "idle_animations", label: "Idle animations", options: ON_OFF, help: "standing innkeepers and townsfolk play their idle frames (on in Remastered and Classic); off: one frame, as on the Amiga" },
    Entry { section: "video", key: "view", label: "View", options: &["full", "wide", "2x", "wide2x", "classic"], help: "full 320x200, wide 16:9, 2x expanded (640x400 / 768x432), or Amiga window" },
    Entry { section: "video", key: "amiga_frame", label: "Amiga frame", options: ON_OFF, help: "Classic view: the original TOL.PIC screen frame, parchment and candle place (from your Amiga files)" },
    Entry { section: "video", key: "crt", label: "CRT filter", options: &["off", "scanlines", "crt"], help: "off: plain pixels; scanlines: dark lines between rows; crt: scanlines, slight warmth and vignette" },
    Entry { section: "video", key: "anti_aliasing", label: "Anti-aliasing", options: &["off", "sharp", "smooth"], help: "off: crisp nearest pixels; sharp: sharp-bilinear; smooth: bilinear" },
    Entry { section: "video", key: "fullscreen", label: "Fullscreen", options: ON_OFF, help: "start in fullscreen (F11 toggles)" },
    Entry { section: "video", key: "scale", label: "Window scale", options: &["1", "2", "3", "4", "5", "6"], help: "initial window size" },
    Entry { section: "audio", key: "music", label: "Music", options: ON_OFF, help: "the Amiga tunes: title, intro, ending" },
    Entry { section: "audio", key: "music_volume", label: "Music volume", options: VOLUME, help: "0-100" },
    Entry { section: "audio", key: "sfx_volume", label: "Sound volume", options: VOLUME, help: "0-100" },
    Entry { section: "audio", key: "footsteps", label: "Footsteps", options: ON_OFF, help: "footstep sound while walking" },
    Entry { section: "keys", key: "up", label: "Key: up", options: &[], help: "" },
    Entry { section: "keys", key: "down", label: "Key: down", options: &[], help: "" },
    Entry { section: "keys", key: "left", label: "Key: left", options: &[], help: "" },
    Entry { section: "keys", key: "right", label: "Key: right", options: &[], help: "" },
    Entry { section: "keys", key: "attack", label: "Key: attack", options: &[], help: "" },
    Entry { section: "keys", key: "command", label: "Key: command menu", options: &[], help: "" },
    Entry { section: "keys", key: "pause", label: "Key: pause", options: &[], help: "" },
    Entry { section: "keys", key: "quick_save", label: "Key: quick save", options: &[], help: "" },
    Entry { section: "keys", key: "quick_load", label: "Key: quick load", options: &[], help: "" },
    Entry { section: "keys", key: "map_key", label: "Key: map", options: &[], help: "" },
    Entry { section: "map", key: "map", label: "Map screen", options: ON_OFF, help: "the map with your position and the current quest (Remastered; off in Classic)" },
    Entry { section: "map", key: "map_reveal", label: "Map reveal", options: &["full", "explored"], help: "full: the whole map (the game came with a printed map); explored: only where you have been" },
    Entry { section: "map", key: "map_image", label: "Map image", options: &[], help: "path of a picture of the illustrated map (optional; otherwise looked for next to the game files)" },
    Entry { section: "map", key: "map_style", label: "Map style", options: &["original", "generated"], help: "original: the illustrated map from your own files, if one is found; generated: drawn from the tiles" },
    Entry { section: "map", key: "map_labels", label: "Map labels on illustration", options: ON_OFF, help: "show the Tower, Temple, Prison and dungeon labels on the illustrated map (off: they would cover the art)" },
    Entry { section: "map", key: "quest_compass", label: "Quest compass", options: ON_OFF, help: "a small arrow at the edge of the play screen pointing to the current quest" },
    Entry { section: "gamepad", key: "stick_deadzone", label: "Stick dead zone", options: DEADZONES, help: "percent of stick travel ignored around the centre (raise it if the hero drifts)" },
    Entry { section: "gamepad", key: "rumble", label: "Rumble", options: ON_OFF, help: "the controller rumbles when you are hit or die" },
    Entry { section: "gamepad", key: "pad_prompts", label: "Button names", options: PROMPTS, help: "button names in prompts: auto (from the pad), xbox, playstation or nintendo" },
    Entry { section: "gamepad", key: "pad_attack", label: "Pad: attack / select", options: &[], help: "" },
    Entry { section: "gamepad", key: "pad_command", label: "Pad: command / back", options: &[], help: "" },
    Entry { section: "gamepad", key: "pad_pause", label: "Pad: pause", options: &[], help: "" },
    Entry { section: "gamepad", key: "pad_inventory", label: "Pad: inventory", options: &[], help: "" },
    Entry { section: "gamepad", key: "pad_talk", label: "Pad: talk", options: &[], help: "" },
    Entry { section: "gamepad", key: "pad_take", label: "Pad: take", options: &[], help: "" },
    Entry { section: "gamepad", key: "pad_quick_save", label: "Pad: quick save", options: &[], help: "" },
    Entry { section: "gamepad", key: "pad_quick_load", label: "Pad: quick load", options: &[], help: "" },
    Entry { section: "gamepad", key: "pad_map", label: "Pad: map", options: &[], help: "" },
];

const DEADZONES: &[&str] = &["10", "15", "20", "25", "30", "35", "40", "50"];
const PROMPTS: &[&str] = &["auto", "xbox", "playstation", "nintendo"];

fn on_off(b: bool) -> String {
    if b { "on" } else { "off" }.into()
}

fn parse_bool(v: &str) -> Result<bool, String> {
    match v.to_ascii_lowercase().as_str() {
        "on" | "true" | "yes" | "1" => Ok(true),
        "off" | "false" | "no" | "0" => Ok(false),
        _ => Err(format!("expected on or off, got {v:?}")),
    }
}

impl Settings {
    /// The Amiga original: every QoL change off, classic difficulty and view.
    pub fn classic() -> Settings {
        Settings {
            difficulty: Difficulty::Classic,
            fast_travel: FastTravel::Off,
            save_anywhere: false,
            pause_in_menus: false,
            corner_assist: false,
            quick_pickup: false,
            dagger_returns: false,
            boots_stay_on: false,
            axe_never_sticks: false,
            protect_townspeople: false,
            walk_ramp: false,
            safe_towns: false,
            idle_animations: true,
            view: View::Classic,
            amiga_frame: true,
            map: false,
            ..Settings::default()
        }
    }

    /// These settings with the Amiga rules: the classic preset, keeping
    /// the player's keys, window and audio settings.
    pub fn with_classic_rules(&self) -> Settings {
        Settings {
            keys: self.keys.clone(),
            pad: self.pad.clone(),
            stick_deadzone: self.stick_deadzone,
            rumble: self.rumble,
            pad_prompts: self.pad_prompts,
            anti_aliasing: self.anti_aliasing,
            scale: self.scale,
            fullscreen: self.fullscreen,
            music: self.music,
            music_volume: self.music_volume,
            sfx_volume: self.sfx_volume,
            footsteps: self.footsteps,
            ..Settings::classic()
        }
    }

    /// The Remastered defaults, keeping keys, window and audio settings.
    pub fn with_remastered_rules(&self) -> Settings {
        Settings {
            keys: self.keys.clone(),
            pad: self.pad.clone(),
            stick_deadzone: self.stick_deadzone,
            rumble: self.rumble,
            pad_prompts: self.pad_prompts,
            anti_aliasing: self.anti_aliasing,
            scale: self.scale,
            fullscreen: self.fullscreen,
            music: self.music,
            music_volume: self.music_volume,
            sfx_volume: self.sfx_volume,
            footsteps: self.footsteps,
            ..Settings::default()
        }
    }

    pub fn get(&self, key: &str) -> Option<String> {
        let k = &self.keys;
        Some(match key {
            "difficulty" => match self.difficulty {
                Difficulty::Remastered => "remastered",
                Difficulty::Classic => "classic",
            }
            .into(),
            "fast_travel" => match self.fast_travel {
                FastTravel::Off => "off",
                FastTravel::Visited => "visited",
                FastTravel::All => "all",
            }
            .into(),
            "save_anywhere" => on_off(self.save_anywhere),
            "pause_in_menus" => on_off(self.pause_in_menus),
            "corner_assist" => on_off(self.corner_assist),
            "quick_pickup" => on_off(self.quick_pickup),
            "dagger_returns" => on_off(self.dagger_returns),
            "boots_stay_on" => on_off(self.boots_stay_on),
            "axe_never_sticks" => on_off(self.axe_never_sticks),
            "protect_townspeople" => on_off(self.protect_townspeople),
            "walk_ramp" => on_off(self.walk_ramp),
            "safe_towns" => on_off(self.safe_towns),
            "idle_animations" => on_off(self.idle_animations),
            "amiga_frame" => on_off(self.amiga_frame),
            "view" => match self.view {
                View::Full => "full",
                View::Wide => "wide",
                View::Full2x => "2x",
                View::Wide2x => "wide2x",
                View::Classic => "classic",
            }
            .into(),
            "crt" => match self.crt {
                Crt::Off => "off",
                Crt::Scanlines => "scanlines",
                Crt::Crt => "crt",
            }
            .into(),
            "anti_aliasing" => match self.anti_aliasing {
                AntiAliasing::Off => "off",
                AntiAliasing::Sharp => "sharp",
                AntiAliasing::Smooth => "smooth",
            }
            .into(),
            "fullscreen" => on_off(self.fullscreen),
            "scale" => self.scale.to_string(),
            "music" => on_off(self.music),
            "music_volume" => self.music_volume.to_string(),
            "sfx_volume" => self.sfx_volume.to_string(),
            "footsteps" => on_off(self.footsteps),
            "up" => k.up.clone(),
            "down" => k.down.clone(),
            "left" => k.left.clone(),
            "right" => k.right.clone(),
            "attack" => k.attack.clone(),
            "command" => k.command.clone(),
            "pause" => k.pause.clone(),
            "quick_save" => k.quick_save.clone(),
            "quick_load" => k.quick_load.clone(),
            "map_key" => k.map.clone(),
            "map" => on_off(self.map),
            "map_reveal" => if self.map_explored_only {
                "explored"
            } else {
                "full"
            }
            .into(),
            "quest_compass" => on_off(self.quest_compass),
            "map_image" => self.map_image.clone(),
            "map_labels" => on_off(self.map_labels),
            "map_style" => if self.map_original {
                "original"
            } else {
                "generated"
            }
            .into(),
            "stick_deadzone" => self.stick_deadzone.to_string(),
            "rumble" => on_off(self.rumble),
            "pad_prompts" => self.pad_prompts.into(),
            _ => self.pad.value(crate::pad::Action::from_key(key)?),
        })
    }

    pub fn set(&mut self, key: &str, v: &str) -> Result<(), String> {
        let v = v.trim();
        let vol = |v: &str| {
            v.parse::<u8>()
                .ok()
                .filter(|&n| n <= 100)
                .ok_or_else(|| format!("expected 0-100, got {v:?}"))
        };
        match key {
            "difficulty" => {
                self.difficulty = match v.to_ascii_lowercase().as_str() {
                    "remastered" => Difficulty::Remastered,
                    "classic" | "amiga" => Difficulty::Classic,
                    _ => return Err(format!("expected remastered or classic, got {v:?}")),
                }
            }
            "fast_travel" => {
                self.fast_travel = match v.to_ascii_lowercase().as_str() {
                    "off" => FastTravel::Off,
                    "visited" => FastTravel::Visited,
                    "all" => FastTravel::All,
                    _ => return Err(format!("expected visited, all or off, got {v:?}")),
                }
            }
            "save_anywhere" => self.save_anywhere = parse_bool(v)?,
            "pause_in_menus" => self.pause_in_menus = parse_bool(v)?,
            "corner_assist" => self.corner_assist = parse_bool(v)?,
            "quick_pickup" => self.quick_pickup = parse_bool(v)?,
            "dagger_returns" => self.dagger_returns = parse_bool(v)?,
            "boots_stay_on" => self.boots_stay_on = parse_bool(v)?,
            "axe_never_sticks" => self.axe_never_sticks = parse_bool(v)?,
            "protect_townspeople" => self.protect_townspeople = parse_bool(v)?,
            "walk_ramp" => self.walk_ramp = parse_bool(v)?,
            "safe_towns" => self.safe_towns = parse_bool(v)?,
            "idle_animations" => self.idle_animations = parse_bool(v)?,
            "amiga_frame" => self.amiga_frame = parse_bool(v)?,
            "view" => {
                self.view = match v.to_ascii_lowercase().as_str() {
                    "full" => View::Full,
                    "wide" => View::Wide,
                    "2x" | "full2x" | "expanded" => View::Full2x,
                    "wide2x" => View::Wide2x,
                    "classic" | "amiga" => View::Classic,
                    _ => {
                        return Err(format!(
                            "expected full, wide, 2x, wide2x or classic, got {v:?}"
                        ))
                    }
                }
            }
            "anti_aliasing" => {
                self.anti_aliasing = match v.to_ascii_lowercase().as_str() {
                    "off" | "none" | "nearest" => AntiAliasing::Off,
                    "sharp" | "sharp-bilinear" | "best" => AntiAliasing::Sharp,
                    "smooth" | "linear" | "bilinear" | "on" => AntiAliasing::Smooth,
                    _ => return Err(format!("expected off, sharp or smooth, got {v:?}")),
                }
            }
            "crt" | "filter" => {
                self.crt = match v.to_ascii_lowercase().as_str() {
                    "off" | "none" => Crt::Off,
                    "scanlines" | "scanline" | "lines" => Crt::Scanlines,
                    "crt" | "on" => Crt::Crt,
                    _ => return Err(format!("expected off, scanlines or crt, got {v:?}")),
                }
            }
            "fullscreen" => self.fullscreen = parse_bool(v)?,
            "scale" => {
                self.scale = v
                    .parse()
                    .ok()
                    .filter(|s| (1..=16).contains(s))
                    .ok_or_else(|| format!("expected 1-16, got {v:?}"))?
            }
            "music" => self.music = parse_bool(v)?,
            "music_volume" => self.music_volume = vol(v)?,
            "sfx_volume" => self.sfx_volume = vol(v)?,
            "footsteps" => self.footsteps = parse_bool(v)?,
            "up" | "down" | "left" | "right" | "attack" | "command" | "pause" | "quick_save"
            | "quick_load" | "map_key" => {
                if v.is_empty() {
                    return Err("a key binding needs at least one key".into());
                }
                let k = &mut self.keys;
                let slot = match key {
                    "up" => &mut k.up,
                    "down" => &mut k.down,
                    "left" => &mut k.left,
                    "right" => &mut k.right,
                    "attack" => &mut k.attack,
                    "command" => &mut k.command,
                    "pause" => &mut k.pause,
                    "quick_save" => &mut k.quick_save,
                    "map_key" => &mut k.map,
                    _ => &mut k.quick_load,
                };
                *slot = v.to_string();
            }
            "stick_deadzone" => {
                self.stick_deadzone = v
                    .parse()
                    .ok()
                    .filter(|n| (5..=90).contains(n))
                    .ok_or_else(|| format!("expected 5-90, got {v:?}"))?
            }
            "rumble" => self.rumble = parse_bool(v)?,
            "map" => self.map = parse_bool(v)?,
            "quest_compass" => self.quest_compass = parse_bool(v)?,
            "map_style" => {
                self.map_original = match v.trim().to_ascii_lowercase().as_str() {
                    "original" => true,
                    "generated" => false,
                    _ => return Err(format!("expected original or generated, got {v:?}")),
                }
            }
            "map_image" => self.map_image = v.trim().to_string(),
            "map_labels" => self.map_labels = parse_bool(v)?,
            "map_reveal" => {
                self.map_explored_only = match v.to_ascii_lowercase().as_str() {
                    "full" => false,
                    "explored" => true,
                    _ => return Err(format!("expected full or explored, got {v:?}")),
                }
            }
            "pad_prompts" => {
                let l = v.to_ascii_lowercase();
                self.pad_prompts = PROMPTS
                    .iter()
                    .find(|p| **p == l)
                    .ok_or_else(|| format!("expected {}, got {v:?}", PROMPTS.join(", ")))?
            }
            _ => match crate::pad::Action::from_key(key) {
                Some(a) => self.pad.set(a, v)?,
                None => return Err(format!("unknown setting {key:?}")),
            },
        }
        Ok(())
    }

    /// Steps a setting to its next (`dir > 0`) or previous option.
    pub fn cycle(&mut self, key: &str, dir: i32) {
        let Some(e) = ENTRIES.iter().find(|e| e.key == key) else {
            return;
        };
        if e.options.is_empty() {
            return;
        }
        let cur = self.get(key).unwrap_or_default();
        let n = e.options.len() as i32;
        let i = e.options.iter().position(|o| *o == cur).unwrap_or(0) as i32;
        let next = e.options[(i + dir).rem_euclid(n) as usize];
        let _ = self.set(key, next);
    }

    /// Parses an INI text on top of the defaults. Returns the settings
    /// and warnings for lines that were ignored.
    pub fn parse(text: &str) -> (Settings, Vec<String>) {
        let mut s = Settings::default();
        let mut warnings = Vec::new();
        // Which pad actions the file sets itself.
        let mut pad_given: Vec<crate::pad::Action> = Vec::new();
        for (n, line) in text.lines().enumerate() {
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() || line.starts_with('[') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                warnings.push(format!("line {}: expected key = value", n + 1));
                continue;
            };
            if let Some(a) = crate::pad::Action::from_key(k.trim()) {
                pad_given.push(a);
            }
            if let Err(e) = s.set(k.trim(), v) {
                warnings.push(format!("line {}: {}: {e}", n + 1, k.trim()));
            }
        }
        s.pad.resolve_defaults(&pad_given, &mut warnings);
        (s, warnings)
    }

    /// The INI text for these settings, with a comment per setting.
    pub fn to_ini(&self) -> String {
        let mut out = String::from(
            "# Times of Lore remake settings. Edit freely; unknown keys are ignored.\n\
             # The defaults are the \"Remastered\" game (Amiga plus the NES\n\
             # quality-of-life changes); run `tol --classic` for the Amiga rules.\n",
        );
        let mut section = "";
        for e in ENTRIES {
            if e.section != section {
                section = e.section;
                out.push_str(&format!("\n[{section}]\n"));
                if section == "keys" {
                    out.push_str("# SDL key names, comma separated.\n");
                }
                if section == "gamepad" {
                    out.push_str("# Buttons by their SDL mapping names, comma separated (none for no button):\n# a b x y back start guide leftshoulder rightshoulder lefttrigger righttrigger\n# leftstick rightstick misc1 paddle1-4 touchpad. a is the bottom face button\n# (Cross on PlayStation; on Nintendo pads the button labelled A). The D-pad and\n# left stick always move. Settings > Controller rebinds them in the game.\n");
                }
            }
            if !e.help.is_empty() {
                let opts = if e.options.is_empty() || e.options == VOLUME {
                    String::new()
                } else {
                    format!(" ({})", e.options.join(" | "))
                };
                out.push_str(&format!("# {}{opts}\n", e.help));
            }
            out.push_str(&format!(
                "{} = {}\n",
                e.key,
                self.get(e.key).unwrap_or_default()
            ));
        }
        out
    }
}

/// `$XDG_CONFIG_HOME/times-of-lore-remake` or `~/.config/times-of-lore-remake`.
pub fn config_dir() -> Option<PathBuf> {
    xdg_dir("XDG_CONFIG_HOME", ".config")
}

/// `$XDG_DATA_HOME/times-of-lore-remake` or `~/.local/share/times-of-lore-remake`.
pub fn data_dir() -> Option<PathBuf> {
    xdg_dir("XDG_DATA_HOME", ".local/share")
}

fn xdg_dir(var: &str, fallback: &str) -> Option<PathBuf> {
    // Portable mode (portable.txt beside the program, or --portable):
    // settings.ini and saves/ live in the program's own folder.
    if let Some(root) = crate::portable::root() {
        return Some(root.to_path_buf());
    }
    let base = std::env::var_os(var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(fallback)))?;
    Some(base.join("times-of-lore-remake"))
}

pub fn default_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("settings.ini"))
}

/// Loads the settings file. A missing file gives the defaults (and is
/// created, so the player can find and edit it).
pub fn load(path: &Path) -> (Settings, Vec<String>) {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            let (s, w) = Settings::parse(&text);
            let w = w
                .into_iter()
                .map(|m| format!("{}: {m}", path.display()))
                .collect();
            (s, w)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let s = Settings::default();
            let w = save(&s, path).err().into_iter().collect();
            (s, w)
        }
        Err(e) => (
            Settings::default(),
            vec![format!("{}: {e}", path.display())],
        ),
    }
}

pub fn save(s: &Settings, path: &Path) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    std::fs::write(path, s.to_ini()).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_remastered() {
        let s = Settings::default();
        assert_eq!(s.difficulty, Difficulty::Remastered);
        assert!(s.pause_in_menus && s.corner_assist && s.save_anywhere);
        assert_eq!(s.fast_travel, FastTravel::Visited);
        assert!(!Difficulty::Remastered.rules().enemy_missiles);
        assert!(Difficulty::Classic.rules().score_ramp);
        let c = Settings::classic();
        assert!(!c.pause_in_menus && !c.save_anywhere);
        assert_eq!(c.view, View::Classic);
    }

    #[test]
    fn ini_round_trip() {
        let mut s = Settings::classic();
        s.music_volume = 30;
        s.keys.attack = "X".into();
        s.pad
            .rebind(crate::pad::Action::Talk, crate::pad::Button::LeftTrigger);
        s.stick_deadzone = 40;
        s.rumble = false;
        s.pad_prompts = "nintendo";
        let (t, w) = Settings::parse(&s.to_ini());
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(t, s);
        for e in ENTRIES {
            assert!(Settings::default().get(e.key).is_some(), "{}", e.key);
        }
    }

    #[test]
    fn parse_reports_bad_lines() {
        let (s, w) =
            Settings::parse("[game]\ndifficulty = classic\nbogus = 1\nview = huge\nnot a pair\n");
        assert_eq!(s.difficulty, Difficulty::Classic);
        assert_eq!(s.view, View::Full);
        assert_eq!(w.len(), 3, "{w:?}");
    }

    #[test]
    fn cycling() {
        let mut s = Settings::default();
        s.cycle("view", 1);
        assert_eq!(s.view, View::Wide);
        s.cycle("view", -1);
        s.cycle("view", -1);
        assert_eq!(s.view, View::Classic);
        s.cycle("corner_assist", 1);
        assert!(!s.corner_assist);
        s.cycle("music_volume", 1);
        assert_eq!(s.music_volume, 90);
    }

    #[test]
    fn file_is_created() {
        let d = std::env::temp_dir().join(format!("tol-settings-{}", std::process::id()));
        let p = d.join("settings.ini");
        let _ = std::fs::remove_dir_all(&d);
        let (s, w) = load(&p);
        assert!(w.is_empty());
        assert_eq!(s, Settings::default());
        assert!(p.is_file());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn map_settings_parse() {
        let d = Settings::default();
        assert!(d.map && !d.map_explored_only && !d.quest_compass);
        assert_eq!(d.keys.map, "M");
        assert!(!Settings::classic().map);
        let (s, w) = Settings::parse(
            "[keys]\nmap_key = N,Tab\n[map]\nmap = on\nmap_reveal = explored\nquest_compass = on\n[gamepad]\npad_map = lefttrigger\n",
        );
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(s.keys.map, "N,Tab");
        assert!(s.map && s.map_explored_only && s.quest_compass);
        assert_eq!(s.pad.value(crate::pad::Action::Map), "lefttrigger");
        // Classic with the map turned on by the setting.
        let mut c = Settings::classic();
        let (s2, _) = Settings::parse("[map]\nmap = on\n");
        c.map = s2.map;
        assert!(c.map);
        let ini = s.to_ini();
        assert!(ini.contains("map_key = N,Tab") && ini.contains("map_reveal = explored"));
        let (again, _) = Settings::parse(&ini);
        assert_eq!(again, s);
    }
    #[test]
    fn old_pad_bindings_do_not_collide_with_new_defaults() {
        use crate::pad::{Action, Button};
        // A file from before pad_map existed, with the old inventory
        // default: Back stays the inventory, the map goes to RT.
        let (s, w) = Settings::parse("[gamepad]\npad_inventory = back\n");
        assert_eq!(s.pad.action(Button::Back), Some(Action::Inventory));
        assert_eq!(s.pad.action(Button::RightTrigger), Some(Action::Map));
        assert_eq!(w.len(), 1, "{w:?}");
        // Same, and RT is taken too: the map is left unbound.
        let (s, _) = Settings::parse("[gamepad]\npad_inventory = back\npad_talk = righttrigger\n");
        assert_eq!(s.pad.action(Button::Back), Some(Action::Inventory));
        assert_eq!(s.pad.value(Action::Map), "none");
        assert_eq!(s.pad.action(Button::RightTrigger), Some(Action::Talk));
        // A file from the RT-map version keeps its own choices.
        let (s, w) = Settings::parse("[gamepad]\npad_inventory = back\npad_map = righttrigger\n");
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(s.pad.action(Button::Back), Some(Action::Inventory));
        assert_eq!(s.pad.action(Button::RightTrigger), Some(Action::Map));
        // No pad lines: the new defaults.
        let (s, w) = Settings::parse("[gamepad]\nrumble = on\n");
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(s.pad.action(Button::Back), Some(Action::Map));
        assert_eq!(s.pad.action(Button::RightTrigger), Some(Action::Inventory));
        // The file sets the map to Back itself: that choice wins.
        let (s, _) = Settings::parse("[gamepad]\npad_map = back\n");
        assert_eq!(s.pad.action(Button::Back), Some(Action::Map));
    }

    #[test]
    fn anti_aliasing_and_2x_view_settings() {
        let mut s = Settings::default();
        assert_eq!(s.anti_aliasing, AntiAliasing::Off);
        assert_eq!(View::Full2x.frame_size(), (640, 400));
        assert_eq!(View::Wide2x.frame_size(), (768, 432));
        assert!(View::Full2x.is_expanded() && View::Wide2x.is_expanded());
        assert!(
            !View::Full.is_expanded() && !View::Wide.is_expanded() && !View::Classic.is_expanded()
        );
        assert_eq!(View::Full.initial_window_size(3), (960, 600));
        assert_eq!(View::Full2x.initial_window_size(3), (1280, 800));
        assert_eq!(View::Wide2x.initial_window_size(3), (1536, 864));

        // Cycling anti_aliasing: off -> sharp -> smooth -> off
        s.cycle("anti_aliasing", 1);
        assert_eq!(s.anti_aliasing, AntiAliasing::Sharp);
        s.cycle("anti_aliasing", 1);
        assert_eq!(s.anti_aliasing, AntiAliasing::Smooth);
        s.cycle("anti_aliasing", 1);
        assert_eq!(s.anti_aliasing, AntiAliasing::Off);

        // Parsing aliases and INI round-trip
        s.set("anti_aliasing", "bilinear").unwrap();
        assert_eq!(s.anti_aliasing, AntiAliasing::Smooth);
        s.set("view", "2x").unwrap();
        assert_eq!(s.view, View::Full2x);
        let text = s.to_ini();
        let (loaded, warn) = Settings::parse(&text);
        assert!(warn.is_empty(), "warnings: {warn:?}");
        assert_eq!(loaded.anti_aliasing, AntiAliasing::Smooth);
        assert_eq!(loaded.view, View::Full2x);

        // Classic preset keeps Classic view; with_classic_rules keeps AA preference
        assert_eq!(Settings::classic().view, View::Classic);
        assert_eq!(Settings::classic().anti_aliasing, AntiAliasing::Off);
        assert_eq!(s.with_classic_rules().anti_aliasing, AntiAliasing::Smooth);
        assert_eq!(s.with_classic_rules().view, View::Classic);
    }

    #[test]
    fn footsteps_setting_defaults_toggles_and_round_trips() {
        let mut s = Settings::default();
        assert!(s.footsteps);
        assert_eq!(s.get("footsteps").as_deref(), Some("on"));

        s.set("footsteps", "off").unwrap();
        assert!(!s.footsteps);
        assert_eq!(s.get("footsteps").as_deref(), Some("off"));

        let ini = s.to_ini();
        assert!(ini.contains("footsteps = off"), "{ini}");
        let (parsed, warnings) = Settings::parse(&ini);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(!parsed.footsteps);

        // Preserved across rule presets.
        assert!(!parsed.with_classic_rules().footsteps);
        assert!(!parsed.with_remastered_rules().footsteps);

        s.set("footsteps", "on").unwrap();
        assert!(s.footsteps);
        assert!(s.set("footsteps", "maybe").is_err());
    }
}
