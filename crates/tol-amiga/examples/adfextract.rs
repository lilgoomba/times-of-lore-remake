fn main() {
    let mut a = std::env::args().skip(1);
    let p = a.next().unwrap();
    let out = a.next().unwrap();
    let d = std::fs::read(&p).unwrap();
    let adf = tol_amiga::adf::Adf::parse(&d).unwrap();
    for e in adf.entries() {
        if let (false, Ok(v)) = (e.is_dir, &e.data) {
            let name = e.path.rsplit('/').next().unwrap();
            std::fs::write(format!("{out}/{name}"), v).unwrap();
        }
    }
}
