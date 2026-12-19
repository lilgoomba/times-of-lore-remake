//! The illustrated map of Albareth: found among the player's own files
//! at runtime and drawn on the map screen instead of the generated
//! overview (docs/map.md). Nothing of it is stored in this program.
//!
//! Sources, in order:
//! 1. a path given with `--map-image` or `map_image` in settings.ini;
//! 2. an image named `map.png`, `map.jpg`, `map.jpeg` or `albareth.*`
//!    next to the game files, or in the remake's data or config folder
//!    (for example the player's colour scan);
//! 3. the `Map` picture of a WHDLoad install (an IFF ILBM, 640x400, 16
//!    greys), in the game folder or next to it.
//!
//! The alignment is chosen from the picture itself: the WHDLoad picture
//! is 640x400 (8:5), scans of the paper map are about 1.42:1.

use std::path::{Path, PathBuf};

/// A decoded picture, RGB.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u8; 3]>,
}

impl Picture {
    pub fn at(&self, x: usize, y: usize) -> [u8; 3] {
        self.px[y.min(self.h - 1) * self.w + x.min(self.w - 1)]
    }

    /// Bilinear sample at (x, y) in pixels (pixel centres at +0.5).
    pub fn sample(&self, x: f64, y: f64) -> [u8; 3] {
        let fx = (x - 0.5).clamp(0.0, (self.w - 1) as f64);
        let fy = (y - 0.5).clamp(0.0, (self.h - 1) as f64);
        let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (tx, ty) = (fx - x0 as f64, fy - y0 as f64);
        let mut out = [0u8; 3];
        for (c, o) in out.iter_mut().enumerate() {
            let a = self.at(x0, y0)[c] as f64 * (1.0 - tx) + self.at(x1, y0)[c] as f64 * tx;
            let b = self.at(x0, y1)[c] as f64 * (1.0 - tx) + self.at(x1, y1)[c] as f64 * tx;
            *o = (a * (1.0 - ty) + b * ty).round() as u8;
        }
        out
    }
}

/// Where the picture came from, which decides the alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The WHDLoad `Map` picture (640x400).
    Whd,
    /// A scan or photo supplied by the player.
    Scan,
}

#[derive(Debug, Clone)]
pub struct Art {
    pub picture: Picture,
    pub kind: Kind,
    pub path: PathBuf,
}

fn be32(d: &[u8], o: usize) -> usize {
    u32::from_be_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]]) as usize
}

