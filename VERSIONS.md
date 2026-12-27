# VI8 versions

Every version is a git tag (`git tag`, `git show v0.0.7`, `git diff v0.0.6 v0.0.7`). The program is in `out\<build>`.
fps are city / drive with the 30 fps cap; rounds of one build differ by 2 to 3 fps, so a single number proves nothing.

| Version | What changed | Build (vodka.exe SHA-256) | Result |
|---|---|---|---|
| vodka-0.9.2 | the original, unchanged | `vodka-win64` (286fd48de30c) | 23.7-24.2 / 23.4-24.3 |
| 0.0.1 | first personal version, read-ahead and thread changes | replaced | slower than the original, given up |
| 0.0.2 | clean fork, PGO training repaired | `out\base` (e5be98ec78e1), `out\pgo1` (b1623803fb5b) | pgo1: 25.1-26.3 / 27.7 |
| 0.0.3 | freeze log from 180 ms, mark at every picture, trials by turns | | tools, no speed |
| 0.0.4 | keyboard scanned only after input | | |
| 0.0.5 | decoded data in up to 7 GB of RAM | | |
| 0.0.6 | all pipelines made at the start | | no more shader stalls of that kind |
| 0.0.7 | shader files packed | | start from 2-2.5 min to 55 s |
| 0.0.8 | trials: storage readers' priority | | open, off |
| 0.0.9 | trials: third draw translator | | no gain in a whole round with PGO (run-bzu67n); off |
| 0.0.10 | trial: no priority boost | | 2 to 3 % slower with PGO (run-5lri5x); off |
| 0.0.11 | all of the above, PGO trained anew | `out\next11` (e1876076563c) | not measured by itself |
| 0.0.12 | freed streaming memory kept in RAM, version shown | `out\0.0.12` (c8e47981716f) | cap 60: 22.3-23.4 / 26.1-29.3 (4 rounds); meant for the crash, did not stop it (see 0.0.13) |
| 0.0.13 | guard: the title's workers make way for a late picture | `out\0.0.13` (6d0bff8629cc) | hand-made freeze 129-214 ms -> 78-91 ms; open. 3 rounds of 4 crashed at the jump to the city, but the original crashed there too that night (run-ydnu2K), so this version is not the cause |
| 0.0.14 | the title's workers no longer spin while they wait for their turn in a ring (title+0x2426c3) | built only as part of 0.0.15 | no measurable speed; 5 whole rounds without a picture over 120 ms, but the round with it off had none either |
| 0.0.15 | 2 MB pages for the title's code (92 MB), its general heap (1.6 GB) and 3 GB of ours | | quick build against itself, whole round on / off: road 36.7 / 34.7, city 22.3 / 21.5, coast 25.1 / 23.9, Gellhorn 26.4 / 24.9, Jason 24.7 / 22.9, drive 24.6 / 23.3 |

With the cap at 60 fps (since 2026-12-27) the original made 23.3 and 23.9 / 25.6 and 26.3 in two rounds: ours is level with it, not faster.

0.0.1, 0.0.2 and 0.0.11 are the exact sources of their builds. 0.0.3 to 0.0.10 were put together afterwards, one subject
each: git was only started at 0.0.11, and the builds of that day (next1 to next10) held mixtures of them:
next1 26.5 / 28.1, next2 23.9 / 26.5, next4 23.6 / 25.3 (with PGO); next6 24.0 / 27.2, next7 25.0-25.2 / 26.4-27.0,
next8 to next10 21.9-23.1 / 20.0-22.7 (PGO silently lost). The original also has the 0.4 s freezes.
