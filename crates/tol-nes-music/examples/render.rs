//! Render NES songs to WAV files (local use only; never commit the output).
//!
//! cargo run --release -p tol-nes-music --example render -- <rom.nes> <out-dir> [seconds]
use std::io::Write;

fn write_wav(path: &std::path::Path, rate: u32, s: &[f32]) -> std::io::Result<()> {
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    let data = (s.len() * 2) as u32;
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + data).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&rate.to_le_bytes())?;
    f.write_all(&(rate * 2).to_le_bytes())?;
    f.write_all(&2u16.to_le_bytes())?;
    f.write_all(&16u16.to_le_bytes())?;
    f.write_all(b"data")?;
    f.write_all(&data.to_le_bytes())?;
    for &x in s {
        f.write_all(&((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes())?;
    }
    Ok(())
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let rom = std::path::Path::new(&a[1]);
    let out = std::path::Path::new(&a[2]);
    let secs: f64 = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(90.0);
    std::fs::create_dir_all(out).unwrap();
    let rate = 44_100;
    let cmds: Vec<u8> = match a.get(4) {
        Some(list) => list
            .split(',')
            .map(|c| u8::from_str_radix(c, 16).unwrap())
            .collect(),
        None => tol_nes_music::SONGS.iter().map(|s| s.command).collect(),
    };
    for cmd in cmds {
        let mut d = tol_nes_music::load_driver(rom, rate).expect("driver");
        d.command(cmd);
        let mut buf = vec![0f32; (secs * rate as f64) as usize];
        // render in 1/10 s chunks and report when music stops
        let mut ended = None;
        for (i, chunk) in buf.chunks_mut(rate as usize / 10).enumerate() {
            d.render(chunk);
            if ended.is_none() && i > 2 && !d.music_active() && !d.sfx_active() {
                ended = Some(i as f64 / 10.0);
            }
        }
        let name = tol_nes_music::SONGS
            .iter()
            .find(|s| s.command == cmd)
            .map(|s| s.name.to_string())
            .unwrap_or(format!("cmd{cmd:02x}"));
        let p = out.join(format!("{:02x}-{name}.wav", cmd));
        write_wav(&p, rate, &buf).unwrap();
        let peak = buf.iter().fold(0f32, |m, &x| m.max(x.abs()));
        println!(
            "{cmd:02X} {} peak {peak:.2} ended {:?} err {:?}",
            p.display(),
            ended,
            d.error()
        );
    }
}