/// Decodes an IFF ILBM picture (uncompressed or ByteRun1), up to 8
/// planes, with or without an interleaved mask.
pub fn decode_ilbm(d: &[u8]) -> Result<Picture, String> {
    if d.len() < 12 || &d[..4] != b"FORM" || &d[8..12] != b"ILBM" {
        return Err("not an IFF ILBM picture".into());
    }
    let end = (8 + be32(d, 4)).min(d.len());
    let mut o = 12;
    let (mut bmhd, mut cmap, mut body) = (None, None, None);
    while o + 8 <= end {
        let id = &d[o..o + 4];
        let n = be32(d, o + 4);
        let data = d
            .get(o + 8..(o + 8 + n).min(d.len()))
            .ok_or("truncated chunk")?;
        match id {
            b"BMHD" => bmhd = Some(data),
            b"CMAP" => cmap = Some(data),
            b"BODY" => body = Some(data),
            _ => {}
        }
        o += 8 + n + (n & 1);
    }
    let h = bmhd.filter(|h| h.len() >= 20).ok_or("no BMHD")?;
    let w = u16::from_be_bytes([h[0], h[1]]) as usize;
    let ht = u16::from_be_bytes([h[2], h[3]]) as usize;
    let planes = h[8] as usize;
    let mask = h[9] == 1;
    let comp = h[10];
    if w == 0 || ht == 0 || w > 8192 || ht > 8192 || planes == 0 || planes > 8 {
        return Err(format!("unsupported ILBM ({w}x{ht}, {planes} planes)"));
    }
    if comp > 1 {
        return Err(format!("unsupported ILBM compression {comp}"));
    }
    let pal = cmap.ok_or("no CMAP")?;
    let body = body.ok_or("no BODY")?;
    let row_bytes = w.div_ceil(16) * 2;
    let rows_per_line = planes + usize::from(mask);
    let mut px = vec![[0u8; 3]; w * ht];
    let mut pos = 0;
    let mut line = vec![0u8; row_bytes * rows_per_line];
    for y in 0..ht {
        if comp == 0 {
            let src = body.get(pos..pos + line.len()).ok_or("BODY too short")?;
            line.copy_from_slice(src);
            pos += line.len();
        } else {
            let mut done = 0;
            while done < line.len() {
                let n = *body.get(pos).ok_or("BODY too short")?;
                pos += 1;
                if n < 128 {
                    let count = n as usize + 1;
                    let src = body.get(pos..pos + count).ok_or("BODY too short")?;
                    for &b in src {
                        if done < line.len() {
                            line[done] = b;
                            done += 1;
                        }
                    }
                    pos += count;
                } else if n > 128 {
                    let count = 257 - n as usize;
                    let b = *body.get(pos).ok_or("BODY too short")?;
                    pos += 1;
                    for _ in 0..count {
                        if done < line.len() {
                            line[done] = b;
                            done += 1;
                        }
                    }
                }
            }
        }
        for x in 0..w {
            let mut c = 0usize;
            for p in 0..planes {
                let b = line[p * row_bytes + (x >> 3)];
                c |= (((b >> (7 - (x & 7))) & 1) as usize) << p;
            }
            let i = c * 3;
            px[y * w + x] = if i + 2 < pal.len() {
                [pal[i], pal[i + 1], pal[i + 2]]
            } else {
                [0, 0, 0]
            };
        }
    }
    Ok(Picture { w, h: ht, px })
}

fn decode_png(d: &[u8]) -> Result<Picture, String> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(d));
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut r = dec.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let (w, h) = (info.width as usize, info.height as usize);
    let ch = info.color_type.samples();
    let mut px = Vec::with_capacity(w * h);
    for p in buf[..info.buffer_size()].chunks(ch) {
        px.push(match info.color_type {
            png::ColorType::Grayscale | png::ColorType::GrayscaleAlpha => [p[0], p[0], p[0]],
            _ => [p[0], p[1], p[2]],
        });
    }
    Ok(Picture { w, h, px })
}

fn decode_jpeg(d: &[u8]) -> Result<Picture, String> {
    let mut dec = jpeg_decoder::Decoder::new(std::io::Cursor::new(d));
    let data = dec.decode().map_err(|e| e.to_string())?;
    let info = dec.info().ok_or("no JPEG info")?;
    let (w, h) = (info.width as usize, info.height as usize);
    let px = match info.pixel_format {
        jpeg_decoder::PixelFormat::RGB24 => data.chunks(3).map(|p| [p[0], p[1], p[2]]).collect(),
        jpeg_decoder::PixelFormat::L8 => data.iter().map(|&g| [g, g, g]).collect(),
        other => return Err(format!("unsupported JPEG pixel format {other:?}")),
    };
    Ok(Picture { w, h, px })
}

/// Decodes a picture by its contents: ILBM, PNG or JPEG.
pub fn decode(d: &[u8]) -> Result<(Picture, bool), String> {
    if d.starts_with(b"FORM") {
        return decode_ilbm(d).map(|p| (p, true));
    }
    if d.starts_with(b"\x89PNG") {
        return decode_png(d).map(|p| (p, false));
    }
    if d.starts_with(&[0xFF, 0xD8]) {
        return decode_jpeg(d).map(|p| (p, false));
    }
    // ByteKiller-compressed ILBM?
    let (_, streams) = tol_amiga::bytekiller::split_streams(d);
    {
        if let Some(s) = streams.first() {
            if s.data.starts_with(b"FORM") {
                return decode_ilbm(&s.data).map(|p| (p, true));
            }
        }
    }
    Err("not a PNG, JPEG or IFF ILBM picture".into())
}

