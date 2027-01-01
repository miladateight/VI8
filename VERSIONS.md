# VI8 versions

## Where VI8 stands

(The table is of VI8's first engine, which 0.2.0 calls *Classic*.) Frames a second, flown by turns with the program VI8 started from, both with **the same settings**: upscaling at native resolution, everything drawn at its full distance, all crowds and traffic, cap 40, no generated frames. Core i5-9500, RTX 3070, 1920×1080, 28 and 29 December 2026, 66 flights: eight for each program in the city, five at every other place. VI8 is 0.0.23 in 36 of the flights and 0.0.25 in 30. The slowest pictures are the 1 % low; late ones are pictures that took more than 50 ms.

| Place | Before | VI8 | | Slowest pictures | Late pictures a minute |
|---|---|---|---|---|---|
| Open road | 32.6 | **36.5** | +12 % | 19.7 → 24.8 | 8 → 0 |
| Coast | 22.7 | **26.3** | +16 % | 16.6 → 18.1 | 129 → 13 |
| Port Gellhorn | 24.1 | **27.9** | +16 % | 18.8 → 18.6 | 16 → 11 |
| Jason's house | 21.7 | **25.6** | +18 % | 15.4 → 18.3 | 156 → 15 |
| Fast drive | 19.3 | **22.7** | +18 % | 11.1 → 15.1 | 636 → 127 |
| City | 22.0 | **23.8** | +8 % | 14.2 → 15.4 | 167 → 33 |

VI8 is ahead at every place. What is not better: the slowest pictures of Port Gellhorn are alike, and those of the city are ahead by less than its rounds differ. Counted against the pictures just before them, single late ones stand out more often than before at Port Gellhorn (4 a minute against none) and in the city (3 against 2), as the others came faster. The card's memory is alike, 4.8 GB. **VI8 takes some 2 GB more RAM on a PC with 28 GB or more**, on purpose: it keeps all pipelines ready, against stalls in places not seen before. The picture is drawn by the same code, translated shaders included. Single flights are in the [lab notes](LAB.md).

Beyond speed: the title's crash at a jump to another area is caught; the stalls of 0.3 to 0.5 seconds from pipelines made in play are gone; starting takes under a minute once the shaders are ready, instead of two and a half.

## Versions

| Version | What came |
|---|---|
| **0.2.1** | Mends faults of 0.2.0: PLAY could wait for ever where DLSS makes the frames in between (a question of the engine that nobody saw). *Renewed on 2 January 2027:* roads and houses are no longer refused when the streamed world's memory is full, half a core less for DLSS frame generation, keys taken apart. The launcher knows again when the game ends. *Prepare shaders* is back. The engine's program is called VI8 in Windows |
| **0.2.0** | The native engine: 31.7 frames a second in the city against 21.7 of 0.1.9, uncapped and with the same settings (two to five flights each, 1 January 2027). VI8's launcher, in-game menu, frame panel, keys, saves and mods stay. 0.1.9's engine is *Classic* in the settings. A core for Radeon cards before the RX 6000, untried on a real one |
| **0.1.9** | A mod whose threads loop without an end no longer stops the picture for seconds. **VI8 Full Mod**: a set of good mods, each from its maker's own page, with one press or as a package of its own. A fault in Modmee 0.43.8 that locked its body sliders is mended. Speed as 0.1.8 |
| **0.1.8** | PC keys and mouse built in, with a page that shows them on a picture of the keyboard; mods as cards with one switch each, updates from their makers' pages and a way back; mods from a ZIP. Speed as 0.1.5 |
| **0.1.7** | The arrow keys can fly, keys and a script for turn signals, a switch for every pack of models and textures. Speed as 0.1.5 |
| **0.1.6** | A rare crash at a jump to another area, for which 0.0.15 had opened the door: the title's own fault could write into its code. Speed as 0.1.5 |
| **0.1.5** | Mends a fault of 0.1.4 that could close the title. Beside it 5 to 9 % more pictures in the city, at the coast, at Port Gellhorn and in the fast drive; generated pictures no longer go missing for a whole session |
| **0.1.4** | Textures no longer stand still for seconds and keep their detail on 8 GB cards; pictures come evenly with frame generation too; the title's clock takes even steps |
| **0.1.2** | "Fit to this PC" and the benchmark work again on a new PC: their tool VIrage comes from VI8's own releases, built from its source. The core is that of 0.1.0 |
| **0.1.0** | The first milestone: ahead of the program it started from at all six places, 8 to 18 % faster with a fifth of the late pictures. The core is that of 0.0.25 |
| 0.0.25 | Other programs get their turn again: the priority class above normal of 0.0.24 is off, it made them answer about a third later for 1 % of speed |
| 0.0.24 | One priority class above other programs: 1 % less time a picture, fewer late ones. "Fit to this PC" sets the graphics too; memory kept for VI8 follows what the PC has |
| 0.0.23 | Names of VI8's own through the whole program: the core is `vi8-runtime.exe`. No change in speed; another linker and eleven switches tried |
| 0.0.22 | Three translators on six threads (+19 % at the same draws in the city). VI8 fits itself to the PC, tells what a card lacks, updates itself, has its own settings folder |
| 0.0.21 | NVIDIA's model updater no longer runs beside the game |
| 0.0.20 | A fresh profile for the compiler: +4 % in the city. Smooth pacing found out as the cure for uneven pictures |
| 0.0.19 | A step on the way, not released |
| 0.0.18 | The crash at a jump to another area is caught |
| 0.0.17 | Two faults of the large pages mended, memory handed back to the title |
| 0.0.16 | Frame caps of 25 and 35 |
| 0.0.15 | The title's code and heaps in 2 MB pages |
| 0.0.14 | The title's workers no longer spin while they wait |
| 0.0.13 | Its workers make way for a late picture |
| 0.0.12 | Freed streaming memory stays in RAM |
| 0.0.11 | The compiler's profile taken anew |
| 0.0.6 to 0.0.8 | All pipelines ready at the start, shader files packed: the start falls from 2.5 minutes to 55 seconds |
| 0.0.2 to 0.0.5 | Compiled from a profile taken in the game; tools that find stalls |

How each step was measured, and everything that was tried and did **not** help, is in the [lab notes](LAB.md).
