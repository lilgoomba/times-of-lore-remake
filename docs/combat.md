# Combat in the Amiga version

This file covers what `tol` takes from the Amiga program `AM-GAME` for
monsters, melee, missiles, health, death and score. Addresses are code
addresses in the decompressed `AM-GAME` (file offset − `0x1C`; the
WHDLoad build is shifted, so `tol` never relies on fixed addresses).
"Tick" means one 50 Hz frame.

Each value is tagged:

- **[code]**: read from the 68000 code or its tables.
- **[guess]**: not decoded yet; `tol` uses a stand-in.

`tol` reads none of these tables at run time. They are small rule
constants (thresholds, counts, score points), written into
`crates/tol/src/combat.rs` with their addresses. No graphics or data
from the game files are in the repository.

## Frame schedule

In this document a **tick** is one pass of the main loop (`$56EC`),
not one 50 Hz video frame. Each pass waits for the next frame
(`$BC6` polls the flag `$896` that the copper interrupt sets every
frame), then redraws the 176x96 map window column by column with
`movep` (`$6E3E`, about 1830 cycles a line, so about 1.2 frames on
its own) before the sprites, the panel and the logic. A pass
therefore takes 2-3 frames; `tol` uses 3 (`game::UPDATE_TICKS`,
16.7 passes per second), which matches how slowly the original
scrolls. Before checkpoint "playtest fixes", `tol` ran one pass per
50 Hz tick, so monsters, missiles and the clock ran about 3 times
too fast.

`$16BA` runs every pass. It increments the counter `$27EC` and then
does the following **[code]**:

- **`counter & 3 == 0`:** timers (`$2610`), NPC objects and scripts.
- **`counter & 3 == 1`**, when no menu is open (`$538A == 0`): the
  monster spawner `$4ABE`, then the monster update `$478E`. Monsters
  therefore think and move once every 4 ticks.
- **`counter & 0x3F == 0`:** health and food (`$19D2`), once every 64
  ticks.
- **Every tick:** the missile (`$17B0` → `$1852`) and the player's
  thrown weapon (`$5CAE`, twice per tick with `$1122E`).

## Random numbers

`$2D34` computes `d3 = d3 * 0x649 + 0x29` on 16 bits **[code]**. The
state is the word at `$2D4A`, and the start value on disk is `0xF5A8`
**[code]**. Comparisons on the result are sometimes signed, which
matters for the drop chance.

## Player health (the candle)

- **Start and cap [code]:** health is the word `$12498`. It starts at
  99 (`$5670`) and is capped at 99.
- **Death threshold [code]:** the player is dead when health is 15 or
  less (`$5888`).
- **The candle [code]:** it burns down by
  `(99 − health) * 100 / 157` lines out of 65 (`$8B92`), so it is
  about 53 lines shorter at 15 health. The flame sprite follows the
  top of the candle. `tol` draws a candle of that height in the
  status bar; the shape is drawn by `tol`, not copied from the game.
- **Regeneration [code]:** every 64 ticks, health goes up by 2 if the
  joystick reads "no direction" (`$126E` table value 9) and no menu
  is open (`$19FA`). Standing still heals; the fire button does not
  matter.
- **Food [code]:** every 64 ticks the food counter `$1A6E` (0x50 at
  the start) drops by 1, which drives the hunger messages and
  auto-eating rations. `tol` does the same (the counter is saved;
  older saves start a fresh one). Walking from the start, the first
  ration goes after about 80 s, then one every 4.6 minutes.
  - When the counter is negative (starving), health drops by 2.
  - Below `0x3C`: "You're hungry." Below `0x20`: "You're starving."
  - With rations (`$11242 > 0`): "Taking some rations…", one fewer
    portion, and the counter goes up by `0x48`.
- **Damage taken [code]:**
  - A monster bumps the player (`$49E8`): −3.
  - The missile hits the player (`$405A`): −3.
  - An NPC object strikes the player (`$365C`): −2.
  - Tile ids `0x34` and `0x36` deal −3 (`$B3D8`).
- **Hit feedback [code]:** after a hit, `$53C8 = 2` replaces the
  player sprite with the star cell (ALLDATA cell 94) for 2 ticks, and
  sound `0x13` plays.

