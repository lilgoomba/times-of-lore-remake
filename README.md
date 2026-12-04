# times-of-lore-remake

**0.1.0-alpha.1: a walkable overworld prototype (`tol`) and an asset
viewer (`tolview`).** An
unofficial, modern-convenience remake of *Times of Lore*: the **graphics
come from the Amiga version**, the **playstyle (gameplay, maps, logic and
upgrades) from the NES (USA) version**. Written in Rust with SDL2; Linux
(AppImage) comes first.

This is an independent, unofficial project, not affiliated with or endorsed
by Origin Systems, Electronic Arts, Toho, or the rights holders of *Times
of Lore*. You must supply your own legally obtained game files (the Amiga disk
image, and the NES ROM). **No ROM, Amiga
files, or data or graphics extracted from them are included in this
repository or in any download.**

## Goals

A faithful re-creation of the NES game's world, maps and content, with the
conveniences a modern player expects:

- **Save anywhere**: multiple save slots at any time, plus quick save/load.
- **Remappable controls**: keyboard and gamepad, fully rebindable.
- **Scaling and filters**: integer scaling, fullscreen, optional smoothing
  or CRT-style filters.
- **Quality-of-life**: message log, optional automap, adjustable text speed.
- **Widescreen** (later): show more of the world where the original showed a
  fixed 256x240 view.
- **Amiga graphics as the main look**: pictures, sprites and wall tiles
  from your own Amiga disk image (ADF) or WHDLoad folder, see
  [docs/amiga-notes.md](docs/amiga-notes.md). The NES tiles stay as a
  fallback and as a reference for matching NES tiles to Amiga art.

See [ROADMAP.md](ROADMAP.md) for the plan.

## What works now (milestone 1)

- **iNES / NES 2.0 header parser** and **ROM verification** against the
  known *Times of Lore (USA)* dump (CRC32 and SHA-1, whole file and PRG).
- **CHR tile extraction**: the cartridge has CHR-RAM, so the tiles are
  stored compressed in PRG-ROM. The decompressor was re-implemented from
  the game's own code (see [docs/rom-notes.md](docs/rom-notes.md)). It finds
  22 tile sheets (664 blocks of 4 tiles) and the 16 palette sets.
- **`tolview`**, an SDL2 tile-sheet viewer: shows a sheet with one of the
  game's palettes, with keyboard navigation and PNG screenshots.
- **`tol-amiga`**, a reader for the Amiga release: AmigaDOS OFS floppy
  images (ADF), the ByteKiller decompressor used by all compressed Amiga
  data files, and decoders for the 320x200 pictures, the 32x32 sprite cells
  and the 16x16 wall tiles. It also reads a folder of Amiga files (for
  example a WHDLoad install).
- **`tolview --amiga`**, a browser for the Amiga graphics: file list with
  compression status, pictures, sprite cells and wall tiles.
- **NES overworld decoded**: the 4-level map tree, metatiles, palettes and
  collision flags in PRG bank 2 (see [docs/rom-notes.md](docs/rom-notes.md)).
- **`tol`, the overworld prototype**: walk the Amiga outdoor world with the
  Amiga player sprites, smooth scrolling and a player-centred camera,
  keyboard or gamepad, integer scaling. With the NES ROM, Tab also shows
  the NES world drawn with Amiga tiles (NES collision) and with the NES
  tiles. Why there are two maps: [docs/overworld.md](docs/overworld.md).

## Running

Get the Linux x86-64 AppImage from the
[Actions artifacts](https://github.com/lilgoomba/times-of-lore-remake/actions)
(or build it, see below), make it executable and run it with your files:

```sh
chmod +x times-of-lore-remake-*.AppImage
./times-of-lore-remake-*.AppImage --amiga "/path/to/Times of Lore.adf" \
    --rom "/path/to/Times of Lore (USA).nes"
./times-of-lore-remake-*.AppImage tolview --help     # the asset viewer
```

The AppImage starts `tol`. The Amiga disk image is required; the NES ROM is
optional and adds the NES layouts. Without paths, the files are looked
for in `$TOL_AMIGA` / `$TOL_ROM`, `~/.local/share/times-of-lore-remake/`
(the ADF in its `amiga/` subfolder), the folder holding the program or
AppImage, and the current folder.

Linux requires x86-64 and glibc 2.35 or newer (Ubuntu 22.04+, Debian 12+).
SDL2 is bundled. If FUSE is unavailable, run with
`--appimage-extract-and-run`.

### `tol` keys and options

| Key | Action |
| --- | --- |
| Arrows / WASD / gamepad d-pad or left stick | walk (8 directions) |
| Tab / gamepad Back | next layout: Amiga world, NES world with Amiga tiles, NES world with NES tiles |
| 1 2 3 | player character (the three Amiga sprite sets) |
| C | collision on / off |
| F1 | show blocked ground |
| F12 | save a PNG screenshot (`tol-NNN.png`) |
| Esc | quit |

```text
tol [--amiga ADF|FOLDER] [--rom ROM.nes] [--layout amiga|nes|nes-original]
    [--pos X,Y] [--character 0-2] [--scale N] [--free] [--show-collision]
    [--screenshot FILE [--walk DX,DY --frames N]] [--info] [--version]
```

`--info` prints what was found and exits 2 if the Amiga files are missing.
`--screenshot` renders one 320x200 frame (times `--scale`) without a window.

### `tolview`

`tolview` (also `tol tolview` or `AppImage tolview`) browses the NES tile
sheets and the Amiga graphics. Without a path, it looks for the ROM in this order:

1. `$TOL_ROM` (a file or a folder)
2. `$XDG_DATA_HOME/times-of-lore-remake/` (default `~/.local/share/times-of-lore-remake/`)
3. the folder holding the program or AppImage
4. the current folder

### Keys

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
./target/release/tol --amiga "/path/to/Times of Lore.adf" --rom "/path/to/Times of Lore (USA).nes"
./target/release/tolview "/path/to/Times of Lore (USA).nes"

cargo test --workspace --locked                                   # no ROM needed
TOL_ROM="/path/to/Times of Lore (USA).nes" cargo test --workspace  # plus ROM checks
```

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

## Which ROM?

The base is the **NES (USA) release**, *Times of Lore (USA)* (NES-5T-USA,
Toho, 1991). `tolview --info` prints its header and hashes:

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
copy of the game at runtime. Do not distribute the ROM or extracted assets.

## License

Code: GPL-3.0-or-later (see [LICENSE](LICENSE)). This does not relicense
the original game.
