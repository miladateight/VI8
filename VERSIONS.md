# VI8 versions

## Where VI8 stands

Frames a second, each place flown three times by turns with the program VI8 started from, both with **the same settings**: upscaling at native resolution, everything drawn at its full distance, all crowds and traffic, cap 40, no generated frames. Core i5-9500, RTX 3070, 1920×1080, 28 December 2026, VI8 0.0.23. The slowest pictures are the 1 % low.

| Place | Before | VI8 | | Slowest pictures |
|---|---|---|---|---|
| Open road | 33.5 32.0 31.1 | **35.5 36.8 36.6** | +13 % | 20.3 → 24.9 |
| Coast | 23.0 23.9 21.7 | **26.5 25.6 27.3** | +16 % | 16.5 → 18.4 |
| Port Gellhorn | 23.2 24.6 22.8 | **27.6 27.6 28.5** | +19 % | 18.5 → 18.5 |
| Jason's house | 22.1 21.7 21.8 | **26.3 25.5 24.8** | +17 % | 15.1 → 18.4 |
| Fast drive | 22.3 17.7 17.6 | **21.4 22.6 22.5** | +16 %, the rounds overlap | 11.2 → 15.0 |
| City | 18.9 23.0 22.0 | **23.2 22.4 23.2** | +8 %, the rounds overlap | 15.2 → 15.1 |

The first of the fast drives broke off on both sides and counts for the part flown; without it the drive is 17.7 against 22.6. One round of the program before on the road was marked as disturbed by other programs. The city is the hardest place and the one being worked on: its slowest pictures are not better yet, and Port Gellhorn had more single late pictures than before (4 a minute against none). An earlier table here compared VI8 with small things drawn 70 % as far against the other's own defaults; this one replaces it.

Beyond speed: the title's crash at a jump to another area is caught; the stalls of 0.3 to 0.5 seconds from pipelines made in play are gone; starting takes under a minute once the shaders are ready, instead of two and a half.

## Versions

| Version | What came |
|---|---|
| **0.0.25** | Other programs get their turn again: the priority class above normal of 0.0.24 is off, it made them answer about a third later for 1 % of speed |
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
