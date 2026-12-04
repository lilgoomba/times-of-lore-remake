# Roadmap

**Direction (since 2026-12-04):** the remake is built on the **Amiga
version** (1988) for everything: graphics, world, maps, characters, game
data and logic. From the NES version only the **quality-of-life
improvements** are taken; the candidates are listed in
[docs/nes-qol.md](docs/nes-qol.md) and will be picked one by one. The NES
tooling from the first direction (`tol-rom`, `tolview` NES mode) stays as
legacy reference and is not used by the game.

Each step is checked against the Amiga original running in an emulator.

## Done

- [x] **Amiga file access and graphics** (`tol-amiga`)
  - Read-only AmigaDOS OFS reader for the user's ADF; folder / WHDLoad
    install support
  - ByteKiller decompressor (all compressed Amiga data files)
  - Pictures, 32x32 sprite cells, 16x16 wall tiles (`ZDATA.PRG`), 8x8 map
    tiles, building/dungeon map pieces, the outdoor world (5-level
    tree), 8x8 font
  - `tolview --amiga` browser for these graphics
- [x] **`tol` overworld prototype**
  - Amiga outdoor world, smooth scrolling, player-centred camera,
    integer scaling
  - 8-direction movement, keyboard and gamepad, Amiga player sprites with
    walk cycles
  - Collision from the Amiga tile attribute table
  - AppImage main program (tolview ships beside it)
- [x] *(legacy)* NES ROM parser, CHR decompressor, NES overworld decoder

## Next

- [ ] **1. Amiga game data**
  - Building and dungeon entrances; how interiors link to the overworld
  - NPC and monster placement, objects and items
  - Text: dialogue, messages, item and NPC names (`AMERICAN.GRA`)
  - Layers 1 and 2 of the map pieces; the second 256-byte tile table
- [ ] **2. Interiors**: entering and leaving buildings and dungeons,
  rendering the map pieces with the second tile bank
- [ ] **3. Screen layout**: the Amiga screen frame (`TOL.PIC`), status /
  icon bar, message window
- [ ] **4. NPCs and dialogue**: placement, movement, conversation,
  shops, inns
- [ ] **5. Combat**: real-time combat, weapons, magic items, monsters,
  damage
- [ ] **6. Quests**: quest flags, items, the main story through to the
  ending
- [ ] **7. Modern features and NES quality-of-life** (picked from
  [docs/nes-qol.md](docs/nes-qol.md))
  - Save anywhere, multiple slots, quick save/load
  - Remappable keyboard and gamepad controls
  - Fullscreen, filters
  - Widescreen view
