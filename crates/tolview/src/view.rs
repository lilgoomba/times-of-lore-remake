//! The tile-sheet view: state and rendering into a [`Canvas`].

use crate::canvas::{Canvas, LINE_H};
use std::path::PathBuf;
use tol_rom::chr::{decode_tile, metatile_pos, tile_sheets, TileSheet, TILE_BYTES};
use tol_rom::ines::Rom;
use tol_rom::palette::{palette_sets, rgb4, PaletteSet, Rgb, GREYSCALE};
use tol_rom::verify::{hashes, identify, Verification};

const BG: Rgb = [24, 22, 32];
const PANEL: Rgb = [36, 34, 48];
const FG: Rgb = [230, 228, 220];
const DIM: Rgb = [150, 148, 160];
const ACCENT: Rgb = [240, 196, 80];
const OK: Rgb = [120, 210, 120];
const WARN: Rgb = [240, 140, 90];

/// Width of the sheet area in NES pixels: 16 tiles of 8 px.
const SHEET_W: usize = 128;
const SHEET_H: usize = 128;
const MARGIN: usize = 8;
const SIDEBAR_W: usize = 190;
/// Header lines above the panels.
const HEADER_LINES: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// 16x16 blocks, tiles in column order (how the game's metatiles are
    /// stored).
    Metatile16,
    /// Plain CHR order, 16 tiles per row.
    Tiles8,
}

pub struct Loaded {
    pub path: PathBuf,
    pub rom: Rom,
    pub sheets: Vec<TileSheet>,
    pub palettes: Vec<PaletteSet>,
}

pub struct View {
    pub loaded: Option<Loaded>,
    pub message: Vec<String>,
    pub sheet: usize,
    /// Index into the 16 palette sets of the ROM; `palettes.len()` means
    /// greyscale.
    pub palette: usize,
    /// Sub-palette 0-7 within the set (0-3 background, 4-7 sprite).
    pub sub: usize,
    pub layout: Layout,
    pub grid: bool,
    pub scale: usize,
}

impl View {
    pub fn empty(message: Vec<String>) -> View {
        View {
            loaded: None,
            message,
            sheet: 0,
            palette: 0,
            sub: 0,
            layout: Layout::Tiles8,
            grid: false,
            scale: 3,
        }
    }

    pub fn new(path: PathBuf, rom: Rom) -> View {
        let sheets = tile_sheets(&rom);
        let palettes = palette_sets(&rom);
        View {
            loaded: Some(Loaded {
                path,
                rom,
                sheets,
                palettes,
            }),
            ..View::empty(Vec::new())
        }
    }

    pub fn sheet_count(&self) -> usize {
        self.loaded.as_ref().map(|l| l.sheets.len()).unwrap_or(0)
    }

    pub fn next_sheet(&mut self, d: isize) {
        let n = self.sheet_count();
        if n > 0 {
            self.sheet = (self.sheet as isize + d).rem_euclid(n as isize) as usize;
        }
    }

    pub fn palette_count(&self) -> usize {
        self.loaded.as_ref().map(|l| l.palettes.len()).unwrap_or(0)
    }

    pub fn next_palette(&mut self, d: isize) {
        // One extra slot: greyscale.
        let n = self.palette_count() + 1;
        self.palette = (self.palette as isize + d).rem_euclid(n as isize) as usize;
    }

    pub fn next_sub(&mut self, d: isize) {
        self.sub = (self.sub as isize + d).rem_euclid(8) as usize;
    }

    pub fn toggle_layout(&mut self) {
        self.layout = match self.layout {
            Layout::Metatile16 => Layout::Tiles8,
            Layout::Tiles8 => Layout::Metatile16,
        };
    }

    /// Logical (unscaled) size of the rendered view.
    pub fn logical_size(&self) -> (usize, usize) {
        let w = MARGIN + SHEET_W + MARGIN + SIDEBAR_W + MARGIN;
        let h = MARGIN + HEADER_LINES * LINE_H + SHEET_H + 5 * LINE_H + MARGIN;
        (w, h)
    }

