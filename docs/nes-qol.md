# NES quality-of-life changes (research list)

What the NES version (Toho, 1991) changed compared with the computer
versions (Amiga/C64/PC, 1988) that make the game easier or nicer to
play. **Nothing here is implemented yet**; the list is for choosing
which ones the remake should adopt.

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
