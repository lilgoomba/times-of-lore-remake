# People and conversations in the Amiga version

This file covers the placed people (townsfolk, guards, innkeepers, the
people of the story), their names and sprites, and the conversation
scripts. It uses the same tags as [items.md](items.md). Everything is
read at run time by `crates/tol-amiga/src/objects.rs`. No names, texts
or positions are in the repository.

## Object slots [code]

There are 72 object slots. The main arrays are:

| Array | Meaning |
| --- | --- |
| `$113D4` | x tile (top-left of the 3x3 body) |
| `$11464` | y tile |
| `$112B4` | alive |
| `$11344` | floor |
| `$1138C` | building (−1 = outdoors) |
| `$116EC` | kind |
| `$11584` | sprite cell |
| `$1165C` | AI state |

The placement table is at `$286A`. Each entry is 9 words: slot, x, y,
class, floor, building, state, and two more words (`$114F4`, `$1153C`).
The table ends at slot `$7F`. The init routine is at `$1502`.

The class word (`$2036`) holds two fields:

- **bits 0–4: the kind.**
  - Kind 1 is the innkeeper: seven of them, one per inn (slots 6, 17,
    25, 27, 30, 41, 45, the same list as the lodging table `$AD9E`).
  - Kind 27 is the castle guards (they share one conversation record).
- **bits 5–6: the facing.**

Sprite cells come from the table `$2DA0`, which has 4 words per kind
(one base cell per facing). A kind with four different cells walks with
four frames per facing. The number of frames per kind is the byte
table `$2D80` (32 bytes, found through `$3958`: `move.b (a0,d0.w),d3;
lea $2D80(pc),a0; ...`); kind 1, the innkeeper, has 5. The sprite
drawn is the base cell (`$11584`) plus the frame (`$115CC`) **[code]**.

### Animation [code]

`$3082` handles 18 of the 72 people each main-loop pass (so each person
every 4 passes), and only those with `$11A04 == 0` and `$112B4 != 0`.
It dispatches on the state byte `$1165C`: 0 → `$30FE`, 1 (fighting)
→ `$339C`, 4 (walking) → `$36A4`, 3 and 5 → nothing, 2 and negative
→ skipped. States 0, 1 and 4 call `$3958`, which steps the frame and
wraps it at the kind's count.

The people table starts everyone in state 2 (standing) except a few in
3 or 4, and the only other writers are the fight code (state 1) and
the schedule command 7 (`$20E4`), which in this build only ever sets
4. So on the Amiga a standing person, the innkeepers included, shows
a single frame; people animate while they fight or walk their
schedule. `tol` does the same.

The innkeeper (kind 1) has five cells (17-21, the same for every
facing), so it was checked again for a special case: the drawing
routine (`$2364`) only adds the frame `$115CC` to the base cell, with
the dying (`$1177C`) and hit-flash (`$11734`) overrides; the only
writers of the frame are the people's start (`$148E`, cleared), the
schedule commands (`$1FA4`, `$2014`, `$2048`, cleared), the walk and
fight handlers (`$3274`, `$350E` through `$3958`) and turning hostile
(`$904E`). The start table (`$286A`, 9 words a person) gives every
innkeeper state 2, no schedule moves them, and there is no tile
animation behind the bars. **The Amiga never animates a standing
innkeeper**; the five cells are only seen if one fights.

Checked again in both builds (ADF and WHDLoad `AM-GAME`): the people
update (`$3082`) skips state 2 and negative states, and sends states 3
and 5 to `rts` (`$3682`); states 0, 1 and 4 are the only ones that reach
`$3958`. The frame `$115CC` is written only by the places listed above,
in the WHDLoad build as well (its frame array is `$1166A`). The WHDLoad
build adds one state writer, at `$33AA`, which sets state 4 (wander)
when a walker has no target, and its day reset (`$26C0`) only reads the
state. So both builds leave standing people on frame 0.

What the frames show (sprite cells, `$2DA0` base + frame):

| Kind | Cells | Frames | People | Frames show |
| --- | --- | --- | --- | --- |
| 1 innkeeper | 17-21, one base for all facings | 5 | 7 innkeepers, all standing | holding and wiping a mug: the mug and the arms move from frame to frame |
| 2 townsfolk | 22-24, one base | 3 | 3 standing | seen from above, arms and body shift |
| 3 townsfolk | 25-27, one base | 3 | 3 standing | seen from above, arms raised and lowered |
| 9, 10, 11, 19, 20, 25, 26, 29, 30 | one base per facing | 2 | walkers, wanderers, standing guards and others | the two walk steps of that facing |

Kinds with 1 frame (Regent, Warden, Archmage, Lyche, Grey Abbot,
prisoners, castle guards of kind 27, and others) have nothing to play.
Kinds 5 (2 frames), 16 (4), 18 (2), 22 (5: a candle flame) and 23 (6)
have several frames but no person in the start table uses them.