const IMAGE_NAMES: [&str; 6] = [
    "map.png",
    "map.jpg",
    "map.jpeg",
    "albareth.png",
    "albareth.jpg",
    "albareth.jpeg",
];

fn find_ci(dir: &Path, names: &[&str]) -> Option<PathBuf> {
    let rd = std::fs::read_dir(dir).ok()?;
    let mut found: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.file_name()
                    .map(|n| {
                        names
                            .iter()
                            .any(|m| n.to_string_lossy().eq_ignore_ascii_case(m))
                    })
                    .unwrap_or(false)
        })
        .collect();
    found.sort();
    found.into_iter().next()
}

/// Candidate folders: the game folder (or the folder of the ADF), its
/// parent and grandparent (a WHDLoad install keeps `Map` above `data`),
/// then the remake's data and config folders.
pub fn search_dirs(amiga: Option<&Path>) -> Vec<PathBuf> {
    let own: Vec<PathBuf> = [crate::settings::data_dir(), crate::settings::config_dir()]
        .into_iter()
        .flatten()
        .collect();
    search_dirs_in(amiga, &own)
}

/// [`search_dirs`] with the remake's own folders given.
fn search_dirs_in(amiga: Option<&Path>, own: &[PathBuf]) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(p) = amiga {
        let base = if p.is_dir() {
            p.to_path_buf()
        } else {
            p.parent().map(Path::to_path_buf).unwrap_or_default()
        };
        let mut d = Some(base);
        for _ in 0..3 {
            let Some(cur) = d else { break };
            if !dirs.contains(&cur) {
                dirs.push(cur.clone());
            }
            d = cur.parent().map(Path::to_path_buf);
        }
    }
    for d in own.iter().cloned() {
        if !dirs.contains(&d) {
            dirs.push(d);
        }
    }
    dirs
}

fn try_file(p: &Path, notes: &mut Vec<String>) -> Option<Art> {
    let d = match std::fs::read(p) {
        Ok(d) => d,
        Err(e) => {
            notes.push(format!("map image {}: {e}", p.display()));
            return None;
        }
    };
    match decode(&d) {
        Ok((picture, _)) => {
            let kind = Kind::detect(&picture);
            Some(Art {
                picture,
                kind,
                path: p.to_path_buf(),
            })
        }
        Err(e) => {
            notes.push(format!("map image {}: {e}", p.display()));
            None
        }
    }
}

impl Kind {
    /// Which alignment a picture needs, from its shape: the WHDLoad
    /// picture is 640x400, and scaled copies keep that 8:5 ratio; scans
    /// of the paper map are about 1.42:1 (2203x1551).
    pub fn detect(p: &Picture) -> Kind {
        if (p.w, p.h) == (640, 400) {
            return Kind::Whd;
        }
        let aspect = p.w as f64 / p.h.max(1) as f64;
        let whd = (640.0f64 / 400.0).ln();
        let scan = (2203.0f64 / 1551.0).ln();
        if (aspect.ln() - whd).abs() < (aspect.ln() - scan).abs() {
            Kind::Whd
        } else {
            Kind::Scan
        }
    }

    /// The landmarks for this kind of picture.
    pub fn landmarks(self) -> &'static [Landmark] {
        match self {
            Kind::Whd => WHD_LANDMARKS,
            Kind::Scan => SCAN_LANDMARKS,
        }
    }
}

