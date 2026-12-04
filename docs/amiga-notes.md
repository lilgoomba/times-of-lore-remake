# Amiga notes: Times of Lore (1988)

**Direction of the remake:** the **graphics come from the Amiga version**,
and the **playstyle (gameplay, maps, logic, upgrades) from the NES
version**. The NES tiles stay in the project as a fallback and as a
reference for mapping NES tiles to Amiga art. Nothing from the Amiga
disk, the WHDLoad package or extracted from them is in this repository;
the new crate `tol-amiga` reads the user's own files at runtime.

## Sources

The user supplied two copies of the Amiga release:

1. **An ADF floppy image** (880 KiB = 901,120 bytes)

   | | |
   | --- | --- |
   | CRC32 | `4A34DD3A` |
   | SHA-1 | `bae9edfd7fdfd92cde861b64d4a2d13ace130d59` |
   | MD5 | `f65858010e5ff095d9feba889aec3720` |

   - Boot block `DOS\0`: a normal **AmigaDOS OFS** disk (not a custom
     track loader). Boot block checksum valid. Volume name
     "Times of Lore", volume date 03.08.1989.
   - Root block 880. Directories: `l/`, `s/`, `tol_data/`.
   - One entry named with 10 spaces (5,124 bytes, header block 896) is
     **damaged**: its data blocks 11-21 are zeroed (a deleted file whose
     blocks were reused). `xdftool unpack` stops on it; the `tol-amiga`
     reader lists it and reports the error for that entry only.

2. **A WHDLoad hard-disk install** (zip, 630,602 bytes, CRC32 `BF77B8FE`,
   SHA-1 `5cafd6d6c0598cf074e0827d02f7609b49c15823`): a folder of files
   from the floppy, installed for hard disk (WHDLoad slave 1.2, 16 Oct
   2010, by C-Fou!). Its `Map` file is an IFF ILBM picture added by the
   WHDLoad install.

### Disk files and comparison with WHDLoad

| File | Bytes | CRC32 | What it is | ADF vs WHDLoad |
| --- | ---: | --- | --- | --- |
| `AM-START` | 7,204 | `1A161CFD` | intro program (ByteKiller) | identical |
| `AM-GAME` | 47,568 (ADF) / 47,700 (WHDLoad) | `107CF439` / `59C7B81A` | main game program (ByteKiller) | **different build** (the decompressed programs differ a lot) |
| `AM-END` | 2,908 | `97428B41` | ending program (ByteKiller) | identical |
| `load` | 3,088 | `31E92F7D` (ADF) / `BBF9D659` (WHDLoad) | loader, Amiga hunk executable | 33 bytes differ (WHDLoad patch) |
| `SAVEGAME.DAT` | 5,782 | | save game | 347 bytes differ |
| `tol_data/AMERICAN.GRA` | 118,942 | `85E8E290` | 11 intro story pictures (ByteKiller, 11 streams) | identical |
| `tol_data/AMER_END.DAT` | 57,834 | `F3768B2B` | 5 ending pictures (ByteKiller, 5 streams) | identical |
| `tol_data/TOL.PIC` | 12,292 | `1A4D3610` | in-game screen frame (ByteKiller) | identical |
| `tol_data/CHARACT0.ST` | 3,584 | `0CD858C6` | player character sprites (ByteKiller) | identical |
| `tol_data/CHARACT1.ST` | 3,360 | `4D7A7328` | player character sprites (ByteKiller) | identical |
| `tol_data/CHARACT2.ST` | 3,576 | `10670C03` | player character sprites (ByteKiller) | identical |
| `tol_data/ALLDATA.CRN` | 57,984 | `0F34E1B2` | sprite cells and more data (ByteKiller) | identical |
| `tol_data/ZDATA.PRG` | 61,528 | `AE26EA8E` | 16x16 wall tiles for the 3D view (ByteKiller) | identical |
| `tol_data/g14a6` | 14,328 | `D3F93FC5` | **sound samples** (not compressed); `AM-GAME` loads it and builds a table of 27 sample pointers | identical |
| `tol_data/M_TUNE1..3` | 57,580 / 78,616 / 22,648 | | music (ByteKiller) | identical |
| `l/Disk-Validator` | 1,892 | | AmigaDOS | ADF only |
| `s/startup-sequence` | 58 | | runs `load` | ADF only |
| `s/godlike` | 13,340 | | cracktro (hunk executable) | ADF only |
| (10 spaces) | 5,124 | | damaged/deleted entry | ADF only |

