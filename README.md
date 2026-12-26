# times-of-lore-remake

**0.1.0-beta.1: the first beta (`tol`).** An unofficial,
modern-convenience remake of *Times of Lore* built on the **Amiga
version** (1988): its graphics, world, maps and game data. From the later
NES version only the **quality-of-life improvements** are taken (see
[docs/nes-qol.md](docs/nes-qol.md)). Written in Rust with SDL2, for Linux
(AppImage) and Windows (portable ZIP).

This is an independent, unofficial project, not affiliated with or endorsed
by Origin Systems, Electronic Arts, Toho, or the rights holders of *Times
of Lore*. You must supply your own legally obtained Amiga game files (the
disk image, or an installed copy such as a WHDLoad folder). **No game
files, or data or graphics extracted from them, are included in this
repository or in any download.**

## Goals

A faithful re-creation of the Amiga game, with the conveniences a modern
player expects:

- **Save anywhere**: multiple save slots at any time, plus quick save/load.
- **Remappable controls**: keyboard (`settings.ini`) and controller
  (Settings > Controller in the game, or `settings.ini`); every screen
  works with a controller alone ([docs/controller.md](docs/controller.md)).
- **Scaling and filters**: integer scaling, fullscreen, optional smoothing
  or CRT-style filters.
- **Quality-of-life from the NES version**, picked from
  [docs/nes-qol.md](docs/nes-qol.md).
- **Map screen** (Remastered): M or the controller's Back button opens a map of
  the world with where you are and where the current quest leads
  ([docs/map.md](docs/map.md)). The overworld can show the original
  illustrated map, read from your own files: the `Map` picture of a
  WHDLoad install, or a scan you put next to the game files or in
  `~/.local/share/times-of-lore-remake/` as `map.png` / `map.jpg` (a
  picture of your own is preferred to the WHDLoad one), or give with
  `--map-image`. It is not distributed with the remake.
- **Wider views**: a 16:9 wide view, and optional 2x expanded views
  (`2x`, `wide2x`).

See [ROADMAP.md](ROADMAP.md) for the plan and
[docs/amiga-notes.md](docs/amiga-notes.md) for the Amiga file formats.

## What works now

- **`tol-amiga`**, a reader for the Amiga release: AmigaDOS OFS floppy
  images (ADF) or a folder of installed files, the ByteKiller
  decompressor, pictures, 32x32 sprite cells, 16x16 wall tiles, the 8x8
  map tiles, the outdoor world, the building/dungeon maps, the tile
  attribute table (collision) and the font.
