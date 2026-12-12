# Sound effects and music

`tol` plays the Amiga game's own sound effects: the 8-bit samples in
`tol_data/g14a6`, played the way `AM-GAME` plays them on Paula. Nothing
is copied into the repository; `tol-amiga::sounds` reads the sample
file and the effect table from the player's own disk or install at run
time. Without `g14a6` the game runs with no effects (and says so on
stderr). The music is the Amiga's own too ([Music](#music) below); both
are mixed into the same output. No NES ROM is used.

## Option A or option B

| | A: Amiga Paula samples | B: NES APU effects |
|---|---|---|
| Needs | the Amiga files (already required) | the NES ROM |
| Sound | the original sampled hits, swings and doors | synthesized pulse/noise blips |
| Events | the Amiga callers are decoded (below), so each effect is the one the Amiga plays for that event | NES `$87-$AD` are known to be effects, but which NES routine plays which one is not decoded |
| Mixing | four extra channels, mixed with the music | the effects would take over NES channels |

**A is used**: it works for every player (the Amiga files are needed to
play at all) and matches the Amiga graphics and events.

## The player (`$10ECE`)

- `$10ECE` plays effect `n` (0-26). The byte `CHANNELS[n]` (`$10F10`) is
  the low byte of a Paula channel's registers (`$A0`, `$B0`, `$C0`,
  `$D0` for channels 0-3); 0 means the effect is silent.
- Each effect has 16 bytes at `$11030 + 16n`: sample address (long),
  length in words, period, volume (0-64), length in 50 Hz frames, a
  timer slot and the DMACON bit.
- A new effect on a channel replaces whatever it was playing. Paula
  repeats the sample until the frame count runs out; the level 3
  interrupt (`$10F2E`) counts down and turns that channel's DMA off.
- `$10F98` fills in the sample addresses at start-up: the base of the
  loaded `g14a6` plus a table of 27 offsets (`$10FBE`).
- Rate: 3,546,895 / period Hz (PAL).

`tol` finds the player and the start-up loop by their code (the disk
and WHDLoad builds both match), reads the table and cuts the samples
out of `g14a6` (`Sounds::from_files`). `audio::Sfx` is the mixer: four
channels, the same replace rule, the sample repeated for its frames
(at 44.1 kHz, linear interpolation), volume/64 × `sfx_volume`/100.

## Which effect for which event

| Event | Effect | Amiga caller |
|---|---|---|
| Footstep (every other 4-pixel step, so every 8 pixels walked) | `$12` | `$6338`, `$6440` in the player's walk (`$53BE` bit 0 clear); `$16` (`$6328`, `$6432`) when the building number `$11264` is over 100: the same sample, period and length |
| Player hurt | `$13` | `$366A`, `$4068`, `$407A`, `$49F6` |
| Striking a person | `$13` | `$428A` |
| Striking a monster (not fatal) | `$13` | none on the Amiga; `tol` adds it so every hit is heard |
| Monster dies | `1` | `$413C`, `$43A2` |
| Player falls | `1` | `$58A0` |
| Weapon swing, thrown weapon | `7` | the Amiga plays nothing for a miss; `tol` uses the short whoosh (`7`, called at `$6ABE` from the object update, role not traced) |
| Item taken (and gold, food) | `$1A` | `$A456` |
| In through a door | `$0B` | `$7842` |
| Out of a building | `8` | `$7AAC` |
| Stairs, floors, area teleports | `$0B` | the Amiga's stairs effects (`$0C`, `$0D` at `$78CC`, `$7A10`, `$7A38`) are silent entries; `tol` uses the door |
| Menu cursor (and setting changes) | `5` | the icon bar's cursor (`$66A4`, `$675A`) |
| Menu opens, menu choice | `6` | the icon bar opens and closes (`$6226`, `$5B4E`) |
| Victory (the ending starts) | `$0F` | the magic effect (`$9212`); a `tol` choice |

Not used by `tol`: `$19` (`$13F8`: a person on tile `$2E` is put back
in state 2; role not known yet) and `4` (no caller found).

All 25 callers are `pea #n; jsr $10ECE` in the disk build of `AM-GAME`.
An earlier version of this table took `$12` for the weapon swing; it
is the footstep (the call sits in the walk routine, after the walking
frame is set).

## Music

The Amiga plays music only around the game, never in it, and `tol` does
the same. All of it comes from the player's own `M_TUNE1-3`
([amiga-notes.md](amiga-notes.md#music-m_tune1-3) has the details):

| Tune | Songs | `tol` plays it |
|---|---|---|
| `M_TUNE1` | 1 | on the main menu (the Amiga title) |
| `M_TUNE2` | 8 | the new-game intro: story page n has song n; page 7's goes on over the hero choice; the hero's page is silent |
| `M_TUNE3` | 2 | the ending: song 1 over pictures 1-4, song 2 over the last one |
| — | — | nothing in the game itself (outdoors, in towns and dungeons): the Amiga has no in-game music |

How it plays:

- `tol-amiga::music::songs` finds the replayer's period table and its
  init calls in `AM-START` / `AM-END` by their code, and the module and
  the 15 sample offsets each call uses; each module is checked
  (song length 1-128, patterns within the file) to find the `M_TUNE`
  file it lives in.
- `Player::frame` is the Amiga's play routine, called 50 times a second:
  6 ticks per row (effect F changes it), new notes on the first tick,
  arpeggio, slides and volume effects on the others, exactly as
  `$238C` does them.
- `Paula` holds the four channels with Paula's latch: a new note starts
  the sample from the start, then repeats its loop part (or goes silent
  for a one-shot sample). Each channel steps through its sample at
  3,546,895 / period Hz, volume 0-64.
- `tol`'s `Jukebox` (`crates/tol/src/audio.rs`) picks the song for the
  place (main menu, intro page, ending picture), restarts a song from its
  beginning when it changes (after a quarter-second fade), and applies
  the `music` (on/off) and `music_volume` settings; the effects are mixed
  on top at `sfx_volume`.
- Missing or unreadable `M_TUNE` files only mean no music (stderr says
  why).

`tol --song title|story:1-8|ending:1-2` plays one song all the time.
