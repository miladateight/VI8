# Modmee Character Editor, mended

[Modmee Character Editor](https://github.com/Modmee/modmee-character-editor) is by **Modmee** and its contributors, GPL-3.0-or-later. VI8 does not claim it: it fetches the mod from its maker's page, and `fixes/modmee_core-0.43.8.dll` beside `VI8.exe` takes the place of one file of it, `plugins/modmee_core/modmee_core.dll` of version 0.43.8, known by its SHA-256 `9fc371a2…0c9b`. Any other version is left as its maker made it.

What `vi8.patch` changes:

- **Every body slider said "Unavailable" for the lead who is not played.** The page asked that the edited lead be the played one; the sliders need no more than the editor's own copy of the character.
- **The game could stand still for seconds.** A lock looped without an end (`HlLock` in `jiggle.inc`): when its holder lost its turn on the processor, the threads that waited kept the processor from it. It is a Windows lock now.
- The memory search is lighter, and F5 opens on the body page with the most used sliders on top.

`build.cmd` makes the file from the maker's source at tag `v0.43.8` with `vi8.patch`. Licence: GPL-3.0-or-later, the one of the mod.
