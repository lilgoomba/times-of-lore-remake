//! Builds the list of browsable Amiga graphics from a [`AmigaSource`].

use crate::bytekiller::{decompress, split_streams};
use crate::graphics::{
    decode_picture, decode_sprite_cell, decode_tile16_block, game_palette, sprite_cell_count,
    zdata_sections, IndexedImage, Rgb, ALLDATA_EXTRA_CELLS_END, ALLDATA_SPRITE_BYTES,
    PICTURE_HEADER,
};
use crate::maps::{
    decode_font, map_pieces, render_piece_layer, world_tile_index, MapTiles, TileBank,
    FONT_FIRST_CODE, WORLD_TILES,
};
use crate::source::AmigaSource;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetKind {
    /// Full 320x200 screen with its own palette.
    Picture,
    /// One 32x32 sprite cell with mask.
    SpriteCell,
    /// One 16x16 wall tile (ZDATA.PRG).
    Tile16,
    /// One 8x8 top-down map tile (ALLDATA.CRN).
    MapTile8,
    /// A rendered map: a layer of a building/dungeon piece, or the
    /// outdoor world (downsampled).
    Map,
    /// One 8x8 font glyph.
    Font,
}

#[derive(Debug, Clone)]
pub struct Asset {
    pub name: String,
    pub kind: AssetKind,
    /// Group label (file and section) for sheet views.
    pub group: String,
    pub image: IndexedImage,
    pub palette: Vec<Rgb>,
}

#[derive(Debug, Clone)]
pub struct FileReport {
    pub path: String,
    pub size: usize,
    pub status: String,
}

pub struct AmigaAssets {
    pub assets: Vec<Asset>,
    pub report: Vec<FileReport>,
}

fn compression_status(data: &[u8]) -> String {
    let (hdr, st) = split_streams(data);
    if st.is_empty() {
        return "not ByteKiller".into();
    }
    if st.len() == 1 && hdr.is_empty() {
        format!("ByteKiller -> {} bytes, checksum OK", st[0].data.len())
    } else {
        let mut sizes: Vec<String> = st.iter().map(|s| s.data.len().to_string()).collect();
        sizes.dedup();
        format!(
            "ByteKiller, {} streams after a {}-byte table, {} bytes each, checksums OK",
            st.len(),
            hdr.len(),
            sizes.join("/")
        )
    }
}

/// Colour planes used for the ZDATA 16x16 tiles (planes 1-3).
pub const ZDATA_COLOUR_PLANES: [usize; 4] = [1, 2, 3, 4];

