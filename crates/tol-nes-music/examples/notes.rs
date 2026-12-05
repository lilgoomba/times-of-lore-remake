//! Dump per-frame APU state of a song as text (pitch analysis; local use).
//! cargo run --release -p tol-nes-music --example notes -- <rom> <cmd hex> <frames>
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut d = tol_nes_music::load_driver(std::path::Path::new(&a[1]), 44_100).unwrap();
    let cmd = u8::from_str_radix(&a[2], 16).unwrap();
    let frames: u32 = a[3].parse().unwrap();
    d.log_writes(true);
    d.command(cmd);
    let mut regs = [0u8; 0x18];
    for f in 0..frames {
        d.run_frame();
        let w = d.take_writes();
        let mut keyon = [false; 4];
        for (addr, v) in w {
            let r = (addr - 0x4000) as usize;
            regs[r] = v;
            if r < 16 && r % 4 == 3 {
                keyon[r / 4] = true;
            }
        }
        let per = |c: usize| (regs[c * 4 + 2] as u16) | ((regs[c * 4 + 3] as u16 & 7) << 8);
        println!(
            "{f} {} {} {} {} {} {} {:02x} {:02x} {:02x} {:02x} {} {} {} {}",
            per(0),
            per(1),
            per(2),
            regs[14] & 15,
            regs[0] & 15,
            regs[4] & 15,
            regs[0],
            regs[4],
            regs[8],
            regs[12],
            keyon[0] as u8,
            keyon[1] as u8,
            keyon[2] as u8,
            keyon[3] as u8
        );
    }
}
