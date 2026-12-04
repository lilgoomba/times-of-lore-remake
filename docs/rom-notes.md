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
| 2 | data that looks like map tile indices (low entropy, repeating); ending / intro text in plain ASCII at PRG `$B5D0` |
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

## Open questions

- Which sheet is used for which area, characters and monsters (sprite
  sheets), and how metatiles map to tiles.
- Map storage (bank 2 and others) and its compression.
- The meaning of the bytes at `$FFF0-$FFF5`.
