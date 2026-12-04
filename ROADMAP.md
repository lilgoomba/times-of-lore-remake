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
  - Collision by the Amiga's own rule (3-tile leading edge, attribute
    dispatch), decoded from `AM-GAME`
  - AppImage main program (tolview ships beside it)
- [x] **Buildings**: the 44 building placements read from `AM-GAME`;
  roofs outdoors, entering through doors (with locks), interior layers
  with the second tile bank and interior attributes, stairs between
  floors
- [x] *(legacy)* NES ROM parser, CHR decompressor, NES overworld decoder

## Next

- [ ] **1. Amiga game data**
  - Map transitions (doors outside building placements: dungeons etc.)
  - Fixed NPC placement (probably in the `SAVEGAME.DAT` state), objects
    and items
  - Text: dialogue, messages, item and NPC names (`AMERICAN.GRA`)
- [ ] **2. Interiors**: the exact exit rule (attribute 5 timer),
  dungeons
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
