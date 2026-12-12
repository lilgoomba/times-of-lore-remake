# Dungeons in the Amiga version

This file covers how the Amiga game moves the player between the
outdoor map, buildings, the two dungeons and the tower top. It uses the
same tags as [items.md](items.md).

## Areas (`$7C1E`, `$7C84`) [code]

An area teleport sets the building, floor and view origin from two
16-entry tables:

- `$8832`: one byte per area.
  - `$FF` = the outdoor map.
  - `$FE` = the special area: `$111F4` = 1, no monsters.
  - otherwise `slot | floor << 6`, a building.
- `$87F2`: the view origin (x, y) per area. The player's centre is +11,
  +6 from it.

`tol` finds the tables by their code:

- `lea KINDS,a0; move.b (a0,d0.w),d1; cmpi.b #$ff,d1`;
- `lea VIEWS,a0; add.w d0,d0; add.w d0,d0; move.w (a0,d0.w),X;
  move.w 2(a0,d0.w),Y`.

**Areas 2 and 3 are the dungeons.** They are regions of the outdoor map
in the far west, drawn with the second tile bank (`$95B6`, `$9352`),
with `$111F2` set to the area number (negative = not in a dungeon).
`tol` draws them with bank B and the interior tile attributes.

## Ways in and out [code]

| From | Way | To |
| --- | --- | --- |
| A door outside any building, `x ≥ 1024` (`$7718`) | door | area 3 |
| A door outside any building, further west | door, with the white key | area 2 |
| Area 2 | stairs up (`$796C`) | area 4 (outdoors) |
| Area 3 | stairs up | area 5 (outdoors) |
| Building slot 6 | stairs up | area 9, the tower top ("disoriented") |
| The tower top (`$111F4` set) | stairs down (`$7A2A`) | area 8 (building 6) |
| Building `$24` (36), floor 1 | stairs down | area 1: the secret tunnel to building 18 |
| Building `$12` (18), floor 1 | stairs down | area 0: the tunnel to building 36 |
| Anywhere else in a building | stairs | floor ± 1 (sounds `$C`/`$D`) |

Attribute 5 sets the exit timer `$111F6` = 7 (see
[amiga-notes.md](amiga-notes.md)).

## Monsters [code]

- **Indoors:** monsters spawn only when `$111F2 ≥ 0`, which means the
  two dungeons.
- **Spawn level:** always 4, with kinds `(k & 3) + 7` (see
  [combat.md](combat.md)).
- **The tower top:** `$111F4 ≠ 0`, so nothing spawns there.
- **Drops:** dungeon kills never drop items.

`tol` uses the same rules with the Remastered spawn and damage settings.

## Traps

The Amiga code has **no pressure-plate traps**. The tile attribute
dispatch (`$7694`, table `$76BC`) has these entries:

| Attribute | Handler |
| --- | --- |
| 0 | open |
| 1, 6, 7 | blocked |
| 2 | door |
| 3, 4 | stairs |
| 5 | exit timer |
| 8 | open |

No attribute hurts the player. The only damage from the surroundings is
the drain near the Lyche and the Grey Abbot ([npcs.md](npcs.md)), 3
health every 4 ticks. The Lyche stands in the western dungeon.

**NES QoL item 14** ("gentler traps", Remastered trap damage ×0.5) is
therefore applied to that drain **[tol]**. A pressure plate in the NES
version has no Amiga counterpart.

## Music

None: the Amiga plays no music in the game itself, dungeons included
([sound.md](sound.md#music)).
