//! Background music: the NES soundtrack, played by the NES game's own
//! sound driver from the player's NES ROM (optional; see
//! `docs/nes-music.md`). Without a ROM there is no music.
//!
//! Sound effects: the Amiga samples from the player's `g14a6`, played
//! the way Paula plays them (`docs/sound.md`), mixed by [`Sfx`].
//!
//! [`Jukebox`] is the part without SDL: it picks the song for the
//! current place, applies the music settings and renders samples, so it
//! can be tested without an audio device or game data. [`Music`] wraps it
//! in an SDL2 audio device.

use std::path::{Path, PathBuf};
use tol_nes_music::{songs, Driver, Song};

/// Output sample rate.
pub const SAMPLE_RATE: u32 = 44_100;
/// The NES mix peaks near 0.3 of full scale; this brings it up to a
/// normal level at volume 100.
const MASTER_GAIN: f32 = 2.2;
/// Volume changes and song switches fade over this many samples.
const FADE_SAMPLES: f32 = SAMPLE_RATE as f32 * 0.25;

/// Where the player is, as far as the soundtrack is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// No game running (the "missing files" screen).
    Title,
    Overworld,
    /// In a building or town.
    Town,
    /// The dungeons and the tower top.
    Dungeon,
    /// The victory pictures.
    Ending,
}

impl Place {
    /// The NES song for a place, as the NES game chooses it.
    pub fn song(self) -> Song {
        match self {
            Place::Title => songs::TITLE,
            Place::Overworld => songs::OVERWORLD,
            Place::Town => songs::TOWN,
            Place::Dungeon => songs::DUNGEON,
            Place::Ending => songs::ENDING,
        }
    }
}

/// The music settings the player can change while playing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MusicSettings {
    pub enabled: bool,
    /// 0-100.
    pub volume: u8,
}

/// The NES driver plus song selection, volume and fades.
pub struct Jukebox {
    driver: Option<Driver>,
    /// Song the driver is playing (command byte), if any.
    playing: Option<u8>,
    /// Song that should be playing.
    wanted: Option<u8>,
    settings: MusicSettings,
    gain: f32,
}

impl Jukebox {
    pub fn new(driver: Option<Driver>, settings: MusicSettings) -> Jukebox {
        Jukebox {
            driver,
            playing: None,
            wanted: None,
            settings,
            gain: 0.0,
        }
    }

    /// True when a ROM was loaded (music can play at all).
    pub fn has_music(&self) -> bool {
        self.driver.is_some()
    }

    /// The song currently playing, if any.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn playing(&self) -> Option<Song> {
        self.playing
            .and_then(|c| songs::SONGS.iter().copied().find(|s| s.command == c))
    }

    /// Choose the song (None = silence) and apply the settings. Cheap;
    /// call it every frame.
    pub fn set(&mut self, song: Option<Song>, settings: MusicSettings) {
        self.settings = settings;
        self.wanted = song.filter(|_| settings.enabled).map(|s| s.command);
    }

    fn target_gain(&self) -> f32 {
        if self.wanted.is_some() && self.wanted == self.playing {
            MASTER_GAIN * self.settings.volume.min(100) as f32 / 100.0
        } else {
            // Fading out before a switch, or music off.
            0.0
        }
    }

    /// Render mono samples.
    pub fn render(&mut self, out: &mut [f32]) {
        let Some(d) = self.driver.as_mut() else {
            out.fill(0.0);
            return;
        };
        // Once the old song has faded out, switch: the driver's song
        // command stops the old song itself; `$FF` stops everything.
        if self.wanted != self.playing && self.gain <= 1e-3 {
            d.command(self.wanted.unwrap_or(0xFF));
            self.playing = self.wanted;
        }
        if self.playing.is_none() {
            out.fill(0.0);
            self.gain = 0.0;
            return;
        }
        d.render(out);
        let target = self.target_gain();
        let step = MASTER_GAIN / FADE_SAMPLES;
        for s in out.iter_mut() {
            if self.gain < target {
                self.gain = (self.gain + step).min(target);
            } else if self.gain > target {
                self.gain = (self.gain - step).max(target);
            }
            *s = (*s * self.gain).clamp(-1.0, 1.0);
        }
    }
}

