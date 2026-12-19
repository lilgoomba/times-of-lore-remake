//! Music: the Amiga game's own tunes (`M_TUNE1-3`), played by
//! [`tol_amiga::music::Player`], the Amiga replayer written out in Rust,
//! on four Paula channels (`docs/sound.md`). Like the Amiga, `tol` plays
//! music on the title, the intro's story pages and the ending; the game
//! itself has none, only the effects.
//!
//! Sound effects: the Amiga samples from the player's `g14a6`, played
//! the way Paula plays them (`docs/sound.md`), mixed by [`Sfx`].
//!
//! [`Jukebox`] is the part without SDL: it picks the song, applies the
//! music settings and renders samples, so it can be tested without an
//! audio device or game data. [`Music`] wraps it in an SDL2 audio device.

use std::sync::Arc;
use tol_amiga::music::{Player, Song as Tune};

/// Output sample rate.
pub const SAMPLE_RATE: u32 = 44_100;
/// Level of one Paula channel at full volume (four can sound at once).
const CHANNEL_GAIN: f32 = 0.3;
/// Volume changes and song switches fade over this many samples.
const FADE_SAMPLES: f32 = SAMPLE_RATE as f32 * 0.25;

/// The Amiga songs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Song {
    /// `M_TUNE1`: the title (`AM-START` `$2E4`).
    Title,
    /// `M_TUNE2`: the story page's own song (pages 0-7, `$462`-`$7EC`).
    Story(u8),
    /// `M_TUNE3`: the ending (0 for the first four pictures, 1 for the
    /// last; `AM-END` `$122`, `$218`).
    Ending(u8),
}

impl Song {
    /// `title`, `story:1`-`story:8`, `ending:1`-`ending:2` (for `--song`).
    pub fn parse(s: &str) -> Option<Song> {
        let (name, n) = match s.split_once(':') {
            Some((a, b)) => (a, b.parse::<u8>().ok()?),
            None => (s, 1),
        };
        match (name, n) {
            ("title", 1) => Some(Song::Title),
            ("story", 1..=8) => Some(Song::Story(n - 1)),
            ("ending", 1..=2) => Some(Song::Ending(n - 1)),
            _ => None,
        }
    }
}

/// Where the player is, as far as the music is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// The main menu (or the "missing files" screen).
    Title,
    /// Playing: the Amiga has no music in the game itself.
    Game,
    /// An intro page.
    Story(u8),
    /// An ending picture.
    Ending(u8),
}

impl Place {
    /// The song for a place, as the Amiga chooses it.
    pub fn song(self) -> Option<Song> {
        match self {
            Place::Title => Some(Song::Title),
            Place::Game => None,
            Place::Story(n) => Some(Song::Story(n)),
            Place::Ending(n) => Some(Song::Ending(n)),
        }
    }
}

/// The songs found in the player's files.
#[derive(Debug, Clone, Default)]
pub struct Tunes {
    pub title: Option<Arc<Tune>>,
    pub story: Vec<Arc<Tune>>,
    pub ending: Vec<Arc<Tune>>,
}

impl Tunes {
    /// Reads the songs `AM-START` and `AM-END` start from `M_TUNE1-3`.
    pub fn load(src: &tol_amiga::source::AmigaSource) -> Result<Tunes, String> {
        use tol_amiga::bytekiller::decompress;
        let dec = |n: &str| -> Result<Vec<u8>, String> {
            decompress(src.read(n)?).map_err(|e| format!("{n}: {e}"))
        };
        let start = dec("AM-START")?;
        let (t1, t2) = (dec("M_TUNE1")?, dec("M_TUNE2")?);
        let mut tunes = Tunes::default();
        for (file, song) in tol_amiga::music::songs(&start, &[&t1, &t2])? {
            if file == 0 && tunes.title.is_none() {
                tunes.title = Some(Arc::new(song));
            } else if file == 1 {
                tunes.story.push(Arc::new(song));
            }
        }
        if let (Ok(end), Ok(t3)) = (dec("AM-END"), dec("M_TUNE3")) {
            if let Ok(list) = tol_amiga::music::songs(&end, &[&t3]) {
                tunes.ending = list.into_iter().map(|(_, s)| Arc::new(s)).collect();
            }
        }
        Ok(tunes)
    }

