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
  - AppImage main program (the game only; tolview is a developer tool)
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
- [x] **Amiga music** (`tol-amiga::music`): `M_TUNE1-3` from the
  player's own files, played by a Rust port of the Amiga's SoundTracker
  replayer on four Paula channels: title, story pages, ending (the Amiga
  has no in-game music); music on/off and volume settings
  ([docs/sound.md](docs/sound.md#music)). The NES soundtrack
  (`tol-nes-music`, which needed the NES ROM) was removed: the game needs
  only the Amiga files.
- [x] **Amiga intro on New game**: the story pages, the hero choice and
  the hero's page from `AMERICAN.GRA`, then the Amiga's start upstairs in
  the Eralan inn (`$5A34`) at 6 o'clock
- [x] **Combat** ([docs/combat.md](docs/combat.md)): the Amiga spawner,
  score ramp, chase AI, melee reach, monster missile, health candle,
  death and restart, score; Classic and Remastered rules
- [x] **Items** ([docs/items.md](docs/items.md)): the 48 item slots, names
  and icons read from the player's files; Take / Drop / Use / Give /
  Inventory / Examine, gold and food, the 10-item pack, monster drops,
  potions, scrolls (the green scroll's travel), the ring, boots (double
  speed), the thrown dagger and magic axe, keys and locked doors; saves
  keep everything (older saves still load)
- [x] **People and dialogue** ([docs/npcs.md](docs/npcs.md)): the placed
  people with their names and sprites, slow wandering, Talk with the
  game's own conversation scripts (greeting, chitchat, yes/no questions,
  keywords and "ask about", actions), Give, shops (holy water, boots,
  magic axe), the innkeepers of all seven inns (lodging 10 gold, full
  health, inn save; provisions)
- [x] **Dungeons** ([docs/dungeons.md](docs/dungeons.md)): the 16 area
  teleports, the two dungeons (white key for the western one), stairs
  out, the tower top and the secret tunnel; dungeon monsters (level 4),
  the drain near the Lyche and the Grey Abbot, the NES dungeon song
- [x] **Remastered layer, part 2**: all 15 NES QoL items are in
  ([docs/nes-qol.md](docs/nes-qol.md#implementation-status))
- [x] **Story and quests** ([docs/quests.md](docs/quests.md)): the
  game's own plot routines run on a copy of its memory (68000
  interpreter); talk actions, gifts, story items, doors, the hourly spy
  check, hostile people and guards' capture; the quest state in saves
  (older saves still load); the victory pictures; the main quest plays
  start to finish
- [x] **Playtest fixes** (AppImage `4e1e64e`): animated water, fires and
  torches (`$90A6`); people animate by the Amiga's frame table and
  states (`$2D80`, `$3958`); a main menu (Continue, New game with the
  hero choice, Load, Settings, Quit) and "Quit to main menu"; the world
  runs at the Amiga's main-loop rate (one pass every 3 frames) and the
  player walks its 4 pixels a pass, with an NES-style walk ramp
  (Remastered) and double speed with the boots; no monsters spawn in
  towns (Remastered "Safe towns"); smooth up/down walking; full-brightness
  intro and ending pictures (ST palettes); menus above the conversation
  box; long messages wrap; an answered keyword is forgotten (`$A784`);
  hunger and rations (`$19D2`)
- [x] **World and dialogue polish**: the people's daily schedules, walks
  and wandering (`$1E56`, `$30FE`, `$36A4`); rumours by region
  (`$A8B6`); Examine with the game's item descriptions (`$B914`),
  people and surroundings; the inn's bed and the night's healing
  (`$AC6A`); the exact exit rule (`$111F6`)
- [x] *(legacy)* NES ROM parser, CHR decompressor, NES overworld decoder

## Next

- [ ] **1. Story, details**: check every side quest against the emulator
- [ ] **2. People**: guards and crimes against placed people (`$427E`,
  `$53BA`), the temple skeletons' respawn (`$12EC`)
- [x] **3. Items, details**: sound effects, the Amiga samples (`g14a6`)
  played as `$10ECE` does ([docs/sound.md](docs/sound.md))
- [ ] **4. Interiors**: doors outside placements (`$772C`)
- [ ] **5. Screen layout**: the Amiga screen frame (`TOL.PIC`), status /
  icon bar, message window
- [x] **Controller support** ([docs/controller.md](docs/controller.md)):
  every screen with a controller alone, rebinding in the game, hotplug
  (last used pad drives, auto-pause when unplugged), the community
  controller database in the AppImage, stick dead zone, rumble, button
  prompts per pad family
- [x] **Map screen** ([docs/map.md](docs/map.md)): M or the controller's Back button opens a map
  drawn from the player's tiles, with the player, place labels, zoom and
  pan, the current quest's location and a one-line objective, inside
  views of buildings and dungeons, and an optional explored-only reveal
  saved with the game
- [ ] **6. Remastered extras**: filters

## Future ideas

- [x] **Anti-aliasing / smooth upscale filter**: optional `off` (nearest),
  `sharp` (sharp-bilinear) and `smooth` (bilinear) scaling in Settings and
  `settings.ini`
- [x] **Optional 2x expanded view area**: `2x` (640x400) and `wide2x`
  (768x432) views with clean interior clipping, 2x-aware monster
  spawn/despawn bounds, and desktop-friendly initial window sizing
- [x] **Improved health candle art**: 3D-shaded wax with melted drips and
  subsurface glow, antique brass saucer, animated layered flame with warm
  halo, and low-health / extinguished smoke states
