# Controller support

`tol` plays from start to finish with a game controller alone: the main
menu, the intro and hero choice, walking and fighting, the command icon
bar, conversations (topics, questions, Yes/No), the Take / Drop / Use /
Give / Examine lists, save and load slots, fast travel, every setting,
the ending. The keyboard keeps working alongside.

## Default buttons

Names by position on an Xbox pad (SDL's standard layout). PlayStation:
A = Cross, B = Circle, X = Square, Y = Triangle, View = Share/Create,
Menu = Options, LB/RB = L1/R1, LT/RT = L2/R2. Nintendo pads (Switch Pro,
8BitDo in Switch mode): the buttons as labelled (SDL reports the button
labelled A as A), - and +, L and R.

| Button | Playing | In menus | `settings.ini` key |
|---|---|---|---|
| D-pad / left stick | walk (8 directions) | choose (held: repeat) | (fixed) |
| A | attack | select | `pad_attack = a` |
| B | command icon bar | back | `pad_command = b` |
| Start (Menu) | pause / game options | back | `pad_pause = start` |
| Back (View) | map | close the map | `pad_map = back` |
| X | talk | | `pad_talk = x` |
| Y | take | | `pad_take = y` |
| LB | quick save | change a value (like Left) | `pad_quick_save = leftshoulder` |
| RB | quick load | change a value (like Right) | `pad_quick_load = rightshoulder` |
| RT | inventory | | `pad_inventory = righttrigger` |
| LT | (free) | | bind with `lefttrigger` |

On the map: LB/RB zoom out/in, D-pad or left stick pan, A switches
between the inside view and the overworld, and Back, B or Start close it
([map.md](map.md)).

The intro: A next page, B or Start skips to the hero choice (and from
there back to the main menu), D-pad left/right picks the hero. The
ending: A (or B / Start) shows the next picture. On the "missing files"
screen Start or B quits.

## Rebinding

Settings > Controller lists the actions with their buttons (in the names
of the pad in use). Select one, then press the new button. If another
action had that button the two swap, so nothing is left without a
button. The screen gives up after 5 seconds (or Esc on the keyboard).
"Reset to defaults" restores the buttons, dead zone, rumble and button
names. The same page has:

- **Stick dead zone** (`stick_deadzone`, 10-50 %, default 25): how far
  the stick must move before the hero walks. It is measured on the
  stick's distance from the centre, so a worn stick does not drift.
  Outside it the stick gives the nearest of eight directions (45-degree
  sectors), the Amiga joystick's eight. Menus need half travel.
- **Rumble** (`rumble`, default on): a short knock when you are hit, a
  long one when you die; pads without motors ignore it.
- **Button names** (`pad_prompts`): `auto` (from the pad's name), or
  `xbox`, `playstation`, `nintendo`.

In `settings.ini` each `pad_*` key takes SDL mapping names, comma
separated, or `none`: `a b x y back start guide leftshoulder
rightshoulder lefttrigger righttrigger leftstick rightstick misc1
paddle1-4 touchpad`. The D-pad and left stick always move and are not
bindable. Menus follow the bindings: the attack button selects, the
command and pause buttons go back.

## Prompts

Each menu shows its prompts at the bottom ("A select  B back", "Cross
select  Circle back", "Enter select  Esc back"), as do the intro pages.
They follow the device used last: press a key and they name keys, touch
the pad and they name its buttons.

## Hotplug and several pads

Controllers can be connected and disconnected at any time. Whichever
pad was used last drives the hero (an idle pad's stick noise does not
take over). Unplugging the pad in use lets go of everything it held
(no stuck walking) and, during play, pauses the game.

## Compatibility

- SDL2's GameController API with HIDAPI drivers on (`SDL_JOYSTICK_HIDAPI`
  and the PS4, PS5, Switch, Xbox and Steam Deck drivers; PlayStation
  rumble over Bluetooth), and pad events while the window is in the
  background. A hint already set in the environment wins.
- Mappings, later ones winning: the community
  [SDL_GameControllerDB](https://github.com/mdqinc/SDL_GameControllerDB)
  `gamecontrollerdb.txt`, bundled in the AppImage
  (`usr/share/times-of-lore-remake/`, pinned revision, zlib licence,
  licence file beside it); a `gamecontrollerdb.txt` next to the program;
  your own `~/.config/times-of-lore-remake/gamecontrollerdb.txt`;
  `$SDL_GAMECONTROLLERCONFIG_FILE`; and `$SDL_GAMECONTROLLERCONFIG`
  (mapping lines).
- Tested without hardware (synthetic button events, see the tests in
  `crates/tol/src/pad.rs` and `controls.rs`). Xbox, PlayStation 4/5,
  Switch Pro, 8BitDo and the Steam Deck (as Steam presents it) are all
  standard SDL game controllers.

## Code

- `crates/tol/src/pad.rs`: buttons and names, actions and bindings
  (parsing, rebinding with swap, menu navigation), stick dead zone and
  eight directions, menu key repeat, rumble patterns, pad families and
  button labels. No SDL.
- `crates/tol/src/controls.rs`: what a button does on each screen, the
  Controller page, rumble requests, prompts.
- `crates/tol/src/main.rs` (`Pads`, `run_window`): SDL hints, mapping
  files, hotplug, the pad in use, triggers as buttons, the repeat for
  D-pad and stick in menus, rumble output.

`--pad "PS5 Controller"` with `--screenshot` renders the prompts of that
pad, e.g. `tol --pad "PS5 Controller" --menu controller --screenshot
x.png`.