    pub fn get(&self, s: Song) -> Option<Arc<Tune>> {
        match s {
            Song::Title => self.title.clone(),
            Song::Story(n) => self.story.get(n as usize).cloned(),
            Song::Ending(n) => self.ending.get(n as usize).or(self.ending.last()).cloned(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.title.is_none() && self.story.is_empty() && self.ending.is_empty()
    }
}

/// The music settings the player can change while playing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MusicSettings {
    pub enabled: bool,
    /// 0-100.
    pub volume: u8,
}

/// The replayer plus song selection, volume and fades.
pub struct Jukebox {
    tunes: Tunes,
    /// The song playing and the replayer playing it.
    playing: Option<(Song, Arc<Tune>, Player)>,
    /// Song that should be playing.
    wanted: Option<Song>,
    settings: MusicSettings,
    gain: f32,
    /// Output samples left before the next 50 Hz replayer call.
    frame_left: usize,
}

impl Jukebox {
    pub fn new(tunes: Tunes, settings: MusicSettings) -> Jukebox {
        Jukebox {
            tunes,
            playing: None,
            wanted: None,
            settings,
            gain: 0.0,
            frame_left: 0,
        }
    }

    /// True when any song was found (music can play at all).
    pub fn has_music(&self) -> bool {
        !self.tunes.is_empty()
    }

    /// The song currently playing, if any.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn playing(&self) -> Option<Song> {
        self.playing.as_ref().map(|p| p.0)
    }

    /// Choose the song (None = silence) and apply the settings. Cheap;
    /// call it every frame.
    pub fn set(&mut self, song: Option<Song>, settings: MusicSettings) {
        self.settings = settings;
        self.wanted = song
            .filter(|_| settings.enabled)
            .filter(|&s| self.tunes.get(s).is_some());
    }

    fn target_gain(&self) -> f32 {
        if self.wanted.is_some() && self.wanted == self.playing() {
            self.settings.volume.min(100) as f32 / 100.0
        } else {
            // Fading out before a switch, or music off.
            0.0
        }
    }

