//! `tol`: the unofficial Times of Lore remake, built on the Amiga
//! version. Currently an overworld prototype.
//!
//! The program contains no game data. It reads the user's Amiga disk
//! image (ADF) or installed Amiga files (e.g. a WHDLoad folder).

// The Windows portable build opens no console window, as in the Ultima
// engines' portable builds. Other builds are unchanged.
#![cfg_attr(all(windows, feature = "windows-gui"), windows_subsystem = "windows")]

mod audio;
mod combat;
mod controls;
mod ending;
mod game;
mod intro;
mod items;
mod map;
mod mapart;
mod menu;
mod npcs;
mod pad;
mod play;
mod portable;
mod qol;
mod romfont;
mod save;
mod settings;
mod story;
mod title;
mod travel;
mod world;

use game::{aspect_fit, camera, integer_scale, nearest_free, Facing, Free, Input, Player, Terrain};
use menu::{Menu, Nav, Page};
use save::{SaveDir, Slot};
use settings::Settings;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use tol_amiga::maps::Attr;
use world::{Frame, Inside, Overworld};

const HELP: &str = "\
tol - Times of Lore remake: overworld prototype

USAGE:
    tol [OPTIONS]
    tol tolview [TOLVIEW OPTIONS]   Run the asset viewer, when it is installed
                                    beside tol (developer builds)

OPTIONS:
    --amiga <path>        Amiga disk image (.adf) or folder with the game files
                          (also --adf; default: search, see below)
    --pos <x,y>           Start position in world pixels
    --character <0-2>     Amiga player character sprite set
    --scale <n>           Initial window scale (default 3)
    --free                Ignore collision (walk anywhere)
    --show-collision      Mark blocked ground in red
    --info                Print what was found, then exit (2 if files missing)
    --buildings           List the buildings placed on the world and their doors
    --screenshot <file>   Render one frame to a PNG and exit (no window)
    --walk <dx,dy>        With --screenshot: walk this way first...
    --frames <n>          ...for n ticks (50 per second)
    --route <list>        With --screenshot: several walks, e.g. -1,0:60;0,1:20
    --autofight           With --screenshot: face and strike nearby monsters
    --health <n>          Start with this health (16-99)
    --give <types>        Start carrying these item types (e.g. 6,22)
    --area <n>            Start in teleport area n (2, 3: the dungeons)
    --inside <slot,floor> Start inside this building (testing)
    --do <list>           With --screenshot: run commands (talk, take, use:N,
                          say:N, attack, wait:N) after walking
    --menu <page>         With --screenshot: open a menu (command, pause, save,
                          load, travel, settings, controller, inn, title,
                          newgame), or
                          intro[:N] for page N of the new-game intro (0-6
                          story, 7 hero choice, 8-10 the heroes)
    --load <slot>         Start from a saved game (1-8, quick or inn)
    --travel <town>       With --screenshot: fast travel first (eralan, lankwell,
                          rhyder, treela, hampton, ganestor, lone-inn)
    --save-to <slot>      With --screenshot: save after walking (inn = lodge)
    --classic             Amiga rules: every NES improvement off (not saved)
    --map-image <file>    Picture of the illustrated map (PNG, JPEG or the
                          WHDLoad Map picture) for the map screen
    --set <key=value>     Override one setting for this run (see settings.ini)
    --config <file>       Settings file (default
                          ~/.config/times-of-lore-remake/settings.ini)
    --settings            Print the settings file path and contents, then exit
    --portable            Portable mode (as with portable.txt beside the
                          program): settings.ini and saves/ beside the program
    --song <name>         Play this Amiga song all the time (title,
                          story:1-8, ending:1-2)
    --pad <name>          With --screenshot: show the button prompts of this
                          controller (e.g. \"PS5 Controller\")
    -h, --help            Print this help
    -V, --version         Print the version and exit

KEYS (defaults; change them in settings.ini):
    Arrows / WASD / pad   walk            Space / pad A    attack
    Return / Tab / pad B  command menu    Esc / P / Start  pause, game options
    F5 quick save   F9 quick load   F11 fullscreen   F12 screenshot
    In menus: arrows to choose, Left/Right change a setting, Return or
    Space to select, Esc to go back.
    Debug: 1 2 3 character, C collision on/off, F1 show collision

SAVED GAMES:
    ~/.local/share/times-of-lore-remake/saves/ (slots 1-8, quick save, and
    the inn save made when you take lodging at an inn)

FILES:
    The Amiga files (a .adf, or a folder with ALLDATA.CRN etc.) are searched
    in $TOL_AMIGA, ~/.local/share/times-of-lore-remake/amiga/, the program's
    folder and the current folder.

    The music is the Amiga game's own (M_TUNE1-3 on the same disk): the
    title, the story pages of the intro and the ending, as on the Amiga.
    Music on/off and volume are in the settings menu ([audio] in the file).
";

#[derive(Debug, Default)]
struct Args {
    amiga: Option<PathBuf>,
    pos: Option<(i64, i64)>,
    character: usize,
    scale: Option<u32>,
    free: bool,
    show_collision: bool,
    info: bool,
    screenshot: Option<PathBuf>,
    walk: Input,
    frames: u32,
    route: Vec<(Input, u32)>,
    dump_sprites: Option<PathBuf>,
    buildings: bool,
    menu: Option<Page>,
    travel: Option<String>,
    save_to: Option<Slot>,
    load: Option<Slot>,
    classic: bool,
    sets: Vec<(String, String)>,
    config: Option<PathBuf>,
    print_settings: bool,
    portable: bool,
    song: Option<audio::Song>,
    /// `--pad NAME`: screenshots show the prompts of this controller.
    pad: Option<String>,
    /// `--menu intro[:N]`: show this page of the new-game intro.
    intro: Option<usize>,
    /// `--map-image FILE`: picture of the illustrated map.
    map_image: Option<PathBuf>,
    autofight: bool,
    health: Option<i32>,
    /// Item types to start with (testing, screenshots).
    give: Vec<u8>,
    /// Area to start in (testing, screenshots).
    area: Option<u8>,
    /// Building slot and floor to start in (testing, screenshots).
    inside: Option<(usize, usize)>,
    /// Commands to run before the screenshot.
    actions: Vec<String>,
}

impl Args {
    /// Whether the command line asks for a place, a save or test moves:
    /// then the game starts at once, without the main menu.
    fn skips_title(&self) -> bool {
        self.load.is_some()
            || self.pos.is_some()
            || self.inside.is_some()
            || self.area.is_some()
            || self.travel.is_some()
            || self.menu.is_some()
            || self.intro.is_some()
            || !self.actions.is_empty()
            || !self.route.is_empty()
            || self.walk != Input::default()
            || self.frames > 0
            || self.autofight
            || self.free
            || !self.give.is_empty()
            || self.health.is_some()
            || self.screenshot.is_some()
    }
}

fn pair(s: &str) -> Result<(i64, i64), String> {
    let (a, b) = s
        .split_once(',')
        .ok_or_else(|| format!("expected x,y, got {s:?}"))?;
    let p = |v: &str| v.trim().parse::<i64>().map_err(|e| format!("{v:?}: {e}"));
    Ok((p(a)?, p(b)?))
}

fn parse_args(argv: &[String]) -> Result<Option<Args>, String> {
    let mut a = Args::default();
    let mut it = argv.iter();
    while let Some(arg) = it.next() {
        let mut val = || {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{arg} needs a value"))
        };
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{HELP}");
                return Ok(None);
            }
            "-V" | "--version" => {
                println!("tol {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            "--amiga" | "--adf" => a.amiga = Some(val()?.into()),
            "--pos" => a.pos = Some(pair(&val()?)?),
            "--character" => {
                a.character = val()?
                    .parse()
                    .ok()
                    .filter(|&c: &usize| c < 3)
                    .ok_or("--character must be 0, 1 or 2")?
            }
            "--scale" => {
                a.scale = Some(
                    val()?
                        .parse()
                        .ok()
                        .filter(|&s: &u32| (1..=16).contains(&s))
                        .ok_or("--scale must be 1-16")?,
                )
            }
            "--free" => a.free = true,
            "--show-collision" => a.show_collision = true,
            "--info" => a.info = true,
            "--screenshot" => a.screenshot = Some(val()?.into()),
            "--walk" => {
                let (dx, dy) = pair(&val()?)?;
                a.walk = Input {
                    dx: dx.signum() as i32,
                    dy: dy.signum() as i32,
                };
            }
            "--route" => {
                for seg in val()?.split(';').filter(|s| !s.trim().is_empty()) {
                    let (d, n) = seg
                        .split_once(':')
                        .ok_or_else(|| format!("route segment {seg:?}: expected dx,dy:ticks"))?;
                    let (dx, dy) = pair(d)?;
                    let n = n
                        .trim()
                        .parse()
                        .map_err(|e| format!("route {seg:?}: {e}"))?;
                    a.route.push((
                        Input {
                            dx: dx.signum() as i32,
                            dy: dy.signum() as i32,
                        },
                        n,
                    ));
                }
            }
            "--autofight" => a.autofight = true,
            // The score is gone; the old option is accepted and ignored.
            "--score" => {
                val()?;
            }
            "--health" => a.health = Some(val()?.parse().map_err(|e| format!("--health: {e}"))?),
            "--give" => {
                for t in val()?.split(',').filter(|t| !t.trim().is_empty()) {
                    a.give
                        .push(t.trim().parse().map_err(|e| format!("--give {t:?}: {e}"))?);
                }
            }
            "--area" => {
                a.area = Some(
                    val()?
                        .parse()
                        .ok()
                        .filter(|&n: &u8| n < 16)
                        .ok_or("--area must be 0-15")?,
                )
            }
            "--inside" => {
                let (b, f) = pair(&val()?)?;
                a.inside = Some((b.max(0) as usize, f.clamp(0, 3) as usize));
            }
            "--do" => a
                .actions
                .extend(val()?.split(',').map(|s| s.trim().to_string())),
            "--frames" => a.frames = val()?.parse().map_err(|e| format!("--frames: {e}"))?,
            "--dump-sprites" => a.dump_sprites = Some(val()?.into()),
            "--buildings" => a.buildings = true,
            "--menu" => {
                let v = val()?;
                if let Some(n) = v.strip_prefix("intro") {
                    let n = match n.strip_prefix(':') {
                        Some(n) => n.parse().ok().filter(|&n| n <= intro::LAST),
                        None if n.is_empty() => Some(0),
                        None => None,
                    };
                    a.intro = Some(n.ok_or_else(|| {
                        format!("--menu {v:?}: intro pages are 0-{}", intro::LAST)
                    })?);
                } else {
                    a.menu = Some(qol::parse_page(&v)?);
                }
            }
            "--travel" => {
                let t = val()?;
                travel::town(&t).ok_or_else(|| format!("unknown town {t:?}"))?;
                a.travel = Some(t);
            }
            "--save-to" => a.save_to = Some(qol::parse_slot(&val()?)?),
            "--load" => a.load = Some(qol::parse_slot(&val()?)?),
            "--classic" => a.classic = true,
            "--map-image" => a.map_image = Some(val()?.into()),
            "--set" => {
                let v = val()?;
                let (k, v) = v
                    .split_once('=')
                    .ok_or_else(|| format!("--set {v:?}: expected key=value"))?;
                Settings::default().set(k.trim(), v)?;
                a.sets.push((k.trim().to_string(), v.to_string()));
            }
            "--config" => a.config = Some(val()?.into()),
            "--pad" => a.pad = Some(val()?),
            "--song" => {
                let v = val()?;
                a.song = Some(
                    audio::Song::parse(&v).ok_or_else(|| format!("--song: unknown song {v:?}"))?,
                )
            }
            "--settings" => a.print_settings = true,
            "--portable" => a.portable = true,
            other => return Err(format!("unknown option {other:?}")),
        }
    }
    Ok(Some(a))
}

/// Where the files are, and what went wrong loading them.
struct Loaded {
    world: Option<Overworld>,
    amiga_path: Option<PathBuf>,
    messages: Vec<String>,
}

fn load(args: &Args) -> Loaded {
    let mut messages = Vec::new();
    let (amiga_path, searched) = tol_amiga::source::locate(args.amiga.as_deref());
    let mut world = None;
    match &amiga_path {
        None => {
            messages.push("No Times of Lore (Amiga) disk image found.".into());
            messages.push(String::new());
            messages.push("Start tol with your disk image or Amiga folder, e.g.".into());
            messages.push("  tol --amiga \"Times of Lore.adf\"".into());
            messages.push("  tol --amiga TimesOfLore/data".into());
            messages.push("or put the .adf into one of these folders:".into());
            for d in &searched {
                messages.push(format!("  {}", d.display()));
            }
            messages.push(String::new());
            messages.push("This program includes no game data.".into());
        }
        Some(p) => match tol_amiga::source::AmigaSource::open(p) {
            Err(e) => messages.push(format!("Amiga files {}: {e}", p.display())),
            Ok(src) => match Overworld::load(&src) {
                Ok(w) => world = Some(w),
                Err(e) => messages.push(format!("Amiga files {}: {e}", p.display())),
            },
        },
    }
    Loaded {
        world,
        amiga_path,
        messages,
    }
}

/// Default start position (body centre, world pixels): the road south
/// of a castle gate, near a row of houses. Searched outwards for a free
/// spot.
const DEFAULT_START: (i64, i64) = (5300, 4900);
/// How long a message stays on screen, in ticks, at least.
const MESSAGE_TICKS: u32 = 150;
/// Ticks added per character of a message: a long story line or
/// quest-item text needs longer than a short notice to be read (4
/// ticks a character, as for the dialogue box).
const MESSAGE_TICKS_PER_CHAR: u32 = 4;
/// The longest a message stays (ticks).
const MESSAGE_MAX_TICKS: u32 = 600;
/// Messages waiting to be shown after the current one, at most.
const MESSAGE_QUEUE_MAX: usize = 4;

/// How long the bottom-bar message `m` stays, in ticks.
pub(crate) fn message_ticks(m: &str) -> u32 {
    (m.chars().count() as u32 * MESSAGE_TICKS_PER_CHAR).clamp(MESSAGE_TICKS, MESSAGE_MAX_TICKS)
}

/// Where the player is, besides the position: outdoors or in a building.
#[derive(Debug, Clone, Default)]
pub(crate) struct State {
    inside: Option<Inside>,
    /// Stairs changed the floor during this movement step.
    took_stairs: bool,
    message: Option<(String, u32)>,
    /// Messages said while another was showing, oldest first: they are
    /// shown one after another instead of replacing it [tol].
    message_queue: std::collections::VecDeque<String>,
    /// The dungeon area (2, 3) or the tower top (9) the player is in:
    /// outdoor map, second tile bank (`$111F2`, `$111F4`).
    pub(crate) dungeon: Option<u8>,
    /// Item types carried (keys for doors).
    pub(crate) held: Vec<u8>,
    /// An area teleport waiting to happen (doors, stairs).
    pub(crate) area: Option<u8>,
    /// The Chime has been rung (unbars the barred door).
    pub(crate) chime: bool,
    /// The dialogue box: text and ticks left.
    pub(crate) dialogue: Option<(String, u32)>,
    /// Story code run during movement (doors), to be carried out.
    pub(crate) story: Vec<tol_amiga::story::Outcome>,
    /// Leaving a building (`$111F6`, `$111F8`): the way the player came
    /// in (up or left) and the count of pixels walked in that way since;
    /// walking back out to 0 leaves. Attribute-5 tiles set it to
    /// [`EXIT_PX`] (`$7AA0`).
    pub(crate) exit: Option<(game::Facing, i32)>,
}

/// Pixels past an attribute-5 tile before the outdoor view returns
/// (`$7AA0`: 7 steps of 4 pixels).
pub(crate) const EXIT_PX: i32 = 7 * 4;
/// The count after a night at the inn (`$AC6A`: 2000 steps).
pub(crate) const BED_EXIT_PX: i32 = 2000 * 4;

impl State {
    /// Shows a bottom-bar message. If another message is still showing
    /// (a quest item's text, say) the new one waits its turn, so a
    /// notice such as "added to fast travel" or a hunger reminder never
    /// wipes a story message off the screen before it can be read.
    fn say(&mut self, m: impl Into<String>) {
        let m = m.into();
        match &self.message {
            Some((cur, _)) if *cur != m => {
                if self.message_queue.len() < MESSAGE_QUEUE_MAX && !self.message_queue.contains(&m)
                {
                    self.message_queue.push_back(m);
                }
            }
            Some(_) => {}
            None => {
                let t = message_ticks(&m);
                self.message = Some((m, t));
            }
        }
    }

    /// The showing message has run out: the next queued one, if any.
    fn next_message(&mut self) {
        self.message = self.message_queue.pop_front().map(|m| {
            let t = message_ticks(&m);
            (m, t)
        });
    }
}

/// The world as the player's [`Terrain`], applying the door and stairs
/// rules of `AM-GAME` to `state`.
pub(crate) struct WorldTerrain<'a> {
    world: &'a Overworld,
    state: &'a mut State,
    /// Centre tiles of solid 3x3 bodies (monsters and fighting people).
    bodies: Vec<(i64, i64)>,
    /// Centre tiles of peaceful placed people (1x1), so seated patrons
    /// at tables do not spill into adjacent walkways.
    npc_centres: Vec<(i64, i64)>,
    /// The story memory, for the door code and the locks.
    plot: Option<&'a mut story::Plot>,
}

impl Terrain for WorldTerrain<'_> {
    fn attr(&self, tx: i64, ty: i64) -> u8 {
        if self
            .bodies
            .iter()
            .any(|&(x, y)| (tx - x).abs() <= 1 && (ty - y).abs() <= 1)
            || self.npc_centres.contains(&(tx, ty))
        {
            return 1;
        }
        self.world
            .attr_view(tx, ty, self.state.inside, self.state.dungeon.is_some())
    }

    fn trigger(&mut self, attr: Attr, tx: i64, ty: i64) -> bool {
        let w = self.world;
        match attr {
            Attr::Exit => {
                if let Some((_, c)) = self.state.exit.as_mut() {
                    *c = EXIT_PX;
                }
                true
            }
            Attr::Door => {
                // $7718: the door belongs to the placement that contains it.
                let Some(i) = w.placement_at(tx, ty) else {
                    // A door outside any building is a dungeon entrance:
                    // the eastern one is open, the western one needs the
                    // White Key (`$7718`).
                    if self.state.dungeon.is_some() {
                        return false;
                    }
                    if tx >= 1024 {
                        self.state.area = Some(3);
                    } else if self.state.held.contains(&items::WHITE_KEY) {
                        self.state.area = Some(2);
                        // `$7752`: "Using the *, you unlock the door."
                        self.state.say("Using the White Key, you unlock the door.");
                    } else {
                        self.state.say("The door is locked.");
                        return false;
                    }
                    if self.state.area.is_some() {
                        // `$77BA`
                        self.state.say("You descend into the bowels of the earth.");
                    }
                    return false;
                };
                // Inner doors of the story buildings run the game's door
                // code (`$76E4`): levers, the prison and monastery doors.
                if let (Some(ins), Some(plot)) = (self.state.inside, self.plot.as_deref_mut()) {
                    if ins.placement == i && !w.in_entrance_row(tx, ty) {
                        use tol_amiga::story::adf;
                        let mut slot = w.placements.list[i].slot;
                        // The door code returns at once for building 18
                        // (Ganestor Castle), so its basement wall lever
                        // never ran. The lever works the same hidden
                        // passage as the Ganestor inn basement lever, so
                        // run that lever's code for it.
                        if slot == 18 && ins.layer == 2 && (tx, ty) == (1899, 1379) {
                            slot = 36;
                        }
                        plot.m.set_var16(adf::PLAYER_BUILDING, slot as u16);
                        plot.m.set_var16(adf::PLAYER_FLOOR, (ins.layer ^ 3) as u16);
                        for k in 0..items::PACK_SIZE {
                            let t = self.state.held.get(k).map_or(0, |&t| t as u16);
                            plot.m.set_slot16(adf::PACK, k, t);
                        }
                        plot.m
                            .set_var16(adf::PACK_COUNT, self.state.held.len() as u16);
                        let st = plot.m.story.clone();
                        let out = plot.m.run(st.door, [0; 8], &[st.door_general]);
                        let handled = !out.stopped;
                        self.state.story.push(out);
                        if handled {
                            return false;
                        }
                    }
                }
                let piece = w.placements.list[i].piece;
                let lock = match self.plot.as_deref() {
                    Some(p) => p.lock(piece),
                    None => w.placements.lock_item[piece],
                };
                if let Some(item) = lock {
                    let open = if item == items::CHIME_LOCK {
                        self.state.chime
                    } else {
                        self.state.held.contains(&item)
                    };
                    if !open {
                        self.state.say(if item == items::CHIME_LOCK {
                            "The door is barred."
                        } else {
                            "The door is locked."
                        });
                        return false;
                    }
                }
                let layer = w.placements.entry_layer[piece] as usize;
                if self.state.inside.map(|s| s.placement) == Some(i) {
                    if let Some((_, c)) = self.state.exit.as_mut() {
                        *c = EXIT_PX;
                    }
                } else {
                    self.state.say("You enter.");
                }
                self.state.inside = Some(Inside {
                    placement: i,
                    layer: layer.min(w.layers(i).saturating_sub(1)),
                });
                true
            }
            Attr::StairsUp | Attr::StairsDown => {
                let up = attr == Attr::StairsUp;
                // `$796C` / `$7A2A`: stairs out of the dungeons and the
                // tower top, the tower stairs and the secret tunnel.
                match (self.state.dungeon, up) {
                    (Some(d), true) if d != play::TOWER_TOP => {
                        self.state.area = Some(if d == 2 { 4 } else { 5 });
                        self.state.say("You climb back up into the daylight.");
                        return false;
                    }
                    (Some(_), false) => {
                        self.state.area = Some(8);
                        return false;
                    }
                    _ => {}
                }
                let Some(ins) = self.state.inside else {
                    return true;
                };
                let slot = w.placements.list[ins.placement].slot;
                let floor_now = ins.layer ^ 3;
                if up && slot == 6 {
                    // `$796C`: the Archmage greets again and forgives.
                    if let Some(p) = self.plot.as_deref_mut() {
                        use tol_amiga::story::adf;
                        p.m.set_slot8(adf::GREETED, 16, 0);
                        p.m.set_slot8(adf::ANGRY, 16, 0);
                    }
                    self.state.area = Some(play::TOWER_TOP);
                    self.state
                        .say("Climbing the stairs, you feel strangely disoriented.");
                    return false;
                }
                if !up && floor_now == 1 && (slot == 36 || slot == 18) {
                    self.state.area = Some(if slot == 36 { 1 } else { 0 });
                    self.state
                        .say("You follow a narrow tunnel and climb a stairway.");
                    return false;
                }
                // The game keeps floor = layer ^ 3 and adds or subtracts 1.
                let floor = (ins.layer ^ 3) as i64 + if attr == Attr::StairsUp { 1 } else { -1 };
                let layer = (floor ^ 3) as usize;
                if floor < 0 || layer >= w.layers(ins.placement) {
                    return false;
                }
                self.state.inside = Some(Inside { layer, ..ins });
                self.state.took_stairs = true;
                self.state.say(if attr == Attr::StairsUp {
                    "You take the stairs up."
                } else {
                    "You take the stairs down."
                });
                true
            }
            _ => true,
        }
    }
}

/// Whether the 3x3 body around pixel (x, y) overlaps no blocked tile on
/// the current floor.
fn body_clear(world: &Overworld, inside: Option<Inside>, dungeon: bool, x: i64, y: i64) -> bool {
    let (tx, ty) = (x.div_euclid(game::TILE_PX), y.div_euclid(game::TILE_PX));
    (-1..=1).all(|dy| {
        (-1..=1).all(|dx| {
            Attr::from_value(world.attr_view(tx + dx, ty + dy, inside, dungeon) & !0x08)
                != Attr::Blocked
        })
    })
}

impl Game {
    /// After taking stairs, the player keeps their position, but the
    /// staircase on the destination floor can sit differently against
    /// the walls (the Temple of Angor's upper stairs, for one). If the
    /// body would overlap a wall there, move it to the nearest spot
    /// where it stands clear, preferring open floor over a stair tile.
    fn settle_stair_landing(&mut self) {
        let inside = self.state.inside;
        let dungeon = self.state.dungeon.is_some();
        if inside.is_none()
            || body_clear(&self.world, inside, dungeon, self.player.x, self.player.y)
        {
            return;
        }
        let (cx, cy) = self.player.tile();
        let mut best: Option<(u8, i64, i64, i64)> = None;
        for r in 1..=6i64 {
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx.abs().max(dy.abs()) != r {
                        continue;
                    }
                    let (tx, ty) = (cx + dx, cy + dy);
                    let (x, y) = (
                        tx * game::TILE_PX + game::TILE_PX / 2,
                        ty * game::TILE_PX + game::TILE_PX / 2,
                    );
                    if !body_clear(&self.world, inside, dungeon, x, y) {
                        continue;
                    }
                    let a = Attr::from_value(self.world.attr_view(tx, ty, inside, dungeon) & !0x08);
                    let rank = if a == Attr::Open { 0 } else { 1 };
                    let dist = (x - self.player.x).pow(2) + (y - self.player.y).pow(2);
                    let cand = (rank, dist, x, y);
                    if best.map_or(true, |b| (cand.0, cand.1) < (b.0, b.1)) {
                        best = Some(cand);
                    }
                }
            }
            if best.is_some() {
                break;
            }
        }
        if let Some((_, _, x, y)) = best {
            self.player.x = x;
            self.player.y = y;
        }
    }
}

/// `s` cut to `room` characters, at a word boundary when it must be cut.
fn fit_words(s: &str, room: usize) -> String {
    if s.chars().count() <= room {
        return s.to_string();
    }
    let cut: String = s.chars().take(room).collect();
    match cut.rfind(' ') {
        Some(i) if i > 0 => cut[..i].trim_end_matches([',', ' ']).to_string(),
        _ => cut,
    }
}

impl Game {
    /// The place name shown on the status bar.
    fn status_place(&self) -> String {
        if let Some(d) = self.state.dungeon {
            return if d == play::TOWER_TOP {
                "Archmage's Tower".into()
            } else {
                "Dungeon".into()
            };
        }
        let Some(ins) = self.state.inside else {
            return match self.here() {
                Some(t) => t.name.to_string(),
                None => "Wilds".into(),
            };
        };
        let pl = self.world.placements.list[ins.placement];
        match pl.slot {
            0 => return "Eralan Inn".into(),
            1 => return "Eralan Castle".into(),
            6 => return "Archmage's Tower".into(),
            14 => return "Shadowpeak".into(),
            18 => return "Ganestor Castle".into(),
            28 => return "Last Hope Inn".into(),
            36 => return "Ganestor Inn".into(),
            46 => return "Temple of Angor".into(),
            _ => {}
        }
        let town = travel::TOWNS.iter().find(|t| t.slots.contains(&pl.slot));
        match town {
            Some(t) if pl.piece == 1 => format!("{} Inn", t.name),
            Some(t) => t.name.to_string(),
            None => "Indoors".into(),
        }
    }
}

/// How long the attack pose shows, in ticks.
const ATTACK_TICKS: u32 = 12;

pub(crate) struct Game {
    world: Overworld,
    player: Player,
    state: State,
    character: usize,
    collision: bool,
    show_collision: bool,
    settings: Settings,
    /// Where menu changes to the settings are written.
    settings_path: Option<PathBuf>,
    saves: Option<SaveDir>,
    menu: Menu,
    /// Ids of the towns visited (fast travel).
    visited: Vec<String>,
    play_ticks: u64,
    /// Ticks spent with a conversation on screen while a menu holds the
    /// world still (a reply, the topics). The dialogue timer is frozen
    /// then, so the parchment pages the speech with this count instead.
    dialogue_hold_ticks: u32,
    /// The conversation `dialogue_hold_ticks` belongs to.
    dialogue_hold_for: Option<String>,
    attack: u32,
    /// Monsters, missiles and health (docs/combat.md).
    pub(crate) combat: combat::Combat,
    /// Items in the world and carried (docs/items.md).
    pub(crate) items: items::Items,
    /// The placed people and the conversation state (docs/npcs.md).
    pub(crate) people: npcs::People,
    /// The story memory (docs/quests.md); `None` if this build's story
    /// code was not recognised.
    pub(crate) plot: Option<story::Plot>,
    /// The conversation state without the story memory.
    pub(crate) talk_flags: npcs::Flags,
    /// The victory pictures are showing.
    pub(crate) ending: Option<ending::Ending>,
    /// The new-game intro is showing.
    pub(crate) intro: Option<intro::Intro>,
    /// The travel menu was opened by the Green Scroll (any town).
    pub(crate) scroll_travel: bool,
    autofight: bool,
    quit: bool,
    /// The main menu is showing (the world waits behind it).
    pub(crate) title: bool,
    /// The device last used, for the button prompts.
    pub(crate) device: pad::Device,
    /// The name of the controller in use, if one is connected.
    pub(crate) pad_name: Option<String>,
    /// Settings > Controller is waiting for a button for this action.
    pub(crate) rebinding: Option<pad::Action>,
    /// A rumble for the controller, taken by the main loop.
    pub(crate) rumble: Option<pad::Rumble>,
    /// The map screen, while open.
    pub(crate) map: Option<map::MapView>,
    /// The illustrated map, if one was found among the player's files.
    pub(crate) map_art: Option<std::rc::Rc<mapart::Art>>,
    /// `--map-image`.
    pub(crate) map_image_arg: Option<PathBuf>,
    /// Testing: draw the generated overview's landmarks over the map.
    pub(crate) map_check: bool,
    /// Explored chunks of the world (fog of war), saved with the game.
    pub(crate) explored: map::Explored,
    /// The Prince has been spoken to (the map's quest marker).
    pub(crate) prince_visited: bool,
    /// Lines heard in conversation and news, oldest first (the journal).
    pub(crate) journal_clues: Vec<String>,
    /// Full conversation log, oldest first ("speaker: text").
    pub(crate) conversation: Vec<String>,
    /// Keywords that have been asked about, in the order asked.
    pub(crate) journal_asked: Vec<String>,
    /// The hunger counter (`$1A6E`): down by 1 every 64 passes.
    pub(crate) hunger: i32,
    /// Sound effects to play (`audio::sfx`), taken by the main loop.
    pub(crate) sfx: Vec<u8>,
    /// Pixels walked since the last footstep.
    step_px: i64,
    /// Ticks spent pushing against a blocking peaceful NPC; after a brief
    /// moment (`NPC_PUSH_TICKS`), the player squeezes past so no NPC can
    /// trap the player in a tight corridor or doorway.
    npc_push: u8,
}

const NPC_PUSH_TICKS: u8 = 10;

/// The combat rules for the current settings: Classic keeps the
/// decoded Amiga rules, Remastered applies NES QoL items 8, 12 and 13.
pub(crate) fn combat_rules(s: &Settings) -> combat::Rules {
    let d = s.difficulty.rules();
    combat::Rules {
        spawn_rate: d.spawn_rate,
        monster_damage: d.monster_damage,
        missiles: d.enemy_missiles,
        score_ramp: d.score_ramp,
        protect_townsfolk: s.protect_townspeople,
        fix_right_reach: s.difficulty == settings::Difficulty::Remastered,
        trap_damage: d.trap_damage,
    }
}

/// The hunger counter at the start (`$1A6E`), the levels of the hunger
/// messages and what a ration adds (`$19D2`).
pub(crate) const HUNGER_START: i32 = 0x50;
const HUNGER_HUNGRY: i32 = 0x3C;
const HUNGER_STARVING: i32 = 0x20;
const RATION: i32 = 0x48;

/// Ticks after death before the game restarts from a save.
/// Ticks after death before the death choices open: the remains
/// reach the gravestone after 4 frames of 8 ticks (`$5956`).
const DEATH_MENU_TICKS: u32 = 32;

/// Open ground for monsters: the same attributes as the player's map.
struct MonsterGround<'a> {
    world: &'a Overworld,
    inside: Option<Inside>,
    dungeon: bool,
}

impl combat::Ground for MonsterGround<'_> {
    fn open(&self, tx: i64, ty: i64) -> bool {
        let (w, h) = self.world.size();
        if tx < 0 || ty < 0 || tx * game::TILE_PX >= w as i64 || ty * game::TILE_PX >= h as i64 {
            return false;
        }
        if self.inside.is_none() && !self.dungeon && self.world.is_roof(tx, ty) {
            return false;
        }
        Attr::from_value(self.world.attr_view(tx, ty, self.inside, self.dungeon)) == Attr::Open
    }
}

