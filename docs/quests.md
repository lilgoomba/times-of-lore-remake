# The story and the quests

How Times of Lore runs its plot, as found in the Amiga `AM-GAME`
program, and how the remake plays it. Addresses are for the ADF build;
`crates/tol-amiga/src/story.rs` finds every one of them by matching
the code, so the WHDLoad build works as well. No game text or data is
in the repository: the remake runs the game's own story code, read
from the player's disk at start-up.

Marks: **[decoded]** read from the code and checked in the gated test,
**[inferred]** worked out from behaviour or naming but not proven
line by line.

## How the remake runs the plot

The plot is a few hundred small 68000 routines that change a block of
variables (`$111F0..$12886`: people, items, the pack list, locks, talk
records, flags). The remake keeps a copy of that memory (`Plot`) and
runs those routines on it with its own interpreter
(`crates/tol-amiga/src/m68k.rs`):

1. Before a routine, the remake's state is written into the copy
   (people, items, the pack, gold, food, health, score digits, the
   view, floor and building, the hour, who is on screen).
2. The routine runs. Screen and sound calls are handled by the remake
   (print a message, learn or forget a keyword, play a sound, teleport,
   clear the text). The game's helpers for the pack (has, remove, add),
   the score, making someone hostile and killing are run as code too.
   Any other call outside the routine is skipped.
3. The copy is read back: people killed or moved, items given, dropped
   or taken, the pack, gold, health, score, talk records changed.

Saves keep the copy as a difference from the fresh one (`story` and
`story_map` keys). Saves from before this change still load: their
greeted, unlocked and quest flags are mapped into a fresh copy.

## Quest state **[decoded]**

| Variable | Meaning |
| --- | --- |
| quest word (`$11216`) | 0 at start, 1 when the Prior's task is accepted, 2 once you leave the abbey |
| flag byte (`$11238`) | bit 0 set when the Tablet is taken and cleared when it is given (`$A3AC`, `$A164`); bit 4 Confession given (`ori #$50`); other bits **[inferred]** |
| `$12884` | the Confession has been taken |
| locks (`$111FE..`) | one byte per locked door; `$FF` = open |
| talk records | each person's greeting, chitchat, question and topics; quest steps re-point them |
| greeted / asked / angry bytes | per person; midnight (`$267E`) clears angry and greeted |
| hour (`$11244`) | 0..15, a byte |
| victory (`$53B8`) | set when the Medallion is taken |

## Triggers **[decoded]**

* **Talk**: a greeting, chitchat or answer can carry an action number.
  The dispatcher (`$AFC8`) runs it: 0 accepts the Prior's task (quest = 1),
  2 has the Black Asp hand over his Confession, 4 sends you to the
  dungeon, 5 and 6 move the Archmage's greeting on, 7 gives the White
  Key, 8 re-points a talk record and clears an on-screen flag
  (`$B05A`, its part in the plot **[inferred]**), 9 makes the spy
  hostile (class 3).
* **Ask about** (`$A784`): asking forgets the keyword (`$B0D8` removes
  it from the list `$12842`), learns the answer's keyword (`$B108`) and
  then runs the answer's action. The remake does the same.
* **Give** (`$A0xx` table): four gifts are matched by item and person:
  the Urn to the Prior (gold, castle open), the Tablet to the Regent,
  the Confession to the Warden (`$A1B4`: guards sent home, the Warden's
  talk changed, "Spying" learned, a lock opened) and the Note to the
  Warden (`$A23E`: the prison guards appear). Other gifts are refused
  with the remake's own line (the game's has an owner bug).
* **Use** (`$9E3E`, `$9E74`): Holy Water on the Lyche, the Sphere on
  the Grey Abbot. Both print, kill the target (`$4360`) and change
  talk records.
* **Take** (`$A448..$A472`): the Confession, the Tablet (sets flag
  bits and prints the inscription) and the Medallion (victory).
* **Hit** (`$427E`): one hit point off; at 0 the person dies. Striking a
  peaceful person is a crime: they turn hostile (`$8FB8`, kind through
  the table at `$905A`).
* **Kill** (`$4360`): the person's belongings drop where they fell, the
  score goes up (`$4172`), and the crime is noted.
* **Doors** (`$76E4`): inner doors of the castle, the tower and the
  prison run a hook that checks the locks and the keys in the pack.
* **Leaving a building** runs the exit hook (the Prior's task turns to
  step 2 when you leave the abbey).
* **Each hour** (`$2770`): after the Confession is given and from hour
  11, the spy's topic "Spying" is armed (action 9) and the Note is in
  his hands; before that he has nothing to hide.
* **Capture** (`$53BA`): guards (`$21`, `$23`, `$26` **[inferred]**: slots,
  not kinds) catch a criminal and take him to the dungeon (area 7)
  with 15 health; a knock-out in area 10 takes you there without the
  health change.

## The main quest, step by step **[decoded]**, played in the gated test

1. The Prior asks for help; say yes. Leave the abbey.
2. Take the Urn from the orc chieftain and give it to the Prior; he
   pays and the castle opens.
3. The Regent asks for the Tablet from Ganestor; take it and give it.
4. Ask the Black Asp about the High King; he hands over his Confession.
   Give it to the Warden. You learn about the spy.
5. Follow the spy after hour 11 and ask him about spying. Unmasked, he
   fights; kill him, take the Note and give it to the Warden.
6. The prison guards appear; the Green Key from them opens the prison
   and the Prince sends you on.
7. Buy Holy Water and use it on the Lyche. Climb to the Archmage: he
   tells you about the Grey Abbot and gives the White Key (action 7).
8. In the temple, an acolyte carries the key to the inner part. Use the
   Sphere on the Grey Abbot; take the Medallion.
9. Victory: the ending pictures from `AMER_END.DAT`, then back to the
   world.

Action 7 in the Amiga code looks the key up in the wrong array: it
only adds the White Key to the pack list. The remake gives you the
first White Key item for it, and ignores the stray write.

## Status

Everything listed above is in. Guards reacting to crimes against placed
people (`$427E`, `$53BA`) and the temple skeletons' respawn (`$12EC`)
are in too (see [npcs.md](npcs.md#attacking-people)).

Keyword forgetting, hunger, the schedules, rumours, the inn's bed and
the exit rule are in (see [npcs.md](npcs.md) and [items.md](items.md)).
