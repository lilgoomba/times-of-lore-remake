//! Dev helper: decode all tile sheets from a ROM and write them as raw CHR
//! bytes (one file per sheet) for comparison with other tools.
//! usage: dump_sheets <rom.nes> <out-dir>
use std::path::Path;
use tol_rom::chr::tile_sheets;
use tol_rom::ines::Rom;
use tol_rom::palette::palette_sets;
use tol_rom::verify::{hashes, identify};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let rom = Rom::parse(std::fs::read(&a[1]).unwrap()).unwrap();
    let h = hashes(&rom);
    println!("header: {:?}", rom.header);
    println!("file crc {:08X} sha1 {}", h.file_crc32, h.file_sha1);
    println!("prg  crc {:08X} sha1 {}", h.prg_crc32, h.prg_sha1);
    println!("identify: {:?}", identify(&rom));
    for (i, p) in palette_sets(&rom).iter().enumerate() {
        println!(
            "palette {i:2}: {}",
            p.0.iter()
                .map(|b| format!("{b:02X}"))
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
    let out = Path::new(&a[2]);
    std::fs::create_dir_all(out).unwrap();
    for s in tile_sheets(&rom) {
        let f = out.join(format!("b{}_s{}.chr", s.bank, s.set));
        std::fs::write(&f, &s.data).unwrap();
        println!(
            "{}: {} blocks, table ${:04X}",
            s.name(),
            s.block_count(),
            s.table_addr
        );
    }
}