/// Loads and decodes all known graphics.
pub fn load_assets(src: &AmigaSource) -> AmigaAssets {
    let mut assets = Vec::new();
    let mut report = Vec::new();
    for f in &src.files {
        let status = match &f.data {
            Ok(d) => compression_status(d),
            Err(e) => format!("unreadable: {e}"),
        };
        report.push(FileReport {
            path: f.path.clone(),
            size: f.size,
            status,
        });
    }

    // Picture sets.
    for (file, label) in [
        ("AMERICAN.GRA", "intro picture"),
        ("AMER_END.DAT", "ending picture"),
    ] {
        let Ok(raw) = src.read(file) else { continue };
        let (_, streams) = split_streams(raw);
        for (i, s) in streams.iter().enumerate() {
            if let Ok(p) = decode_picture(&s.data, PICTURE_HEADER) {
                assets.push(Asset {
                    name: format!("{file} #{i} ({label})"),
                    kind: AssetKind::Picture,
                    group: file.to_string(),
                    image: p.image,
                    palette: p.palette.to_vec(),
                });
            }
        }
    }
    if let Ok(raw) = src.read("TOL.PIC") {
        if let Ok(d) = decompress(raw) {
            if let Ok(p) = decode_picture(&d, 0) {
                assets.push(Asset {
                    name: "TOL.PIC (game screen frame)".into(),
                    kind: AssetKind::Picture,
                    group: "TOL.PIC".into(),
                    image: p.image,
                    palette: game_palette().to_vec(),
                });
            }
        }
    }

    // Sprite cells.
    let pal = game_palette().to_vec();
    for (file, label) in [
        ("CHARACT0.ST", "player character 0"),
        ("CHARACT1.ST", "player character 1"),
        ("CHARACT2.ST", "player character 2"),
        ("ALLDATA.CRN", "sprites: NPCs, monsters, items"),
    ] {
        let Ok(raw) = src.read(file) else { continue };
        let Ok(d) = decompress(raw) else { continue };
        let ranges: Vec<(usize, usize, &str)> = if file == "ALLDATA.CRN" {
            vec![
                (0, ALLDATA_SPRITE_BYTES.min(d.len()), label),
                (
                    ALLDATA_SPRITE_BYTES.min(d.len()),
                    ALLDATA_EXTRA_CELLS_END.min(d.len()),
                    "large monsters and more cells",
                ),
            ]
        } else {
            vec![(0, d.len(), label)]
        };
        for (a, b, lab) in ranges {
            let part = &d[a..b];
            for i in 0..sprite_cell_count(part) {
                if let Ok(img) = decode_sprite_cell(part, i) {
                    assets.push(Asset {
                        name: format!("{file} cell {i} ({lab})"),
                        kind: AssetKind::SpriteCell,
                        group: format!("{file}: {lab}"),
                        image: img,
                        palette: pal.clone(),
                    });
                }
            }
        }
    }

    // 16x16 wall tiles.
    if let Ok(raw) = src.read("ZDATA.PRG") {
        if let Ok(d) = decompress(raw) {
            for (si, (a, b)) in zdata_sections(&d).into_iter().enumerate() {
                let tiles = decode_tile16_block(&d[a..b], ZDATA_COLOUR_PLANES);
                for (i, img) in tiles.into_iter().enumerate() {
                    assets.push(Asset {
                        name: format!("ZDATA.PRG section {si} tile {i}"),
                        kind: AssetKind::Tile16,
                        group: format!("ZDATA.PRG section {si} (16x16 wall tiles)"),
                        image: img,
                        palette: pal.clone(),
                    });
                }
            }
        }
    }
    // Top-down map tiles, map pieces, outdoor world and font.
    if let Ok(raw) = src.read("ALLDATA.CRN") {
        if let Ok(d) = decompress(raw) {
            if let Ok(tiles) = MapTiles::load(&d) {
                for (bank, list, label) in [
                    (0, &tiles.a, "8x8 map tiles, bank A (outdoor + interiors)"),
                    (1, &tiles.b, "8x8 map tiles, bank B (stone dungeons)"),
                ] {
                    for (i, img) in list.iter().enumerate() {
                        assets.push(Asset {
                            name: format!(
                                "map tile bank {} {i:#04x}",
                                if bank == 0 { "A" } else { "B" }
                            ),
                            kind: AssetKind::MapTile8,
                            group: label.into(),
                            image: img.clone(),
                            palette: pal.clone(),
                        });
                    }
                }
                if let Ok(pieces) = map_pieces(&d) {
                    for p in &pieces {
                        for l in 0..p.layers.len() {
                            // Layer 0 is drawn with bank A. The other
                            // layers are shown with both banks, because
                            // some of them use the grey stone tiles of
                            // bank B.
                            let banks: &[(TileBank, &str)] = if l == 0 {
                                &[(TileBank::A, "A")]
                            } else {
                                &[(TileBank::A, "A"), (TileBank::B, "B")]
                            };
                            for &(bank, bn) in banks {
                                if let Ok(img) = render_piece_layer(&d, &tiles, p, l, bank) {
                                    assets.push(Asset {
                                        name: format!(
                                            "map piece {} layer {l} ({}x{} blocks, tile bank {bn})",
                                            p.index, p.width, p.height
                                        ),
                                        kind: AssetKind::Map,
                                        group: "map pieces (buildings / dungeons)".into(),
                                        image: img,
                                        palette: pal.clone(),
                                    });
                                }
                            }
                        }
                    }
                }
                if let Ok(img) = world_overview(&d, &tiles, 8) {
                    assets.push(Asset {
                        name: "outdoor world (2048x2048 tiles, 1 px per 8x8-tile block)".into(),
                        kind: AssetKind::Map,
                        group: "outdoor world".into(),
                        image: img,
                        palette: pal.clone(),
                    });
                }
            }
            if let Ok(font) = decode_font(&d) {
                let fpal = vec![[0, 0, 0], [255, 255, 255]];
                for (i, img) in font.into_iter().enumerate() {
                    let code = FONT_FIRST_CODE as usize + i;
                    let ch = if (0x21..0x7f).contains(&code) {
                        format!(" '{}'", code as u8 as char)
                    } else {
                        String::new()
                    };
                    assets.push(Asset {
                        name: format!("glyph {i}{ch}"),
                        kind: AssetKind::Font,
                        group: "8x8 font".into(),
                        image: img,
                        palette: fpal.clone(),
                    });
                }
            }
        }
    }
    AmigaAssets { assets, report }
}

/// Downsampled outdoor world: every `step` x `step` block of 8x8 tiles
/// is replaced by one 8x8-pixel image that shows a reduced copy of the
/// block (each source tile becomes `8 / step` pixels), using the 16
/// in-game colours.
pub fn world_overview(data: &[u8], tiles: &MapTiles, step: usize) -> Result<IndexedImage, String> {
    let n = WORLD_TILES / step;
    let mut img = IndexedImage::new(n, n);
    for by in 0..n {
        for bx in 0..n {
            let mut count = [0u32; 16];
            for j in 0..step {
                for i in 0..step {
                    let t = world_tile_index(data, bx * step + i, by * step + j)?;
                    let tile = &tiles.a[t as usize % tiles.a.len()];
                    for &v in &tile.px {
                        count[v as usize % 16] += 1;
                    }
                }
            }
            let best = (0..16).max_by_key(|&k| count[k]).unwrap_or(0);
            img.px[by * n + bx] = best as u8;
        }
    }
    Ok(img)
}
