# ROM notes: Times of Lore (NES, USA)

Findings from the *Times of Lore (USA)* ROM supplied by the user, from
reading the 6502 code and from decoding the data. Addresses are CPU
addresses in the 6502 memory map unless marked "file". No game data is
reproduced here.

## File and header

| | Value |
| --- | --- |
| File size | 131,088 bytes = 16-byte header + 131,072 bytes PRG-ROM |
| Header bytes | `4E 45 53 1A 08 00 21 08 00 00 00 07 00 00 00 00` |
| Format | NES 2.0 (byte 7 bits 2-3 = 2) |
| Mapper | 2 (UNROM), submapper 0 |
| PRG-ROM | 128 KiB = 8 x 16 KiB banks |
| CHR-ROM | none |
| CHR-RAM | 8 KiB (NES 2.0 byte 11 = `$07`: 64 << 7) |
| Mirroring | vertical |
| Battery | no |
| Whole file CRC32 / SHA-1 | `576346D1` / `47ff2f298a87baaed33719437fcf4be9ec8cbf82` |
| PRG-ROM CRC32 / SHA-1 | `0F86FEB4` / `31c77ef1b9a5e8a4df131f07f198a455f5af5fc5` |

The PRG CRC32 `0F86FEB4` matches the No-Intro entry "Times of Lore (USA)".
The cartridge board is NES-UNROM (NesCartDB: PCB NES-UNROM-09, 8 KB VRAM).

Vectors in the fixed bank: NMI `$C26B`, RESET `$C000`, IRQ/BRK `$C30B`.
Just before the vectors there is an ASCII signature `Times of Lore   ` at
CPU `$FFE0`, a bank-select table at `$FFD8` (`00 01 02 03 04 05 06 07`),
and a few unidentified bytes at `$FFF0-$FFF5`.

## Memory map (UNROM)

- `$8000-$BFFF`: switchable 16 KiB PRG bank (0-6).
- `$C000-$FFFF`: fixed last PRG bank (7), with engine code.
- Bank selection: the game writes the bank number to `$FFD8 + bank`. The
  table holds the same numbers, so UNROM bus conflicts do not change the
  value. The current bank is kept in zero page `$4C`.
- Helper routines at `$C311`/`$C337`/`$C340` save and restore the bank
  around calls into another bank.

## PRG bank overview (rough, from entropy and visual inspection)

| Bank | Contents (as far as identified) |
| --- | --- |
| 0 | code (about 9 KiB), rest `$FF` |
| 1 | palette table, graphics pointer tables, compressed tile blocks |
| 2 | overworld map tables `$8000-$A9FF` (see "Overworld map"), map and collision code from `$AA00`, ending / intro text in plain ASCII at PRG `$B5D0` |
| 3 | graphics pointer tables, compressed tile blocks |
| 4 | graphics pointer tables, compressed tile blocks |
| 5 | high-entropy data (compressed? music?), part `$FF` |
| 6 | code and data |
| 7 | fixed engine: reset, NMI, bank switching, PPU update buffer, CHR decompressor |

## CHR graphics: compressed tile blocks

Because the cartridge has CHR-RAM, tile patterns are stored compressed in
PRG-ROM and decompressed into CHR-RAM at runtime. The decompressor is at
`$E279` in the fixed bank. It decodes one **block of 64 bytes = four 8x8
tiles** into a RAM buffer at `$0380`, which is then queued to the PPU.

### Pointer tables

Each graphics bank (1, 3, 4) begins with pointers:

- `$8000`: bank 1 only, pointer to the palette table (`$8014`).
- `$8002`: pointer to a **first-level table** of 8 sheet pointers.

Each **sheet** has a table of up to 32 block pointers. A table ends where an
entry no longer points into `$8000-$BFFF` (for example `$FFFF`).

| PRG bank | Sheets | Blocks |
| --- | --- | --- |
| 3 | 8 (sets 1 and 2 have 12 blocks each, others 32) | 216 |
| 1 | 8 x 32 blocks | 256 |
| 4 | 6 x 32 blocks (sets 6 and 7 are `$FFFF`) | 192 |
| total | 22 sheets | 664 blocks = 2,656 tiles |

Which bank is used depends on the call arguments (routine `$E1E8`):

- start with bank 1;
- if `(BB & $C0) == 0`, use bank 3;
- if `B9` has bit 7 set, use bank 4.

The lookup (`$E250`) takes the first-level entry `B9 & 7` (two-byte
entries), then the block entry `BA`. The CHR destination address is
`BB << 6`, i.e. `BB` counts blocks of 64 bytes.

At boot (`$E179`) the game loads two sheets of 32 blocks:

- `B9=0, BA=0, BB=$20`: bank 3, set 0, into CHR `$0800-$0FFF`;
- `B9=0, BA=0, BB=$60`: bank 1, set 0, into CHR `$1800-$1FFF`.

Bank 1, set 0 holds the **font** (letters, digits, punctuation) and icons.

### Block compression format

Reconstructed from `$E279`:

1. The 64-byte output is first filled with the ramp `00 01 02 ... 3F`.
   Output bytes the stream never writes keep that value.
2. Read a control byte `C`.
   - `C == 0`: copy 48 literal bytes. (The code reaches this by a chain of
     `jsr`/fall-through into the 8-byte copy routine, six times.) The last
     16 output bytes keep the ramp.
   - otherwise each of the 8 bits of `C`, **MSB first**, describes an
     8-byte chunk:
     - `0`: 8 literal bytes;
     - `1`: a **mask byte** follows; its 8 bits, MSB first, one per output
       byte: `0` = literal byte, `1` = leave the byte as it is.