The graphics files are byte-identical in both copies, so either can be
used for art. `AM-GAME` differs between the two; the ADF copy is the
original disk program.

## Compression: ByteKiller

Every compressed file on the disk uses the classic **ByteKiller** packer
(not RNC, PowerPacker or Imploder: none of their signatures appear). The
loader `load` and the game programs `AM-START` and `AM-GAME` contain the
same decrunch routine (in `AM-GAME` at code offset `$9B2`, in `AM-START`
at `$117C`). Clean-room re-implementation: `tol_amiga::bytekiller`.

Stream layout (all big-endian longs). The stream is read **backwards**
from its end and the output is written **backwards** from its end:

```text
[ ... compressed longs ... ][ first bit long ][ checksum ][ decompressed size ]
                                                              (last 4 bytes)
```

- Bits are taken LSB first from the bit long.
- The highest set bit of the initial bit long is only an end marker. When
  the remaining bits are zero, the previous long in the file is loaded,
  XORed into the checksum, its lowest bit is used as data, and bit 31 is
  set as the new marker. So the initial long gives (bit length - 1) data
  bits and each later long gives all 32.
- The checksum is the XOR of all bit longs and must be 0 at the end.

Tokens (bits in decode order):

| Bits | Meaning |
| --- | --- |
| `0 0` | 3-bit count n, n+1 literal bytes |
| `0 1` | 8-bit offset, copy 2 bytes |
| `1 00` | 9-bit offset, copy 3 bytes |
| `1 01` | 10-bit offset, copy 4 bytes |
| `1 10` | 8-bit count n, 12-bit offset, copy n+1 bytes |
| `1 11` | 8-bit count n, n+9 literal bytes |

A copy reads bytes `offset` ahead in the output (already written, since
writing goes backwards). Literal bytes arrive in decode order, i.e.
reversed relative to their output order.

Decompressed sizes (checksum OK for all):

| File | Decompressed |
| --- | --- |
| `ALLDATA.CRN` | 156,928 |
| `AM-START` | 12,956 |
| `AM-GAME` | 96,418 (ADF) |
| `AM-END` | 4,211 |
| `CHARACT0/1/2.ST` | 12,800 each (20 cells each) |
| `TOL.PIC` | 32,000 |
| `ZDATA.PRG` | 151,904 |
| `M_TUNE1/2/3` | 89,244 / 118,296 / 36,288 |
| `AMERICAN.GRA` | 50-byte table + 11 streams of 32,128 |
| `AMER_END.DAT` | 26-byte table + 5 streams of 32,128 |

`AMERICAN.GRA` / `AMER_END.DAT` start with a table: a big-endian word
`n` (48 / 24) followed by `n/4` longs that are **memory addresses** of
the chunk boundaries. Subtracting a base (first entry minus table length)
turns them into file offsets, which match the stream boundaries found by
scanning (`bytekiller::chunk_table`).

### Decompressed program format

`AM-START`, `AM-GAME`, `AM-END` start with `bra.b $1c`. The long at offset
2 is the offset of a relocation table, relative to `$1c`; the code starts
at `$1c`, so *code address = file offset - $1c*. The relocation table is a
4-byte first offset followed by byte deltas (byte 1 means +254, byte 0
ends the table); relocated longs hold addresses relative to the code
start.

## Graphics formats

All Amiga graphics are **planar** with up to 4 colour bitplanes (16
colours). Three layouts were found:

