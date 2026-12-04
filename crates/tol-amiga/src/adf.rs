//! Read-only reader for AmigaDOS OFS floppy images (ADF, 880 KiB =
//! 80 cylinders x 2 sides x 11 sectors x 512 bytes).
//!
//! Layout used here (all values big-endian):
//! - blocks 0-1: boot block (`DOS\0` = OFS, `DOS\1` = FFS)
//! - block 880: root block (secondary type 1)
//! - header blocks (type 2): 72-entry hash table at offset 24; for files
//!   the same area holds the data-block pointers stored from the end
//!   (entry 71 = first data block); byte size at 324; name length at 432,
//!   name at 433; next entry of the hash chain at 496; parent at 500;
//!   extension block at 504; secondary type at 508 (-3 = file, 2 = dir)
//! - OFS data blocks (type 8): 24-byte header (data size at 12), 488 bytes
//!   of data
//!
//! Damaged entries (for example a deleted file whose data blocks were
//! reused) are reported instead of aborting the listing.

use std::fmt;

pub const BLOCK_SIZE: usize = 512;
pub const ADF_SIZE: usize = 80 * 2 * 11 * BLOCK_SIZE;
const ROOT_BLOCK: usize = 880;
const HASH_TABLE_ENTRIES: usize = 72;
const OFS_DATA_BYTES: usize = BLOCK_SIZE - 24;

const T_HEADER: u32 = 2;
const T_DATA: u32 = 8;
const T_LIST: u32 = 16;
const ST_ROOT: u32 = 1;
const ST_USERDIR: u32 = 2;
const ST_FILE: u32 = 0xffff_fffd;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdfError {
    WrongSize(usize),
    NotAmigaDos,
    Ffs,
    BadRoot,
}

impl fmt::Display for AdfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AdfError::WrongSize(n) => write!(
                f,
                "not a standard DD floppy image: {n} bytes (expected {ADF_SIZE})"
            ),
            AdfError::NotAmigaDos => write!(f, "no AmigaDOS boot block (not 'DOS')"),
            AdfError::Ffs => write!(f, "FFS disk; only OFS is supported"),
            AdfError::BadRoot => write!(f, "root block is not valid"),
        }
    }
}

impl std::error::Error for AdfError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DosType {
    Ofs,
    Ffs,
}

#[derive(Debug, Clone)]
pub struct Entry {
    /// Path from the root, e.g. `tol_data/TOL.PIC`.
    pub path: String,
    pub is_dir: bool,
    /// Size from the file header.
    pub size: u32,
    pub header_block: u32,
    /// File contents, or an error message if the block chain is damaged.
    pub data: Result<Vec<u8>, String>,
}

pub struct Adf<'a> {
    data: &'a [u8],
    pub dos_type: DosType,
    pub volume_name: String,
}

