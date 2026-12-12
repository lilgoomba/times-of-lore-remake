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
  player characters. Read off the sheets: cells 0-3 walk facing down
  (towards the viewer), 4-7 up, 8-11 right, 12-15 left, 16-19 attack
  poses. `tol` uses this order; the game code that picks them is not
  traced yet.
- `ALLDATA.CRN` `0x00000`-`0x14A00`: 132 cells (NPCs, small monsters,
  items).
- `ALLDATA.CRN` `0x14A00`-`0x16080`: 9 cells in the same 32x32 format:
  cell 0 is a stone/ground texture, cells 1-8 are large monster
  portraits (each portrait also has a round "window" mask in the first
  two words of every row).
- `ALLDATA.CRN` `0x16080`-`0x16848`: more 32x32-cell-sized blocks that are
  not sprites: small symbols and, at `0x16486` ff., tables that `AM-GAME`
  reads as bytes (the code at `$9172` compares 29 entries against the
  player's position, so they look like location/hotspot tables). Not
  fully decoded.
- `ALLDATA.CRN` `0x16848`: **8x8 font**, 8 bytes per glyph, 1 bit per
  pixel. Order: the glyph before `a`, `a`-`z`, `A`-`Z`, `0`-`9`, then
  punctuation (`? ! ' , " - . =` ...). So glyph n has character code
  `0x60 + n`.

### Top-down maps in ALLDATA.CRN

This is the part that was missing before: the Amiga **top-down map
tiles and map data**. All offsets are in decompressed `ALLDATA.CRN`; they
come from the memory layout that `AM-GAME` builds at start-up (code
`$4F0`-`$5B0`, which hands out pieces of one big allocation).

| Offset | Size | Content |
| --- | ---: | --- |
| `0x16850` | 560 | before the font / small graphics, not decoded |
| `0x16A80` | 8,192 | **8x8 map tile bank A**: 256 tiles (outdoor terrain, building interiors) |
| `0x1CA80` | 2,048 | **8x8 map tile bank B**: 64 tiles (grey stone dungeons) |
| `0x20A80` | 64 | outdoor world, top level: 8x8 grid |
| `0x20AC0` | 1,024 | outdoor world, level 2 (64 groups of 4x4) |
| `0x20EC0` | 4,096 | outdoor world, level 3 |
| `0x21EC0` | 4,096 | outdoor world, level 4 |
| `0x22EC0` | 4,096 | outdoor world, level 5: one 8x8 tile index per tile |
| `0x23EC0` | 64 | map header: 16 big-endian long offsets (relative to `0x23EC0`) |
| header entries 0-12 | | 13 **map pieces** (buildings / dungeons) |
| header entry 15 | | table of **4x4-tile blocks** (16 tile indices each) used by the pieces |

**8x8 map tiles.** 32 bytes per tile: 8 rows of 4 bytes, one byte per
plane (planes 0-3, bit 7 = leftmost pixel). Bank A holds grass, forest,
water, coast, mountains, paths, town walls, wooden floors, furniture and
so on; bank B holds grey stone walls, floors, doors and stairs. The map
drawing loop (`AM-GAME` `$6E3E`) reads 4 bytes per tile row and writes
them into the interleaved screen with `movep`. At runtime the game also
makes copies of the tiles shifted by 4 pixels (`$95C`) for smooth
scrolling. A routine at `$936E` swaps 3 chunks of 2,048 bytes between the
two banks (plus 64 bytes of the tile attribute table) when a flag is
toggled.

**Map pieces.** A piece starts with 3 bytes: width and height in 4x4
blocks, and the number of layers (2 or 3). Then come the layers, each
`width * height` bytes of block indices. Sizes: 12x12, 16x12, 12x8 (4
pieces), 8x8 (2), 8x4 (3), 4x8 and 4x4 (2). A block is 16 tile indices
(4x4 tiles of 8x8 pixels), so one block is 32x32 pixels and a piece is up
to 512x384 pixels. Layer 0 is the outside view (roofs); layers 1
and 2 are the floors inside (ground floor, upper floor or cellar). Which
layer is shown is described under *Buildings* below.

**Outdoor world.** A 5-level tree, looked up by `AM-GAME` at `$7604`:
the top level is the 8x8 grid at `0x20A80`; each entry selects a 4x4
group in the next level, and so on down to level 5, which gives the 8x8
tile index. So the world is 8 * 4^4 = **2048 x 2048 tiles of 8x8
pixels** (16,384 x 16,384 pixels). The position is kept as digits: x has
four base-4 digits plus a top digit 0-7 (`$7F74`-`$7F7C`), and y the same
(`$7F80`-`$7F88`, stored pre-multiplied by 4). The top grid uses entry
`0x3F` for unused areas; those areas show as a noisy pattern in the
rendered overview. The playable part (coast, forests, rivers, desert,
mountains, towns, roads) renders cleanly.

**Tile attributes.** Header entry 13 (`0x23F00`) points to a 256-byte
table, read by `$7688` as `(a3, tile) & 0x0F`. It is byte-identical to the
copy in `AM-GAME` at `$93B6`. The values and what the movement code
does with them are under *Collision* below. Header entry 14 (`0x24000`)
holds the attributes of the 64 alternative (bank B) tiles in its first
64 bytes; what bytes 64-255 are for is not known.

The playable part of the world is the top 1536 tile rows
(`WORLD_PLAYABLE_HEIGHT`); below it the tree points at filler.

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

## Collision, buildings and objects (from the AM-GAME code)

Addresses are code addresses in the ADF build of `AM-GAME` (decompressed
file offset minus `0x1C`). The WHDLoad `AM-GAME` is a different build;
its tables sit `0x40` later, and `tol_amiga::program` finds all of them
by byte signatures, so both builds work.

### Collision

- `$44D8`/`$4528` fill a 5x5 grid of tile attributes at `$4ED2` around
  the player. The player's body is 3x3 tiles (24x24 pixels); a step
  moves 4 pixels.
- When a step crosses a tile boundary (`$6FBE` right, `$70FC` left, and
  the matching up/down routines), the **3 tiles on the leading edge**
  are compared, with bit 3 masked off (`& $F7`). If they differ, the
  move is blocked. If they are equal, `$7694` dispatches on the value
  through the jump table at `$76BC`:

| value (`& 7`) | meaning | handler |
| --- | --- | --- |
| 0 | open | `$786A` (returns 0) |
| 1, 6, 7 | blocked | |
| 2 | door | `$76E4` |
| 3 | stairs, floor + 1 | `$796C` / `$7A10` |
| 4 | stairs, floor - 1 | `$7A2A` |
| 5 | leaving tiles: `$7AA0` sets the leaving count `$111F6 = 7` (see below) | |

  Value 8 (bit 3 alone) is masked to 0, so it is open.
- So there is no per-pixel collision and no "nudge" around corners: a
  move is allowed only if the whole leading edge is the same kind of
  tile. `tol` implements this rule in `crates/tol/src/game.rs`
  (`Player::nudge`), with `Attr` in `tol_amiga::maps`.

### Leaving a building [code]

There is no "outside the walls" test. Entering through a door (`$7856`)
sets the count `$111F6 = 0` and the way in `$111F8` = the player's
direction (`$53A0`: 0 up, 2 down, 4 left, 6 right). Then each 4-pixel
step while inside (`$11264 >= 0`):

- way in up (0): a step up adds 1 (`$73CE`), a step down takes 1
  (`$7202`);
- way in left (4): a step left adds 1 (`$70E2`), a step right takes 1
  (`$6F96`);
- when a step back makes the count exactly 0, `$7AAC` leaves: floor 3,
  building -1, the tile banks swapped back;
- an edge of attribute-5 tiles sets the count to 7 (`$7AA0`), so the
  player leaves 7 steps past the last one;
- a night at the inn sets it to 2000 (`$AC6A`);
- entering going down or right never counts.

`tol` counts pixels the same way (`Game::track_exit`, `EXIT_PX` = 28).
For doors entered going down or right, and as a safety net, it also
leaves once no tile of the body is in the building's area.

### Inside attributes and the tile-bank swap

`$9352` toggles the flag `$93B4` on every enter and exit. It swaps tiles
64-127 of bank A with the 64 tiles of bank B, and switches the attribute
table: inside, `$94B6` is used, which is entry 13 with entries 64-127
replaced by the first 64 bytes of header entry 14
(`tol_amiga::maps::interior_tile_attributes`).

### Buildings (map-piece placements)

Placement routine `$4F64`:

- `$5228`: lists of placement slots by `x >> 8`.
- `$51C8`: piece type per slot (47 slots, 127 = unused, `$FFFF` = end).
  44 slots are used.
- `$52B0`: position of each slot (x, y in tiles).
- Per piece type: width - 1 `$5160`, height - 1 `$5194`, row stride
  `$5146`, layer size `$51AE`.

Inside a placement's rectangle the piece's tile replaces the world tile
(the world tree has a filler pattern there). The layer shown is 0 (the
roof/outside view), unless the slot is the current building (`$11264`);
then it is the floor `$11262` XOR 3.

Entering (`$7718` / `$77DC` / `$782A`):

- A door tile inside a placement enters it. The lock item comes from
  `$111FE[type]`: bit 7 set means no lock. Types 0 and 7 need item
  `$7F`; type 12 needs `$21`, which the code always refuses.
- The floor is set to `$5112[type]` XOR 3, so the entry layer is
  `$5112[type]` = `1,2,1,1,1,1,2,1,1,1,1,1,1` for types 0-12.
- Slot 1 can only be entered when the floor is 3.
- A door outside any placement goes to `$772C`: map transitions (for
  x >= `$400` it calls `$7C1E(3)`). Not implemented in `tol`.

Stairs change the floor by one and the layer follows (`floor XOR 3`).
`tol --buildings` lists all 44 placements with their doors.

### Objects, NPCs and monsters

- 72 object slots: x `$113D4`, y `$11464`, building `$1138C`, layer
  `$11344`, active `$112B4`; the count is the word at `$44D6`. They are
  all zero in the file (BSS) and filled at run time.
- `$12F8` spawns random monsters near the view, using the random number
  generator at `$2D34`, when `$11264 == $2E` (outdoors).
- `$1123A` holds the game clock as ASCII `HHMM`, compared at `$4DB2`.
- Where the fixed NPCs (townspeople, shopkeepers) are placed at the
  start is not found yet. `SAVEGAME.DAT` (5,782 bytes, in the WHDLoad
  folder) looks like a dump of the game state and probably contains
  them.

## Timing, walking and animated tiles [code]

**Main loop.** One pass of `$56EC` waits for the next 50 Hz frame and
then redraws the 176x96 window (`$6E3E`), which takes about 1.2 frames
by itself, so the world moves once every 2-3 frames. `tol` runs the
world (monsters, people, missiles, tile animation, the day clock) once
every 3 ticks (`game::UPDATE_TICKS`).

**Walking (`$6184`, once a pass via `$5C30`).** The joystick table
`$126E` maps to up, down, left, right or none; diagonals count as the
vertical direction. Each pass moves the player 4 pixels (the fine
scroll `$7F7E` changes by 16 where 32 is a tile; `$7F72` by 4 where 8
is a tile), so about 67 pixels a second. On a change of direction
the first pass only turns the sprite (`$6450`), and a reversal walks
on for a few steps with the old facing (`$53A2`). There is **no
acceleration**: full speed from the first step. A footstep sound
plays every other step (effect `$12`, `$6338`; see
[sound.md](sound.md)). The magic boots (`$1122E`) run the routine
twice a pass, so double speed, also with no ramp.

**In `tol`:** the player moves 4/3 pixel per tick (milli-pixel
accumulator, `game::WALK_PACE`), twice that with the boots. The NES
version starts slowly and picks up momentum; the Remastered setting
**Walk ramp** (`walk_ramp`, default on, off in Classic) does the
same without the boots: half speed on the first step, full speed
after 0.8 s, back to half when the player stops or attacks. The turn
delay and the reversal back-step are not copied (they read as lag on
a modern pad).

The player sprite is drawn at the body centre pixel (`y + 12` for the
feet), not at the tile row; snapping it to the 8-pixel row made walking
up and down judder against the smoothly scrolling camera.

**Animated tiles (`$90A6`, every pass from `$1760`).** A counter
`$915E` steps by 2 modulo 16: 8 frames. For each of the 32 tiles
160-191 of bank A, frame `f` copies the source tile given by byte
`f*32 + k` of a table (low 7 bits = source tile of 32 bytes; bit 7 =
upside down). Both tables live in `ALLDATA.CRN` after the map header:
the start-up code (`$5B0`) hands out `header + $139C + $190` (the
frame table) and `+ $100` more (the source tiles). These are the
water and surf, the brazier and camp fires, and the torches and
stars. `tol-amiga::maps::tile_animation` finds the routine and the
pointers by their code and reads the tables at run time.

**Pictures.** The `AMERICAN.GRA` and `AMER_END.DAT` headers hold Atari
ST palettes (3 bits a gun, every nibble 0-7); they are expanded like
the game palette (`c → 2c+1`), so `$777` is white, not grey.

## Music (`M_TUNE1-3`) [code]

The three `M_TUNE` files are ByteKiller-packed blobs, each holding one or
more 15-instrument **Ultimate SoundTracker** modules followed by their
samples. They are not loaded by `AM-GAME`: only the two loader programs
play music.

| File | Played by | Songs | Where |
|---|---|---|---|
| `M_TUNE1` | `AM-START` | 1 | the title / credits attract (`$2E4`) |
| `M_TUNE2` | `AM-START` | 8 | one per story page; page 7's keeps playing over the hero choice |
| `M_TUNE3` | `AM-END` | 2 | the ending: the first over pictures 0-3, the second over the last picture |

So the Amiga has **no in-game music**: the game itself only plays the
`g14a6` effects ([sound.md](sound.md)).

The intro, in `AM-START`:

1. The title attract (state table `$240`) with the `M_TUNE1` song.
2. On fire, the story (table `$288`): for each page 0-7 the voices are
   stopped, `AMERICAN.GRA` picture n is shown (`$B26`), story song n is
   started and a key is awaited (`$954`).
3. `$80A`: the hero choice on picture 7. Two sprites highlight a hero;
   joystick left/right (`$966`, `$9A2`) moves them 48 pixels and sets
   `$C4C` (0 Knight, 1 Valkyrie, 2 Barbarian); fire chooses. The
   replayer is stopped (`$8EC` clears `$1FA0`, the volumes are zeroed).
4. The hero's page, picture 8, 9 or 10 (`$AC0`, `$AE2`, `$B04`), until a
   key; then `AM-GAME` runs with the hero in `$84`.

The pictures (320x200) contain their text.

### The replayer

`AM-START` `$2304` (init) / `$238C` (play) is a classic SoundTracker
player (`AM-END` has the same code; init at `$93C`). The level 3
(copper) interrupt `$F4A` calls the play routine every 50 Hz frame while
`$1FA0` is set. A song is started by
`lea LIST,a0; move.l VAR,a1; move.l a1,a5; add.l #MODULE,a1` then the
init: LIST holds the 15 sample offsets (relative to the loaded `M_TUNE`
file), MODULE is the module's offset in it.

- Module: 20-byte title; 15 instruments of 30 bytes (22-byte name, then
  length in words, volume, repeat start in bytes, repeat length in
  words); the song length at `$1D6`; 128 positions at `$1D8`; patterns
  of 64 rows × 4 channels × 4 bytes from `$258`.
- Note: 12-bit period, instrument (upper nibbles), effect, parameter.
- Speed: 6 ticks per row; the speed byte (`$2397`) is self-modified by
  effect F.
- A row with a period: DMA off, sample pointer, length and period set,
  DMA back on after a short wait; then Paula's latch takes the repeat
  part (pointer + repeat, replen), or a 2-byte silent loop when replen is
  1. With an instrument the volume is set.
- Effects on the other ticks (only when the parameter is not 0):
  0/3/4/5 arpeggio (base, +high nibble, +low nibble semitones through
  the period table at `$295A`, 856-113); 1/6/7/8 slide up (to 113);
  2/9/A/B slide down (to 856); D volume slide; E a continuous volume
  slide; C set volume; F set speed.
- The init clears the first long word of every sample (Paula's silence
  for one-shot samples).
- Copy protection: `$22FA` XORs the instruction at `$2694` (the row
  step); the intended step is one row (16 bytes) per row.

`tol-amiga::music` finds the period table and every init call by their
code, validates each module in the `M_TUNE` files and replays it the
same way, with a Paula model (four channels with the latch, nearest
sample, 3,546,895 / period Hz). Nothing from the files is copied into
the repository.

## NES vs Amiga: sizes and mapping

What is known about how the two versions relate:

| | NES | Amiga |
| --- | --- | --- |
| Screen | 256x240 | 320x200 (play area inside the `TOL.PIC` frame) |
| Colours | 4 per palette (2bpp) | 16 (4 planes) |
| Top-down map tiles | 16x16 metatiles = 4 NES 8x8 tiles in column order (TL, BL, TR, BR); see [rom-notes.md](rom-notes.md) | **8x8 tiles** (32 bytes, 4 planes), in two banks in `ALLDATA.CRN` |
| Map building blocks | one metatile | 4x4 Amiga tiles = 32x32 pixels (the blocks used by the map pieces) |
| Outdoor world | NES world map | 2048x2048 Amiga tiles (5-level tree) |
| Characters | 8x16 / 16x16 NES sprites | 32x32 sprite cells (4 colour planes + mask) |

So the Amiga top-down tiles are **half** the size of an NES metatile in
each direction: one NES 16x16 metatile covers 2x2 Amiga 8x8 tiles. An
Amiga 32x32 character cell covers the area of four NES 16x16 metatiles.

For the remake this means:

- (Historical: the remake now uses the Amiga world only.) The NES map
  data and logic were the source of the world. For drawing
  with Amiga art, each NES metatile needs a matching group of 2x2 Amiga
  8x8 tiles (or one Amiga 4x4-tile block, which has the same 32-pixel
  size as an NES metatile on screen if the NES is drawn at 2x).
- The NES and Amiga maps are **not** the same data in a different
  format as far as we know: the Amiga has its own outdoor world tree and
  its own building/dungeon pieces. A tile-by-tile mapping between the two
  versions (which Amiga tile replaces which NES metatile) has not been
  made yet.
- The 16x16 tiles in `ZDATA.PRG` are wall pieces for the first-person
  view, not top-down map tiles.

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
- `maps`: 8x8 top-down map tiles (both banks), 8x8 font, map pieces and
  their layers, 4x4-tile blocks, the outdoor world tree, and the tile
  attributes (`Attr`, outside and inside tables).
- `program`: tables read from `AM-GAME` by signature: building
  placements, entry layers and lock items.
- `assets`: decodes the known graphics into a list of pictures, sprite
  cells, wall tiles, map tiles, rendered map pieces, an outdoor world
  overview and font glyphs, plus a per-file compression report.

`tolview --amiga [DISK.adf | FOLDER]` browses these graphics (pages:
files, pictures, sprites, wall tiles, maps + font; `--page`, `--picture`
(also selects the item on the maps page), `--mask-off`, `--info`,
`--screenshot`).

Unit tests use only synthetic data: a ByteKiller encoder output made
from random/text data, and an OFS image built in the test (including a
damaged entry and a file with extension blocks).

## Open questions / next steps

1. Doors outside placements (`$772C`, map transitions such as
   dungeons), the fixed NPC placement (`SAVEGAME.DAT`?), and header
   entry 14 bytes 64-255.
2. Decode the tables at `ALLDATA.CRN` `0x16080`-`0x16848` (location /
   hotspot tables?) and the rest of the extra 32x32 cells.
3. Confirm the role of planes 0 and 4 in ZDATA tiles and the palette for
   each ZDATA section.
4. Confirm the sprite palette used in gameplay (the `AM-GAME` `$C1E`
   palette is used for now).
5. ~~Music (`M_TUNE*`) format.~~ Decoded: SoundTracker modules played by
   `AM-START` / `AM-END` (see [Music](#music-m_tune1-3) below and
   [sound.md](sound.md#music)). The samples, `g14a6`, are decoded too.