## The player's attack

`$5F42` handles the fire button. The button must be released between
attacks (`$53AA` state), so each press gives at most one attack
**[code]**.

1. **Find a target [code]:** `$B3EE` builds the 5×5 occupant grid
   around the player's centre tile, shifted one tile in the facing
   direction. It then reads six cells, the two rows beyond the body
   on the facing side:

   | Facing | Tiles checked |
   | --- | --- |
   | up | rows `cy−3` and `cy−2`, columns `cx−1..cx+1` |
   | down | rows `cy+2` and `cy+3` |
   | left | columns `cx−2` and `cx−3` |
   | right | columns `cx+1` and `cx+2` |

   The right-facing case comes from an Amiga bug: the code compares
   with 4 twice, so the grid is never shifted for "right" and its reach
   is one tile shorter. The first cell holding an occupant id of 0x10
   or more is the target.
2. **Strike [code]:** if there is a target, the player swings (pose
   `$BCBC`) and the target takes **1 hit point** (`$4032` → `$4076`
   for monsters, `$427E` for NPC objects). There is no randomness and
   no knockback.
3. **Throw [code]:** with no target, a held magic axe (item `0xE`) or
   dagger (item 6) is thrown instead. The thrown weapon flies 11
   tiles, 1 tile per tick:
   - the dagger drops where it stops;
   - the axe flies back;
   - the axe sticks if it hits a tree (attribute 1).

   This is not in `tol` yet (no inventory). Remastered items 5 and 7
   wait for it.
4. **Plain swing [code]:** with no target and nothing to throw, the
   player just swings.

**Monster hit flash [code]:** a struck monster gets `$12478 = 2`
and is drawn as the star cell for two passes. The counter is lowered
each time the monster list is built for drawing (`$25EC`-`$25F2`),
once per pass.

**Hit star drawn in place of the creature [code]:** on the Amiga (ADF
and WHDLoad alike) the drawing code puts the star cell `$5E` *in place
of* the creature: `$2440` for a person whose `$11734` is set, `$25F6`
for a monster whose `$12478` is set. So a creature that takes several
hits vanishes for a moment on every hit and comes back. `tol` does the
same, for monsters and for placed people. The person's counter
(`$11734`) is lowered the same way when the people are drawn
(`$243C`), so it also lasts two passes.

## Monsters

There are up to 8 monsters (ids `0x10 + i`). Their arrays are:

| Address | Field |
| --- | --- |
| `$12408` | x (−1 = free slot) |
| `$12418` | y |
| `$12428` | type |
| `$12438` | direction |
| `$12448` | hit points |
| `$12458` | busy/frozen flag (set with a 100–163 tick timer at `$444A`; trigger not traced) |
| `$12468` | timer |
| `$12478` | hit flash |
| `$12488` | animation frame |

`$12406` is the count. A monster's body is 3×3 tiles, and x, y is its
top-left tile.

**Directions [code]:** 0 = down, 1 = up, 2 = left, 3 = right. A sprite
is `base[type][dir] + frame` (`$2DA0`, 4 words per type; frame count
`$2D80`). Sprite numbers are ALLDATA cell numbers.

### What spawns

The kind tables are at `$4D6A` (type) and `$4D84` (HP index). The HP
comes from the table that `$BCB8` points at, which depends on the
character: character 0 `$166F9`, 1 `$16700`, 2 `$16707` **[code]**.
Scores are from the table at `$418E` (values of 16 or more are tens).

| Kind | Type | Sprite cells | HP (char 0/1/2) | Score | Notes |
| --- | --- | --- | --- | --- | --- |
| 0, 1, 5 | 18 | 70–77 | 1/2/1 | 4 | brown beast; throws |
| 2, 3 | 19 | 78–85 | 2/3/2 | 3 | |
| 4, 7 | 20 | 86–93 | 2/3/2 | 4 | skeleton; throws daggers; never drops |
| 6, 8 | 4 | 28–31 | 4/4/3 | 4 | wraith; never drops |
| 9, 10 | 5 | 32–33 | 2/2/2 | 3 | slime; dies when it bumps you |
| 11 | 11 | 53–60 | 4/4/3 | 2 | only in region 13 |
| 12 | 9 | 37–44 | 3/3/2 | 0 | townsperson (daytime, town regions) |