    fn colours(&self) -> [Rgb; 4] {
        match &self.loaded {
            Some(l) if self.palette < l.palettes.len() => {
                rgb4(l.palettes[self.palette].sub(self.sub))
            }
            _ => GREYSCALE,
        }
    }

    pub fn render(&self) -> Canvas {
        let (w, h) = self.logical_size();
        let mut c = Canvas::new(w, h, BG);
        let title = concat!(
            "Times of Lore tile viewer (unofficial) ",
            env!("CARGO_PKG_VERSION")
        );
        c.text(MARGIN, MARGIN, title, ACCENT);

        let Some(l) = &self.loaded else {
            let mut y = MARGIN + 2 * LINE_H;
            let max_chars = (w - 2 * MARGIN) / 6;
            for line in &self.message {
                for part in wrap_path(line, max_chars) {
                    c.text(MARGIN, y, &part, FG);
                    y += LINE_H;
                }
            }
            return c;
        };

        // Status line: ROM and verification.
        let hs = hashes(&l.rom);
        let (status, colour) = match identify(&l.rom) {
            Verification::Known(_) => ("verified OK".to_string(), OK),
            Verification::CompatibleLayout => ("UNROM layout, unknown dump".to_string(), WARN),
            Verification::Unknown => ("unknown ROM layout".to_string(), WARN),
        };
        let fname = l
            .path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let line = format!("{fname}  PRG CRC32 {:08X}  {status}", hs.prg_crc32);
        c.text(MARGIN, MARGIN + LINE_H, &line, colour);

        let top = MARGIN + HEADER_LINES * LINE_H;
        c.fill_rect(MARGIN - 1, top - 1, SHEET_W + 2, SHEET_H + 2, PANEL);

        if let Some(s) = l.sheets.get(self.sheet) {
            self.draw_sheet(&mut c, s, MARGIN, top);
        }

        // Sidebar.
        let sx = MARGIN + SHEET_W + MARGIN;
        let mut y = top;
        if let Some(s) = l.sheets.get(self.sheet) {
            c.text(
                sx,
                y,
                &format!("Sheet {}/{}", self.sheet + 1, l.sheets.len()),
                ACCENT,
            );
            y += LINE_H;
            c.text(sx, y, &s.name(), FG);
            y += LINE_H;
            c.text(
                sx,
                y,
                &format!("{} blocks, {} tiles", s.block_count(), s.tile_count()),
                DIM,
            );
            y += LINE_H;
            c.text(sx, y, &format!("table ${:04X}", s.table_addr), DIM);
            y += LINE_H;
            if let Some(n) = s.note() {
                for part in wrap(n, 24) {
                    c.text(sx, y, &part, DIM);
                    y += LINE_H;
                }
            }
        }
        y += LINE_H / 2;
        let pal_name = if self.palette < l.palettes.len() {
            format!("Palette {}/{}", self.palette, l.palettes.len() - 1)
        } else {
            "Palette: greyscale".to_string()
        };
        c.text(sx, y, &pal_name, FG);
        y += LINE_H;
        let kind = if self.sub < 4 { "BG" } else { "SPR" };
        c.text(
            sx,
            y,
            &format!("sub {} ({kind} {})", self.sub, self.sub & 3),
            FG,
        );
        y += LINE_H;
        let cols = self.colours();
        for (i, col) in cols.iter().enumerate() {
            let x = sx + i * 16;
            c.fill_rect(x, y, 14, 10, *col);
            c.rect(x, y, 14, 10, DIM);
        }
        y += 12;
        if self.palette < l.palettes.len() {
            let sub = l.palettes[self.palette].sub(self.sub);
            c.text(
                sx,
                y,
                &format!(
                    "{:02X} {:02X} {:02X} {:02X}",
                    sub[0], sub[1], sub[2], sub[3]
                ),
                DIM,
            );
        }
        y += LINE_H + LINE_H / 2;
        let layout = match self.layout {
            Layout::Metatile16 => "Layout: 16x16 blocks",
            Layout::Tiles8 => "Layout: 8x8 CHR order",
        };
        c.text(sx, y, layout, FG);
        if self.grid {
            c.text(sx + 6 * (layout.chars().count() + 1), y, "+grid", DIM);
        }
        y += LINE_H + LINE_H / 2;

        for help in [
            "Left/Right: sheet",
            "Up/Down: palette",
            "[ ] : sub-palette",
            "M: layout  G: grid",
            "+/-: zoom  S: PNG",
            "Esc/Q: quit",
        ] {
            c.text(sx, y, help, DIM);
            y += LINE_H;
        }
        c
    }

