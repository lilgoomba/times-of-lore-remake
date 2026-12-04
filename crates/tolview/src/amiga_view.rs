//! Amiga graphics browser: file report, pictures, 32x32 sprite cells and
//! 16x16 wall tiles decoded from the user's own Amiga disk (ADF) or
//! WHDLoad data folder.

use crate::canvas::Canvas;
use tol_amiga::assets::{Asset, AssetKind, FileReport};
use tol_amiga::graphics::Rgb;
use tol_amiga::source::AmigaSource;

const BG: Rgb = [24, 24, 32];
const FG: Rgb = [220, 220, 220];
const DIM: Rgb = [140, 140, 150];
const ACCENT: Rgb = [255, 220, 120];
const MASK_BG: Rgb = [96, 32, 96];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Files,
    Pictures,
    Sprites,
    Tiles,
}

impl Page {
    fn label(self) -> &'static str {
        match self {
            Page::Files => "1 files",
            Page::Pictures => "2 pictures",
            Page::Sprites => "3 sprites",
            Page::Tiles => "4 wall tiles",
        }
    }
}

pub struct AmigaView {
    pub pages: Vec<Page>,
    pub page: usize,
    pub picture: usize,
    /// First line of the sprite / tile sheet shown.
    pub scroll: usize,
    pub scale: usize,
    pub mask: bool,
    report: Vec<FileReport>,
    pictures: Vec<Asset>,
    sprite_groups: Vec<(String, Vec<Asset>)>,
    tile_groups: Vec<(String, Vec<Asset>)>,
    origin: String,
    message: Vec<String>,
}

impl AmigaView {
    pub fn empty(message: Vec<String>) -> AmigaView {
        AmigaView {
            pages: Vec::new(),
            page: 0,
            picture: 0,
            scroll: 0,
            scale: 1,
            mask: true,
            report: Vec::new(),
            pictures: Vec::new(),
            sprite_groups: Vec::new(),
            tile_groups: Vec::new(),
            origin: String::new(),
            message,
        }
    }

    pub fn load(src: AmigaSource) -> AmigaView {
        let all = tol_amiga::assets::load_assets(&src);
        let mut pictures = Vec::new();
        let mut sprite_groups: Vec<(String, Vec<Asset>)> = Vec::new();
        let mut tile_groups: Vec<(String, Vec<Asset>)> = Vec::new();
        for a in all.assets {
            let groups = match a.kind {
                AssetKind::Picture => {
                    pictures.push(a);
                    continue;
                }
                AssetKind::SpriteCell => &mut sprite_groups,
                AssetKind::Tile16 => &mut tile_groups,
            };
            match groups.last_mut() {
                Some((g, v)) if *g == a.group => v.push(a),
                _ => groups.push((a.group.clone(), vec![a])),
            }
        }
        let mut pages = vec![Page::Files];
        if !pictures.is_empty() {
            pages.push(Page::Pictures);
        }
        if !sprite_groups.is_empty() {
            pages.push(Page::Sprites);
        }
        if !tile_groups.is_empty() {
            pages.push(Page::Tiles);
        }
        let origin = match &src.volume_name {
            Some(v) => format!("{} ({}, volume {:?})", src.origin.display(), src.kind, v),
            None => format!("{} ({})", src.origin.display(), src.kind),
        };
        AmigaView {
            page: if pictures.is_empty() { 0 } else { 1 },
            pages,
            picture: 0,
            scroll: 0,
            scale: 2,
            mask: true,
            report: all.report,
            pictures,
            sprite_groups,
            tile_groups,
            origin,
            message: Vec::new(),
        }
    }

    pub fn has_data(&self) -> bool {
        !self.pages.is_empty()
    }

    pub fn select_page(&mut self, p: Page) {
        if let Some(i) = self.pages.iter().position(|x| *x == p) {
            self.page = i;
            self.scroll = 0;
        }
    }

    fn current(&self) -> Option<Page> {
        self.pages.get(self.page).copied()
    }

