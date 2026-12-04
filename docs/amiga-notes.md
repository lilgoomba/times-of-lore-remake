# Amiga notes: Times of Lore (1988)

The user also supplied the Amiga version of *Times of Lore*. It is a
**reference for a future optional enhanced-graphics mode**. The NES (USA)
release stays the base for gameplay, maps and content. Nothing from the
Amiga package is in this repository.

## What the package is

It is **not a disk image (no ADF)**. It is a **WHDLoad hard-disk install**
(WHDLoad slave version 1.2, 16 Oct 2010, by C-Fou!), a folder of files
taken from the original floppy and installed for hard disk. From its
`ReadMe`: version 1.1 (2005) changed it to "use files instead of disk
image". The game files carry 1988 dates.

- Archive: zip, 630,602 bytes, CRC32 `BF77B8FE`, SHA-1
  `5cafd6d6c0598cf074e0827d02f7609b49c15823`

## Inventory

| File | Bytes | CRC32 | SHA-1 | What it seems to be |
| --- | ---: | --- | --- | --- |
| `TimesOfLore.info` | 900 | `2D8420B0` | `f206545e54d41e03520fd72de3e336cc3f06b067` | Workbench drawer icon |
| `TimesOfLore/TimesOfLore.Slave` | 5,248 | `FD440C7E` | `14d0954ae6a3c98464e86fcde5856dccb44fe9f1` | WHDLoad slave (Amiga hunk executable) |
| `TimesOfLore/TimesOfLore.info` | 9,615 | `E7CDCEEA` | `48c69eccd34c532fae46f65d5d41197ba23a9d1d` | Workbench icon for the slave |
| `TimesOfLore/ReadMe` | 2,930 | `64C26520` | `159487522cacb9870b50f6e33fabb23fea095f1d` | WHDLoad install readme |
| `TimesOfLore/Manual` | 20,437 | `668F83C9` | `e7168bd6c9cf6df0f1bdaffad6b82d06e573871b` | manual (ASCII text) |
| `TimesOfLore/Solution` | 5,217 | `B7694A0D` | `da0eaad90944d5782086b4f8a0186570cbd1bffd` | walkthrough (ASCII text) |
| `TimesOfLore/Map` | 110,002 | `82F4BE09` | `cbae782a5a374cd8bab135e96545f15b1f5e1703` | IFF ILBM picture, 640x400, 4 planes, ByteRun1 (added by the WHDLoad install) |
| `TimesOfLore/*.info` (4 more) | 2,002 each | | | Workbench icons for Manual, Map, ReadMe, Solution |
| `TimesOfLore/data/load` | 3,088 | `BBF9D659` | `287bda11124170c7b4db7cee5dbaaf22037fb047` | loader (Amiga hunk executable) |
| `TimesOfLore/data/AM-START` | 7,204 | `1A161CFD` | `1c8ccce3a5c7f2db3e45bd41a60a2725fb4d5790` | intro program? |
| `TimesOfLore/data/AM-GAME` | 47,700 | `59C7B81A` | `0fcb9e7c0a8e75531a134d09e6c57f0df2c0a88d` | main game program? |
| `TimesOfLore/data/AM-END` | 2,908 | `97428B41` | `edca2961881f19bac2c25c7d3db1fc90c61b95a6` | ending program? |
| `TimesOfLore/data/SAVEGAME.DAT` | 5,782 | `ABDB6721` | `81bb0e110450d91bc671bea9059df302cc05d6b0` | save game (low entropy) |
| `TimesOfLore/data/tol_data/AMERICAN.GRA` | 118,942 | `85E8E290` | `d8ec79c0b313eca443cb14c63a7042f2bd54a6ee` | graphics (largest data file) |
| `TimesOfLore/data/tol_data/AMER_END.DAT` | 57,834 | `F3768B2B` | `dfc6832200ca95ba28d540a49411718210ab1e11` | ending graphics? |
| `TimesOfLore/data/tol_data/ALLDATA.CRN` | 57,984 | `0F34E1B2` | `b419cbfc79f64f2e6bddf145f40b7ff93df5eb25` | game data? |
| `TimesOfLore/data/tol_data/ZDATA.PRG` | 61,528 | `AE26EA8E` | `aeae358172c9845c811a6ea67ecd627485e5e530` | data or code? |
| `TimesOfLore/data/tol_data/TOL.PIC` | 12,292 | `1A4D3610` | `cc022e81e0a53d327b32ab2f61f67fbaedd7c9c5` | title picture? |
| `TimesOfLore/data/tol_data/CHARACT0.ST` | 3,584 | `0CD858C6` | `69f33153c94bc04dd05cbceb7a97ca179a530c43` | character-class graphics? (Knight) |
| `TimesOfLore/data/tol_data/CHARACT1.ST` | 3,360 | `4D7A7328` | `3983c52f32f19dc4824b93abc0c38dde0370049b` | character-class graphics? (Valkyrie) |
| `TimesOfLore/data/tol_data/CHARACT2.ST` | 3,576 | `10670C03` | `5a2b1aaf5e1f8cbd24d2c5946128a8aeb60672ed` | character-class graphics? (Barbarian) |
| `TimesOfLore/data/tol_data/g14a6` | 14,328 | `D3F93FC5` | `a3c2adbf9c13a1fbff062b9fb8d9d678bed42f35` | unknown |
| `TimesOfLore/data/tol_data/M_TUNE1` | 57,580 | `EFE35263` | `be183d07dc7b8da952b4d5a82b266a02d219079b` | music |
| `TimesOfLore/data/tol_data/M_TUNE2` | 78,616 | `629314E4` | `1a63236431b96e014ebe4e45dc2345a91854e924` | music |
| `TimesOfLore/data/tol_data/M_TUNE3` | 22,648 | `4880FC53` | `44082abc2771ef6cf5e568a36defb13057791946` | music |

