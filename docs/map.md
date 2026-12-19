# The map screen

A Remastered extra: a map you can pull up at any time that shows where
you are and where the current quest leads. Everything on it is drawn at
runtime from your own Amiga files (the 2048x2048 outdoor map and the
tile banks in `ALLDATA.CRN`, the building pieces, and the people and item
tables); nothing is stored in the repository or the downloads.

## Opening and closing

| | Keyboard | Controller |
|---|---|---|
| Open / close | **M** (`map_key` in `settings.ini`) | **Back** (Select / View / Share) by default (`pad_map`; Settings > Controller > "Pad: map") |
| Close | Esc, P, Return or Tab | B, Start, or the map button |
| Zoom out / in | `-` / `+` (`=`) | LB / RB |
| Pan | arrow keys (or WASD) | D-pad or left stick |
| Inside / overworld | Space | A |

The game stands still while the map is open. Tab is the command menu's
other key by default, so it is not a map key out of the box; add it with
`map_key = M,Tab` if you like (it then opens the map in play, and still
works as before in menus).

Settings (`settings.ini`, section `[map]`, also in Settings in the game):

- `map` = on | off: the map screen (on in Remastered, off in `--classic`,
  where the setting can still turn it on).
- `map_reveal` = full | explored: full shows the whole world (the game
  came with a printed map); explored shows only the 32x32-tile chunks you
  have been in, and the ones around them. Explored chunks are kept in
  saved games (`explored = ...`); saves from before this feature load as
  "nothing explored yet".