- **`tol`**, the game: a main menu (Continue, New game, Load game,
  Settings, Quit) over the intro's own pictures, with the Amiga title
  song; New game plays the Amiga intro and its hero choice; a new hero wakes
  upstairs in the Eralan inn at 6 o'clock, as on the Amiga; walk the Amiga outdoor
  world with the Amiga player sprites at the Amiga's pace, smooth
  scrolling, a player-centred camera, keyboard or gamepad, integer
  scaling, collision by the Amiga's own rule, buildings with doors,
  locks, interiors and stairs. The water, fires and torches animate as
  on the Amiga, and the world moves at the original's main-loop rate
  (about every third frame; see
  [docs/amiga-notes.md](docs/amiga-notes.md#timing-walking-and-animated-tiles-code)).
- **The "Remastered" layer** (on by default, `--classic` turns it off):
  the NES version's quality-of-life changes on top of the Amiga game.
  Built so far: a pause/game-options menu and the Amiga command icons
  (with the game paused), save anywhere in 8 slots plus quick save and the
  inn save, fast travel between visited towns, corner assist, a full or
  16:9 view (or the Amiga's small window), the NES button layout, an
  NES-style walk ramp (no ramp with the boots), safe towns (no monsters
  spawn inside a town), and a settings file, plus the item, inn and dungeon changes below: all 15
  NES items are in ([docs/nes-qol.md](docs/nes-qol.md)).
- **Combat** with the Amiga rules decoded from `AM-GAME`: monsters spawn
  at the edge of the view (in Classic more and nastier as you kill), chase
  you and bump for damage, skeletons and beasts throw missiles, and the
  sword takes one hit point per strike. Health is the candle and the HP
  counter (standing still heals), and death sends you
  back to your last save. Remastered (the default) has fewer, weaker
  monsters, no missiles, no score ramp and a warning before you strike a
  townsperson; `--classic` keeps the Amiga rules. There is no score:
  the status bar shows only health and gold **[tol]**. Details:
  [docs/combat.md](docs/combat.md).
- **Items, people and dungeons** read from your own `AM-GAME` at run
  time: items lie in the world and in people's hands; take, drop, use and
  give them; gold, food, potions, scrolls, the ring, the magic boots, keys
  for locked doors, and the dagger and magic axe that you throw when
  nothing is in reach; Examine gives the game's own descriptions of
  items, and describes the people nearby and the surroundings. The
  placed townsfolk, guards and characters follow the game's daily
  schedules (walking their routes, wandering, standing at their posts)
  and talk with the game's own lines (greetings, questions, keywords to
  ask about, and the news: the eight rumours, by region); some sell
  things, and the innkeepers of all seven inns rent rooms (10 gold: a
  night in the inn's bed until morning, healing as you sleep, then the
  game is saved). The two dungeons are
  reachable (one needs the white key), with their own monsters.
  Remastered: walk-over pickup, the dagger and axe
  always come back, boots stay on overnight, people are never struck by
  accident, the Lyche's drain is halved. Details:
  [docs/items.md](docs/items.md), [docs/npcs.md](docs/npcs.md),
  [docs/dungeons.md](docs/dungeons.md).
- **The story**, run by the game's own plot code from your `AM-GAME`:
  the Prior's task, the Regent, the Black Asp's confession, the spy, the
  prison, the Lyche, the Archmage and the Grey Abbot, through to the
  Medallion and the Amiga ending pictures. Quest progress is saved. See
  [docs/quests.md](docs/quests.md).
- **The Amiga intro**: New game plays the Amiga's story pages
  (`AMERICAN.GRA`, each page with its own song), the hero choice
  (Left/Right, then Space/Enter) and the chosen hero's page, then you
  wake upstairs in the Eralan inn at 6 o'clock, where the Amiga starts.
  Space/Enter/pad A turns the page, Esc/Start skips to the hero choice.
- **Music**: the Amiga game's own tunes (`M_TUNE1-3`, on the same disk),
  played by a Rust port of the Amiga's replayer on four Paula channels:
  the title song, the eight story songs and the two ending songs. As on
  the Amiga there is no music while playing. Music on/off and volume are
  in the settings menu. See [docs/sound.md](docs/sound.md#music).
- **`tolview`**, an asset viewer for the Amiga graphics (`--amiga`), for
  developers (not in the AppImage).
- **Sound effects**: the Amiga game's own samples (`g14a6`), played as
  Paula plays them, for footsteps, swings, hits, deaths, throws, pickups, doors,
  stairs, the menu and the victory; volume is `sfx_volume` in the
  settings menu. See [docs/sound.md](docs/sound.md).
- **Classic Amiga presentation**: the optional `TOL.PIC` screen frame
  (on by default in `--classic`) with the health candle on its holder and
  the parchment messages; with the frame on, the command menu uses the
  eight original icons along the bottom, pointed at by the original Amiga
  hand pointer. Combat shows the Amiga hit star in place of the struck
  creature, monster missiles use the Amiga item icons, and after "You
  collapse, dead." the death screen waits for Load game, as on the Amiga.
- **Day and night**: outdoor lighting follows the Amiga day clock, lit
  fires and torches cast warm light pools at dusk and night, and idle
  animations play in both Remastered and Classic.
- **Journal and conversation log**: the pause menu has a Journal (current
  objective, clues heard, keywords asked and not yet asked) and a
  scrollable Conversation log of past dialogue; both are saved.
- **Video options**: integer scaling, fullscreen, the full, 16:9, `2x` and
  `wide2x` views, smoothing (`sharp` / `smooth`) and CRT-style filters
  (`crt = off | scanlines | crt`).
- **Mouse and controller**: hover and click the Classic icon bar, menus,
  lists and the world map; every screen also works with a controller
  alone.

**Legacy / reference only:** the `tol-rom` crate and `tolview`'s NES mode
(NES ROM parser, CHR decompressor, NES overworld decoder, see
[docs/rom-notes.md](docs/rom-notes.md)) are from the project's first
direction. They are kept as reference tooling for developers; the game
(`tol`) and the AppImage never use a NES ROM.

## Download and play

Get the latest release from the
[Releases page](https://github.com/lilgoomba/times-of-lore-remake/releases)
(or the builds of each commit from the
[Actions artifacts](https://github.com/lilgoomba/times-of-lore-remake/actions)).
You need your own legally obtained Amiga game files: the disk image
(`.adf`) or an installed copy such as a WHDLoad folder. **No game files
are included in any download.**

### Linux (x86-64 AppImage)

Make it executable and run it with your files:

```sh
chmod +x times-of-lore-remake-*.AppImage
./times-of-lore-remake-*.AppImage --amiga "/path/to/Times of Lore.adf"
./times-of-lore-remake-*.AppImage --amiga /path/to/TimesOfLore     # WHDLoad install
```

The AppImage starts `tol`. Without `--amiga`, the files are looked for in
`$TOL_AMIGA`, `~/.local/share/times-of-lore-remake/amiga/`, the folder
holding the program or AppImage, and the current folder (a `.adf` file, or
a folder containing the game files).

Your Amiga files are all the game needs: the graphics, the world, the
sound effects and the music all come from them.

Linux requires x86-64 and glibc 2.35 or newer (Ubuntu 22.04+, Debian 12+).
SDL2 is bundled. If FUSE is unavailable, run with
`--appimage-extract-and-run`. Settings and saves use the per-user folders
listed under "`tol` keys and options" below.

### Windows (x86-64 portable ZIP)

1. Extract `times-of-lore-remake-<version>-windows-x86_64.zip` anywhere you
   can write to (Desktop, Documents, a USB stick). Do not run it from
   inside the ZIP, and avoid `C:\Program Files`.
2. Copy your own Amiga files into the extracted folder: the `.adf`, or a
   WHDLoad folder (a subfolder is fine). You can also pass
   `--amiga "C:\path\to\your files"` or set `TOL_AMIGA`.
3. Double-click `tol.exe`.

SDL2 is linked into `tol.exe`, so no DLL needs installing. `portable.txt`
keeps `settings.ini` and `saves\` in the extracted folder, so moving or
backing up the whole folder moves your game; delete `portable.txt` to use
the normal per-user folders instead. The community controller mappings
(`gamecontrollerdb.txt`) are included and loaded from the program folder.
The program is not code-signed, so Windows may warn about an unknown
publisher: choose "More info" and "Run anyway" if you trust the download.
`README.txt` in the ZIP has the same steps.

### `tol` keys and options

Default keys and buttons (keys: `settings.ini` `[keys]`; buttons:
Settings > Controller, or `settings.ini` `[gamepad]`). Buttons are named
by position on an Xbox pad; PlayStation: A = Cross, B = Circle, X =
Square, Y = Triangle, View = Share/Create, Menu = Options, LB/RB = L1/R1;
Nintendo pads use their own labels (A, B, X, Y, -, +, L, R).

| Key | Controller | Action |
| --- | --- | --- |
| Arrows / WASD | D-pad, left stick | walk (8 directions) |
| Space / Left Ctrl | A | attack: strike the first monster up to 2 tiles in front |
| Return / Tab | B | command menu (talk, examine, inventory, drop, take, use, give, game options) |
| Esc / P | Start (Menu) | pause: resume, save, load, fast travel, settings, quit to main menu, quit |
| | Back (View) | map |
| | RT | inventory |
| | X | talk |
| | Y | take |
| F5 / F9 | LB / RB | quick save / quick load |
| F11 | | fullscreen (also Settings > Fullscreen) |
| F12 | | save a PNG screenshot (`tol-NNN.png`) |
| 1 2 3, C, F1 | | debug: player character, collision on/off, show collision |

In menus: Up/Down (D-pad, left stick; held = repeat) choose, Left/Right
(D-pad, LB/RB) change a setting, Return/Space (A) select, Esc (B or
Start) go back. Prompts at the bottom of each menu name the keys, or the
buttons of the controller in use (Xbox, PlayStation or Nintendo names),
switching as soon as the other is used. Controllers can be plugged in
and out while playing; the one used last is in charge, and unplugging it
mid-game pauses. See [docs/controller.md](docs/controller.md).

`tol` opens on the main menu. Any option that places you or runs moves
(`--load`, `--pos`, `--inside`, `--area`, `--travel`, `--do`, `--walk`,
`--route`, `--frames`, `--menu`, `--autofight`, `--free`, `--give`,
`--health`, `--screenshot`) starts the game at once instead.
`--menu title` or `--menu newgame` with `--screenshot` shows the menu;
`--menu intro:N` shows page N of the new-game intro (0-6 the story, 7
the hero choice, 8-10 the Knight, Valkyrie and Barbarian pages; without
`--screenshot` the window opens on it). `--song title`, `story:1`-`8` or
`ending:1`-`2` plays that Amiga song all the time (to listen to it).
A new game (and every option that does not say where to start) begins
upstairs in the Eralan inn, as on the Amiga.

```text
tol [--amiga ADF|FOLDER] [--pos X,Y] [--character 0-2] [--scale N] [--free] [--show-collision]
    [--classic] [--set KEY=VALUE] [--config FILE] [--settings] [--load SLOT]
    [--screenshot FILE [--walk DX,DY --frames N | --route LIST] [--menu PAGE]
                       [--travel TOWN] [--save-to SLOT] [--autofight]]
    [--health N] [--song NAME] [--pad NAME] [--info] [--version]
```

**Settings** live in `~/.config/times-of-lore-remake/settings.ini`
(created on first start, commented; `tol --settings` prints it). Changes in
the in-game Settings menu are saved there. `--classic` and `--set` apply to
one run only. In portable mode (`portable.txt` beside the program, as in
the Windows portable ZIP, or `--portable`) the settings are `settings.ini`
beside the program.

`idle_animations` (on in Remastered and in `--classic`) lets standing
innkeepers and some townsfolk play their idle frames; see
[docs/npcs.md](docs/npcs.md#animation-code).

**Saved games** live in `~/.local/share/times-of-lore-remake/saves/`
(in portable mode, `saves\` beside the program):
`slot-1.sav` … `slot-8.sav`, `quick.sav`, and `inn.sav`, written when you
take lodging at an inn (talk in an inn). With `save_anywhere = off` (the
Amiga rule) only the inn saves, and F9 / "Load game" go back to it.

`--health` sets the starting health;
`--autofight` makes the player face and strike nearby monsters during
`--screenshot` runs.

`--info` prints what was found and exits 2 if the Amiga files are missing.
`--screenshot` renders one frame (320x200, or 384x216 for the wide view,
times `--scale`) without a window.

### `tolview`

`tolview` (also `tol tolview` when it is installed beside `tol`; it is
not in the AppImage) browses the Amiga
graphics (`--amiga`, see "Amiga graphics" below) and, as legacy reference
tooling, the NES tile sheets. Without a path, NES mode looks for the ROM in this order:

1. `$TOL_ROM` (a file or a folder)
2. `$XDG_DATA_HOME/times-of-lore-remake/` (default `~/.local/share/times-of-lore-remake/`)
3. the folder holding the program or AppImage
4. the current folder

NES-mode keys:

| Key | Action |
| --- | --- |
| Left / Right, PgUp / PgDn, P / N | previous / next sheet |
| Up / Down | previous / next palette set (16 sets from the ROM, plus greyscale) |
| `[` / `]` | previous / next sub-palette (0-3 background, 4-7 sprite) |
| M | toggle 8x8 CHR order / 16x16 blocks (column order) |
| G | toggle grid |
| + / - | zoom |
| S | save a PNG screenshot (`tolview-NNN.png` in the current folder) |
| Esc / Q | quit |

### Command line

```text
tolview [ROM.nes] [options]
tolview --amiga [DISK.adf | FOLDER] [options]

    --rom <path>          Your Times of Lore (NES) ROM, or a folder holding it
    --amiga [path]        Browse the Amiga graphics: your ADF disk image or a
                          folder with the Amiga files (e.g. WHDLoad data folder)
    --page <p>            Amiga mode: files, pictures, sprites, tiles or maps
    --picture <n>         Amiga mode: picture to show, 1-based
    --mask-off            Amiga mode: draw sprite masks as black
    --info                Print header, hashes and sheet list, then exit
    --screenshot <file>   Render the view to a PNG and exit (no window)
    --sheet <n>           Sheet to show, 1-based (default 1)
    --palette <n|grey>    Palette set 0-15 from the ROM, or grey (default 0)
    --sub <n>             Sub-palette 0-7 (0-3 background, 4-7 sprite)
    --layout <16|8>       16x16 blocks or 8x8 CHR order (default 8)
    --grid                Draw a grid
    --scale <n>           Pixel scale factor (default 3)
    -V, --version         Print the version and exit
    -h, --help            Show this help
```

## Building

Needs Rust (1.75 or newer) and SDL2 development files
(`sudo apt-get install libsdl2-dev` on Debian/Ubuntu).

```sh
cargo build --release --locked
./target/release/tol --amiga "/path/to/Times of Lore.adf"

cargo test --workspace --locked              # no game files needed
TOL_AMIGA=/path/to/disk.adf cargo test --workspace   # plus Amiga data checks
TOL_ROM="/path/to/Times of Lore (USA).nes" cargo test --workspace  # legacy NES tooling checks
```

On Windows, build with the MSVC toolchain and cmake, with SDL2 built from
source: `cargo build --release --locked -p tol --features tol/bundled`.
The portable ZIP is made on Windows by `packaging/windows/build-portable.ps1`
(CI builds it on every push).

Build the AppImage (downloads linuxdeploy if needed):

```sh
packaging/build-appimage.sh
ls build/*.AppImage
```

### Amiga graphics

```sh
./target/release/tolview --amiga "/path/to/Times of Lore.adf"
./target/release/tolview --amiga "/path/to/TimesOfLore/data" --page sprites
```

Without a path after `--amiga`, `tolview` looks for a `.adf` file or a
folder containing `AMERICAN.GRA` in `$TOL_AMIGA`,
`~/.local/share/times-of-lore-remake/amiga/`, the program folder and the
current folder. Keys: Tab or 1-5 switches pages (files, pictures, sprites,
wall tiles, maps + font), Left/Right changes picture, Up/Down scrolls sprite and tile
sheets, M toggles sprite masks, S saves a PNG.

The analysed ADF: CRC32 `4A34DD3A`, SHA-1
`bae9edfd7fdfd92cde861b64d4a2d13ace130d59` (AmigaDOS OFS, volume "Times of
Lore").

## Legacy: which NES ROM?

Only for the legacy NES tooling (`tol-rom`, `tolview` NES mode); the game does not use it.
It was analysed with *Times of Lore (USA)* (NES-5T-USA, Toho, 1991).
`tolview --info` prints its header and hashes:

| | CRC32 | SHA-1 |
| --- | --- | --- |
| Whole file (with 16-byte header) | `576346D1` | `47ff2f298a87baaed33719437fcf4be9ec8cbf82` |
| PRG-ROM only (No-Intro) | `0F86FEB4` | `31c77ef1b9a5e8a4df131f07f198a455f5af5fc5` |

Header: NES 2.0, mapper 2 (UNROM), 128 KiB PRG-ROM, no CHR-ROM, 8 KiB
CHR-RAM, vertical mirroring, no battery.

Please do not upload the ROM, Amiga files, extracted original art or
original-game screenshots to this repository or its issues.

## Legal note

*Times of Lore* and its assets are the property of their respective rights
holders. This project contains only original code that reads the user's own
copy of the game at runtime. Do not distribute the game files or extracted assets.

## License

Code: GPL-3.0-or-later (see [LICENSE](LICENSE)). This does not relicense
the original game.
