# NES music: how `tol` plays the NES soundtrack

The remake runs on the Amiga files, but the NES version's background
music is kept (it is one of the NES improvements, see
[nes-qol.md](nes-qol.md) item 4). `tol` plays it from the player's own
NES ROM, *Times of Lore (USA)*, which is optional: without it the game is
silent. No music data or rendered audio is part of the repository or the
AppImage.

Findings come from reading the 6502 code of the USA ROM (PRG CRC32
`0F86FEB4`) and from running it. Addresses are CPU addresses; "bank n"
is the 16 KiB PRG bank mapped at `$8000-$BFFF` (UNROM, see
[rom-notes.md](rom-notes.md)).

## The sound driver

- **All of it lives in PRG bank 0**: code `$8000-$8D55` and the song and
  effect data after it. The driver never calls into the fixed bank or
  reads another bank, so bank 0 alone is enough to play everything.
- Entry points: **`$8000` init** (`JMP $84FF`, silences `$4000-$400F`,
  `$4015` and clears the driver state at `$06DE-$06ED`) and **`$8003`
  play**, called once per frame from the NMI handler (`$C26B`): the NMI
  maps bank 0 (`STA $FFD8`), does `JSR $8003` and restores the bank.
- **Commands**: the game queues sound requests in an 8-entry ring at
  `$03FC` (`$FBE3` / `$FBE5`, write index `$71`); the NMI moves one per
  frame (`$C2D3`) to zero page **`$EF`**. The play routine (`$8492`) acts
  on `$EF` when bit 7 is set:
  - `$FF` stops everything, `$FE` stops the sound effect channels;
  - otherwise `($EF & $7F) * 2` indexes a handler table at `$8AB4`
    (46 entries, `$80-$AD`). The last command is kept in `$EE`.
- **`$80-$86` are the seven songs.** Each handler stops all channels
  (`$8430`) and loads a song header (pointer in `$F0/$F1`) into the
  four music channel slots (`$8345`).
- **`$87-$AD` are sound effects** on the four effect slots (`$89BB`);
  `$87-$90` share one handler.
- Channel state: eight slots of 16 bytes at `$0700` (`$0700`, `$0710`,
  `$0720`, `$0730` music; `$0740-$0770` effects; bit 7 of the first byte
  = active) plus `$0780+` per-slot pitch state; register shadows at
  `$06DE-$06ED`. The channel number (low 2 bits of the slot's first
  byte) selects pulse 1, pulse 2, triangle or noise.
- APU use: pulse 1 and 2, triangle and noise. **No DMC** (`$4010-$4013`
  are never written). The frame counter is set once at reset (`$C028`).
- Music on/off on the NES: `$A3` is the game's music switch (`$A06B`,
  an options menu entry). While it is set, `$C34F` (the "play song"
  helper used for place music) stores the request in `$A4` instead of
  queuing it; switching music back on queues `$A4`.

## Songs and where the NES game plays them

| Cmd | Name in `tol` | Where the NES plays it | Evidence | Intro, then loop |
| --- | --- | --- | --- | --- |
| `$80` | `title` | title screen ("Start new game / Return to Times of Lore") | queued by the title routine at `$D905`; seen in an emulator | loops from the start, 57.9 s |
| `$81` | `intro` | new game: the story pages and choosing the knight | `$DB93` (new-game path from `$C07C`); seen in an emulator | short ostinato, 4.0 s loop |
| `$82` | `overworld` | the outdoor world | bank 6 `$8184-$81B0` sets `$D8 = 0` (outdoor map), rebuilds the outdoor view and plays `$82`; reached from `$C656`, e.g. when leaving a place (bank 5 `$A22C`) | 8.0 s, then 63.9 s |
| `$83` | `dungeon` | dungeons and caves | bank 6 `$804D`: on entering a place, `$83` if `$7A` is positive (set to 0 at `$C489` when entering places `$1D`/`$1E`, `$D8 = 3`) or the place is number 5 | 9.4 s, then 86.3 s |
| `$84` | `town` | towns and buildings; the game starts in the inn | bank 6 `$8059` (the other case of the same test), `$C091` (new game start) and `$C878` (continue); seen in an emulator in the starting inn (`$D8 = 2`, place 8) | loops from the start, 117.4 s |
| `$85` | `ending` | ending text: the Medallion, the procession into Eralan, the Steward's note | bank 2 `$B570`: the ending pager plays `$B5BE[page / 2]` = `85 85 86`; also queued at bank 2 `$AF70` (probably where the ending scene starts) | 5.6 s, then 44.7 s |
| `$86` | `finale` | last ending pages: the new High King | as above (pages 4 and 5) | 13.3 s, then 51.1 s |