| Kind | Files | Size | Layout |
| --- | --- | --- | --- |
| Full-screen pictures | `AMERICAN.GRA` (11 intro), `AMER_END.DAT` (5 ending) | 128-byte header + 32,000-byte bitmap | 320x200, 4 planes, **word-interleaved**: in each scanline (160 bytes) 2-byte words alternate plane 0, 1, 2, 3, 0, ... Palette: 16 big-endian `0x0RGB` words at header offset 4 |
| Screen frame | `TOL.PIC` | 32,000 bytes, no header | same word-interleaved 320x200x4 layout; uses the in-game palette |
| Sprite cells | `CHARACT0..2.ST`, `ALLDATA.CRN` | 640 bytes per cell | 32x32, 5 planes, **row-interleaved by plane**: each row 20 bytes = 4 bytes plane 0 (mask: 1 = transparent), then 4 bytes each for planes 1-4 (colour bits 0-3) |
| Wall tiles | `ZDATA.PRG` | 160 bytes per tile | 16x16, 5 planes, **tile-planar**: plane p at offset p*32, 16 rows of 2 bytes |

### Palettes

- Picture palettes are stored in each picture's 128-byte header (offset 4).
- The in-game palette is in `AM-GAME` at code offset `$C1E` (file offset
  `$C3A`): `000 532 753 025 036 544 322 433 222 444 777 120 030 240 752
  530`. It is stored in **Atari ST 3-bit-per-gun** form; the routine at
  `$446` expands each nonzero component `c` to `2c+1` (4-bit Amiga) and
  writes it to the copper list. Colour 1 (`$C20`) is replaced per player
  character class from a small table at `$B82`. Routines at `$7D4A` /
  `$7DCE` fade the palette out/in.
- The game's copper list (`AM-GAME` `$800`) has `BPLCON0 = $4200` (4
  bitplanes); the bitplane pointers are `$1F40` = 8,000 bytes apart, so
  the displayed screen buffer is plain planar (not interleaved).
- `AM-START` contains a series of 16-colour palettes at `$19FC`-`$1B9C`
  (ST form) used by the intro/dungeon views; which one belongs to which
  `ZDATA.PRG` section is not confirmed yet, so `tol-amiga` shows ZDATA
  tiles with the `AM-GAME` in-game palette.

### Pictures

- `AMERICAN.GRA`: 11 intro story screens (landscape illustration plus
  text "In the kingdom of Albareth...", character portraits).
- `AMER_END.DAT`: 5 ending screens.
- `TOL.PIC`: the in-game screen frame: stone walls, a picture frame
  (top left), the big black play area, a parchment scroll for text, and
  the icon bar along the bottom (status, eye, bag, and action icons,
  disk = save).

### Sprite cells

- `CHARACT0.ST`, `CHARACT1.ST`, `CHARACT2.ST`: 20 cells each, the three
  player characters in several directions/frames.
- `ALLDATA.CRN` `0x00000`-`0x14A00`: 132 cells (NPCs, small monsters,
  items).
- `ALLDATA.CRN` `0x14A00`-`0x18B00`: 26 more cells in the same format;
  the first ~8 are large monster portraits (dragon-like heads), the rest
  are not identified yet.
- `ALLDATA.CRN` `0x18B00`-`0x1CA80`: zeros.
- `ALLDATA.CRN` `0x1CA80`-`0x1D280` (2,048 bytes): looks like tile data
  (16x16 tiles?), possibly a font or symbols; not decoded.
- `ALLDATA.CRN` `0x20A80`-`0x264F0` (23,152 bytes): small byte values in
  runs, looks like index/map/animation tables; not decoded.
- `AM-GAME` loads `ALLDATA.CRN` (code `$A88`, size argument `$13880`) and
  then sets two pointers into it (variables `$BCB4` / `$BCB8`) to offsets
  around `0x16624`-`0x16707`, depending on a byte at `$84`. The code at
  `$1486` copies 72 bytes from `$BCB4` into a table. What these tables
  mean is not known yet.

### ZDATA.PRG: 16x16 wall tiles

- Starts with 12 big-endian longs (offsets). Duplicates collapsed, they
  give 8 sections: 10,880 bytes (68 tiles), 3 x 19,040 (119 tiles),
  4 x 20,960 (131 tiles). `AM-START` loads `ZDATA.PRG` (PC-relative
  `lea` at `$1560`) and relocates these offsets to pointers.
