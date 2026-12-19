# Items in the Amiga version

This file covers what `tol` takes from `AM-GAME` and `ALLDATA.CRN` for
items: the item types, where items start, what the player carries, gold
and food, the commands Take / Drop / Use / Give, the thrown dagger and
axe, keys and locks, and lodging. Addresses are code addresses in the
decompressed `AM-GAME` (file offset − `0x1C`). The WHDLoad build is
shifted, so `tol-amiga` finds every table by matching the code that uses
it (`crates/tol-amiga/src/objects.rs`).

Tags:

- **[code]**: read from the 68000 code or its tables.
- **[guess]**: not decoded; `tol` uses a stand-in.
- **[tol]**: a remake decision.

No item names, texts, positions or icons are in the repository. `tol`
reads them from the player's own files at run time.

## Item table

There are **48 item slots** **[code]**, stored as six word arrays:

| Array | Meaning |
| --- | --- |
| `$11B58` | type |
| `$11A98` | x tile (−1 = not on the map) |
| `$11AF8` | y tile |
| `$11C78` | floor (3 = outdoors / roof view) |
| `$11C18` | building slot (−1 = outdoors; drawn in any view) |
| `$11BB8` | owner |

Owner values **[code]**:

| Owner | Meaning |
| --- | --- |
| `−1` | on the map, or in flight |
| `0–71` | carried by the person in that object slot |
| `$7F` | spare pool, used for gold, food and monster drops |
| `$80` | carried by the player |
| `$81` | dropped by a monster |

The starting state is the table at `$2E98` **[code]**. Each entry has
six words in the order of the arrays above; the table ends at a negative
word. The init routine is at `$1588`, and `tol` finds it by
`lea TABLE,a6; tst.w (a6); bmi`.

The 32 entries hold:

- items lying in buildings and outdoors, for example a dagger in a
  house, a scroll, two tablets of the story, the chime outdoors;
- items carried by people, for example the magic axe and the boots are
  each held by the person who sells them, and the keys, the holy water
  and the ring each have an owner;
- pool slots: potions, scrolls, gold and food.

## Types

The names come from the pointer table at `$B864` (43 longs) **[code]**.
`tol` finds it by `lea NAMES,a0; add.w d4,d4; add.w d4,d4;
move.l (a0,d4.w),d0`. The types are:

| Types | Item |
| --- | --- |
| 0–2 | green, brown, white potion |
| 3–5 | green, brown, white scroll |
| 6–13 | dagger (8 rotation frames for the throw) |
| 14–21 | magic axe (8 rotation frames) |
| 22 | boots |
| 23 | bag of gold |
| 24 | food |
| 25 | holy water |
| 26 | white key |
| 27 | green key |
| 28 | ring |
| 29–34 | story items (a tablet, the medallion, the sphere, a confession, the chime, a note) |
| 35, 37, 41, 42 | arrows (monster missile sprites by direction) |
| 36 | story item |
| 38 | rock (monster missile) |
| 39 | urn |
| 40 | key |

A carried dagger or axe is one item. `tol` stores the base type (6 or
14) once the item is taken **[tol]**.

## Icons

The icons are at `ALLDATA.CRN + $16080`: 50 icons of 8x8 pixels, 40
bytes each (`$538`: `addi.l #$16080,d0`, kept in `$1266`) **[code]**.

- Each row is 5 bytes: a mask byte, then planes 0–3.
- A pixel is drawn when its mask bit is 0 or its colour is not 0.
- The colours are the game palette (`$C1E`).
- The draw routine is `$1178`.
- Up to 16 icons are visible at once, from the list `$D1E`/`$D3E`/`$D5E`.
- An item with building −1 shows in every view. Otherwise its building
  and floor must match the view.

The ALLDATA sprite cells end at `$16080`, where the icons begin.

## Carrying

- **The pack** **[code]:** `$11248` is the list of carried types and
  `$11260` the count. The player can carry at most **10 items** (Take
  refuses with "too much"). The routines are `$AF56` (add),
  `$AF88`/`$AF8C` (remove) and `$B318` (has item).
