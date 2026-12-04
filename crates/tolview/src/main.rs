//! tolview: tile-sheet viewer for Times of Lore (NES).
//!
//! Usage:
//!   tolview [ROM.nes] [options]
//!
//! Without a path, the ROM is looked for in $TOL_ROM, then
//! ~/.local/share/times-of-lore-remake/, next to the program (or the
//! AppImage) and in the current folder. See README.md.

mod amiga_view;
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
tolview - Times of Lore tile/graphics viewer (unofficial)

USAGE:
    tolview [ROM.nes] [options]
    tolview --amiga [DISK.adf | FOLDER] [options]

OPTIONS:
    --rom <path>          Your Times of Lore (NES) ROM, or a folder holding it
    --amiga [path]        Browse the Amiga graphics instead: your Amiga disk
                          image (.adf) or a folder with the Amiga files
                          (e.g. the data folder of a WHDLoad install)
    --page <p>            Amiga mode: files, pictures, sprites, tiles or maps
    --picture <n>         Amiga mode: picture to show, 1-based (with
                          --page maps: the map / tile sheet / font item)
    --mask-off            Amiga mode: draw sprite masks as black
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
    amiga: Option<Option<PathBuf>>,
    mask_off: bool,
    page: Option<amiga_view::Page>,
    picture: Option<usize>,
}

fn parse_args() -> Result<Option<Args>, String> {
    let mut a = Args::default();
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let mut idx = 0;
    while idx < argv.len() {
        let arg = argv[idx].clone();
        idx += 1;
        let mut val = |name: &str| -> Result<String, String> {
            if idx < argv.len() {
                idx += 1;
                Ok(argv[idx - 1].clone())
            } else {
                Err(format!("{name} needs a value"))
            }
        };
        match arg.as_str() {
            "--amiga" => {
                // Optional value: the next argument if it is not an option.
                if idx < argv.len() && !argv[idx].starts_with('-') {
                    a.amiga = Some(Some(PathBuf::from(&argv[idx])));
                    idx += 1;
                } else {
                    a.amiga = Some(None);
                }
            }
            "--page" => {
                a.page = Some(match val("--page")?.as_str() {
                    "files" => amiga_view::Page::Files,
                    "pictures" => amiga_view::Page::Pictures,
                    "sprites" => amiga_view::Page::Sprites,
                    "tiles" => amiga_view::Page::Tiles,
                    "maps" => amiga_view::Page::Maps,
                    o => {
                        return Err(format!(
                            "--page must be files, pictures, sprites, tiles or maps, not {o}"
                        ))
                    }
                });
            }
            "--picture" => {
                a.picture = Some(
                    val("--picture")?
                        .parse()
                        .map_err(|_| "--picture needs a number")?,
                );
            }
            "--mask-off" => a.mask_off = true,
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
    if let Some(src_path) = &args.amiga {
        return amiga_main(&args, src_path.as_deref());
    }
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

fn missing_amiga_message(searched: &[PathBuf]) -> Vec<String> {
    let mut m = vec![
        "No Times of Lore (Amiga) disk found.".to_string(),
        String::new(),
        "Start tolview with your Amiga disk image or folder, e.g.".to_string(),
        "    tolview --amiga \"Times of Lore.adf\"".to_string(),
        "    tolview --amiga TimesOfLore/data".to_string(),
        "or put a .adf into one of these folders (or set $TOL_AMIGA):".to_string(),
    ];
    for d in searched {
        m.push(format!("    {}", d.display()));
    }
    m.push(String::new());
    m.push("This program includes no game data. Press Esc to quit.".to_string());
    m
}

fn load_amiga(args: &Args, explicit: Option<&std::path::Path>) -> amiga_view::AmigaView {
    let (found, searched) = tol_amiga::source::locate(explicit);
    let mut v = match found {
        None => amiga_view::AmigaView::empty(missing_amiga_message(&searched)),
        Some(p) => match tol_amiga::source::AmigaSource::open(&p) {
            Ok(src) => amiga_view::AmigaView::load(src),
            Err(e) => amiga_view::AmigaView::empty(vec![
                format!("Cannot read the Amiga files: {e}"),
                String::new(),
                "Press Esc to quit.".to_string(),
            ]),
        },
    };
    if let Some(p) = args.page {
        v.select_page(p);
    }
    if let Some(n) = args.picture {
        if n >= 1 {
            if args.page == Some(amiga_view::Page::Maps) {
                v.map_item = n - 1;
            } else {
                v.picture = n - 1;
            }
        }
    }
    if args.mask_off {
        v.mask = false;
    }
    if let Some(s) = args.scale {
        v.scale = s.clamp(1, 4);
    }
    v.clamp();
    v
}

fn amiga_main(args: &Args, explicit: Option<&std::path::Path>) -> ExitCode {
    let v = load_amiga(args, explicit);
    let have = v.has_data();
    if args.info {
        for l in v.info_lines() {
            println!("{l}");
        }
        return if have {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(2)
        };
    }
    if let Some(out) = &args.screenshot {
        if let Err(e) = v.render_scaled(v.scale).save_png(out) {
            eprintln!("tolview: {e}");
            return ExitCode::from(1);
        }
        println!("wrote {}", out.display());
        return if have {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(2)
        };
    }
    if let Err(e) = run_amiga_window(v) {
        eprintln!("tolview: {e}");
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

fn run_amiga_window(mut v: amiga_view::AmigaView) -> Result<(), String> {
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let (lw, lh) = v.logical_size();
    let window = video
        .window(
            "Times of Lore Amiga graphics viewer (unofficial)",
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
                Event::MouseWheel { y, .. } => {
                    v.next_item(-y.signum() as isize);
                    dirty = true;
                }
                Event::KeyDown {
                    keycode: Some(k), ..
                } => {
                    match k {
                        Keycode::Escape | Keycode::Q => break 'main,
                        Keycode::Tab | Keycode::RightBracket => v.next_page(1),
                        Keycode::LeftBracket => v.next_page(-1),
                        Keycode::Num1 => v.select_page(amiga_view::Page::Files),
                        Keycode::Num2 => v.select_page(amiga_view::Page::Pictures),
                        Keycode::Num3 => v.select_page(amiga_view::Page::Sprites),
                        Keycode::Num4 => v.select_page(amiga_view::Page::Tiles),
                        Keycode::Num5 => v.select_page(amiga_view::Page::Maps),
                        Keycode::Right | Keycode::PageDown | Keycode::N | Keycode::Down => {
                            v.next_item(1)
                        }
                        Keycode::Left | Keycode::PageUp | Keycode::P | Keycode::Up => {
                            v.next_item(-1)
                        }
                        Keycode::M => v.mask = !v.mask,
                        Keycode::S => {
                            shot += 1;
                            let name = format!("tolview-amiga-{shot:03}.png");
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