/// The effect numbers (the argument of the Amiga's `$10ECE`).
pub mod sfx {
    /// A footstep: every other 4-pixel step of the player (`$6338`,
    /// `$6440`; `$16` past building 100, the same sample).
    pub const FOOTSTEP: u8 = 0x12;
    /// Pixels walked per footstep (every other 4-pixel step).
    pub const FOOTSTEP_PX: i64 = 8;
    /// The swing of the weapon: the Amiga plays nothing on a miss, so
    /// `tol` uses the short whoosh (`7`, the same sample as `5`).
    pub const SWING: u8 = 0x07;
    /// The player is hurt (`$366A`, `$4068`, `$407A`, `$49F6`), or strikes a person
    /// (`$428A`).
    pub const HIT: u8 = 0x13;
    /// A monster dies (`$413C`, `$43A2`); the player falls (`$58A0`).
    pub const DEATH: u8 = 0x01;
    /// An item is taken (`$A456`).
    pub const TAKE: u8 = 0x1A;
    /// In through a door (`$7842`).
    pub const DOOR: u8 = 0x0B;
    /// Out of a building (`$7AAC`).
    pub const LEAVE: u8 = 0x08;
    /// A thrown weapon: the whoosh, as the swing.
    pub const THROW: u8 = 0x07;
    /// The icon bar's cursor moves (`$66A4`, `$675A`).
    pub const MENU: u8 = 0x05;
    /// The icon bar opens or closes (`$6226`, `$5B4E`): used for a menu
    /// choice.
    pub const CONFIRM: u8 = 0x06;
    /// Magic (`$9212`): used for the victory.
    pub const MAGIC: u8 = 0x0F;
}

/// Output samples per Amiga frame (the effects' lengths are counted in
/// 50 Hz frames).
const SAMPLES_PER_FRAME: usize = SAMPLE_RATE as usize / 50;
/// Level of one Paula channel at volume 64 and `sfx_volume` 100.
const SFX_GAIN: f32 = 0.5;

/// One playing effect on a Paula channel.
#[derive(Debug, Clone)]
struct Voice {
    data: std::sync::Arc<[f32]>,
    pos: f64,
    step: f64,
    left: usize,
    gain: f32,
}

/// One effect, ready to mix.
#[derive(Debug, Clone)]
struct Effect {
    channel: usize,
    data: std::sync::Arc<[f32]>,
    step: f64,
    samples: usize,
    gain: f32,
}

/// The four Paula channels: a new effect on a channel replaces what it
/// was playing (`$10ECE`); the sample repeats until its frames run out
/// (`$10F2E`).
#[derive(Debug, Clone, Default)]
pub struct Sfx {
    effects: Vec<Option<Effect>>,
    voices: [Option<Voice>; 4],
    /// `sfx_volume`, 0-100.
    pub volume: u8,
}

impl Sfx {
    pub fn new(sounds: &tol_amiga::sounds::Sounds, volume: u8) -> Sfx {
        let effects = sounds
            .list
            .iter()
            .map(|s| {
                s.as_ref().map(|s| Effect {
                    channel: s.channel as usize & 3,
                    data: s.data.iter().map(|&b| b as f32 / 128.0).collect(),
                    step: s.rate() / SAMPLE_RATE as f64,
                    samples: s.frames as usize * SAMPLES_PER_FRAME,
                    gain: s.volume as f32 / 64.0,
                })
            })
            .collect();
        Sfx {
            effects,
            voices: Default::default(),
            volume,
        }
    }

    pub fn has_sounds(&self) -> bool {
        self.effects.iter().any(|e| e.is_some())
    }

    pub fn play(&mut self, n: u8) {
        let Some(Some(e)) = self.effects.get(n as usize) else {
            return;
        };
        if e.data.is_empty() {
            return;
        }
        self.voices[e.channel] = Some(Voice {
            data: e.data.clone(),
            pos: 0.0,
            step: e.step,
            left: e.samples,
            gain: e.gain,
        });
    }

    /// Adds the effects to `out` (linear interpolation between the
    /// sample points).
    pub fn mix(&mut self, out: &mut [f32]) {
        let master = SFX_GAIN * self.volume.min(100) as f32 / 100.0;
        for slot in self.voices.iter_mut() {
            let Some(v) = slot.as_mut() else { continue };
            let n = v.data.len();
            for o in out.iter_mut() {
                if v.left == 0 {
                    break;
                }
                let i = v.pos as usize % n;
                let f = v.pos.fract() as f32;
                let a = v.data[i];
                let b = v.data[(i + 1) % n];
                *o = (*o + (a + (b - a) * f) * v.gain * master).clamp(-1.0, 1.0);
                v.pos += v.step;
                if v.pos >= n as f64 {
                    v.pos -= n as f64;
                }
                v.left -= 1;
            }
            if v.left == 0 {
                *slot = None;
            }
        }
    }
}

/// Load the NES driver from a ROM: the given file, or the usual search
/// (`$TOL_ROM`, `~/.local/share/times-of-lore-remake/`, the program's
/// folder, the current folder). Returns the driver and a status line.
pub fn load_rom(explicit: Option<&Path>) -> (Option<Driver>, Option<PathBuf>, String) {
    let search = tol_rom::rom_locator::locate(explicit);
    let Some(path) = search.found else {
        return (
            None,
            None,
            "no NES ROM found (optional: it supplies the music)".into(),
        );
    };
    match tol_nes_music::load_driver(&path, SAMPLE_RATE) {
        Ok(d) => (Some(d), Some(path), "NES soundtrack ready".into()),
        Err(e) => (None, Some(path.clone()), format!("{}: {e}", path.display())),
    }
}

