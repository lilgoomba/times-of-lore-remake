//! `tol`: the unofficial Times of Lore remake, built on the Amiga
//! version. Currently an overworld prototype.
//!
//! The program contains no game data. It reads the user's Amiga disk
//! image (ADF) or installed Amiga files (e.g. a WHDLoad folder).

mod audio;
mod game;
mod menu;
mod qol;
mod romfont;
mod save;
mod settings;
mod travel;
mod world;

use game::{camera, integer_scale, nearest_free, Facing, Free, Input, Player, Terrain};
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
    tol tolview [TOLVIEW OPTIONS]   Run the asset viewer (tolview --help)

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
    --menu <page>         With --screenshot: open a menu (command, pause, save,
                          load, travel, settings, inn)
    --load <slot>         Start from a saved game (1-8, quick or inn)
    --travel <town>       With --screenshot: fast travel first (eralan, lankwell,
                          rhyder, treela, hampton, canestor, lone-inn)
    --save-to <slot>      With --screenshot: save after walking (inn = lodge)
    --classic             Amiga rules: every NES improvement off (not saved)
    --set <key=value>     Override one setting for this run (see settings.ini)
    --config <file>       Settings file (default
                          ~/.config/times-of-lore-remake/settings.ini)
    --settings            Print the settings file path and contents, then exit
    --nes-rom <file>      NES ROM that supplies the music (optional; default:
                          search, see below)
    --song <name>         Play this NES song all the time (title, intro,
                          overworld, dungeon, town, ending, finale)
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

    Music (optional) comes from your own NES cartridge dump, \"Times of Lore
    (USA).nes\": the NES game's soundtrack, played by its own sound driver.
    It is searched in $TOL_ROM, ~/.local/share/times-of-lore-remake/, the
    program's folder and the current folder. Without it the game is silent.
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
    nes_rom: Option<PathBuf>,
    song: Option<tol_nes_music::Song>,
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
            "--frames" => a.frames = val()?.parse().map_err(|e| format!("--frames: {e}"))?,
            "--dump-sprites" => a.dump_sprites = Some(val()?.into()),
            "--buildings" => a.buildings = true,
            "--menu" => a.menu = Some(qol::parse_page(&val()?)?),
            "--travel" => {
                let t = val()?;
                travel::town(&t).ok_or_else(|| format!("unknown town {t:?}"))?;
                a.travel = Some(t);
            }
            "--save-to" => a.save_to = Some(qol::parse_slot(&val()?)?),
            "--load" => a.load = Some(qol::parse_slot(&val()?)?),
            "--classic" => a.classic = true,
            "--set" => {
                let v = val()?;
                let (k, v) = v
                    .split_once('=')
                    .ok_or_else(|| format!("--set {v:?}: expected key=value"))?;
                Settings::default().set(k.trim(), v)?;
                a.sets.push((k.trim().to_string(), v.to_string()));
            }
            "--config" => a.config = Some(val()?.into()),
            "--nes-rom" => a.nes_rom = Some(val()?.into()),
            "--song" => {
                let v = val()?;
                a.song = Some(
                    tol_nes_music::find_song(&v)
                        .ok_or_else(|| format!("--song: unknown song {v:?}"))?,
                )
            }
            "--settings" => a.print_settings = true,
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
/// How long a message stays on screen, in ticks.
const MESSAGE_TICKS: u32 = 150;

/// Where the player is, besides the position: outdoors or in a building.
#[derive(Debug, Clone, Default)]
pub(crate) struct State {
    inside: Option<Inside>,
    message: Option<(String, u32)>,
}

impl State {
    fn say(&mut self, m: impl Into<String>) {
        self.message = Some((m.into(), MESSAGE_TICKS));
    }
}

/// The world as the player's [`Terrain`], applying the door and stairs
/// rules of `AM-GAME` to `state`.
pub(crate) struct WorldTerrain<'a> {
    world: &'a Overworld,
    state: &'a mut State,
}

