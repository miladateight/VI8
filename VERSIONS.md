# VI8 versions

## Where VI8 stands

Frames a second, each place flown two or three times, in turn with the program VI8 started from. Both as a player has them: that one as it installs itself, VI8 with the profile it makes for the PC (upscaling at native resolution, all crowds and traffic). Core i5-9500, RTX 3070, 1920×1080, no generated frames.

| Place | Before | VI8 | |
|---|---|---|---|
| Open road | 30.0 29.9 (held at 30) | **38.8 38.5** | +29 % |
| Coast | 23.7 25.5 | **28.2 28.5** | +15 % |
| Port Gellhorn | 26.5 | **30.2** | +14 % |
| Jason's house | 22.0 21.4 22.6 | **27.0 27.6 26.6** | +23 % |
| City | 23.5 20.6 | **22.9 26.3** | +12 %, the rounds overlap |
| Fast drive | 18.6 19.3 21.4 | **21.7 23.4 23.7** | +16 % |

VI8 draws more than twice as many pixels here (native against two thirds a side); its profile draws small things 70 % as far, which spares the processor. Port Gellhorn counts one round each, the others broke off. Jason's house and the fast drive were flown with 0.0.23, the rest with 0.0.22, which is as fast. Both rounds of the program before on the open road were marked as disturbed by other programs; held at 30 frames, it reached them all the same. The city is the hardest place, and the one being worked on.

Beyond speed: the title's crash at a jump to another area is caught; the stalls of 0.3 to 0.5 seconds from pipelines made in play are gone; starting takes under a minute once the shaders are ready, instead of two and a half.

## Versions

| Version | What came |
|---|---|
| **0.0.23** | Names of VI8's own through the whole program: the core is `vi8-runtime.exe`. No change in speed; another linker and eleven switches tried |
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
