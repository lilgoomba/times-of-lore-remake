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
| 3 | Direct buttons: A attacks, B opens the command menu, Start pauses (done; rebindable, see [controller.md](controller.md)). The computers need the space bar to enter icon command mode, and pausing is a menu item. | [StrategyWiki controls](https://strategywiki.org/wiki/Times_of_Lore/Controls), [NES manual](https://www.digitpress.com/library/manuals/nes/Times%20of%20Lore.pdf), Original manual | confirmed |
| 4 | Music | `music`, `music_volume`, `sfx_volume` | **Done**, the Amiga way: the music is the Amiga's own (`M_TUNE1-3`: title, intro, ending), with on/off and volume ([sound.md](sound.md#music)); the NES soundtrack was dropped so that no NES ROM is needed; sound effects from the Amiga samples at `sfx_volume` ([sound.md](sound.md)). |
| 5 | A thrown dagger comes back by itself; you don't have to walk over and pick it up. | [StrategyWiki](https://strategywiki.org/wiki/Times_of_Lore), [Retrogames Maniacs](https://www.retrogames-maniacs.com/games/nes/1990/toho/times-of-lore/) | confirmed |
| 6 | Magic boots stay on after sleeping at an inn. | [StrategyWiki](https://strategywiki.org/wiki/Times_of_Lore), [Retrogames Maniacs](https://www.retrogames-maniacs.com/games/nes/1990/toho/times-of-lore/) | confirmed |
| 7 | A thrown magic axe never gets stuck in trees. | [StrategyWiki](https://strategywiki.org/wiki/Times_of_Lore), [Retrogames Maniacs](https://www.retrogames-maniacs.com/games/nes/1990/toho/times-of-lore/) | confirmed |
| 8 | Townsfolk hard to hit by accident | `protect_townspeople` (on) | **Done.** Daytime townsfolk (monster kind 12): the first strike only warns, a second within 2 s hits. The 72 placed people (innkeepers, guards, the story's characters): never struck while on; off, a swing strikes them down. Off = Amiga for the townsfolk (one strike hits and is a crime). |
| 9 | Movement does not stop dead on a one-pixel brush with a wall (sliding / corner nudge). TheAlmightyGuru lists the dead stop as a flaw but not which version. The Amiga code does stop dead (see [amiga-notes.md](amiga-notes.md#collision)). | [TheAlmightyGuru](https://thealmightyguru.com/Wiki/index.php?title=Times_of_Lore) | unconfirmed |
| 10 | Picking things up is less tedious than the computers' menu-based pickup. The same review lists slow acceleration as a flaw; neither is clearly placed on NES or computers. | [TheAlmightyGuru](https://thealmightyguru.com/Wiki/index.php?title=Times_of_Lore) | unconfirmed |

## World and difficulty

| # | Change | Source | Status |
| --- | --- | --- | --- |
| 11 | Less travel: a smaller world with shortcuts, and forests without blind-alley mazes. This is a map change; on the Amiga map it could only be copied as a fast-travel or road-shortcut option. | [HonestGamers](http://www.honestgamers.com/8572/nes/times-of-lore/review.html), [TheAlmightyGuru](https://thealmightyguru.com/Wiki/index.php?title=Times_of_Lore) | confirmed |
| 12 | Fewer, less lethal monsters, and none throw missiles (the original manual's skeletons hurl daggers). | [HonestGamers](http://www.honestgamers.com/8572/nes/times-of-lore/review.html), Original manual | one source |
| 13 | Monster numbers and strength don't rise with your score. On the computers, killing raises the score, which brings more and harder enemies. | [TheAlmightyGuru](https://thealmightyguru.com/Wiki/index.php?title=Times_of_Lore) ("in most ports") | unconfirmed |
| 14 | Dungeon pressure-plate traps are milder. | [HonestGamers](http://www.honestgamers.com/8572/nes/times-of-lore/review.html) | one source |
| 15 | Teleport between main locations (modern version) | `fast_travel` (visited) | **Done.** Pause > Fast travel goes to any town already visited (a town is unlocked by walking into it): Eralan, Lankwell, Rhyder, Treela, Hampton, Ganestor, the Last Hope Inn. `all` unlocks every town; `off` is the Amiga game. The green scroll (an item, 2 uses) opens the same page with every town, as on the Amiga. |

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
- **Inns.** Every inn has its innkeeper (object kind 1, seven of them,
  read from `AM-GAME`). Talking to one offers lodging and provisions.
  The old fallback (lodging in building piece 1 without an innkeeper in
  reach) remains for saves made inside an inn.
- **Command icons.** Talk, Examine, Inventory, Drop, Take, Use and Give
  work with the real items and people ([items.md](items.md),
  [npcs.md](npcs.md)). Talk shows the game's own lines, read from the
  player's `AM-GAME` at run time.

## Remastered extra: the map screen

Not from the NES version: a map opened with M or the controller's Back button that shows where you
are and where the current quest leads. See [map.md](map.md).

## Remastered extra: idle animations

Not from the NES version: standing innkeepers (wiping a mug) and two
kinds of townsfolk play the idle frames of their sprite sets, which the
Amiga leaves unused while they stand. On by default; `idle_animations`
(section `[game]`) turns it off; it is on in `--classic` too. See
[npcs.md](npcs.md#animation-code).

## Remastered extra: conversation log

Not from the NES version. Every line said in conversation is kept, as
"speaker: text", oldest first. The pause menu's **Conversation log**
(next to the Journal) shows them, wrapped to the view. Up/Down move one
row, PageUp/PageDown jump five rows, and the mouse wheel scrolls. The
same line said twice in a row is kept once, and only the newest 200
lines are kept. The log is saved with the game (`conversation = ...`);
saves from before this was added load with an empty log. A new game
starts with an empty log. `--menu log` opens it for a screenshot.

## Mouse

The mouse works in menus. The pointer is mapped from the window through
the letterboxed picture, using the same integer or aspect-fit scaling as
the presenter, so it stays aligned at any window size.

- Classic `TOL.PIC` icon bar: moving over an icon selects it (the hand
  pointer moves there and the parchment names it); left click uses it;
  a click off the bar goes back.
- Menus, including the main menu, pause, settings, journal, conversation
  log, inventory and other pick lists, talk choices and the text command
  menu: moving over a row selects it, left click chooses it, a click
  outside the box or a right click goes back, and the wheel moves the
  selection.
- Intro pages: left click continues, right click goes back.
- World map: left click on a town marker fast-travels there when fast
  travel is allowed, then closes the map; a click elsewhere, or a right
  click, closes the map.