- `map_style` = original | generated (default original): original draws
  the illustrated map on the overworld when a picture is found (see
  [The illustrated map](#the-illustrated-map)); generated draws the
  overview from the tiles.
- `map_image` = path of a picture of the illustrated map (optional).
- `map_labels` = on | off (default off): the added Tower, Temple,
  Shadowpeak (the prison) and dungeon labels on the illustrated map.
- `quest_compass` = on | off (default off): a small arrow at the right
  edge of the play screen pointing toward the current objective.

## The overworld

The overview is one pixel per tile, built once from the average colour of
each tile and sorted into terrain colours: water blue, desert sand,
roads light grey, mountains grey, forest dark green, grass green. Tiles
west of x 256 of the outdoor map hold the dungeons and are not part of
the land, so the whole-world view shows x 256-2048 by y 0-1536.

The outdoor map is stored as a tree of blocks, and the blocks outside
the land you can walk to (past the western sea, behind the mountains to
the north, east and south) point at reused or unused data. Drawn as they
are, the western sea and the east would be a jumble of land, roads and
rooms, and the north-east and east would have blocky copied patches.
The overview leaves these unseen areas out: it finds the land you can
walk to, keeps everything within 24 tiles of it (the shores and the
mountain rim), and paints the unreachable areas beyond that by where
they lie. Areas that reach the west edge become open sea, and areas that
reach the north, east or south edge become plain border land. Mountain
and rock that join the rim around the land stay as they are, and so do
enclosed areas such as the middle of lakes. When the view is shrunk
(the whole world and 4 tiles per pixel), each screen pixel is the
average of the tiles it covers, so forests and shores stay even instead
of speckled.

The generated overview is the fallback when no picture of the
illustrated map is found, or when `map_style = generated` (or V / LT on
the map) is chosen.

Three zoom levels: the whole world, 4 tiles per pixel and 2 tiles per
pixel, the closer ones centred on you. The white marker is you; its
spike points the way you face, and it blinks. Towns, the Last Hope Inn, the
tower, the temple, Shadowpeak (the prison) and both dungeon entrances
are labelled.
The pink cross is the current quest; if it is off screen at the current
zoom, a pink arrow at the edge of the map points to it.

## Inside buildings and dungeons

Inside a building the map shows the floor you are on, drawn from the
building's own tiles, with you and, if the objective is in that building
on that floor, the quest marker. Otherwise a gold diamond marks the way
toward the objective: the door on the ground floor, or the stairs that
lead toward it. In a dungeon or on the tower top the map shows that
level, and if the objective is elsewhere the gold diamond marks the
stairs out. A (Space) switches between the inside view and the overworld
with the building or entrance marked.

Dungeon areas: area 2 is the upper maze (entered by the west door, which
needs the white key), area 3 the lower maze (east door; the Lyche is
here), area 9 the tower top (the Archmage).

## The current quest

The objective comes from the story state (`docs/quests.md`): the quest
word, who owns the quest items (Urn, Tablet, Confession, Note, Holy
Water, white and green keys, Sphere, Medallion), whether people are gone,
and whether you have talked to the Prince. The line at the bottom is our
own short summary, for example "Current quest: Speak with the Prior at
the Eralan inn". When nothing is left it says the quest is complete.

| Stage | Marker |
|---|---|
| Before talking to the Prior | the Prior (Eralan inn) |
| Task accepted, still in the inn | the orc chieftain |
| Urn not yet given to the Prior | chieftain; the Urn where he fell; the Prior once you carry it |
| Tablet not yet given to the Regent | the Tablet in Ganestor's keep; the Regent once you carry it |
| Confession | the Black Asp; the Warden of Ganestor once you carry it |
| The spy and the Note | the spy; the Note; the Warden |
| Prison | the prison guards, the prison, then the Prince |
| Lyche | the Friar in Rhyder (Holy Water); the Lyche in the lower maze |
| Archmage | the Archmage on the tower top |
| Temple | the acolyte, the Sphere, then the Grey Abbot |
| End | the Medallion |

If a quest item is not placed anywhere at the moment, the marker falls
back to where its carrier stood.

## Testing without a keyboard

`--do map` opens the map for `--screenshot`; `mapin` / `mapout` change
the zoom, and `mapworld` opens the overworld from inside a building.

## Code

`crates/tol/src/map.rs`.

## The illustrated map

The original game came with a printed, illustrated map of Albareth. The
map screen can show that picture on the overworld instead of the
overview drawn from the tiles. **The picture is not part of this
repository or of the AppImage**: like the game data, it is read at
runtime from your own files.

Where the picture is looked for, in this order:

1. `--map-image <file>`, else `map_image = <file>` in `settings.ini`.
2. A picture the player supplies, named `map.png`, `map.jpg`,
   `map.jpeg`, `albareth.png`, `albareth.jpg` or `albareth.jpeg` (any
   case): in the game folder or one or two folders above it (the
   WHDLoad data is in `TimesOfLore/data`), then in
   `~/.local/share/times-of-lore-remake/` and
   `~/.config/times-of-lore-remake/`. PNG and JPEG are read. A colour
   scan of the paper map put here is used in preference to the
   grayscale WHDLoad picture.
3. The `Map` file of a WHDLoad install (an IFF ILBM picture, 640x400,
   16 grey shades, ByteKiller-compressed), in the game folder or one or
   two folders above it. The WHDLoad zip itself is not read; unpack it
   first.

The original floppy (ADF) has no map picture, so with the ADF the
generated overview is used unless you add a picture. A scan or photo of
your paper map works; crop it to the map itself, because the alignment
is given as fractions of the picture's size.

If no picture is found, or it cannot be read (a message goes to
standard error), the generated overview is used.

**Switching:** while the map is open, **V** (keyboard) or **LT**
(controller) switches between the illustrated and the generated map,
when a picture is available. The hint line shows "V style" / "LT style"
then. The choice is for this session; `map_style` sets the start.

**Alignment:** the illustration is hand-drawn and not to scale, so the
markers are placed with a thin-plate spline: an affine mapping plus a
smooth correction through landmarks that exist in both the world and
the picture (Eralan, Lankwell, Rhyder, Treela, Hampton, Ganestor, the
Temple of Angor, the tower in the Dark Forest and the Last Hope Inn). The
landmarks are plain numbers in `crates/tol/src/mapart.rs`
(`SCAN_LANDMARKS` for scans of the paper map, `WHD_LANDMARKS` for the
WHDLoad picture, which is cropped a little differently). Which set is
used is decided from the picture itself, not from where it came from:
the WHDLoad picture is 640x400 (8:5, also when scaled), scans of the
paper map are about 1.42:1 (2203x1551); the closer aspect ratio wins.
At these landmarks the markers land exactly; between them the fit is
smooth.

**View:** the whole-world view fits the entire picture into the map
area, keeping its aspect ratio; if the shapes differ, the rest is the
panel background (letterboxing). Nothing of the picture is cropped. The
three zoom levels are the whole picture, 2x and 3x that size, so the
closest level stays readable even on the 640x400 WHDLoad picture. The
picture is scaled smoothly (bilinear, with averaging when shrunk). The
view is kept over the picture when panning.

**What stays the same:** the player and quest markers, the quest text,
the three zoom levels and panning, the explored-mode fog (unexplored
chunks are darkened on the picture too), and the prompts. Inside a
building or dungeon the map shows the generated floor or dungeon view,
as before; the overworld view opened from inside marks the building or
entrance on the illustration.

**Labels:** the illustration already names the towns and the Temple of
Angor, so on it the generated town names and the added "Tower",
"Temple", "Shadowpeak", "W dungeon" and "E dungeon" labels are hidden by
default (they would cover the art). `map_labels = on` (section `[map]`)
shows the Tower, Temple, Shadowpeak and dungeon labels again. The player
and quest markers are always drawn.

**Checking the alignment:** `--do map,mapout,mapcheck` draws the
generated overview half transparent over the illustration, with red
crosses at the towns and landmarks (for screenshots only).