("What it seems to be" is a guess from the names.)


## Format observations

- `Map` is a standard IFF ILBM image and can be opened by any ILBM viewer.
- The game data files (`AMERICAN.GRA`, `AMER_END.DAT`, `TOL.PIC`,
  `CHARACT*.ST`, `ALLDATA.CRN`, `ZDATA.PRG`, `AM-*`) have high entropy
  (about 7.0-7.5 bits/byte) and no known packer signature (no RNC, PP20,
  IMP!, XPK). They are probably compressed with Origin's own scheme. The
  PC version of Times of Lore is reported to use LZW like Ultima VI, but
  that has not been checked for these Amiga files.
- `AMERICAN.GRA` starts with the big-endian word `0030` (= 48) followed by
  4-byte values `0002156C 000244A0 000273FC ...`, which look like offsets
  of 48 chunks, but they are larger than the file, so they may be offsets
  in a decompressed stream or something else. `AMER_END.DAT` starts with
  `0018` (= 24) in the same pattern.
- The three `M_TUNE*` files share the same first bytes (`BF B7 7B 87 ...`).

## How the graphics might be extracted later

1. Disassemble the Amiga hunk executables (`load`, `AM-START`, `AM-GAME`)
   to find the file loader and decompressor, and identify the compression.
2. Re-implement that decompressor (clean-room) and decompress
   `AMERICAN.GRA`, `TOL.PIC`, `CHARACT*.ST`, `AMER_END.DAT`.
3. Work out the Amiga planar layout (bitplanes, likely 5 planes / 32
   colours for the game screen) and the palette (Amiga 12-bit RGB), tile
   sizes and sprite sizes.
4. Match Amiga tiles to NES tiles/metatiles so the enhanced mode can
   replace NES graphics while the NES data drives the game.

The Amiga files stay with the user; the remake would load them at runtime
from a folder such as `~/.local/share/times-of-lore-remake/amiga/`.