    fn draw_sheet(&self, c: &mut Canvas, s: &TileSheet, ox: usize, oy: usize) {
        let cols = self.colours();
        let blocks = s.data.len() / 64;
        for b in 0..blocks {
            for t in 0..4 {
                let tile = &s.data[b * 64 + t * TILE_BYTES..b * 64 + (t + 1) * TILE_BYTES];
                let px = decode_tile(tile);
                let (tx, ty) = match self.layout {
                    Layout::Metatile16 => {
                        let (bx, by) = (b % 8, b / 8);
                        let (cx, cy) = metatile_pos(t);
                        (bx * 2 + cx, by * 2 + cy)
                    }
                    Layout::Tiles8 => {
                        let i = b * 4 + t;
                        (i % 16, i / 16)
                    }
                };
                for y in 0..8 {
                    for x in 0..8 {
                        c.put(
                            ox + tx * 8 + x,
                            oy + ty * 8 + y,
                            cols[px[y * 8 + x] as usize],
                        );
                    }
                }
            }
        }
        if self.grid {
            let step = match self.layout {
                Layout::Metatile16 => 16,
                Layout::Tiles8 => 8,
            };
            let g = [255, 0, 128];
            let mut k = 0;
            while k <= SHEET_W {
                for y in 0..SHEET_H {
                    if k < SHEET_W {
                        c.put(ox + k, oy + y, g);
                    }
                }
                k += step;
            }
            let mut k = 0;
            while k <= SHEET_H {
                for x in 0..SHEET_W {
                    if k < SHEET_H {
                        c.put(ox + x, oy + k, g);
                    }
                }
                k += step;
            }
        }
    }

    /// Render scaled by `scale` (nearest neighbour).
    pub fn render_scaled(&self, scale: usize) -> Canvas {
        let src = self.render();
        let scale = scale.max(1);
        if scale == 1 {
            return src;
        }
        let mut dst = Canvas::new(src.w * scale, src.h * scale, BG);
        for y in 0..dst.h {
            for x in 0..dst.w {
                let i = ((y / scale) * src.w + x / scale) * 3;
                let j = (y * dst.w + x) * 3;
                dst.px[j..j + 3].copy_from_slice(&src.px[i..i + 3]);
            }
        }
        dst
    }
}

fn wrap(s: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for w in s.split_whitespace() {
        if !cur.is_empty() && cur.len() + 1 + w.len() > width {
            lines.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(w);
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// Wrap a line to `width` characters, breaking long words (paths) too.
fn wrap_path(s: &str, width: usize) -> Vec<String> {
    if s.chars().count() <= width {
        return vec![s.to_string()];
    }
    let indent: String = s.chars().take_while(|c| *c == ' ').collect();
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in s.trim_start().split(' ') {
        let mut word = word.to_string();
        loop {
            let sep = if cur.is_empty() { 0 } else { 1 };
            let avail = width.saturating_sub(indent.len() + cur.chars().count() + sep);
            if word.chars().count() <= avail {
                if sep == 1 {
                    cur.push(' ');
                }
                cur.push_str(&word);
                break;
            }
            if !cur.is_empty() {
                lines.push(format!("{indent}{cur}"));
                cur.clear();
                continue;
            }
            // Break a long path after a '/'.
            let chars: Vec<char> = word.chars().collect();
            let mut cut = avail.max(1);
            if let Some(p) = chars[..cut.min(chars.len())]
                .iter()
                .rposition(|&c| c == '/')
            {
                if p > 0 {
                    cut = p + 1;
                }
            }
            let piece: String = chars[..cut].iter().collect();
            lines.push(format!("{indent}{piece}"));
            word = chars[cut..].iter().collect();
            if word.is_empty() {
                break;
            }
        }
    }
    if !cur.is_empty() {
        lines.push(format!("{indent}{cur}"));
    }
    lines
}