fn be32(b: &[u8], o: usize) -> u32 {
    u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

fn block_name(b: &[u8]) -> String {
    let len = (b[432] as usize).min(30);
    b[433..433 + len]
        .iter()
        .map(|&c| {
            if (0x20..0x7f).contains(&c) {
                c as char
            } else {
                '?'
            }
        })
        .collect()
}

/// AmigaDOS block checksum: the sum of all 128 longs is zero.
fn checksum_ok(b: &[u8]) -> bool {
    let mut s: u32 = 0;
    for i in 0..BLOCK_SIZE / 4 {
        s = s.wrapping_add(be32(b, i * 4));
    }
    s == 0
}

impl<'a> Adf<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Adf<'a>, AdfError> {
        if data.len() != ADF_SIZE {
            return Err(AdfError::WrongSize(data.len()));
        }
        if &data[0..3] != b"DOS" {
            return Err(AdfError::NotAmigaDos);
        }
        let dos_type = match data[3] & 1 {
            0 => DosType::Ofs,
            _ => return Err(AdfError::Ffs),
        };
        let root = &data[ROOT_BLOCK * BLOCK_SIZE..(ROOT_BLOCK + 1) * BLOCK_SIZE];
        if be32(root, 0) != T_HEADER || be32(root, BLOCK_SIZE - 4) != ST_ROOT {
            return Err(AdfError::BadRoot);
        }
        Ok(Adf {
            data,
            dos_type,
            volume_name: block_name(root),
        })
    }

    fn block(&self, n: u32) -> Option<&'a [u8]> {
        let n = n as usize;
        if n == 0 || n >= ADF_SIZE / BLOCK_SIZE {
            return None;
        }
        Some(&self.data[n * BLOCK_SIZE..(n + 1) * BLOCK_SIZE])
    }

    /// Lists all files and directories, depth first, in hash-table order.
    pub fn entries(&self) -> Vec<Entry> {
        let mut out = Vec::new();
        let mut visited = vec![false; ADF_SIZE / BLOCK_SIZE];
        visited[ROOT_BLOCK] = true;
        self.walk(ROOT_BLOCK as u32, "", &mut out, &mut visited, 0);
        out
    }

    fn walk(
        &self,
        dir: u32,
        prefix: &str,
        out: &mut Vec<Entry>,
        visited: &mut [bool],
        depth: usize,
    ) {
        if depth > 8 {
            return;
        }
        let Some(d) = self.block(dir) else { return };
        for i in 0..HASH_TABLE_ENTRIES {
            let mut h = be32(d, 24 + 4 * i);
            let mut chain = 0;
            while h != 0 && chain < 256 {
                chain += 1;
                if (h as usize) < visited.len() {
                    if visited[h as usize] {
                        break;
                    }
                    visited[h as usize] = true;
                }
                let Some(e) = self.block(h) else { break };
                let name = block_name(e);
                let path = format!("{prefix}{name}");
                let st = be32(e, BLOCK_SIZE - 4);
                if be32(e, 0) == T_HEADER && st == ST_USERDIR {
                    out.push(Entry {
                        path: format!("{path}/"),
                        is_dir: true,
                        size: 0,
                        header_block: h,
                        data: Ok(Vec::new()),
                    });
                    self.walk(h, &format!("{path}/"), out, visited, depth + 1);
                } else if be32(e, 0) == T_HEADER && st == ST_FILE {
                    let size = be32(e, 324);
                    let data = self.read_file(h, e, size);
                    out.push(Entry {
                        path,
                        is_dir: false,
                        size,
                        header_block: h,
                        data,
                    });
                }
                h = be32(e, 496);
            }
        }
    }

    fn read_file(&self, header_block: u32, header: &[u8], size: u32) -> Result<Vec<u8>, String> {
        if size as usize > ADF_SIZE {
            return Err(format!("implausible file size {size}"));
        }
        let mut ptrs = Vec::new();
        let mut blk = header;
        let mut blocks_seen = 0;
        loop {
            // Data-block pointers are stored from the end of the table.
            let count = be32(blk, 8) as usize; // high_seq: pointers used
            if count > HASH_TABLE_ENTRIES {
                return Err("bad data-block count".into());
            }
            for k in 0..count {
                ptrs.push(be32(blk, 24 + 4 * (HASH_TABLE_ENTRIES - 1 - k)));
            }
            let ext = be32(blk, 504);
            blocks_seen += 1;
            if ext == 0 || blocks_seen > 64 {
                break;
            }
            match self.block(ext) {
                Some(x) if be32(x, 0) == T_LIST => blk = x,
                _ => return Err(format!("bad extension block {ext}")),
            }
        }
        let mut out = Vec::with_capacity(size as usize);
        for p in ptrs {
            if out.len() >= size as usize {
                break;
            }
            let Some(db) = self.block(p) else {
                return Err(format!("data block pointer {p} out of range"));
            };
            if be32(db, 0) != T_DATA || be32(db, 4) != header_block {
                return Err(format!(
                    "block {p} is not a data block of this file (damaged or deleted entry)"
                ));
            }
            let n = (be32(db, 12) as usize).min(OFS_DATA_BYTES);
            let n = n.min(size as usize - out.len());
            out.extend_from_slice(&db[24..24 + n]);
        }
        if out.len() != size as usize {
            return Err(format!(
                "file truncated: {} of {size} bytes found",
                out.len()
            ));
        }
        Ok(out)
    }

    /// Finds a file by path, case-insensitively (`\` or `/` separators).
    pub fn read(&self, path: &str) -> Option<Result<Vec<u8>, String>> {
        let want = normalize(path);
        self.entries()
            .into_iter()
            .find(|e| !e.is_dir && normalize(&e.path) == want)
            .map(|e| e.data)
    }

    /// True if the block checksum of the root block is valid.
    pub fn root_checksum_ok(&self) -> bool {
        checksum_ok(&self.data[ROOT_BLOCK * BLOCK_SIZE..(ROOT_BLOCK + 1) * BLOCK_SIZE])
    }
}