- Each 160-byte tile is a 16x16 image with 5 planes stored
  **tile-planar**. In `AM-START` the blit routine at `$1610` reads 5
  words per source row (a mask word plus 4 plane words) and writes into
  the 4-plane planar screen.
- Planes 1, 2 and 3 hold most of the picture; planes 0 and 4 are sparse
  (in section 4 plane 0 and 4 are empty). Sections 1-3 show brick/stone
  wall pieces (the first-person dungeon/building view), section 0 shows
  objects and figures), sections 4-7 show sparse
  detail (doors, decorations). `tol-amiga` decodes colour from planes
  1-4 for now; the exact role of planes 0 and 4 (transparency masks?) is
  still open.

## NES vs Amiga: sizes and mapping

What is known about how the two versions relate:

| | NES | Amiga |
| --- | --- | --- |
| Screen | 256x240 | 320x200 (play area inside the `TOL.PIC` frame) |
| Colours | 4 per palette (2bpp) | 16 (4 planes) |
| Map tiles | 16x16 metatiles = 4 NES 8x8 tiles in column order (TL, BL, TR, BR); see [rom-notes.md](rom-notes.md) | The top-down map tile size on the Amiga is **not identified yet**. The 16x16 tiles in `ZDATA.PRG` are wall pieces for the 3D view, not top-down map tiles |
| Characters | 8x16 / 16x16 NES sprites | 32x32 sprite cells (4 colour planes + mask) |

So the Amiga art is larger and more detailed per object: a 32x32 Amiga
character cell covers the area of four NES 16x16 metatiles. For the
remake this means:

- The NES map data (tile indices) stays the source of the world; each NES
  metatile needs an Amiga replacement image. If the Amiga top-down tiles
  turn out to be 16x16 as well, the mapping is per metatile; if they are
  32x32, one Amiga tile would cover 2x2 NES metatiles. This needs to be
  checked once the Amiga map/tile data is found.
- Candidate places for Amiga top-down tiles: the undecoded parts of
  `ALLDATA.CRN` (after `0x1CA80`) and `ZDATA.PRG` sections 0 and 4-7.

## The `tol-amiga` crate

`crates/tol-amiga` (no dependencies) provides:

- `adf`: read-only AmigaDOS OFS reader (boot block, root, directories,
  file data including extension blocks, damaged entries reported).
- `bytekiller`: decompressor, stream splitting, chunk tables.
- `graphics`: pictures, palettes (Amiga and ST colour conversion),
  32x32 sprite cells, 16x16 ZDATA tiles, ZDATA section table.
- `source`: opens an ADF **or** a folder (e.g. the WHDLoad `data`
  folder) and finds files by name, case-insensitively; `locate` searches
  `$TOL_AMIGA`, `~/.local/share/times-of-lore-remake/amiga/`, the program
  folder and the current folder.
- `assets`: decodes the known graphics into a list of pictures, sprite
  cells and wall tiles, plus a per-file compression report.

`tolview --amiga [DISK.adf | FOLDER]` browses these graphics (pages:
files, pictures, sprites, wall tiles; `--page`, `--picture`,
`--mask-off`, `--info`, `--screenshot`).

Unit tests use only synthetic data: a ByteKiller encoder output made
from random/text data, and an OFS image built in the test (including a
damaged entry and a file with extension blocks).

## Open questions / next steps

1. Find the Amiga **top-down map tiles** and the map data to pair Amiga
   art with NES metatiles.
2. Decode `ALLDATA.CRN` from `0x1CA80` on (tiles? font? tables?) and the
   rest of the 26 extra 32x32 cells.
3. Confirm the role of planes 0 and 4 in ZDATA tiles and the palette for
   each ZDATA section.
4. Confirm the sprite palette used in gameplay (the `AM-GAME` `$C1E`
   palette is used for now).
5. Music (`M_TUNE*`) and samples (`g14a6`) formats.
