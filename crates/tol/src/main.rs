//! `tol`: scrolling overworld prototype of the unofficial Times of Lore
//! remake. Amiga graphics; NES map layout and collision available.
//!
//! The program contains no game data. It reads the user's Amiga disk
//! image (required) and NES ROM (optional, for the NES layouts).

mod game;
mod romfont;
mod translate;
mod world;

use game::{camera, integer_scale, nearest_free, Facing, Input, Player, VIEW_H, VIEW_W};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use world::{Frame, Layout, Overworld};

const HELP: &str = "\
tol - Times of Lore remake: overworld prototype

USAGE:
    tol [OPTIONS]
    tol tolview [TOLVIEW OPTIONS]   Run the asset viewer (tolview --help)

OPTIONS:
    --amiga <path>        Amiga disk image (.adf) or folder with the game files
                          (also --adf; default: search, see below)
    --rom <path>          NES ROM (optional; enables the NES layouts)
    --layout <name>       amiga (default), nes, nes-original
    --pos <x,y>           Start position in world pixels
    --character <0-2>     Amiga player character sprite set
    --scale <n>           Initial window scale (default 3)
    --free                Ignore collision (walk anywhere)
    --show-collision      Mark blocked ground in red
    --info                Print what was found, then exit (2 if files missing)
    --screenshot <file>   Render one frame to a PNG and exit (no window)
    --walk <dx,dy>        With --screenshot: walk this way first...
    --frames <n>          ...for n ticks (50 per second)
    -h, --help            Print this help
    -V, --version         Print the version and exit

KEYS:
    Arrows / WASD / gamepad   walk        Tab   next layout
    1 2 3   character         C     collision on/off
    F1      show collision    F12   save screenshot
    Esc     quit

FILES:
    The Amiga files are searched in $TOL_AMIGA,
    ~/.local/share/times-of-lore-remake/amiga/, the program's folder and the
    current folder. The NES ROM in $TOL_ROM, ~/.local/share/times-of-lore-remake/,
    the program's folder and the current folder.
";

#[derive(Debug, Default)]
struct Args {
    amiga: Option<PathBuf>,
    rom: Option<PathBuf>,
    layout: Option<Layout>,
    pos: Option<(i64, i64)>,
    character: usize,
    scale: Option<u32>,
    free: bool,
    show_collision: bool,
    info: bool,
    screenshot: Option<PathBuf>,
    walk: Input,
    frames: u32,
    dump_sprites: Option<PathBuf>,
}

fn pair(s: &str) -> Result<(i64, i64), String> {
    let (a, b) = s
        .split_once(',')
        .ok_or_else(|| format!("expected x,y, got {s:?}"))?;
    let p = |v: &str| v.trim().parse::<i64>().map_err(|e| format!("{v:?}: {e}"));
    Ok((p(a)?, p(b)?))
}

fn parse_layout(s: &str) -> Result<Layout, String> {
    match s {
        "amiga" => Ok(Layout::Amiga),
        "nes" => Ok(Layout::Nes),
        "nes-original" | "nes-orig" => Ok(Layout::NesOriginal),
        _ => Err(format!("unknown layout {s:?} (amiga, nes, nes-original)")),
    }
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
            "--rom" => a.rom = Some(val()?.into()),
            "--layout" => a.layout = Some(parse_layout(&val()?)?),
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
            "--frames" => a.frames = val()?.parse().map_err(|e| format!("--frames: {e}"))?,
            "--dump-sprites" => a.dump_sprites = Some(val()?.into()),
            other => return Err(format!("unknown option {other:?}")),
        }
    }
    Ok(Some(a))
}

/// Where the files are, and what went wrong loading them.
struct Loaded {
    world: Option<Overworld>,
    amiga_path: Option<PathBuf>,
    rom_path: Option<PathBuf>,
    messages: Vec<String>,
}

fn load(args: &Args) -> Loaded {
    let mut messages = Vec::new();
    let rom_search = tol_rom::rom_locator::locate(args.rom.as_deref());
    let mut rom = None;
    if let Some(p) = &rom_search.found {
        match tol_rom::ines::Rom::load(p) {
            Ok(Ok(r)) => rom = Some(r),
            Ok(Err(e)) => messages.push(format!("NES ROM {}: {e:?}", p.display())),
            Err(e) => messages.push(format!("NES ROM {}: {e}", p.display())),
        }
    }
    let (amiga_path, searched) = tol_amiga::source::locate(args.amiga.as_deref());
    let mut world = None;
    match &amiga_path {
        None => {
            messages.push("No Times of Lore (Amiga) disk image found.".into());
            messages.push(String::new());
            messages.push("Start tol with your disk image, e.g.".into());
            messages.push("  tol --amiga \"Times of Lore.adf\"".into());
            messages.push("or put the .adf into one of these folders:".into());
            for d in &searched {
                messages.push(format!("  {}", d.display()));
            }
            messages.push(String::new());
            messages.push("An NES ROM (optional) adds the NES layouts.".into());
            messages.push("This program includes no game data.".into());
        }
        Some(p) => match tol_amiga::source::AmigaSource::open(p) {
            Err(e) => messages.push(format!("Amiga files {}: {e}", p.display())),
            Ok(src) => match Overworld::load(&src, rom.as_ref()) {
                Ok(w) => world = Some(w),
                Err(e) => messages.push(format!("Amiga files {}: {e}", p.display())),
            },
        },
    }
    if rom.is_none() && world.is_some() {
        messages.push("No NES ROM found: only the Amiga layout is available.".into());
    }
    Loaded {
        world,
        amiga_path,
        rom_path: rom.as_ref().and(rom_search.found.clone()),
        messages,
    }
}

