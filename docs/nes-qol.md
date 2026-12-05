# NES quality-of-life changes (research list)

What the NES version (Toho, 1991) changed compared with the computer
versions (Amiga/C64/PC, 1988) that make the game easier or nicer to
play. All of them were picked for the remake (2026-12-04), plus save
anywhere. Where each stands is in [Implementation status](#implementation-status)
at the end.

Each item: one line, a source, and a status.

- **confirmed**: stated by the NES manual or two independent sources,
  or the original manual shows the computer version did it differently.
- **one source**: only one source says so.
- **unconfirmed**: the source is unclear about whether it is NES-only.

The computer-version behaviour is checked against the original manual
(<https://www.mocagh.org/origin/timeslore-alt2-manual.pdf>, "Original
manual" below).

## Play and interface

| # | Change | Source | Status |
| --- | --- | --- | --- |
| 1 | The whole game pauses while a menu command is being chosen. On the computers only people stop; monsters keep moving (original manual: "monsters suffer no such restriction"). | [StrategyWiki](https://strategywiki.org/wiki/Times_of_Lore), Original manual | confirmed |
| 2 | Bigger view: the play area fills the screen, about 5 times the computer versions' window. | [StrategyWiki](https://strategywiki.org/wiki/Times_of_Lore), [TheAlmightyGuru](https://thealmightyguru.com/Wiki/index.php?title=Times_of_Lore) | confirmed |
| 3 | Direct buttons: A attacks, B opens the command menu, Start pauses. The computers need the space bar to enter icon command mode, and pausing is a menu item. | [StrategyWiki controls](https://strategywiki.org/wiki/Times_of_Lore/Controls), [NES manual](https://www.digitpress.com/library/manuals/nes/Times%20of%20Lore.pdf), Original manual | confirmed |
| 4 | Background music plays throughout the game, not only on the title. | [StrategyWiki](https://strategywiki.org/wiki/Times_of_Lore), [Retrogames Maniacs](https://www.retrogames-maniacs.com/games/nes/1990/toho/times-of-lore/) | confirmed |
| 5 | A thrown dagger comes back by itself; you don't have to walk over and pick it up. | [StrategyWiki](https://strategywiki.org/wiki/Times_of_Lore), [Retrogames Maniacs](https://www.retrogames-maniacs.com/games/nes/1990/toho/times-of-lore/) | confirmed |
| 6 | Magic boots stay on after sleeping at an inn. | [StrategyWiki](https://strategywiki.org/wiki/Times_of_Lore), [Retrogames Maniacs](https://www.retrogames-maniacs.com/games/nes/1990/toho/times-of-lore/) | confirmed |
| 7 | A thrown magic axe never gets stuck in trees. | [StrategyWiki](https://strategywiki.org/wiki/Times_of_Lore), [Retrogames Maniacs](https://www.retrogames-maniacs.com/games/nes/1990/toho/times-of-lore/) | confirmed |
| 8 | Townspeople are harder to hit and kill by accident. | [HonestGamers review](http://www.honestgamers.com/8572/nes/times-of-lore/review.html) | one source |
| 9 | Movement does not stop dead on a one-pixel brush with a wall (sliding / corner nudge). TheAlmightyGuru lists the dead stop as a flaw but not which version. The Amiga code does stop dead (see [amiga-notes.md](amiga-notes.md#collision)). | [TheAlmightyGuru](https://thealmightyguru.com/Wiki/index.php?title=Times_of_Lore) | unconfirmed |
| 10 | Picking things up is less tedious than the computers' menu-based pickup. The same review lists slow acceleration as a flaw; neither is clearly placed on NES or computers. | [TheAlmightyGuru](https://thealmightyguru.com/Wiki/index.php?title=Times_of_Lore) | unconfirmed |

## World and difficulty

| # | Change | Source | Status |
| --- | --- | --- | --- |
| 11 | Less travel: a smaller world with shortcuts, and forests without blind-alley mazes. This is a map change; on the Amiga map it could only be copied as a fast-travel or road-shortcut option. | [HonestGamers](http://www.honestgamers.com/8572/nes/times-of-lore/review.html), [TheAlmightyGuru](https://thealmightyguru.com/Wiki/index.php?title=Times_of_Lore) | confirmed |
| 12 | Fewer, less lethal monsters, and none throw missiles (the original manual's skeletons hurl daggers). | [HonestGamers](http://www.honestgamers.com/8572/nes/times-of-lore/review.html), Original manual | one source |
| 13 | Monster numbers and strength don't rise with your score. On the computers, killing raises the score, which brings more and harder enemies. | [TheAlmightyGuru](https://thealmightyguru.com/Wiki/index.php?title=Times_of_Lore) ("in most ports") | unconfirmed |
| 14 | Dungeon pressure-plate traps are milder. | [HonestGamers](http://www.honestgamers.com/8572/nes/times-of-lore/review.html) | one source |
| 15 | The green scroll teleports you between the main locations. | [Legacy of Games walkthrough](https://legacyofgames.com/2026/01/11/walkthrough-times-of-lore-nes/) | unconfirmed (computer behaviour not checked) |

## Not improvements, or the same on the computers

- **Saving.** The NES saves to a password at inns; the computers save to
  disk at inns. On both, "Load game" goes back to the last save, with
  possessions and keywords kept. A disk or file save is the better
  option, so the remake should keep it.
  Sources: [NES manual](https://www.digitpress.com/library/manuals/nes/Times%20of%20Lore.pdf),
  [StrategyWiki controls](https://strategywiki.org/wiki/Times_of_Lore/Controls),
  Original manual.
- **Resting.** Health comes back slowly while you stand still, on both:
  the original manual says "standing still to rest in a safe place will
  also restore your strength"; for the NES, see
  [Legacy of Games](https://legacyofgames.com/2026/01/11/walkthrough-times-of-lore-nes/).
- **Keywords.** The keyword bell and the list of keywords are the same
  on both (Original manual).
- **Inns.** On the NES an inn costs 10 gold
  ([classic-games.net](https://classic-games.net/nes/times-of-lore/));
  the Amiga price has not been checked.
- **ROM.** Looking in the ROM found no QoL features beyond the list
  above. The password and menu code were not traced.
- **Unread.** The ASchultz guides on
  [GameFAQs](https://gamefaqs.gamespot.com/nes/587706-times-of-lore/faqs)
  (one for NES, one for PC) were not read: the site refused the fetch.
  They may confirm the "unconfirmed" items.

## Implementation status

Goal: the best all-round version of the game. The NES changes are the
**Remastered** defaults; `tol --classic` or Settings > "Classic (Amiga)
rules" switches every one of them back to the Amiga behaviour. Each has a
setting in `~/.config/times-of-lore-remake/settings.ini` (see the README).

"Modern version" marks items whose NES behaviour is unconfirmed (9, 10,
13, 15): they are built the way a modern remake would do them, not as a
copy of the NES.

| # | Item | Setting (default) | Status |
| --- | --- | --- | --- |
| 1 | Pause while in menus | `pause_in_menus` (on) | **Done.** The command menu stops the world; off = Amiga (only the player stops, time runs). The game-options/pause pages always pause. Monsters will follow the same flag when they exist. |
| 2 | Bigger view | `view` (full) | **Done.** `full` 320x200, `wide` 384x216 (16:9), `classic` the Amiga's 176x96 window (measured from `TOL.PIC`). |
| 3 | Direct buttons | `[keys]` section; pad fixed | **Done.** Pad A attack, B command menu, Start pause; keyboard Space / Return / Esc (rebindable). |
| 4 | Music | `music`, `music_volume`, `sfx_volume` | **Done** for music: the NES soundtrack from the player's own NES ROM (optional), overworld and town songs, on/off and volume ([nes-music.md](nes-music.md)). Pending: dungeon music (needs dungeons), sound effects. |
| 5 | Dagger returns | `dagger_returns` (on) | Pending: **items** (the thrown dagger, `$5F42`/`$5CAE`, needs the inventory; melee combat is in). |
| 6 | Boots stay on after sleeping | `boots_stay_on` (on) | Pending: **items** (inventory, worn items) and resting at inns. |
| 7 | Axe never sticks | `axe_never_sticks` (on) | Pending: **items** (the magic axe; on the Amiga it sticks when it hits attribute-1 tiles, `$5F10`). |
| 8 | Townsfolk hard to hit by accident | `protect_townspeople` (on) | **Done** for the townsfolk who walk the towns by day (monster kind 12): the first strike only warns, a second one within 2 s hits. Off = Amiga (one strike hits, and hitting them is a crime that turns them hostile). The 72 placed NPCs come with step 4. |
| 9 | Corner assist (modern version) | `corner_assist` (on) | **Done.** A straight move blocked by a corner slides sideways up to 2 tiles towards an opening (doorways included). Off = the Amiga's dead stop. |
| 10 | Easier pickup (modern version) | `quick_pickup` (on) | Pending: **items**. Plan: walk over an item to take it (the Amiga needs the Take icon). Movement already has no slow start. |
| 11 | Less travel | `fast_travel` (visited) | **Done** as fast travel (the Amiga map is kept as it is). |
| 12 | Fewer, weaker monsters, no missiles | `difficulty` (remastered) | **Done.** Spawn chance x0.6, damage to the player x0.75, monsters never throw. Classic = the Amiga spawner ([combat.md](combat.md)). |
| 13 | No score-based ramp (modern version) | `difficulty` | **Done.** The Amiga raises the spawn level at 50, 200, 900 and 2000 points (`$4DB2`, confirmed in code); Remastered stays at level 0 outdoors. |
| 14 | Gentler traps | `difficulty` | **Rule defined** (trap damage x0.5). Pending: **dungeons** and **traps**. |
| 15 | Teleport between main locations (modern version) | `fast_travel` (visited) | **Done.** Pause > Fast travel goes to any town already visited (a town is unlocked by walking into it): Eralan, Lankwell, Rhyder, Treela, Hampton, Canestor, the lone inn. `all` unlocks every town; `off` is the Amiga game. When items exist, the green scroll can be one more way to open it. |
| + | Save anywhere | `save_anywhere` (on) | **Done.** 8 slots plus quick save (F5 / F9). The Amiga inn save is kept: talking in an inn offers lodging, which saves to the inn slot. With `off`, only inns save and "Load game" goes back to the last inn, as on the Amiga. |

Notes:

- **Towns.** Each town is a group of building placements read from
  `AM-GAME`. The names come from matching their positions against the
  map that ships with the game (the WHDLoad `Map` picture). Slot 14
  (east of Hampton), slot 46 (the temple, whose lock is always refused)
  and a few lone houses are not travel targets.
- **Inns.** Only building piece 1 counts as an inn: Eralan's inn and the
  lone inn. Other towns' inns may use other pieces; this needs checking
  once NPCs (the innkeepers) are decoded. Lodging is a stand-in until
  then: there is no innkeeper, gold or health yet.
- **Command icons.** Talk, Examine, Inventory, Drop, Take, Use and Give
  are in the menu. Apart from lodging and Examine (which names the place),
  they answer "nothing here" until NPCs and items exist.
