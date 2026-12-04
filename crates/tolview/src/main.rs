//! tolview: tile-sheet viewer for Times of Lore (NES).
//!
//! Usage:
//!   tolview [ROM.nes] [options]
//!
//! Without a path, the ROM is looked for in $TOL_ROM, then
//! ~/.local/share/times-of-lore-remake/, next to the program (or the
//! AppImage) and in the current folder. See README.md.

mod canvas;
mod font;
mod view;

use sdl2::event::Event;
use sdl2::keyboard::Keycode;
use sdl2::pixels::PixelFormatEnum;
use std::path::PathBuf;
use std::process::ExitCode;
use view::{Layout, View};

const VERSION: &str = env!("CARGO_PKG_VERSION");

const USAGE: &str = "\
tolview - Times of Lore (NES) tile-sheet viewer (unofficial)

USAGE:
    tolview [ROM.nes] [options]

OPTIONS:
    --rom <path>          Your Times of Lore (NES) ROM, or a folder holding it
    --info                Print header, hashes and sheet list, then exit
    --screenshot <file>   Render the view to a PNG and exit (no window)
    --sheet <n>           Sheet to show, 1-based (default 1)
    --palette <n|grey>    Palette set 0-15 from the ROM, or grey (default 0)
    --sub <n>             Sub-palette 0-7 (0-3 background, 4-7 sprite; default 0)
    --layout <16|8>       16x16 blocks (column order) or 8x8 CHR order (default 8)
    --grid                Draw a grid between tiles/blocks
    --scale <n>           Pixel scale factor (default 3)
    -V, --version         Print the version and exit
    -h, --help            Show this help

Without a path the ROM is searched for in $TOL_ROM,
$XDG_DATA_HOME/times-of-lore-remake/ (~/.local/share/times-of-lore-remake/),
next to the program or AppImage, and in the current folder.
No game data is included: you need your own legally obtained ROM.
";

#[derive(Default)]
struct Args {
    rom: Option<PathBuf>,
    info: bool,
    screenshot: Option<PathBuf>,
    sheet: Option<usize>,
    palette: Option<Option<usize>>,
    sub: Option<usize>,
    layout: Option<Layout>,
    grid: bool,
    scale: Option<usize>,
}

fn parse_args() -> Result<Option<Args>, String> {
    let mut a = Args::default();
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut val = |name: &str| it.next().ok_or_else(|| format!("{name} needs a value"));
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return Ok(None);
            }
            "-V" | "--version" => {
                println!("tolview {VERSION}");
                return Ok(None);
            }
            "--rom" => a.rom = Some(PathBuf::from(val("--rom")?)),
            "--info" => a.info = true,
            "--screenshot" => a.screenshot = Some(PathBuf::from(val("--screenshot")?)),
            "--sheet" => {
                a.sheet = Some(
                    val("--sheet")?
                        .parse()
                        .map_err(|_| "--sheet needs a number")?,
                )
            }
            "--palette" => {
                let v = val("--palette")?;
                a.palette = Some(if v == "grey" || v == "gray" {
                    None
                } else {
                    Some(
                        v.parse()
                            .map_err(|_| "--palette needs a number or 'grey'")?,
                    )
                });
            }
            "--sub" => a.sub = Some(val("--sub")?.parse().map_err(|_| "--sub needs a number")?),
            "--layout" => {
                a.layout = Some(match val("--layout")?.as_str() {
                    "16" => Layout::Metatile16,
                    "8" => Layout::Tiles8,
                    o => return Err(format!("--layout must be 16 or 8, not {o}")),
                })
            }
            "--grid" => a.grid = true,
            "--scale" => {
                a.scale = Some(
                    val("--scale")?
                        .parse()
                        .map_err(|_| "--scale needs a number")?,
                )
            }
            s if s.starts_with('-') => return Err(format!("unknown option {s}")),
            s => {
                if a.rom.is_some() {
                    return Err(format!("unexpected argument {s}"));
                }
                a.rom = Some(PathBuf::from(s));
            }
        }
    }
    Ok(Some(a))
}

