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
- [x] **Remastered layer, part 1** (NES QoL, see
  [docs/nes-qol.md](docs/nes-qol.md#implementation-status)): settings file
  and menu, Remastered / Classic presets, pause and command menus (pause in
  menus), save anywhere (8 slots, quick save) plus the inn save, fast
  travel between visited towns, corner assist, full / wide / classic view,
  NES button layout and rebindable keys, difficulty rules defined
- [x] **NES music** (`tol-nes-music`): the NES soundtrack from the
  player's own ROM, played by the NES sound driver on an embedded 6502 +
  2A03 APU; overworld and town music in `tol`, music on/off and volume
  settings ([docs/nes-music.md](docs/nes-music.md))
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
  damage ([docs/combat.md](docs/combat.md))
  - [x] Decode the Amiga rules: spawner, kinds and hit points per
    character, score ramp, chase AI, melee reach, missile, health and
    candle, regeneration, death, score table, drops
  - [x] Monsters outdoors (spawn, chase, bump, die with remains), melee,
    the monster missile, health candle + HP, death and restart from the
    last save, score; Classic and Remastered rules
  - [ ] Monsters in dungeons (which interiors are dungeons: `$111F2`/`$111F4`)
  - [ ] Food and hunger, dropped items, thrown dagger/axe (need items)
  - [ ] NPC objects (the 72 placed characters, guards and crimes, the
    temple skeletons' respawn `$12EC`)
  - [ ] Sound effects (hit `0x13`, death `1`), item graphics for missiles
- [ ] **6. Quests**: quest flags, items, the main story through to the
  ending
- [ ] **7. Remastered layer, part 2**: the NES QoL items that wait on
  the systems above (all have their setting already):
  - [ ] 5 dagger returns, 7 axe never sticks: needs combat (step 5)
  - [ ] 6 boots stay on after sleeping: needs items and inns (steps 4-5)
  - [x] 8 townsfolk hard to hit by accident: the daytime townsfolk need a
    second strike (placed NPCs still to come)
  - [ ] 10 walk-over pickup: needs items
  - [x] 12 fewer/weaker monsters, no missiles; 13 no score ramp
  - [ ] 14 gentler traps: needs dungeons and traps
  - [ ] Lodging with the real innkeepers (gold, health), inns of every
    town; the green scroll as an item that opens fast travel
  - [ ] 4 music: separate work (the settings hook exists)
  - [ ] Gamepad remapping, filters