**Idle animations [tol]:** with `idle_animations = on` (the default in
Remastered and in `--classic`, section `[game]`), a standing person
(state 2) of kind 1, 2 or 3 plays its idle frames, one frame every 8
world updates (about half a second), each person starting at its own
point in the cycle. The kinds with two frames per facing are left
alone, since those frames are walk steps and would look like walking
on the spot. Walking, wandering and fighting people keep the Amiga's
frames.

### Schedules [code]

`$1E56` runs every 4 passes (`$16BA`, `counter & 3 == 0`) and calls
`$1E6E` for each slot with the hour `$11244 & 15` (a 16-hour day).

- **Pointers:** `$11D0C` (one long per slot, 0 = no schedule). At hour 0
  (`$266E`) they are copied again from the start table `$11E4C`, the
  targets `$1180C` are cleared to -1, and `$117C4`/`$120CC` are
  cleared. The WHDLoad build only resets people who are off screen and
  not walking.
- **Command bytes:** command in the high nibble, hour in the low nibble,
  then an argument byte (commands 3 and 4 add a word).
- **The loop (`$1E6E`):** only for people alive (`$112B4 != 0`) and,
  unless catching up, not walking (state 0 waits). A command for an
  hour gone by is skipped without running. A later hour waits. A
  command for this hour runs, and the loop goes on until a command
  starts a walk or command 6 (end) is reached.

| Command | Handler | Effect |
| --- | --- | --- |
| 0, 2, 5 | `rts` | nothing |
| 1, arg bit 7 clear | `$202E` | class = arg: kind (bits 0-4, `$116EC`), facing (bits 5-6 → `$116A4` = dir × 2), frame 0, state 2 (stand) |
| 1, arg bit 7 set | `$208E` | place `arg & $3F`: x `$39E2`, y `$3A28`, class `$399C & $3F`; then as above |
| 3, 4 | `$1F3C` | walk to the route point at `$3D72 + word` (8 bytes: x, y, floor at +5, building at +7): target set, state 0, frame 0, facing down. If a target is still set, the command waits. While catching up (`$1FCE`) the person is put there at once |
| 6 | | end; the pointer stays on it |
| 7 | `$20E4` | state = arg (only 4, wander, in this build) |

- **Walking (state 0, `$30FE`):** one tile per processing (every 4
  passes), rows first, then columns. The three tiles of the new edge
  must be equal and passable by the table at `$337C` (attributes 0, 2,
  5 and 8). After a step, the building is the placement holding the
  tile, on the route point's floor if it names a building, else the
  building's entry floor; outdoors floor 3. Blocked on screen
  (`$11614 >= 0`), the person waits; off screen they are put at the
  point. On arrival (`$3162`) the target is cleared, the state is 2, and
  the schedule runs on at once if the next command is for the same hour
  as the walk (so a route finishes even if the hour passes) or for the
  current hour.
- **Wandering (state 4, `$36A4`):** half-tile steps (4 pixels into
  `$114F4`/`$1153C`) in the facing direction while the edge ahead is all
  attribute 0 and the step count `$119BC` lasts. Otherwise a new count
  of 7-15 and one of the three other directions (tables at `$379E`,
  `$382E` and their siblings), up to 5 tries per processing.
- **Catching up (`$53A4`):** at the start of a game (`$56F8`) and for
  each quarter hour of a night at the inn (`$AD46`), the schedules run
  with walks done at once.
- 19 slots have schedules: 7, 8, 9, 11, 15, 19, 21, 22, 23, 28, 29, 34,
  38, 43, 44, 46, 47, 48 and 53.

`tol` runs all of this (`tol_amiga::schedules` reads the scripts, route
points and places; `crates/tol/src/npcs.rs` runs them). Differences:

- wanderers stay within 12 tiles of where they started wandering (the
  Amiga has no limit) **[tol]**;
- people walking or wandering are also blocked by the player's body;
- a loaded game from an older save starts the schedules over and
  catches up to its hour. Saves now keep each placed person's position,
  home, building and floor, kind, facing, AI state, schedule step,
  route target, wander count and sub-tile offset, plus the hour the
  schedules last ran for (`people` and `people_hour`), so loading puts
  everyone back exactly where they were, even mid-walk.

Names are in the pointer table `$B6E8`, one per object slot.

## Movement [code]

Standing people (state 2) stay put: the innkeepers behind their
counters, the townsfolk at their posts. People move only along their
schedules (above) or when they fight (`$339C`, see
[combat.md](combat.md)). People block the player.

## Talking [code]

**Reach** (`$B33C`): people whose centre is within 4 tiles of the
player's centre, in the same building and floor.

`$11F8C` holds 72 pointers, one per slot, to conversation records.
Records are shared: all guards of a castle use one. A record has five
words, offsets from the text base `$D2D0` (−1 = none):

| Field | Used by | Node |
| --- | --- | --- |
| 0 greeting | said when the player comes near (`$1C6C`, once) | text, keyword learned, action |
| 1 chitchat | "Start chitchat" | text, keyword learned, action |
| 2 question | `$1B54`: the person asks; "Reply yes/no" | text, keyword learned, keyword forgotten, yes node, no node; each reply is text, keyword learned, keyword forgotten, action |
| 3 topics | "Ask about" (`$A784`) | count − 1, then entries of text, keyword learned, keyword, action |
| 4 offer | a shop (`$1BFC`, "Buy …", `$AE96`) | text, keyword learned, label, price, item type, name |

