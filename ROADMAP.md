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
- [x] **Day and night**: outdoor day/night lighting by the Amiga day
  clock, the time of day on the status bar, and "Wait until night" /
  "Wait until day"
- [x] **Main menu polish**: the Amiga opening art on the main menu, and
  a footsteps sound toggle
- [x] **Playtest audit fixes**: stair landings clear of walls in every
  building, the 3-layer building exit compass, the Ganestor Castle
  basement lever, the game clock kept across saves from either Amiga
  version, and place names that fit the 320px status bar
- [x] **People: guards and crimes** ([docs/npcs.md](docs/npcs.md#attacking-people)):
  striking a placed person is a crime (`$427E`): the person turns
  hostile and fights back, the prison guards arrest the criminal
  (`$53BA`) and throw them into the dungeon, and people made hostile go
  back to their place and mood once they are off screen (`$348E`); the
  temple skeletons (slots 61-63) come back while the player is in the
  Temple of Angor (`$12EC`, `$1AB6`)
- [x] **Optional Amiga screen frame** (`TOL.PIC`, from the player's own
  files): Classic view inside the original stone frame, with the health
  candle on its holder, the status line and messages on the parchment,
  and the icon bar; on by default in Classic, `amiga_frame = on | off`
  in `[video]`, Settings and `--set`; falls back to the plain Classic
  border if `TOL.PIC` is missing, and other views are unchanged
- [x] **Amiga frame icon bar**: with the TOL.PIC frame on, the command menu uses the eight original icons along the bottom (Talk, Examine, Inventory, Take, Drop, Give, Use, game options), highlights the selected icon and names it on the parchment; Wait until night/day moves to the pause menu there. Other views keep the text menu
- [x] *(legacy)* NES ROM parser, CHR decompressor, NES overworld decoder

## Next

- [x] **1. Story, details**: the side quests (the woodsman's dagger, the bootmaker, the axe seller, Prior Kane's holy water, the ring and the green scroll) are checked end to end against the 68000 plot interpreter
- [x] **3. Items, details**: sound effects, the Amiga samples (`g14a6`)
  played as `$10ECE` does ([docs/sound.md](docs/sound.md))
- [x] **4. Interiors**: doors outside placements (`$772C`): the eastern door leads to its dungeon, the western door needs the White Key, with the Amiga's own messages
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
- [x] **6. Remastered extras**: CRT / scanline filters (`crt = off | scanlines | crt` in `[video]`, Settings and `--set`)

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
- [x] **Nighttime torch and fireplace glow**: warm radial light pools
  around torches, fireplaces and town lamps at dusk and night
- [x] **Quest journal and clue log**: a pause-menu journal that records
  active objectives, NPC clues and unasked keywords
- [x] **GitHub release `v0.1.0-alpha.3`**: a tagged release with release
  notes and the updated AppImage
- [x] **Original missile item sprites**: monster missiles use the Amiga item icons decoded at runtime
- [x] **Authentic hit star and death timing**: the hit star replaces the creature, with the Amiga frame timings
- [x] **Authentic death screen**: after "You collapse, dead." the game waits for Load game instead of restarting
- [x] **Saved NPC schedule positions**: saves keep each person's exact schedule spot; older saves still catch up
- [x] **Version matches the release tag**: `--version` reports the release version (now `0.1.0-beta.2`)
- [x] **Mouse support**: hover and click the Classic icon bar, menus, lists and the world map
- [x] **Conversation log**: a scrollable pause-menu log of past dialogue, saved with the game
- [x] **Portable Windows build**: a Windows x86-64 ZIP built like the
  Ultima engines' portable builds (SDL2 linked in, `portable.txt` keeps
  `settings.ini` and `saves\` beside `tol.exe`, controller mappings
  included, no game data), built and smoke-tested by CI
- [x] **Beta `v0.1.0-beta.1`**: version, README and roadmap updated for the
  beta; release with the Linux AppImage and the Windows portable ZIP
