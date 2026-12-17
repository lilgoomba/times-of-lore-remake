# The map screen

A Remastered extra: a map you can pull up at any time that shows where
you are and where the current quest leads. Everything on it is drawn at
runtime from your own Amiga files (the 2048x2048 outdoor map and the
tile banks in `ALLDATA.CRN`, the building pieces, and the people and item
tables); nothing is stored in the repository or the downloads.

## Opening and closing

| | Keyboard | Controller |
|---|---|---|
| Open / close | **M** (`map_key` in `settings.ini`) | **RT** by default (`pad_map`; Settings > Controller > "Pad: map") |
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
- `quest_compass` = on | off (default off): a small arrow at the right
  edge of the play screen pointing toward the current objective.

## The overworld

The overview is one pixel per tile, built once from the average colour of
each tile and sorted into terrain colours: water blue, desert sand,
roads light grey, mountains grey, forest dark green, grass green. Tiles
west of x 256 of the outdoor map hold the dungeons and are not part of
the land, so the whole-world view shows x 256-2048 by y 0-1536.

Three zoom levels: the whole world, 4 tiles per pixel and 2 tiles per
pixel, the closer ones centred on you. The white marker is you; its
spike points the way you face, and it blinks. Towns, the lone inn, the
tower, the temple, the prison and both dungeon entrances are labelled.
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
| Tablet not yet given to the Regent | the Tablet in Canestor's keep; the Regent once you carry it |
| Confession | the Black Asp; the Warden of Canestor once you carry it |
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