impl Game {
    fn new(world: Overworld, args: &Args, settings: Settings) -> Game {
        let (x, y) = args.pos.unwrap_or(DEFAULT_START);
        let mut state = State::default();
        // Inside a building (`--inside`) the outdoor collision does not apply.
        let free = if args.inside.is_some() {
            None
        } else {
            nearest_free(
                x,
                y,
                256,
                &WorldTerrain {
                    world: &world,
                    state: &mut state,
                    bodies: Vec::new(),
                    npc_centres: Vec::new(),
                    plot: None,
                },
            )
        };
        let (x, y) = free.unwrap_or((x, y));
        let settings_for_rules = settings.clone();
        let mut g = Game {
            world,
            player: Player::new(x, y),
            state,
            character: args.character,
            collision: !args.free,
            show_collision: args.show_collision,
            settings,
            settings_path: args.config.clone().or_else(settings::default_path),
            saves: SaveDir::default_dir(),
            menu: Menu::default(),
            visited: Vec::new(),
            play_ticks: 0,
            dialogue_hold_ticks: 0,
            dialogue_hold_for: None,
            attack: 0,
            combat: combat::Combat::new(combat_rules(&settings_for_rules)),
            items: items::Items::new(&[]),
            people: npcs::People::default(),
            plot: None,
            talk_flags: npcs::Flags::default(),
            ending: None,
            intro: None,
            device: pad::Device::Keyboard,
            pad_name: None,
            rebinding: None,
            rumble: None,
            map: None,
            map_art: None,
            map_image_arg: args.map_image.clone(),
            map_check: false,
            explored: map::Explored::default(),
            prince_visited: false,
            journal_clues: Vec::new(),
            conversation: Vec::new(),
            journal_asked: Vec::new(),
            scroll_travel: false,
            autofight: args.autofight,
            quit: false,
            title: false,
            hunger: HUNGER_START,
            sfx: Vec::new(),
            step_px: 0,
            npc_push: 0,
        };
        g.reset_objects();
        for &ty in &args.give {
            g.items.receive(ty);
        }
        if let Some(h) = args.health {
            g.combat
                .set_health(h.clamp(combat::DEAD_AT + 1, combat::MAX_HEALTH));
        }
        if let Some(slot) = args.load {
            g.load_from(slot);
        }
        if let Some(n) = args.area {
            g.enter_area(n as usize);
        }
        if args.pos.is_none() && args.inside.is_none() {
            g.place_at_start();
        }
        if let Some((slot, floor)) = args.inside {
            if let Some(i) = g.world.placements.list.iter().position(|p| p.slot == slot) {
                g.state.inside = Some(Inside {
                    placement: i,
                    layer: (floor ^ 3).min(g.world.layers(i).saturating_sub(1)),
                });
            }
        }
        g.update_visited();
        g
    }

    /// Items and people as the game starts.
    pub(crate) fn reset_objects(&mut self) {
        let o = &self.world.objects;
        self.items = items::Items::new(&o.items);
        self.items.gold = o.start.gold;
        self.items.food = o.start.food;
        self.items.scroll_charges = o.start.scroll.min(255) as u8;
        self.items.potion_charges = o.start.potion.min(255) as u8;
        self.items.drop_table = items::drop_table(&self.world.prog);
        self.items.named = o.item_names.iter().map(|n| !n.is_empty()).collect();
        self.people = npcs::People::new(o);
        self.people.schedules = self.world.schedules.clone();
        self.talk_flags = npcs::Flags {
            talk: o.talk.clone(),
            ..npcs::Flags::default()
        };
        self.ending = None;
        // The story memory, freshly set up; map edits of the last game
        // are undone first.
        if let Some(old) = self.plot.take() {
            for (off, _) in old.map_edits() {
                let v = old.fresh_map_byte(off);
                self.world.edit_map(off, v);
            }
        }
        match story::Plot::new(&self.world.prog, self.world.alldata(), &self.world.objects) {
            Ok(mut p) => {
                // The story's own start-up leaves health alone.
                p.m.set_var16(
                    tol_amiga::story::adf::HEALTH,
                    self.combat.health().max(0) as u16,
                );
                self.plot = Some(p);
            }
            Err(e) => eprintln!("tol: story not available: {e}"),
        }
        self.plot_sync_out(&[]);
        self.people_catch_up();
    }

    /// Starts the schedules over and puts everyone where this hour's
    /// commands send them (`$56F8`, a new or loaded game).
    pub(crate) fn people_catch_up(&mut self) {
        let hour = self.combat.hour() as u8;
        let ground = play::PeopleGround {
            world: &self.world,
            view: self.view_key(),
            player: self.player.tile(),
        };
        let mut people = std::mem::take(&mut self.people);
        people.catch_up(hour, &ground);
        self.people = people;
        self.people_to_plot();
    }

    /// Writes the people's AI state and class into the story memory, with
    /// their places.
    pub(crate) fn people_to_plot(&mut self) {
        if let Some(plot) = self.plot.as_mut() {
            for p in &self.people.list {
                plot.m
                    .set_slot8(tol_amiga::story::adf::STATE, p.slot, p.state as u8);
                plot.m
                    .set_slot8(tol_amiga::story::adf::KIND, p.slot, p.kind);
            }
        }
        self.plot_sync_in();
    }

    /// Where the player is, for the soundtrack.
    pub(crate) fn place(&self) -> audio::Place {
        if let Some(i) = &self.intro {
            i.place()
        } else if self.title {
            audio::Place::Title
        } else if let Some(e) = &self.ending {
            // `AM-END`: the first song under pictures 0-3, the second
            // under the last one.
            let last = self.world.endings.len().max(1) - 1;
            audio::Place::Ending(u8::from(e.picture >= last.min(4)))
        } else {
            audio::Place::Game
        }
    }

    /// The music settings in effect (they can change in the menu).
    pub(crate) fn music_settings(&self) -> audio::MusicSettings {
        audio::MusicSettings {
            enabled: self.settings.music,
            volume: self.settings.music_volume,
        }
    }

    /// Hunger (`$19D2`, every 64 passes): the counter drops; below
    /// `0x3C` the player is hungry and eats a ration if there is one
    /// (+`0x48`); while it is negative, starving costs 2 health.
    fn hunger_step(&mut self) {
        let mut c = self.hunger;
        if c < 0 {
            let h = self.combat.health();
            self.combat.set_health(h - 2);
        } else {
            c -= 1;
            if c >= HUNGER_HUNGRY {
                self.hunger = c;
                return;
            }
            self.state.say(if c < HUNGER_STARVING {
                "You are starving!"
            } else {
                "You are hungry."
            });
        }
        if self.items.food > 0 {
            self.items.food -= 1;
            c += RATION;
            self.state.say("You eat some of your rations.");
        }
        self.hunger = c;
    }

    /// Whether this tick is a pass of the Amiga main loop, when the
    /// world moves (every [`game::UPDATE_TICKS`] ticks).
    pub(crate) fn amiga_update(&self) -> bool {
        self.play_ticks % game::UPDATE_TICKS == 0
    }

    /// Ticks since the last main-loop pass (for smooth drawing).
    fn update_phase(&self) -> i64 {
        (self.play_ticks % game::UPDATE_TICKS) as i64
    }

    /// What the combat update needs to know about the player.
    fn combat_ctx(&self, still: bool) -> combat::Ctx {
        let outdoors = self.state.inside.is_none() && self.state.dungeon.is_none();
        // Monsters come outdoors and in the two dungeons (`$111F2` >= 0,
        // spawn level 4); never in buildings or on the tower top.
        let dungeon = self
            .state
            .dungeon
            .is_some_and(|d| play::DUNGEONS.contains(&d));
        combat::Ctx {
            player: self.player.tile(),
            outdoors,
            spawns: (outdoors || dungeon) && self.collision,
            safe_town: self.settings.safe_towns && outdoors && {
                let (tx, ty) = self.player.tile();
                travel::town_at(&self.world, tx, ty).is_some()
            },
            // The Amiga heals only in the fed branch of `$19D2`.
            still: still && self.hunger >= 0,
            character: self.character,
            view_tiles: self.settings.view.is_expanded().then(|| {
                let (w, h) = self.settings.view.window();
                ((w / 8) as i64, (h / 8) as i64)
            }),
        }
    }

    /// The attack button (`$5F42`): swing, and strike the first monster
    /// in reach.
    fn attack(&mut self) {
        if self.ending.is_some() {
            self.ending_next();
            return;
        }
        if self.attack != 0
            || self.combat.dead.is_some()
            || self.world_paused()
            || self.menu.is_open()
        {
            return;
        }
        self.attack = ATTACK_TICKS;
        self.sound(audio::sfx::SWING);
        let ctx = self.combat_ctx(false);
        let (strike, ev) = self.combat.attack(ctx, self.player.facing);
        self.combat_events(ev);
        if strike == combat::Strike::Swing {
            self.swing();
        }
    }

    fn combat_events(&mut self, ev: Vec<combat::Event>) {
        for e in ev {
            match e {
                combat::Event::Message(m) => self.state.say(m),
                combat::Event::Dropped(x, y) => self.monster_drop(x, y),
                combat::Event::PlayerHit => {
                    self.sound(audio::sfx::HIT);
                    self.rumble(pad::RUMBLE_HIT);
                }
                combat::Event::MonsterHit => self.sound(audio::sfx::HIT),
                combat::Event::Died => {
                    self.sound(audio::sfx::DEATH);
                    self.rumble(pad::RUMBLE_DEATH);
                }
                combat::Event::MonsterKilled(_) => {
                    self.sound(audio::sfx::DEATH);
                }
            }
        }
    }

    /// Queue a sound effect.
    pub(crate) fn sound(&mut self, n: u8) {
        self.sfx.push(n);
    }

    /// The exit rule (`$6F96`, `$70E2`, `$7202`, `$73CE`): entering a
    /// building through a door starts a count at 0 if the player came in
    /// going up or left; each step further in that way adds, each step
    /// back takes away, and reaching 0 on the way back leaves.
    fn track_exit(&mut self, before: (i64, i64, Option<usize>)) {
        let now = self.state.inside.map(|i| i.placement);
        if now.is_none() {
            self.state.exit = None;
            return;
        }
        if now != before.2 {
            let dir = if let Some(ins) = self.state.inside {
                let p = &self.world.placements.list[ins.placement];
                let (w, h) = self.world.piece_size(ins.placement);
                let (tx, ty) = self.player.tile();
                let dist_bottom = (p.y as i64 + h as i64 - 1 - ty).abs();
                let dist_right = (p.x as i64 + w as i64 - 1 - tx).abs();
                if dist_bottom <= dist_right && before.1 > self.player.y {
                    Some(Facing::Up)
                } else if dist_right < dist_bottom && before.0 > self.player.x {
                    Some(Facing::Left)
                } else {
                    match self.player.facing {
                        Facing::Up | Facing::Left => Some(self.player.facing),
                        _ => None,
                    }
                }
            } else {
                None
            };
            self.state.exit = dir.map(|d| (d, 0));
            return;
        }
        let Some((dir, c)) = self.state.exit.as_mut() else {
            return;
        };
        let inward = match dir {
            Facing::Up => before.1 - self.player.y,
            _ => before.0 - self.player.x,
        };
        let mut leave = false;
        for _ in 0..inward.abs() {
            if inward > 0 {
                *c += 1;
            } else {
                *c -= 1;
                if *c <= 0 {
                    leave = true;
                    break;
                }
            }
        }
        if leave {
            self.state.inside = None;
            self.state.exit = None;
            self.state.say("You leave.");
            self.plot_exit();
        }
    }

    /// `--autofight`: face the nearest monster in line and strike.
    fn autofight(&mut self) -> Option<Input> {
        let (px, py) = self.player.tile();
        let m = self
            .combat
            .monsters
            .iter()
            .flatten()
            .filter(|m| m.dying.is_none() && m.ty != combat::TOWNSFOLK)
            .min_by_key(|m| (m.x - px).abs() + (m.y - py).abs())
            .copied()?;
        let (dx, dy) = (m.x - px, m.y - py);
        if dx.abs() + dy.abs() > 12 {
            return None;
        }
        self.player.facing = if dx.abs() > dy.abs() {
            if dx > 0 {
                Facing::Right
            } else {
                Facing::Left
            }
        } else if dy > 0 {
            Facing::Down
        } else {
            Facing::Up
        };
        if self.play_ticks % 10 == 0 {
            self.attack();
        }
        Some(Input::default())
    }

    fn tick(&mut self, input: Input) {
        if self.title {
            return;
        }
        if self.ending.is_some() {
            self.ending_tick();
            return;
        }
        self.explore_here();
        if self.world_paused() || self.map.is_some() {
            // A reply or topics menu holds the world, and the dialogue
            // timer with it. Keep counting so a long speech still pages.
            if self.world_paused() && self.state.dialogue.is_some() {
                let text = self.state.dialogue.as_ref().map(|d| d.0.clone());
                if self.dialogue_hold_for != text {
                    self.dialogue_hold_for = text;
                    self.dialogue_hold_ticks = 0;
                }
                self.dialogue_hold_ticks = self.dialogue_hold_ticks.saturating_add(1);
            }
            return;
        }
        // Time runs; the player stands while a menu is open.
        self.play_ticks += 1;
        if let Some(t) = self.combat.dead {
            // The Amiga never restarts by itself: the death loop
            // (`$5924`) waits until "load game" succeeds. Once the
            // gravestone shows, offer the death choices.
            if t == DEATH_MENU_TICKS && !self.menu.is_open() {
                self.open_menu(Page::Death);
            }
            {
                let ev = self.combat.tick(
                    self.combat_ctx(false),
                    &MonsterGround {
                        world: &self.world,
                        inside: self.state.inside,
                        dungeon: self.state.dungeon.is_some(),
                    },
                );
                self.combat_events(ev);
            }
            return;
        }
        let input = if self.autofight {
            self.autofight().unwrap_or(input)
        } else {
            input
        };
        let input = if self.menu.is_open() || self.attack > 0 {
            Input::default()
        } else {
            input
        };
        self.attack = self.attack.saturating_sub(1);
        let before = (
            self.player.x,
            self.player.y,
            self.state.inside.map(|i| i.placement),
        );
        let view = (self.state.inside, self.state.dungeon);
        if self.collision {
            let (b, f) = self.view_key();
            let bodies = self
                .combat
                .monsters
                .iter()
                .flatten()
                .filter(|m| m.dying.is_none())
                .map(|m| (m.x, m.y))
                .chain(
                    self.people
                        .list
                        .iter()
                        .filter(|p| p.here(b, f) && p.state == 1)
                        .map(|p| p.centre()),
                )
                .collect();
            let npc_centres: Vec<(i64, i64)> = if self.npc_push >= NPC_PUSH_TICKS {
                Vec::new()
            } else {
                self.people
                    .list
                    .iter()
                    .filter(|p| p.here(b, f) && p.state != 1)
                    .map(|p| p.centre())
                    .collect()
            };
            let has_npcs = !npc_centres.is_empty();
            let mut t = WorldTerrain {
                world: &self.world,
                state: &mut self.state,
                bodies,
                npc_centres,
                plot: self.plot.as_mut(),
            };
            // Magic boots: the player routine runs twice a pass (`$5792`);
            // the walk ramp (Remastered) is for walking without them.
            let steps = if self.items.boots { 2 } else { 1 };
            self.player.pace = game::WALK_PACE;
            self.player.ramp = self.settings.walk_ramp && !self.items.boots;
            let mut moved = false;
            for _ in 0..steps {
                moved |= self
                    .player
                    .step_assisted(input, &mut t, self.settings.corner_assist);
                if t.state.area.is_some() {
                    break;
                }
            }
            if self.state.took_stairs {
                self.state.took_stairs = false;
                self.settle_stair_landing();
            }
            if input == Input::default() || moved {
                self.npc_push = 0;
            } else if has_npcs {
                self.npc_push = self.npc_push.saturating_add(1);
            }
        } else {
            self.player.pace = game::WALK_PACE * 2;
            self.player.ramp = false;
            self.player.step(input, &mut Free);
        }
        self.track_exit(before);
        // Footsteps (a jump, as through a teleport, is no step).
        let walked = (self.player.x - before.0).abs() + (self.player.y - before.1).abs();
        let walked = if walked > 16 { 0 } else { walked };
        self.step_px += walked;
        if walked == 0 {
            self.step_px = self.step_px.min(audio::sfx::FOOTSTEP_PX / 2);
        }
        if self.step_px >= audio::sfx::FOOTSTEP_PX {
            self.step_px -= audio::sfx::FOOTSTEP_PX;
            if self.settings.footsteps {
                self.sound(audio::sfx::FOOTSTEP);
            }
        }
        // Once no tile of the body is in the building's area, the outdoor
        // view returns too (for doors entered going down or right, which
        // the game never counts).
        if let Some(ins) = self.state.inside {
            let (tx, ty) = self.player.tile();
            let overlaps = (-1..=1).any(|dy| {
                (-1..=1).any(|dx| self.world.placement_at(tx + dx, ty + dy) == Some(ins.placement))
            });
            if !overlaps {
                self.state.inside = None;
                self.state.say("You leave.");
                self.plot_exit();
            }
        }
        if self.state.inside != view.0 {
            self.combat.clear_field();
        }
        for out in std::mem::take(&mut self.state.story) {
            self.plot_sync_out(&[]);
            self.plot_apply(&out);
        }
        self.tick_objects();
        self.plot_tick();
        self.update_visited();
        if self.amiga_update() {
            self.world
                .anim_frame
                .set((self.play_ticks / game::UPDATE_TICKS) as usize % 8);
            let ctx = self.combat_ctx(input == Input::default());
            let ev = self.combat.tick(
                ctx,
                &MonsterGround {
                    world: &self.world,
                    inside: self.state.inside,
                    dungeon: self.state.dungeon.is_some(),
                },
            );
            self.combat_events(ev);
            if self.combat.counter & 0x3F == 0 && self.combat.dead.is_none() {
                self.hunger_step();
            }
        }
        // Doors, stairs and area teleports: the Amiga's own stairs sounds
        // are silent, so every change of view but leaving a building
        // uses the door sound.
        let now = (self.state.inside, self.state.dungeon);
        if now != view {
            self.sound(if now.0.is_none() && now.1 == view.1 {
                audio::sfx::LEAVE
            } else {
                audio::sfx::DOOR
            });
        }
        if let Some((_, t)) = &mut self.state.message {
            *t = t.saturating_sub(1);
            if *t == 0 {
                self.state.next_message();
            }
        }
    }

    /// Frame size for the current view setting.
    fn frame_size(&self) -> (usize, usize) {
        self.settings.view.frame_size()
    }

    /// The whole picture: the world (in the Amiga's small window with the
    /// classic view), the status line, the message line and any menu.
    fn draw(&mut self, f: &mut Frame) {
        self.menu.hint = Some(self.menu_hint());
        if self.intro.is_some() {
            self.draw_intro(f);
            return;
        }
        if self.title {
            self.draw_title(f);
            return;
        }
        if self.ending.is_some() {
            self.draw_ending(f);
            return;
        }
        let (vw, vh) = self.settings.view.window();
        let framed = self.amiga_frame_active(f);
        if framed {
            let pic = self.world.screen_frame.as_ref().unwrap();
            f.px[..pic.px.len()].copy_from_slice(&pic.px);
            let mut sub = Frame::new(vw, vh);
            self.draw_world(&mut sub);
            // Menus stay inside the play window. Conversation text is
            // written on the parchment by draw_frame_hud, as on the Amiga.
            // The command menu is the icon bar along the bottom of the
            // frame, not a box over the play window.
            if !self.icon_bar_command_open() {
                self.menu.draw(&mut sub);
            }
            for y in 0..vh {
                let s = y * vw * 3;
                let d = ((Self::FRAME_VIEW.1 + y) * f.w + Self::FRAME_VIEW.0) * 3;
                f.px[d..d + vw * 3].copy_from_slice(&sub.px[s..s + vw * 3]);
            }
        } else if (vw, vh) == (f.w, f.h) || f.w < vw + 4 || f.h < vh + 4 {
            self.draw_world(f);
        } else {
            let mut sub = Frame::new(vw, vh);
            self.draw_world(&mut sub);
            f.fill_rect(0, 0, f.w, f.h, [52, 48, 60]);
            let (x0, y0) = ((f.w - vw) / 2, (f.h - vh) / 2);
            f.fill_rect(x0 - 2, y0 - 2, vw + 4, vh + 4, [120, 110, 100]);
            for y in 0..vh {
                let s = y * vw * 3;
                let d = ((y0 + y) * f.w + x0) * 3;
                f.px[d..d + vw * 3].copy_from_slice(&sub.px[s..s + vw * 3]);
            }
        }
        if self.map.is_some() {
            self.draw_map(f);
            return;
        }
        self.draw_hud(f);
        self.draw_compass(f);
        if framed && self.icon_bar_command_open() {
            self.draw_icon_bar_cursor(f);
        } else if framed && self.combat.dead.is_some() && self.world.menu_pointer.is_some() {
            // Dead: the Amiga puts its hand pointer on the game options
            // icon (`$5944` sets `$536C = 7`) and keeps it there.
            let x = (tol_amiga::graphics::MENU_POINTER_X0
                + 7 * tol_amiga::graphics::MENU_POINTER_STEP) as i64;
            let y = tol_amiga::graphics::MENU_POINTER_Y as i64;
            if let Some(hand) = self.world.menu_pointer.as_ref() {
                self.world.draw_sprite(f, hand, x, y, false);
            }
        }
        if !framed {
            self.menu.draw(f);
        }
    }

    /// Where the 176x96 Classic window sits inside `TOL.PIC`: the black
    /// opening is x 71..=248, y 7..=104.
    const FRAME_VIEW: (usize, usize) = (72, 8);

    /// Whether the authentic Amiga frame is drawn: Classic view on a
    /// 320x200 screen, the setting on, and `TOL.PIC` loaded.
    fn amiga_frame_active(&self, f: &Frame) -> bool {
        self.settings.amiga_frame
            && self.settings.view == settings::View::Classic
            && (f.w, f.h) == (320, 200)
            && self.world.screen_frame.is_some()
    }

    fn draw_world(&mut self, f: &mut Frame) {
        let p = self.player;
        let inside = self.state.inside;
        let (ww, wh) = self.world.size();
        let (cx, cy) = camera(p.x, p.y, ww as i64, wh as i64, f.w as i64, f.h as i64);
        self.world
            .render_view(cx, cy, inside, self.state.dungeon.is_some(), f);
        self.draw_items(f, cx, cy);
        if self.show_collision {
            self.draw_collision(f, cx, cy);
        }
        // Bodies drawn back to front by their feet line.
        enum Body {
            Player,
            Monster(combat::Monster),
            Person(usize),
        }
        let mut bodies: Vec<(i64, Body)> = vec![(p.y, Body::Player)];
        let (vb, vf) = self.view_key();
        for (i, q) in self.people.list.iter().enumerate() {
            if q.here(vb, vf) {
                bodies.push(((q.y + 1) * game::TILE_PX + 4, Body::Person(i)));
            }
        }
        for m in self.combat.monsters.iter().flatten() {
            let (_, oy) =
                self.combat
                    .draw_offset(m, self.update_phase(), game::UPDATE_TICKS as i64);
            bodies.push((m.y * game::TILE_PX + 4 + oy, Body::Monster(*m)));
        }
        bodies.sort_by_key(|b| b.0);
        for (_, b) in bodies {
            match b {
                Body::Player => self.draw_player(f, cx, cy),
                Body::Person(i) => self.draw_person(f, i, cx, cy),
                Body::Monster(m) => {
                    let (ox, oy) =
                        self.combat
                            .draw_offset(&m, self.update_phase(), game::UPDATE_TICKS as i64);
                    // Struck: the star cell in place of the monster (`$25F6`).
                    let cell = if m.struck() {
                        combat::STAR_CELL
                    } else {
                        m.cell()
                    };
                    if let Some(s) = self.world.cells.get(cell) {
                        let mx = m.x * game::TILE_PX + 4 + ox;
                        let bottom = (m.y + 2) * game::TILE_PX + oy;
                        let sx = mx - cx - s.w as i64 / 2;
                        let sy = bottom - cy - s.bottom() as i64;
                        self.world.draw_sprite(f, s, sx, sy, false);
                    }
                }
            }
        }
        if let Some(ms) = self.combat.missile {
            self.draw_missile(f, ms, cx, cy);
        }
        // Outdoor day/night light: only the world view (tiles, items,
        // people, monsters), before the status bar, candle, compass,
        // messages and menus are drawn on top. Building interiors and
        // the dungeons keep their own light.
        if self.state.inside.is_none() && self.state.dungeon.is_none() {
            let into = (self.combat.clock % combat::HOUR_TICKS) as f32 / combat::HOUR_TICKS as f32;
            let tint = daylight(self.combat.hour(), into);
            tint_daylight(f, tint);
            // Warm light pools around lit fires at dusk and night.
            let dark = 256 - tint.iter().map(|&t| t as u32).sum::<u32>() / 3;
            if dark > 0 {
                let p = self.player;
                let (ww, wh) = self.world.size();
                let (cx, cy) = camera(p.x, p.y, ww as i64, wh as i64, f.w as i64, f.h as i64);
                let mut fires = Vec::new();
                for ty in cy.div_euclid(8) - 4..=(cy + f.h as i64).div_euclid(8) + 4 {
                    for tx in cx.div_euclid(8) - 4..=(cx + f.w as i64).div_euclid(8) + 4 {
                        if self.world.is_fire(tx, ty) {
                            fires.push((tx * 8 + 4 - cx, ty * 8 + 4 - cy));
                        }
                    }
                }
                glow_fires(f, &fires, dark as i32, self.play_ticks);
            }
        }
    }

    fn draw_player(&self, f: &mut Frame, cx: i64, cy: i64) {
        let p = self.player;
        // The feet follow the body centre pixel by pixel (snapping them
        // to the tile row made up/down walking judder against the
        // smoothly scrolling camera).
        let body_bottom = p.y + 12;
        // Dead: remains, then the gravestone ($58F4); struck: the star.
        let special = if let Some(t) = self.combat.dead {
            Some(combat::DEATH_CELL + ((t / combat::PLAYER_DEATH_FRAME_TICKS) as usize).min(3))
        } else if self.combat.player_flash > 0 {
            Some(combat::STAR_CELL)
        } else {
            None
        };
        if let Some(s) = special.and_then(|c| self.world.cells.get(c)) {
            let sx = p.x - cx - s.w as i64 / 2;
            let sy = body_bottom - cy - s.bottom() as i64;
            self.world.draw_sprite(f, s, sx, sy, false);
            return;
        }
        if let Some(cells) = self.world.players.get(self.character) {
            let (idx, mirror) = if self.attack > 0 {
                attack_cell(p.facing)
            } else {
                sprite_cell(p.facing, p.walk)
            };
            if let Some(s) = cells.get(idx.min(cells.len().saturating_sub(1))) {
                let sx = p.x - cx - s.w as i64 / 2;
                let sy = body_bottom - cy - s.bottom() as i64;
                self.world.draw_sprite(f, s, sx, sy, mirror);
            }
        } else {
            f.fill_rect(
                (p.x - cx - 4).max(0) as usize,
                (p.y - cy - 4).max(0) as usize,
                8,
                8,
                [255, 255, 0],
            );
        }
    }

    fn draw_hud(&mut self, f: &mut Frame) {
        if self.amiga_frame_active(f) {
            self.draw_frame_hud(f);
            return;
        }
        let p = self.player;
        f.fill_rect(0, 0, f.w, 9, [0, 0, 0]);
        let place = self.status_place();
        let (tx, ty) = p.tile();
        let mut hud = place;
        if !self.collision {
            hud += "  FREE";
        }
        let status = format!("HP {:2} G{:3}", self.combat.health(), self.items.gold);
        let sx = f.w.saturating_sub(status.len() * 8 + 14);
        // Time of day, just left of the health and gold.
        let (tod, tod_colour) = time_of_day_label(self.combat.hour());
        let tx0 = sx.saturating_sub(tod.len() * 6 + 10);
        // The place text stops short of the time of day.
        let room = tx0.saturating_sub(4 + 2) / 6;
        // Wider views have room for the coordinates after the place.
        if f.w > 320 {
            let coords = format!("{hud}  {tx},{ty}");
            if coords.chars().count() <= room {
                hud = coords;
            }
        }
        let hud = fit_words(&hud, room);
        f.text(2, 1, &hud, [255, 255, 255]);
        f.fill_rect(
            tx0.saturating_sub(4),
            0,
            sx.saturating_sub(tx0) + 4,
            9,
            [0, 0, 0],
        );
        f.text(tx0, 1, tod, tod_colour);
        f.fill_rect(sx.saturating_sub(4), 0, f.w - sx + 4, 9, [0, 0, 0]);
        f.text(sx, 1, &status, [255, 220, 120]);
        draw_candle(
            f,
            f.w - 10,
            18,
            self.combat.candle_burned(),
            self.play_ticks,
        );
        let rows = self.menu.top().map(|s| s.items.len());
        self.menu.above = self.draw_dialogue(f, rows);
        if let Some((m, _)) = &self.state.message {
            // Long messages (the inventory, story news) wrap upwards, up
            // to half the screen.
            let lines = play::wrap(m, (f.w.saturating_sub(4) / 8).max(10));
            let cap = (f.h / 2 / 10).max(4);
            let lines = &lines[..lines.len().min(cap)];
            let top = f.h.saturating_sub(10 * lines.len());
            f.fill_rect(
                0,
                top.saturating_sub(1),
                f.w,
                10 * lines.len() + 1,
                [0, 0, 0],
            );
            for (k, l) in lines.iter().enumerate() {
                f.text(2, top + 10 * k, l, [255, 230, 150]);
            }
        }
    }

    /// Whether the command menu is open on the `TOL.PIC` icon bar.
    fn icon_bar_command_open(&self) -> bool {
        self.icon_bar_menu()
            && self
                .menu
                .top()
                .is_some_and(|t| t.page == menu::Page::Command)
    }

    /// Top-left of the play window inside the frame, for menus drawn
    /// there: the `TOL.PIC` opening in the Amiga frame, else the whole
    /// frame (menus outside the frame are drawn on the full picture).
    fn menu_origin(&self) -> (i64, i64) {
        let (fw, fh) = self.frame_size();
        let framed = self.settings.amiga_frame
            && self.settings.view == settings::View::Classic
            && (fw, fh) == (320, 200)
            && self.world.screen_frame.is_some();
        if framed && !self.title && self.intro.is_none() {
            (Self::FRAME_VIEW.0 as i64, Self::FRAME_VIEW.1 as i64)
        } else {
            (0, 0)
        }
    }

    /// Mouse moved to logical frame point (`x`, `y`): hover selects.
    pub(crate) fn mouse_hover(&mut self, x: i64, y: i64) {
        if self.map.is_some() || self.rebinding.is_some() {
            return;
        }
        if self.icon_bar_command_open() {
            if let Some(i) = mouse::icon_bar_at(x, y, &Self::FRAME_ICONS) {
                if let Some(t) = self.menu.stack.last_mut() {
                    if t.items.get(i).is_some_and(|it| it.enabled) {
                        t.sel = i;
                    }
                }
            }
            return;
        }
        if !self.menu.is_open() {
            return;
        }
        let (ox, oy) = self.menu_origin();
        if let Some(i) = self.menu.row_at(x - ox, y - oy) {
            if let Some(t) = self.menu.stack.last_mut() {
                if t.items[i].enabled {
                    t.sel = i;
                }
            }
        }
    }

    /// Left click at logical frame point (`x`, `y`).
    pub(crate) fn mouse_click(&mut self, x: i64, y: i64) {
        if self.rebinding.is_some() {
            return;
        }
        if self.map.is_some() {
            self.map_click(x, y);
            return;
        }
        if self.ending.is_some() {
            self.ending_next();
            return;
        }
        if self.icon_bar_command_open() {
            if let Some(i) = mouse::icon_bar_at(x, y, &Self::FRAME_ICONS) {
                self.mouse_hover(x, y);
                if self.menu.top().is_some_and(|t| t.sel == i) {
                    self.menu_nav(Nav::Confirm);
                }
            } else {
                self.menu_nav(Nav::Back);
            }
            return;
        }
        if self.intro.is_some() {
            self.menu_nav(Nav::Confirm);
            return;
        }
        if !self.menu.is_open() {
            return;
        }
        let (ox, oy) = self.menu_origin();
        let (mx, my) = (x - ox, y - oy);
        if let Some(i) = self.menu.row_at(mx, my) {
            let enabled = self.menu.top().is_some_and(|t| t.items[i].enabled);
            if enabled {
                if let Some(t) = self.menu.stack.last_mut() {
                    t.sel = i;
                }
                self.menu_nav(Nav::Confirm);
            }
        } else if !self.menu.in_box(mx, my) {
            self.menu_nav(Nav::Back);
        }
    }

    /// Right click: back out of menus, close the map.
    pub(crate) fn mouse_right(&mut self) {
        if self.rebinding.is_some() {
            return;
        }
        if self.map.is_some() {
            self.map = None;
            return;
        }
        if self.intro.is_some() || self.menu.is_open() {
            self.menu_nav(Nav::Back);
        }
    }

    /// Mouse wheel: scroll menus and the conversation log.
    pub(crate) fn mouse_wheel(&mut self, up: bool) {
        if self.map.is_some() || self.rebinding.is_some() {
            return;
        }
        if self.intro.is_some() || self.menu.is_open() {
            self.menu_nav(if up { Nav::Up } else { Nav::Down });
        }
    }

    /// The eight icons along the bottom of `TOL.PIC`, left to right:
    /// Talk (mouth), Examine (eye), Inventory (bag), Take (hand up),
    /// Drop (hand down), Give (outstretched hand), Use (hand holding an
    /// item) and game options (floppy disk). The Amiga puts its cursor at
    /// x = icon * 36 + 30, y 176; each box is the icon's own pixels plus
    /// a margin, (x0, y0, x1, y1).
    const FRAME_ICONS: [(usize, usize, usize, usize); 8] = [
        (17, 178, 45, 192),
        (54, 176, 82, 192),
        (87, 174, 116, 193),
        (120, 175, 152, 196),
        (155, 175, 189, 196),
        (190, 174, 231, 195),
        (234, 173, 264, 196),
        (272, 173, 296, 197),
    ];

