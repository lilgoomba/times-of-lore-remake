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
schedule. `tol` does the same; people it moves with its own wandering
step a frame per tile.

### Schedules [code]

`$1E56` runs a script per person (pointers `$11D0C`, reset each new
day from `$11E4C`) with the hour `$11244`. Each command byte has the
command in the high nibble and the hour in the low nibble; a command
waits until its hour. Commands: 1 (`$202E`, change the sprite set),
3 and 4 (`$1F3C`, walk to a route point from `$3D72`; one extra word),
6 = end, 7 (`$20E4`, set the state). About 20 townsfolk have
schedules (open shop, walk to the market, go home). `tol` does not
run them yet.

Names are in the pointer table `$B6E8`, one per object slot.

## Movement [guess]

The people's AI (`$36A4`/`$36FE`, state `$1165C`) and the time-of-day
scripts (`$1E56`) are not decoded. In `tol`:

- people wander slowly within 3 tiles of where they were placed;
- innkeepers stay behind their counters;
- people block the player.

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
(10 gold each, see [items.md](items.md#lodging-ac6a-code)). Rumours
(`$DD0D`…) are not built yet.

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
  - Classic: a swing at one strikes them down. The Amiga's guards
    reacting to the crime (`$427E`, `$53BA`) are not built yet.
- **Daytime townsfolk spawned as monsters:** these follow
  [combat.md](combat.md).