The "leave as is" case is how repeated or default bytes are saved. Streams
starting `FF FF FF ...` (control and masks all ones) decode to the plain
ramp, so they are probably unused slots.

### Tile arrangement

Within a block, the four tiles are stored in **column order** for a 16x16
metatile: top-left, bottom-left, top-right, bottom-right (like two 8x16
sprites side by side). `tolview` can show either plain CHR order (8x8
tiles, 16 per row) or these 16x16 blocks.

## Palettes

Bank 1, `$8014-$8113`: 16 palette sets of 16 bytes (4 background + 4 sprite
sub-palettes). The loader (`$E10F` background, `$E115` sprite) copies a set
into a RAM buffer that the NMI handler writes to `$3F00`. At boot the game
loads set 0 for the background and set 9 for sprites (`$E102`).

## PPU update buffer

The NMI handler processes a command buffer at `$0300` (routines around
`$DF63`). Each record is: command/length byte, PPU address low, PPU address
high, then data. Command ranges select literal copies, fills, copies with
PPU increment 32 (vertical) and a read-modify-write mode.

## Overworld map

The outdoor world (towns and the dungeon/interior screens included) is
one map of **1024 x 1024 tiles** (8192 x 8192 pixels, 512 x 512 metatiles
of 16 x 16 pixels). It is stored uncompressed in PRG bank 2 as a tree of
four lookup levels. The reader is at `$CD53` in the fixed bank; it takes
the tile position in `$19/$1A` (x) and `$1B/$1C` (y), i.e. the pixel
position divided by 8 (`$CA6E`), and keeps the intermediate pointers in
`$41-$49` so that the row/column walkers at `$CDDE` and `$CE12` can step
along a row or column cheaply.

| Level | CPU address | Size | Indexed by | Gives |
| --- | --- | --- | --- | --- |
| top map | `$8000-$83FF` | 32 x 32 bytes | `(y >> 5) * 32 + (x >> 5)` | super-block number S |
| super-blocks | `$8400-$93FF` | 256 x 16 | `S*16 + ((y>>3)&3)*4 + ((x>>3)&3)` | block number B |
| blocks | `$9400-$A3FF` | 256 x 16 | `B*16 + ((y>>1)&3)*4 + ((x>>1)&3)` | metatile number M |
| metatiles | `$A400-$A7FF` | 256 x 4 | `M*4 + (y&1)*2 + (x&1)` | CHR tile number |
| palettes | `$A800-$A8FF` | 256 | `M` | background sub-palette 0-3 (low 2 bits) |
| flags | `$A900-$A9FF` | 256 | `M` | bit 0 walkable, bit 1 see below |

(x, y in 8x8 tiles.) So a super-block covers 32 x 32 tiles (256 px, one
"page" of the 16-bit pixel position), a block 8 x 8 tiles (64 px) and a
metatile 2 x 2 tiles. Unlike the CHR blocks, metatile tiles are listed in
row order (TL, TR, BL, BR). The map uses 224 of the 256 metatiles.

The top map wraps (the code masks the coordinates). Besides the outdoor
land, the same map holds the interiors: the dark-red areas at the left
and right edges (towers, the dungeon levels, houses) are reached through
doors; presumably a door just moves the player to another place in this one map (not traced yet).

**Collision.** Bank 2 code at `$AA66-$AAB4` reads the metatiles under the
player's feet (from a small buffer at `$037B-$0380`), looks each up in the
flag table at `$A900` and tests bit 0 (`lda $A900,x / ror a`): set means
walkable. Metatile `$0F` (plain grass, the most common one) is skipped
by an explicit `cpx #$0F` and is always walkable. Bit 1 is set on open
ground *and* on water, clear on trees, walls and roofs: it is probably
"missiles and sight pass"; not confirmed.

**Doors and changing tiles.** Before a looked-up metatile is used, bank 6
`$82FD` checks it against 18 special metatiles (`$8371`); for those it
compares the map position with a list of 31 positions (`$83A7/$83C6`)
and, depending on a game-state bit (`$04DF`), replaces it with an
"open" (`$8395`) or "closed" (`$8383`) metatile. This is probably how doors,
gates and similar objects open. The movement code in the fixed bank at
`$C3F5` also tests the current metatile against `$B8, $41, $43, $F9, $C3`
(probably door/stairs triggers; not traced yet).

**Tile sheets per area.** Background pattern table is CHR `$1000`. Tiles
128-255 are always bank 1 set 0 (font and frame, loaded at boot into
`$1800`). Tiles 0-127 are streamed in by bank 6 `$8713` / `$86F2` one block
per frame when the camera moves to another area: bank 1 set 1 for the
open country, set 2 or 3 in three special areas. The areas are given by
a table of 41 super-block corners at bank 6 `$8796` (x, y pairs, rounded
camera position); set 2 is used if y < `$16`, set 3 otherwise. The
corners cover the north-west forest (super-blocks 6-9, 5-8; set 2), a red
crater-like site south of the centre (12-14, 19-21; set 2) and the desert
with its ruins (18-21, 22-25; set 3). Towns use the country sheet. Bank 6 `$8682`
similarly streams sprite sheets into CHR `$0000` from bank 3, chosen by
the high nibble of a 32 x 32 table at bank 6 `$9D68` (one byte per
super-block; probably also danger level / music).

The crate implements all of this in `tol_rom::world` (`NesWorld`,
`render_world`). The comparison with the Amiga world, and the rendering
approach the remake takes, are in [overworld.md](overworld.md).

## Open questions

- Which sheet is used for which characters and monsters (sprite sheets).
- Flag bit 1 of the metatile table; the low nibble of the area table at
  bank 6 `$9D68`.
- Where the NPCs, items and monsters of the overworld are placed.
- The meaning of the bytes at `$FFF0-$FFF5`.