/// Default start positions (feet, world pixels), searched outwards for a
/// free spot. Amiga: the road south of a castle gate; NES: the gate of
/// the walled town west of the rivers.
fn default_start(layout: Layout) -> (i64, i64) {
    match layout {
        Layout::Amiga => (5300, 4900),
        _ => (2690, 3700),
    }
}

struct Game {
    world: Overworld,
    layout: Layout,
    /// One player per map: [Amiga, NES].
    players: [Player; 2],
    character: usize,
    collision: bool,
    show_collision: bool,
}

impl Game {
    fn new(world: Overworld, args: &Args) -> Game {
        let mut layout = args.layout.unwrap_or(Layout::Amiga);
        if layout.needs_nes() && !world.has_nes() {
            eprintln!("tol: no NES ROM, using the Amiga layout");
            layout = Layout::Amiga;
        }
        let mut g = Game {
            world,
            layout,
            players: [Player::new(0, 0); 2],
            character: args.character,
            collision: !args.free,
            show_collision: args.show_collision,
        };
        for (i, l) in [Layout::Amiga, Layout::Nes].into_iter().enumerate() {
            let (x, y) = match args.pos {
                Some(p) if (l == Layout::Amiga) == (layout == Layout::Amiga) => p,
                _ => default_start(l),
            };
            let w = &g.world;
            let free = if l.needs_nes() && !w.has_nes() {
                None
            } else {
                nearest_free(x, y, 2048, &|px, py| w.walkable(l, px, py))
            };
            g.players[i] = Player::new(free.map_or(x, |p| p.0), free.map_or(y, |p| p.1));
        }
        g
    }

    fn player(&mut self) -> &mut Player {
        &mut self.players[usize::from(self.layout != Layout::Amiga)]
    }

    fn next_layout(&mut self) {
        let mut l = self.layout.next();
        while l.needs_nes() && !self.world.has_nes() {
            l = l.next();
        }
        self.layout = l;
    }

    fn tick(&mut self, input: Input) {
        let (layout, collision) = (self.layout, self.collision);
        let p = self.players[usize::from(layout != Layout::Amiga)];
        let mut p2 = p;
        {
            let w = &self.world;
            let walk = |x: i64, y: i64| !collision || w.walkable(layout, x, y);
            p2.step(input, &walk);
        }
        *self.player() = p2;
    }

    fn draw(&mut self, f: &mut Frame) {
        let p = *self.player();
        let (ww, wh) = self.world.size(self.layout);
        let (cx, cy) = camera(p.x, p.y - 12, ww as i64, wh as i64, f.w as i64, f.h as i64);
        self.world.render(self.layout, cx, cy, f);
        if self.show_collision {
            self.draw_collision(f, cx, cy);
        }
        if let Some(cells) = self.world.players.get(self.character) {
            let (idx, mirror) = sprite_cell(p.facing, p.walk);
            if let Some(s) = cells.get(idx.min(cells.len().saturating_sub(1))) {
                let sx = p.x - cx - s.w as i64 / 2;
                let sy = p.y - cy - s.bottom() as i64;
                self.world.draw_sprite(f, s, sx, sy, mirror);
            }
        } else {
            // No sprite file: a marker at the feet.
            f.fill_rect(
                (p.x - cx - 4).max(0) as usize,
                (p.y - cy - 8).max(0) as usize,
                8,
                8,
                [255, 255, 0],
            );
        }
        f.fill_rect(0, 0, f.w, 9, [0, 0, 0]);
        let hud = format!(
            "{}  {},{}{}",
            self.layout.name(),
            p.x,
            p.y,
            if self.collision { "" } else { "  FREE" }
        );
        f.text(2, 1, &hud, [255, 255, 255]);
    }