The monster names in this table are **[guess]**es read off the sprites.
The game's name list (`$D2D0`) has Orc, Skeleton, Wraith, Slime, Black
Asp, Giant and others, but its mapping to types is not traced yet.

### The score ramp

The spawn level comes from `$4DB2`, called every main-loop pass
**[code]**:

- **Outdoors:** the level depends on the 4-digit ASCII score at
  `$1123A`. Below 50 it is 0, below 200 it is 1, below 900 it is 2,
  below 2000 it is 3, and otherwise 4.
- **Not outdoors:** the level is 4.

`$4DEC(level)` then sets these values from the tables at `$4E12`,
`$4E18` and `$4E1E`:

| Level | Spawn chance ≤ | Cooldown base | Max monsters | Kinds allowed (`rand&7 <`) |
| --- | --- | --- | --- | --- |
| 0 | 88 | 72 | 2 | 4 |
| 1 | 120 | 56 | 2 | 5 |
| 2 | 152 | 40 | 3 | 6 |
| 3 | 168 | 24 | 4 | 7 |
| 4 | 200 | 8 | 4 | 8 |

So the ramp is **score-based**, as the ports' reviews say. More points
bring more, faster and nastier spawns: skeletons, wraiths and slimes
appear from level 1 to 4.

### Spawner `$4ABE` (every 4 ticks) [code]

There is no town rule as such: outdoors, the player and the monsters
use the same table, and the flag `$111F4` (step 3) is set only by
the tower-top teleport (area type `$FE`). Towns are safe only by the
region numbers: in region 0 (Eralan), by day about 87% of the tries
make a townsperson and very few a monster, but at night step 4.1
sends 48 of 256 tries down the normal path, so monsters come into the
towns at night and then stay, chasing the player. The Remastered
setting **Safe towns** (`safe_towns`, default on, off in Classic)
keeps them out: inside a town's area (`travel::town_at`) only kind 12
(townsfolk) may spawn. Monsters already chasing the player can still
follow them in.

The view origin is the player's centre tile − (11, 6).

1. **Despawn:** a monster whose top-left corner is outside x in
   [vx−8 (≥0), vx+32] or y in [vy−8 (≥0), vy+22] is removed.
2. **Limits:** if count == max, stop. If the cooldown `$4EC6` ≥ 0,
   subtract 5 and stop.
3. **Never spawn** when `$111F4 ≠ 0`.
4. **Outdoors:** look up the region in the 8×8 table `$4E42`,
   indexed by `(vy >> 8) * 8 + (vx >> 8)`; −1 counts as region 15.
   1. `r = (rand & 0xFF) − night`, where night is `0x30` from 13:00 to
      2:59 game time and 0 otherwise. If `r < 0`, take the normal
      path.
   2. `r = max(r − 10, 0)`. If `r < min[region]` (`$4E82`), take the
      normal path. If `r > max[region]` (`$4EA2`), stop.
   3. At night, stop. Otherwise spawn kind 12 (a townsperson).
5. **Normal path:**
   1. `r = rand & 0xFF`. If `r > chance`, stop. Outdoors, if
      `r > health`, also stop, so a wounded player meets fewer
      monsters.
   2. The kind is `rand & 7`, repeated until it is below
      `level + 4`. Not outdoors, the kind becomes `(k & 3) + 7`. In
      region 13, a kind with `(k & 3) == 0` becomes kind 11.
6. **Placement:**
   1. `side = rand & 3`, `dx = rand(0..28) − 2` and
      `dy = rand(0..16) − 2` (re-rolled `rand & 31`).
   2. Side 0 forces `dy = −2` (top edge), 1 forces `dy = 14`, 2 forces
      `dx = −2`, and 3 forces `dx = 26`.
   3. The centre is (vx + dx + 1, vy + dy + 1). It must be open and
      unoccupied, or the try fails; the cooldown is not reset, so the
      spawner tries again 4 ticks later.
   4. On success: direction = side and HP from the table. The cooldown
      becomes `(rand & 7) + base`.