    /// Draws the icon bar's cursor. The Amiga shows only its hand
    /// pointer (`ALLDATA.CRN` sprite cell 0, pointing left), drawn as a
    /// sprite at x = icon * 36 + 30, y = 176 (`$5BE8`, `$6204`), with no
    /// box around the icon; the bottom of the hand runs off the screen.
    /// If the pointer cell is missing, a golden frame marks the icon.
    fn draw_icon_bar_cursor(&self, f: &mut Frame) {
        let Some(top) = self.menu.top() else {
            return;
        };
        if top.sel >= Self::FRAME_ICONS.len() {
            return;
        }
        if let Some(hand) = self.world.menu_pointer.as_ref() {
            let x = (tol_amiga::graphics::MENU_POINTER_X0
                + top.sel * tol_amiga::graphics::MENU_POINTER_STEP) as i64;
            let y = tol_amiga::graphics::MENU_POINTER_Y as i64;
            self.world.draw_sprite(f, hand, x, y, false);
            return;
        }
        let (x0, y0, x1, y1) = Self::FRAME_ICONS[top.sel];
        const GOLD: [u8; 3] = [255, 220, 80];
        const BRIGHT: [u8; 3] = [255, 250, 200];
        for x in x0..=x1 {
            f.put(x, y0, GOLD);
            f.put(x, y1, GOLD);
        }
        for y in y0..=y1 {
            f.put(x0, y, GOLD);
            f.put(x1, y, GOLD);
        }
        // Bright corner marks make the frame read as a cursor.
        for (x, y) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
            f.put(x, y, BRIGHT);
        }
    }

    /// Which page of a paged conversation is showing. Normally the page
    /// follows the dialogue timer, as in the dialogue box. While a menu
    /// holds the world still (a reply, the topics) that timer is frozen,
    /// so the pages turn on `dialogue_hold_ticks` instead, at the same
    /// pace, and repeat; the speech itself stays until the menu closes.
    fn dialogue_page(&self, done: usize, total: u32, pages: usize) -> usize {
        if pages <= 1 {
            return 0;
        }
        if self.world_paused() {
            let same = self.dialogue_hold_for.as_deref()
                == self.state.dialogue.as_ref().map(|(t, _)| t.as_str());
            let held = if same { self.dialogue_hold_ticks } else { 0 };
            let per = (total / pages as u32).max(1);
            return ((held / per) as usize) % pages;
        }
        (done * pages / total.max(1) as usize).min(pages - 1)
    }

    /// The Classic view inside the `TOL.PIC` frame: the health candle
    /// stands on the frame's candle holder at the right (the Amiga draws
    /// it at x 272, y 30, `$8B92`), and the status line and messages are
    /// written on the parchment scroll in dark ink.
    fn draw_frame_hud(&mut self, f: &mut Frame) {
        const INK: [u8; 3] = [68, 40, 24];
        draw_frame_candle(f, self.combat.candle_burned(), self.play_ticks);
        let place = self.status_place();
        let (tod, _) = time_of_day_label(self.combat.hour());
        // The parchment's clear inside is about x 56..=256 (33 glyphs of
        // 6 px) and y 120..=162.
        const ROOM: usize = 33;
        let stats = format!("HP {} G {}", self.combat.health(), self.items.gold);
        let mut status = format!("{place} {tod} {stats}");
        if status.chars().count() > ROOM {
            status = format!("{place} {stats}");
        }
        let status = fit_words(&status, ROOM);
        let width = |s: &str| s.chars().count() * 6;
        f.text(
            156usize.saturating_sub(width(&status) / 2),
            123,
            &status,
            INK,
        );
        if self.icon_bar_command_open() {
            // The chosen icon's command, written on the parchment.
            if let Some(i) = self.menu.top().and_then(|t| t.items.get(t.sel)) {
                let label = fit_words(&i.label, ROOM);
                f.text(156usize.saturating_sub(width(&label) / 2), 140, &label, INK);
            }
            return;
        }
        if let Some((t, left)) = &self.state.dialogue {
            // Conversation (and the arrest message) goes under the status
            // line. The parchment holds three lines there; a longer speech
            // is shown a page at a time while it stays up, as the dialogue
            // box does.
            const ROOM_LINES: usize = 3;
            let lines = play::wrap(t, ROOM);
            let pages = lines.len().div_ceil(ROOM_LINES).max(1);
            let total =
                (t.len() as u32 * play::DIALOGUE_TICKS_PER_CHAR).max(play::DIALOGUE_MIN_TICKS);
            let done = total.saturating_sub(*left) as usize;
            let page = self.dialogue_page(done, total, pages);
            let shown = &lines[page * ROOM_LINES..((page + 1) * ROOM_LINES).min(lines.len())];
            for (k, l) in shown.iter().enumerate() {
                f.text(156usize.saturating_sub(width(l) / 2), 135 + 9 * k, l, INK);
            }
            // No page marker: the status row has no room beside a long
            // place name or a large gold value, and the parchment has no
            // other clear line. The pages turn by themselves.
            return;
        }
        if let Some((m, _)) = &self.state.message {
            let lines = play::wrap(m, ROOM);
            for (k, l) in lines.iter().take(3).enumerate() {
                f.text(156usize.saturating_sub(width(l) / 2), 135 + 9 * k, l, INK);
            }
        }
    }

    /// Marks tiles that are not open ground: red = blocked, yellow =
    /// door, cyan = stairs, magenta = exit marker.
    fn draw_collision(&self, f: &mut Frame, cx: i64, cy: i64) {
        for y in 0..f.h {
            for x in 0..f.w {
                let (wx, wy) = (cx + x as i64, cy + y as i64);
                if (wx + wy) % 4 != 0 {
                    continue;
                }
                let a = self.world.attr_view(
                    wx.div_euclid(8),
                    wy.div_euclid(8),
                    self.state.inside,
                    self.state.dungeon.is_some(),
                );
                let c = match Attr::from_value(a) {
                    Attr::Open => continue,
                    Attr::Blocked => [255, 0, 0],
                    Attr::Door => [255, 255, 0],
                    Attr::StairsUp | Attr::StairsDown => [0, 255, 255],
                    Attr::Exit => [255, 0, 255],
                };
                f.put(x, y, c);
            }
        }
    }
}

/// The outdoor light at an hour of the 16-hour day: a per-channel
/// multiplier in 1/256ths. Day is the unmodified Amiga palette; dusk and
/// dawn blend towards the night tint through the hours around nightfall
/// (hour 13) and daybreak (hour 3). Night is hours 13-15 and 0-2, as
/// [`combat::Combat::night`].
fn daylight(hour: u64, into_hour: f32) -> [u16; 3] {
    const DAY: [f32; 3] = [256.0, 256.0, 256.0];
    // Warm amber/rose twilight.
    const TWILIGHT: [f32; 3] = [214.0, 176.0, 170.0];
    // Cool moonlit blue, dark but readable.
    const NIGHT: [f32; 3] = [112.0, 128.0, 196.0];
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| {
        let mut o = [0u16; 3];
        for k in 0..3 {
            o[k] = (a[k] + (b[k] - a[k]) * t.clamp(0.0, 1.0)).round() as u16;
        }
        o
    };
    let t = into_hour.clamp(0.0, 1.0);
    match hour % 16 {
        3..=10 => mix(DAY, DAY, 0.0),
        11 => mix(DAY, TWILIGHT, t),
        12 => mix(TWILIGHT, NIGHT, t),
        13..=15 | 0 => mix(NIGHT, NIGHT, 0.0),
        1 => mix(NIGHT, TWILIGHT, t),
        _ => mix(TWILIGHT, DAY, t),
    }
}

/// Warm light pools around the fires at `fires` (screen pixels).
/// `dark` is how far the daylight tint is from day (0 = day, about 120
/// at night). Each fire lights a radius of about 28 pixels, fading
/// quadratically, and flickers slightly.
fn glow_fires(f: &mut Frame, fires: &[(i64, i64)], dark: i32, tick: u64) {
    if fires.is_empty() {
        return;
    }
    const R: i64 = 28;
    let flicker = [0, 1, 0, -1, 1, 0][(tick / 6 % 6) as usize];
    let strength = (dark + flicker * 3).clamp(0, 160);
    for y in 0..f.h as i64 {
        for x in 0..f.w as i64 {
            let mut light = 0i32;
            for &(fx, fy) in fires {
                let (dx, dy) = (x - fx, y - fy);
                let d2 = dx * dx + dy * dy;
                if d2 < R * R {
                    let l = ((R * R - d2) * 256 / (R * R)) as i32;
                    light += l * l / 256;
                }
            }
            if light == 0 {
                continue;
            }
            let light = light.min(256) * strength / 256;
            let i = ((y * f.w as i64 + x) * 3) as usize;
            // Undo part of the night tint and add warmth.
            let boost = [light * 3 / 4, light * 2 / 5, light / 8];
            for k in 0..3 {
                let v = f.px[i + k] as i32;
                f.px[i + k] = (v + (255 - v) * boost[k] / 256).min(255) as u8;
            }
        }
    }
}

/// Optional CRT look on a presented frame. `unit` is how many output
/// pixels one game pixel row takes (at least 1): the last output row of
/// every game pixel row is darkened for scanlines. `crt` also adds a
/// slight warmth and a soft vignette towards the corners.
fn apply_crt(f: &mut Frame, mode: settings::Crt, unit: usize) {
    if mode == settings::Crt::Off || f.w == 0 || f.h == 0 {
        return;
    }
    let unit = unit.max(1);
    let full = mode == settings::Crt::Crt;
    let (w, h) = (f.w as i64, f.h as i64);
    for y in 0..f.h {
        let scan = unit >= 2 && y % unit == unit - 1 || unit == 1 && y % 2 == 1;
        for x in 0..f.w {
            let i = (y * f.w + x) * 3;
            let mut c = [f.px[i] as i32, f.px[i + 1] as i32, f.px[i + 2] as i32];
            if full {
                // Slight warmth: a touch more red, a touch less blue.
                c[0] = c[0] * 262 / 256;
                c[2] = c[2] * 244 / 256;
                // Vignette: darken towards the corners, up to ~30%.
                let dx = (x as i64 * 2 - w) * 256 / w.max(1);
                let dy = (y as i64 * 2 - h) * 256 / h.max(1);
                let d2 = (dx * dx + dy * dy) as i32;
                let v = (d2 - 40000).max(0) * 80 / 90000;
                for ch in &mut c {
                    *ch = *ch * (256 - v.min(80)) / 256;
                }
            }
            if scan {
                for ch in &mut c {
                    *ch = *ch * (if full { 150 } else { 170 }) / 256;
                }
            }
            for k in 0..3 {
                f.px[i + k] = c[k].clamp(0, 255) as u8;
            }
        }
    }
}

/// Applies [`daylight`] to every pixel of the world view.
fn tint_daylight(f: &mut Frame, tint: [u16; 3]) {
    if tint == [256, 256, 256] {
        return;
    }
    for (i, p) in f.px.iter_mut().enumerate() {
        *p = ((*p as u32 * tint[i % 3] as u32 + 128) / 256).min(255) as u8;
    }
}

/// The time-of-day label on the status bar and its colour, following the
/// game's own announcements ("It is morning." from hour 3, "It is
/// midday." from hour 7, "Night has fallen." from hour 13).
fn time_of_day_label(hour: u64) -> (&'static str, [u8; 3]) {
    const GOLD: [u8; 3] = [255, 220, 120];
    const AMBER: [u8; 3] = [255, 170, 90];
    const MOON: [u8; 3] = [150, 180, 255];
    match hour % 16 {
        2 => ("Dawn", AMBER),
        3..=6 => ("Morning", GOLD),
        7..=11 => ("Midday", GOLD),
        12 => ("Dusk", AMBER),
        _ => ("Night", MOON),
    }
}

/// Which CHARACT sprite cell to show for a facing and walk counter, and
/// whether to mirror it. Each CHARACT file has 20 cells: four-frame walk
/// cycles facing down (0-3), up (4-7), right (8-11) and left (12-15), then
/// four attack poses (16-19). Read off the sprite sheet, not from code.
fn sprite_cell(f: Facing, walk: u32) -> (usize, bool) {
    let step = (walk / game::WALK_FRAME_PX) as usize % 4;
    match f {
        Facing::Down => (step, false),
        Facing::Up => (4 + step, false),
        Facing::Right => (8 + step, false),
        Facing::Left => (12 + step, false),
    }
}

/// The attack pose for a facing: cells 16-19 (down, up, right, left,
/// the same order as the walk cycles; read off the sprite sheet).
fn attack_cell(f: Facing) -> (usize, bool) {
    match f {
        Facing::Down => (16, false),
        Facing::Up => (17, false),
        Facing::Right => (18, false),
        Facing::Left => (19, false),
    }
}

/// The health candle (`$8B92`): 65 lines tall at full health, burned
/// down by `burned` lines; drawn at half height in the top-right corner
/// centred horizontally at `cx` (saucer spans `cx - 6..=cx + 6`,
/// staying clear of the quest compass at `w - 28` and below the 9 px
/// status bar when `top >= 18`).
fn draw_candle(f: &mut Frame, cx: usize, top: usize, burned: i32, tick: u64) {
    draw_candle_with_holder(f, cx, top + 33, burned, tick, true);
}

/// The health candle in the `TOL.PIC` frame: the Amiga draws its candle
/// (`$8B92`) in the 48-pixel-wide strip at x 272, y 30..=94, standing in
/// the brass wall sconce whose bowl rim is the line y 94 (bowl x
/// 273..=309, centre x 291). The candle's bottom stays on that rim at
/// every health level, so the wax burns down towards the sconce; the
/// picture's own brass bowl replaces the drawn saucer.
fn draw_frame_candle(f: &mut Frame, burned: i32, tick: u64) {
    const SCONCE_RIM_Y: usize = 94;
    const SCONCE_CX: usize = 291;
    draw_candle_with_holder(f, SCONCE_CX, SCONCE_RIM_Y, burned, tick, false);
}

/// Draws the candle with the row just below its wax at `base_y`,
/// centred horizontally at `cx`; `holder` adds the brass collar and
/// saucer under it.
fn draw_candle_with_holder(
    f: &mut Frame,
    cx: usize,
    base_y: usize,
    burned: i32,
    tick: u64,
    holder: bool,
) {
    let full = 33usize;
    if cx < 6 || cx + 6 >= f.w || base_y + 5 > f.h {
        return;
    }
    let dead = burned >= 65;
    let low = !dead && burned >= 50;
    let h = if dead {
        2
    } else {
        full.saturating_sub((burned.max(0) as usize).div_ceil(2))
            .max(3)
    };
    let y0 = base_y - h;
    let outline = [28, 22, 18];

    let put_rel = |f: &mut Frame, dx: i64, y: i64, c: [u8; 3]| {
        let px = cx as i64 + dx;
        if px >= 0 && y >= 0 {
            f.put(px as usize, y as usize, c);
        }
    };
    let blend_rel = |f: &mut Frame, dx: i64, y: i64, c: [u8; 3], a: u8| {
        let px = cx as i64 + dx;
        if px >= 0 && y >= 0 {
            f.blend_put(px as usize, y as usize, c, a);
        }
    };

    // 1. Subtle dark outline around wax shaft for contrast on any terrain.
    for y in y0..base_y {
        put_rel(f, -4, y as i64, outline);
        put_rel(f, 4, y as i64, outline);
    }

    // 2. Cylindrical 3D-shaded ivory wax body (dx in -3..=3).
    const WAX_COLS: [[u8; 3]; 7] = [
        [214, 198, 166], // -3 left rim
        [248, 238, 212], // -2 specular highlight
        [238, 224, 190], // -1 warm ivory
        [230, 214, 178], //  0 centre
        [206, 188, 150], // +1 mid-shadow
        [176, 156, 120], // +2 core shadow
        [138, 118, 90],  // +3 right dark edge
    ];
    for row in 0..h {
        let y = (y0 + row) as i64;
        // Warm subsurface glow in the top 5 rows when the candle is lit.
        let glow = if !dead && row < 5 {
            let strength = if low { 3 } else { 5 };
            ((5 - row) * strength * 12) as u16
        } else {
            0
        };
        for (i, base) in WAX_COLS.iter().enumerate() {
            let dx = i as i64 - 3;
            let mut c = *base;
            if row == 0 {
                // Dished melted pool in the middle, bright lip at edges.
                c = match dx {
                    -1..=1 => {
                        if dead {
                            [165, 152, 128]
                        } else {
                            [224, 186, 116]
                        }
                    }
                    -3 | -2 => [250, 242, 218],
                    _ => [218, 202, 168],
                };
            } else if glow > 0 {
                let g = glow.min(180);
                let inv = 255 - g;
                c = [
                    ((c[0] as u16 * inv + 255 * g) / 255) as u8,
                    ((c[1] as u16 * inv + 190 * g) / 255) as u8,
                    ((c[2] as u16 * inv + 85 * g) / 255) as u8,
                ];
            }
            put_rel(f, dx, y, c);
        }
    }

    // 3. Melted wax drips down the side of the candle.
    if h >= 5 {
        let drip_left = (h - 2).min(5);
        for d in 1..=drip_left {
            put_rel(f, -2, (y0 + d) as i64, [252, 244, 222]);
        }
        if y0 + drip_left + 1 < base_y {
            put_rel(f, -2, (y0 + drip_left + 1) as i64, [186, 166, 132]);
        }
        let drip_right = (h - 2).min(7);
        for d in 1..=drip_right {
            let c = if d == drip_right {
                [244, 232, 204]
            } else {
                [226, 210, 178]
            };
            put_rel(f, 1, (y0 + d) as i64, c);
        }
        if y0 + drip_right + 1 < base_y {
            put_rel(f, 1, (y0 + drip_right + 1) as i64, [164, 144, 110]);
        }
        let drip_edge = (h - 2).min(3);
        for d in 1..=drip_edge {
            put_rel(f, 3, (y0 + d) as i64, [196, 178, 146]);
        }
    }

    // 4. Antique brass / bronze candle holder and saucer base.
    if holder {
        // Collar catching melted wax at base_y
        for dx in -4..=4i64 {
            let c = match dx {
                -4 => [118, 86, 40],
                -3 | -2 => [206, 168, 86],
                -1 | 0 => [168, 130, 60],
                1 | 2 => [132, 98, 44],
                _ => [96, 70, 32],
            };
            put_rel(f, dx, base_y as i64, c);
        }
        put_rel(f, -5, base_y as i64, outline);
        put_rel(f, 5, base_y as i64, outline);

        // Saucer rim (base_y + 1), body (base_y + 2), taper (base_y + 3), foot (base_y + 4)
        for dx in -6..=6i64 {
            let rim = match dx {
                -6 => [146, 112, 54],
                -5..=-2 => [232, 198, 112],
                -1..=1 => [198, 160, 78],
                2..=4 => [156, 118, 54],
                _ => [116, 86, 40],
            };
            put_rel(f, dx, (base_y + 1) as i64, rim);
            let body = match dx {
                -6 => [92, 68, 32],
                -5..=-2 => [208, 170, 88],
                -1..=1 => [162, 124, 56],
                2..=4 => [124, 92, 42],
                _ => [84, 60, 28],
            };
            put_rel(f, dx, (base_y + 2) as i64, body);
        }
        for dx in -5..=5i64 {
            let c = if dx <= -1 {
                [118, 86, 40]
            } else {
                [82, 58, 28]
            };
            put_rel(f, dx, (base_y + 3) as i64, c);
        }
        for dx in -4..=4i64 {
            put_rel(f, dx, (base_y + 4) as i64, [42, 30, 18]);
        }
    }

    // 5. Wick, animated flame with warm halo, or dying smoke when burned out.
    let wick_y = y0 as i64 - 1;
    if dead {
        put_rel(f, 0, wick_y, [42, 34, 30]);
        put_rel(f, 0, wick_y - 1, [145, 55, 25]); // faint cooling ember
        let sway = match (tick / 10) % 4 {
            0 => 0i64,
            1 => 1,
            2 => 0,
            _ => -1,
        };
        let smoke = [
            (sway, wick_y - 2, 130u8),
            (sway, wick_y - 3, 105),
            (-sway, wick_y - 4, 80),
            (-sway + 1, wick_y - 5, 55),
        ];
        for (dx, sy, a) in smoke {
            blend_rel(f, dx, sy, [175, 175, 188], a);
        }
        return;
    }

    // Darkened wick with glowing tip
    put_rel(f, 0, wick_y, [52, 40, 32]);
    put_rel(f, 0, wick_y - 1, [195, 92, 30]);

    let sway: i64 = match (tick / 6) % 4 {
        0 => 0,
        1 => 1,
        2 => 0,
        _ => -1,
    };
    let flicker = ((tick / 9) % 2) as i64;
    let flame_base = wick_y - 2;

    // Soft warm glow halo around the flame
    let halo_r: i64 = if low { 3 } else { 5 };
    let halo_cy = flame_base - if low { 1 } else { 2 };
    for dy in -halo_r..=halo_r {
        for dx in -halo_r..=halo_r {
            let d2 = dx * dx + dy * dy;
            if d2 <= halo_r * halo_r {
                let a = ((halo_r * halo_r - d2) * if low { 5 } else { 3 }) as u8;
                blend_rel(f, dx, halo_cy + dy, [255, 170, 55], a.min(72));
            }
        }
    }

    if low {
        // Low health: small, nervous flickering flame
        put_rel(f, -1, flame_base, [235, 120, 28]);
        put_rel(f, 0, flame_base, [255, 245, 180]);
        put_rel(f, 1, flame_base, [235, 120, 28]);
        put_rel(f, 0, flame_base - 1, [255, 210, 60]);
        put_rel(f, sway, flame_base - 2, [255, 145, 30]);
        if flicker == 0 {
            put_rel(f, sway, flame_base - 3, [235, 105, 22]);
        }
    } else {
        // Healthy layered teardrop flame: orange outer, yellow body, white-hot core
        // Row 0 (bottom belly, width 3)
        put_rel(f, -1, flame_base, [240, 125, 28]);
        put_rel(f, 0, flame_base, [255, 248, 200]);
        put_rel(f, 1, flame_base, [240, 125, 28]);
        // Row 1 (widest belly, width 5)
        put_rel(f, -2, flame_base - 1, [228, 105, 22]);
        put_rel(f, -1, flame_base - 1, [255, 195, 48]);
        put_rel(f, 0, flame_base - 1, [255, 254, 232]);
        put_rel(f, 1, flame_base - 1, [255, 195, 48]);
        put_rel(f, 2, flame_base - 1, [228, 105, 22]);
        // Row 2 (mid flame, width 3)
        put_rel(f, -1, flame_base - 2, [255, 175, 40]);
        put_rel(f, 0, flame_base - 2, [255, 244, 165]);
        put_rel(f, 1, flame_base - 2, [255, 175, 40]);
        // Row 3 (upper taper, width 3 shifted slightly toward sway)
        put_rel(f, -1 + (sway > 0) as i64, flame_base - 3, [245, 145, 32]);
        put_rel(f, 0, flame_base - 3, [255, 215, 72]);
        put_rel(f, 1 - (sway < 0) as i64, flame_base - 3, [245, 145, 32]);
        // Row 4 (tip)
        put_rel(f, sway, flame_base - 4, [255, 165, 36]);
        if flicker == 0 {
            put_rel(f, sway, flame_base - 5, [235, 115, 24]);
        }
    }
}

impl Game {
    /// The monster missile: the Amiga draws it as an item icon
    /// (`$198C` writes the icon into item slot 24, see
    /// [`combat::missile_icon`]). The small blade is only a fallback
    /// when the item icons are missing.
    fn draw_missile(&self, f: &mut Frame, m: combat::Missile, cx: i64, cy: i64) {
        let icon = combat::missile_icon(m.from_type, m.dir);
        if self
            .world
            .icons
            .get(icon)
            .is_some_and(|ic| ic.iter().any(Option::is_some))
        {
            self.world
                .draw_icon(f, icon, m.x * game::TILE_PX - cx, m.y * game::TILE_PX - cy);
            return;
        }
        draw_missile_fallback(f, m, cx, cy);
    }
}

/// Fallback monster missile: a small blade, used only when the item
/// icons could not be read.
fn draw_missile_fallback(f: &mut Frame, m: combat::Missile, cx: i64, cy: i64) {
    let x = m.x * game::TILE_PX + 4 - cx;
    let y = m.y * game::TILE_PX + 4 - cy;
    let (dx, dy) = match m.dir {
        combat::Dir::Left | combat::Dir::Right => (1, 0),
        _ => (0, 1),
    };
    // Dark outline, then a light 2-pixel-wide blade with a brown hilt.
    let mut put = |px: i64, py: i64, c: [u8; 3]| {
        if px >= 0 && py >= 0 && (px as usize) < f.w && (py as usize) < f.h {
            f.put(px as usize, py as usize, c);
        }
    };
    let (nx, ny) = (dy, dx);
    for k in -5i64..=5 {
        for w in -1i64..=2 {
            put(x + k * dx + w * nx, y + k * dy + w * ny, [20, 20, 30]);
        }
    }
    for k in -4i64..=4 {
        for w in 0i64..=1 {
            let c = if k.abs() >= 3 {
                [150, 100, 50]
            } else {
                [240, 240, 250]
            };
            put(x + k * dx + w * nx, y + k * dy + w * ny, c);
        }
    }
}

fn message_frame(lines: &[String]) -> Frame {
    let mut f = Frame::new(game::VIEW_W * 2, game::VIEW_H * 2);
    f.text(8, 8, "Times of Lore remake - tol", [255, 220, 120]);
    for (i, l) in lines.iter().enumerate() {
        f.text(8, 24 + i * 10, l, [220, 220, 220]);
    }
    f.text(
        8,
        f.h - 14,
        "Press Esc (or Start on a controller) to quit.",
        [160, 160, 160],
    );
    f
}

fn print_info(l: &Loaded) {
    let show = |p: &Option<PathBuf>| {
        p.as_ref()
            .map_or("not found".into(), |p| p.display().to_string())
    };
    println!("tol {}", env!("CARGO_PKG_VERSION"));
    println!("Amiga files: {}", show(&l.amiga_path));
    if let Some(w) = &l.world {
        let (aw, ah) = w.size();
        println!(
            "World:       {aw}x{ah} px, {} player sprite sets",
            w.players.len()
        );
    }
    for m in &l.messages {
        if !m.is_empty() {
            println!("{m}");
        }
    }
}

/// `tol tolview ARGS...` runs the asset viewer installed beside `tol`
/// (how the AppImage, which starts `tol`, gives access to `tolview`).
fn run_tolview(args: &[String]) -> ExitCode {
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("tolview")));
    let Some(exe) = exe.filter(|p| p.is_file()) else {
        eprintln!("tol: tolview is not installed next to tol");
        return ExitCode::from(1);
    };
    match std::process::Command::new(&exe).args(args).status() {
        Ok(s) => ExitCode::from(s.code().unwrap_or(1).clamp(0, 255) as u8),
        Err(e) => {
            eprintln!("tol: {}: {e}", exe.display());
            ExitCode::from(1)
        }
    }
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.first().map(String::as_str) == Some("tolview") {
        return run_tolview(&argv[1..]);
    }
    let args = match parse_args(&argv) {
        Ok(Some(a)) => a,
        Ok(None) => return ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("tol: {e}\nTry --help.");
            return ExitCode::from(2);
        }
    };
    portable::init(args.portable);
    let settings_path = args.config.clone().or_else(settings::default_path);
    let mut settings = match &settings_path {
        Some(p) => {
            let (s, warnings) = settings::load(p);
            for w in warnings {
                eprintln!("tol: {w}");
            }
            s
        }
        None => Settings::default(),
    };
    if args.classic {
        settings = settings.with_classic_rules();
    }
    for (k, v) in &args.sets {
        if let Err(e) = settings.set(k, v) {
            eprintln!("tol: --set {k}: {e}");
            return ExitCode::from(2);
        }
    }
    if let Some(s) = args.scale {
        settings.scale = s;
    }
    if args.print_settings {
        match &settings_path {
            Some(p) => println!("# {}", p.display()),
            None => println!("# (no settings folder: $HOME is not set)"),
        }
        print!("{}", settings.to_ini());
        println!(
            "\n# In effect for this difficulty: {:?}",
            settings.difficulty.rules()
        );
        return ExitCode::SUCCESS;
    }
    let loaded = load(&args);
    if args.info {
        print_info(&loaded);
        return if loaded.world.is_some() {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(2)
        };
    }
    let Loaded {
        world,
        messages,
        amiga_path: loaded_amiga,
    } = loaded;
    if let Some(out) = &args.dump_sprites {
        return match &world {
            Some(w) => match dump_sprites(w, out) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("tol: {e}");
                    ExitCode::from(1)
                }
            },
            None => ExitCode::from(2),
        };
    }
    if args.buildings {
        return match &world {
            Some(w) => {
                list_buildings(w);
                ExitCode::SUCCESS
            }
            None => ExitCode::from(2),
        };
    }
    let mut game = world.map(|w| Game::new(w, &args, settings.clone()));
    if let Some(g) = &mut game {
        g.load_map_art(loaded_amiga.as_deref());
    }
    if let Some(out) = &args.screenshot {
        let frame = match &mut game {
            Some(g) => {
                for _ in 0..args.frames {
                    g.tick(args.walk);
                }
                for &(input, n) in &args.route {
                    for _ in 0..n {
                        g.tick(input);
                    }
                }
                if let Some(t) = &args.travel {
                    g.travel_to(t);
                }
                for a in &args.actions {
                    g.run_action(a);
                }
                match args.save_to {
                    Some(Slot::Inn) => g.lodge(),
                    Some(slot) => g.save_to(slot),
                    None => {}
                }
                if let Some(n) = &args.pad {
                    g.device = pad::Device::Pad(pad::Family::from_name(n));
                    g.pad_name = Some(n.clone());
                }
                if let Some(n) = args.intro {
                    g.show_title();
                    g.start_intro();
                    g.intro_page(n);
                }
                if let Some(p) = args.menu {
                    if p == Page::Title {
                        g.show_title();
                    } else if p == Page::NewGame {
                        g.show_title();
                        g.open_menu(p);
                    } else if matches!(p, Page::Pause | Page::Command) {
                        g.open_menu(p);
                    } else if p == Page::Gamepad {
                        g.open_menu(Page::Pause);
                        g.open_menu(Page::Settings);
                        g.open_menu(p);
                    } else {
                        g.open_menu(Page::Pause);
                        g.open_menu(p);
                    }
                }
                // sel:N moves the menu cursor after the menu is open.
                for a in args.actions.iter().filter(|a| a.starts_with("sel:")) {
                    g.run_action(a);
                }
                let (w, h) = g.frame_size();
                let mut f = Frame::new(w, h);
                g.draw(&mut f);
                f
            }
            None => message_frame(&messages),
        };
        let scale = args.scale.unwrap_or(1) as usize;
        let mut shot = scaled_filtered(&frame, scale, settings.anti_aliasing);
        apply_crt(&mut shot, settings.crt, scale.max(1));
        if let Err(e) = shot.save_png(out) {
            eprintln!("tol: {e}");
            return ExitCode::from(1);
        }
        println!("wrote {}", out.display());
        return if game.is_some() {
            ExitCode::SUCCESS
        } else {
            for m in &messages {
                eprintln!("{m}");
            }
            ExitCode::from(2)
        };
    }
    for m in &messages {
        eprintln!("{m}");
    }
    let tunes = game
        .as_ref()
        .map(|g| g.world.tunes.clone())
        .unwrap_or_default();
    let music = audio::Jukebox::new(
        tunes,
        audio::MusicSettings {
            enabled: settings.music,
            volume: settings.music_volume,
        },
    );
    if let Some(g) = &mut game {
        if !args.skips_title() {
            g.show_title();
        }
        if let Some(n) = args.intro {
            g.show_title();
            g.start_intro();
            g.intro_page(n);
        }
    }
    match run_window(game, &messages, &settings, music, args.song) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("tol: {e}");
            ExitCode::from(1)
        }
    }
}

/// Prints each placement with its size and the door tiles of its outside
/// view (tile coordinates; `--pos` takes pixels = tiles * 8 + 4).
fn list_buildings(w: &Overworld) {
    println!("slot piece  x    y    w   h  layers entry lock  doors");
    for (i, p) in w.placements.list.iter().enumerate() {
        let (pw, ph) = w.placement_size(i);
        let mut doors = Vec::new();
        for ty in p.y..p.y + ph {
            for tx in p.x..p.x + pw {
                if Attr::from_value(w.attr(tx as i64, ty as i64, None)) == Attr::Door {
                    doors.push(format!("{tx},{ty}"));
                }
            }
        }
        let lock = w.placements.lock_item[p.piece].map_or("-".to_string(), |v| format!("{v:#04x}"));
        println!(
            "{:4} {:5} {:4} {:4} {:3} {:3} {:6} {:5} {:5} {}",
            p.slot,
            p.piece,
            p.x,
            p.y,
            pw,
            ph,
            w.layers(i),
            w.placements.entry_layer[p.piece],
            lock,
            doors.join(" ")
        );
    }
}

fn scaled(f: &Frame, s: usize) -> Frame {
    if s <= 1 {
        return f.clone();
    }
    let mut o = Frame::new(f.w * s, f.h * s);
    for y in 0..o.h {
        for x in 0..o.w {
            let i = ((y / s) * f.w + x / s) * 3;
            o.put(x, y, [f.px[i], f.px[i + 1], f.px[i + 2]]);
        }
    }
    o
}

fn scaled_bilinear(f: &Frame, out_w: usize, out_h: usize) -> Frame {
    let mut o = Frame::new(out_w, out_h);
    if f.w == 0 || f.h == 0 || out_w == 0 || out_h == 0 {
        return o;
    }
    for y in 0..out_h {
        let sy = ((y as f64 + 0.5) * f.h as f64 / out_h as f64 - 0.5).clamp(0.0, (f.h - 1) as f64);
        let y0 = sy.floor() as usize;
        let y1 = (y0 + 1).min(f.h - 1);
        let fy = sy - y0 as f64;
        for x in 0..out_w {
            let sx =
                ((x as f64 + 0.5) * f.w as f64 / out_w as f64 - 0.5).clamp(0.0, (f.w - 1) as f64);
            let x0 = sx.floor() as usize;
            let x1 = (x0 + 1).min(f.w - 1);
            let fx = sx - x0 as f64;
            let i00 = (y0 * f.w + x0) * 3;
            let i10 = (y0 * f.w + x1) * 3;
            let i01 = (y1 * f.w + x0) * 3;
            let i11 = (y1 * f.w + x1) * 3;
            let mut rgb = [0u8; 3];
            for k in 0..3 {
                let top = f.px[i00 + k] as f64 * (1.0 - fx) + f.px[i10 + k] as f64 * fx;
                let bot = f.px[i01 + k] as f64 * (1.0 - fx) + f.px[i11 + k] as f64 * fx;
                rgb[k] = (top * (1.0 - fy) + bot * fy).round().clamp(0.0, 255.0) as u8;
            }
            o.put(x, y, rgb);
        }
    }
    o
}