    fn draw_collision(&self, f: &mut Frame, cx: i64, cy: i64) {
        for y in 0..f.h {
            for x in 0..f.w {
                let (wx, wy) = (cx + x as i64, cy + y as i64);
                if (wx + wy) % 4 == 0 && !self.world.walkable(self.layout, wx, wy) {
                    f.put(x, y, [255, 0, 0]);
                }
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

fn message_frame(lines: &[String]) -> Frame {
    let mut f = Frame::new(VIEW_W * 2, VIEW_H * 2);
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
    println!("NES ROM:     {}", show(&l.rom_path));
    if let Some(w) = &l.world {
        let (aw, ah) = w.size(Layout::Amiga);
        println!(
            "Amiga world: {aw}x{ah} px, {} player sprite sets",
            w.players.len()
        );
        if w.has_nes() {
            println!("NES world:   8192x8192 px");
        }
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
    let mut game = world.map(|w| Game::new(w, &args));
    if let Some(out) = &args.screenshot {
        let frame = match &mut game {
            Some(g) => {
                for _ in 0..args.frames {
                    g.tick(args.walk);
                }
                let mut f = Frame::new(VIEW_W, VIEW_H);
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
    match run_window(game, &messages, args.scale.unwrap_or(3)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("tol: {e}");
            ExitCode::from(1)
        }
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

fn run_window(mut game: Option<Game>, messages: &[String], scale: u32) -> Result<(), String> {
    use sdl2::controller::{Axis, Button};
    use sdl2::event::Event;
    use sdl2::keyboard::Keycode;
    use sdl2::pixels::PixelFormatEnum;

    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let gc = sdl.game_controller().ok();
    let mut pads = Vec::new();
    let window = video
        .window(
            "Times of Lore remake",
            VIEW_W as u32 * scale,
            VIEW_H as u32 * scale,
        )
        .position_centered()
        .resizable()
        .build()
        .map_err(|e| e.to_string())?;
    let mut canvas = window
        .into_canvas()
        .present_vsync()
        .build()
        .map_err(|e| e.to_string())?;
    let tc = canvas.texture_creator();
    let mut events = sdl.event_pump()?;
    let msg = message_frame(messages);
    let mut frame = Frame::new(VIEW_W, VIEW_H);
    let (fw, fh) = if game.is_some() {
        (VIEW_W, VIEW_H)
    } else {
        (msg.w, msg.h)
    };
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
            match ev {
                Event::Quit { .. } => break 'main,
                Event::KeyDown {
                    keycode: Some(k),
                    repeat,
                    ..
                } => match k {
                    Keycode::Escape => break 'main,
                    Keycode::Left | Keycode::A => ctl.left = true,
                    Keycode::Right | Keycode::D => ctl.right = true,
                    Keycode::Up | Keycode::W => ctl.up = true,
                    Keycode::Down | Keycode::S => ctl.down = true,
                    _ if repeat => {}
                    Keycode::Tab => {
                        if let Some(g) = &mut game {
                            g.next_layout();
                        }
                    }
                    Keycode::Num1 | Keycode::Num2 | Keycode::Num3 => {
                        if let Some(g) = &mut game {
                            g.character = match k {
                                Keycode::Num1 => 0,
                                Keycode::Num2 => 1,
                                _ => 2,
                            };
                        }
                    }
                    Keycode::C => {
                        if let Some(g) = &mut game {
                            g.collision = !g.collision;
                        }
                    }
                    Keycode::F1 => {
                        if let Some(g) = &mut game {
                            g.show_collision = !g.show_collision;
                        }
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
                },
                Event::KeyUp {
                    keycode: Some(k), ..
                } => match k {
                    Keycode::Left | Keycode::A => ctl.left = false,
                    Keycode::Right | Keycode::D => ctl.right = false,
                    Keycode::Up | Keycode::W => ctl.up = false,
                    Keycode::Down | Keycode::S => ctl.down = false,
                    _ => {}
                },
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
                        Button::Back if down => {
                            if let Some(g) = &mut game {
                                g.next_layout();
                            }
                        }
                        _ => {}
                    }
                }
                Event::ControllerAxisMotion { axis, value, .. } => match axis {
                    Axis::LeftX => ctl.stick.0 = value,
                    Axis::LeftY => ctl.stick.1 = value,
                    _ => {}
                },
                _ => {}
            }
        }
        let now = std::time::Instant::now();
        acc += now - last;
        last = now;
        if acc > tick * 10 {
            acc = tick * 10;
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
            "--adf x.adf --layout nes --pos 10,20 --walk -1,0 --frames 5 --free",
        ))
        .unwrap()
        .unwrap();
        assert_eq!(a.amiga.as_deref(), Some(Path::new("x.adf")));
        assert_eq!(a.layout, Some(Layout::Nes));
        assert_eq!(a.pos, Some((10, 20)));
        assert_eq!(a.walk, Input { dx: -1, dy: 0 });
        assert_eq!(a.frames, 5);
        assert!(a.free);
    }

    #[test]
    fn rejects_bad_options() {
        assert!(parse_args(&argv("--bogus")).is_err());
        assert!(parse_args(&argv("--layout snes")).is_err());
        assert!(parse_args(&argv("--pos 3")).is_err());
        assert!(parse_args(&argv("--scale 0")).is_err());
        assert!(parse_args(&argv("--rom")).is_err());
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