The region table (`-` = none, 15) and the min/max tables:

```
y\x  0  1  2  3  4  5  6  7
0    -  - 10  -  6 15  -  -
1    -  -  9  -  -  -  - 13
2    -  -  0  8  -  1  -  -
3    -  -  2  -  3  4 14  -
4   11  -  7  -  -  -  -  -
5    -  -  - 12  -  -  -  5
region: 0   1   2   3  4   5  6  7   8   9   10  11  12  13  14  15
min:    1 112 160 160 64  21 32 48 128 192 208 208 176 255 208 208
max:  224  16   0  32 32 224 64 96   0   0   0   0   0   0   0   0
```

Regions 0, 5, 7 and the like are the towns, where daytime brings
townsfolk.

`$12EC` separately brings the three temple skeletons back (NPC
objects 61–63). `tol` does this while the player is in the temple.

### Monster update `$478E` (every 4 ticks) [code]

A monster acts if its slot is used, the busy flag is clear and its HP
is not 0. `dx` and `dy` are its centre minus the player's centre.

1. **Townsfolk wander:** type 9 wanders while there is no crime
   (`$487A`). It keeps its direction until blocked, then picks a new
   random one.
2. **Throwers:** types 18 and 20, and type 9 after a crime, first try
   to throw (`$4A04`). They throw when no missile is in flight and
   `(rand & 0x7FFF) ≥ 0x7400` (9.4 %). The missile starts 2 tiles out
   from the centre on the facing side, and the monster does not move
   that update.
3. **Chase (`$4920`):**
   1. If `dy > 0`, face up. If the player is on the leading edge,
      bump; if the three leading tiles are free, step up; otherwise
      try down.
   2. If `dy < 0` (or after a blocked up move), face down: bump,
      step, or else go to the horizontal case.
   3. If `dx > 0`, face left: bump, step, or else try right. If
      `dx < 0`, face right: bump or step. If `dx == 0`, stand.

   A step is 1 tile, so monsters move at 2 px per pass (about
   33 px a second). `tol` eases each step over the 12 frames until
   the next one. A bump hits
   the player for −3 health. A slime (type 5) is removed after it
   bumps.
4. **Animation:** the frame counter goes up each update and wraps at
   `$2D80[type]`.

### Missile `$1852` (every tick) [code]

There is one missile in the whole game (`$11D00` x, `$11D02` y,
`$11D04` dir, `$11D06` steps, `$11D08` thrower type). Monsters and
NPC objects (`$33F0`, types 9–11, 12.5 %) share it.

- **Flight:** it moves 1 tile per tick for at most 12 tiles.
- **What it hits:** the first thing it meets ends it.
  - The player takes −3.
  - A monster loses 1 HP.
  - An NPC object takes no damage (`$11D0A`).
  - A wall stops it.
- **Sprite:** it is drawn as an item. Type 18 throws items
  `0x23`/`0x29`/`0x25`/`0x2A` (by direction); others throw `0x26`.
  `tol` draws the same item icons, decoded at run time from
  `ALLDATA.CRN` (`missile_icon`). The small blade it drew before is
  kept only as a fallback if the icons cannot be read.

### Monster death `$40D8` [code]

- **Score:** the score goes up by the type's points (`$4172` adds
  them to the ASCII digits).

**No score in `tol` [tol]:** the score is not shown anywhere: the
status bar shows `HP` and `G` only, and a kill no longer prints "Your
score is ... points." Internally the points are still counted, because
in Classic they set the outdoor spawn level (the score ramp above),
and saves still keep the value so a loaded Classic game keeps its
level. Saves from before, with a `score` line, load as before.
- **Body:**
  - A slime vanishes at once.
  - Other monsters become type 16 (cells 65–68: remains, then a
    gravestone), animated over 4 frames, after which the slot is
    freed. The remains counter (`$12488`) advances every 4th pass
    (`$1A70`, run when `$27EC & 3 == 0`), and the slot is freed when
    it would pass 3, so the remains show for 16 passes (4 per frame).
    `tol` uses the same timing.