**Keywords:** the player's known keywords are a list at `$12842`,
learned from the lines (`$B108`) and forgotten by questions (`$B0D8`).
"Ask about" offers the keywords this person has an answer for.

**Actions** (`$AFC8`):

| Action | Effect |
| --- | --- |
| 0 | The quest is accepted (`$11216`). |
| 2 | The player receives the confession (type `$20`). |
| 7 | The player receives the white key. |
| 8 | The bootmaker's question is removed, and the record's offer field now points to the boots offer. `tol` finds this offer through the code `move.w #-1,Q; move.w #NODE,O`. |
| 4, 5, 6, 9 | Story events (the guard capture, re-pointing the steward's lines). Not built yet. |

**Shops** (offer field, `$AE96`):

- the price is taken from the player's gold, and the item (its first
  slot, wherever it is) joins the pack;
- the shops found are the holy water (25 gold), the boots (77, unlocked
  by answering yes) and the magic axe (95).

**Innkeepers:** their menu adds "Ask for lodging" and "Buy provisions"
(10 gold each, see [items.md](items.md#lodging-ac6a-code)).

## Rumours [code]

"Ask" with keyword 0 (`$A762`) asks for the news. The player's
question is at `$DF60`, and `$A8B6` answers:

- `$4E2A` finds the region: the high bytes of the view's top-left
  (`$111FA`, `$111FC`, so 256-tile squares, 8 per row) index the
  table at `$4E42`, which gives a region number or -1;
- a random rumour number 0-7 is drawn. If its bit is set in the
  region's mask (`$A8F2`), the rumour is told: eight lines, offsets
  from the text base at `$A902` (the first at `$DD0D`), hinting at the
  places of the quest and the magic items;
- the innkeepers (`$AD9E`: slots 6, 30, 27, 45, 41, 17, 25) draw again
  until one hits, so they always have news. Anyone else gives one of
  the two "no news" replies (`$BB60`, `$A828`) on a miss. Outside any
  region, nobody has news.

`tol` adds "Ask for news" to the conversation menu of everyone with a
conversation record and of the innkeepers, and follows the same rules
(`tol_amiga::lore`).

## Examine [tol]

The Amiga's Examine (`$9FBC`) describes items in the pack (see
[items.md](items.md#descriptions-b914-code)). `tol` also lets the
player examine items in reach on the ground, the people nearby and the
surroundings:

- **people:** their name, what they are doing (walking their schedule,
  wandering, keeping the inn, fighting) and what they sell, from the
  people table and the conversation records;
- **surroundings:** the town (or "the wilds"), the time of day as the
  game announces it (`$26FE`: three messages, from hours 3, 7 and 13)
  and what lies about.

## The Lyche and the Grey Abbot [code]

While the nearby list is built (every 4 ticks, `$1C52` → `$B33C`), being
within reach of object `$34` (the Lyche) or `$36` (the Grey Abbot)
costs **3 health** (`$B3D8`, health is `$12498`). Holy water and the
sphere destroy them. `tol` applies the difficulty's trap multiplier to
this drain (see [dungeons.md](dungeons.md#traps)).

## Attacking people

- **Placed people:**
  - with `protect_townspeople` (QoL item 8) they are never struck: the
    swing is held back **[tol]**;
  - Classic: a swing at one strikes them down. A strike on a placed
    person (`$427E`) is a crime: the crime square is noted, the people
    in the view column turn angry, and the struck person turns hostile
    (`$8FB8`) and fights back. The prison guards (slots `$21`, `$23`,
    `$26`) arrest a criminal (`$53BA`) and throw them into the dungeon
    with 15 health. A person made hostile goes back to its saved place,
    state and kind once it is off screen (`$348E`).
  - The temple skeletons (slots 61-63) come back while the player is in
    the Temple of Angor (`$12EC`): a dead skeleton whose respawn count
    is 0 may be placed on a free spot of the view, and the respawn timer
    (`$1AB6`) brings it back with 4 hit points a few passes later.
- **Daytime townsfolk spawned as monsters:** these follow
  [combat.md](combat.md).

**Thrown weapons [code]:** on the Amiga a thrown dagger or axe checks
the occupant of each tile it reaches (`$5D4E` → `$6B96`), and the hit
(`$4032`) goes to a monster (ids `$10`–`$7F`, `$4076`) or to a placed
person (ids `$80` and up, `$427E`). `tol` used to check only monsters,
so a thrown dagger or axe flew through the orcs of the orc camp, the
chieftain, guards and other placed people. Now it stops on a placed
person and strikes them as a melee blow does: 1 hit point off (`$112B4`
is their hit points; the camp orcs and the chieftain have 5), the hit
star, and they turn hostile. With `protect_townspeople` on, a
townsperson who is not fighting is not hurt, as with a melee blow, but
the weapon still stops there. The axe then flies back; the dagger
returns (Remastered) or drops where it hit (Classic).