impl Terrain for WorldTerrain<'_> {
    fn attr(&self, tx: i64, ty: i64) -> u8 {
        self.world.attr(tx, ty, self.state.inside)
    }

    fn trigger(&mut self, attr: Attr, tx: i64, ty: i64) -> bool {
        let w = self.world;
        match attr {
            Attr::Door => {
                // $7718: the door belongs to the placement that contains it.
                let Some(i) = w.placement_at(tx, ty) else {
                    self.state.say("This way is not open yet.");
                    return false;
                };
                let piece = w.placements.list[i].piece;
                if let Some(item) = w.placements.lock_item[piece] {
                    self.state
                        .say(format!("The door is locked (needs item {item:#04x})."));
                    return false;
                }
                let layer = w.placements.entry_layer[piece] as usize;
                if self.state.inside.map(|s| s.placement) != Some(i) {
                    self.state.say("You enter.");
                }
                self.state.inside = Some(Inside {
                    placement: i,
                    layer: layer.min(w.layers(i).saturating_sub(1)),
                });
                true
            }
            Attr::StairsUp | Attr::StairsDown => {
                let Some(ins) = self.state.inside else {
                    // Outdoors these lead to other areas; not handled yet.
                    return true;
                };
                // The game keeps floor = layer ^ 3 and adds or subtracts 1.
                let floor = (ins.layer ^ 3) as i64 + if attr == Attr::StairsUp { 1 } else { -1 };
                let layer = (floor ^ 3) as usize;
                if floor < 0 || layer >= w.layers(ins.placement) {
                    return false;
                }
                self.state.inside = Some(Inside { layer, ..ins });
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
    attack: u32,
    quit: bool,
}

impl Game {
    fn new(world: Overworld, args: &Args, settings: Settings) -> Game {
        let (x, y) = args.pos.unwrap_or(DEFAULT_START);
        let mut state = State::default();
        let free = nearest_free(
            x,
            y,
            256,
            &WorldTerrain {
                world: &world,
                state: &mut state,
            },
        );
        let (x, y) = free.unwrap_or((x, y));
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
            attack: 0,
            quit: false,
        };
        if let Some(slot) = args.load {
            g.load_from(slot);
        }
        g.update_visited();
        g
    }

    /// Where the player is, for the soundtrack.
    pub(crate) fn place(&self) -> audio::Place {
        if self.state.inside.is_some() {
            audio::Place::Town
        } else {
            audio::Place::Overworld
        }
    }

    /// The music settings in effect (they can change in the menu).
    pub(crate) fn music_settings(&self) -> audio::MusicSettings {
        audio::MusicSettings {
            enabled: self.settings.music,
            volume: self.settings.music_volume,
        }
    }

    /// The attack button. Combat is not built yet: the player swings.
    fn attack(&mut self) {
        if self.attack == 0 {
            self.attack = ATTACK_TICKS;
        }
    }

    fn tick(&mut self, input: Input) {
        if self.world_paused() {
            return;
        }
        // Time runs; the player stands while a menu is open.
        self.play_ticks += 1;
        let input = if self.menu.is_open() || self.attack > 0 {
            Input::default()
        } else {
            input
        };
        self.attack = self.attack.saturating_sub(1);
        if self.collision {
            let mut t = WorldTerrain {
                world: &self.world,
                state: &mut self.state,
            };
            self.player
                .step_assisted(input, &mut t, self.settings.corner_assist);
        } else {
            self.player.step(input, &mut Free);
        }
        // Once no tile of the body is in the building's area, the outdoor
        // view returns. (The game uses a timer and the attribute-5 tiles
        // instead; see docs/amiga-notes.md.)
        if let Some(ins) = self.state.inside {
            let (tx, ty) = self.player.tile();
            let overlaps = (-1..=1).any(|dy| {
                (-1..=1).any(|dx| self.world.placement_at(tx + dx, ty + dy) == Some(ins.placement))
            });
            if !overlaps {
                self.state.inside = None;
                self.state.say("You leave.");
            }
        }
        self.update_visited();
        if let Some((_, t)) = &mut self.state.message {
            *t = t.saturating_sub(1);
            if *t == 0 {
                self.state.message = None;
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
        let (vw, vh) = self.settings.view.window();
        if (vw, vh) == (f.w, f.h) {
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
        self.draw_hud(f);
        self.menu.draw(f);
    }

    fn draw_world(&mut self, f: &mut Frame) {
        let p = self.player;
        let inside = self.state.inside;
        let (ww, wh) = self.world.size();
        let (cx, cy) = camera(p.x, p.y, ww as i64, wh as i64, f.w as i64, f.h as i64);
        self.world.render(cx, cy, inside, f);
        if self.show_collision {
            self.draw_collision(f, cx, cy);
        }
        let (_, ty) = p.tile();
        let body_bottom = (ty + 2) * game::TILE_PX;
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
        let p = self.player;
        let inside = self.state.inside;
        f.fill_rect(0, 0, f.w, 9, [0, 0, 0]);
        let place = match inside {
            Some(ins) => {
                let pl = self.world.placements.list[ins.placement];
                format!(
                    "building {} (piece {}) layer {}",
                    pl.slot, pl.piece, ins.layer
                )
            }
            None => match self.here() {
                Some(t) => format!("outdoors, {}", t.name),
                None => "outdoors".into(),
            },
        };
        let (tx, ty) = p.tile();
        let hud = format!(
            "{tx},{ty}  {place}{}",
            if self.collision { "" } else { "  FREE" }
        );
        f.text(2, 1, &hud, [255, 255, 255]);
        if let Some((m, _)) = &self.state.message {
            let y = f.h - 10;
            f.fill_rect(0, y - 1, f.w, 10, [0, 0, 0]);
            f.text(2, y, m, [255, 230, 150]);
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
                let a = self
                    .world
                    .attr(wx.div_euclid(8), wy.div_euclid(8), self.state.inside);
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

/// Which CHARACT sprite cell to show for a facing and walk counter, and
/// whether to mirror it. Each CHARACT file has 20 cells: four-frame walk
/// cycles facing down (0-3), up (4-7), right (8-11) and left (12-15), then
/// four attack poses (16-19). Read off the sprite sheet, not from code.
fn sprite_cell(f: Facing, walk: u32) -> (usize, bool) {
    let step = (walk / 5) as usize % 4;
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

fn message_frame(lines: &[String]) -> Frame {
    let mut f = Frame::new(game::VIEW_W * 2, game::VIEW_H * 2);
    f.text(8, 8, "Times of Lore remake - tol", [255, 220, 120]);
    for (i, l) in lines.iter().enumerate() {
        f.text(8, 24 + i * 10, l, [220, 220, 220]);
    }
    f.text(8, f.h - 14, "Press Esc to quit.", [160, 160, 160]);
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
        let (_, rom, status) = audio::load_rom(args.nes_rom.as_deref());
        match rom {
            Some(p) => println!("NES ROM:     {} ({status})", p.display()),
            None => println!("NES ROM:     {status}"),
        }
        return if loaded.world.is_some() {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(2)
        };
    }
    let Loaded {
        world, messages, ..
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
                match args.save_to {
                    Some(Slot::Inn) => g.lodge(),
                    Some(slot) => g.save_to(slot),
                    None => {}
                }
                if let Some(p) = args.menu {
                    if matches!(p, Page::Pause | Page::Command) {
                        g.open_menu(p);
                    } else {
                        g.open_menu(Page::Pause);
                        g.open_menu(p);
                    }
                }
                let (w, h) = g.frame_size();
                let mut f = Frame::new(w, h);
                g.draw(&mut f);
                f
            }
            None => message_frame(&messages),
        };
        let scale = args.scale.unwrap_or(1) as usize;
        if let Err(e) = scaled(&frame, scale).save_png(out) {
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
    let (driver, _, status) = audio::load_rom(args.nes_rom.as_deref());
    eprintln!("tol: music: {status}");
    let music = audio::Jukebox::new(
        driver,
        audio::MusicSettings {
            enabled: settings.music,
            volume: settings.music_volume,
        },
    );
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
    pad: Input,
    stick: (i16, i16),
}

impl Controls {
    fn input(&self) -> Input {
        const DEAD: i16 = 12000;
        let axis = |neg: bool, pos: bool, pad: i32, stick: i16| {
            let k = i32::from(pos) - i32::from(neg);
            let s = if stick < -DEAD {
                -1
            } else if stick > DEAD {
                1
            } else {
                0
            };
            (k + pad + s).signum()
        };
        Input {
            dx: axis(self.left, self.right, self.pad.dx, self.stick.0),
            dy: axis(self.up, self.down, self.pad.dy, self.stick.1),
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
        };
        (m, warnings)
    }
}

fn run_window(
    mut game: Option<Game>,
    messages: &[String],
    settings: &Settings,
    jukebox: audio::Jukebox,
    forced_song: Option<tol_nes_music::Song>,
) -> Result<(), String> {
    use sdl2::controller::{Axis, Button};
    use sdl2::event::Event;
    use sdl2::keyboard::Keycode;
    use sdl2::pixels::PixelFormatEnum;
    use sdl2::video::FullscreenType;

    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let gc = sdl.game_controller().ok();
    let mut pads = Vec::new();
    let (vw, vh) = settings.view.frame_size();
    let scale = settings.scale;
    let mut window = video.window("Times of Lore remake", vw as u32 * scale, vh as u32 * scale);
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
    let (mut music, audio_msg) = audio::Music::open(&sdl, jukebox);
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
    let (mut fw, mut fh) = size(&game);
    let mut frame = Frame::new(fw, fh);
    let mut texture = tc
        .create_texture_streaming(PixelFormatEnum::RGB24, fw as u32, fh as u32)
        .map_err(|e| e.to_string())?;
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
                    if g.menu.is_open() {
                        if let Some(n) = nav(k) {
                            g.menu_nav(n);
                        }
                        continue;
                    }
                    if repeat {
                        continue;
                    }
                    if keys.pause.contains(&k) {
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
                    if let Some(gc) = &gc {
                        if let Ok(p) = gc.open(which) {
                            pads.push(p);
                        }
                    }
                }
                Event::ControllerButtonDown { button, .. }
                | Event::ControllerButtonUp { button, .. } => {
                    let down = matches!(ev, Event::ControllerButtonDown { .. });
                    let v = i32::from(down);
                    match button {
                        Button::DPadLeft => ctl.pad.dx = -v,
                        Button::DPadRight => ctl.pad.dx = v,
                        Button::DPadUp => ctl.pad.dy = -v,
                        Button::DPadDown => ctl.pad.dy = v,
                        _ => {}
                    }
                    let Some(g) = &mut game else { continue };
                    if !down {
                        continue;
                    }
                    // NES layout (QoL item 3): A attack, B command menu,
                    // Start pause / game options.
                    if g.menu.is_open() {
                        let n = match button {
                            Button::DPadUp => Some(Nav::Up),
                            Button::DPadDown => Some(Nav::Down),
                            Button::DPadLeft => Some(Nav::Left),
                            Button::DPadRight => Some(Nav::Right),
                            Button::A => Some(Nav::Confirm),
                            Button::B | Button::Start => Some(Nav::Back),
                            _ => None,
                        };
                        if let Some(n) = n {
                            g.menu_nav(n);
                        }
                    } else {
                        match button {
                            Button::A => g.attack(),
                            Button::B => g.open_menu(Page::Command),
                            Button::Start => g.open_menu(Page::Pause),
                            _ => {}
                        }
                    }
                }
                Event::ControllerAxisMotion { axis, value, .. } => match axis {
                    Axis::LeftX => ctl.stick.0 = value,
                    Axis::LeftY => ctl.stick.1 = value,
                    _ => {}
                },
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
        // The view setting may have changed in the menu.
        if size(&game) != (fw, fh) {
            (fw, fh) = size(&game);
            frame = Frame::new(fw, fh);
            texture = tc
                .create_texture_streaming(PixelFormatEnum::RGB24, fw as u32, fh as u32)
                .map_err(|e| e.to_string())?;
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
        music.set(Some(forced_song.unwrap_or(place.song())), music_settings);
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
        texture
            .update(None, &img.px, img.w * 3)
            .map_err(|e| e.to_string())?;
        canvas.set_draw_color(sdl2::pixels::Color::RGB(0, 0, 0));
        canvas.clear();
        let (ww, wh) = canvas.output_size()?;
        let s = integer_scale(ww, wh, img.w as u32, img.h as u32);
        let (dw, dh) = (img.w as u32 * s, img.h as u32 * s);
        let dst = sdl2::rect::Rect::new(
            (ww as i32 - dw as i32) / 2,
            (wh as i32 - dh as i32) / 2,
            dw,
            dh,
        );
        canvas.copy(&texture, None, dst)?;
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

    #[test]
    fn rejects_bad_options() {
        assert!(parse_args(&argv("--bogus")).is_err());
        assert!(parse_args(&argv("--rom x.nes")).is_err());
        assert!(parse_args(&argv("--pos 3")).is_err());
        assert!(parse_args(&argv("--scale 0")).is_err());
        assert!(parse_args(&argv("--amiga")).is_err());
        assert!(parse_args(&argv("--song nope")).is_err());
    }

    #[test]
    fn parses_music_options() {
        let a = parse_args(&argv("--nes-rom tol.nes --song town"))
            .unwrap()
            .unwrap();
        assert_eq!(a.nes_rom, Some(PathBuf::from("tol.nes")));
        assert_eq!(a.song, Some(tol_nes_music::songs::TOWN));
    }

    #[test]
    fn controls_merge() {
        let mut c = Controls {
            left: true,
            ..Default::default()
        };
        assert_eq!(c.input(), Input { dx: -1, dy: 0 });
        c.stick = (0, 30000);
        assert_eq!(c.input(), Input { dx: -1, dy: 1 });
        c.right = true;
        c.left = false;
        c.pad.dx = -1;
        assert_eq!(c.input().dx, 0);
    }

    #[test]
    fn sprite_cells_cycle() {
        assert_eq!(sprite_cell(Facing::Down, 0), (0, false));
        assert_eq!(sprite_cell(Facing::Right, 6), (9, false));
        assert_eq!(sprite_cell(Facing::Left, 19), (15, false));
        assert_eq!(sprite_cell(Facing::Up, 20), (4, false));
    }
}