fn missing_rom_message(searched: &[PathBuf]) -> Vec<String> {
    let mut m = vec![
        "No Times of Lore (NES) ROM found.".to_string(),
        String::new(),
        "Start tolview with the path to your ROM, e.g.".to_string(),
        "    tolview \"Times of Lore (USA).nes\"".to_string(),
        "or copy it into one of these folders:".to_string(),
    ];
    for d in searched {
        m.push(format!("    {}", d.display()));
    }
    m.push(String::new());
    m.push("This program includes no game data. Press Esc to quit.".to_string());
    m
}

fn load_view(args: &Args) -> Result<(View, bool), String> {
    let search = tol_rom::rom_locator::locate(args.rom.as_deref());
    let Some(path) = search.found else {
        return Ok((View::empty(missing_rom_message(&search.searched)), false));
    };
    let bytes = std::fs::read(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let rom = tol_rom::ines::Rom::parse(bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut v = View::new(path, rom);
    if let Some(s) = args.sheet {
        if s >= 1 && s <= v.sheet_count() {
            v.sheet = s - 1;
        }
    }
    match args.palette {
        Some(Some(p)) if p < v.palette_count() => v.palette = p,
        Some(None) => v.palette = v.palette_count(),
        _ => {}
    }
    if let Some(s) = args.sub {
        v.sub = s & 7;
    }
    if let Some(l) = args.layout {
        v.layout = l;
    }
    v.grid = args.grid;
    if let Some(s) = args.scale {
        v.scale = s.clamp(1, 8);
    }
    Ok((v, true))
}

fn print_info(v: &View) -> ExitCode {
    let Some(l) = &v.loaded else {
        for line in &v.message {
            println!("{line}");
        }
        return ExitCode::from(2);
    };
    let h = &l.rom.header;
    println!("File: {}", l.path.display());
    println!("Header: {}", if h.nes2 { "NES 2.0" } else { "iNES" });
    println!("Mapper: {} (submapper {})", h.mapper, h.submapper);
    println!(
        "PRG-ROM: {} KiB ({} x 16 KiB banks)",
        h.prg_rom_size / 1024,
        l.rom.prg_banks()
    );
    println!("CHR-ROM: {} KiB", h.chr_rom_size / 1024);
    if h.nes2 {
        println!(
            "CHR-RAM: {} KiB (battery-backed {} KiB)",
            h.chr_ram_size / 1024,
            h.chr_nvram_size / 1024
        );
    }
    println!("Mirroring: {}", h.mirroring);
    println!("Battery: {}", if h.battery { "yes" } else { "no" });
    let hs = hashes_of(&l.rom);
    println!("Whole file: CRC32 {:08X}  SHA-1 {}", hs.0, hs.1);
    println!("PRG-ROM:    CRC32 {:08X}  SHA-1 {}", hs.2, hs.3);
    match tol_rom::verify::identify(&l.rom) {
        tol_rom::verify::Verification::Known(k) => println!("Verification: OK, {}", k.name),
        tol_rom::verify::Verification::CompatibleLayout => {
            println!("Verification: layout matches, contents differ from the known USA dump")
        }
        tol_rom::verify::Verification::Unknown => {
            println!("Verification: not a Times of Lore layout")
        }
    }
    println!("Palette sets: {}", l.palettes.len());
    println!("Tile sheets: {}", l.sheets.len());
    for (i, s) in l.sheets.iter().enumerate() {
        let note = s.note().map(|n| format!("  ({n})")).unwrap_or_default();
        println!(
            "  {:2}: {:<20} {:2} blocks {:3} tiles  table ${:04X}{note}",
            i + 1,
            s.name(),
            s.block_count(),
            s.tile_count(),
            s.table_addr
        );
    }
    ExitCode::SUCCESS
}

fn hashes_of(rom: &tol_rom::ines::Rom) -> (u32, String, u32, String) {
    let h = tol_rom::verify::hashes(rom);
    (h.file_crc32, h.file_sha1, h.prg_crc32, h.prg_sha1)
}

fn run_window(mut v: View) -> Result<(), String> {
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let (lw, lh) = v.logical_size();
    let window = video
        .window(
            "Times of Lore tile viewer (unofficial)",
            (lw * v.scale) as u32,
            (lh * v.scale) as u32,
        )
        .position_centered()
        .resizable()
        .build()
        .map_err(|e| e.to_string())?;
    let mut canvas = window
        .into_canvas()
        .accelerated()
        .present_vsync()
        .build()
        .map_err(|e| e.to_string())?;
    let tc = canvas.texture_creator();
    let mut events = sdl.event_pump()?;
    let mut dirty = true;
    let mut texture = None;
    let mut shot = 0;
    'main: loop {
        for ev in events.poll_iter() {
            match ev {
                Event::Quit { .. } => break 'main,
                Event::KeyDown {
                    keycode: Some(k), ..
                } => {
                    match k {
                        Keycode::Escape | Keycode::Q => break 'main,
                        Keycode::Right | Keycode::PageDown | Keycode::N => v.next_sheet(1),
                        Keycode::Left | Keycode::PageUp | Keycode::P => v.next_sheet(-1),
                        Keycode::Up => v.next_palette(1),
                        Keycode::Down => v.next_palette(-1),
                        Keycode::RightBracket => v.next_sub(1),
                        Keycode::LeftBracket => v.next_sub(-1),
                        Keycode::M => v.toggle_layout(),
                        Keycode::G => v.grid = !v.grid,
                        Keycode::Plus | Keycode::Equals | Keycode::KpPlus => {
                            v.scale = (v.scale + 1).min(8);
                            let _ = canvas
                                .window_mut()
                                .set_size((lw * v.scale) as u32, (lh * v.scale) as u32);
                        }
                        Keycode::Minus | Keycode::KpMinus => {
                            v.scale = v.scale.saturating_sub(1).max(1);
                            let _ = canvas
                                .window_mut()
                                .set_size((lw * v.scale) as u32, (lh * v.scale) as u32);
                        }
                        Keycode::S => {
                            shot += 1;
                            let name = format!("tolview-{shot:03}.png");
                            match v
                                .render_scaled(v.scale)
                                .save_png(std::path::Path::new(&name))
                            {
                                Ok(()) => println!("saved {name}"),
                                Err(e) => eprintln!("screenshot failed: {e}"),
                            }
                        }
                        _ => {}
                    }
                    dirty = true;
                }
                Event::Window { .. } => dirty = true,
                _ => {}
            }
        }
        if dirty {
            let img = v.render();
            if texture.is_none() {
                texture = Some(
                    tc.create_texture_streaming(PixelFormatEnum::RGB24, img.w as u32, img.h as u32)
                        .map_err(|e| e.to_string())?,
                );
            }
            let t = texture.as_mut().unwrap();
            t.update(None, &img.px, img.w * 3)
                .map_err(|e| e.to_string())?;
            canvas.set_draw_color(sdl2::pixels::Color::RGB(0, 0, 0));
            canvas.clear();
            // Keep aspect ratio, integer scale if possible, centred.
            let (ww, wh) = canvas.output_size().map_err(|e| e.to_string())?;
            let s = (ww / img.w as u32).min(wh / img.h as u32).max(1);
            let (dw, dh) = (img.w as u32 * s, img.h as u32 * s);
            let dst = sdl2::rect::Rect::new(((ww - dw) / 2) as i32, ((wh - dh) / 2) as i32, dw, dh);
            canvas.copy(t, None, dst)?;
            canvas.present();
            dirty = false;
        }
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    Ok(())
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(Some(a)) => a,
        Ok(None) => return ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("tolview: {e}\nTry --help.");
            return ExitCode::from(2);
        }
    };
    let (v, have_rom) = match load_view(&args) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("tolview: {e}");
            return ExitCode::from(1);
        }
    };
    if args.info {
        return print_info(&v);
    }
    if let Some(out) = &args.screenshot {
        if let Err(e) = v.render_scaled(v.scale).save_png(out) {
            eprintln!("tolview: {e}");
            return ExitCode::from(1);
        }
        println!("wrote {}", out.display());
        return if have_rom {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(2)
        };
    }
    if let Err(e) = run_window(v) {
        eprintln!("tolview: {e}");
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}
