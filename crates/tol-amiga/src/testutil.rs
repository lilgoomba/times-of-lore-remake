//! Helpers for unit tests (synthetic data only).

/// Decodes a hex string (whitespace ignored).
pub fn hex(s: &str) -> Vec<u8> {
    let s: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(s.len() % 2 == 0);
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

const BLOCK: usize = 512;

fn put32(b: &mut [u8], o: usize, v: u32) {
    b[o..o + 4].copy_from_slice(&v.to_be_bytes());
}

fn set_checksum(b: &mut [u8]) {
    put32(b, 20, 0);
    let mut s = 0u32;
    for i in 0..BLOCK / 4 {
        s = s.wrapping_add(u32::from_be_bytes(b[i * 4..i * 4 + 4].try_into().unwrap()));
    }
    put32(b, 20, s.wrapping_neg());
}

fn name(b: &mut [u8], n: &str) {
    b[432] = n.len() as u8;
    b[433..433 + n.len()].copy_from_slice(n.as_bytes());
}

/// AmigaDOS hash of an upper-cased name.
fn hash(n: &str) -> usize {
    let mut h = n.len() as u32;
    for c in n.to_ascii_uppercase().bytes() {
        h = h.wrapping_mul(13).wrapping_add(c as u32) & 0x7ff;
    }
    (h % 72) as usize
}

/// Builds a small AmigaDOS OFS floppy image.
///
/// `files` = `(path, contents)`; directories are created as needed. A file
/// listed in `damage` gets one of its data blocks zeroed (like the damaged
/// entry on the real disk).
pub fn build_ofs_image(volume: &str, files: &[(&str, Vec<u8>)], damage: &[&str]) -> Vec<u8> {
    let mut img = vec![0u8; 1760 * BLOCK];
    img[0..4].copy_from_slice(b"DOS\0");
    let mut next_free = 2usize;
    let mut alloc = || -> u32 {
        if next_free == 880 {
            next_free += 1;
        }
        let b = next_free as u32;
        next_free += 1;
        assert!(next_free < 1760);
        b
    };
    let mut dirs: Vec<(String, u32)> = vec![(String::new(), 880)];
    put32(&mut img[880 * BLOCK..], 0, 2);
    put32(&mut img[880 * BLOCK..], 508, 1);
    name(&mut img[880 * BLOCK..], volume);

    let add_to_dir = |img: &mut Vec<u8>, dir: u32, n: &str, blk: u32| {
        let h = 24 + 4 * hash(n);
        let base = dir as usize * BLOCK;
        let slot = u32::from_be_bytes(img[base + h..base + h + 4].try_into().unwrap());
        if slot == 0 {
            put32(&mut img[base..], h, blk);
        } else {
            let mut cur = slot;
            loop {
                let nx_off = cur as usize * BLOCK + 496;
                let nx = u32::from_be_bytes(img[nx_off..nx_off + 4].try_into().unwrap());
                if nx == 0 {
                    put32(&mut img[cur as usize * BLOCK..], 496, blk);
                    break;
                }
                cur = nx;
            }
        }
    };

    for (path, contents) in files {
        let parts: Vec<&str> = path.split('/').collect();
        let mut parent = 880u32;
        let mut dir_path = String::new();
        for d in &parts[..parts.len() - 1] {
            dir_path = format!("{dir_path}{d}/");
            match dirs.iter().find(|(p, _)| p == &dir_path) {
                Some((_, b)) => parent = *b,
                None => {
                    let b = alloc();
                    let blk = &mut img[b as usize * BLOCK..(b as usize + 1) * BLOCK];
                    put32(blk, 0, 2);
                    put32(blk, 4, b);
                    put32(blk, 508, 2);
                    put32(blk, 500, parent);
                    name(blk, d);
                    add_to_dir(&mut img, parent, d, b);
                    dirs.push((dir_path.clone(), b));
                    parent = b;
                }
            }
        }
        let fname = parts[parts.len() - 1];
        let hdr = alloc();
        let mut data_blocks = Vec::new();
        for chunk in contents.chunks(488) {
            let db = alloc();
            let b = &mut img[db as usize * BLOCK..(db as usize + 1) * BLOCK];
            put32(b, 0, 8);
            put32(b, 4, hdr);
            put32(b, 12, chunk.len() as u32);
            b[24..24 + chunk.len()].copy_from_slice(chunk);
            data_blocks.push(db);
        }
        let mut groups: Vec<Vec<u32>> = data_blocks.chunks(72).map(|c| c.to_vec()).collect();
        if groups.is_empty() {
            groups.push(Vec::new());
        }
        let mut ext_blocks = Vec::new();
        for _ in 1..groups.len() {
            ext_blocks.push(alloc());
        }
        for (gi, g) in groups.iter().enumerate() {
            let bno = if gi == 0 { hdr } else { ext_blocks[gi - 1] } as usize;
            let b = &mut img[bno * BLOCK..(bno + 1) * BLOCK];
            put32(b, 0, if gi == 0 { 2 } else { 16 });
            put32(b, 4, bno as u32);
            put32(b, 8, g.len() as u32);
            for (k, p) in g.iter().enumerate() {
                put32(b, 24 + 4 * (71 - k), *p);
            }
            if gi + 1 < groups.len() {
                put32(b, 504, ext_blocks[gi]);
            }
            put32(b, 508, 0xffff_fffd);
            if gi == 0 {
                put32(b, 324, contents.len() as u32);
                put32(b, 500, parent);
                name(b, fname);
            } else {
                put32(b, 500, hdr);
            }
        }
        add_to_dir(&mut img, parent, fname, hdr);
        if damage.contains(path) && !data_blocks.is_empty() {
            let db = data_blocks[1.min(data_blocks.len() - 1)] as usize;
            img[db * BLOCK..(db + 1) * BLOCK].fill(0);
        }
    }
    for b in 0..1760 {
        set_checksum(&mut img[b * BLOCK..(b + 1) * BLOCK]);
    }
    img
}
