Times of Lore remake - portable Windows build (x86-64)
======================================================

No installer and no administrator rights are needed.

1. Extract this ZIP anywhere you can write to (Desktop, Documents, a USB stick).
   Do not run it from inside the ZIP, and avoid C:\Program Files.
2. Copy YOUR OWN legally obtained Amiga Times of Lore files into this folder:
   the disk image (a .adf file), or an installed copy such as a WHDLoad
   folder (the folder holding ALLDATA.CRN, AMERICAN.GRA and the rest; a
   subfolder is fine). You can also start tol.exe with
   --amiga "C:\path\to\your files" or set TOL_AMIGA.
   No game files are included in this download.
3. Double-click tol.exe.

What the game writes stays in this folder:
  settings.ini   options chosen in the Settings menu
  saves\         slot-1.sav ... slot-8.sav, quick.sav and inn.sav
  tol-NNN.png    screenshots (F12), in the folder the game was started from
To move or back up your game, move or copy the whole folder.
Deleting portable.txt makes the program use the normal per-user folders
instead (those need HOME or XDG_CONFIG_HOME to be set on Windows).

gamecontrollerdb.txt holds community controller mappings (SDL_GameControllerDB,
zlib licence, see gamecontrollerdb-LICENSE.txt); tol loads it from this folder.

If the game files are missing, a screen says which folders were searched.
Keys and options are listed in README.md.

Windows may warn that the program is from an unknown publisher, because it is
not code-signed. Choose "More info" and "Run anyway" if you trust this copy.

Licence: GPL-3.0-or-later (LICENSE.txt). Times of Lore is the property of its
rights holders; this project is unofficial and not affiliated with them.
