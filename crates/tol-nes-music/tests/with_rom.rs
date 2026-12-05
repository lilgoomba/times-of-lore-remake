//! Checks that need the user's own ROM. Set `TOL_ROM` to the ROM file;
//! without it these tests skip themselves (CI has no ROM).

use std::path::PathBuf;
use tol_nes_music::{load_driver, SONGS};

fn rom_path() -> Option<PathBuf> {
    let Some(p) = std::env::var_os("TOL_ROM") else {
        eprintln!("skipped: TOL_ROM is not set");
        return None;
    };
    let p = PathBuf::from(p);
    Some(if p.is_dir() {
        p.join("Times of Lore (USA).nes")
    } else {
        p
    })
}

fn rms(s: &[f32]) -> f32 {
    (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt()
}

#[test]
fn every_song_plays_and_keeps_playing() {
    let Some(path) = rom_path() else { return };
    for song in SONGS {
        let mut d = load_driver(&path, 22_050).expect("driver loads");
        d.command(song.command);
        // 20 seconds: every song is still going (they all loop).
        let mut buf = vec![0f32; 22_050 * 20];
        d.render(&mut buf);
        assert_eq!(d.error(), None, "{}", song.name);
        assert!(d.music_active(), "{} stopped", song.name);
        let level = rms(&buf);
        assert!(level > 0.01, "{} is silent (rms {level})", song.name);
        assert!(buf.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
    }
}

#[test]
fn stop_command_silences() {
    let Some(path) = rom_path() else { return };
    let mut d = load_driver(&path, 22_050).expect("driver loads");
    d.command(tol_nes_music::songs::OVERWORLD.command);
    let mut buf = vec![0f32; 22_050 * 2];
    d.render(&mut buf);
    d.command(0xFF);
    d.render(&mut buf);
    assert!(!d.music_active());
    assert!(rms(&buf[11_025..]) < 0.002);
}

#[test]
fn sound_effects_run() {
    let Some(path) = rom_path() else { return };
    for cmd in 0x87..=0xAD {
        let mut d = load_driver(&path, 22_050).expect("driver loads");
        d.command(cmd);
        let mut buf = vec![0f32; 22_050];
        d.render(&mut buf);
        assert_eq!(d.error(), None, "command {cmd:02X}");
    }
}