/// The SDL audio device that plays a [`Jukebox`] and the [`Sfx`].
pub struct Music {
    device: Option<sdl2::audio::AudioDevice<Callback>>,
}

pub struct Callback(Jukebox, Sfx);

impl sdl2::audio::AudioCallback for Callback {
    type Channel = f32;
    fn callback(&mut self, out: &mut [f32]) {
        self.0.render(out);
        self.1.mix(out);
    }
}

impl Music {
    /// Open the audio device. With neither music nor effects, or when
    /// audio cannot be opened, the game runs silently (a message explains
    /// why).
    pub fn open(sdl: &sdl2::Sdl, jukebox: Jukebox, sfx: Sfx) -> (Music, Option<String>) {
        if !jukebox.has_music() && !sfx.has_sounds() {
            return (Music { device: None }, None);
        }
        let opened = sdl.audio().and_then(|a| {
            let spec = sdl2::audio::AudioSpecDesired {
                freq: Some(SAMPLE_RATE as i32),
                channels: Some(1),
                samples: Some(1024),
            };
            let mut jb = Some((jukebox, sfx));
            a.open_playback(None, &spec, |got| {
                if got.freq != SAMPLE_RATE as i32 {
                    eprintln!(
                        "tol: audio runs at {} Hz; the music is rendered for {SAMPLE_RATE} Hz",
                        got.freq
                    );
                }
                let (j, s) = jb.take().expect("one device");
                Callback(j, s)
            })
        });
        match opened {
            Ok(dev) => {
                dev.resume();
                (Music { device: Some(dev) }, None)
            }
            Err(e) => (Music { device: None }, Some(format!("no audio: {e}"))),
        }
    }

    /// Choose the song and apply the settings.
    pub fn set(&mut self, song: Option<Song>, settings: MusicSettings) {
        if let Some(d) = self.device.as_mut() {
            d.lock().0.set(song, settings);
        }
    }

