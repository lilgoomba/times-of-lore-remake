//! Builds the list of browsable Amiga graphics from a [`AmigaSource`].

use crate::bytekiller::{decompress, split_streams};
use crate::graphics::{
    decode_picture, decode_sprite_cell, decode_tile16_block, game_palette, sprite_cell_count,
    zdata_sections, IndexedImage, Rgb, ALLDATA_EXTRA_CELLS_END, ALLDATA_SPRITE_BYTES,
    PICTURE_HEADER,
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
    AmigaAssets { assets, report }
}