- **Gold** **[code]:** `$11240`. A bag of gold gives 4 + (random & 7)
  coins, and the bag goes back to the pool. The preset game state gives
  the starting gold. `tol` reads it at run time with `move.w GOLD,d0;
  sub.w PRICE,d0; bmi` (`$AEB0`).
- **Food** **[code]:** `$11242`, a count of portions. Taking food adds
  1, and the food item goes back to the pool. Hunger (`$19D2`, every 64
  ticks) eats a portion when the hunger counter runs low.
  **Hunger is not in `tol` yet.**

## Commands

### Take (`$A3E0`) [code]

- **Reach:** the item's centre must be within ±31 px of the player's
  centre (`$B532`), in the same building and floor.
- **Axe:** a magic axe on the ground is skipped while one is carried.
- **Sound:** taking some story items plays sound `$1A` (**not in `tol`**).
- **Walk-over pickup:** with `quick_pickup` (NES QoL item 10), walking
  within 10 px of an item takes it **[tol]**. Classic needs the Take
  command, as on the Amiga.

### Drop and Give (`$A2D8`, `$A0E2`) [code]

- **Drop:** the item lands at the player's feet, in the current building
  and floor.
- **Give:** the item goes to the chosen person (its owner becomes their
  slot).
- **Boots:** dropping or giving away the boots also takes them off
  (`$1122E` = 0).

### Use (`$9C70`–`$9F96`) [code]

| Item | Effect |
| --- | --- |
| Green potion | Health set to 99. The potion is used up. |
| White potion | Health + 24..39, capped at 99. The potion is used up. |
| Brown potion | Dashes up to 125 tiles in the facing direction until blocked. Charges at `$11232`. |
| Green scroll | The travel menu over the six towns (`$DB7B`). Charges at `$11230`. `tol` opens its travel page with every town available. |
| Brown scroll | Every monster dies (`$40D8` each), and hostile people with them. The scroll is used up. `tol` kills the monsters only. |
| White scroll | Monsters freeze (`$4446`, `$12458`) for 100–163 updates. The scroll is used up. |
| Boots | Worn: `$1122E` = 1, and the player routine runs twice a frame (`$5792`, `$5C70`). |
| Ring | `$11268` = 1, `$1126A` = 100: monsters wander instead of chasing for 100 updates. The ring is used up. |
| Holy water | Destroys the Lyche (object `$34`) if present. |
| Sphere | Destroys the Grey Abbot (object `$36`) if present. |
| Chime | Unbars the barred door (`$1120A` = `$FF`). |

The Examine descriptions are messages at `$E30F`–`$E5FB`.
`tol` does not show them yet. Its Examine lists the items and people
nearby **[tol]**.

### Thrown dagger and magic axe (`$5F42`, `$5CAE`) [code]

When the attack finds no target, a carried axe or dagger is thrown. It
flies 11 tiles at 1 tile per update (`tol`: every other tick), and a
monster it reaches takes 1 hit point.

- **Dagger:**
  - Classic: it lands where it stops.
  - `dagger_returns` (QoL item 5): it comes back to the pack **[tol]**.
- **Axe:**
  - It flies back to the player.
  - Classic: it sticks where it meets a tree or wall (attribute 1).
  - `axe_never_sticks` (QoL item 7): it always comes back.

## Doors and keys (`$7718`) [code]