    /// Render mono samples.
    pub fn render(&mut self, out: &mut [f32]) {
        // Once the old song has faded out, switch (a new song starts
        // from its beginning, as the Amiga's `$2304` does).
        if self.wanted != self.playing() && self.gain <= 1e-3 {
            self.playing = self
                .wanted
                .and_then(|s| self.tunes.get(s).map(|t| (s, t, Player::new())));
            self.frame_left = 0;
        }
        out.fill(0.0);
        let Some((_, tune, player)) = self.playing.as_mut() else {
            self.gain = 0.0;
            return;
        };
        let mut i = 0;
        while i < out.len() {
            if self.frame_left == 0 {
                player.frame(tune);
                self.frame_left = SAMPLE_RATE as usize / 50;
            }
            let n = self.frame_left.min(out.len() - i);
            player
                .paula
                .render(tune, &mut out[i..i + n], SAMPLE_RATE as f64, CHANNEL_GAIN);
            self.frame_left -= n;
            i += n;
        }
        let target = self.target_gain();
        let step = 1.0 / FADE_SAMPLES;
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
    /// The icon bar's cursor moves (`$66A4`, `$675A`). Unused: menu SFX are silenced.
    #[allow(dead_code)]
    pub const MENU: u8 = 0x05;
    /// The icon bar opens or closes (`$6226`, `$5B4E`): bell chime. Unused: menu/map SFX are silenced.
    #[allow(dead_code)]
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
                        "tol: audio runs at {} Hz; sound is rendered for {SAMPLE_RATE} Hz",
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

    /// A tune: one instrument, a steady note on every row.
    fn tunes() -> Tunes {
        let mut m = vec![0u8; 0x258 + 1024];
        m[42..50].copy_from_slice(&[0, 32, 0, 64, 0, 0, 0, 32]);
        m[0x1D6] = 1;
        for row in 0..64 {
            let o = 0x258 + row * 16;
            m[o..o + 4].copy_from_slice(&[0x01, 0xAC, 0x10, 0x00]);
        }
        let tune = Arc::new(Tune {
            module: m,
            samples: vec![
                Vec::new(),
                (0..64)
                    .map(|i| if i % 8 < 4 { 100 } else { -100 })
                    .collect(),
            ],
            periods: vec![428],
        });
        Tunes {
            title: Some(tune.clone()),
            story: vec![tune.clone(), tune],
            ending: Vec::new(),
        }
    }

    fn jukebox() -> Jukebox {
        Jukebox::new(
            tunes(),
            MusicSettings {
                enabled: true,
                volume: 100,
            },
        )
    }

    #[test]
    fn places_pick_the_amiga_songs() {
        assert_eq!(Place::Title.song(), Some(Song::Title));
        assert_eq!(Place::Game.song(), None, "no music in the game");
        assert_eq!(Place::Story(3).song(), Some(Song::Story(3)));
        assert_eq!(Place::Ending(1).song(), Some(Song::Ending(1)));
    }

    #[test]
    fn song_names() {
        assert_eq!(Song::parse("title"), Some(Song::Title));
        assert_eq!(Song::parse("story:8"), Some(Song::Story(7)));
        assert_eq!(Song::parse("ending:2"), Some(Song::Ending(1)));
        assert_eq!(Song::parse("story:9"), None);
        assert_eq!(Song::parse("town"), None);
    }

    #[test]
    fn no_tunes_is_silent() {
        let on = MusicSettings {
            enabled: true,
            volume: 100,
        };
        let mut j = Jukebox::new(Tunes::default(), on);
        j.set(Some(Song::Title), on);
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
        let mut j = jukebox();
        j.set(Some(Song::Title), on);
        let mut buf = vec![0.0; SAMPLE_RATE as usize];
        j.render(&mut buf);
        assert_eq!(j.playing(), Some(Song::Title));
        // fades in, then a steady tone
        assert!(rms(&buf[..1000]) < rms(&buf[30_000..]));
        let loud = rms(&buf[30_000..]);
        assert!(loud > 0.05, "rms {loud}");
        // half volume is quieter
        j.set(Some(Song::Title), MusicSettings { volume: 50, ..on });
        j.render(&mut buf);
        let half = rms(&buf[30_000..]);
        assert!((half / loud - 0.5).abs() < 0.05, "{half} vs {loud}");
        // music off: fades out, then stops
        j.set(
            Some(Song::Title),
            MusicSettings {
                enabled: false,
                ..on
            },
        );
        j.render(&mut buf);
        j.render(&mut buf);
        assert_eq!(j.playing(), None);
        assert!(buf.iter().all(|&s| s == 0.0));
        // a song that is not there is silence
        j.set(Some(Song::Ending(0)), on);
        j.render(&mut buf);
        assert_eq!(j.playing(), None);
    }

    #[test]
    fn switching_songs_fades_out_first() {
        let on = MusicSettings {
            enabled: true,
            volume: 80,
        };
        let mut j = jukebox();
        j.set(Some(Song::Story(0)), on);
        let mut buf = vec![0.0; SAMPLE_RATE as usize / 2];
        j.render(&mut buf);
        j.set(Some(Song::Story(1)), on);
        let mut short = vec![0.0; 256];
        j.render(&mut short);
        assert_eq!(j.playing(), Some(Song::Story(0)), "still fading out");
        j.render(&mut buf);
        j.render(&mut short);
        assert_eq!(j.playing(), Some(Song::Story(1)));
    }
}
