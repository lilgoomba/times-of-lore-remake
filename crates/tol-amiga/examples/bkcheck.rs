fn crc32(d: &[u8]) -> u32 {
    let mut c: u32 = 0xffff_ffff;
    for &b in d {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                (c >> 1) ^ 0xedb8_8320
            } else {
                c >> 1
            };
        }
    }
    !c
}
fn main() {
    for p in std::env::args().skip(1) {
        let s = std::fs::read(&p).unwrap();
        let (hdr, st) = tol_amiga::bytekiller::split_streams(&s);
        println!("{p}: header {} bytes, {} streams", hdr.len(), st.len());
        for (i, x) in st.iter().enumerate() {
            println!(
                "   {i}: [{:06X},{:06X}) -> {} bytes, crc32 {:08X}",
                x.start,
                x.end,
                x.data.len(),
                crc32(&x.data)
            );
        }
        if let Some(t) = tol_amiga::bytekiller::chunk_table(&hdr) {
            println!(
                "   table: {:?}",
                t.iter().map(|v| format!("{v:06X}")).collect::<Vec<_>>()
            );
        }
    }
}