pub fn normalize(p: &str) -> String {
    p.replace('\\', "/")
        .trim_start_matches('/')
        .to_ascii_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::build_ofs_image;

    fn pseudo_random(n: usize, seed: u32) -> Vec<u8> {
        let mut x = seed;
        (0..n)
            .map(|_| {
                x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
                (x >> 16) as u8
            })
            .collect()
    }

    #[test]
    fn lists_and_reads_files() {
        let a = pseudo_random(100, 1);
        let big = pseudo_random(40_000, 2); // needs extension blocks
        let img = build_ofs_image(
            "Test Disk",
            &[
                ("A.BIN", a.clone()),
                ("s/startup", b"load\n".to_vec()),
                ("tol_data/BIG", big.clone()),
                ("empty", vec![]),
            ],
            &[],
        );
        let adf = Adf::parse(&img).unwrap();
        assert_eq!(adf.volume_name, "Test Disk");
        assert_eq!(adf.dos_type, DosType::Ofs);
        assert!(adf.root_checksum_ok());
        let paths: Vec<String> = adf.entries().into_iter().map(|e| e.path).collect();
        for p in [
            "A.BIN",
            "s/",
            "s/startup",
            "tol_data/",
            "tol_data/BIG",
            "empty",
        ] {
            assert!(paths.iter().any(|q| q == p), "missing {p} in {paths:?}");
        }
        assert_eq!(adf.read("a.bin").unwrap().unwrap(), a);
        assert_eq!(adf.read("\\TOL_DATA\\big").unwrap().unwrap(), big);
        assert_eq!(adf.read("s/startup").unwrap().unwrap(), b"load\n");
        assert!(adf.read("nope").is_none());
    }

    #[test]
    fn damaged_entry_is_reported() {
        let good = pseudo_random(3000, 3);
        let bad = pseudo_random(5000, 4);
        let img = build_ofs_image("X", &[("good", good.clone()), ("bad", bad)], &["bad"]);
        let adf = Adf::parse(&img).unwrap();
        assert_eq!(adf.read("good").unwrap().unwrap(), good);
        assert!(adf.read("bad").unwrap().is_err());
    }

    #[test]
    fn rejects_non_adf() {
        assert_eq!(Adf::parse(&[0u8; 10]).err(), Some(AdfError::WrongSize(10)));
        let mut img = vec![0u8; ADF_SIZE];
        assert_eq!(Adf::parse(&img).err(), Some(AdfError::NotAmigaDos));
        img[0..4].copy_from_slice(b"DOS\x01");
        assert_eq!(Adf::parse(&img).err(), Some(AdfError::Ffs));
        img[0..4].copy_from_slice(b"DOS\0");
        assert_eq!(Adf::parse(&img).err(), Some(AdfError::BadRoot));
    }
}