    pub fn next_page(&mut self, d: isize) {
        if !self.pages.is_empty() {
            let n = self.pages.len() as isize;
            self.page = (self.page as isize + d).rem_euclid(n) as usize;
            self.scroll = 0;
        }
    }

    pub fn next_item(&mut self, d: isize) {
        match self.current() {
            Some(Page::Pictures) => {
                let n = self.pictures.len() as isize;
                if n > 0 {
                    self.picture = (self.picture as isize + d).rem_euclid(n) as usize;
                }
            }
            Some(Page::Sprites) | Some(Page::Tiles) => {
                let max = self.sheet_lines().saturating_sub(3) as isize;
                self.scroll = (self.scroll as isize + d).clamp(0, max) as usize;
            }
            _ => {}
        }
    }

    fn sheet_lines(&self) -> usize {
        let groups = match self.current() {
            Some(Page::Tiles) => &self.tile_groups,
            _ => &self.sprite_groups,
        };
        let per_row = self.per_row();
        groups
            .iter()
            .map(|(_, v)| 1 + v.len().div_ceil(per_row))
            .sum()
    }

    fn per_row(&self) -> usize {
        match self.current() {
            Some(Page::Tiles) => 18,
            _ => 9,
        }
    }

    pub fn clamp(&mut self) {
        if !self.pictures.is_empty() && self.picture >= self.pictures.len() {
            self.picture = self.pictures.len() - 1;
        }
    }

    pub fn logical_size(&self) -> (usize, usize) {
        (640, 480)
    }

    pub fn info_lines(&self) -> Vec<String> {
        if !self.has_data() {
            return self.message.clone();
        }
        let mut o = vec![format!("Source: {}", self.origin)];
        for r in &self.report {
            let name = if r.path.trim().is_empty() {
                "(name of 10 spaces)".to_string()
            } else {
                r.path.clone()
            };
            o.push(format!("  {:<28} {:>7}  {}", name, r.size, r.status));
        }
        o.push(format!("Pictures: {}", self.pictures.len()));
        for (i, p) in self.pictures.iter().enumerate() {
            o.push(format!("  {:2}: {}", i + 1, p.name));
        }
        for (g, cells) in self.sprite_groups.iter().chain(self.tile_groups.iter()) {
            o.push(format!("{g}: {} cells", cells.len()));
        }
        o
    }

    pub fn render(&self) -> Canvas {
        let (w, h) = self.logical_size();
        let mut c = Canvas::new(w, h, BG);
        if self.pages.is_empty() {
            for (i, l) in self.message.iter().enumerate() {
                c.text(16, 16 + i * 12, l, FG);
            }
            return c;
        }
        let page = self.current().unwrap();
        let title = match page {
            Page::Files => "Amiga disk: files",
            Page::Pictures => "Amiga pictures",
            Page::Sprites => "Amiga sprite cells (32x32)",
            Page::Tiles => "Amiga wall tiles (16x16, ZDATA.PRG)",
        };
        c.text(8, 6, title, ACCENT);
        let tabs: Vec<String> = self
            .pages
            .iter()
            .map(|p| {
                if *p == page {
                    format!("[{}]", p.label())
                } else {
                    format!(" {} ", p.label())
                }
            })
            .collect();
        c.text(230, 6, &tabs.join(" "), FG);
        c.text(8, 18, &self.origin, DIM);
        match page {
            Page::Files => self.render_files(&mut c),
            Page::Pictures => self.render_picture(&mut c),
            Page::Sprites | Page::Tiles => self.render_sheet(&mut c),
        }
        c.text(
            8,
            h - 12,
            "Tab/1-4 page   Left/Right item   Up/Down scroll   M mask   S screenshot   Esc quit",
            DIM,
        );
        c
    }