fn scaled_filtered(f: &Frame, s: usize, aa: settings::AntiAliasing) -> Frame {
    if s <= 1 {
        return f.clone();
    }
    match aa {
        settings::AntiAliasing::Off => scaled(f, s),
        settings::AntiAliasing::Smooth => scaled_bilinear(f, f.w * s, f.h * s),
        settings::AntiAliasing::Sharp => {
            let pre = scaled(f, 2);
            scaled_bilinear(&pre, f.w * s, f.h * s)
        }
    }
}

fn dump_sprites(w: &Overworld, out: &Path) -> Result<(), String> {
    let n = w.players.iter().map(|c| c.len()).max().unwrap_or(0);
    let mut f = Frame::new(n.max(1) * 36, w.players.len().max(1) * 44);
    for (r, cells) in w.players.iter().enumerate() {
        for (i, s) in cells.iter().enumerate() {
            f.fill_rect(i * 36, r * 44, 34, 34, [40, 90, 40]);
            w.draw_sprite(&mut f, s, (i * 36 + 1) as i64, (r * 44 + 1) as i64, false);
            f.text(i * 36 + 2, r * 44 + 35, &i.to_string(), [255, 255, 255]);
        }
    }
    f.save_png(out)
}

/// Keyboard state plus the first game controller, merged into one input.
#[derive(Default)]
struct Controls {
    left: bool,
    right: bool,
    up: bool,
    down: bool,
    /// The D-pad of the controller in use.
    pad: Input,
    /// Its left stick.
    stick: (i16, i16),
    /// Stick dead zone, percent.
    deadzone: u8,
}

impl Controls {
    /// Keyboard, D-pad and stick together: the stick in eight directions
    /// outside its dead zone (`pad::stick_dir`), like the Amiga joystick.
    fn input(&self) -> Input {
        let st = pad::stick_dir(self.stick.0, self.stick.1, self.deadzone);
        let axis = |neg: bool, pos: bool, pad: i32, stick: i32| {
            let k = i32::from(pos) - i32::from(neg);
            (k + pad + stick).signum()
        };
        Input {
            dx: axis(self.left, self.right, self.pad.dx, st.dx),
            dy: axis(self.up, self.down, self.pad.dy, st.dy),
        }
    }

    /// Lets go of everything the controller was holding (unplugged, or
    /// another controller took over).
    fn release_pad(&mut self) {
        self.pad = Input::default();
        self.stick = (0, 0);
    }

    /// The menu direction held on the controller (D-pad first).
    fn pad_nav(&self) -> Option<Nav> {
        match (self.pad.dx, self.pad.dy) {
            (_, -1) => Some(Nav::Up),
            (_, 1) => Some(Nav::Down),
            (-1, _) => Some(Nav::Left),
            (1, _) => Some(Nav::Right),
            _ => pad::stick_nav(self.stick.0, self.stick.1, self.deadzone),
        }
    }
}

/// SDL hints for controllers, set before SDL starts (a hint given in the
/// environment wins): HIDAPI drivers for PlayStation, Switch Pro, Xbox
/// and Steam Deck pads (rumble and the right names), rumble on Bluetooth
/// PlayStation pads, and pad events while the window is not focused.
fn controller_hints() {
    for (h, v) in [
        ("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1"),
        ("SDL_JOYSTICK_HIDAPI", "1"),
        ("SDL_JOYSTICK_HIDAPI_PS4", "1"),
        ("SDL_JOYSTICK_HIDAPI_PS5", "1"),
        ("SDL_JOYSTICK_HIDAPI_PS4_RUMBLE", "1"),
        ("SDL_JOYSTICK_HIDAPI_PS5_RUMBLE", "1"),
        ("SDL_JOYSTICK_HIDAPI_SWITCH", "1"),
        ("SDL_JOYSTICK_HIDAPI_XBOX", "1"),
        ("SDL_JOYSTICK_HIDAPI_STEAMDECK", "1"),
    ] {
        if std::env::var_os(h).is_none() {
            sdl2::hint::set(h, v);
        }
    }
}

/// Where controller mappings are read from, in order (later files win
/// for the same controller): the community `gamecontrollerdb.txt`
/// shipped beside the program (the AppImage has it in
/// `usr/share/times-of-lore-remake/`), then the player's own
/// `~/.config/times-of-lore-remake/gamecontrollerdb.txt`, then
/// `$SDL_GAMECONTROLLERCONFIG_FILE`.
fn mapping_files() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
    {
        v.push(dir.join("../share/times-of-lore-remake/gamecontrollerdb.txt"));
        v.push(dir.join("gamecontrollerdb.txt"));
    }
    if let Some(d) = settings::config_dir() {
        v.push(d.join("gamecontrollerdb.txt"));
    }
    if let Some(f) = std::env::var_os("SDL_GAMECONTROLLERCONFIG_FILE") {
        v.push(PathBuf::from(f));
    }
    v
}

/// The open controllers; the one used last drives the game.
struct Pads {
    sys: Option<sdl2::GameControllerSubsystem>,
    open: Vec<sdl2::controller::GameController>,
    active: Option<u32>,
    /// Triggers past half travel (they act as buttons).
    triggers: [bool; 2],
    repeat: pad::Repeat,
}

impl Pads {
    fn new(sdl: &sdl2::Sdl) -> Pads {
        let sys = sdl.game_controller().ok();
        if let Some(gc) = &sys {
            let mut n = 0;
            for f in mapping_files().iter().filter(|f| f.is_file()) {
                match gc.load_mappings(f) {
                    Ok(k) => n += k,
                    Err(e) => eprintln!("tol: {}: {e}", f.display()),
                }
            }
            // SDL read $SDL_GAMECONTROLLERCONFIG at start; give it the last
            // word over the files.
            if let Ok(env) = std::env::var("SDL_GAMECONTROLLERCONFIG") {
                for line in env.lines().filter(|l| !l.trim().is_empty()) {
                    let _ = gc.add_mapping(line.trim());
                }
            }
            if n > 0 {
                eprintln!("tol: {n} controller mappings loaded");
            }
        }
        Pads {
            sys,
            open: Vec::new(),
            active: None,
            triggers: [false; 2],
            repeat: pad::Repeat::default(),
        }
    }

    fn get(&self, id: u32) -> Option<&sdl2::controller::GameController> {
        self.open.iter().find(|c| c.instance_id() == id)
    }

    fn name(&self, id: u32) -> Option<String> {
        self.get(id).map(|c| c.name())
    }

    /// A device index was plugged in.
    fn add(&mut self, index: u32) -> Option<String> {
        let c = self.sys.as_ref()?.open(index).ok()?;
        if self.get(c.instance_id()).is_some() {
            return None;
        }
        let name = c.name();
        if self.active.is_none() {
            self.active = Some(c.instance_id());
        }
        self.open.push(c);
        Some(name)
    }

    /// An instance was unplugged; true if it was the one in use.
    fn remove(&mut self, id: u32) -> bool {
        self.open.retain(|c| c.instance_id() != id);
        if self.active == Some(id) {
            self.active = self.open.first().map(|c| c.instance_id());
            self.triggers = [false; 2];
            self.repeat.reset();
            true
        } else {
            false
        }
    }

    /// Input from `id`: it becomes the controller in use. True if it
    /// took over from another one (whose held state must be dropped).
    fn use_pad(&mut self, id: u32) -> bool {
        if self.active == Some(id) {
            return false;
        }
        self.active = Some(id);
        self.triggers = [false; 2];
        self.repeat.reset();
        true
    }

    fn rumble(&mut self, r: pad::Rumble) {
        let Some(id) = self.active else { return };
        if let Some(c) = self.open.iter_mut().find(|c| c.instance_id() == id) {
            // Pads without motors just say no.
            let _ = c.set_rumble(r.low, r.high, r.ms);
        }
    }
}

/// The keyboard bindings from the settings, as SDL keycodes.
struct KeyMap {
    up: Vec<sdl2::keyboard::Keycode>,
    down: Vec<sdl2::keyboard::Keycode>,
    left: Vec<sdl2::keyboard::Keycode>,
    right: Vec<sdl2::keyboard::Keycode>,
    attack: Vec<sdl2::keyboard::Keycode>,
    command: Vec<sdl2::keyboard::Keycode>,
    pause: Vec<sdl2::keyboard::Keycode>,
    quick_save: Vec<sdl2::keyboard::Keycode>,
    quick_load: Vec<sdl2::keyboard::Keycode>,
    map: Vec<sdl2::keyboard::Keycode>,
}

impl KeyMap {
    fn new(k: &settings::Keys) -> (KeyMap, Vec<String>) {
        use sdl2::keyboard::Keycode;
        let mut warnings = Vec::new();
        let mut keys = |name: &str, list: &str| -> Vec<Keycode> {
            let v: Vec<Keycode> = list
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .filter_map(|n| {
                    let k = Keycode::from_name(n);
                    if k.is_none() {
                        warnings.push(format!("settings: key {n:?} for {name} is not a key name"));
                    }
                    k
                })
                .collect();
            v
        };
        let m = KeyMap {
            up: keys("up", &k.up),
            down: keys("down", &k.down),
            left: keys("left", &k.left),
            right: keys("right", &k.right),
            attack: keys("attack", &k.attack),
            command: keys("command", &k.command),
            pause: keys("pause", &k.pause),
            quick_save: keys("quick_save", &k.quick_save),
            quick_load: keys("quick_load", &k.quick_load),
            map: keys("map_key", &k.map),
        };
        (m, warnings)
    }
}

