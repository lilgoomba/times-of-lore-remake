# Roadmap

NES (USA) is the base for gameplay, maps and content. Each step builds on
the previous one and is checked against the original running in an emulator.

- [x] **Milestone 1: ROM loading and tile viewer**
  - iNES / NES 2.0 parser, ROM verification by CRC32 / SHA-1
  - CHR tile-block decompressor (CHR-RAM; compressed tiles in PRG banks 1, 3, 4)
  - Palette table (16 sets)
  - `tolview` SDL2 viewer, PNG screenshots, Linux AppImage, CI

- [ ] **1. Asset extraction**
  - Work out which sheet the game loads for each area, and when
  - Sprite graphics (characters, monsters, items) and their animation frames
  - Palettes per area / scene; map metatile definitions (16x16 = 4 tiles)

- [ ] **2. Map and data decoding**
  - Overworld map storage (bank 2 looks like map data) and compression
  - Town / dungeon maps, location table, collision flags
  - Text: dialogue, messages, item and NPC names (ending text is plain ASCII)

- [ ] **3. Overworld rendering**
  - Draw the map from metatiles with the right palettes
  - Smooth scrolling as on the NES, status / icon bar, message window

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

- [ ] **Amiga enhanced graphics (optional, bring your own files)**
  - Use the Amiga (1988) release's graphics as an optional higher-colour
    mode; the NES data still drives gameplay
  - Needs the Amiga file formats decoded first (see
    [docs/amiga-notes.md](docs/amiga-notes.md)); no Amiga data in the repo