- **Buildings:** a building door uses the lock table `$111FE[piece]`.
  - A lock value is an item type that must be carried. It is not used up.
  - Lock `$21` (the chime's type) opens only once the chime has rung.
- **Doors outside any building:** these are the dungeon entrances.
  - From `x ≥ 1024` the door goes to area 3.
  - Further west the white key is needed. The door then goes to area 2.
  - See [dungeons.md](dungeons.md).

## The start of a new game (`$5A34`) [code]

After the hero is chosen (`$5664`): health 99, floor 3 then `$5A34`
sets floor 2 (upstairs), building 0 (the Eralan inn), the leaving
count 2000 with the way in "left" (`$111F8 = 4`), and the view
(578, 553), so the player's centre tile is **(589, 559)**; the
direction `$53A0` is 0 (up). The clock is cleared and run a quarter
hour at a time, with the schedules, until hour 6 (`$56EC`).
`tol_amiga::lore::Start` finds the code and reads these values;
`Game::place_at_start` uses them for New game, a restart with no save
and a start without `--pos`.

## Lodging (`$AC6A`) [code]

- **Cost:** 10 gold. Buying provisions (`$AC42`) also costs 10 gold and
  gives one food portion.
- **The night:** the player is moved to the inn's bed, which is chosen
  by the innkeeper's slot.
  - The tables are `$AD9E` (innkeeper slots), `$ADA6`/`$ADB4` (bed
    positions). The view is set to (bed x - 17, bed y - 5), so the
    player's centre tile is (x - 6, y + 1), on floor 2 (`$11262`), shown
    lying down (`$D02 = $22`), with the message at `$DC41`.
  - The minutes are cleared, then a quarter hour at a time (`$143C`):
    health + 2 (to 99), the schedules catch up (`$266E`, `$1E56` with
    `$53A4` set), until hour 5.
  - The player then steps out: view x - 4, y + 2 (`$AD74`). The leaving
    count is set to 2000 (`$111F6`), so only an attribute-5 tile starts
    the way out.
- **In `tol`:** the same (`Game::sleep_in`), then the game is saved to
  the inn slot. Without a bed for the inn (no innkeeper in the table),
  lodging restores full health where the player stands.
- **Boots:** lodging does **not** take the boots off on the Amiga.
  `$1122E` is part of the saved state `$111F0`–`$12886` and is only
  cleared by Drop and Give.
  - The remake's Classic rules (`boots_stay_on = off`) take them off for
    the night, as the NES QoL list describes.
  - This is a deliberate difference from the Amiga code **[tol]**.

## Descriptions (`$B914`) [code]

Examine on an item in the pack (`$9FBC`, item command 1 of the table at
`$9BB6`) prints the string at `$B914 + 4 × type` (one line per type; the
potions, scrolls, daggers and axes share one each). The tablet (type
`$1D`) is the exception (`$9F98`): one line until bit 3 of `$11238` is
set (it has spoken), then another. `tol_amiga::lore` reads the table; `tol` uses it for
items in the pack and in reach on the ground.

## Monster drops (`$41DC`) [code]

A killed monster sometimes drops an item (the roll is in
[combat.md](combat.md)):

- only outdoors;
- an item type from the drop table, if a spare pool item of that type
  is free, placed at the monster's tile + (1, 1), floor 3, building
  −1, owner `$81`.

The table is indexed by `(rand & 0x1F) >> 1`:

| Build | Table (16 entries) |
| --- | --- |
| ADF (`$41CC`) | 23, 24, 41, 42, 44, 44, 0, 23, 2, 24, 4, 41, 5, 42, **43**, 44 |
| WHDLoad (`$420C`) | 0, 24, 23, 44, 1, 24, 23, 44, 2, 23, 24, 44, 4, 24, 23, 5 |

The pool holds green and white potions, brown and white scrolls,
bags of gold, food, and one spare slot of **type 43**. Type 43 is past
the 43 names (types 0–42), and its icon (43) is a solid black square.
The arrows 41 and 42 and type 44 have no pool item, so those entries
drop nothing. So the ADF build can drop type 43, which shows as
"item 43" with no picture.

`tol` used to pick any spare pool item at random, so it could drop
type 43 in both builds (a bandit's "item 43"). It now reads the
table of the loaded build and follows it, except that a type without
a name never drops **[tol]**. Drops are bags of gold, food, the green
and white potions and the brown and white scrolls (WHDLoad: also the
brown potion once it is back in the pool). A save from before this
fix that holds item 43 in the pack or on the ground loses it on
loading; the slot goes back to the pool.
