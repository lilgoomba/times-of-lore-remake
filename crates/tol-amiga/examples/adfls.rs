fn main() {
    let p = std::env::args().nth(1).unwrap();
    let d = std::fs::read(&p).unwrap();
    let adf = tol_amiga::adf::Adf::parse(&d).unwrap();
    println!("volume {:?} {:?}", adf.volume_name, adf.dos_type);
    for e in adf.entries() {
        let st = match &e.data {
            Ok(v) => format!("ok {} bytes", v.len()),
            Err(m) => format!("ERROR {m}"),
        };
        println!(
            "{:<28} {:>7} {}",
            format!("{:?}", e.path),
            e.size,
            if e.is_dir { "dir".into() } else { st }
        );
    }
}