/// Finds and decodes the illustrated map. Returns notes about files
/// that were found but could not be read. A path given by the player
/// wins; then a picture the player put next to the game files or in the
/// remake's folders; then the WHDLoad `Map` picture.
pub fn find(explicit: Option<&Path>, amiga: Option<&Path>) -> (Option<Art>, Vec<String>) {
    let mut notes = Vec::new();
    if let Some(p) = explicit {
        let a = try_file(p, &mut notes);
        return (a, notes);
    }
    let dirs = search_dirs(amiga);
    for d in &dirs {
        if let Some(p) = find_ci(d, &IMAGE_NAMES) {
            if let Some(a) = try_file(&p, &mut notes) {
                return (Some(a), notes);
            }
        }
    }
    for d in &dirs {
        if let Some(p) = find_ci(d, &["Map"]) {
            if let Some(a) = try_file(&p, &mut notes) {
                if a.kind == Kind::Whd {
                    return (Some(a), notes);
                }
            }
        }
    }
    (None, notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ilbm_2x2() -> Vec<u8> {
        // 2x2, 1 plane, uncompressed: pixels 1 0 / 0 1.
        let mut v = b"FORM".to_vec();
        v.extend_from_slice(&0u32.to_be_bytes());
        v.extend_from_slice(b"ILBM");
        v.extend_from_slice(b"BMHD");
        v.extend_from_slice(&20u32.to_be_bytes());
        v.extend_from_slice(&[0, 2, 0, 2, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 2]);
        v.extend_from_slice(b"CMAP");
        v.extend_from_slice(&6u32.to_be_bytes());
        v.extend_from_slice(&[0, 0, 0, 9, 8, 7]);
        v.extend_from_slice(b"BODY");
        v.extend_from_slice(&4u32.to_be_bytes());
        v.extend_from_slice(&[0x80, 0, 0x40, 0]);
        let n = (v.len() - 8) as u32;
        v[4..8].copy_from_slice(&n.to_be_bytes());
        v
    }

    #[test]
    fn ilbm_decodes() {
        let p = decode_ilbm(&ilbm_2x2()).unwrap();
        assert_eq!((p.w, p.h), (2, 2));
        assert_eq!(p.px, vec![[9, 8, 7], [0, 0, 0], [0, 0, 0], [9, 8, 7]]);
        assert!(decode(b"hello").is_err());
    }

    #[test]
    fn sources_in_order_and_fallback() {
        let dir = std::env::temp_dir().join(format!("tol-mapart-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let game = dir.join("TimesOfLore/data");
        std::fs::create_dir_all(&game).unwrap();
        // Keep the remake's own folders out of this test.
        let data = dir.join("xdg-data");
        let config = dir.join("xdg-config");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::create_dir_all(&config).unwrap();
        // Nothing: no art.
        let (a, _) = find_in(None, Some(&game), &[data.clone(), config.clone()]);
        assert!(a.is_none());
        // A user image next to the game files that cannot be read is reported.
        let img = dir.join("TimesOfLore/map.png");
        std::fs::write(&img, b"not really").unwrap();
        let (_, notes) = find_in(None, Some(&game), &[data.clone(), config.clone()]);
        assert_eq!(notes.len(), 1, "unreadable image reported");
        // The WHD Map picture above the data folder is used if no user image can be.
        std::fs::write(dir.join("TimesOfLore/Map"), ilbm_2x2()).unwrap();
        let (a, _) = find_in(None, Some(&game), &[data.clone(), config.clone()]);
        assert!(a.is_none(), "2x2 ILBM is not the 640x400 map");
        // An explicit path that cannot be read: none (generated map).
        let (a, _) = find_in(Some(&img), Some(&game), &[]);
        assert!(a.is_none());
        let (a, n) = find_in(Some(&dir.join("nope.png")), Some(&game), &[]);
        assert!(a.is_none() && n.len() == 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn user_picture_before_whd_map_and_explicit_first() {
        let dir = std::env::temp_dir().join(format!("tol-mapart-order-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let game = dir.join("TimesOfLore/data");
        std::fs::create_dir_all(&game).unwrap();
        let data = dir.join("xdg-data");
        std::fs::create_dir_all(&data).unwrap();
        // A stand-in for the WHDLoad Map picture: a 64x40 PNG (8:5).
        let whd_png: &[u8] = &WHD_PNG;
        std::fs::write(dir.join("TimesOfLore/Map"), whd_png).unwrap();
        let own = [data.join("times-of-lore-remake")];
        let (a, n) = find_in(None, Some(&game), &own);
        let a = a.unwrap_or_else(|| panic!("WHD-shaped picture: {n:?}"));
        assert_eq!(a.kind, Kind::Whd);
        // The player's own picture in the data folder wins over it.
        let user = data.join("times-of-lore-remake");
        std::fs::create_dir_all(&user).unwrap();
        std::fs::write(user.join("map.jpg"), SCAN_PNG).unwrap();
        let (a, _) = find_in(None, Some(&game), &own);
        let a = a.expect("user picture");
        assert_eq!(a.path, user.join("map.jpg"));
        assert_eq!(a.kind, Kind::Scan);
        // An explicit path wins over both.
        let (a, _) = find_in(Some(&dir.join("TimesOfLore/Map")), Some(&game), &own);
        assert_eq!(a.unwrap().kind, Kind::Whd);
        let _ = std::fs::remove_dir_all(&dir);
    }

    const SCAN_PNG: [u8; 79] = [
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 22, 0, 0, 0, 15, 8,
        2, 0, 0, 0, 111, 15, 168, 63, 0, 0, 0, 22, 73, 68, 65, 84, 120, 156, 99, 104, 160, 24, 48,
        140, 26, 49, 106, 196, 168, 17, 67, 192, 8, 0, 222, 82, 239, 16, 106, 197, 213, 8, 0, 0, 0,
        0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];
    const WHD_PNG: [u8; 186] = [
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 64, 0, 0, 0, 40, 8,
        2, 0, 0, 0, 193, 172, 107, 190, 0, 0, 0, 129, 73, 68, 65, 84, 120, 156, 213, 206, 65, 17,
        0, 0, 12, 131, 48, 164, 87, 250, 68, 240, 224, 22, 5, 97, 207, 81, 7, 44, 234, 128, 69, 29,
        176, 168, 3, 22, 117, 192, 162, 14, 88, 212, 1, 139, 58, 96, 81, 7, 44, 234, 128, 69, 29,
        176, 168, 3, 22, 117, 192, 162, 14, 88, 212, 1, 139, 58, 96, 81, 7, 44, 234, 128, 69, 29,
        176, 168, 3, 22, 117, 192, 162, 14, 88, 212, 1, 139, 58, 96, 81, 7, 44, 234, 128, 69, 29,
        176, 168, 3, 22, 117, 192, 162, 14, 88, 212, 1, 139, 58, 96, 81, 7, 44, 234, 128, 69, 29,
        176, 168, 3, 22, 117, 192, 162, 14, 88, 212, 1, 235, 0, 95, 127, 0, 226, 2, 204, 83, 54, 0,
        0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];

    #[test]
    fn alignment_from_picture_shape() {
        let pic = |w, h| Picture {
            w,
            h,
            px: vec![[0; 3]; w * h],
        };
        assert_eq!(Kind::detect(&pic(640, 400)), Kind::Whd);
        assert_eq!(Kind::detect(&pic(320, 200)), Kind::Whd);
        assert_eq!(Kind::detect(&pic(2203, 1551)), Kind::Scan);
        assert_eq!(Kind::detect(&pic(1100, 775)), Kind::Scan);
    }

    /// The remake's own folders, given directly instead of through
    /// `XDG_DATA_HOME` / `XDG_CONFIG_HOME`, so tests running in parallel
    /// cannot change each other's folders. Otherwise the same as
    /// [`find`].
    fn find_in(
        explicit: Option<&Path>,
        amiga: Option<&Path>,
        own: &[std::path::PathBuf],
    ) -> (Option<Art>, Vec<String>) {
        let mut notes = Vec::new();
        if let Some(p) = explicit {
            let a = try_file(p, &mut notes);
            return (a, notes);
        }
        let dirs = search_dirs_in(amiga, own);
        for d in &dirs {
            if let Some(p) = find_ci(d, &IMAGE_NAMES) {
                if let Some(a) = try_file(&p, &mut notes) {
                    return (Some(a), notes);
                }
            }
        }
        for d in &dirs {
            if let Some(p) = find_ci(d, &["Map"]) {
                if let Some(a) = try_file(&p, &mut notes) {
                    if a.kind == Kind::Whd {
                        return (Some(a), notes);
                    }
                }
            }
        }
        (None, notes)
    }
    #[test]
    fn warp_inverse_round_trips() {
        for (lm, w, h) in [
            (SCAN_LANDMARKS, 2203usize, 1551usize),
            (WHD_LANDMARKS, 640, 400),
        ] {
            let warp = Warp::new(lm, w, h).unwrap();
            for x in (300..2000).step_by(100) {
                for y in (50..1500).step_by(100) {
                    let (px, py) = warp.map(x as f64, y as f64);
                    let (bx, by) = warp.unmap(px, py);
                    assert!((bx - x as f64).abs() < 0.01 && (by - y as f64).abs() < 0.01);
                }
            }
        }
    }

    /// Thin-plate spline from control points.
    fn warp_hits_every_landmark_and_stays_smooth() {
        for lm in [SCAN_LANDMARKS, WHD_LANDMARKS] {
            let (w, h) = (2203usize, 1551usize);
            let warp = Warp::new(lm, w, h).unwrap();
            for &(x, y, fx, fy) in lm {
                let (px, py) = warp.map(x, y);
                assert!((px - fx * w as f64).abs() < 1e-6, "{px}");
                assert!((py - fy * h as f64).abs() < 1e-6, "{py}");
            }
            // Nearby points stay near: moving 8 tiles moves the picture
            // by a similar small amount everywhere on the land.
            for x in (300..2000).step_by(50) {
                for y in (40..1500).step_by(50) {
                    let (a, b) = warp.map(x as f64, y as f64);
                    let (c, d) = warp.map(x as f64 + 8.0, y as f64 + 8.0);
                    let dist = (c - a).hypot(d - b);
                    assert!(dist > 2.0 && dist < 40.0, "({x},{y}): {dist}");
                }
            }
            // East is right, south is down.
            let (x0, _) = warp.map(700.0, 700.0);
            let (x1, _) = warp.map(1700.0, 700.0);
            let (_, y0) = warp.map(1000.0, 200.0);
            let (_, y1) = warp.map(1000.0, 1300.0);
            assert!(x1 > x0 && y1 > y0);
        }
        assert!(Warp::new(&SCAN_LANDMARKS[..2], 100, 100).is_none());
    }

    #[test]
    fn warp_maps_landmarks() {
        warp_hits_every_landmark_and_stays_smooth();
    }

    /// With the player's own files: the WHDLoad `Map` picture (a folder
    /// given in `TOL_AMIGA`, or the folder above `data`), and a scan in
    /// `TOL_MAP_SCAN` if given.
    #[test]
    fn real_files_whd_map_and_scan() {
        let Some(p) = std::env::var_os("TOL_AMIGA") else {
            eprintln!("TOL_AMIGA not set; skipped");
            return;
        };
        let p = PathBuf::from(p);
        if p.is_dir() {
            let (a, notes) = find(None, Some(&p.join("data")));
            let whd = p.join("Map");
            if let Some(a) = &a {
                // A picture the player supplied wins over the WHD Map.
                let user = IMAGE_NAMES.iter().any(|n| {
                    a.path
                        .file_name()
                        .is_some_and(|f| f.to_string_lossy().eq_ignore_ascii_case(n))
                });
                assert!(
                    user || a.path == whd,
                    "unexpected source {}",
                    a.path.display()
                );
            }
            if whd.is_file() {
                let (a, notes) = find(Some(&whd), Some(&p));
                let a = a.unwrap_or_else(|| panic!("WHD Map not read: {notes:?}"));
                assert_eq!(a.kind, Kind::Whd);
                assert_eq!((a.picture.w, a.picture.h), (640, 400));
            }
            let _ = notes;
        }
        // The ADF has no map picture: no art unless the player adds one.
        if let Some(scan) = std::env::var_os("TOL_MAP_SCAN") {
            let scan = PathBuf::from(scan);
            let (a, notes) = find(Some(&scan), None);
            let a = a.unwrap_or_else(|| panic!("scan not read: {notes:?}"));
            assert_eq!(a.kind, Kind::Scan);
            assert!(a.picture.w > 1000 && a.picture.h > 700);
        }
    }
}

/// Landmarks that exist both in the world and on the illustration:
/// (world tile x, y, fraction of the picture's width, of its height).
/// Plain numbers, measured by hand on the pictures.
pub type Landmark = (f64, f64, f64, f64);

/// For scans and photos of the paper map (as the 2203x1551 scan).
pub const SCAN_LANDMARKS: &[Landmark] = &[
    (664.0, 592.0, 0.3382, 0.3643),   // Eralan
    (688.0, 1224.0, 0.3563, 0.7898),  // Lankwell
    (1216.0, 160.0, 0.6060, 0.0825),  // Rhyder
    (1376.0, 672.0, 0.6491, 0.4030),  // Treela
    (1512.0, 912.0, 0.7762, 0.5770),  // Hampton
    (1872.0, 1408.0, 0.9192, 0.8962), // Ganestor
    (1880.0, 352.0, 0.8625, 0.2437),  // Temple of Angor
    (1112.0, 344.0, 0.4163, 0.1515),  // the tower in the Dark Forest
    (1112.0, 1008.0, 0.5184, 0.6035), // the Last Hope Inn
];

/// For the WHDLoad `Map` picture (640x400).
pub const WHD_LANDMARKS: &[Landmark] = &[
    (664.0, 592.0, 0.3375, 0.4000),
    (688.0, 1224.0, 0.3531, 0.7900),
    (1216.0, 160.0, 0.6063, 0.1050),
    (1376.0, 672.0, 0.6469, 0.4150),
    (1512.0, 912.0, 0.7703, 0.5800),
    (1872.0, 1408.0, 0.9031, 0.8750),
    (1880.0, 352.0, 0.8469, 0.2500),
    (1112.0, 344.0, 0.4156, 0.1875),
    (1112.0, 1008.0, 0.5156, 0.6125),
];

fn u(r2: f64) -> f64 {
    if r2 <= 1e-12 {
        0.0
    } else {
        0.5 * r2 * r2.ln()
    }
}

/// Solves `a x = b` by Gaussian elimination with partial pivoting.
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for col in 0..n {
        let piv = (col..n).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))?;
        if a[piv][col].abs() < 1e-12 {
            return None;
        }
        a.swap(col, piv);
        b.swap(col, piv);
        for r in col + 1..n {
            let f = a[r][col] / a[col][col];
            if f != 0.0 {
                for c in col..n {
                    let v = a[col][c];
                    a[r][c] -= f * v;
                }
                b[r] -= f * b[col];
            }
        }
    }
    let mut x = vec![0.0; n];
    for r in (0..n).rev() {
        let s: f64 = (r + 1..n).map(|c| a[r][c] * x[c]).sum();
        x[r] = (b[r] - s) / a[r][r];
    }
    Some(x)
}

/// A thin-plate spline from world tiles to picture pixels: an affine
/// part plus a smooth correction that meets every landmark exactly.
#[derive(Debug, Clone)]
pub struct Warp {
    pts: Vec<(f64, f64)>,
    wx: Vec<f64>,
    wy: Vec<f64>,
}

impl Warp {
    pub fn new(landmarks: &[Landmark], w: usize, h: usize) -> Option<Warp> {
        let n = landmarks.len();
        if n < 3 {
            return None;
        }
        let pts: Vec<(f64, f64)> = landmarks.iter().map(|l| (l.0, l.1)).collect();
        let m = n + 3;
        let mut a = vec![vec![0.0; m]; m];
        for i in 0..n {
            for j in 0..n {
                let (dx, dy) = (pts[i].0 - pts[j].0, pts[i].1 - pts[j].1);
                a[i][j] = u(dx * dx + dy * dy);
            }
            a[i][n] = 1.0;
            a[i][n + 1] = pts[i].0;
            a[i][n + 2] = pts[i].1;
            a[n][i] = 1.0;
            a[n + 1][i] = pts[i].0;
            a[n + 2][i] = pts[i].1;
        }
        let bx: Vec<f64> = landmarks
            .iter()
            .map(|l| l.2 * w as f64)
            .chain([0.0; 3])
            .collect();
        let by: Vec<f64> = landmarks
            .iter()
            .map(|l| l.3 * h as f64)
            .chain([0.0; 3])
            .collect();
        let wx = solve(a.clone(), bx)?;
        let wy = solve(a, by)?;
        Some(Warp { pts, wx, wy })
    }

    /// Picture pixel for a world tile.
    pub fn map(&self, x: f64, y: f64) -> (f64, f64) {
        let n = self.pts.len();
        let mut sx = self.wx[n] + self.wx[n + 1] * x + self.wx[n + 2] * y;
        let mut sy = self.wy[n] + self.wy[n + 1] * x + self.wy[n + 2] * y;
        for (i, &(px, py)) in self.pts.iter().enumerate() {
            let r2 = (x - px) * (x - px) + (y - py) * (y - py);
            let k = u(r2);
            sx += self.wx[i] * k;
            sy += self.wy[i] * k;
        }
        (sx, sy)
    }
}

impl Warp {
    /// World tile for a picture pixel: the inverse of [`Warp::map`], by
    /// Newton's method (used for the fog of war and the check overlay).
    pub fn unmap(&self, px: f64, py: f64) -> (f64, f64) {
        let n = self.pts.len();
        // Start from the inverse of the affine part.
        let (a, b, c) = (self.wx[n], self.wx[n + 1], self.wx[n + 2]);
        let (d, e, f) = (self.wy[n], self.wy[n + 1], self.wy[n + 2]);
        let det = b * f - c * e;
        let (mut x, mut y) = if det.abs() > 1e-12 {
            (
                (f * (px - a) - c * (py - d)) / det,
                (-e * (px - a) + b * (py - d)) / det,
            )
        } else {
            (1000.0, 700.0)
        };
        let err = |x: f64, y: f64| {
            let (mx, my) = self.map(x, y);
            (mx - px).hypot(my - py)
        };
        // Newton with a line search, so it cannot run away.
        for _ in 0..60 {
            let (mx, my) = self.map(x, y);
            let (rx, ry) = (mx - px, my - py);
            if rx.abs() + ry.abs() < 1e-7 {
                break;
            }
            let h = 0.5;
            let (ax, ay) = self.map(x + h, y);
            let (bx, by) = self.map(x, y + h);
            let (jxx, jyx) = ((ax - mx) / h, (ay - my) / h);
            let (jxy, jyy) = ((bx - mx) / h, (by - my) / h);
            let jd = jxx * jyy - jxy * jyx;
            if jd.abs() < 1e-12 {
                break;
            }
            let dx = (jyy * rx - jxy * ry) / jd;
            let dy = (-jyx * rx + jxx * ry) / jd;
            let e0 = err(x, y);
            let mut t = 1.0;
            let mut moved = false;
            for _ in 0..12 {
                if err(x - t * dx, y - t * dy) < e0 {
                    x -= t * dx;
                    y -= t * dy;
                    moved = true;
                    break;
                }
                t /= 2.0;
            }
            if !moved {
                break;
            }
        }
        if err(x, y) > 1e-3 {
            // Last resort: the landmark nearest in the picture.
            let mut best = f64::INFINITY;
            for &(lx, ly) in &self.pts {
                let (mx, my) = self.map(lx, ly);
                let d = (mx - px).hypot(my - py);
                if d < best {
                    best = d;
                    x = lx;
                    y = ly;
                }
            }
        }
        (x, y)
    }
}