    /// Play effects (in order) at `volume` (0-100).
    pub fn effects(&mut self, play: &[u8], volume: u8) {
        if let Some(d) = self.device.as_mut() {
            let mut cb = d.lock();
            cb.1.volume = volume;
            for &n in play {
                cb.1.play(n);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake bank 0: the driver signature, init and play routines that
    /// play a constant tone on pulse 1 when command $82 arrives, and stop
    /// on $FF. Lets the jukebox be tested without the ROM.
    fn fake_bank() -> Vec<u8> {
        let mut b = vec![0xEA; 0x4000];
        // $8000: JMP $84FF (init) ; $8003: JSR $8492 ; RTS
        b[0..7].copy_from_slice(&[0x4C, 0xFF, 0x84, 0x20, 0x92, 0x84, 0x60]);
        // $84FF init: LDA #0 ; STA $4015 ; RTS
        b[0x4FF..0x505].copy_from_slice(&[0xA9, 0x00, 0x8D, 0x15, 0x40, 0x60]);
        // $8492 play: LDA $EF ; BPL done ; LDX #0 ; STX $EF ; CMP #$FF ; BEQ stop
        //   LDA #1 ; STA $4015 ; LDA #$BF ; STA $4000 ; LDA #$FD ; STA $4002
        //   LDA #8 ; STA $4003 ; RTS ; stop: LDA #0 ; STA $4015 ; done: RTS
        let play = [
            0xA5, 0xEF, 0x10, 0x22, 0xA2, 0x00, 0x86, 0xEF, 0xC9, 0xFF, 0xF0, 0x15, 0xA9, 0x01,
            0x8D, 0x15, 0x40, 0xA9, 0xBF, 0x8D, 0x00, 0x40, 0xA9, 0xFD, 0x8D, 0x02, 0x40, 0xA9,
            0x08, 0x8D, 0x03, 0x40, 0x60, 0xA9, 0x00, 0x8D, 0x15, 0x40, 0x60,
        ];
        b[0x492..0x492 + play.len()].copy_from_slice(&play);
        b
    }

    fn jukebox(volume: u8) -> Jukebox {
        let d = Driver::new(&fake_bank(), SAMPLE_RATE).expect("fake driver");
        Jukebox::new(
            Some(d),
            MusicSettings {
                enabled: true,
                volume,
            },
        )
    }

    fn rms(s: &[f32]) -> f32 {
        (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt()
    }

    fn sounds() -> tol_amiga::sounds::Sounds {
        let snd = |channel, len: usize, period, frames| {
            Some(tol_amiga::sounds::Sound {
                channel,
                data: (0..len)
                    .map(|i| if i % 8 < 4 { 100 } else { -100 })
                    .collect(),
                period,
                volume: 64,
                frames,
            })
        };
        tol_amiga::sounds::Sounds {
            list: vec![
                None,
                snd(0, 64, 400, 10),
                snd(0, 64, 800, 5),
                snd(1, 32, 400, 50),
            ],
        }
    }

    #[test]
    fn effects_play_for_their_frames_and_follow_the_volume() {
        let mut s = Sfx::new(&sounds(), 100);
        assert!(s.has_sounds());
        let mut buf = vec![0.0; SAMPLES_PER_FRAME * 12];
        s.play(0); // silent entry
        s.play(1);
        s.mix(&mut buf);
        let on = &buf[..SAMPLES_PER_FRAME * 10];
        assert!(rms(on) > 0.2, "{}", rms(on));
        assert!(
            buf[SAMPLES_PER_FRAME * 10..].iter().all(|&x| x == 0.0),
            "stops after 10 frames"
        );
        // Half the volume, half the level.
        let mut half = Sfx::new(&sounds(), 50);
        let mut b2 = vec![0.0; SAMPLES_PER_FRAME * 10];
        half.play(1);
        half.mix(&mut b2);
        assert!((rms(&b2) / rms(on) - 0.5).abs() < 0.05);
        // A new effect on the same channel replaces the old one; another
        // channel mixes in.
        let mut s = Sfx::new(&sounds(), 100);
        s.play(1);
        s.play(2);
        s.play(3);
        let mut b3 = vec![0.0; SAMPLES_PER_FRAME * 60];
        s.mix(&mut b3);
        assert!(s.voices.iter().all(|v| v.is_none()));
        assert!(
            rms(&b3[SAMPLES_PER_FRAME * 20..SAMPLES_PER_FRAME * 40]) > 0.1,
            "channel 1 still on"
        );
        let mut silent = Sfx::new(&sounds(), 0);
        let mut b4 = vec![0.0; 256];
        silent.play(1);
        silent.mix(&mut b4);
        assert!(b4.iter().all(|&x| x == 0.0), "volume 0 is silent");
    }

    #[test]
    fn places_pick_the_nes_songs() {
        assert_eq!(Place::Overworld.song().command, 0x82);
        assert_eq!(Place::Town.song().command, 0x84);
        assert_eq!(Place::Dungeon.song().command, 0x83);
        assert_eq!(Place::Title.song().command, 0x80);
    }

    #[test]
    fn no_rom_is_silent() {
        let mut j = Jukebox::new(
            None,
            MusicSettings {
                enabled: true,
                volume: 100,
            },
        );
        j.set(Some(songs::OVERWORLD), j.settings);
        let mut buf = vec![1.0; 512];
        j.render(&mut buf);
        assert!(buf.iter().all(|&s| s == 0.0));
        assert!(!j.has_music());
    }

    #[test]
    fn plays_fades_and_stops() {
        let on = MusicSettings {
            enabled: true,
            volume: 100,
        };
        let mut j = jukebox(100);
        j.set(Some(songs::OVERWORLD), on);
        let mut buf = vec![0.0; SAMPLE_RATE as usize];
        j.render(&mut buf);
        assert_eq!(j.playing(), Some(songs::OVERWORLD));
        // fades in, then a steady tone
        assert!(rms(&buf[..1000]) < rms(&buf[30_000..]));
        let loud = rms(&buf[30_000..]);
        assert!(loud > 0.1, "rms {loud}");
        // half volume is quieter
        j.set(Some(songs::OVERWORLD), MusicSettings { volume: 50, ..on });
        j.render(&mut buf);
        let half = rms(&buf[30_000..]);
        assert!((half / loud - 0.5).abs() < 0.05, "{half} vs {loud}");
        // music off: fades out, then the driver is stopped
        j.set(
            Some(songs::OVERWORLD),
            MusicSettings {
                enabled: false,
                ..on
            },
        );
        j.render(&mut buf);
        j.render(&mut buf);
        assert_eq!(j.playing(), None);
        assert!(buf.iter().all(|&s| s == 0.0));
    }

    #[test]
    fn switching_songs_fades_out_first() {
        let on = MusicSettings {
            enabled: true,
            volume: 80,
        };
        let mut j = jukebox(80);
        j.set(Some(songs::OVERWORLD), on);
        let mut buf = vec![0.0; SAMPLE_RATE as usize / 2];
        j.render(&mut buf);
        j.set(Some(songs::TOWN), on);
        let mut short = vec![0.0; 256];
        j.render(&mut short);
        assert_eq!(j.playing(), Some(songs::OVERWORLD), "still fading out");
        j.render(&mut buf);
        j.render(&mut short);
        assert_eq!(j.playing(), Some(songs::TOWN));
    }
}
