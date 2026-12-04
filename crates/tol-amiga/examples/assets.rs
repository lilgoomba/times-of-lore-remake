fn main() {
    let p = std::env::args().nth(1).unwrap();
    let src = tol_amiga::source::AmigaSource::open(std::path::Path::new(&p)).unwrap();
    let a = tol_amiga::assets::load_assets(&src);
    for r in &a.report {
        println!("{:<28} {:>7} {}", r.path, r.size, r.status);
    }
    let mut counts = std::collections::BTreeMap::new();
    for x in &a.assets {
        *counts.entry(x.group.clone()).or_insert(0) += 1;
    }
    println!("{} assets: {counts:#?}", a.assets.len());
}