- **Sound:** sound 1 plays.
- **Drops:** if the signed random word is above 10000 (about 35 %) and
  the type is not 4 or 20, an item from the table at `$41CC`
  (`[23,24,41,42,44,44,0,23,2,24,4,41,5,42,43,44]`, indexed by
  `(rand & 0x1F) >> 1`) is placed at the monster's x+1, y+1 with
  "Something was dropped." This happens only outdoors and only if
  that item type is still free. `tol` shows the message but has no
  items yet.
- **Crime:** hitting a townsperson (type 9) records a crime at the
  current coarse map square (`$1287F`/`$12881`). Townsfolk then chase
  and throw. The crime is forgotten once the view leaves that square's
  row and column (`$1776`).

## Player death [code]

- **Collapse:** when health is 15 or less, "You collapse, dead."
  plays, the game stops (`$538A = 1`), and the player sprite becomes
  cell 65 and steps to 68 (the gravestone) every 8 ticks (`$58F4`).
- **After that [code]:** the game does not restart by itself. It runs
  a death loop (`$5918`-`$5996`) that waits one video frame per pass
  (`$BC6`). The player sprite goes from cell 65 to the gravestone 68,
  one step every 8 frames (`$6D14`). The hand pointer is put on the
  game options icon (`$536C = 7`, `$5944`), and while health is 15 the
  pointer cannot be moved to another icon (`$5B88`). Choosing game
  options offers "score", "load game" and "pause game" (`$DBAB`).
  Only a successful "load game" ends the loop: the load routine sets
  `$53BC = 1` (`$AA8E`). Then the palette is swapped back (`$6C2E`),
  the player sprite is restored and play goes on from the loaded game
  (`$5998`-`$59AC`). With no save, or a failed read ("Disk Read Write
  Error!"), the gravestone stays.
- **In `tol` [tol]:** after 32 ticks (the gravestone) the death
  choices open: Score, Load game (the newest save allowed by the
  rules, the inn save in Classic) and Pause game, which closes the box
  and leaves the gravestone; a menu key opens the choices again.
  Remastered adds Main menu. Nothing restarts on its own.
- **Guard capture:** being arrested (`$53BA`) prints "You are thrown
  into the dungeon to rot." and sets health to 15, which also kills
  the player. `tol` does this for the prison guards.

## Day clock (for night) [code]

- **Ticks:** `$11247` counts 10 ticks. `$11246` wraps every 256 of
  those. Every 4 wraps, the hour `$11244` (0–15) goes up.
- **Length:** one hour is 10 240 ticks (204.8 s), so a day is about
  55 minutes.
- **Night:** it is night when the hour is below 3 or above 12.
- **Start hour [guess]:** the start hour is not traced; `tol` starts
  at hour 4.

## How `tol` differs from the Amiga, and what is left

- **Random numbers [guess]:** the Amiga draws random numbers in many
  places each frame. Monster decisions use only the low bits, and those
  repeat every 256 draws, so `tol` adds 1–4 extra draws per tick (chosen
  by the high bits) as a stand-in for the NPC objects and scripts it
  does not run yet. Without that, the spawner can loop on the same
  failed placements.
- **Blocking:** monster bodies block the player, as occupants do in the
  game's grid.
- **Where monsters appear:** only outdoors for now. Monsters in
  dungeons and interiors need `$111F2`/`$111F4` (which places count as
  dungeons) decoded.
- **Not built yet:** food, item drops, the thrown dagger and axe, NPC
  objects and guards, and sound effects.
- **The missile sprite** is the Amiga's item icon (arrows or rock).

## Remastered differences (NES QoL items 8, 12 and 13)

| Rule | Classic | Remastered |
| --- | --- | --- |
| Spawn chance | as above | × 0.6 (`spawn_rate`) |
| Damage to the player | 3 / 2 | × 0.75 (`monster_damage`) |
| Monster missiles | yes | none (`enemy_missiles`) |
| Spawn level outdoors | score ramp | always level 0 (`score_ramp`) |
| Townsfolk | one press hits | the first press only warns, and a second press within 2 s hits (`protect_townspeople`) |
| Right-facing reach | one tile short (Amiga bug) | same reach as other directions |