fn run_window(
    mut game: Option<Game>,
    messages: &[String],
    settings: &Settings,
    jukebox: audio::Jukebox,
    forced_song: Option<audio::Song>,
) -> Result<(), String> {
    use sdl2::controller::Axis;
    use sdl2::event::Event;
    use sdl2::keyboard::Keycode;
    use sdl2::pixels::PixelFormatEnum;
    use sdl2::video::FullscreenType;

    controller_hints();
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let mut pads = Pads::new(&sdl);
    let mut rebind_since: Option<std::time::Instant> = None;
    let mut fullscreen = settings.fullscreen;
    let started = std::time::Instant::now();
    let (win_w, win_h) = settings.view.initial_window_size(settings.scale);
    let mut window = video.window("Times of Lore remake", win_w, win_h);
    window.position_centered().resizable();
    if settings.fullscreen {
        window.fullscreen_desktop();
    }
    let window = window.build().map_err(|e| e.to_string())?;
    let mut canvas = window
        .into_canvas()
        .present_vsync()
        .build()
        .map_err(|e| e.to_string())?;
    let tc = canvas.texture_creator();
    let mut events = sdl.event_pump()?;
    let sfx = match &game {
        Some(g) => audio::Sfx::new(&g.world.sounds, settings.sfx_volume),
        None => audio::Sfx::default(),
    };
    let (mut music, audio_msg) = audio::Music::open(&sdl, jukebox, sfx);
    if let Some(m) = audio_msg {
        eprintln!("tol: {m}");
    }
    let msg = message_frame(messages);
    let (keys, warnings) = KeyMap::new(&settings.keys);
    for w in warnings {
        eprintln!("tol: {w}");
    }
    let size = |g: &Option<Game>| match g {
        Some(g) => g.frame_size(),
        None => (msg.w, msg.h),
    };
    let aa_of = |g: &Option<Game>| match g {
        Some(g) => g.settings.anti_aliasing,
        None => settings.anti_aliasing,
    };
    let make_texture = |fw: usize,
                        fh: usize,
                        aa: settings::AntiAliasing|
     -> Result<sdl2::render::Texture<'_>, String> {
        let quality = match aa {
            settings::AntiAliasing::Off => "0",
            settings::AntiAliasing::Sharp | settings::AntiAliasing::Smooth => "1",
        };
        let _ = sdl2::hint::set("SDL_HINT_RENDER_SCALE_QUALITY", quality);
        let mult = if aa == settings::AntiAliasing::Sharp {
            2
        } else {
            1
        };
        tc.create_texture_streaming(
            PixelFormatEnum::RGB24,
            (fw * mult) as u32,
            (fh * mult) as u32,
        )
        .map_err(|e| e.to_string())
    };
    let (mut fw, mut fh) = size(&game);
    let mut active_aa = aa_of(&game);
    let mut frame = Frame::new(fw, fh);
    let mut prescaled = Frame::new(1, 1);
    let mut texture = make_texture(fw, fh, active_aa)?;
    let mut ctl = Controls::default();
    let tick = std::time::Duration::from_secs(1) / game::TICKS_PER_SECOND;
    let mut last = std::time::Instant::now();
    let mut acc = std::time::Duration::ZERO;
    let mut shot = 0;
    'main: loop {
        for ev in events.poll_iter() {
            // Menu navigation shared by keys and buttons.
            let nav = |k: Keycode| -> Option<Nav> {
                if keys.up.contains(&k) {
                    Some(Nav::Up)
                } else if keys.down.contains(&k) {
                    Some(Nav::Down)
                } else if keys.left.contains(&k) {
                    Some(Nav::Left)
                } else if keys.right.contains(&k) {
                    Some(Nav::Right)
                } else if keys.attack.contains(&k) || keys.command.contains(&k) {
                    Some(Nav::Confirm)
                } else if keys.pause.contains(&k) {
                    Some(Nav::Back)
                } else {
                    None
                }
            };
            match ev {
                Event::Quit { .. } => break 'main,
                Event::KeyDown {
                    keycode: Some(k),
                    repeat,
                    ..
                } => {
                    let Some(g) = &mut game else {
                        if k == Keycode::Escape {
                            break 'main;
                        }
                        continue;
                    };
                    g.device = pad::Device::Keyboard;
                    if g.map.is_some() {
                        g.map_key(k, repeat);
                        continue;
                    }
                    if g.rebinding.is_some() {
                        if keys.pause.contains(&k) {
                            g.cancel_rebind();
                        }
                        continue;
                    }
                    if keys.left.contains(&k) {
                        ctl.left = true;
                    }
                    if keys.right.contains(&k) {
                        ctl.right = true;
                    }
                    if keys.up.contains(&k) {
                        ctl.up = true;
                    }
                    if keys.down.contains(&k) {
                        ctl.down = true;
                    }
                    if g.menu.is_open() || g.intro.is_some() {
                        // PageUp/PageDown jump several rows in lists
                        // such as the conversation log.
                        if matches!(k, Keycode::PageUp | Keycode::PageDown) {
                            let n = if k == Keycode::PageUp {
                                Nav::Up
                            } else {
                                Nav::Down
                            };
                            for _ in 0..5 {
                                g.menu_nav(n);
                            }
                            continue;
                        }
                        if let Some(n) = nav(k) {
                            g.menu_nav(n);
                        }
                        continue;
                    }
                    if repeat {
                        continue;
                    }
                    if keys.map.contains(&k) {
                        g.toggle_map();
                    } else if keys.pause.contains(&k) {
                        g.open_menu(Page::Pause);
                    } else if keys.command.contains(&k) {
                        g.open_menu(Page::Command);
                    } else if keys.attack.contains(&k) {
                        g.attack();
                    } else if keys.quick_save.contains(&k) {
                        g.quick_save();
                    } else if keys.quick_load.contains(&k) {
                        g.quick_load();
                    } else {
                        match k {
                            Keycode::Num1 | Keycode::Num2 | Keycode::Num3 => {
                                g.character = match k {
                                    Keycode::Num1 => 0,
                                    Keycode::Num2 => 1,
                                    _ => 2,
                                };
                            }
                            Keycode::C => g.collision = !g.collision,
                            Keycode::F1 => g.show_collision = !g.show_collision,
                            _ => {}
                        }
                    }
                }
                Event::KeyUp {
                    keycode: Some(k), ..
                } => {
                    if keys.left.contains(&k) {
                        ctl.left = false;
                    }
                    if keys.right.contains(&k) {
                        ctl.right = false;
                    }
                    if keys.up.contains(&k) {
                        ctl.up = false;
                    }
                    if keys.down.contains(&k) {
                        ctl.down = false;
                    }
                }
                Event::ControllerDeviceAdded { which, .. } => {
                    if let Some(name) = pads.add(which) {
                        eprintln!("tol: controller connected: {name}");
                        if let Some(g) = &mut game {
                            if g.pad_name.is_none() {
                                g.pad_name = Some(name);
                            }
                        }
                    }
                }
                Event::ControllerDeviceRemoved { which, .. } => {
                    let name = pads.name(which).unwrap_or_default();
                    if pads.remove(which) {
                        eprintln!("tol: controller disconnected: {name}");
                        ctl.release_pad();
                        if let Some(g) = &mut game {
                            g.pad_name = pads.active.and_then(|id| pads.name(id));
                            g.pad_lost();
                        }
                    }
                }
                Event::ControllerButtonDown { which, button, .. }
                | Event::ControllerButtonUp { which, button, .. } => {
                    let down = matches!(ev, Event::ControllerButtonDown { .. });
                    if !down && pads.active != Some(which) {
                        continue;
                    }
                    if pads.use_pad(which) {
                        ctl.release_pad();
                    }
                    let Some(b) = pad::Button::from_name(&button.string()) else {
                        continue;
                    };
                    let v = i32::from(down);
                    match b {
                        pad::Button::DPadLeft => ctl.pad.dx = -v,
                        pad::Button::DPadRight => ctl.pad.dx = v,
                        pad::Button::DPadUp => ctl.pad.dy = -v,
                        pad::Button::DPadDown => ctl.pad.dy = v,
                        _ => {}
                    }
                    let Some(g) = &mut game else {
                        // The "missing files" screen.
                        if down && matches!(b, pad::Button::Start | pad::Button::B) {
                            break 'main;
                        }
                        continue;
                    };
                    if !down {
                        continue;
                    }
                    let name = pads.name(which).unwrap_or_default();
                    g.device = pad::Device::Pad(pad::Family::from_name(&name));
                    g.pad_name = Some(name);
                    // In menus the D-pad goes through the key repeat below.
                    let in_menu = g.menu.is_open() || g.intro.is_some();
                    if b.dpad().is_none() || g.rebinding.is_some() || !in_menu {
                        g.pad_button(b);
                    }
                }
                Event::ControllerAxisMotion {
                    which, axis, value, ..
                } => {
                    let dz = game.as_ref().map_or(25, |g| g.settings.stick_deadzone);
                    let strong = match axis {
                        Axis::TriggerLeft | Axis::TriggerRight => value > 16000,
                        Axis::LeftX | Axis::LeftY => {
                            i32::from(value).abs() > 32767 * i32::from(dz) / 100
                        }
                        _ => false,
                    };
                    if pads.active != Some(which) {
                        // An idle pad's noise does not take over.
                        if !strong {
                            continue;
                        }
                        pads.use_pad(which);
                        ctl.release_pad();
                    }
                    match axis {
                        Axis::LeftX => ctl.stick.0 = value,
                        Axis::LeftY => ctl.stick.1 = value,
                        Axis::TriggerLeft | Axis::TriggerRight => {
                            let i = usize::from(axis == Axis::TriggerRight);
                            let was = pads.triggers[i];
                            // Press past half travel, release under a quarter.
                            let now = if was { value > 8000 } else { value > 16000 };
                            pads.triggers[i] = now;
                            if now && !was {
                                if let Some(g) = &mut game {
                                    let name = pads.name(which).unwrap_or_default();
                                    g.device = pad::Device::Pad(pad::Family::from_name(&name));
                                    g.pad_button(if i == 0 {
                                        pad::Button::LeftTrigger
                                    } else {
                                        pad::Button::RightTrigger
                                    });
                                }
                            }
                        }
                        _ => {}
                    }
                    if strong {
                        if let Some(g) = &mut game {
                            if matches!(axis, Axis::LeftX | Axis::LeftY) {
                                let name = pads.name(which).unwrap_or_default();
                                g.device = pad::Device::Pad(pad::Family::from_name(&name));
                            }
                        }
                    }
                }
                Event::MouseMotion { .. }
                | Event::MouseButtonDown { .. }
                | Event::MouseWheel { .. } => {
                    let Some(g) = &mut game else {
                        continue;
                    };
                    let (ww, wh) = canvas.output_size().unwrap_or((1, 1));
                    let (fw, fh) = g.frame_size();
                    let integer = g.settings.anti_aliasing == settings::AntiAliasing::Off;
                    let at = |x: i32, y: i32| {
                        mouse::window_to_logical(x, y, ww, wh, fw as u32, fh as u32, integer)
                    };
                    match ev {
                        Event::MouseMotion { x, y, .. } => {
                            if let Some((lx, ly)) = at(x, y) {
                                g.mouse_hover(lx, ly);
                            }
                        }
                        Event::MouseButtonDown {
                            x, y, mouse_btn, ..
                        } => {
                            use sdl2::mouse::MouseButton;
                            let p = at(x, y);
                            match mouse_btn {
                                MouseButton::Left => {
                                    if let Some((lx, ly)) = p {
                                        g.mouse_click(lx, ly);
                                    }
                                }
                                MouseButton::Right => g.mouse_right(),
                                _ => {}
                            }
                        }
                        Event::MouseWheel { y, direction, .. } => {
                            let up = if direction == sdl2::mouse::MouseWheelDirection::Flipped {
                                y < 0
                            } else {
                                y > 0
                            };
                            if y != 0 {
                                g.mouse_wheel(up);
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
            if let Event::KeyDown {
                keycode: Some(k),
                repeat: false,
                ..
            } = ev
            {
                match k {
                    Keycode::F11 => {
                        let w = canvas.window_mut();
                        let next = if w.fullscreen_state() == FullscreenType::Off {
                            FullscreenType::Desktop
                        } else {
                            FullscreenType::Off
                        };
                        let _ = w.set_fullscreen(next);
                    }
                    Keycode::F12 => {
                        shot += 1;
                        let name = format!("tol-{shot:03}.png");
                        let f = if game.is_some() { &frame } else { &msg };
                        match f.save_png(Path::new(&name)) {
                            Ok(()) => println!("saved {name}"),
                            Err(e) => eprintln!("screenshot failed: {e}"),
                        }
                    }
                    _ => {}
                }
            }
        }
        if game.as_ref().is_some_and(|g| g.quit) {
            break 'main;
        }
        let now = std::time::Instant::now();
        acc += now - last;
        last = now;
        if acc > tick * 10 {
            acc = tick * 10;
        }
        let (place, music_settings) = match &game {
            Some(g) => (g.place(), g.music_settings()),
            None => (
                audio::Place::Title,
                audio::MusicSettings {
                    enabled: settings.music,
                    volume: settings.music_volume,
                },
            ),
        };
        music.set(forced_song.or(place.song()), music_settings);
        if let Some(g) = &mut game {
            let play = std::mem::take(&mut g.sfx);
            music.effects(&play, g.settings.sfx_volume);
        }
        if let Some(g) = &mut game {
            ctl.deadzone = g.settings.stick_deadzone;
            // Menus: the D-pad and stick with key repeat.
            let ms = started.elapsed().as_millis() as u64;
            let in_menu = (g.menu.is_open() || g.intro.is_some()) && g.rebinding.is_none();
            let map_open = g.map.is_some() && g.rebinding.is_none();
            let dir = if in_menu || map_open {
                ctl.pad_nav()
            } else {
                None
            };
            if let Some(n) = pads.repeat.update(dir, ms) {
                if map_open {
                    g.map_nav(n);
                } else {
                    g.menu_nav(n);
                }
            }
            // The rebind screen gives up after a while.
            if g.rebinding.is_some() {
                let t = *rebind_since.get_or_insert_with(std::time::Instant::now);
                if t.elapsed().as_millis() as u64 > controls::REBIND_WAIT_MS {
                    g.cancel_rebind();
                }
            } else {
                rebind_since = None;
            }
            if let Some(r) = g.rumble.take() {
                pads.rumble(r);
            }
            // Fullscreen changed in the settings menu (F11 toggles too).
            if g.settings.fullscreen != fullscreen {
                fullscreen = g.settings.fullscreen;
                let _ = canvas.window_mut().set_fullscreen(if fullscreen {
                    FullscreenType::Desktop
                } else {
                    FullscreenType::Off
                });
            }
        }
        // Sync frame and streaming texture with the active view and
        // anti-aliasing right before drawing, after both keyboard/window
        // events and gamepad repeat navigation have been applied.
        if size(&game) != (fw, fh) || aa_of(&game) != active_aa {
            (fw, fh) = size(&game);
            active_aa = aa_of(&game);
            if (frame.w, frame.h) != (fw, fh) {
                frame = Frame::new(fw, fh);
            }
            texture = make_texture(fw, fh, active_aa)?;
        }
        let img = match &mut game {
            Some(g) => {
                while acc >= tick {
                    g.tick(ctl.input());
                    acc -= tick;
                }
                g.draw(&mut frame);
                &frame
            }
            None => {
                acc = std::time::Duration::ZERO;
                &msg
            }
        };
        if active_aa == settings::AntiAliasing::Sharp {
            if prescaled.w != img.w * 2 || prescaled.h != img.h * 2 {
                prescaled = Frame::new(img.w * 2, img.h * 2);
            }
            for y in 0..img.h {
                let src_row = y * img.w * 3;
                let dst_row0 = (y * 2) * prescaled.w * 3;
                let dst_row1 = (y * 2 + 1) * prescaled.w * 3;
                for x in 0..img.w {
                    let s = src_row + x * 3;
                    let d = dst_row0 + x * 6;
                    prescaled.px[d..d + 3].copy_from_slice(&img.px[s..s + 3]);
                    prescaled.px[d + 3..d + 6].copy_from_slice(&img.px[s..s + 3]);
                }
                let row_bytes = prescaled.w * 3;
                prescaled
                    .px
                    .copy_within(dst_row0..dst_row0 + row_bytes, dst_row1);
            }
            texture
                .update(None, &prescaled.px, prescaled.w * 3)
                .map_err(|e| e.to_string())?;
        } else {
            texture
                .update(None, &img.px, img.w * 3)
                .map_err(|e| e.to_string())?;
        }
        canvas.set_draw_color(sdl2::pixels::Color::RGB(0, 0, 0));
        canvas.clear();
        let (ww, wh) = canvas.output_size()?;
        let (dw, dh) = match active_aa {
            settings::AntiAliasing::Off => {
                let s = integer_scale(ww, wh, img.w as u32, img.h as u32);
                (img.w as u32 * s, img.h as u32 * s)
            }
            settings::AntiAliasing::Sharp | settings::AntiAliasing::Smooth => {
                aspect_fit(ww, wh, img.w as u32, img.h as u32)
            }
        };
        let dst = sdl2::rect::Rect::new(
            (ww as i32 - dw as i32) / 2,
            (wh as i32 - dh as i32) / 2,
            dw,
            dh,
        );
        canvas.copy(&texture, None, dst)?;
        // Optional CRT look, drawn over the presented picture so it
        // follows the output rows whatever the anti-aliasing mode.
        if let Some(g) = &game {
            let mode = g.settings.crt;
            if mode != settings::Crt::Off && dh > 0 && img.h > 0 {
                use sdl2::pixels::Color;
                let full = mode == settings::Crt::Crt;
                canvas.set_blend_mode(sdl2::render::BlendMode::Blend);
                if full {
                    canvas.set_draw_color(Color::RGBA(255, 150, 40, 14));
                    let _ = canvas.fill_rect(dst);
                    // Soft vignette: darken bands near the edges.
                    let bands = 6i32;
                    let bw = (dw as i32 / 12).max(1);
                    let bh = (dh as i32 / 12).max(1);
                    for b in 0..bands {
                        let a = (10 * (bands - b)) as u8;
                        canvas.set_draw_color(Color::RGBA(0, 0, 0, a));
                        let (x0, y0) = (dst.x() + b * bw / bands, dst.y() + b * bh / bands);
                        let (w, h) = (
                            dw as i32 - 2 * b * bw / bands,
                            dh as i32 - 2 * b * bh / bands,
                        );
                        let t = (bw / bands).max(1);
                        let u = (bh / bands).max(1);
                        let _ = canvas.fill_rect(sdl2::rect::Rect::new(x0, y0, w as u32, u as u32));
                        let _ = canvas.fill_rect(sdl2::rect::Rect::new(
                            x0,
                            y0 + h - u,
                            w as u32,
                            u as u32,
                        ));
                        let _ = canvas.fill_rect(sdl2::rect::Rect::new(x0, y0, t as u32, h as u32));
                        let _ = canvas.fill_rect(sdl2::rect::Rect::new(
                            x0 + w - t,
                            y0,
                            t as u32,
                            h as u32,
                        ));
                    }
                }
                let unit = (dh / img.h as u32).max(1);
                let thick = if unit >= 3 { unit / 3 } else { 1 };
                canvas.set_draw_color(Color::RGBA(0, 0, 0, if full { 105 } else { 85 }));
                let mut row = 0u32;
                while row < img.h as u32 {
                    let y = if unit >= 2 {
                        (row + 1) * unit - thick
                    } else if row % 2 == 1 {
                        row
                    } else {
                        row += 1;
                        continue;
                    };
                    if y < dh {
                        let _ = canvas.fill_rect(sdl2::rect::Rect::new(
                            dst.x(),
                            dst.y() + y as i32,
                            dw,
                            thick.min(dh - y),
                        ));
                    }
                    row += 1;
                }
                canvas.set_blend_mode(sdl2::render::BlendMode::None);
            }
        }
        canvas.present();
        // present_vsync paces the loop; without vsync (e.g. the dummy
        // driver) avoid spinning.
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn combat_rules_follow_difficulty() {
        let c = combat_rules(&Settings::classic());
        assert_eq!(c, combat::Rules::classic());
        let r = combat_rules(&Settings::default());
        assert_eq!(r.spawn_rate, 0.6);
        assert_eq!(r.monster_damage, 0.75);
        assert!(!r.missiles && !r.score_ramp && r.protect_townsfolk && r.fix_right_reach);
        let a = parse_args(&argv("--autofight --score 120 --health 40"))
            .unwrap()
            .unwrap();
        assert!(a.autofight);
        assert_eq!(a.health, Some(40));
    }

    #[test]
    fn parses_options() {
        let a = parse_args(&argv(
            "--adf x.adf --pos 10,20 --walk -1,0 --frames 5 --free",
        ))
        .unwrap()
        .unwrap();
        assert_eq!(a.amiga.as_deref(), Some(Path::new("x.adf")));
        assert_eq!(a.pos, Some((10, 20)));
        assert_eq!(a.walk, Input { dx: -1, dy: 0 });
        assert_eq!(a.frames, 5);
        let r = parse_args(&argv("--route -1,0:60;0,1:20"))
            .unwrap()
            .unwrap();
        assert_eq!(
            r.route,
            vec![(Input { dx: -1, dy: 0 }, 60), (Input { dx: 0, dy: 1 }, 20)]
        );
        assert!(a.free);
    }

    #[test]
    fn parses_qol_options() {
        let a = parse_args(&argv(
            "--classic --set view=wide --load quick --menu travel --travel rhyder --save-to inn",
        ))
        .unwrap()
        .unwrap();
        assert!(a.classic);
        assert_eq!(a.sets, vec![("view".to_string(), "wide".to_string())]);
        assert_eq!(a.load, Some(Slot::Quick));
        assert_eq!(a.menu, Some(Page::Travel));
        assert_eq!(a.travel.as_deref(), Some("rhyder"));
        assert_eq!(a.save_to, Some(Slot::Inn));
        assert!(parse_args(&argv("--set view=huge")).is_err());
        assert!(parse_args(&argv("--set nothing")).is_err());
        assert!(parse_args(&argv("--load 9")).is_err());
        assert!(parse_args(&argv("--travel atlantis")).is_err());
        assert!(parse_args(&argv("--menu bogus")).is_err());
    }

    /// With the real game files (TOL_AMIGA set): fast travel reaches
    /// every town, saves round-trip, menus pause the world as set.
    #[test]
    fn qol_with_amiga_files() {
        let Some(path) = std::env::var_os("TOL_AMIGA") else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let src = tol_amiga::source::AmigaSource::open(Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let mut settings = Settings::default();
        settings.fast_travel = settings::FastTravel::All;
        let mut g = Game::new(world, &Args::default(), settings);
        let dir = std::env::temp_dir().join(format!("tol-qol-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        g.saves = Some(SaveDir(dir.clone()));
        g.settings_path = None;
        assert_eq!(g.here().map(|t| t.id), Some("eralan"));
        for t in travel::TOWNS {
            g.travel_to(t.id);
            assert_eq!(g.here().map(|h| h.id), Some(t.id), "arrived at {}", t.id);
            let (tx, ty) = g.player.tile();
            let terrain = WorldTerrain {
                world: &g.world,
                state: &mut State::default(),
                bodies: Vec::new(),
                npc_centres: Vec::new(),
                plot: None,
            };
            assert!(Player::fits(tx, ty, &terrain), "{} arrival is open", t.id);
        }
        g.tick(Input::default());
        g.save_to(Slot::Numbered(2));
        let saved = g.snapshot();
        g.travel_to("eralan");
        g.load_from(Slot::Numbered(2));
        assert_eq!(g.snapshot(), saved);
        // Menus: the world stops (Remastered) or only the player stops.
        let t0 = g.play_ticks;
        g.open_menu(Page::Command);
        g.tick(Input { dx: 1, dy: 0 });
        assert_eq!(g.play_ticks, t0);
        g.settings.pause_in_menus = false;
        let x0 = g.player.x;
        g.tick(Input { dx: 1, dy: 0 });
        assert_eq!((g.play_ticks, g.player.x), (t0 + 1, x0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// With the real game files: the water and fire tiles animate, the
    /// walk is the Amiga's 4 pixels a pass (with the ramp), and with
    /// Safe towns no monster appears in Eralan, even at night.
    /// The clock at the start of game hour `h`.
    fn clock_at(h: u64) -> u64 {
        (h + 16 - combat::START_HOUR) % 16 * combat::HOUR_TICKS
    }

    #[test]
    fn schedules_with_amiga_files() {
        let Some(path) = std::env::var_os("TOL_AMIGA") else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let src = tol_amiga::source::AmigaSource::open(Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let args = Args {
            pos: Some(DEFAULT_START),
            ..Args::default()
        };
        let mut g = Game::new(world, &args, Settings::default());
        g.saves = None;
        g.settings_path = None;
        g.combat.clock = clock_at(4);
        g.reset_objects();
        let scheduled: Vec<usize> = (0..72)
            .filter(|&s| !g.people.schedules.scripts[s].is_empty())
            .collect();
        eprintln!("scheduled slots {scheduled:?}");
        let i7 = g.people.by_slot(7).unwrap();
        let p = g.people.list[i7];
        eprintln!(
            "slot 7 at hour 4: {:?}",
            (p.x, p.y, p.state, p.building, p.layer)
        );
        assert_eq!(p.state, npcs::WANDERING, "hour 4: placed, then wandering");
        // Hour 5: off along the route.
        g.combat.clock = clock_at(5);
        let start = g.people.list[i7];
        let mut walked = false;
        for _ in 0..4000 * game::UPDATE_TICKS {
            g.tick(Input::default());
            walked |= g.people.list[i7].state == npcs::WALKING;
        }
        let p = g.people.list[i7];
        eprintln!(
            "slot 7 after: {:?} pc {}",
            (p.x, p.y, p.state, p.building, p.layer),
            p.pc
        );
        assert!(walked, "walks at hour 5");
        assert_ne!((p.x, p.y), (start.x, start.y));
        assert!(p.pc >= 4, "through its hour-5 route");
        let moved = scheduled
            .iter()
            .filter_map(|&s| g.people.by_slot(s))
            .filter(|&i| g.people.list[i].pc > 0)
            .count();
        assert!(moved >= 10, "{moved} schedules under way");
    }

    #[test]
    fn new_game_starts_upstairs_in_the_inn_with_amiga_files() {
        let Some(path) = std::env::var_os("TOL_AMIGA") else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let src = tol_amiga::source::AmigaSource::open(Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let mut g = Game::new(world, &Args::default(), Settings::default());
        g.saves = None;
        g.settings_path = None;
        g.show_title();
        g.new_game(1);
        assert_eq!(g.player.tile(), (589, 559));
        assert_eq!(g.player.facing, Facing::Up);
        assert_eq!(g.combat.hour(), 6);
        let ins = g.state.inside.expect("in the inn");
        assert_eq!(g.world.placements.list[ins.placement].slot, 0);
        let upstairs = ins.layer;
        // Down the stairs, along the bar and out of the east door.
        let walk = |g: &mut Game, dx: i32, dy: i32, n: usize| {
            for _ in 0..n {
                g.tick(Input { dx, dy });
            }
        };
        walk(&mut g, -1, 0, 150);
        walk(&mut g, 0, -1, 35);
        walk(&mut g, 1, 0, 100);
        let ins = g.state.inside.expect("still in the inn");
        assert_ne!(ins.layer, upstairs, "downstairs");
        walk(&mut g, 0, -1, 36);
        walk(&mut g, 1, 0, 260);
        assert!(
            g.state.inside.is_none(),
            "out in Eralan at {:?}",
            g.player.tile()
        );
    }

    #[test]
    fn sound_effects_with_amiga_files() {
        let Some(path) = std::env::var_os("TOL_AMIGA") else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let src = tol_amiga::source::AmigaSource::open(Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let sfx = audio::Sfx::new(&world.sounds, 80);
        assert!(sfx.has_sounds());
        let args = Args {
            pos: Some((4716, 4420)),
            inside: Some((0, 1)),
            ..Args::default()
        };
        let mut g = Game::new(world, &args, Settings::default());
        g.saves = None;
        g.settings_path = None;
        g.sfx.clear();
        // The swing.
        g.attack();
        assert_eq!(g.sfx.first(), Some(&audio::sfx::SWING));
        // Menus and map are silent (no bell or cursor SFX).
        g.sfx.clear();
        g.open_menu(menu::Page::Command);
        g.menu_nav(menu::Nav::Down);
        g.menu_nav(menu::Nav::Back);
        g.open_menu(menu::Page::Settings);
        g.menu_nav(menu::Nav::Down);
        g.menu_nav(menu::Nav::Right);
        g.menu.close();
        g.toggle_map();
        g.map_nav(menu::Nav::Confirm);
        g.map_nav(menu::Nav::Back);
        assert!(
            g.sfx.is_empty(),
            "menus and map must be silent: {:?}",
            g.sfx
        );
        // Footsteps: one every 8 pixels walked when enabled.
        g.sfx.clear();
        g.attack = 0;
        let x0 = g.player.x;
        for _ in 0..30 {
            g.tick(Input { dx: 0, dy: 1 });
        }
        let walked = (g.player.y - x0).abs().max((g.player.x - x0).abs());
        let steps = g.sfx.iter().filter(|&&s| s == audio::sfx::FOOTSTEP).count() as i64;
        eprintln!("walked {} steps {steps}", g.player.y);
        assert!(steps >= 3, "{steps} footsteps ({walked})");
        // Footsteps off: walking emits no footstep SFX, while combat swing still does.
        g.settings.footsteps = false;
        g.sfx.clear();
        for _ in 0..30 {
            g.tick(Input { dx: 0, dy: -1 });
        }
        assert!(
            !g.sfx.contains(&audio::sfx::FOOTSTEP),
            "footsteps disabled: {:?}",
            g.sfx
        );
        g.attack();
        assert_eq!(g.sfx.first(), Some(&audio::sfx::SWING));
        g.settings.footsteps = true;
        // Out of the building.
        g.sfx.clear();
        g.attack = 0;
        g.player.y += 400;
        g.tick(Input::default());
        assert!(g.state.inside.is_none());
        assert_eq!(g.sfx, [audio::sfx::LEAVE]);
    }

    #[test]
    fn rumours_examine_inn_bed_and_exit_with_amiga_files() {
        let Some(path) = std::env::var_os("TOL_AMIGA") else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let src = tol_amiga::source::AmigaSource::open(Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let args = Args {
            pos: Some((4716, 4420)),
            inside: Some((0, 1)),
            ..Args::default()
        };
        let mut g = Game::new(world, &args, Settings::default());
        g.saves = None;
        g.settings_path = None;
        // The Eralan innkeeper always has news, from this region's list.
        let lore = g.world.lore.clone();
        let (tx, ty) = g.player.tile();
        let known = lore.rumours_at(lore.region(tx, ty).expect("Eralan has news"));
        for _ in 0..8 {
            let t = g.news(6);
            let k = lore.rumours.iter().position(|r| *r == t).expect("a rumour");
            assert_ne!(known & (1 << k), 0, "known here");
        }
        // Descriptions come from the game.
        assert_eq!(g.describe_item(items::DAGGER), lore.descriptions[6]);
        assert_eq!(g.describe_item(items::TABLET), lore.tablet.0);
        assert!(g.describe_place().contains("Eralan"));
        assert!(g.describe_person(6).contains("Innkeeper"));
        // Lodging: to bed, morning, out of bed.
        let gold = g.items.gold;
        g.lodge();
        assert_eq!(g.items.gold, gold - play::LODGING_GOLD);
        let bed = lore.beds.iter().find(|b| b.innkeeper == 6).unwrap();
        assert_eq!(g.player.tile(), bed.wake());
        assert_eq!(g.combat.hour(), 5);
        assert!(g.state.inside.is_some());
        // The exit rule: in going up, back down to the count's 0 leaves.
        let before = (g.player.x, g.player.y, g.state.inside.map(|i| i.placement));
        g.state.exit = Some((Facing::Up, 3));
        g.player.y += 2;
        g.track_exit(before);
        assert!(g.state.inside.is_some(), "not yet");
        let before = (g.player.x, g.player.y, before.2);
        g.player.y += 1;
        g.track_exit(before);
        assert!(g.state.inside.is_none(), "back where they came in: outside");
    }

    #[test]
    fn cadence_animation_and_safe_towns_with_amiga_files() {
        let Some(path) = std::env::var_os("TOL_AMIGA") else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let src = tol_amiga::source::AmigaSource::open(Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let mut g = Game::new(
            world,
            &Args {
                pos: Some(DEFAULT_START),
                ..Args::default()
            },
            Settings::default(),
        );
        g.saves = None;
        g.settings_path = None;
        let (tx, ty) = g.player.tile();
        let animated = (-40..40)
            .flat_map(|dy| (-40..40).map(move |dx| (tx + dx, ty + dy)))
            .filter(|&(x, y)| {
                g.world
                    .tile(x, y, None)
                    .is_some_and(|t| (0xA0..0xC0).contains(&t))
            })
            .count();
        assert!(animated > 0, "animated tiles near the start");
        let f0 = g.world.anim_frame.get();
        for _ in 0..game::UPDATE_TICKS {
            g.tick(Input::default());
        }
        assert_ne!(g.world.anim_frame.get(), f0, "the tiles animate");
        // One second of walking: the ramp starts at half of 200/3 px/s.
        let start = g.player;
        let walked = [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .iter()
            .map(|&(dx, dy)| {
                g.player = start;
                for _ in 0..50 {
                    g.tick(Input { dx, dy });
                }
                g.tick(Input::default());
                (g.player.x - start.x).abs() + (g.player.y - start.y).abs()
            })
            .max()
            .unwrap();
        eprintln!("walked {walked}");
        assert!(
            (45..=60).contains(&walked),
            "walked {walked} px in a second"
        );
        // Safe towns: nothing but townsfolk spawns in Eralan.
        g.player = start;
        let mut folk = 0;
        for i in 0..60_000 {
            if i == 30_000 {
                g.combat.clock = clock_at(0);
            }
            g.tick(Input::default());
            assert!(
                g.combat.monsters.iter().flatten().all(|m| m.kind == 12),
                "a monster spawned in town"
            );
            folk += g.combat.monsters.iter().flatten().count();
        }
        assert!(folk > 0, "townsfolk still come");
        // The Amiga rule (Safe towns off): monsters do come at night.
        g.settings.safe_towns = false;
        let mut beasts = 0;
        for _ in 0..30_000 {
            g.tick(Input::default());
            beasts += g
                .combat
                .monsters
                .iter()
                .flatten()
                .filter(|m| m.kind != 12)
                .count();
        }
        eprintln!("folk {folk} beasts {beasts} hour {}", g.combat.hour());
        assert!(beasts > 0, "the Amiga lets monsters into towns");
    }

    /// With the real game files: the main menu holds the world, cannot
    /// be closed, starts a new game with the chosen hero, and the pause
    /// menu leads back to it.
    #[test]
    fn main_menu_with_amiga_files() {
        let Some(path) = std::env::var_os("TOL_AMIGA") else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let src = tol_amiga::source::AmigaSource::open(Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let mut g = Game::new(world, &Args::default(), Settings::default());
        g.saves = None;
        g.settings_path = None;
        assert!(!Args::default().skips_title());
        assert!(parse_args(&argv("--load 1"))
            .unwrap()
            .unwrap()
            .skips_title());
        assert!(parse_args(&argv("--do talk"))
            .unwrap()
            .unwrap()
            .skips_title());
        g.show_title();
        assert_eq!(g.place(), audio::Place::Title);
        g.tick(Input { dx: 1, dy: 0 });
        assert_eq!(g.play_ticks, 0, "the world waits");
        g.menu_nav(Nav::Back);
        assert_eq!(g.menu.top().map(|s| s.page), Some(Page::Title));
        let cont = &g.menu.top().unwrap().items[0];
        assert!(!cont.enabled, "no save, no Continue");
        assert_eq!(g.menu.top().unwrap().sel, 1, "New game is chosen");
        g.menu_nav(Nav::Confirm);
        // The Amiga intro: story pages with their songs, then the hero
        // choice and the hero's page.
        assert_eq!(g.intro.map(|i| i.page), Some(0));
        assert_eq!(g.place(), audio::Place::Story(0));
        g.menu_nav(Nav::Confirm);
        assert_eq!(g.place(), audio::Place::Story(1));
        g.menu_nav(Nav::Back);
        assert_eq!(g.intro.map(|i| i.page), Some(intro::CHOOSE), "skipped");
        g.menu_nav(Nav::Back);
        assert!(g.intro.is_none() && g.title, "back to the main menu");
        assert_eq!(g.place(), audio::Place::Title);
        g.menu_nav(Nav::Confirm);
        g.intro_page(intro::CHOOSE);
        g.menu_nav(Nav::Right);
        g.menu_nav(Nav::Right);
        g.menu_nav(Nav::Left);
        g.menu_nav(Nav::Confirm);
        assert_eq!(g.intro.map(|i| i.page), Some(intro::CHOOSE + 2));
        assert_eq!(g.place(), audio::Place::Game, "the hero's page is silent");
        let mut f = Frame::new(320, 200);
        g.draw(&mut f);
        assert_eq!(&f.px[..3], &g.world.intro[intro::CHOOSE + 2].px[..3]);
        g.menu_nav(Nav::Confirm);
        assert!(!g.title && !g.menu.is_open() && g.intro.is_none());
        assert!(g.state.inside.is_some(), "upstairs in the inn");
        assert_eq!(g.character, 1, "the Valkyrie");
        g.tick(Input::default());
        assert_eq!(g.play_ticks, 1);
        g.open_menu(Page::Pause);
        let items = &g.menu.top().unwrap().items;
        let i = items
            .iter()
            .position(|i| i.action == menu::Action::ToTitle)
            .unwrap();
        assert_eq!(items[i + 1].action, menu::Action::Quit, "above Quit");
        for _ in 0..i {
            g.menu_nav(Nav::Down);
        }
        g.menu_nav(Nav::Confirm);
        assert!(g.title);
    }

    #[test]
    fn items_people_and_dungeons_with_amiga_files() {
        let Some(path) = std::env::var_os("TOL_AMIGA") else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let src = tol_amiga::source::AmigaSource::open(Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let mut g = Game::new(
            world,
            &Args {
                pos: Some(DEFAULT_START),
                ..Args::default()
            },
            Settings::default(),
        );
        g.saves = None;
        g.settings_path = None;
        assert!(g.items.gold > 0, "starting gold from AM-GAME");
        // Every inn has its innkeeper.
        let inns = g
            .people
            .list
            .iter()
            .filter(|p| p.kind == npcs::INNKEEPER)
            .count();
        assert_eq!(inns, 7);
        // Take a dagger from the starting table and throw it.
        let dagger = g
            .items
            .slots
            .iter()
            .position(|s| s.ty == items::DAGGER)
            .unwrap();
        g.items.take(dagger, 0);
        assert!(g.items.has(items::DAGGER));
        g.player.facing = Facing::Right;
        g.swing();
        assert!(g.items.thrown.is_some());
        for _ in 0..60 {
            g.tick(Input::default());
        }
        assert!(g.items.thrown.is_none());
        assert!(g.items.has(items::DAGGER), "Remastered: the dagger returns");
        // The dungeons: area 2 is on the outdoor map with monsters.
        g.enter_area(2);
        assert_eq!(g.state.dungeon, Some(2));
        assert!(g.state.inside.is_none());
        assert_eq!(g.place(), audio::Place::Game, "no music in the game");
        assert!(g.combat_ctx(false).spawns && !g.combat_ctx(false).outdoors);
        // Lodging takes 10 gold; boots stay on with Remastered rules.
        g.items.boots = true;
        let gold = g.items.gold;
        assert!(g.pay_lodging());
        assert_eq!(g.items.gold, gold - play::LODGING_GOLD);
        assert!(g.items.boots);
        g.settings.boots_stay_on = false;
        assert!(g.pay_lodging());
        assert!(!g.items.boots, "Classic: boots come off at the inn");
    }

    #[test]
    fn rejects_bad_options() {
        assert!(parse_args(&argv("--bogus")).is_err());
        assert!(parse_args(&argv("--rom x.nes")).is_err());
        assert!(parse_args(&argv("--pos 3")).is_err());
        assert!(parse_args(&argv("--scale 0")).is_err());
        assert!(parse_args(&argv("--amiga")).is_err());
        assert!(parse_args(&argv("--song nope")).is_err());
        assert!(parse_args(&argv("--nes-rom x.nes")).is_err());
        assert!(parse_args(&argv("--menu intro:11")).is_err());
        assert!(parse_args(&argv("--menu introx")).is_err());
    }

    #[test]
    fn parses_music_options() {
        let a = parse_args(&argv("--song story:2 --menu intro:7"))
            .unwrap()
            .unwrap();
        assert_eq!(a.song, Some(audio::Song::Story(1)));
        assert_eq!(a.intro, Some(7));
        let a = parse_args(&argv("--menu intro")).unwrap().unwrap();
        assert_eq!(a.intro, Some(0));
    }

    #[test]
    fn controls_merge() {
        let mut c = Controls {
            left: true,
            deadzone: 25,
            ..Default::default()
        };
        assert_eq!(c.input(), Input { dx: -1, dy: 0 });
        c.stick = (2000, -3000);
        assert_eq!(c.input(), Input { dx: -1, dy: 0 }, "inside the dead zone");
        c.stick = (0, 30000);
        assert_eq!(c.input(), Input { dx: -1, dy: 1 });
        assert_eq!(c.pad_nav(), Some(Nav::Down));
        c.release_pad();
        assert_eq!(c.pad_nav(), None);
        c.right = true;
        c.left = false;
        c.pad.dx = -1;
        assert_eq!(c.input().dx, 0);
    }

    #[test]
    fn sprite_cells_cycle() {
        assert_eq!(sprite_cell(Facing::Down, 0), (0, false));
        assert_eq!(sprite_cell(Facing::Right, 7), (9, false));
        assert_eq!(sprite_cell(Facing::Left, 23), (15, false));
        assert_eq!(sprite_cell(Facing::Up, 24), (4, false));
    }
}

#[cfg(test)]
mod combat_fix_tests {
    use super::*;

    fn load(settings: Settings) -> Option<Game> {
        let path = std::env::var_os("TOL_AMIGA")?;
        let src = tol_amiga::source::AmigaSource::open(Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let mut g = Game::new(world, &Args::default(), settings);
        g.saves = None;
        g.settings_path = None;
        g.show_title();
        g.new_game(1);
        Some(g)
    }

    fn hp(g: &Game, slot: usize) -> u8 {
        g.plot
            .as_ref()
            .unwrap()
            .m
            .slot8(tol_amiga::story::adf::ALIVE, slot)
    }

    fn give(g: &mut Game, ty: u8) {
        if g.items.has(ty) {
            return;
        }
        let s = g
            .items
            .slots
            .iter()
            .position(|s| {
                items::base_type(s.ty) == ty && s.owner != tol_amiga::objects::OWNER_PLAYER
            })
            .expect("item in the world");
        g.items.slots[s].owner = tol_amiga::objects::OWNER_PLAYER;
        g.items.slots[s].x = -1;
        g.items.pack.push(s);
    }

    /// Stand south of the northern orc (slot 65) of the orc camp, facing it.
    fn face_orc(g: &mut Game, back: i64) {
        let i = g.people.by_slot(65).unwrap();
        let p = g.people.list[i];
        g.state.inside = None;
        g.state.dungeon = None;
        g.player.x = (p.x + 1) * 8 + 4;
        g.player.y = (p.y + 1 + back) * 8 + 4;
        g.player.facing = Facing::Up;
        for _ in 0..3 {
            g.tick(Input::default());
        }
        g.player.facing = Facing::Up;
    }

    fn frame(g: &mut Game) -> Vec<u8> {
        let mut f = Frame::new(320, 200);
        g.draw(&mut f);
        f.px
    }

    /// Pixels of the star cell that differ from the frame without it,
    /// and pixels that changed although the star is transparent there.
    fn overlay_check(g: &mut Game, before: &[u8], after: &[u8]) -> (usize, usize) {
        let star = g.world.cells[combat::STAR_CELL].clone();
        let mut star_px = std::collections::HashSet::new();
        for i in 0..star.w * star.h {
            if !star.transparent[i] {
                star_px.insert(star.px[i]);
            }
        }
        let changed: Vec<usize> = (0..before.len() / 3)
            .filter(|&i| before[i * 3..i * 3 + 3] != after[i * 3..i * 3 + 3])
            .collect();
        let star_seen = changed
            .iter()
            .filter(|&&i| star_px.contains(&[after[i * 3], after[i * 3 + 1], after[i * 3 + 2]]))
            .count();
        (changed.len(), star_seen)
    }

    #[test]
    fn thrown_weapons_hit_orc_camp_orcs_with_amiga_files() {
        for (ty, classic) in [
            (items::DAGGER, false),
            (items::AXE, false),
            (items::DAGGER, true),
        ] {
            let settings = if classic {
                Settings::classic()
            } else {
                Settings::default()
            };
            let Some(mut g) = load(settings) else {
                eprintln!("TOL_AMIGA not set; skipped");
                return;
            };
            give(&mut g, ty);
            face_orc(&mut g, 6);
            let hp0 = hp(&g, 65);
            assert!(hp0 >= 3, "the orc takes several hits: {hp0}");
            g.attack();
            assert!(
                g.items.thrown.is_some(),
                "nothing in reach, so it is thrown"
            );
            let mut struck = false;
            for _ in 0..40 {
                g.tick(Input::default());
                let i = g.people.by_slot(65).unwrap();
                struck |= g.people.list[i].flash > 0;
                if g.items.thrown.is_none() {
                    break;
                }
            }
            assert_eq!(
                hp(&g, 65),
                hp0 - 1,
                "type {ty} classic {classic}: the orc is hit"
            );
            assert!(struck, "type {ty}: the hit star shows on the orc");
            assert!(
                g.plot.as_ref().unwrap().fighting(65),
                "the orc turns hostile"
            );
            if ty == items::DAGGER && !classic {
                assert!(g.items.has(items::DAGGER), "Remastered: the dagger returns");
            }
            if ty == items::AXE {
                for _ in 0..80 {
                    g.tick(Input::default());
                    if g.items.thrown.is_none() {
                        break;
                    }
                }
                assert!(g.items.has(items::AXE), "the axe comes back");
            }
            if ty == items::DAGGER && classic {
                assert!(
                    !g.items.has(items::DAGGER),
                    "Classic: the dagger drops where it hit"
                );
                let landed = g.items.slots.iter().any(|s| {
                    items::base_type(s.ty) == items::DAGGER
                        && s.owner == tol_amiga::objects::OWNER_MAP
                });
                assert!(landed);
            }
        }
    }

    #[test]
    fn melee_hit_shows_star_over_orc_with_amiga_files() {
        let Some(mut g) = load(Settings::default()) else {
            return;
        };
        face_orc(&mut g, 3);
        let hp0 = hp(&g, 65);
        let before = frame(&mut g);
        g.attack();
        let i = g.people.by_slot(65).unwrap();
        assert!(g.people.list[i].flash > 0, "melee hit sets the star");
        assert_eq!(hp(&g, 65), hp0 - 1);
        let after = frame(&mut g);
        let (changed, star) = overlay_check(&mut g, &before, &after);
        assert!(star > 10, "the star is drawn ({changed} pixels changed)");
        // The orc is still there: its colours remain around the star.
        let i = g.people.by_slot(65).unwrap();
        assert!(!g.people.list[i].gone);
    }

    #[test]
    fn hit_star_replaces_monster_and_person_sprites() {
        let Some(mut g) = load(Settings::default()) else {
            return;
        };
        g.state.inside = None;
        g.state.dungeon = None;
        let (px, py) = g.player.tile();
        let m = combat::Monster {
            x: px + 3,
            y: py,
            prev: (px + 3, py),
            kind: 2,
            ty: 19,
            dir: combat::Dir::Down,
            hp: 3,
            frame: 0,
            flash: 0,
            dying: None,
        };
        g.combat.monsters = [None; 8];
        g.combat.monsters[0] = Some(m);
        let before = frame(&mut g);
        g.combat.monsters[0].as_mut().unwrap().flash = 2;
        assert!(!{
            let mm = g.combat.monsters[0].unwrap();
            mm.cell() == combat::STAR_CELL
        });
        let after = frame(&mut g);
        let (changed, star) = overlay_check(&mut g, &before, &after);
        assert!(star > 10, "star drawn: {star} of {changed}");
        // The monster is replaced: its pixels outside the star change
        // too, so more pixels change than the star has opaque pixels.
        let star_opaque = {
            let st = &g.world.cells[combat::STAR_CELL];
            (0..st.w * st.h).filter(|&i| !st.transparent[i]).count()
        };
        assert!(
            changed > star_opaque,
            "monster not replaced: changed {changed}, star covers {star_opaque}"
        );
        // The same for a placed person, the orc.
        face_orc(&mut g, 3);
        let before = frame(&mut g);
        let i = g.people.by_slot(65).unwrap();
        g.people.list[i].flash = 2;
        let after = frame(&mut g);
        let (changed, star) = overlay_check(&mut g, &before, &after);
        assert!(star > 10, "star drawn on the orc: {star} of {changed}");
        assert!(
            changed > star_opaque,
            "orc not replaced: changed {changed}, star covers {star_opaque}"
        );
    }
}

#[cfg(test)]
mod dump_icons_tmp {
    use super::*;
    #[test]
    fn dump() {
        let Some(path) = std::env::var_os("TOL_AMIGA") else {
            return;
        };
        let src = tol_amiga::source::AmigaSource::open(Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        println!("icons {}", world.icons.len());
        let mut out = Vec::new();
        for (n, ic) in world.icons.iter().enumerate() {
            let cnt = ic.iter().filter(|p| p.is_some()).count();
            println!("ICON {n} opaque {cnt}");
            for p in ic.iter() {
                match p {
                    Some(c) => out.extend_from_slice(c),
                    None => out.extend_from_slice(&[255, 0, 255]),
                }
            }
        }
        std::fs::write("/tmp/icons.rgb", out).unwrap();
    }
}

#[cfg(test)]
mod dump_prog_tmp {
    use super::*;
    #[test]
    fn dump() {
        let Some(path) = std::env::var_os("TOL_AMIGA") else {
            return;
        };
        let src = tol_amiga::source::AmigaSource::open(Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        std::fs::write("/tmp/prog.bin", &world.prog).unwrap();
        println!("PROG {}", world.prog.len());
    }
}

#[cfg(test)]
mod drop_tests {
    use super::*;

    /// With the real game files (ADF or WHDLoad): the drop table is
    /// read, and every monster drop is a named item with an icon, or
    /// nothing; never "item 43".
    #[test]
    fn every_monster_drop_is_a_named_item_with_amiga_files() {
        let Some(path) = std::env::var_os("TOL_AMIGA") else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let src = tol_amiga::source::AmigaSource::open(Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let mut g = Game::new(world, &Args::default(), Settings::default());
        assert_eq!(g.items.drop_table.len(), 16, "drop table found");
        let names = g.world.objects.item_names.clone();
        let mut drops = std::collections::BTreeSet::new();
        for round in 0..20 {
            g.reset_objects();
            for r in 0..64u16 {
                let rand = r.wrapping_mul(977).wrapping_add(round * 31);
                if let Some(ty) = g.items.drop_from_monster(50, 60, rand) {
                    assert!(
                        names.get(ty as usize).is_some_and(|n| !n.is_empty()),
                        "drop type {ty} has no name"
                    );
                    assert!(!g.item_name(ty).starts_with("item "), "type {ty}");
                    let icon = &g.world.icons[ty as usize];
                    assert!(
                        icon.iter().any(|p| p.is_some_and(|c| c != [0, 0, 0])),
                        "drop type {ty} has no visible icon"
                    );
                    drops.insert(ty);
                }
                // Put dropped items back so the pool stays stocked.
                for s in g.items.slots.iter_mut() {
                    if s.owner == tol_amiga::objects::OWNER_DROPPED {
                        s.owner = tol_amiga::objects::OWNER_POOL;
                        s.x = -1;
                    }
                }
            }
        }
        assert!(drops.contains(&items::GOLD) && drops.contains(&items::FOOD));
        assert!(!drops.contains(&43));
    }

    /// An old save holding "item 43" loads without it.
    #[test]
    fn old_save_with_item_43_loads_cleanly_with_amiga_files() {
        let Some(path) = std::env::var_os("TOL_AMIGA") else {
            return;
        };
        let src = tol_amiga::source::AmigaSource::open(Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let mut g = Game::new(world, &Args::default(), Settings::default());
        g.saves = None;
        g.settings_path = None;
        let slot43 = g.items.slots.iter().position(|s| s.ty == 43).unwrap();
        g.items.slots[slot43].owner = tol_amiga::objects::OWNER_PLAYER;
        g.items.slots[slot43].x = -1;
        g.items.pack.push(slot43);
        assert!(g.items.held().contains(&43));
        let saved = g.snapshot();
        g.items.pack.clear();
        g.restore(&saved);
        assert!(!g.items.held().contains(&43), "item 43 removed on load");
        assert!(!g.items.pack.contains(&slot43));
    }
}

#[cfg(test)]
mod idle_tests {
    use super::*;

    /// With the real game files (ADF or WHDLoad): the innkeepers and the
    /// idle townsfolk are standing, have their idle frames, and the
    /// frames advance over time; other standing people do not.
    #[test]
    fn innkeepers_have_idle_frames_with_amiga_files() {
        let Some(path) = std::env::var_os("TOL_AMIGA") else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let src = tol_amiga::source::AmigaSource::open(Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let g = Game::new(world, &Args::default(), Settings::default());
        assert!(g.settings.idle_animations);
        assert!(Settings::classic().idle_animations);
        assert!(Settings::default().with_classic_rules().idle_animations);
        // The setting can still turn them off.
        let (off, _) = Settings::parse("[game]\nidle_animations = off\n");
        assert!(!off.idle_animations);
        let people = &g.people;
        let inns: Vec<_> = people
            .list
            .iter()
            .filter(|p| p.kind == npcs::INNKEEPER)
            .collect();
        assert_eq!(inns.len(), 7);
        for p in &inns {
            assert_eq!(p.state, npcs::STANDING, "innkeeper {} stands", p.slot);
            let (base, n) = people.cell(p);
            assert_eq!((base, n), (17, 5));
            let frames: std::collections::BTreeSet<usize> = (0..40)
                .map(|k| npcs::idle_frame(p, n, k * npcs::IDLE_FRAME_UPDATES).unwrap())
                .collect();
            assert_eq!(frames.len(), 5, "innkeeper {} shows all frames", p.slot);
        }
        for p in people.list.iter().filter(|p| p.state == npcs::STANDING) {
            let (_, n) = people.cell(p);
            let idle = npcs::idle_frame(p, n, 0).is_some();
            assert_eq!(idle, npcs::IDLE_KINDS.contains(&p.kind), "slot {}", p.slot);
            if idle {
                assert!(n >= 3, "slot {} kind {}", p.slot, p.kind);
            }
        }
    }
}

#[cfg(test)]
mod map_tests {
    use super::*;

    pub(crate) fn game(settings: Settings) -> Option<Game> {
        let path = std::env::var_os("TOL_AMIGA")?;
        let src = tol_amiga::source::AmigaSource::open(Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let mut g = Game::new(world, &Args::default(), settings);
        g.saves = None;
        g.settings_path = None;
        g.show_title();
        g.new_game(1);
        Some(g)
    }

    fn set_owner(g: &mut Game, ty: u8, owner: i16) {
        let Some(i) = g
            .items
            .slots
            .iter()
            .position(|s| items::base_type(s.ty) == ty)
        else {
            return;
        };
        g.items.slots[i].owner = owner;
        g.items.pack.retain(|&p| p != i);
        if owner == tol_amiga::objects::OWNER_PLAYER {
            g.items.pack.push(i);
        }
    }

    fn set_gone(g: &mut Game, slot: usize, gone: bool) {
        if let Some(i) = g.people.by_slot(slot) {
            g.people.list[i].gone = gone;
        }
    }

    fn set_quest(g: &mut Game, q: u16) {
        if let Some(p) = g.plot.as_mut() {
            p.m.set_var16(tol_amiga::story::adf::QUEST, q);
        }
    }

    fn check(g: &Game, target: Option<map::Target>, words: &str) {
        let o = g.objective();
        assert_eq!(o.target, target, "objective {:?}", o.text);
        assert!(o.text.contains(words), "objective {:?}", o.text);
        if let Some(t) = target {
            assert!(g.target_tile(t).is_some(), "no location for {t:?}");
        }
    }

    /// With the real game files: every quest stage points somewhere.
    #[test]
    fn quest_locations_for_each_stage_with_amiga_files() {
        use map::Target::*;
        use tol_amiga::objects::{OWNER_PLAYER, OWNER_POOL};
        use tol_amiga::story::{CONFESSION, HOLY_WATER, MEDALLION, NOTE, SPHERE, TABLET, URN};
        let Some(mut g) = game(Settings::default()) else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        check(&g, Some(Person(0x08)), "Prior");
        set_quest(&mut g, 1);
        check(&g, Some(Person(0x33)), "accepted");
        set_quest(&mut g, 2);
        check(&g, Some(Person(0x33)), "chieftain");
        set_gone(&mut g, 0x33, true);
        // The fallen chieftain drops the Urn where he stood.
        let ci = g.people.by_slot(0x33).unwrap();
        let (cx, cy) = (g.people.list[ci].x, g.people.list[ci].y);
        if let Some(s) = g
            .items
            .slots
            .iter_mut()
            .find(|s| items::base_type(s.ty) == URN)
        {
            s.owner = tol_amiga::objects::OWNER_DROPPED;
            s.x = cx as i16;
            s.y = cy as i16;
        }
        check(&g, Some(Item(URN)), "fallen chieftain");
        set_owner(&mut g, URN, OWNER_PLAYER);
        check(&g, Some(Person(0x08)), "back to the Prior");
        set_owner(&mut g, URN, 0x08);
        check(&g, Some(Item(TABLET)), "Tablet");
        set_owner(&mut g, TABLET, OWNER_PLAYER);
        check(&g, Some(Person(0x00)), "Regent");
        set_owner(&mut g, TABLET, 0x00);
        check(&g, Some(Person(0x35)), "Black Asp");
        set_owner(&mut g, CONFESSION, OWNER_PLAYER);
        check(&g, Some(Person(0x24)), "Confession");
        set_owner(&mut g, CONFESSION, 0x24);
        if let Some(p) = g.plot.as_mut() {
            p.m.set_var16(tol_amiga::story::adf::CONFESSED, 1);
        }
        check(&g, Some(Person(0x22)), "spy");
        set_gone(&mut g, 0x22, true);
        set_owner(&mut g, NOTE, -1);
        check(&g, Some(Item(NOTE)), "Note from the spy");
        set_owner(&mut g, NOTE, OWNER_PLAYER);
        check(&g, Some(Person(0x24)), "Note to the Warden");
        set_owner(&mut g, NOTE, 0x24);
        set_gone(&mut g, 0x3A, false);
        check(&g, Some(Person(0x3A)), "prison guards");
        set_owner(&mut g, 0x1B, OWNER_PLAYER);
        check(&g, Some(Building(14)), "prison");
        g.prince_visited = true;
        g.state.inside = None;
        check(&g, Some(Person(0x2B)), "Holy Water");
        set_owner(&mut g, HOLY_WATER, OWNER_PLAYER);
        check(&g, Some(Person(0x34)), "Lyche");
        let lyche = g.target_tile(Person(0x34)).unwrap();
        assert_eq!(
            map::area_at(lyche.0, lyche.1),
            Some(3),
            "the Lyche is in the lower maze"
        );
        set_gone(&mut g, 0x34, true);
        set_owner(&mut g, HOLY_WATER, OWNER_POOL);
        check(&g, Some(Person(0x10)), "Archmage");
        set_owner(&mut g, items::WHITE_KEY, OWNER_PLAYER);
        check(&g, Some(Person(0x37)), "acolyte");
        set_gone(&mut g, 0x37, true);
        set_owner(&mut g, SPHERE, -1);
        check(&g, Some(Item(SPHERE)), "Sphere");
        set_owner(&mut g, SPHERE, OWNER_PLAYER);
        check(&g, Some(Person(0x36)), "Grey Abbot");
        set_gone(&mut g, 0x36, true);
        set_owner(&mut g, SPHERE, OWNER_POOL);
        set_owner(&mut g, MEDALLION, -1);
        check(&g, Some(Item(MEDALLION)), "Medallion");
        set_owner(&mut g, MEDALLION, OWNER_PLAYER);
        check(&g, None, "complete");
    }

    /// With the real game files: the map opens, pauses, draws at every
    /// zoom, indoors and in the dungeons, and explored chunks survive a
    /// save and load.
    #[test]
    fn map_screen_with_amiga_files() {
        let Some(mut g) = game(Settings::default()) else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let dir = std::env::temp_dir().join(format!("tol-map-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        g.saves = Some(SaveDir(dir.clone()));
        g.toggle_map();
        assert!(g.map.is_some(), "map opens");
        let before = g.play_ticks;
        let pos = (g.player.x, g.player.y);
        for _ in 0..20 {
            g.tick(Input { dx: 1, dy: 0 });
        }
        assert_eq!(g.play_ticks, before, "the map pauses the game");
        assert_eq!((g.player.x, g.player.y), pos);
        let (w, h) = g.frame_size();
        for zoom in 0..3 {
            if let Some(m) = &mut g.map {
                m.zoom = zoom;
                m.frames = 1;
            }
            let mut f = Frame::new(w, h);
            g.draw(&mut f);
            let colours: std::collections::HashSet<[u8; 3]> =
                f.px.chunks(3).map(|c| [c[0], c[1], c[2]]).collect();
            assert!(colours.len() > 4, "zoom {zoom} draws the map");
        }
        g.map_nav(Nav::Back);
        assert!(g.map.is_none(), "back closes the map");

        // Explored chunks: saved and loaded.
        g.explored = map::Explored::default();
        g.state.inside = None;
        g.player.x = 1000 * 8;
        g.player.y = 700 * 8;
        g.explore_here();
        assert!(g.explored.seen(1000, 700));
        assert!(!g.explored.seen(1500, 300));
        g.save_to(Slot::Quick);
        let saved = g.explored.clone();
        g.explored = map::Explored::default();
        g.load_from(Slot::Quick);
        assert_eq!(g.explored, saved);
        assert!(g.explored.seen(1000, 700));
        let _ = std::fs::remove_dir_all(&dir);

        // Classic: off unless turned on.
        assert!(!Settings::classic().map);
    }

    /// Dungeons: the map of the level, with the player on it.
    #[test]
    fn dungeon_map_with_amiga_files() {
        let Some(mut g) = game(Settings::default()) else {
            return;
        };
        for area in [2u8, 3, 9] {
            g.enter_area(area as usize);
            assert_eq!(g.state.dungeon, Some(area));
            let (tx, ty) = g.player.tile();
            assert_eq!(
                map::area_at(tx, ty),
                Some(area),
                "area {area} start {tx},{ty}"
            );
            g.toggle_map();
            let (w, h) = g.frame_size();
            let mut f = Frame::new(w, h);
            g.draw(&mut f);
            g.map = None;
        }
    }
    /// With the real game files (ADF or WHDLoad): the generated overview
    /// cleans up the areas the player can never reach, and keeps the land.
    #[test]
    fn generated_overview_is_clean_with_amiga_files() {
        let Some(g) = game(Settings::default()) else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let ov = map::Overview::build(&g.world);

        let water = map::Terrain::Water.colour();
        let border = [112, 106, 100];
        let frac = |x0: i64, y0: i64, x1: i64, y1: i64, c: [u8; 3]| {
            let (mut n, mut k) = (0usize, 0usize);
            for y in y0..y1 {
                for x in x0..x1 {
                    n += 1;
                    k += usize::from(ov.at(x, y) == c);
                }
            }
            k as f64 / n as f64
        };
        // South-west ocean and the strip along the west edge: sea.
        assert!(frac(300, 1100, 420, 1450, water) > 0.97, "south-west sea");
        assert!(frac(256, 560, 300, 700, water) > 0.9, "west sea");
        // North-east corner, east of the prison, south-east corner: border land.
        assert!(frac(1700, 20, 2030, 90, border) > 0.9, "north-east");
        assert!(frac(1980, 600, 2047, 1000, border) > 0.9, "east edge");
        // South-east: the mountain rim south of Ganestor, no stray terrain.
        let rocky = |x0: i64, y0: i64, x1: i64, y1: i64| {
            let (mut n, mut k) = (0usize, 0usize);
            for y in y0..y1 {
                for x in x0..x1 {
                    n += 1;
                    let c = ov.at(x, y);
                    k += usize::from(
                        c == border
                            || c == map::Terrain::Mountain.colour()
                            || c == map::Terrain::Rock.colour(),
                    );
                }
            }
            k as f64 / n as f64
        };
        assert!(rocky(1980, 1460, 2047, 1535) > 0.95, "south-east");
        // The west edge south of the northern mountains is all sea, the
        // east edge between the north-east and the south-east is all
        // mountain or border land.
        for y in 500..1500 {
            let c = ov.at(256, y);
            assert!(
                c == water
                    || c == map::Terrain::Shallow.colour()
                    || c == map::Terrain::Sand.colour(),
                "west edge 256,{y}: {c:?}"
            );
        }
        for y in 150..1350 {
            let c = ov.at(2047, y);
            assert!(
                c == border
                    || c == map::Terrain::Mountain.colour()
                    || c == map::Terrain::Rock.colour(),
                "east edge 2047,{y}: {c:?}"
            );
        }
        // The playable land keeps its own terrain: grass and forest near
        // Eralan, the desert, the western sea next to the coast.
        let near_land = frac(560, 640, 760, 760, water);
        assert!(
            near_land < 0.3,
            "land near Eralan turned to water: {near_land}"
        );
        let desert = map::Terrain::Desert.colour();
        assert!(frac(1150, 1050, 1400, 1200, desert) > 0.3, "desert");
    }
}

#[cfg(test)]
mod playtest_fixes_2_tests {
    use super::*;

    fn amiga_game(settings: Settings) -> Option<Game> {
        let dir = std::env::var_os("TOL_AMIGA")?;
        let amiga = tol_amiga::source::AmigaSource::open(Path::new(&dir)).expect("open TOL_AMIGA");
        let world = Overworld::load(&amiga).expect("load Overworld");
        let mut g = Game::new(world, &Args::default(), settings);
        g.saves = None;
        g.settings_path = None;
        g.title = false;
        Some(g)
    }

    #[test]
    fn quest_compass_does_not_overlap_candle_or_status_bar() {
        for w in [320usize, 384, 640, 768] {
            let (cx, cy) = map::quest_compass_centre(w);
            let compass_x = (cx - 6)..=(cx + 6);
            let compass_y = (cy - 6)..=(cy + 6);
            // Status bar occupies y = 0..=8.
            assert!(
                *compass_y.start() > 8,
                "compass overlaps status bar at w={w}"
            );
            // Upgraded health candle is centred at x = w - 10, saucer spanning w - 16..=w - 4.
            let candle_left = w as i64 - 16;
            assert!(
                *compass_x.end() < candle_left,
                "compass right edge {} overlaps candle left {} at w={w}",
                compass_x.end(),
                candle_left
            );
        }
    }

    #[test]
    fn no_serf_or_monster_spawns_on_or_walks_onto_roofs_with_amiga_files() {
        let Some(mut g) = amiga_game(Settings::default()) else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        // Every placement has enclosed roof tiles, and outdoor MonsterGround
        // + PeopleGround must block all of them.
        let mg = MonsterGround {
            world: &g.world,
            inside: None,
            dungeon: false,
        };
        let pg = play::PeopleGround {
            world: &g.world,
            view: (-1, 3),
            player: (0, 0),
        };
        let mut roof_tiles = 0usize;
        for pl in &g.world.placements.list {
            let (w, h) = g.world.piece_size(pl.slot);
            for ly in 0..h {
                for lx in 0..w {
                    let (tx, ty) = ((pl.x + lx) as i64, (pl.y + ly) as i64);
                    if g.world.is_roof(tx, ty) {
                        roof_tiles += 1;
                        assert!(
                            !combat::Ground::open(&mg, tx, ty),
                            "MonsterGround open on roof ({tx},{ty}) in placement {}",
                            pl.slot
                        );
                        let outdoor_person = npcs::Person {
                            slot: 0,
                            x: tx,
                            y: ty,
                            home: (tx, ty),
                            kind: 2,
                            dir: 0,
                            layer: 3,
                            building: -1,
                            gone: false,
                            frame: 0,
                            state: npcs::WANDERING,
                            pc: 0,
                            target: None,
                            steps: 8,
                            sub: (0, 0),
                            flash: 0,
                        };
                        assert_ne!(
                            npcs::Ground::attr(&pg, &outdoor_person, tx, ty),
                            0,
                            "PeopleGround open on roof ({tx},{ty})"
                        );
                    }
                }
            }
        }
        assert!(roof_tiles > 5000, "expected thousands of roof tiles");

        // Run the outdoor spawner in Ganestor (near building 36) for many
        // ticks and verify no spawned monster or townsfolk ever stands on a
        // building roof tile.
        g.state.inside = None;
        g.player.x = 1832 * game::TILE_PX + 4;
        g.player.y = 1430 * game::TILE_PX + 4;
        for _ in 0..600 {
            g.tick(Input::default());
            for m in g.combat.monsters.iter().flatten() {
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        assert!(
                            !g.world.is_roof(m.x + dx, m.y + dy),
                            "monster/serf kind {} on roof at ({},{})",
                            m.kind,
                            m.x + dx,
                            m.y + dy
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn building_doors_enter_and_exit_smoothly_with_amiga_files() {
        let Some(mut g) = amiga_game(Settings::default()) else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        // Test Ganestor Inn (placement 35, south door at lx=7..=10, ly=31):
        // 1) Enter on the right half (lx=9) where layer 1 has a wall at lx=10;
        //    corner assist + mixed threshold slide should pull us cleanly in.
        let p35 = &g.world.placements.list[35];
        let (bx, by) = (p35.x as i64, p35.y as i64);
        g.state.inside = None;
        g.state.exit = None;
        g.player.x = (bx + 9) * game::TILE_PX + 4;
        g.player.y = (by + 33) * game::TILE_PX + 4;
        for _ in 0..80 {
            g.tick(Input { dx: 0, dy: -1 });
        }
        assert_eq!(
            g.state.inside.map(|i| i.placement),
            Some(35),
            "should enter building 36 from right half of 4-tile door"
        );
        assert!(
            g.player.tile().1 <= by + 27,
            "should walk smoothly into the inn room, stuck at {:?}",
            g.player.tile()
        );
        // Walk back out through the south exit.
        for _ in 0..100 {
            g.tick(Input { dx: 0, dy: 1 });
            if g.state.inside.is_none() {
                break;
            }
        }
        assert!(g.state.inside.is_none(), "should exit building 36 cleanly");

        // 2) Enter diagonally Up-Left into south-facing door: exit direction
        //    must still track Up (not Left), so walking right inside does not
        //    prematurely kick the player out.
        g.state.inside = None;
        g.state.exit = None;
        g.player.x = (bx + 9) * game::TILE_PX + 4;
        g.player.y = (by + 33) * game::TILE_PX + 4;
        for _ in 0..25 {
            g.tick(Input { dx: -1, dy: -1 });
            if g.state.inside.is_some() {
                break;
            }
        }
        assert_eq!(g.state.inside.map(|i| i.placement), Some(35));
        assert_eq!(
            g.state.exit.map(|(d, _)| d),
            Some(Facing::Up),
            "diagonal entry into south door must track Facing::Up"
        );

        // 3) East-facing door (placement 3, Piece 8, door at lx=31, ly=23..=26):
        //    enter at bottom half (ly=25) and exit smoothly.
        let p3 = &g.world.placements.list[3];
        let (ex, ey) = (p3.x as i64, p3.y as i64);
        g.state.inside = None;
        g.state.exit = None;
        g.player.x = (ex + 33) * game::TILE_PX + 4;
        g.player.y = (ey + 25) * game::TILE_PX + 4;
        for _ in 0..80 {
            g.tick(Input { dx: -1, dy: 0 });
        }
        assert_eq!(g.state.inside.map(|i| i.placement), Some(3));
        assert!(
            g.player.tile().0 <= ex + 27,
            "should walk smoothly into east-facing building, stuck at {:?}",
            g.player.tile()
        );
        for _ in 0..100 {
            g.tick(Input { dx: 1, dy: 0 });
            if g.state.inside.is_none() {
                break;
            }
        }
        assert!(
            g.state.inside.is_none(),
            "should exit east-facing building cleanly"
        );
    }

    #[test]
    fn player_not_stuck_after_talking_to_seated_barton_with_amiga_files() {
        let Some(mut g) = amiga_game(Settings::default()) else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        // Exact user bug spot: building 36 (placement 35, Ganestor inn),
        // tile (1840, 1402), after Barton (slot 23) has sat down at Place(13)
        // (1837, 1404) on the south bench beside Serf 32 at (1835, 1400).
        g.state.inside = Some(Inside {
            placement: 35,
            layer: 1,
        });
        g.player.x = 1840 * game::TILE_PX + 4;
        g.player.y = 1402 * game::TILE_PX + 4;
        // Seat Barton at Place(13) in building 36, floor 2 (piece layer 1).
        if let Some(barton) = g.people.list.get_mut(23) {
            barton.x = 1837;
            barton.y = 1404;
            barton.building = 36;
            barton.layer = 2;
            barton.state = npcs::STANDING;
            barton.kind = 7;
        }
        // Talk to Barton via the game's Talk action, then close the talk menu.
        g.start_talk(23);
        assert!(
            g.state
                .dialogue
                .as_ref()
                .map(|(s, _)| s.as_str())
                .unwrap_or("")
                .contains("Barton"),
            "expected Barton greeting, got {:?}",
            g.state.dialogue
        );
        g.menu.close();
        // Walk SOUTH out of the 3-tile corridor (x=1839..=1841) past Barton.
        for _ in 0..80 {
            g.tick(Input { dx: 0, dy: 1 });
        }
        assert!(
            g.player.tile().1 >= 1408,
            "player stuck after talking to seated Barton: ended at {:?}",
            g.player.tile()
        );

        // Even if a peaceful NPC stands directly in the middle of the narrow
        // 3-tile corridor (centre at 1840, 1405), holding SOUTH squeezes past.
        g.player.x = 1840 * game::TILE_PX + 4;
        g.player.y = 1402 * game::TILE_PX + 4;
        if let Some(barton) = g.people.list.get_mut(23) {
            barton.x = 1839;
            barton.y = 1404;
        }
        for _ in 0..80 {
            g.tick(Input { dx: 0, dy: 1 });
        }
        assert!(
            g.player.tile().1 >= 1408,
            "player should squeeze past blocking peaceful NPC: ended at {:?}",
            g.player.tile()
        );
    }

    #[test]
    fn candle_renders_at_full_half_low_and_dead() {
        let count_bright_flame = |f: &Frame| -> usize {
            (0..f.h)
                .flat_map(|y| (0..f.w).map(move |x| (x, y)))
                .filter(|&(x, y)| {
                    let i = (y * f.w + x) * 3;
                    f.px[i] >= 245 && f.px[i + 1] >= 200 && f.px[i + 2] >= 150 && y < 48
                })
                .count()
        };
        let mut wax_tops = Vec::new();
        for burned in [0, 32, 55, 65] {
            let mut f = Frame::new(320, 200);
            let cx = f.w - 10;
            draw_candle(&mut f, cx, 18, burned, 6);
            for y in 0..9 {
                for x in 0..f.w {
                    let i = (y * f.w + x) * 3;
                    assert_eq!(
                        &f.px[i..i + 3],
                        &[0, 0, 0],
                        "candle touched status bar at burned={burned}, ({x},{y})"
                    );
                }
            }
            let saucer_i = (52 * f.w + (f.w - 10)) * 3;
            assert!(
                f.px[saucer_i] > 100 && f.px[saucer_i + 1] > 80,
                "missing brass saucer at burned={burned}"
            );
            let top = (18..51)
                .find(|&y| {
                    let i = (y * f.w + (f.w - 12)) * 3;
                    f.px[i] > 150 && f.px[i + 1] > 140 && f.px[i + 2] > 120
                })
                .unwrap_or(51);
            wax_tops.push(top);
            if burned < 65 {
                assert!(
                    count_bright_flame(&f) > 0,
                    "expected lit flame at burned={burned}"
                );
            } else {
                assert_eq!(
                    count_bright_flame(&f),
                    0,
                    "dead candle should not have bright flame"
                );
            }
        }
        assert!(
            wax_tops[0] < wax_tops[1] && wax_tops[1] < wax_tops[2] && wax_tops[2] <= wax_tops[3],
            "wax_tops={wax_tops:?}"
        );
    }

    #[test]
    fn scaled_filtered_modes() {
        let mut f = Frame::new(4, 4);
        f.fill_rect(0, 0, 2, 4, [0, 0, 0]);
        f.fill_rect(2, 0, 2, 4, [255, 255, 255]);
        let off = scaled_filtered(&f, 3, settings::AntiAliasing::Off);
        let sharp = scaled_filtered(&f, 3, settings::AntiAliasing::Sharp);
        let smooth = scaled_filtered(&f, 3, settings::AntiAliasing::Smooth);
        assert_eq!((off.w, off.h), (12, 12));
        assert_eq!((sharp.w, sharp.h), (12, 12));
        assert_eq!((smooth.w, smooth.h), (12, 12));
        let has_mid = |img: &Frame| img.px.iter().any(|&v| v > 0 && v < 255);
        assert!(!has_mid(&off), "Off must keep crisp nearest pixels");
        assert!(
            has_mid(&sharp),
            "Sharp must produce anti-aliased transition pixels"
        );
        assert!(
            has_mid(&smooth),
            "Smooth must produce bilinear transition pixels"
        );
    }

    #[test]
    fn crt_filter_scanlines_and_off() {
        let mut s = settings::Settings::default();
        assert_eq!(s.crt, settings::Crt::Off);
        s.set("crt", "scanlines").unwrap();
        assert_eq!(s.crt, settings::Crt::Scanlines);
        s.set("filter", "crt").unwrap();
        assert_eq!(s.crt, settings::Crt::Crt);
        assert!(s.set("crt", "blur").is_err());
        s.set("crt", "off").unwrap();

        let mut base = Frame::new(8, 6);
        base.px.fill(200);
        let mut off = base.clone();
        apply_crt(&mut off, settings::Crt::Off, 3);
        assert_eq!(off.px, base.px);

        let mut scan = scaled(&base, 3);
        apply_crt(&mut scan, settings::Crt::Scanlines, 3);
        let row = |f: &Frame, y: usize| f.px[y * f.w * 3] as i32;
        // Last output row of each game pixel row is darker.
        assert!(row(&scan, 2) < row(&scan, 1));
        assert_eq!(row(&scan, 0), 200);
        assert_eq!(row(&scan, 1), 200);

        let mut crt = scaled(&base, 3);
        apply_crt(&mut crt, settings::Crt::Crt, 3);
        let corner = crt.px[0] as i32;
        let mid = (crt.h / 2 * crt.w + crt.w / 2) * 3;
        assert!(corner < crt.px[mid] as i32, "vignette darkens corners");
    }

    #[test]
    fn expanded_2x_view_with_amiga_files() {
        let Some(path) = std::env::var_os("TOL_AMIGA") else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let src = tol_amiga::source::AmigaSource::open(Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let mut settings = Settings::default();
        settings.view = settings::View::Full2x;
        settings.fast_travel = settings::FastTravel::All;
        settings.quest_compass = true;
        let mut g = Game::new(world, &Args::default(), settings);
        assert_eq!(g.frame_size(), (640, 400));

        let mut f = Frame::new(640, 400);
        g.draw(&mut f);
        let corner_i = (20 * f.w + 4) * 3;
        assert_eq!(
            &f.px[corner_i..corner_i + 3],
            &[0, 0, 0],
            "pixels outside building interior must be black in 2x view"
        );

        g.travel_to("ganestor");
        g.draw(&mut f);
        let (ww, wh) = g.world.size();
        g.player.x = 0;
        g.player.y = 0;
        g.draw(&mut f);
        g.player.x = ww as i64 - 1;
        g.player.y = wh as i64 - 1;
        g.draw(&mut f);

        g.open_menu(Page::Settings);
        g.draw(&mut f);
        g.menu.stack.clear();
        g.toggle_map();
        g.draw(&mut f);
        g.toggle_map();

        g.settings.view = settings::View::Wide2x;
        assert_eq!(g.frame_size(), (768, 432));
        let mut fw = Frame::new(768, 432);
        g.draw(&mut fw);
    }
}

#[cfg(test)]
mod playtest_fixes_3_tests {
    use super::*;

    fn amiga_game(settings: Settings) -> Option<Game> {
        let dir = std::env::var_os("TOL_AMIGA")?;
        let amiga = tol_amiga::source::AmigaSource::open(Path::new(&dir)).expect("open TOL_AMIGA");
        let world = Overworld::load(&amiga).expect("load Overworld");
        Some(Game::new(world, &Args::default(), settings))
    }

    #[test]
    fn ganestor_castle_north_uses_bank_b_outdoors_with_amiga_files() {
        let Some(mut g) = amiga_game(Settings::default()) else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        // Ganestor castle (slot 18, piece 7) covers x=1888..1952, y=1376..1424.
        let (t, from_piece) = g
            .world
            .tile_with_bank(1920, 1396, None)
            .expect("castle tile");
        assert!(from_piece, "castle tile must report from_piece=true");
        assert!(
            (64..=127).contains(&t),
            "castle courtyard tile {t} is in Bank B range 64..=127"
        );
        // Render outdoors north of Ganestor castle in 2x view; the inner
        // courtyard must not contain bright Bank-A water blue (r=0, g>80, b>180).
        g.settings.view = settings::View::Full2x;
        g.state.inside = None;
        g.player.x = 1920 * game::TILE_PX + 4;
        g.player.y = 1372 * game::TILE_PX + 4;
        let (cam_x, cam_y) = game::camera(
            g.player.x,
            g.player.y,
            g.world.size().0 as i64,
            g.world.size().1 as i64,
            640,
            400,
        );
        let mut f = Frame::new(640, 400);
        g.world.render_view(cam_x, cam_y, None, false, &mut f);
        // Compare the rendered courtyard region outdoors against rendering
        // the exact same layer 0 with Bank B (inside building 18, layer 0).
        let p18_idx = g
            .world
            .placements
            .list
            .iter()
            .position(|p| p.slot == 18)
            .expect("building 18");
        let mut f_bank_b = Frame::new(640, 400);
        g.world.render_view(
            cam_x,
            cam_y,
            Some(Inside {
                placement: p18_idx,
                layer: 0,
            }),
            false,
            &mut f_bank_b,
        );
        for y in 260..390 {
            for x in 200..440 {
                let i = (y * f.w + x) * 3;
                assert_eq!(
                    &f.px[i..i + 3],
                    &f_bank_b.px[i..i + 3],
                    "Ganestor castle courtyard pixel ({x},{y}) outdoors must match Bank B"
                );
            }
        }
    }

    #[test]
    fn ganestor_lake_has_no_green_square_on_map_with_amiga_files() {
        let Some(g) = amiga_game(Settings::default()) else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let ov = map::Overview::build(&g.world);
        let water = map::Terrain::Water.colour();
        let grass = map::Terrain::Grass.colour();
        let forest = map::Terrain::Forest.colour();
        // The middle of the lake west of Ganestor (around x=1650..1725, y=1270..1350).
        let mut green = 0usize;
        let mut total = 0usize;
        for y in 1270..1350 {
            for x in 1650..1725 {
                total += 1;
                let c = ov.at(x, y);
                if c == grass || c == forest {
                    green += 1;
                }
                assert_eq!(c, water, "lake middle ({x},{y}) must be water, got {c:?}");
            }
        }
        assert!(total > 0 && green == 0);
    }

    #[test]
    fn ganestor_inn_basement_lever_triggers_secret_door_with_amiga_files() {
        let Some(mut g) = amiga_game(Settings::default()) else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let p36_idx = g
            .world
            .placements
            .list
            .iter()
            .position(|p| p.slot == 36)
            .expect("building 36");
        let p36 = g.world.placements.list[p36_idx];
        let (bx, by) = (p36.x as i64, p36.y as i64);
        // Place player in Ganestor inn basement (layer 2) just south of lever at (23, 3).
        g.state.inside = Some(Inside {
            placement: p36_idx,
            layer: 2,
        });
        g.player.x = (bx + 23) * game::TILE_PX + 4;
        g.player.y = (by + 5) * game::TILE_PX + 4;

        // Snapshot layer 2 tiles before bumping the lever.
        let before: Vec<u8> = (0..32)
            .flat_map(|ly| (0..32).map(move |lx| (lx, ly)))
            .map(|(lx, ly)| g.world.piece_tile(p36_idx, 2, lx, ly).unwrap())
            .collect();

        // Walk up to bump the lever at local (23, 3).
        for _ in 0..25 {
            g.tick(Input { dx: 0, dy: -1 });
        }

        let after: Vec<u8> = (0..32)
            .flat_map(|ly| (0..32).map(move |lx| (lx, ly)))
            .map(|(lx, ly)| g.world.piece_tile(p36_idx, 2, lx, ly).unwrap())
            .collect();

        assert_ne!(
            before, after,
            "bumping the lever in Ganestor inn basement must open the secret passage"
        );
        // Verify the secret stairs down (Attr::StairsDown) now exist in layer 2.
        let has_stairs_down = (0..32).any(|ly| {
            (0..32).any(|lx| {
                tol_amiga::maps::Attr::from_value(g.world.attr(
                    bx + lx as i64,
                    by + ly as i64,
                    g.state.inside,
                )) == tol_amiga::maps::Attr::StairsDown
            })
        });
        assert!(
            has_stairs_down,
            "secret passage stairs down must appear after pulling the basement lever"
        );
    }

    #[test]
    fn wait_until_night_and_day_command_menu_with_amiga_files() {
        let Some(mut g) = amiga_game(Settings::default()) else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        assert!(!g.combat.night(), "new game starts during daytime");
        // Command menu shows "Wait until night" during daytime in Remastered.
        g.open_menu(Page::Command);
        let idx = g
            .menu
            .top()
            .unwrap()
            .items
            .iter()
            .position(|it| it.label == "Wait until night")
            .expect("Command menu must include 'Wait until night'");
        g.menu.stack.last_mut().unwrap().sel = idx;
        g.menu_nav(menu::Nav::Confirm);
        assert!(g.combat.night(), "should now be night");
        assert_eq!(g.combat.hour(), 13, "nightfall starts at hour 13");
        assert_eq!(
            g.state.message.as_ref().map(|(m, _)| m.as_str()),
            Some("You wait until nightfall.")
        );

        // Verify the Ganestor spy (slot 0x22) is active/unmaskable at night
        // right after using "Wait until night" (hour 13).
        let spy_i = g.people.by_slot(0x22).expect("spy slot 0x22");
        let spy_pos_night = (g.people.list[spy_i].x, g.people.list[spy_i].y);
        assert!(
            g.combat.night() && g.combat.hour() == 13,
            "waiting until night lands at hour 13 (spy at {spy_pos_night:?})"
        );
        // Verify the Ganestor spy quest: learn "Spying" from the Warden,
        // wait until night, and confirm the spy unmasks when asked about Spying.
        {
            use tol_amiga::story as st;
            let mut g2 = amiga_game(Settings::default()).unwrap();
            let k_hk = g2
                .people
                .keywords
                .iter()
                .position(|k| k == "High King")
                .unwrap_or_else(|| {
                    g2.people.keywords.push("High King".into());
                    g2.people.keywords.len() - 1
                });
            g2.do_say(0x35, menu::Say::Ask(k_hk));
            let conf_slot = g2
                .items
                .pack
                .iter()
                .copied()
                .find(|&s| items::base_type(g2.items.slots[s].ty) == st::CONFESSION)
                .expect("confession");
            g2.do_pick(menu::Pick::GiveTo(conf_slot), 0x24);
            let k_spy = g2
                .people
                .keywords
                .iter()
                .position(|k| k == "Spying")
                .expect("learned Spying");
            g2.wait_until_change();
            g2.do_say(0x22, menu::Say::Ask(k_spy));
            assert!(
                g2.plot.as_ref().unwrap().hostile_on_sight(0x22),
                "spy must unmask when asked about Spying after Wait until night (hour {})",
                g2.combat.hour()
            );
        }
        g.open_menu(Page::Command);
        assert!(
            g.menu
                .top()
                .unwrap()
                .items
                .iter()
                .any(|it| it.label == "Wait until day"),
            "Command menu must show 'Wait until day' at night"
        );

        // Select "Wait until day" via menu navigation.
        let day_idx = g
            .menu
            .top()
            .unwrap()
            .items
            .iter()
            .position(|it| it.label == "Wait until day")
            .unwrap();
        g.menu.stack.last_mut().unwrap().sel = day_idx;
        g.menu_nav(menu::Nav::Confirm);
        assert!(!g.combat.night(), "should now be daytime");
        assert_eq!(g.combat.hour(), 3, "daybreak starts at hour 3");
        // The daybreak line follows the nightfall line, which keeps its
        // own time on screen (messages queue).
        let mut seen_daybreak =
            g.state.message.as_ref().map(|(m, _)| m.as_str()) == Some("You wait until daybreak.");
        for _ in 0..MESSAGE_MAX_TICKS * 2 {
            g.tick(Input::default());
            seen_daybreak |= g.state.message.as_ref().map(|(m, _)| m.as_str())
                == Some("You wait until daybreak.");
        }
        assert!(seen_daybreak, "'You wait until daybreak.' is shown");

        // Classic mode keeps the original command menu without the QoL wait entry.
        g.settings = g.settings.with_classic_rules();
        g.open_menu(Page::Command);
        assert!(
            !g.menu
                .top()
                .unwrap()
                .items
                .iter()
                .any(|it| it.label.starts_with("Wait until")),
            "Classic mode should not show Wait until night/day"
        );
    }

    #[test]
    fn switching_all_views_and_anti_aliasing_modes_never_panics_with_amiga_files() {
        let Some(path) = std::env::var_os("TOL_AMIGA") else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let src = tol_amiga::source::AmigaSource::open(Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let mut g = Game::new(world, &Args::default(), Settings::default());
        g.saves = None;
        g.settings_path = None;

        let views = [
            settings::View::Full,
            settings::View::Wide,
            settings::View::Full2x,
            settings::View::Wide2x,
            settings::View::Classic,
        ];
        let aas = [
            settings::AntiAliasing::Off,
            settings::AntiAliasing::Sharp,
            settings::AntiAliasing::Smooth,
        ];

        // 1. Every (from -> to) view transition with both a stale previous-size
        //    frame (reproducing the gamepad repeat transition before frame
        //    resize) and a freshly resized frame across all AA modes.
        for (i, &from) in views.iter().enumerate() {
            for (j, &to) in views.iter().enumerate() {
                g.settings.view = from;
                g.settings.anti_aliasing = aas[(i + j) % aas.len()];
                let (old_w, old_h) = g.frame_size();
                let mut stale = Frame::new(old_w, old_h);

                g.settings.view = to;
                g.title = false;
                g.map = None;
                g.menu.close();
                g.open_menu(menu::Page::Settings);
                g.draw(&mut stale);

                let (w, h) = g.frame_size();
                let mut f = Frame::new(w, h);
                g.draw(&mut f);
            }
        }

        // 2. Every (View, AntiAliasing) pair renders outdoors, indoors, map,
        //    and main menu over Amiga opening art cleanly.
        for &view in &views {
            for &aa in &aas {
                g.settings.view = view;
                g.settings.anti_aliasing = aa;
                let (w, h) = g.frame_size();
                let mut f = Frame::new(w, h);

                g.title = false;
                g.map = None;
                g.menu.close();
                g.state.inside = None;
                g.draw(&mut f);

                g.place_at_start();
                g.draw(&mut f);

                g.toggle_map();
                g.draw(&mut f);
                g.map = None;

                g.show_title();
                g.draw(&mut f);
                g.title = false;
                g.menu.close();

                if aa == settings::AntiAliasing::Sharp {
                    let prescaled = Frame::new(f.w * 2, f.h * 2);
                    assert_eq!(prescaled.px.len(), (w * 2) * (h * 2) * 3);
                }
            }
        }
    }
}

#[cfg(test)]
mod guard_and_message_tests {
    use super::*;

    fn new_game(path: &std::ffi::OsStr) -> Game {
        let src = tol_amiga::source::AmigaSource::open(Path::new(path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let mut g = Game::new(world, &Args::default(), Settings::default());
        g.saves = None;
        g.settings_path = None;
        g.show_title();
        g.new_game(1);
        g
    }

    /// The guard in the basement of Ganestor's castle (slot `$26`, kind
    /// 27) wanders from hour 15 and patrols from hour 0: while it moves,
    /// its sprite goes through several walk frames.
    #[test]
    fn ganestor_basement_guard_walks_with_amiga_files() {
        let Some(path) = std::env::var_os("TOL_AMIGA") else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let mut g = new_game(&path);
        let i = g.people.by_slot(0x26).expect("the basement guard");
        let mut moving_cells = std::collections::BTreeSet::new();
        let mut moves = 0;
        let mut last = (g.people.list[i].x, g.people.list[i].y);
        for _ in 0..520_000u64 {
            // Death now waits for "Load game" instead of restarting, so
            // keep the idle player alive while the guard is watched.
            g.combat.set_health(combat::MAX_HEALTH);
            g.tick(Input::default());
            let p = g.people.list[i];
            if (p.x, p.y) != last {
                moves += 1;
                last = (p.x, p.y);
            }
            if matches!(p.state, npcs::WALKING | 1 | npcs::WANDERING) {
                moving_cells.insert(g.people.sprite_cell(&p));
                assert_eq!(p.kind, npcs::CASTLE_GUARD);
            } else {
                assert_eq!(g.people.sprite_cell(&p), 123, "standing: its own cell");
            }
        }
        assert!(moves > 100, "the guard walks: {moves} steps");
        assert!(
            moving_cells.len() >= 4,
            "the walking guard shows several walk frames: {moving_cells:?}"
        );
    }

    /// Taking the Tablet shows its story text in the bottom bar; the
    /// "added to fast travel" notice for Ganestor on the next tick waits
    /// until the Tablet text has had its full time.
    #[test]
    fn quest_item_text_is_not_cut_short_with_amiga_files() {
        let Some(path) = std::env::var_os("TOL_AMIGA") else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let mut g = new_game(&path);
        for _ in 0..200 {
            g.tick(Input::default());
        }
        let s = g
            .items
            .slots
            .iter()
            .position(|s| s.ty == tol_amiga::story::TABLET)
            .unwrap();
        let it = g.items.slots[s];
        let k = g
            .world
            .placements
            .list
            .iter()
            .position(|q| q.slot as i16 == it.building)
            .unwrap();
        g.state.inside = Some(world::Inside {
            placement: k,
            layer: (it.layer ^ 3) as usize,
        });
        g.player.x = it.x as i64 * 8 + 4;
        g.player.y = it.y as i64 * 8 + 4;
        g.do_pick(menu::Pick::Take, s);
        // Each message shown, with how many ticks it stayed, while the
        // player keeps walking (held movement does not dismiss them).
        let mut seq: Vec<(String, u32)> = Vec::new();
        let note = |seq: &mut Vec<(String, u32)>, m: Option<String>| {
            if let Some(m) = m {
                match seq.last_mut() {
                    Some((last, n)) if *last == m => *n += 1,
                    _ => seq.push((m, 1)),
                }
            }
        };
        note(&mut seq, g.state.message.clone().map(|m| m.0));
        for _ in 0..1500 {
            g.tick(Input { dx: 1, dy: 0 });
            note(&mut seq, g.state.message.clone().map(|m| m.0));
        }
        let texts: Vec<&str> = seq.iter().map(|(m, _)| m.as_str()).collect();
        let pick = texts
            .iter()
            .position(|m| m.starts_with("You pick up the Tablet"))
            .unwrap_or_else(|| panic!("pickup line: {seq:?}"));
        let story = texts
            .iter()
            .position(|m| m.starts_with("Grasping the Tablet"))
            .unwrap_or_else(|| panic!("story line: {seq:?}"));
        let travel = texts
            .iter()
            .position(|m| m.contains("fast travel"))
            .unwrap_or_else(|| panic!("fast travel notice: {seq:?}"));
        assert!(pick < story && story < travel, "in order: {seq:?}");
        for k in [pick, story] {
            let (m, n) = &seq[k];
            assert!(
                *n + 1 >= message_ticks(m),
                "{m:?} stays {} ticks, shown {n}",
                message_ticks(m)
            );
        }
        assert!(message_ticks(texts[story]) > MESSAGE_TICKS);
    }

    /// Bottom-bar messages queue behind the one showing, last long
    /// enough to read, and held movement does not dismiss them.
    #[test]
    fn messages_queue_and_scale_with_length() {
        let mut st = State::default();
        st.say("short");
        assert_eq!(st.message.as_ref().map(|m| m.1), Some(MESSAGE_TICKS));
        let long = "Grasping the Tablet, it begins to vibrate. A deep voice intones, ask of a matter of importance and it will be answered.";
        st.say(long);
        assert_eq!(st.message.as_ref().unwrap().0, "short", "not replaced");
        st.say(long);
        assert_eq!(st.message_queue.len(), 1, "no duplicates");
        st.next_message();
        assert_eq!(st.message.as_ref().unwrap().0, long);
        assert_eq!(st.message.as_ref().unwrap().1, message_ticks(long));
        assert!(message_ticks(long) >= 440);
        assert_eq!(message_ticks(&"x".repeat(1000)), MESSAGE_MAX_TICKS);
        st.next_message();
        assert!(st.message.is_none());
    }
}

#[cfg(test)]
mod day_night_tests {
    use super::*;

    fn amiga_game(settings: Settings) -> Option<Game> {
        let dir = std::env::var_os("TOL_AMIGA")?;
        let amiga = tol_amiga::source::AmigaSource::open(Path::new(&dir)).expect("open TOL_AMIGA");
        let world = Overworld::load(&amiga).expect("load Overworld");
        let mut g = Game::new(world, &Args::default(), settings);
        g.saves = None;
        g.settings_path = None;
        g.title = false;
        Some(g)
    }

    /// Sets the clock to the start of game hour `h`.
    fn set_hour(g: &mut Game, h: u64) {
        g.combat.clock = ((h + 16 - combat::START_HOUR) % 16) * combat::HOUR_TICKS;
        assert_eq!(g.combat.hour(), h);
    }

    fn render(g: &mut Game) -> Frame {
        let (w, h) = g.frame_size();
        let mut f = Frame::new(w, h);
        g.draw(&mut f);
        f
    }

    fn brightness(f: &Frame, y0: usize, y1: usize) -> f64 {
        let mut sum = 0f64;
        let mut n = 0usize;
        for y in y0..y1.min(f.h) {
            for x in 0..f.w {
                let i = (y * f.w + x) * 3;
                sum += (f.px[i] as f64 + f.px[i + 1] as f64 + f.px[i + 2] as f64) / 3.0;
                n += 1;
            }
        }
        sum / n.max(1) as f64
    }

    #[test]
    fn daylight_curve_is_bright_by_day_and_moonlit_at_night() {
        for h in 3..=10 {
            assert_eq!(daylight(h, 0.5), [256, 256, 256], "hour {h} is day");
        }
        assert_eq!(daylight(11, 0.0), [256, 256, 256]);
        let dusk = daylight(12, 0.0);
        assert!(dusk[0] < 256 && dusk[0] > dusk[2], "dusk is warm: {dusk:?}");
        let dawn = daylight(2, 0.0);
        assert!(dawn[0] < 256 && dawn[0] > dawn[2], "dawn is warm: {dawn:?}");
        for h in [13, 14, 15, 0] {
            let n = daylight(h, 0.5);
            assert!(n[2] > n[0] && n[2] > n[1], "night is blue: {n:?}");
            assert!(n[1] >= 100 && n[1] <= 170, "night stays readable: {n:?}");
            // Night is exactly when the game says it is night.
            assert!(!(3..=12).contains(&h));
        }
        // Smooth: the end of each hour meets the start of the next.
        for h in 0..16 {
            assert_eq!(daylight(h, 1.0), daylight((h + 1) % 16, 0.0), "hour {h}");
        }
        let mut f = Frame::new(2, 1);
        f.px = vec![200, 100, 50, 0, 0, 0];
        tint_daylight(&mut f, [256, 256, 256]);
        assert_eq!(f.px, vec![200, 100, 50, 0, 0, 0]);
        tint_daylight(&mut f, daylight(14, 0.0));
        assert!(f.px[0] < 200 && f.px[2] as u32 > 50 * 112 / 256);
        assert_eq!(&f.px[3..], &[0, 0, 0], "black stays black");
    }

    #[test]
    fn status_bar_time_of_day_label_for_every_hour() {
        let want = [
            "Night", "Night", "Dawn", "Morning", "Morning", "Morning", "Morning", "Midday",
            "Midday", "Midday", "Midday", "Midday", "Dusk", "Night", "Night", "Night",
        ];
        for h in 0..16u64 {
            assert_eq!(time_of_day_label(h).0, want[h as usize], "hour {h}");
        }
        assert_eq!(time_of_day_label(16).0, "Night");
    }

    /// Outdoors: night is clearly darker and bluer than day, dusk is in
    /// between; the status bar, candle and message bar keep their colours.
    #[test]
    fn outdoor_night_darkens_world_but_not_hud_with_amiga_files() {
        let settings = Settings {
            view: settings::View::Full,
            ..Settings::default()
        };
        let Some(mut g) = amiga_game(settings) else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        g.state.inside = None;
        g.state.dungeon = None;
        g.player.x = 1833 * 8 + 4;
        g.player.y = 1426 * 8 + 4;
        g.state.message = None;
        set_hour(&mut g, 6);
        let day = render(&mut g);
        set_hour(&mut g, 12);
        let dusk = render(&mut g);
        set_hour(&mut g, 14);
        let night = render(&mut g);
        let (bd, bk, bn) = (
            brightness(&day, 10, 189),
            brightness(&dusk, 10, 189),
            brightness(&night, 10, 189),
        );
        assert!(
            bk < bd * 0.95 && bk > bn,
            "dusk {bk} between day {bd} and night {bn}"
        );
        assert!(bn < bd * 0.7, "night {bn} clearly darker than day {bd}");
        assert!(bn > bd * 0.35, "night {bn} still readable (day {bd})");
        // Blue shift at night: blue falls less than red.
        let chan = |f: &Frame, k: usize| -> f64 {
            let mut s = 0f64;
            for y in 10..189 {
                for x in 0..f.w {
                    s += f.px[(y * f.w + x) * 3 + k] as f64;
                }
            }
            s
        };
        assert!(chan(&night, 2) / chan(&day, 2) > chan(&night, 0) / chan(&day, 0));
        // Status bar identical day vs night (same HP, gold).
        let row = |f: &Frame, y: usize| f.px[y * f.w * 3..(y + 1) * f.w * 3].to_vec();
        // The time label changes, so compare the HP/gold part on the right.
        let right = |f: &Frame| {
            let r = row(f, 3);
            r[(f.w - 80) * 3..].to_vec()
        };
        assert_eq!(right(&day), right(&night), "HP/gold unchanged at night");
        assert_eq!(row(&day, 0), row(&night, 0));
        // Candle area (top right, below the bar) unchanged.
        for y in 18..56 {
            let d = row(&day, y);
            let n = row(&night, y);
            // The candle (saucer cx-6..=cx+6, cx = w-10); the quest compass
            // is off by default.
            assert_eq!(
                &d[(day.w - 14) * 3..(day.w - 5) * 3],
                &n[(night.w - 14) * 3..(night.w - 5) * 3],
                "candle row {y}"
            );
        }
    }

    /// Building interiors and dungeons keep their own light at night.
    #[test]
    fn indoors_and_dungeons_stay_lit_at_night_with_amiga_files() {
        let settings = Settings {
            view: settings::View::Full,
            ..Settings::default()
        };
        let Some(mut g) = amiga_game(settings) else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let i = g
            .world
            .placements
            .list
            .iter()
            .position(|p| p.slot == 16)
            .expect("building 16");
        let pl = g.world.placements.list[i];
        g.state.inside = Some(Inside {
            placement: i,
            layer: 3usize.min(g.world.layers(i).saturating_sub(1)),
        });
        g.player.x = (pl.x as i64 + 8) * 8 + 4;
        g.player.y = (pl.y as i64 + 8) * 8 + 4;
        g.state.message = None;
        set_hour(&mut g, 6);
        let day = render(&mut g);
        set_hour(&mut g, 14);
        let night = render(&mut g);
        let world = |f: &Frame| f.px[10 * f.w * 3..189 * f.w * 3].to_vec();
        assert_eq!(world(&day), world(&night), "interior unchanged at night");

        g.state.inside = None;
        g.enter_area(2);
        assert_eq!(g.state.dungeon, Some(2));
        g.state.message = None;
        set_hour(&mut g, 6);
        let day = render(&mut g);
        set_hour(&mut g, 14);
        let night = render(&mut g);
        assert_eq!(world(&day), world(&night), "dungeon unchanged at night");
    }

    /// At 320 px the place text stops before the time-of-day label, which
    /// stops before HP/gold, in every view.
    #[test]
    fn status_bar_layout_never_overlaps_with_amiga_files() {
        for view in [
            settings::View::Classic,
            settings::View::Full,
            settings::View::Wide,
            settings::View::Full2x,
            settings::View::Wide2x,
        ] {
            let settings = Settings {
                view,
                ..Settings::default()
            };
            let Some(mut g) = amiga_game(settings) else {
                eprintln!("TOL_AMIGA not set; skipped");
                return;
            };
            for h in 0..16u64 {
                set_hour(&mut g, h);
                let f = render(&mut g);
                let status = format!("HP {:2} G{:3}", g.combat.health(), g.items.gold);
                let sx = f.w - (status.len() * 8 + 14);
                let (tod, colour) = time_of_day_label(h);
                let tx0 = sx - (tod.len() * 6 + 10);
                let has = |x0: usize, x1: usize, c: [u8; 3]| {
                    (1..8).any(|y| {
                        (x0..x1).any(|x| {
                            let i = (y * f.w + x) * 3;
                            f.px[i..i + 3] == c
                        })
                    })
                };
                assert!(
                    has(tx0, tx0 + tod.len() * 6, colour),
                    "{view:?} hour {h}: label drawn"
                );
                // Gap between the label and HP is black.
                assert!(
                    !has(tx0 + tod.len() * 6, sx, [255, 255, 255])
                        && !(1..8).any(|y| (tx0 + tod.len() * 6..sx).any(|x| {
                            let i = (y * f.w + x) * 3;
                            f.px[i..i + 3] != [0, 0, 0]
                        })),
                    "{view:?} hour {h}: gap after label"
                );
                // Nothing but black between the (clipped) place text and the label.
                assert!(
                    !(1..8).any(|y| (tx0 - 4..tx0).any(|x| {
                        let i = (y * f.w + x) * 3;
                        f.px[i..i + 3] != [0, 0, 0]
                    })),
                    "{view:?} hour {h}: place text runs into label"
                );
            }
        }
    }
}

#[cfg(test)]
mod playtest_fixes_5_tests {
    use super::*;

    fn place_index(g: &Game, slot: usize) -> usize {
        g.world
            .placements
            .list
            .iter()
            .position(|p| p.slot == slot)
            .expect("building slot")
    }

    fn clear(g: &Game) -> bool {
        body_clear(
            &g.world,
            g.state.inside,
            g.state.dungeon.is_some(),
            g.player.x,
            g.player.y,
        )
    }

    /// Every staircase of every building, walked onto from each side and
    /// every alignment: the landing on the destination floor never
    /// overlaps a wall.
    #[test]
    fn every_staircase_lands_clear_of_walls_with_amiga_files() {
        let Some(_) = std::env::var_os("TOL_AMIGA") else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let mut total = 0;
        let mut bad = Vec::new();
        let mut temple = std::collections::BTreeSet::new();
        let base = map_tests::game(Settings::default()).unwrap();
        // One loaded game, reset before every attempt: loading the game
        // files again for each attempt made this test take many minutes
        // in debug builds.
        let mut g = map_tests::game(Settings::default()).unwrap();
        let (player0, state0, people0) = (g.player, g.state.clone(), g.people.clone());
        let places: Vec<(usize, usize)> = base
            .world
            .placements
            .list
            .iter()
            .enumerate()
            .map(|(i, p)| (i, p.slot))
            .collect();
        for (idx, slot) in places {
            let (w, h) = base.world.piece_size(idx);
            for layer in 0..base.world.layers(idx) {
                for ly in 0..h as i64 {
                    for lx in 0..w as i64 {
                        let p = base.world.placements.list[idx];
                        let (tx, ty) = (p.x as i64 + lx, p.y as i64 + ly);
                        let a = Attr::from_value(base.world.attr_view(
                            tx,
                            ty,
                            Some(Inside {
                                placement: idx,
                                layer,
                            }),
                            false,
                        ));
                        if !matches!(a, Attr::StairsUp | Attr::StairsDown) {
                            continue;
                        }
                        for (dx, dy) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
                            for back in [2, 3] {
                                for off in 0..8 {
                                    g.player = player0;
                                    g.state = state0.clone();
                                    g.people = people0.clone();
                                    let (sx, sy) = (tx - back * dx, ty - back * dy);
                                    g.state.inside = Some(Inside {
                                        placement: idx,
                                        layer,
                                    });
                                    g.state.dungeon = None;
                                    g.state.area = None;
                                    if dx != 0 {
                                        g.player.x = sx * 8 + 4;
                                        g.player.y = sy * 8 + off;
                                    } else {
                                        g.player.x = sx * 8 + off;
                                        g.player.y = sy * 8 + 4;
                                    }
                                    if !clear(&g) {
                                        continue;
                                    }
                                    let before = g.state.inside;
                                    for _ in 0..40 {
                                        g.tick(Input {
                                            dx: dx as i32,
                                            dy: dy as i32,
                                        });
                                        if g.state.inside != before || g.state.area.is_some() {
                                            break;
                                        }
                                    }
                                    if g.state.inside == before || g.state.area.is_some() {
                                        continue;
                                    }
                                    let Some(ins) = g.state.inside else {
                                        continue;
                                    };
                                    total += 1;
                                    if slot == 46 {
                                        temple.insert((layer, ins.layer));
                                    }
                                    if !clear(&g) {
                                        bad.push(format!(
                                            "slot {slot} L{layer} stair ({tx},{ty}) dir {dx},{dy}: landed {:?} L{}",
                                            g.player.tile(),
                                            ins.layer
                                        ));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(total > 300, "stair transitions tried: {total}");
        assert!(bad.is_empty(), "stair landings overlapping walls: {bad:#?}");
        assert!(
            temple.contains(&(1, 0)) && temple.contains(&(0, 1)),
            "{temple:?}"
        );
    }

    /// The Temple of Angor upper floor: after climbing up, the player can
    /// walk away from the stairs.
    #[test]
    fn temple_upper_stairs_do_not_trap_with_amiga_files() {
        let Some(mut g) = map_tests::game(Settings::default()) else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let idx = place_index(&g, 46);
        for off in 0..8 {
            g.state.inside = Some(Inside {
                placement: idx,
                layer: 1,
            });
            g.player.x = 1866 * 8 + 4;
            g.player.y = 339 * 8 + off;
            for _ in 0..40 {
                g.tick(Input { dx: -1, dy: 0 });
                if g.state.inside.map(|i| i.layer) != Some(1) {
                    break;
                }
            }
            assert_eq!(g.state.inside.map(|i| i.layer), Some(0), "climbed up");
            assert!(clear(&g), "landing clear at off {off}");
            // People walking by can block a passage for a while; the
            // trap this checks for is the walls around the stairs.
            for p in g.people.list.iter_mut() {
                p.gone = true;
            }
            // Keep them gone in the story memory too, or the respawn
            // timer brings the living ones back; a respawn count keeps
            // the temple skeletons from returning meanwhile.
            if let Some(plot) = g.plot.as_mut() {
                for s in 0..tol_amiga::objects::OBJECT_SLOTS {
                    plot.m.set_slot8(tol_amiga::story::adf::ALIVE, s, 0);
                    plot.m.set_slot8(tol_amiga::story::adf::RESPAWN, s, 0x7F);
                }
            }
            let start = g.player.tile();
            let mut far = 0;
            for (dx, dy) in [(1, 0), (0, 1), (0, -1), (-1, 0)] {
                let (x0, y0, i0) = (g.player.x, g.player.y, g.state.inside);
                for _ in 0..80 {
                    g.tick(Input { dx, dy });
                }
                if g.state.inside == i0 {
                    let t = g.player.tile();
                    far = far.max((t.0 - start.0).abs() + (t.1 - start.1).abs());
                }
                g.player.x = x0;
                g.player.y = y0;
                g.state.inside = i0;
            }
            assert!(far >= 3, "off {off}: can walk away (far {far})");
        }
    }

    #[test]
    fn quest_compass_exit_on_each_floor_with_amiga_files() {
        let Some(mut g) = map_tests::game(Settings::default()) else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        for slot in [1usize, 18, 36, 46] {
            let idx = place_index(&g, slot);
            let piece = g.world.placements.list[idx].piece;
            let ground = g.world.placements.entry_layer[piece] as usize;
            assert_eq!(ground, 1, "slot {slot} ground floor is layer 1");
            assert_eq!(g.world.layers(idx), 3);
            for layer in 0..3 {
                let ins = Inside {
                    placement: idx,
                    layer,
                };
                g.state.inside = Some(ins);
                let t = g
                    .building_exit_tile(ins)
                    .unwrap_or_else(|| panic!("slot {slot} L{layer}: exit tile"));
                let a = Attr::from_value(g.world.attr_view(t.0, t.1, Some(ins), false));
                let ok = match layer.cmp(&ground) {
                    std::cmp::Ordering::Equal => matches!(a, Attr::Door | Attr::Exit),
                    std::cmp::Ordering::Less => a == Attr::StairsDown,
                    std::cmp::Ordering::Greater => a == Attr::StairsUp,
                };
                // The Ganestor inn upstairs (layer 0) has no stairs; its
                // doors are the way down.
                let ok = ok || (slot == 36 && layer == 0 && a == Attr::Door);
                assert!(ok, "slot {slot} L{layer}: exit {t:?} is {a:?}");
            }
        }
    }

    #[test]
    fn all_three_wall_levers_open_their_passages_with_amiga_files() {
        let Some(mut g) = map_tests::game(Settings::default()) else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let stairs_down = |g: &Game, slot: usize| -> usize {
            let idx = place_index(g, slot);
            let p = g.world.placements.list[idx];
            let (w, h) = g.world.piece_size(idx);
            (0..h as i64)
                .flat_map(|y| (0..w as i64).map(move |x| (x, y)))
                .filter(|&(x, y)| {
                    Attr::from_value(g.world.attr_view(
                        p.x as i64 + x,
                        p.y as i64 + y,
                        Some(Inside {
                            placement: idx,
                            layer: 2,
                        }),
                        false,
                    )) == Attr::StairsDown
                })
                .count()
        };
        for (slot, layer, lx, ly) in [
            (36usize, 2usize, 1847i64, 1395i64),
            (18, 2, 1899, 1379),
            (46, 1, 1863, 347),
        ] {
            let mut g2 = map_tests::game(Settings::default()).unwrap();
            std::mem::swap(&mut g, &mut g2);
            let idx = place_index(&g, slot);
            if slot != 46 {
                assert_eq!(stairs_down(&g, 18) + stairs_down(&g, 36), 0);
            }
            g.state.inside = Some(Inside {
                placement: idx,
                layer,
            });
            g.player.x = lx * 8 + 4;
            g.player.y = (ly + 2) * 8 + 4;
            for _ in 0..40 {
                g.tick(Input { dx: 0, dy: -1 });
            }
            if slot == 46 {
                let opened = (0..32).any(|y| {
                    (0..48).any(|x| {
                        let p = g.world.placements.list[idx];
                        Attr::from_value(g.world.attr_view(
                            p.x as i64 + x,
                            p.y as i64 + y,
                            Some(Inside {
                                placement: idx,
                                layer: 1,
                            }),
                            false,
                        )) == Attr::StairsDown
                    })
                });
                assert!(opened, "temple lever opens its passage");
            } else {
                assert!(stairs_down(&g, 36) > 0, "slot {slot} lever: inn side opens");
                assert!(
                    stairs_down(&g, 18) > 0,
                    "slot {slot} lever: castle side opens"
                );
            }
        }
    }

    #[test]
    fn saved_clock_round_trips_with_amiga_files() {
        let Some(mut g) = map_tests::game(Settings::default()) else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        g.plot_sync_in();
        g.combat.clock = ((13 + 16 - combat::START_HOUR) % 16) * combat::HOUR_TICKS + 321;
        let text = g.snapshot().to_text();
        assert!(text.contains("clock = "));
        let saved = save::SaveGame::from_text(&text).unwrap();
        g.combat.clock = 0;
        g.restore(&saved);
        assert_eq!(g.combat.hour(), 13);
        assert_eq!(g.combat.clock % combat::HOUR_TICKS, 321);
        // Older saves: the hour is only in the story memory, at the
        // WHDLoad or the ADF address.
        for off in ["112e2", "11244"] {
            let old: String = text
                .lines()
                .filter(|l| !l.starts_with("clock = "))
                .map(|l| {
                    if let Some(v) = l.strip_prefix("story = ") {
                        let runs: Vec<&str> = v
                            .split(',')
                            .filter(|r| !r.starts_with("112e2:") && !r.starts_with("11244:"))
                            .collect();
                        format!("story = {},{off}:0d\n", runs.join(","))
                    } else {
                        format!("{l}\n")
                    }
                })
                .collect();
            let saved = save::SaveGame::from_text(&old).unwrap();
            assert_eq!(saved.clock, None);
            g.combat.clock = 0;
            g.restore(&saved);
            assert_eq!(g.combat.hour(), 13, "old save with hour at {off}");
        }
    }

    #[test]
    fn status_bar_place_names_fit_at_320_with_amiga_files() {
        let Some(mut g) = map_tests::game(Settings::default()) else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        // Room left of "Midday"/"Morning" and "HP 99 G 78" at 320 px.
        let status_len = "HP 99 G 78".len();
        let sx = 320usize.saturating_sub(status_len * 8 + 14);
        let tx0 = sx.saturating_sub("Morning".len() * 6 + 10);
        let room = tx0.saturating_sub(6) / 6;
        let check = |g: &Game, want: &str| {
            let name = g.status_place();
            assert_eq!(name, want);
            assert!(name.chars().count() <= room, "{name} fits in {room}");
            assert!(!name.contains("building") && !name.contains("outdoors"));
        };
        g.state.inside = None;
        g.state.dungeon = None;
        for (slot, want) in [(0usize, "Eralan"), (18, "Ganestor"), (28, "Last Hope Inn")] {
            let idx = place_index(&g, slot);
            let p = g.world.placements.list[idx];
            g.player.x = (p.x as i64 + 2) * 8 + 4;
            g.player.y = (p.y as i64 - 3) * 8 + 4;
            check(&g, want);
        }
        for (slot, want) in [
            (0usize, "Eralan Inn"),
            (1, "Eralan Castle"),
            (18, "Ganestor Castle"),
            (28, "Last Hope Inn"),
            (36, "Ganestor Inn"),
            (46, "Temple of Angor"),
            (14, "Shadowpeak"),
        ] {
            let idx = place_index(&g, slot);
            g.state.inside = Some(Inside {
                placement: idx,
                layer: 1,
            });
            check(&g, want);
        }
        g.state.inside = None;
        g.state.dungeon = Some(2);
        check(&g, "Dungeon");
        assert_eq!(fit_words("Last Hope Inn", 13), "Last Hope Inn");
        assert_eq!(fit_words("Last Hope Inn", 12), "Last Hope");
        assert_eq!(fit_words("Last Hope Inn", 8), "Last");
        assert_eq!(fit_words("Ganestor", 8), "Ganestor");
    }
}

#[cfg(test)]
mod crime_frame_tests {
    use super::*;

    fn load(settings: Settings) -> Option<Game> {
        let path = std::env::var_os("TOL_AMIGA")?;
        let src = tol_amiga::source::AmigaSource::open(Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let mut g = Game::new(world, &Args::default(), settings);
        g.saves = None;
        g.settings_path = None;
        g.show_title();
        g.new_game(1);
        Some(g)
    }

    fn place(g: &mut Game, slot: usize, back: i64) {
        let i = g.people.by_slot(slot).unwrap();
        let p = g.people.list[i];
        if p.building < 0 {
            g.state.inside = None;
        } else {
            let pl = g
                .world
                .placements
                .list
                .iter()
                .position(|q| q.slot == p.building as usize)
                .unwrap();
            g.state.inside = Some(Inside {
                placement: pl,
                layer: (p.layer ^ 3) as usize,
            });
        }
        g.state.dungeon = None;
        g.player.x = (p.x + 1) * 8 + 4;
        g.player.y = (p.y + 1 + back) * 8 + 4;
        g.player.facing = Facing::Up;
    }

    fn state(g: &Game, slot: usize) -> u8 {
        g.plot
            .as_ref()
            .unwrap()
            .m
            .slot8(tol_amiga::story::adf::STATE, slot)
    }

    fn alive(g: &Game, slot: usize) -> u8 {
        g.plot
            .as_ref()
            .unwrap()
            .m
            .slot8(tol_amiga::story::adf::ALIVE, slot)
    }

    #[test]
    fn striking_a_townsperson_turns_them_hostile_with_amiga_files() {
        for classic in [true, false] {
            let settings = if classic {
                Settings::classic()
            } else {
                Settings {
                    protect_townspeople: false,
                    ..Settings::default()
                }
            };
            let Some(mut g) = load(settings) else {
                eprintln!("TOL_AMIGA not set; skipped");
                return;
            };
            place(&mut g, 9, 2);
            g.attack();
            assert_eq!(state(&g, 9), 1, "classic {classic}: the struck serf fights");
            let hp0 = g.combat.health();
            for _ in 0..200 {
                g.tick(Input::default());
            }
            assert!(
                g.combat.health() < hp0,
                "classic {classic}: the serf strikes back"
            );
        }
    }

    #[test]
    fn protected_townsfolk_are_not_struck_with_amiga_files() {
        let Some(mut g) = load(Settings::default()) else {
            return;
        };
        place(&mut g, 9, 2);
        g.attack();
        assert_ne!(state(&g, 9), 1);
    }

    #[test]
    fn prison_guard_captures_the_criminal_with_amiga_files() {
        let Some(mut g) = load(Settings::classic()) else {
            return;
        };
        place(&mut g, 33, 3);
        g.attack();
        let mut captured = false;
        for _ in 0..300 {
            g.tick(Input::default());
            if g.state
                .dialogue
                .as_ref()
                .is_some_and(|d| d.0.contains("overpowers"))
            {
                captured = true;
                break;
            }
        }
        assert!(captured, "the guard arrests the player");
        assert_eq!(g.combat.health(), 15);
    }

    #[test]
    fn temple_skeletons_come_back_with_amiga_files() {
        let Some(mut g) = load(Settings::classic()) else {
            return;
        };
        assert!((61..64).all(|s| alive(&g, s) == 0));
        let pl = g
            .world
            .placements
            .list
            .iter()
            .position(|q| q.slot == 46)
            .unwrap();
        g.state.inside = Some(Inside {
            placement: pl,
            layer: 1,
        });
        let p = &g.world.placements.list[pl];
        g.player.x = (p.x as i64 + 6) * 8 + 4;
        g.player.y = (p.y as i64 + 6) * 8 + 4;
        for _ in 0..400 {
            g.tick(Input::default());
        }
        for s in 61..64 {
            assert_eq!(alive(&g, s), 4, "skeleton {s} is back");
            let i = g.people.by_slot(s).unwrap();
            assert!(!g.people.list[i].gone);
            assert_eq!(g.people.list[i].building, 46);
        }
        // Outside the temple nothing comes back.
        let Some(mut g) = load(Settings::classic()) else {
            return;
        };
        for _ in 0..400 {
            g.tick(Input::default());
        }
        assert!((61..64).all(|s| alive(&g, s) == 0));
    }

    #[test]
    fn icon_bar_command_menu_with_amiga_files() {
        let Some(mut g) = load(Settings::classic()) else {
            return;
        };
        assert!(g.icon_bar_menu());
        g.open_menu(Page::Command);
        let labels: Vec<String> = g
            .menu
            .top()
            .unwrap()
            .items
            .iter()
            .map(|i| i.label.clone())
            .collect();
        assert_eq!(
            labels,
            [
                "Talk",
                "Examine",
                "Inventory",
                "Take",
                "Drop",
                "Give",
                "Use",
                "Game options"
            ]
        );
        // Left/Right walk along the icons.
        g.menu_nav(Nav::Right);
        assert_eq!(g.menu.top().unwrap().sel, 1);
        g.menu_nav(Nav::Left);
        g.menu_nav(Nav::Left);
        assert_eq!(g.menu.top().unwrap().sel, 7, "wraps to the disk");
        let mut f = Frame::new(320, 200);
        g.draw(&mut f);
        let pic = g.world.screen_frame.clone().unwrap();
        let hand = g.world.menu_pointer.clone().expect("hand pointer decoded");
        assert_eq!((hand.w, hand.h), (32, 32));
        // The Amiga draws the hand at x = icon * 36 + 30, y = 176, and
        // no box around the icon.
        let matches_hand = |f: &Frame, icon: usize| {
            let x0 = 30 + icon * 36;
            let mut n = 0;
            for y in 0..32 {
                for x in 0..32 {
                    let s = y * 32 + x;
                    if hand.transparent[s] || 176 + y >= 200 {
                        continue;
                    }
                    let d = ((176 + y) * 320 + x0 + x) * 3;
                    if f.px[d..d + 3] == hand.px[s] {
                        n += 1;
                    }
                }
            }
            n
        };
        let visible = (0..32)
            .flat_map(|y| (0..32).map(move |x| (x, y)))
            .filter(|&(x, y)| !hand.transparent[y * 32 + x] && 176 + y < 200)
            .count();
        assert!(visible > 100, "{visible} visible hand pixels");
        assert_eq!(matches_hand(&f, 7), visible, "hand on the disk icon");
        assert!(matches_hand(&f, 0) < visible, "hand not on the mouth");
        // No golden box: the icon's top-left corner pixel is the picture's.
        for icon in [0usize, 7] {
            let (x0, y0, _, _) = Game::FRAME_ICONS[icon];
            let i = (y0 * 320 + x0) * 3;
            if icon == 0 {
                assert_eq!(f.px[i..i + 3], pic.px[i..i + 3], "mouth icon unchanged");
            }
        }
        // Moving back to Talk puts the hand there.
        g.menu_nav(Nav::Right);
        assert_eq!(g.menu.top().unwrap().sel, 0);
        g.draw(&mut f);
        assert_eq!(matches_hand(&f, 0), visible, "hand on the mouth icon");
        g.menu_nav(Nav::Left);
        assert_eq!(g.menu.top().unwrap().sel, 7);
        // The disk opens the game options.
        g.menu_nav(Nav::Confirm);
        assert_eq!(g.menu.top().unwrap().page, Page::Pause);
        g.menu.close();

        // Remastered with the frame on: Wait is offered in the pause menu.
        let s = Settings {
            amiga_frame: true,
            view: settings::View::Classic,
            ..Settings::default()
        };
        let Some(mut g) = load(s) else {
            return;
        };
        g.open_menu(Page::Pause);
        assert!(g
            .menu
            .top()
            .unwrap()
            .items
            .iter()
            .any(|i| i.label.starts_with("Wait until")));
        g.menu.close();

        // Frame off: the text command menu, unchanged.
        let mut s = Settings::classic();
        s.amiga_frame = false;
        let Some(mut g) = load(s) else {
            return;
        };
        assert!(!g.icon_bar_menu());
        g.open_menu(Page::Command);
        let labels: Vec<String> = g
            .menu
            .top()
            .unwrap()
            .items
            .iter()
            .map(|i| i.label.clone())
            .collect();
        assert_eq!(labels[3], "Drop");
        g.menu_nav(Nav::Right);
        assert_eq!(
            g.menu.top().unwrap().sel,
            0,
            "Right does not move the text menu"
        );
    }

    #[test]
    fn amiga_frame_setting_and_render() {
        let mut s = Settings::classic();
        assert!(s.amiga_frame, "Classic preset turns the frame on");
        assert!(!Settings::default().amiga_frame);
        s.set("amiga_frame", "off").unwrap();
        assert!(!s.amiga_frame);
        assert_eq!(s.get("amiga_frame").as_deref(), Some("off"));
        let Some(mut g) = load(Settings::classic()) else {
            return;
        };
        assert!(g.world.screen_frame.is_some(), "TOL.PIC loaded");
        let mut f = Frame::new(320, 200);
        g.draw(&mut f);
        let pic = g.world.screen_frame.clone().unwrap();
        // The bottom icon bar is the picture's.
        for x in (0..320).step_by(7) {
            let i = (195 * 320 + x) * 3;
            assert_eq!(f.px[i..i + 3], pic.px[i..i + 3], "icon bar at {x}");
        }
        // The play window is drawn inside the opening.
        g.settings.amiga_frame = false;
        let mut off = Frame::new(320, 200);
        g.draw(&mut off);
        assert_ne!(off.px, f.px);
    }
}

#[cfg(test)]
mod outdoor_door_tests {
    use super::*;

    fn game() -> Option<Game> {
        let path = std::env::var_os("TOL_AMIGA")?;
        let src = tol_amiga::source::AmigaSource::open(Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let mut g = Game::new(world, &Args::default(), Settings::default());
        g.saves = None;
        g.settings_path = None;
        g.show_title();
        g.new_game(1);
        g.state.inside = None;
        g.menu.close();
        Some(g)
    }

    fn messages(g: &Game) -> Vec<String> {
        g.state
            .message
            .iter()
            .map(|m| m.0.clone())
            .chain(g.state.message_queue.iter().cloned())
            .collect()
    }

    /// `$772C`: the doors outside any building are the dungeon
    /// entrances. The eastern one (x >= 1024) is open; the western one
    /// needs the White Key.
    #[test]
    fn outdoor_doors_lead_to_the_dungeons_with_amiga_files() {
        let Some(mut g) = game() else {
            return;
        };
        // Every door outside the placements, on the outdoor map.
        let (ww, wh) = g.world.size();
        let mut doors = Vec::new();
        for ty in 0..(wh / 8) as i64 {
            for tx in 0..(ww / 8) as i64 {
                if Attr::from_value(g.world.attr_view(tx, ty, None, false)) == Attr::Door
                    && g.world.placement_at(tx, ty).is_none()
                {
                    doors.push((tx, ty));
                }
            }
        }
        assert_eq!(
            doors,
            [
                (863, 925),
                (864, 925),
                (865, 925),
                (866, 925),
                (1095, 1170),
                (1096, 1170),
                (1097, 1170)
            ],
            "the two dungeon entrances"
        );

        // Eastern entrance: open, area 3.
        g.player.x = 1096 * 8 + 4;
        g.player.y = 1172 * 8 + 4;
        for _ in 0..40 {
            g.tick(game::Input { dx: 0, dy: -1 });
        }
        assert_eq!(g.state.dungeon, Some(3), "eastern door leads to area 3");
        assert!(messages(&g)
            .iter()
            .any(|m| m == "You descend into the bowels of the earth."));

        // Western entrance without the key: locked.
        let Some(mut g) = game() else {
            return;
        };
        g.player.x = 864 * 8 + 4;
        g.player.y = 927 * 8 + 4;
        for _ in 0..40 {
            g.tick(game::Input { dx: 0, dy: -1 });
        }
        assert_eq!(g.state.dungeon, None, "western door stays locked");
        assert!(messages(&g).iter().any(|m| m == "The door is locked."));

        // With the White Key: unlocked, area 2, key kept.
        assert!(g.items.receive(items::WHITE_KEY));
        for _ in 0..40 {
            g.tick(game::Input { dx: 0, dy: -1 });
        }
        assert_eq!(g.state.dungeon, Some(2), "western door leads to area 2");
        assert!(g.items.has(items::WHITE_KEY), "the key is not used up");
        let m = messages(&g);
        assert!(
            m.iter()
                .any(|m| m == "Using the White Key, you unlock the door."),
            "{m:?}"
        );
    }
}

#[cfg(test)]
mod wait_town_tests {
    use super::*;

    fn load(settings: Settings) -> Option<Game> {
        let path = std::env::var_os("TOL_AMIGA")?;
        let src = tol_amiga::source::AmigaSource::open(Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let mut g = Game::new(world, &Args::default(), settings);
        g.saves = None;
        g.settings_path = None;
        g.show_title();
        g.new_game(1);
        g.settings.fast_travel = settings::FastTravel::All;
        Some(g)
    }

    fn monster(g: &Game, kind: u8, ty: u8) -> combat::Monster {
        let (px, py) = g.player.tile();
        combat::Monster {
            x: px + 3,
            y: py,
            prev: (px + 3, py),
            kind,
            ty,
            dir: combat::Dir::Down,
            hp: 3,
            frame: 0,
            flash: 0,
            dying: None,
        }
    }

    fn message(g: &Game) -> Option<String> {
        g.state.message.as_ref().map(|(m, _)| m.clone())
    }

    fn person_state(g: &Game, slot: usize) -> u8 {
        g.plot
            .as_ref()
            .unwrap()
            .m
            .slot8(tol_amiga::story::adf::STATE, slot)
    }

    /// Put the player some tiles below placed person slot, facing it.
    fn stand_below(g: &mut Game, slot: usize, back: i64) {
        let i = g.people.by_slot(slot).unwrap();
        let p = g.people.list[i];
        if p.building < 0 {
            g.state.inside = None;
        } else {
            let pl = g
                .world
                .placements
                .list
                .iter()
                .position(|q| q.slot == p.building as usize)
                .unwrap();
            g.state.inside = Some(Inside {
                placement: pl,
                layer: (p.layer ^ 3) as usize,
            });
        }
        g.state.dungeon = None;
        g.player.x = (p.x + 1) * 8 + 4;
        g.player.y = (p.y + 1 + back) * 8 + 4;
        g.player.facing = Facing::Up;
    }

    /// Waiting in town works with the spawned daytime townsfolk (monster
    /// type 9) and the placed guards and serfs around, in Remastered and
    /// in Classic.
    #[test]
    fn waiting_in_town_ignores_peaceful_townsfolk_with_amiga_files() {
        for classic in [false, true] {
            let settings = if classic {
                Settings::classic()
            } else {
                Settings::default()
            };
            for town in [
                "eralan", "treela", "ganestor", "lankwell", "rhyder", "hampton",
            ] {
                let Some(mut g) = load(settings.clone()) else {
                    eprintln!("TOL_AMIGA not set; skipped");
                    return;
                };
                g.travel_to(town);
                assert!(g.state.inside.is_none(), "{town}: outdoors in town");
                for _ in 0..600 {
                    g.tick(Input::default());
                }
                // Peaceful spawned townsfolk beside the player.
                let m = monster(&g, 12, combat::TOWNSFOLK);
                g.combat.monsters = [None; 8];
                g.combat.monsters[0] = Some(m);
                g.combat.crime = None;
                assert!(!g.combat.night());
                let hour = g.combat.hour();
                g.state.message = None;
                g.wait_until_change();
                assert_ne!(g.combat.hour(), hour, "{town} classic {classic}: waits");
                assert!(g.combat.night(), "{town} classic {classic}: night");
                assert_eq!(
                    message(&g).as_deref(),
                    Some("You wait until nightfall."),
                    "{town} classic {classic}"
                );
            }
        }
    }

    /// Spawned townsfolk that turned hostile after a crime, a real
    /// monster, and a placed person made hostile (a struck serf)
    /// still refuse the wait.
    #[test]
    fn waiting_near_hostile_monsters_or_people_is_refused_with_amiga_files() {
        for classic in [false, true] {
            let settings = if classic {
                Settings::classic()
            } else {
                Settings::default()
            };
            // Townsfolk after a crime.
            let Some(mut g) = load(settings.clone()) else {
                eprintln!("TOL_AMIGA not set; skipped");
                return;
            };
            g.travel_to("eralan");
            let m = monster(&g, 12, combat::TOWNSFOLK);
            g.combat.monsters = [None; 8];
            g.combat.monsters[0] = Some(m);
            g.combat.crime = Some(g.player.tile());
            let hour = g.combat.hour();
            g.state.message = None;
            g.wait_until_change();
            assert_eq!(
                g.combat.hour(),
                hour,
                "classic {classic}: hostile townsfolk"
            );
            assert_eq!(message(&g).as_deref(), Some("Not while enemies are near!"));

            // A real monster (type 19).
            let Some(mut g) = load(settings.clone()) else {
                return;
            };
            g.travel_to("treela");
            let m = monster(&g, 2, 19);
            g.combat.monsters = [None; 8];
            g.combat.monsters[0] = Some(m);
            let hour = g.combat.hour();
            g.state.message = None;
            g.wait_until_change();
            assert_eq!(g.combat.hour(), hour, "classic {classic}: monster");
            assert_eq!(message(&g).as_deref(), Some("Not while enemies are near!"));

            // A peaceful serf (slot 9) does not block waiting.
            let Some(mut g) = load(settings.clone()) else {
                return;
            };
            if !classic {
                g.settings.protect_townspeople = false;
            }
            stand_below(&mut g, 9, 2);
            g.combat.monsters = [None; 8];
            assert_ne!(person_state(&g, 9), 1);
            g.state.message = None;
            g.wait_until_change();
            assert_eq!(
                message(&g).as_deref(),
                Some("You wait until nightfall."),
                "classic {classic}: a peaceful serf does not block waiting"
            );

            // A struck serf (slot 9) fights back and blocks waiting.
            let Some(mut g) = load(settings.clone()) else {
                return;
            };
            if !classic {
                g.settings.protect_townspeople = false;
            }
            stand_below(&mut g, 9, 2);
            g.combat.monsters = [None; 8];
            g.attack();
            assert_eq!(person_state(&g, 9), 1, "classic {classic}: the serf fights");
            let hour = g.combat.hour();
            g.state.message = None;
            g.wait_until_change();
            assert_eq!(g.combat.hour(), hour, "classic {classic}: hostile serf");
            assert_eq!(message(&g).as_deref(), Some("Not while enemies are near!"));

            // A struck prison guard (slot 33) fights and blocks waiting.
            let Some(mut g) = load(settings.clone()) else {
                return;
            };
            if !classic {
                g.settings.protect_townspeople = false;
            }
            stand_below(&mut g, 33, 2);
            g.combat.monsters = [None; 8];
            g.attack();
            assert_eq!(
                person_state(&g, 33),
                1,
                "classic {classic}: the guard fights"
            );
            let hour = g.combat.hour();
            g.state.message = None;
            g.wait_until_change();
            assert_eq!(g.combat.hour(), hour, "classic {classic}: hostile guard");
            assert_eq!(message(&g).as_deref(), Some("Not while enemies are near!"));
        }
    }
}

#[cfg(test)]
mod idle_default_tests {
    use super::*;

    /// Idle animations are on in both presets and can still be turned off.
    #[test]
    fn idle_animations_are_on_in_remastered_and_classic() {
        assert!(Settings::default().idle_animations);
        assert!(Settings::classic().idle_animations);
        assert!(Settings::default().with_classic_rules().idle_animations);
        let (off, _) = Settings::parse("[game]\nidle_animations = off\n");
        assert!(!off.idle_animations);
    }
}

#[cfg(test)]
mod missile_sprite_tests {
    use super::*;

    /// The missile icons (arrows 0x23, 0x25, 0x29, 0x2A and rock 0x26)
    /// decode from the player's own files, the same from the WHDLoad
    /// folder and the ADF when both are present.
    #[test]
    fn missile_icons_decode_from_amiga_files() {
        let mut seen: Vec<Vec<[Option<[u8; 3]>; 64]>> = Vec::new();
        let mut paths: Vec<std::path::PathBuf> = Vec::new();
        if let Some(p) = std::env::var_os("TOL_AMIGA") {
            paths.push(p.into());
        }
        for p in [
            "/workspace/tol-work/amiga/TimesOfLore",
            "/workspace/tol-work/adf/disk.adf",
        ] {
            let p = std::path::PathBuf::from(p);
            if p.exists() && !paths.contains(&p) {
                paths.push(p);
            }
        }
        if paths.is_empty() {
            eprintln!("no Amiga files; skipped");
            return;
        }
        for p in paths {
            let src = tol_amiga::source::AmigaSource::open(&p).unwrap();
            let world = Overworld::load(&src).unwrap();
            let icons: Vec<_> = [0x23usize, 0x25, 0x26, 0x29, 0x2A]
                .iter()
                .map(|&i| {
                    let ic = world.icons[i];
                    assert!(
                        ic.iter().any(Option::is_some),
                        "missile icon {i} is empty in {}",
                        p.display()
                    );
                    ic
                })
                .collect();
            seen.push(icons);
        }
        for other in &seen[1..] {
            assert_eq!(&seen[0], other, "missile icons differ between copies");
        }
    }
}

#[cfg(test)]
mod death_flow_tests {
    use super::*;

    fn load(settings: Settings) -> Option<Game> {
        let path = std::env::var_os("TOL_AMIGA")?;
        let src = tol_amiga::source::AmigaSource::open(Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let mut g = Game::new(world, &Args::default(), settings);
        g.saves = None;
        g.settings_path = None;
        g.show_title();
        g.new_game(1);
        Some(g)
    }

    #[test]
    fn death_waits_for_load_instead_of_restarting_with_amiga_files() {
        let Some(mut g) = load(Settings::default()) else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let dir = std::env::temp_dir().join(format!("tol-death-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        g.saves = Some(save::SaveDir(dir.clone()));
        g.save_to(Slot::Quick);
        assert!(g.saves.as_ref().unwrap().exists(Slot::Quick));
        g.combat.set_health(15);
        for _ in 0..3 * game::UPDATE_TICKS {
            g.tick(Input::default());
            if g.combat.dead.is_some() {
                break;
            }
        }
        assert!(g.combat.dead.is_some(), "health 15 kills the player");
        let pos = (g.player.x, g.player.y);
        for _ in 0..600 {
            g.tick(Input::default());
        }
        assert!(g.combat.dead.is_some(), "no automatic restart");
        assert_eq!(
            (g.player.x, g.player.y),
            pos,
            "the body stays where it fell"
        );
        assert_eq!(
            g.menu.top().map(|s| s.page),
            Some(Page::Death),
            "the death choices open once the gravestone shows"
        );
        let labels: Vec<String> = g
            .menu
            .top()
            .unwrap()
            .items
            .iter()
            .map(|i| i.label.clone())
            .collect();
        assert_eq!(&labels[..3], ["Score", "Load game", "Pause game"]);
        assert!(
            labels.iter().any(|l| l == "Main menu"),
            "Remastered adds Main menu"
        );
        // Menu keys while dead open the death choices, not the commands.
        g.menu.close();
        g.open_menu(Page::Command);
        assert_eq!(g.menu.top().map(|s| s.page), Some(Page::Death));
        // Loading brings the player back to life.
        g.death_load();
        assert!(g.combat.dead.is_none(), "load ends the death");
        assert!(g.combat.health() > combat::DEAD_AT);

        // Classic: only Score, Load game and Pause game.
        let mut c = load(Settings::classic()).unwrap();
        c.combat.dead = Some(40);
        c.open_menu(Page::Pause);
        let labels: Vec<String> = c
            .menu
            .top()
            .unwrap()
            .items
            .iter()
            .map(|i| i.label.clone())
            .collect();
        assert_eq!(labels, ["Score", "Load game", "Pause game"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod npc_save_tests {
    use super::*;

    fn load() -> Option<Game> {
        let path = std::env::var_os("TOL_AMIGA")?;
        let src = tol_amiga::source::AmigaSource::open(Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let mut g = Game::new(world, &Args::default(), Settings::default());
        g.saves = None;
        g.settings_path = None;
        g.show_title();
        g.new_game(1);
        Some(g)
    }

    #[test]
    fn npc_schedule_positions_survive_save_and_load_with_amiga_files() {
        let Some(mut g) = load() else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        // Let the schedules run for a while so people are mid-route.
        for _ in 0..3000 {
            g.combat.set_health(combat::MAX_HEALTH);
            g.tick(Input::default());
        }
        let before: Vec<_> = g.people.list.clone();
        let hour = g.people.hour;
        let snap = g.snapshot();
        assert_eq!(snap.people.len(), before.len());
        let text = snap.to_text();
        assert!(text.contains("people = "));
        let parsed = save::SaveGame::from_text(&text).unwrap();
        assert_eq!(parsed.people, snap.people);

        // Disturb everyone, then load.
        for p in g.people.list.iter_mut() {
            p.x += 5;
            p.pc = 0;
        }
        g.restore(&parsed);
        assert_eq!(g.people.list, before, "exact positions and schedule state");
        assert_eq!(g.people.hour, hour);

        // An old save without the new lines still loads, catching up.
        let old: String = text
            .lines()
            .filter(|l| !l.starts_with("people"))
            .collect::<Vec<_>>()
            .join("\n");
        let old = save::SaveGame::from_text(&old).unwrap();
        assert!(old.people.is_empty() && old.people_hour.is_none());
        g.restore(&old);
        assert_eq!(g.people.list.len(), before.len());
    }
}

/// Mouse support: window pixels to the logical frame, and hit tests for
/// the Classic icon bar.
mod mouse {
    use crate::game::{aspect_fit, integer_scale};

    /// Where the logical frame `fw` x `fh` is shown in a `ww` x `wh`
    /// window: top-left and size, as the presenter places it (integer
    /// scale without anti-aliasing, aspect fit otherwise).
    pub fn present_rect(ww: u32, wh: u32, fw: u32, fh: u32, integer: bool) -> (i32, i32, u32, u32) {
        let (dw, dh) = if integer {
            let s = integer_scale(ww, wh, fw, fh);
            (fw * s, fh * s)
        } else {
            aspect_fit(ww, wh, fw, fh)
        };
        (
            (ww as i32 - dw as i32) / 2,
            (wh as i32 - dh as i32) / 2,
            dw,
            dh,
        )
    }

    /// Window pixel to logical frame pixel; `None` in the letterbox.
    pub fn window_to_logical(
        mx: i32,
        my: i32,
        ww: u32,
        wh: u32,
        fw: u32,
        fh: u32,
        integer: bool,
    ) -> Option<(i64, i64)> {
        let (x0, y0, dw, dh) = present_rect(ww, wh, fw, fh, integer);
        if dw == 0 || dh == 0 || mx < x0 || my < y0 {
            return None;
        }
        let (dx, dy) = ((mx - x0) as u64, (my - y0) as u64);
        if dx >= dw as u64 || dy >= dh as u64 {
            return None;
        }
        Some((
            (dx * fw as u64 / dw as u64) as i64,
            (dy * fh as u64 / dh as u64) as i64,
        ))
    }

    /// The icon bar icon (0-7) under a point of the 320x200 Classic
    /// frame. The eight icons sit along the bottom; each owns the span
    /// halfway to its neighbours, from y 168 down.
    pub fn icon_bar_at(x: i64, y: i64, icons: &[(usize, usize, usize, usize); 8]) -> Option<usize> {
        if y < 168 {
            return None;
        }
        let centre = |i: usize| (icons[i].0 + icons[i].2) as i64 / 2;
        for i in 0..8 {
            let left = if i == 0 {
                icons[0].0 as i64 - 12
            } else {
                (centre(i - 1) + centre(i)) / 2
            };
            let right = if i == 7 {
                icons[7].2 as i64 + 12
            } else {
                (centre(i) + centre(i + 1)) / 2
            };
            if x >= left && x < right {
                return Some(i);
            }
        }
        None
    }
}

#[cfg(test)]
mod mouse_tests {
    use super::*;

    #[test]
    fn window_pixels_map_to_the_logical_frame() {
        // 320x200 at 3x in a 960x600 window: no border.
        assert_eq!(
            mouse::window_to_logical(0, 0, 960, 600, 320, 200, true),
            Some((0, 0))
        );
        assert_eq!(
            mouse::window_to_logical(959, 599, 960, 600, 320, 200, true),
            Some((319, 199))
        );
        assert_eq!(
            mouse::window_to_logical(301, 560, 960, 600, 320, 200, true),
            Some((100, 186))
        );
        // Letterboxed: 1000x600 window, integer 3x -> 960x600, 20 px bars.
        assert_eq!(
            mouse::window_to_logical(10, 300, 1000, 600, 320, 200, true),
            None
        );
        assert_eq!(
            mouse::window_to_logical(20, 0, 1000, 600, 320, 200, true),
            Some((0, 0))
        );
        // Aspect fit fills the window.
        assert_eq!(
            mouse::window_to_logical(500, 300, 1000, 600, 320, 200, false),
            Some((160, 100))
        );
        // Pillarboxed aspect fit: 1000x500 -> 800x500, 100 px bars.
        assert_eq!(
            mouse::window_to_logical(50, 250, 1000, 500, 320, 200, false),
            None
        );
        assert_eq!(
            mouse::window_to_logical(100, 0, 1000, 500, 320, 200, false),
            Some((0, 0))
        );
    }

    #[test]
    fn icon_bar_hit_testing() {
        let icons = Game::FRAME_ICONS;
        for (i, &(x0, y0, x1, _)) in icons.iter().enumerate() {
            let cx = ((x0 + x1) / 2) as i64;
            assert_eq!(mouse::icon_bar_at(cx, (y0 + 4) as i64, &icons), Some(i));
        }
        assert_eq!(mouse::icon_bar_at(150, 100, &icons), None, "above the bar");
        assert_eq!(mouse::icon_bar_at(2, 185, &icons), None, "left of the bar");
        assert_eq!(
            mouse::icon_bar_at(318, 185, &icons),
            None,
            "right of the bar"
        );
    }

    #[test]
    fn menu_row_hit_testing() {
        let mut m = Menu::default();
        let items = (0..4)
            .map(|i| menu::Item::new(format!("Item {i}"), menu::Action::Close))
            .collect();
        m.push(Page::Pause, "Paused", items);
        let mut f = Frame::new(320, 200);
        m.draw(&mut f);
        let l = m.layout.expect("layout recorded");
        for r in 0..4 {
            let y = (l.y + 18 + r * 10) as i64;
            assert_eq!(m.row_at((l.x + 10) as i64, y), Some(r));
        }
        assert_eq!(m.row_at((l.x + 10) as i64, (l.y + 5) as i64), None, "title");
        assert!(!m.in_box(0, 0));
        assert!(m.in_box((l.x + 1) as i64, (l.y + 1) as i64));
    }
}

#[cfg(test)]
mod conversation_log_tests {
    use super::*;

    #[test]
    fn conversation_log_records_dedups_and_caps() {
        // Recording rules, without game files.
        let mut log: Vec<String> = Vec::new();
        let note = |log: &mut Vec<String>, line: &str| {
            let line = line.trim();
            if line.is_empty() || line.ends_with(": ...") {
                return;
            }
            if log.last().is_some_and(|l| l == line) {
                return;
            }
            log.push(line.to_string());
            if log.len() > 200 {
                let drop = log.len() - 200;
                log.drain(..drop);
            }
        };
        note(&mut log, "Prior: seek the Urn");
        note(&mut log, "Prior: seek the Urn");
        note(&mut log, "Guard: ...");
        assert_eq!(log, ["Prior: seek the Urn"]);
        for i in 0..250 {
            note(&mut log, &format!("Speaker: line {i}"));
        }
        assert_eq!(log.len(), 200);
        assert_eq!(log.last().unwrap(), "Speaker: line 249");
    }

    #[test]
    fn conversation_log_scrolls_and_round_trips() {
        let mut m = Menu::default();
        let mut items: Vec<menu::Item> = (0..40)
            .map(|i| menu::Item::new(format!("Line {i}"), menu::Action::Close))
            .collect();
        items.push(menu::Item::new("Back", menu::Action::Close));
        m.push(Page::Log, "Conversation log", items);
        let mut f = Frame::new(320, 200);
        m.draw(&mut f);
        for _ in 0..30 {
            m.nav(Nav::Down);
        }
        m.draw(&mut f);
        assert_eq!(m.top().unwrap().sel, 30);
        assert!(m.top().unwrap().top > 0, "the list scrolled");
        for _ in 0..5 {
            m.nav(Nav::Up);
        }
        assert_eq!(m.top().unwrap().sel, 25);

        let g = save::SaveGame {
            conversation: vec!["Prior Kane: seek the Urn".into(), "Smitty: hello".into()],
            ..Default::default()
        };
        let text = g.to_text();
        let back = save::SaveGame::from_text(&text).unwrap();
        assert_eq!(back.conversation, g.conversation);
        let old: String = text
            .lines()
            .filter(|l| !l.starts_with("conversation"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(save::SaveGame::from_text(&old)
            .unwrap()
            .conversation
            .is_empty());
    }

    #[test]
    fn talking_fills_the_conversation_log_with_amiga_files() {
        let Some(path) = std::env::var_os("TOL_AMIGA") else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let src = tol_amiga::source::AmigaSource::open(Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let mut g = Game::new(world, &Args::default(), Settings::default());
        g.saves = None;
        g.settings_path = None;
        g.show_title();
        g.new_game(1);
        g.speak("Prior Kane", "Seek the Urn of the Kings.");
        g.speak("Smitty", "Welcome to the tavern.");
        assert_eq!(
            g.conversation,
            [
                "Prior Kane: Seek the Urn of the Kings.",
                "Smitty: Welcome to the tavern."
            ]
        );
        let snap = g.snapshot();
        g.conversation.clear();
        g.restore(&snap);
        assert_eq!(g.conversation.len(), 2);
        g.open_menu(Page::Pause);
        g.open_menu(Page::Log);
        let labels: Vec<String> = g
            .menu
            .top()
            .unwrap()
            .items
            .iter()
            .map(|i| i.label.clone())
            .collect();
        assert!(labels.iter().any(|l| l.contains("Seek the Urn")));
    }
}

#[cfg(test)]
mod frame_dialogue_tests {
    use super::*;

    fn ink_in(f: &Frame, x0: usize, y0: usize, x1: usize, y1: usize) -> usize {
        let mut n = 0;
        for y in y0..y1.min(f.h) {
            for x in x0..x1.min(f.w) {
                let i = (y * f.w + x) * 3;
                if f.px[i..i + 3] == [68, 40, 24] {
                    n += 1;
                }
            }
        }
        n
    }

    #[test]
    fn classic_frame_dialogue_is_written_on_the_parchment() {
        let Some(path) = std::env::var_os("TOL_AMIGA") else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let src = tol_amiga::source::AmigaSource::open(std::path::Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let mut settings = Settings::default();
        settings.view = settings::View::Classic;
        settings.amiga_frame = true;
        let mut g = Game::new(world, &Args::default(), settings);
        let line = "Prior: Greetings, adventurer. A burden rests heavily upon my heart.";
        g.state.dialogue = Some((line.into(), 200));
        let f = {
            let (w, h) = g.frame_size();
            let mut f = Frame::new(w, h);
            g.draw(&mut f);
            f
        };
        let parchment = ink_in(&f, 40, 132, 270, 162);
        let play = ink_in(&f, 72, 8, 72 + 176, 8 + 96);
        assert!(parchment > 20, "dialogue ink on parchment: {parchment}");
        assert_eq!(play, 0, "dialogue ink left in the play window: {play}");
    }
}

#[cfg(test)]
mod frame_paging_tests {
    use super::*;

    fn classic_game() -> Option<Game> {
        let path = std::env::var_os("TOL_AMIGA")?;
        let src = tol_amiga::source::AmigaSource::open(std::path::Path::new(&path)).unwrap();
        let world = Overworld::load(&src).unwrap();
        let mut settings = Settings::default();
        settings.view = settings::View::Classic;
        settings.amiga_frame = true;
        Some(Game::new(world, &Args::default(), settings))
    }

    fn draw(g: &mut Game) -> Frame {
        let (w, h) = g.frame_size();
        let mut f = Frame::new(w, h);
        g.draw(&mut f);
        f
    }

    fn band(f: &Frame, y0: usize, y1: usize) -> Vec<u8> {
        f.px[y0 * f.w * 3..y1 * f.w * 3].to_vec()
    }

    const LONG: &str = "Prior: Greetings, adventurer. A burden rests heavily upon my heart, and so I humbly request your aid. Two weeks past, a caravan was sent from Rhyder bearing the Foretelling Stones. The caravan was raided by brigands in the north wood and the Stones were lost. Please seek out these brigands and regain the Stones for the kingdom. Will you accept this task?";

    #[test]
    fn classic_frame_page_marker_never_covers_the_status_line() {
        let Some(mut g) = classic_game() else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        for gold in [78u16, 9999, 65535] {
            g.items.gold = gold;
            g.state.dialogue = None;
            let plain = band(&draw(&mut g), 120, 132);
            // Several moments of a multi-page speech, including later pages.
            for left in [1200u32, 900, 600, 300, 60] {
                g.state.dialogue = Some((LONG.into(), left));
                let f = draw(&mut g);
                assert_eq!(
                    band(&f, 120, 132),
                    plain,
                    "status row changed by a paged speech (gold {gold}, {left} ticks left)"
                );
            }
        }
    }

    #[test]
    fn classic_frame_speech_pages_while_the_reply_menu_is_open() {
        let Some(mut g) = classic_game() else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let total =
            (LONG.len() as u32 * play::DIALOGUE_TICKS_PER_CHAR).max(play::DIALOGUE_MIN_TICKS);
        g.state.dialogue = Some((LONG.into(), total));
        g.open_menu(Page::Reply(0));
        assert!(g.world_paused(), "the reply menu holds the world");
        let mut seen: Vec<Vec<u8>> = Vec::new();
        let mut order: Vec<usize> = Vec::new();
        for _ in 0..(total * 3) {
            let text = band(&draw(&mut g), 132, 163);
            let idx = match seen.iter().position(|s| *s == text) {
                Some(i) => i,
                None => {
                    seen.push(text);
                    seen.len() - 1
                }
            };
            if order.last() != Some(&idx) {
                order.push(idx);
            }
            g.tick(Input::default());
            assert!(
                g.state.dialogue.is_some(),
                "speech vanished while the reply menu was open"
            );
        }
        assert!(seen.len() >= 3, "pages shown while waiting: {}", seen.len());
        // Pages advance in order and start over, rather than sticking.
        assert!(order.len() > seen.len(), "pages did not cycle: {order:?}");
        assert_eq!(order[0], 0);
        assert!(
            order.windows(2).all(|w| w[1] == (w[0] + 1) % seen.len()),
            "page order {order:?}"
        );
    }
}
