# Roadmap

**Direction:** the remake uses the **graphics of the Amiga (1988)
version** as its primary look, and the **playstyle of the NES (USA)
version**, including the modern upgrades. The NES data stays the source
for gameplay, maps and logic. The NES tiles stay as a fallback and as a
reference for matching NES tiles to Amiga art. Each step is checked
against the originals running in emulators.

- [x] **Milestone 1: NES ROM loading and tile viewer**
  - iNES / NES 2.0 parser, ROM verification by CRC32 / SHA-1
  - CHR tile-block decompressor (CHR-RAM; compressed tiles in PRG banks 1, 3, 4)
  - Palette table (16 sets)
  - `tolview` SDL2 viewer, PNG screenshots, Linux AppImage, CI

- [x] **Amiga disk reading and graphics decoding** (`tol-amiga`)
  - Read-only AmigaDOS OFS reader for the user's ADF; folder / WHDLoad
    data folder support
  - ByteKiller decompressor (all compressed Amiga data files)
  - Pictures (320x200, word-interleaved 4 planes, palettes), 32x32
    sprite cells (mask + 4 colour planes), 16x16 wall tiles (`ZDATA.PRG`)
  - Top-down maps: 8x8 map tiles, map pieces, outdoor world, 8x8 font
  - `tolview --amiga` browser for these graphics (pages: files,
    pictures, sprites, wall tiles, maps + font)
  - See [docs/amiga-notes.md](docs/amiga-notes.md)

- [ ] **1. Asset extraction**
  - NES: which sheet the game loads for each area, and when; NES sprite
    graphics and animation frames; palettes per area
  - [x] Amiga: top-down map tiles found: 8x8 tiles (4 planes) in two
    banks in `ALLDATA.CRN` (`0x16A80`, `0x1CA80`), plus the map pieces
    (buildings / dungeons) and the outdoor world (2048x2048 tiles,
    5-level tree), and the 8x8 font
  - Amiga: confirm the ZDATA tile planes and palettes; work out the map
    piece layers
  - Build a mapping from NES metatiles (16x16) to Amiga 8x8 tiles
    (2x2 Amiga tiles per NES metatile)

- [ ] **2. Map and data decoding (NES)**
  - Overworld map storage (bank 2 looks like map data) and compression
  - Town / dungeon maps, location table, collision flags
  - Text: dialogue, messages, item and NPC names (ending text is plain ASCII)

- [ ] **3. Rendering with Amiga art**
  - Draw the NES map with Amiga tiles; Amiga screen frame (`TOL.PIC`),
    icons and text
  - Smooth scrolling, status / icon bar, message window
  - NES tiles as fallback when Amiga files are not supplied

- [ ] **4. Movement and collision**
  - Player movement, terrain passability, entrances to towns and dungeons
  - Day/night or time, hunger if present in the NES version

- [ ] **5. NPCs and dialogue**
  - NPC placement and schedules, keyword-based conversation
  - Shops, inns, passwords / save points

- [ ] **6. Combat**
  - Real-time combat, weapons, spells / scrolls, monsters, damage

- [ ] **7. Quests**
  - Quest flags, items, the main story through to the ending

- [ ] **8. Modern features**
  - Save anywhere, multiple slots, quick save/load
  - Remappable keyboard and gamepad controls
  - Integer scaling, fullscreen, filters
  - Message log, optional automap, text speed
  - Widescreen view