There is no separate combat, death or game-over song in the driver's
table: those use sound effects or keep the place's music.

The loop and intro lengths were measured by running the driver and
comparing the APU register state frame by frame (NTSC, 60.1 frames per
second).

## How `tol` plays it

Approach: **run the original driver** rather than re-sequence the data,
so tempo, envelopes, vibrato and loops are exactly the game's.

- `crates/tol-nes-music` (no game data):
  - `cpu.rs`: a small 6502 core (official opcodes, no decimal mode, as
    on the 2A03). The driver runs to completion each frame, so cycle
    timing is not modelled.
  - `apu.rs`: the 2A03 audio unit, NTSC: two pulse channels with
    envelope, sweep and length counter, the triangle with its linear
    counter, noise; the 4-step frame counter; the usual non-linear mixer;
    box-filter resampling to the output rate and the console's 90 Hz /
    440 Hz high-pass and 14 kHz low-pass.
  - `player.rs`: `Driver` maps 2 KiB RAM, the APU registers and bank 0,
    checks the driver's signature at `$8000` (`JMP $84FF; JSR $8492`),
    calls init, then for every NTSC frame writes the pending command to
    `$EF`, calls `$8003` and runs 29,780.5 CPU cycles of APU time. If
    the driver ever hits something the core cannot run, it goes silent
    instead of crashing the game.
  - `songs.rs`: the song table above.
- `crates/tol/src/audio.rs`: `Jukebox` picks the song for the current
  place (outdoors `overworld`, in a building `town`, the "missing files"
  screen `title`), applies the settings, and fades (0.25 s) on song
  changes and volume changes; `Music` plays it through an SDL2 audio
  device (44.1 kHz mono). No ROM, or no audio device: the game runs
  silently and says why on stderr.
- Settings (`settings.ini`, `[audio]`, also in the in-game settings
  menu): `music = on/off`, `music_volume = 0-100`. `sfx_volume` is for
  the Amiga sound effects ([sound.md](sound.md)).
- Command line: `--nes-rom <file>`; `--song <name>` plays one song all
  the time (for listening). `tol --info` reports whether the ROM was
  found.
- ROM search, as for the legacy NES tools: `$TOL_ROM`,
  `~/.local/share/times-of-lore-remake/`, the program's (or AppImage's)
  folder, the current folder; `Times of Lore (USA).nes` first.

Dungeon music is ready but not reachable yet: the remake has no
dungeons. The NES sound effects (`$87-$AD`) can be played the same way
once the remake has events for them.

### Tools (local only; never commit their output)

```sh
# WAV files of every song (or a comma-separated list of commands):
cargo run --release -p tol-nes-music --example render -- "Times of Lore (USA).nes" out/ 120
cargo run --release -p tol-nes-music --example render -- rom.nes out/ 30 82,84
# Per-frame APU state of one song (pitch analysis):
cargo run --release -p tol-nes-music --example notes -- rom.nes 82 3600
# Tests with the ROM (skip without TOL_ROM):
TOL_ROM=rom.nes cargo test -p tol-nes-music --release
```

## The Amiga music (`M_TUNE1-3`)

The three Amiga music files decompress (ByteKiller) to 89,244, 118,296
and 36,288 bytes. They are **not a known tracker format**: there is no
ProTracker `M.K.` signature or any other module header. Each file starts
with 8-bit signed sampled instrument data (the first 17,500 bytes of
`M_TUNE1` and `M_TUNE2` are identical, so they share instruments),
followed by sparse sequence data (from about `$DE00` in `M_TUNE1`,
`$14800` in `M_TUNE2`, `$5A00` in `M_TUNE3`). The replayer is in the game
program, so playing them needs that replayer reverse-engineered from
`AM-START` / `AM-GAME`. Not done; the NES soundtrack is used instead.