    fn render_files(&self, c: &mut Canvas) {
        let mut y = 36;
        c.text(8, y, "Path                      Bytes  Compression", DIM);
        y += 12;
        for r in &self.report {
            let name = if r.path.trim().is_empty() {
                "(name of 10 spaces)".to_string()
            } else {
                r.path.clone()
            };
            c.text(8, y, &format!("{:<24}", name), FG);
            c.text(8 + 23 * 6, y, &format!("{:>7}", r.size), FG);
            let mut st = r.status.clone();
            if st.chars().count() > 73 {
                st = st.chars().take(72).collect::<String>() + "~";
            }
            c.text(8 + 32 * 6, y, &st, FG);
            y += 10;
        }
        y += 10;
        for l in [
            "All compressed game files use the classic ByteKiller packer;",
            "every stream carries an XOR checksum, checked while decompressing.",
            "Pictures: 320x200, 4 bitplanes, word-interleaved, 16-colour palette.",
            "Sprites: 32x32 cells, 5 planes per row, plane 0 = transparency mask.",
            "ZDATA.PRG: 16x16 tiles, 5 planes per tile (tile-planar), 160 bytes each.",
        ] {
            c.text(8, y, l, DIM);
            y += 10;
        }
    }

    fn blit(c: &mut Canvas, a: &Asset, x0: usize, y0: usize, s: usize, mask: bool) {
        let img = &a.image;
        let pal = &a.palette;
        for y in 0..img.h {
            for x in 0..img.w {
                let i = y * img.w + x;
                let col = if mask && img.transparent[i] {
                    MASK_BG
                } else {
                    pal.get(img.px[i] as usize)
                        .copied()
                        .unwrap_or([255, 0, 255])
                };
                if s == 1 {
                    c.put(x0 + x, y0 + y, col);
                } else {
                    c.fill_rect(x0 + x * s, y0 + y * s, s, s, col);
                }
            }
        }
    }

    fn render_picture(&self, c: &mut Canvas) {
        let a = &self.pictures[self.picture];
        c.text(
            8,
            30,
            &format!(
                "{}   ({}/{})",
                a.name,
                self.picture + 1,
                self.pictures.len()
            ),
            FG,
        );
        Self::blit(c, a, 0, 44, 2, false);
        let y = 448;
        for (i, p) in a.palette.iter().enumerate() {
            c.fill_rect(8 + i * 22, y, 20, 14, *p);
        }
    }

    fn render_sheet(&self, c: &mut Canvas) {
        let tiles = self.current() == Some(Page::Tiles);
        let groups = if tiles {
            &self.tile_groups
        } else {
            &self.sprite_groups
        };
        let s = 2;
        let cell = if tiles { 16 } else { 32 } * s;
        let per_row = self.per_row();
        let cw = cell + 4;
        let rh = cell + 12;
        let mut y = 32usize;
        let mut line = 0usize;
        'outer: for (g, cells) in groups {
            if line >= self.scroll {
                c.text(8, y, g, ACCENT);
                y += 12;
            }
            line += 1;
            for r in 0..cells.len().div_ceil(per_row) {
                if line >= self.scroll {
                    if y + rh > 464 {
                        break 'outer;
                    }
                    for k in 0..per_row {
                        let i = r * per_row + k;
                        if i >= cells.len() {
                            break;
                        }
                        let a = &cells[i];
                        let x = 8 + k * cw;
                        Self::blit(c, a, x, y, s, self.mask && !tiles);
                        c.text(x, y + cell + 1, &format!("{i}"), DIM);
                    }
                    y += rh + 2;
                }
                line += 1;
            }
            if line > self.scroll {
                y += 4;
            }
        }
    }

    pub fn render_scaled(&self, scale: usize) -> Canvas {
        let c = self.render();
        if scale <= 1 {
            return c;
        }
        let mut o = Canvas::new(c.w * scale, c.h * scale, BG);
        for y in 0..c.h {
            for x in 0..c.w {
                let i = (y * c.w + x) * 3;
                let col = [c.px[i], c.px[i + 1], c.px[i + 2]];
                o.fill_rect(x * scale, y * scale, scale, scale, col);
            }
        }
        o
    }
}
