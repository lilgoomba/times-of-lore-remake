# The overworld: NES map vs Amiga map (historical)

> **Status (2026-12-04): superseded.** The project now uses the Amiga
> version for everything, and `tol` draws only the Amiga world with Amiga
> collision. The NES layouts and the terrain translation described below
> were removed from `tol`; this page is kept as the record of the
> comparison.

The remake wants the **Amiga graphics** with the **NES playstyle**. For the
overworld that raises one question: are the two versions' maps the same
map in different tile sets, or two different maps? This page records what
was measured and the approach `tol` takes. Byte-level details are in
[rom-notes.md](rom-notes.md) (NES) and [amiga-notes.md](amiga-notes.md)
(Amiga).

## The two maps

| | NES (USA) | Amiga (1988) |
| --- | --- | --- |
| Storage | 4-level tree in PRG bank 2: 32x32 top map, super-blocks, blocks, 16x16 metatiles | 5-level tree in `ALLDATA.CRN`, 8x8 tiles |
| Size | 512 x 512 metatiles = 8192 x 8192 px | 2048 x 2048 tiles, 2048 x 1536 playable = 16384 x 12288 px |
| Tiles | 224 metatiles used, 2 KiB CHR sheets per area | 256 8x8 tiles (bank A) |
| Collision | flag bit 0 per metatile (`$A900`) | attribute bit 0 per 8x8 tile (header entry 13) |
| Interiors | town and dungeon interiors in the left and right edge strips of the same map | separate map pieces |

## They are the same world, redrawn

Rendered side by side (screenshots are not in the repository; render them
with your own files, see below), the maps have the same topology: the
west coast, the forest in the north-west, the rivers and lakes in the
middle, the desert south of the centre, the lake in the south-east. Towns and
roads have not been matched one by one yet.

They are **not** the same grid:

- An FFT cross-correlation of the water masks, fitted separately per
  axis, gives about **4.2 Amiga tiles per NES metatile horizontally and
  3.0 vertically**. Even with the best per-axis scale and offset only
  **about 40% of the water overlaps**: the NES map was redrawn by hand at
  a smaller, non-uniform scale (rivers straighter, coast simplified,
  distances shorter), not converted.
- There is no shared tile set. The Amiga map is built from 2x2 groups of
  8x8 tiles fairly consistently on the even grid (644 distinct groups at
  phase 0,0 against thousands at other phases), which is what makes a
  "metatile" translation possible at all.

So no exact transform from NES coordinates to Amiga coordinates exists.

## Options considered

1. **Draw the Amiga map as is** (Amiga graphics, Amiga layout). Looks
   exactly like the Amiga game. Gameplay positions from the NES (towns,
   NPCs, monsters, items, doors) would have to be moved onto it.
2. **Draw the NES map with Amiga tiles**: translate each NES metatile to
   a 2x2 group of Amiga tiles. Keeps NES gameplay data and collision
   exact. Looks only as good as the translation; a per-metatile mapping
   cannot reproduce the Amiga's coasts, river banks and tree edges.
3. **Hand-drawn NES-layout map in Amiga tiles.** Best result, but it is
   new art built from extracted tiles, which cannot be shipped and is a
   large manual job.

## What `tol` did (removed)

`tol` implements 1 and 2 side by side, plus the raw NES map for
reference. Tab cycles through them:

- **Amiga world, Amiga tiles** (default): the Amiga map from the user's
  disk, collision from the Amiga attribute bit (trees, water, walls,
  buildings are solid; a 16x16 cell is blocked if any of its four tiles
  is). This is the "Amiga graphics" look and the base going forward.
- **NES world, Amiga tiles**: the NES layout and **NES collision**, each
  metatile drawn with an Amiga 2x2 group of the same terrain class.
- **NES world, NES tiles**: the NES map with its own tiles and palette
  (country sheet plus the forest/crater and desert sheets).

The terrain translation is computed **at runtime from the user's files**;
no table derived from the game data is stored in the repository:

- Every 2x2 Amiga group on the even grid of the playable world is
  classified by its pixels and attributes: water if at least half its
  pixels are the blue palette entries; if solid, trees when mostly green,
  otherwise wall; if walkable, sand when mostly orange, road when mostly
  grey, otherwise grass. The most common groups per class (up to 8, each
  at least a quarter as common as the top one) are kept.
- Every NES metatile is classified from its sub-palette, flag and colours:
  blue sub-palette = water; red = road if walkable, wall if not; green and
  solid = trees; green and mostly light green = sand; else grass.
- When drawing, a metatile gets one of its class's groups, picked by a
  hash of its position so the variation does not repeat visibly.

Six classes are coarse: shorelines, river banks and forest edges show as
hard 16-pixel steps, and buildings become generic wall blocks. That is the
expected result of option 2 and the reason the Amiga map is the default.

Movement is the same in all layouts: 50 ticks per second, 2 pixels per
tick, 8 directions, a 12x6 pixel box at the feet tested at its four
corners, each axis moved separately so the player slides along walls. The
camera is centred on the player and clamped to the map edges; the frame
is 320x200 (the Amiga screen) scaled by the largest integer that fits the
window.

## Next steps

- **Landmark warp** (recommended): pick matching landmarks on both maps
  (town gates, bridges, lake centres, the desert ruins) and fit a
  piecewise-linear warp from NES to Amiga coordinates. Then NES gameplay
  objects can be placed on the Amiga map, and NES collision can be kept
  where the two agree.
- **Edge-aware translation** for the NES layout: classify the 8
  neighbours too and choose Amiga groups that contain the matching edge
  (shore, bank, tree line).
- Interiors: the NES edge strips against the Amiga map pieces.
- Doors and town entrances (NES bank 6 `$82FD`, fixed bank `$C3F5`).

## Reproducing the screenshots

```sh
tol --amiga disk.adf --rom tol.nes --layout amiga --screenshot amiga.png --scale 2
tol --amiga disk.adf --rom tol.nes --layout nes --screenshot nes.png --scale 2
tol --amiga disk.adf --rom tol.nes --layout nes-original --screenshot nes-orig.png --scale 2
tol --amiga disk.adf --show-collision --walk 0,1 --frames 100 --screenshot walk.png
```
