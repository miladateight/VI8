# Lab notes

How VI8 got faster, trial by trial: what was tried, how it was measured, what was thrown away and why. For what is in which version see [VERSIONS.md](VERSIONS.md).

Every version is a git tag (`git show v0.0.7`, `git diff v0.0.6 v0.0.7`). Where nothing else is said, fps are city / drive with the 30 fps cap; rounds of one build differ by 2 to 3 fps, so a single number proves nothing.


| Version | What changed | Build (vodka.exe SHA-256) | Result |
|---|---|---|---|
| vodka-0.9.2 | the original, unchanged | `vodka-win64` (286fd48de30c) | 23.7-24.2 / 23.4-24.3 |
| 0.0.1 | first version, read-ahead and thread changes | replaced | slower than the original, given up |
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
| 0.0.15 | 2 MB pages for the title's code (92 MB), its general heap (1.6 GB) and 3 GB of ours | `out\0.0.15` (26cdb31f821a) | cap 60, one whole round: 37.9 / 23.0 / 26.9 / 27.9 / 25.5 / 26.4 (road, city, coast, Gellhorn, Jason, drive), longest picture 97 ms; the original an hour later 38.0 / 23.3 / 26.5 / 26.7 / 25.7 / 28.5, longest 175 ms: level in speed. The second round crashed at the jump to the city like the original. In quick builds, one round each, the pages gave 4 to 8 % in every part (run-1hmNu6 on, run-dtaz8u off) |
| 0.0.16 | frame caps 25 and 35 as settings | `out\0.0.16` (91e36460ac06) | cap 25: display off 22.0 in the city and 28 % uneven, display on 22.5 and 9 %. Cap 60, display on, minutes apart: with little memory (S9vlIN) 39.3 road, **28.3 city**, 28.7 coast, 31.2 Gellhorn, 25.5 Jason; as built (lmxgO4) 35.3 road, 23.9 city |
| 0.0.17 | the 7 GB cache and the 3 GB of kept blocks taken back; two faults of the large pages mended | `out\0.0.17` (263d5fe1696e) | cap 60: 37.5 road, 25.8 coast, 26.9 Gellhorn, 25.8 Jason (its 30.0 in the city does not count: 1846 draws, the city had not loaded). With frames generated 2x, shown a second: cap 25 50.0 / 43.7 / 48.3 / 49.6 / 47.5 / 45.4, cap 30 59.7 / 42.3 / 48.8 |
| 0.0.18 | guard for the crash at the jump to another area (`jump_guard.rs`); connections refused to the title are in the log | `out\0.0.18` (43e7673c4246) | frame generation saved as off, cap 60, four whole rounds: road 39.4 39.2 38.4 36.6, city 25.0 25.1 24.2 22.7 (loaded, 4200 to 5000 draws), coast 27.2 to 27.6, Gellhorn 27.3 to 27.8, Jason 25.7 to 26.5, drive 30.1 24.3 24.3 21.6. **The guard caught the crash once (run-vg4LCX) and the round went on to its end** |
| 0.0.19 | pipelines fetched ahead (no gain), title heaps read in place, C parts with clang-cl, fresh profile | `out\0.0.19` (3d8aa90a8cad) | a step on the way, not released: `fetch-ahead` +0.13 % (error 0.70) |
| 0.0.20 | 0.0.19 without fetching ahead, profile trained anew; the launcher flies lists of rounds (`VI8_BENCH`) | `out\0.0.20` (46df1e382f6d) | city alone, pacing off, cap 60, Native, five fair rounds each by turns with 0.0.18: **23.1 +-0.2 against 22.2 +-0.4 fps, 4.3 % more (error 1.9)**; 41.6 against 43.3 ms at 4600 draws. With the user's settings (pacing on, Native, cap 40): road 36.9 36.5, city 22.5 22.6, coast 23.7 26.9, Gellhorn 27.0, Jason 25.2, drive 20.4; uneven 1 % (drive 8 %), 1 % low in the city 17.6 and 18.7, longest there 63 and 59 ms |
| 0.0.21 | NVIDIA's updater of DLSS models (25 copies for two minutes at every start) kept out | `out\0.0.21` (4e899cfefe9d) | mean the same (22.4 against 22.6), 1 % low in the city 17.4 against 16.3, no spikes in four rounds; DLSS as before |
| 0.0.22 | three draw translators on six threads instead of two; the launcher shows this PC's processor and card, asks the card what it lacks, fits the settings by three measured rounds and updates itself from our releases; a settings folder of its own; 2 MB pages only with 28 GB or more | `out\0.0.22` (d1c53c41035f) | open road 38.8 and 38.5 fps, coast 28.2 and 28.5, city 22.9 and 26.3; see "Eleven switches" for the translators |

With the cap at 60 fps (since 2026-12-27) the original made 23.3 and 23.9 / 25.6 and 26.3 in two rounds: ours is level with it, not faster.

0.0.1, 0.0.2 and 0.0.11 are the exact sources of their builds. 0.0.3 to 0.0.10 were put together afterwards, one subject
each: git was only started at 0.0.11, and the builds of that day (next1 to next10) held mixtures of them:
next1 26.5 / 28.1, next2 23.9 / 26.5, next4 23.6 / 25.3 (with PGO); next6 24.0 / 27.2, next7 25.0-25.2 / 26.4-27.0,
next8 to next10 21.9-23.1 / 20.0-22.7 (PGO silently lost). The original also has the 0.4 s freezes.

## Learned on 2026-12-27, morning
- `build\tmp\thin.sh NAME` builds with the profile in 6 minutes instead of 47, but its frame rate is some 5 % lower: compare such builds only with each other. `quick.sh` takes 1 to 3 minutes and is slower still.
- The processor is full to the last bit in the city (idle 0.00 of 6 cores, 4.08 GHz, no power limit), the card waits for nothing. More frames come only from less work.
- Late pictures wait for our draw translators (half the picture's time and more), and these are ready without a processor 29 % of the time. Putting them above the title's workers does not help: `demand-highest` -2.4 % of a frame (error 1.6), `demand-critical` 5 % worse, `list-early` doubled the steps. Off or taken out.
- `stream-pages`, `data-pages` (more memory in 2 MB pages): no more speed in one round (run-PRpjtr). Off.
- Rounds of any version, the original too, are now even, now uneven (steps over 10 ms 15 to 56 %): never judge evenness by one round.
- The crash at the benchmark's jump to the city comes with every version, the original (2 of 5) and 0.0.15 (1 of 3) included. Large pages do not cure it.
- Crowd and traffic at 40 %: city 24.5 instead of 23.0 (65 %), elsewhere +0.4 to +1.0, drive the same. The user wants both at 100 % and set so at 10:42: leave them. All rounds before were at 65 %, so new ones at 100 % cannot be compared with them.
- The card runs without Resizable BAR (256 MB of 8 GB); the source has a lighter way with it. That is a BIOS setting (ASUS PRIME B365-PLUS) and perhaps a new card firmware, the user's to decide.
- `VI8.exe` (the launcher, `VI8-next\launcher`): build with `npx vite build`, then cargo in `src-tauri`; `build\tmp\vi8app.ps1 CORE` installs and opens it.

## The lost speed (user's finding, 2026-12-27; to do first)
City, crowd and traffic 65 %, pacing off: `base` 24.3 24.8, `pgo1` 26.3 25.5 25.1, next1 23.4 26.5; then 0.0.12 to 0.0.15 22.3 to 23.4 in 8 rounds. The ranges do not overlap: a real loss, not noise as said before.
The early rounds had cap 30, the later ones 60: rule that out first with `base`, `pgo1` and 0.0.15 by turns under one setting, then take back what came between v0.0.2 and v0.0.12 in halves.
First answer (run-00sNu0, 11:07): `pgo1` today, cap 60, crowd and traffic 100 %: 36.7 / 26.5 / 26.1 / 26.3 / 25.0 / 24.5. The cap is not the reason: later versions made 23 in the city even at 65 %.
The 35 fps rounds of 25 December (a4bXb4, sRUIiy) do not count: the city was not loaded (under 2000 draws a picture instead of 4500).

### The right measure: a picture's cost at the same number of draws
fps alone misleads: the more of the city is loaded, the more is drawn (3400 to 5000 a picture between rounds), and 1000 draws cost 2.15 ms.
`build\tmp\cost.pl NAME:RUN,RUN` compares at 4600 draws. Crowd and traffic 65 %: base 36.0, pgo1 35.8, next1 36.4, 0.0.12 37.9 (6 rounds, +-0.25), 0.0.15 38.0; the cap (30 or 60) costs nothing.
At 100 %: pgo1 38.4, 0.0.15 40.4, 0.0.15 with the three memory users off 37.7 (`LARP_INFLATE_CACHE_MB=512 LARP_PRELOAD_NO_DEPTH=auto VI8_OFF=arena-keep`, run-MhCw0y).
WITHDRAWN (12:10): "the three memory users cost 2 ms". One round each said so, the repeats did not: 0.0.15 with the 3 GB kept is 40.4 and 35.4 ms, without 37.7, 36.3 and 37.9. The same exe differs by up to 5 ms from round to round, so one round can show nothing under some 3 ms.
The keeping does not prevent the crash at the jump to the city either (run-UYFFM3 with it, run-Ybl1Tc without).

### The frame cap (user's idea, 2026-12-27): the real cause of the uneven city
Exe 0.0.15, crowd and traffic 100 %, city pass. "Uneven": share of pictures more than 10 ms off the one before (`caps.pl`).

| Cap | Round | fps | 1 % low | step, middle | uneven |
|---|---|---|---|---|---|
| 60 | MhCw0y, t6AhC5, UikUZC, 102Gl4 | 22.5 to 27.2 | 12.2 to 15.1 | 4.9 to 7.3 ms | 25 to 38 % |
| 35 | CtcuCy (45 s) | 24.6 | 15.0 | 4.0 ms | 21 % |
| 30 | NmZx19 | 28.2 | 17.9 | 0.8 ms | 7 % |
| 30 | xO6cDQ (38 s, a heavier city) | 23.6 | 15.3 | 4.2 ms | 19 % |
| 25 | et9iQO | 24.2 | 16.3 | 0.1 ms | 3 % (coast 0 %) |
| 20 | GOXznJ | 20.0 | 18.4 | 0.5 ms | 0 % (0 % in every part) |

25 was as even in a second round that was stopped early (R0ybzO, from the log only). 30 holds only while the city is light.
All earlier rounds say the same: 13 with cap 30 (base to next7 and the original) 13 to 35 % uneven, 10 with cap 60 (0.0.12 to 0.0.15 and the original) 19 to 56 %.
The mean fps does not gain from 60. (The older rounds at 60 were flown with the display off, see "Solved" below: they prove nothing about the cap.)
On a 60 Hz display 30 is two refreshes and 20 three; 25 fits only 50 Hz (the TV offers 50 at 1080p).

## Solved: the "lost speed" was the TV being off (2026-12-27, 15:30)
With the display off (Windows turns it off after 5 idle minutes) Windows composes the game's picture itself: `dwm` takes 0.2 to 0.4 of a core instead of 0.04, and the game's window is not in front. All 98 kept rounds agree: sound endpoint SAMSUNG = display on = little dwm (66 of 66), Realtek = display off = much dwm (32 of 32).
- Every whole round of 0.0.12 to 0.0.15 before 11:00 on the 27th, and of the original beside them (F3Zn2U, fI0nSY, vDXyLK), was flown with the display off; base to next10 with it on. Comparing the two groups was wrong. zB1wR5 (25.1, "the partial one") was the only round of that night with the display on.
- With the display on 0.0.15 makes 22.5 to 27.2 in the city at 60 and 100 % crowd (mean 25.4, five rounds), pgo1 26.5: no loss in our changes can be shown.
- Withdrawn with it: "the raise of the cap from 30 to 60 was most of what felt broken again". The cap's own effect stands: its table was flown with the display on.
- Large pages against none (1hmNu6, dtaz8u), queue-turn and the thin builds were compared inside the display-off night: fair among each other, not against earlier rounds.
**Rule:** start `build\tmp\screen-on.ps1 14` before every round and check `endpoint="SAMSUNG` in victory.log; `dwm.pl` and `bg.pl` show what else took the processor.

### The one real loss of ours: two memory users together
All rounds with the display on, ms a picture of the city at 4600 draws (`cost.pl`):
- 7 GB of decoded data AND 3 GB of kept blocks (as built since 0.0.12): 40.4, 39.9, 41.6 (lmxgO4: 23.9 fps, too short to count) = 40.6 +-0.5
- one of them: 38.0, 35.4
- none (512 MB as upstream): 37.8, 36.3, 35.0, 34.4, 38.6, 39.8 (the last two under a cap) = 37.0 +-0.9
Some 3.5 ms or 2 to 3 fps. So the withdrawal at 12:10 was half wrong: neither alone shows it, both together do. The user had named it the day before ("the change that loads the city from one place"). Taken back in 0.0.17; `LARP_INFLATE_CACHE_MB=7168` and `VI8_ON=arena-keep` bring them back. All pipelines in RAM stay: no loss seen.

### A report by ChatGPT, checked against our code (2026-12-27)
True and mended in 0.0.17: 3 GB leaked if the allocator refuses them (`own_large_pages`); handles left open and the image replaced although a thread could not be stopped (`large.rs`, now it leaves the image alone); the third translator on trial sleeps in a loop. That one is put back: it only counts with three translators asked for by hand, and without those lines the profile no longer fits `thin::start`, the hottest loop of all (exe 2 MB smaller, built in 8 minutes and not 44; the guard in vi8-build.ps1 caught it). To be removed before the next training run.
**Rule:** any change to `list/thin.rs`, `draw.rs` or `host.rs` can cost their profile: compare the "hash mismatch" names in the build log with the last version's.
True, small, left: the packing queue counts blobs and not bytes (512 of some 32 KB); a refused blob is only forgotten for the run, its replacement counts from the next.
Its warning that comparisons need like conditions was right in the way that mattered most.

### Can the city make 40 real frames? (2026-12-27, evening) No, and why
- `vi8-prof` in the city, 0.0.17: 70 % of the processor is the title's own code, 30 % the layer (two draw translators 22 %, the rest sound, storage, copies). 40 fps needs a third less work in all; leaving out the whole layer would just reach it.
- Every quality setting at its lowest and draw scale 40 % (run-kIwPpf, a whole round): 39.7 / 23.6 / 27.3 / 28.4 / 26.5 / 26.6. No gain in the city: lowering the picture's quality is not worth it. The card is not the limit.
- Frames generated 2x (DLSS, through the unlocker on the RTX 3070) cost the processor nothing that shows: real 23.7 in the city, shown 43.7. That is the way to 40 and more everywhere. Half of them are made up, and the delay of the controls stays that of the real ones. 25 x 2 = 50 fits the TV's 50 Hz, 30 x 2 = 60 its 60 Hz.
- How long the city takes to fill after the jump does not depend on the size of the cache (`fill.pl`: middle 15 s with 512 MB and with 7 GB); now and then a round takes 90 s.
- The benchmark page read the whole history every 2 s while a round ran (0.13 of a core with the web view): now every 10 s. Others' share 8 -> 5 %.
- For trials: `VI8_SET=key=value;key=value`, `VI8_CAP=30`, `VI8_FG=2x` change one round only.

### The crash at the jump to the city
15 of 106 rounds (`crash.pl`), 14 of them at title+0x43b750, called from title+0x1581200, the original too. Always with rax 0x263010000: a table of the title's own between its 20 MB heap and the 2 GB one, read before its memory is there (run-4g9vHe: "never committed" at the first look, "read-write" a moment later). Cap 60: 12 of 45; cap 30: 3 of 45; 20, 25, 35: 0 of 6. To go on, some 300 bytes of title code at these two places have to be read: needs the user's yes.
The title then tries to send a 48 MB report to its maker; the layer refuses every connection off this PC (`net.rs`), from 0.0.18 on the log says so.

### The crash at the jump, understood (0.0.18)
The user allowed the 300 bytes (27 December, 18:20). The title goes through a pool of its own and sets a byte to 1 through a pointer in each member marked as in use (title+0x15811f3, +0x43b750). At a jump a member can be marked before it is filled: the pointer is old memory, or the member's page is not there. `jump_guard.rs` steps over such a member, only for that instruction, that caller and that code. The log says how often ("VI8 jump guard").

### Where the processor's time goes in the city (0.0.17, run-7QX9q6, 6.37 "cores" seen)
Title 3.16, spread over 7600 places, none above 0.02: no loop left that only waits. The layer 1.90 (translators 1.23, reading streamed memory 0.20, sound 0.35, unpacking 0.08), the driver 0.51, copies 0.16, ntdll 0.22, D3D12 0.07, **DLSS frame generation 0.20 although off**: its files are loaded whenever the SAVED setting is on, as it was in every round so far. With the setting saved as off the launcher leaves them out.
Windows gives nothing away: no virtualisation-based security, high performance plan, two memory channels, others 5 %.

### Without NVIDIA's frame generation package (0.0.18)
Saved as off, the launcher leaves the unlocker out and the package is not loaded (3 % of the processor). Against five rounds with it: pictures cost the same within the error (37.8 +-0.8 ms against 36.2 +-0.6), but the city is far more even: steps over 10 ms 13 to 26 % instead of 25 to 41 %, spikes 13 to 24 a minute instead of 39 to 93.
- UdO3NF (21.4 in the city) was slowed by the profiler and by my own watching (a `tasklist` every second): `livecity.sh` looks every 6 s now, `series.sh` every 10 s. No profile and no watching in a round that is to count.
- Series: `VI8_SERIES=1` lets the launcher's repeats go on after a round that fails.
- `road.pl`: the road between 20 and 55 s is the steadiest measure; the same exe still gives 36.8 to 42.5.
- The four rounds one after the other got slower (35.9, 37.5, 38.0, 39.7 ms): not heat, see 2026-12-28.
Left for later: the sound decoder (4 % of the processor) is built with cl and not with clang-cl, which the source prefers (perhaps 1 %); the translators (`State::bind`, `stand`, `stage_lists`).

## Learned on 2026-12-28, at night
- **Rounds are only comparable under the same conditions, and tonight's first two were not** (TLKbDF, cFp3gU: 22 in the city). The benchmark page's "Uncapped" was on, so vsync was off, and the game's window was not in front because another program was being typed in. `build\tmp\fair.sh RUN...` says so from now on, `build\tmp\front.ps1` puts the game's window in front as when it is played.
- The PC itself does not get slower: `tools\vi8-ram` (arithmetic, memory latency 71 ns at 32 MB, 37 GB/s) is healthy after ten hours, the clock stays at 4.08 GHz, and the title gets all its 2 MB pages in every round.
- `camera_not_on_route` at the end of the drive is the benchmark's own: 51 rounds, the original among them.
- `pipeline.rs` is part of the shader cache's identity (`inline_v2.rs`): a changed line there would have every shader made anew. A test catches it.
- The translators' time has no hot spot. What a bind reads of its pipeline is some thirty cache lines, five pointers deep. Having all pipelines of a chunk fetched together before the chunk is translated (`fetch-ahead`, 0.0.19) gives **nothing**: +0.13 % of a picture (error 0.70) over 220 pairs, switched on and off in one round. Taken out again in 0.0.20.
- The title's heaps in 2 MB pages were read through the kernel (`ReadProcessMemory`), as the layer did not know them to be readable for good. Now in place.
- `clang-cl` for the C parts, as the source prefers: sound decoder 60 -> 53 ms (one channel), 196 -> 182 ms (two), samples the same to the last bit. AVX2 for the whole decoder alone gives nothing.
- Taken out, as measured without gain (they stay in the history up to v0.0.18): `list3`, `demand-highest`, `demand-critical`, `no-boost`, `ds-behind`, `ds-soft`, `even-workers`, `title-floor`, `stream-pages`, `data-pages`, `arena-keep`, the decoded cache over 2 GB.
- Some tests of the storage cache want 16 GB free on the drive of the temporary folder.
- The crash at the jump: always 0.6 to 4.7 s after the second jump (road to city) and without a freeze before it (15 rounds). The 6.0 s freeze of vg4LCX ended 3 s before the guard stepped in: not its doing, seen once in 120 rounds.

### Smooth frame pacing: off since the first day, by my own profile script (2026-12-28, 03:35)
`frame_pacing` holds each picture so that they come evenly while the game cannot reach its cap: the city is just that. The source has it on; `final-smooth.ps1` had switched it off, and all 130 rounds before were flown without it. City alone (`vice-city-downtown-1`), 0.0.19, DLSS Native, by turns:

| Pacing | Cap | Round | fps | 1 % low | uneven | spikes a minute |
|---|---|---|---|---|---|---|
| on | 60 | GLDTx3, KgFBWK | 21.0, 20.3 | 16.8, 14.8 | 1 %, 2 % | 0, 1 |
| on | 30 | cbqqsI | 20.9 | 14.1 | 3 % | 1 |
| off | 60 | 5H7IJM | 21.7 | 11.5 | 28 % | 12 |
| off | 30 | 2GKU3R, m09Lxn | 22.2, 21.3 | 12.0, 12.9 | 34 %, 21 % | 9, 4 |

Some 4 % of the mean for a city without steps. On in the user's profile from now on. The cap matters no more for evenness.
- DLSS Native (1920x1080 drawn) against Ultra Quality in the city: 21.7, 22.2, 21.3 against 21.4 fps, the card 53 % busy: free there. The user wants it so for good.
- `VI8_BENCH=FILE` has the launcher fly a list of rounds by itself (`build\tmp\fly.sh PLAN`), the city alone in 2.5 minutes a round.
- With the user's settings the card's memory stays at 5.5 to 6.2 of 7.25 GB on Native, the card is 57 % busy in the middle and 88 % at the most.
- `nvngx_update.exe` (NVIDIA's own updater, started by the driver with every start of a DLSS program) takes 0.16 to 0.21 of a core for the first two or three minutes.
- "Windows load counters stopped responding" ends a round when the benchmark's sampler gets no processor: `raise-sampler.ps1` before every round (`fly.sh` does it); it still happens now and then.

### NVIDIA's updater beside the game (2026-12-28, 05:50)
At every start NGX's core (`_nvngx.dll`, in our own process) opened **25 copies of `nvngx_update.exe` at once**: five features by five ids, all looking on the web for newer DLSS models. They stayed two minutes and took 0.16 to 0.21 of a core. All pictures of 4 to 8 s in the last 45 rounds (xYMBHF 7.1, m09Lxn 7.9, vg4LCX 6.0, UdO3NF 6.3, xx46qM 6.2, Sni7Zo 4.5, MaboVH 4.5) fell into those two minutes. The layer takes its models from its own folder, so nothing they could fetch is used. `dlss/updater.rs` (0.0.21) answers the core's call for that one program with "not found"; `VI8_OFF=no-ngx-update` lets it run.

Measured by turns, city alone, the user's settings, 0.0.21 (four rounds each, all fair):
| Updater | fps | 1 % low | spikes a minute |
|---|---|---|---|
| kept out | 22.3 22.6 22.5 22.3 | 17.2 16.8 17.1 18.4 | 0 0 0 0 |
| let run | 23.2 21.7 22.8 22.7 | 15.9 16.9 15.0 17.4 | 2 0 5 0 |

No difference in the mean; the lows are some 1 fps better (17.4 +-0.4 against 16.3 +-0.5) and there are no spikes. **None of the eight rounds had a picture of several seconds, so that the updater caused those is not shown**, only that they fell into its time, which is also the start of a round.
- The cap (40 or 60) makes no difference below it: `atlantic-day-night`, pacing on, 23.0 23.3 against 23.5 23.5.
- The 147 disk errors in Windows' log of 24 December are of an external disk that is gone; the SSD has none.

### Eleven switches nobody had tried here, twelve rounds (2026-12-28, 09:30)
A Plackett-Burman plan: every round flips half of eleven options of the source, so that twelve rounds judge all of them. City alone, 0.0.21, pacing off, cap 60. Only one stands out: **`LARP_THIN_THREADS=3`, +14 % fps, 15 % less time a picture at 4600 draws.** `LARP_STRIPED_SWEEP=1` and `LARP_DSTORAGE_PRIORITY=match` look harmful (some 8 % fewer fps); `QUEUE_COALESCE`, `SUBRENDER_SKIP_YIELD`, `SUBRENDER_TARGETED_WAKE`, `SUBRENDER_LATE_PRODUCER`, `RECORD_PRIORITY`, `TEXTURE_AT_CACHE`, `CBV_SCRATCH_REUSE` and `UPLOAD_TAILS` do nothing that shows.

Then by turns, nine rounds, the user's settings (pacing on, Native, cap 40), all fair:
| Translators | fps | 1 % low | uneven | ms at 4600 draws |
|---|---|---|---|---|
| 2 (upstream's number for six threads) | 22.0 21.9 22.4 | 17.1 17.1 18.0 | 1 % | 43.9 +-0.35 |
| **3** | **29.9 25.2 28.0** | 19.1 16.9 16.6 | 2 to 4 % | **36.9 +-1.3** |
| 4 | 23.0 25.6 27.4 | 15.1 14.7 15.5 | 4 to 5 % | 38.4 +-1.6 |

Some 19 % more at the same number of draws, the lows as before. 0.0.9 had tried a third one in one whole round with an older profile and seen nothing; with 2 MB pages and the profile of 0.0.20 it pays. The default from 0.0.22 on for processors with five to eight threads; four threads keep two.

### Beside the original (2026-12-28, 08:30)
VODKA 0.9.2 as published against 0.0.21, city, the user's settings, five fair rounds each by turns: 21.1 +-0.35 against 21.8 +-0.15 fps (+3 %, error 1.8), 1 % low 14.8 against 16.2 (+9 %, error 3.5).

### A crash inside the driver, once (2026-12-28, 13:36)
run-hnCQzm, an instrumented build, two seconds after the first pictures: a read of memory never committed at nvwgf2umx.dll+0x220dce on one of the driver's own threads (621.47), nothing of ours or of the title's on its stack. Once in all rounds kept. Upstream had noted a fault of this driver in its shader compiler in the background. Watched.

### Two linkers beside 0.0.22 (2026-12-28, 18:17)
The new profile (`pgo11`, taken under the new names), linked by Microsoft's linker and by LLVM's (LLD, functions laid by the profile's call graph). City alone, the user's settings, four fair rounds each by turns:
| Core | ms at 4600 draws | 1 % low |
|---|---|---|
| 0.0.22 | 38.1 +-0.67 | 17.2 |
| new, Microsoft's linker | 38.4 +-0.34 | 16.8 |
| new, LLD | 39.6 +-0.60 | 16.2 |

LLD is no gain, rather a loss: dropped, `-Lld` stays as a switch of the build. The renaming cost no speed and the new profile brought none.

### Eleven more switches, twelve rounds (2026-12-28, 18:41)
The same plan as in the morning, pacing off, cap 60. The rounds scatter more (error 4.2 % of the time a picture, 6.6 % of the fps), one round could not be put at 4600 draws. `LARP_DEFER_CLOSE=1` stands out (-9.3 % ms, +6.6 % low); `LARP_THIN_SPIN_US=100` and `LARP_SUBRENDER_LPT=off` point the right way on all three measures. **`LARP_CARRIERS=1` and `LARP_SUBRENDER_WORKERS=5`, which had looked promising, do not hold: both on the wrong side in all three.** None counts before it is flown by turns.

### The three switches that were left, by turns (2026-12-28, 19:14)
All eight ways of setting them, twice each, city alone, the user's settings; two rounds never started and do not count.
| Switch | ms at 4600 draws, without and with | 1 % low | spikes a minute |
|---|---|---|---|
| `DEFER_CLOSE=1` | 39.2 +-0.67, 38.6 +-0.76 | 17.0, 16.4 | 1.5, 5.0 |
| `THIN_SPIN_US=100` | 37.9 +-0.68, 39.8 +-0.59 | 16.1, 17.2 | 6.3, 0.7 |
| `SUBRENDER_LPT=off` | 39.4 +-0.91, 38.4 +-0.45 | 17.0, 16.3 | 2.4, 4.6 |

**None is a gain, all three stay off.** `DEFER_CLOSE`, the best of the screening, brings nothing with pacing on and its four rounds without the spin had 6 to 14 spikes a minute. Spinning gives calmer lows for some 5 % fewer pictures, and next to the plain rounds of the same evening (1 % low 17.0) the lows are hardly better. A screening of twelve rounds finds only large effects, such as the third translator's 14 %.

### Rounds that break off: the flight's, not the core's (2026-12-28, 19:30)
After the renaming 7 of 35 city rounds ended with `camera_not_on_route` or `script_camera_not_created`, before it 4 of 71 that day, which looked like a fault of the new core. It is not shown to be one: the same two errors ended 57 rounds of the old names, mostly at the same few places of the route (the end of the city track after 73 s, 174 s into the long one), pictures ran even at that moment, and with names and comments taken out the sources of 0.0.22 and now differ only in the lines that keep the shader cache's identity. `fly.sh` now says NO PICTURES of a round that never began.

### The table beside the original, flown again where it was disturbed (2026-12-28, 20:37)
In the rounds of 28 December, 13:05 (`fly-22.out`), five of VODKA's were marked "contaminated": other programs took more than 15 % of the processor. The table of 0.0.22 had not said so. They are both rounds on the road, both at Jason's house and one of the fast drive. (`fair.sh` calls every round of VODKA's own settings NOT FAIR because vsync is off in them; that is how it installs itself.) Flown again by turns, three rounds each, VODKA 0.9.2 with its defaults against 0.0.23 with the user's profile, none disturbed:
| Place | VODKA | 0.0.23 | |
|---|---|---|---|
| Jason's house | 22.0 21.4 22.6, low 16.7 | 27.0 27.6 26.6, low 20.0 | +23 %, low +20 % |
| Fast drive | 18.6 19.3 21.4, low 10.7 | 21.7 23.4 23.7, low 15.1 | +16 %, low +41 % |

Two of VODKA's three fast drives had a stall of 449 and 516 ms, none of ours one over 90 ms. The road is not flown again against it: VODKA is held at 30 there and reached 29.9 and 30.0.

### 0.0.23 before it went out (2026-12-28, 20:48)
Road by turns, all fair: 0.0.22 37.8 37.8, 0.0.23 37.6 38.4. City 23.7 23.9, coast 27.7. Spikes on the road 1 and 2 a minute against 6 and 5, which is one or two pictures against four in a round of 45 seconds: too few to say, to be watched. A round with 34.6 on the road had the game's window not in front.

### Both cores with the same settings, six places (2026-12-28, 22:45)
Every table before this had two faults: VI8 drew small things 70 % as far, and VODKA flew with its own defaults, which leave shadows, lighting and particles as the title has them. Now both with the user's profile, draw distance 100 %, three rounds each in the order N V V N N V, display on, window in front (`fair.sh`: all 36 fair; one of VODKA's on the road "contaminated", two rounds without load counters, the first fast drive broken off on both sides).
| Place | VODKA 0.9.2 | 0.0.23 | fps | 1 % low | spikes a minute |
|---|---|---|---|---|---|
| City | 18.9 23.0 22.0 | 23.2 22.4 23.2 | +8 % | 15.2, 15.1 | 1.0, 1.7 |
| Road | 33.5 32.0 31.1 | 35.5 36.8 36.6 | +13 % | 20.3, 24.9 | 5.7, 1.3 |
| Coast | 23.0 23.9 21.7 | 26.5 25.6 27.3 | +16 % | 16.5, 18.4 | 1.3, 1.7 |
| Jason's house | 22.1 21.7 21.8 | 26.3 25.5 24.8 | +17 % | 15.1, 18.4 | 1.7, 0.0 |
| Fast drive | 22.3 17.7 17.6 | 21.4 22.6 22.5 | +16 % | 11.2, 15.0 | 3.3, 1.0 |
| Port Gellhorn | 23.2 24.6 22.8 | 27.6 27.6 28.5 | +19 % | 18.5, 18.5 | 0.0, 4.0 |
| Mean of the six | 23.5 | 26.9 | +14 % | 16.1, 18.4 | 2.2, 1.6 |

**The gain holds with equal settings, but in the city it is small, within the scatter of three rounds, and its 1 % low has not moved.** Port Gellhorn has late pictures VODKA does not have there. These two are what 0.0.24 is for.

### Eleven switches more, twenty-four rounds (2026-12-28, 23:42)
The plan flown twice, the second time with every switch the other way round (`FOLD=1`), so that pairs of switches cannot pass for one. City, 0.0.23, draw distance 100 %, pacing off, cap 60, all fair.
**None helps. One harms much: `LARP_PRIORITY_BOOST=title`, -16 % fps, +13 % time a picture (error 3).** It takes from the title's threads the push Windows gives a thread that has waited: on a full processor who runs next decides as much as how much there is to do. The caches of the translators (`BIND_UNIFIED`, `PROMOTED_STAGE_CACHE`, `BUNDLE_RECORD_CACHE`, `STAND_PREFETCH`) seem to earn their keep (off: 2 to 7 % fewer fps), `STAGED_MEMO`, `TRANSIENT_TABLE_CACHE` and `COMPACT_TRANSIENT_CACHE` make no difference that shows, nor do `TITLE_PRIORITY_MAX=0`, `UNLOCK_SKIP_UNCHANGED=1` (saves 5.6 MB of copies a picture) and `TRANSIENT_SKIP_RETIRED=1`. All stay as they are.

### What even pacing costs with three translators (2026-12-29, 00:04)
City by turns, four rounds each, 0.0.23, the user's settings: on 22.0 21.2 22.6 22.5, 1 % low 15.7, uneven 3 %; off 23.4 23.7 25.3 23.4, 1 % low 11.7, uneven 58 %. **8 % of the mean for a city without steps** (4 % with two translators). The game's window was not in front when it opened in these eight rounds, alike for both; `fly.sh` now looks again after a minute.
The controller lets three late pictures in twenty raise the interval by 2 % and comes down slowly: it swings between 39 and 47 ms where the unheld city takes 40. On trial: one that settles where a given share comes a little late (`VI8_PACE_LATE`, percent).

### Fit's two levels of graphics (2026-12-29, 00:04)
Jason's house, one round each: light 24.0 fps, low 18.2; rich 24.4, low 16.9. Both run, no error in the log; here the processor sets the pace, so neither shows in the speed.

### A pacer of our own, and the program one class higher (2026-12-29, 00:42)
A quick build (`thin.sh`, compared with itself only), each change switched on and off every 60 pictures of long rounds (`VI8_AB`), all fair:
| Trial | time a picture, on less off | pictures over 50 ms in 1000, off and on | steps over 10 ms in 1000 |
|---|---|---|---|
| `pace-share`: the interval settles where 25 % come a little late | -0.4 % (error 0.7) | 13.4, 19.8 | 40, 50 |
| `no-pace`: no even pacing | -1.4 % (0.9) | 5.7, 2.1 | 59, 71 |
| `class-above`: the program in the class above normal, pacing off | -0.7 % (1.0) | **22.4, 11.6** | **121, 92** |

By turns in the city, three rounds each: share 0 % 21.1 25.1 24.8, 1 % low 15.2; 25 % 25.7 24.8 23.2, low 13.8; 40 % 24.4 26.1 24.2, low 13.1. **The own pacer is out: no faster, more late pictures.** The one there was is good. The simulation of its tests had said as much (1.5 % at the most).
Flown again, three long rounds with pacing on and one without: -1.6 % (0.6), -0.7 % (0.4), -0.5 % (0.6), -1.6 % (0.6). **All five together: 1.0 % less time a picture, error 0.3**; pictures over 50 ms in 1000 from 22, 9, 45, 9, 48 to 12, 13, 20, 8, 35. Small and real: on from 0.0.24 (`VI8_OFF=class-above`).

### Memory and start beside the original (2026-12-29, 00:45)
From the thirty-six equal rounds of 28 December: until the world stands 39.7 s against VODKA's 40.6 (its longest 61.8, ours 41.8). Committed at the most 19.6 GB against 17.9: **we take 1.7 GB more**. (The working set, 8.5 against 10.8, does not count large pages and says nothing.) The likely reason are the 3 GB pinned for the layer at the start, whatever the PC has. From 0.0.24 on they follow the PC's memory: 3 GB from 31, 2 from 23, 1 from 15, none below. Whether 2 GB do here as well is to be flown (`VI8_OUR_PAGES_GB=2`). Not tried on a PC with 16 GB.

### 0.0.24 before it went out (2026-12-29, 02:15)
By turns with 0.0.23, the full builds, cap 40, pacing on, everything at 100 %. Time a picture at the same number of draws, so that what happened to be loaded does not count:
| Place | 0.0.23 | 0.0.24 | 0.0.24 with 2 GB pinned |
|---|---|---|---|
| City, 3 rounds each | 39.6 ms (±0.4) | 38.2 (±1.3) | 38.0 (±0.5) |
| Port Gellhorn, 2 rounds each | 33.3 (±0.3) | 32.3 (±0.1) | |

No slower; how much of the 3 % is chance three rounds cannot say. The 1 % lows are alike (city 15.0 and 15.9, Port Gellhorn 19.2 and 18.6), 0.0.24 had more spikes at Port Gellhorn (2 and 5 a minute against 0 and 0).
**2 GB pinned instead of 3 change neither the speed nor the memory** (committed 20.7 GB with 2, 20.6 with 3, 0.0.23 20.9): the 1.7 GB more than VODKA come from somewhere else. A PC with 32 GB keeps 3.
Three of the eight rounds of 0.0.24 broke off (camera not on the route twice, Windows' load counters once), none by a crash. Over all rounds kept that is 18 of 91 for 0.0.23 and 15 of 47 for VODKA: too few to call it worse, and to be watched.

### The pass over the heap's buffer views, and what the class above costs others (2026-12-29, 03:50)
Once a picture one translator makes the changed buffer views of the title's heap ready (300 to 400 in the city). It takes 3.0 to 3.7 ms there, 40 to 70 times a round over 12 ms. Not for the copies of buffers, as thought (0.05 ms): the thread is without a processor for half of that time.
On trial `pass-first`: that thread at the highest priority for as long as the pass lasts. It does what it should: the pass 1.5 ms instead of 3.0, over 8 ms in 4 of 1000 passes instead of 107 (two long rounds, 27,572 passes). **And the picture is no faster:** -0.03 % (error 0.18) over seven long rounds, 949 pairs; pictures over 50 ms in 1000 from 21.4 to 17.8, without the one round that differs 13.6 to 12.9. The others hardly wait for the pass, they put it off. Out again (`rejected/heappass-first.*`); in some of these rounds another window was in front when the title opened, alike for both.
Late pictures of the city (65 to 90 ms) wait 30 to 50 ms for the translators at 7,000 to 13,000 draws: more work, not one place that sticks.

**The class above normal is off again.** Four of eight long rounds broke off because Windows' load counters did not answer, so the time between two answers was looked at, city and Port Gellhorn, by turns: 0.0.23 3.1 s on average (five rounds, 2.6 to 4.0), 0.0.24 4.5 s (seven rounds, 3.5 to 5.9); four more rounds of 0.0.24 code gave 3.1. All together about a third longer. So other programs of a full processor wait longer: a voice chat or a recording would. 1 % is not worth that. From 0.0.25 it is there for who asks (`VI8_ON=class-above`).

### 0.0.25 before it went out (2026-12-29, 04:42)
By turns with 0.0.24, full builds, all fair. Time a picture at the same number of draws: city, three rounds each, 38.5 ms (±1.8) against 39.9 (±0.6); Port Gellhorn, two each, 32.2 (±0.4) against 32.6 (±0.7). **No difference that shows**, so nothing is lost with the class. 1 % lows: city 16.4 against 15.9, Port Gellhorn 19.7 against 20.8.
Time between two answers of Windows' load counters: 3.1 s on average (2.9 to 3.7) against 4.1 (2.9 to 7.2). All five rounds of 0.0.25 ended as they should, two of five of 0.0.24 broke off.

### Where the memory goes: pipelines kept ready (2026-12-29, 05:45)
The 1.7 GB more than VODKA are not the 2 MB pages: with those of the layer and of the title's heap off (city, two rounds each) the start takes 2.5 GB less, the end of the round the same 21 GB. They are the pipelines: on a PC with 28 GB or more VI8 keeps all 71,534 ready that a draw could have to wait for, VODKA 16,143 (`LARP_PRELOAD_NO_DEPTH`, `all` against `auto`).
| 0.0.25, two long rounds each | committed, middle of the round | until the title's render phases are built | stalls with a wait for pipelines |
|---|---|---|---|
| `all`, as it is | 21.5 GB | 38.5 s | none |
| `auto`, as VODKA has it | 19.1 GB | 35 s | none |
| `off`, none but compute | 19.9 GB | | 0.2 to 0.65 s, up to 35 pipelines waited for; 1 % low of the road 13 and 16 instead of 25 |

`auto` looks better for nothing, but only because this way was flown a hundred times and all it draws is known. `off` shows what a place never seen costs, even now that the shader files are packed. **So all stay ready: 2.4 GB against stalls in new places.** Smaller PCs keep to `auto` by themselves.

### The last comparison with the original (2026-12-29, 07:00)
Thirty more flights by turns, 0.0.25 against VODKA 0.9.2, same settings, all fair, the title in front. With the thirty-six of 28 December (0.0.23) eight each in the city and five each elsewhere, ± is the spread of single flights:
| Place | VODKA | VI8 | | 1 % low |
|---|---|---|---|---|
| City | 22.0 ±1.6 | 23.8 ±1.2 | +8.5 %, 2.6 times its error | 14.2 ±2.8, 15.4 ±0.7 |
| Road | 32.6 ±1.0 | 36.5 ±0.5 | +12.0 %, 7.7 | 19.7, 24.8 |
| Coast | 22.7 ±0.8 | 26.3 ±0.6 | +16.1 %, 7.8 | 16.6, 18.1 |
| Port Gellhorn | 24.1 ±1.0 | 27.9 ±0.5 | +16.0 %, 7.8 | 18.8, 18.6 |
| Jason's house | 21.7 ±0.4 | 25.6 ±0.6 | +18.1 %, 12.6 | 15.4, 18.3 |
| Fast drive | 19.3 ±1.9 | 22.7 ±1.9 | +18.0 %, 2.8 | 11.1, 15.1 |

Mean of the places 27.1 against 23.7, 1 % low 18.4 against 16.0. Pictures over 50 ms, a minute, over all flights: 33 against 184; over 66.7 ms 2.3 against 15.0; over 100 ms 0.03 against 0.5. **By the clock there are far fewer late pictures.** Measured against the median of the thirty before (over 1.7 times), Port Gellhorn (3.8 a minute against 0.2) and the city (3.2 against 1.5) have more: the others came faster, the hard ones not as much.
Flights broken off are counted for the part flown: VI8 5 of 33, VODKA 3 of 33 and one marked as disturbed; none by a crash of either.
Card memory by the program's own pools, highest of a round: 4764 MB against 4750, alike.
The picture: with the names made equal, the published 0.9.2 and VI8 differ in nothing of `vi8-shader` that translates and in no replacement shader; in `vi8-gpu` only in pipelines kept, threads, reading of memory, logs and NVIDIA's updater. So the same picture is to be expected; pictures were not laid side by side.

## VIrage from VI8's own releases (2026-12-29, 0.1.2)

On another PC "Fit to this PC" ended with a 404: the launcher fetched VIrage 0.7.3.post1 from the server of the program VI8 came from, and the file is gone there. Its exact source is not published anywhere, so it cannot be passed on under the GPL. VI8 now builds VIrage itself from the published source of 0.7.3 (`scripts/virage/vi8.patch`) and keeps tool and source in the release `tools`.

- The Python part does what 0.7.3.post1 did (compared function by function). The character is frozen again at every tick of the warm-up; how 0.7.3.post1 did that is not known, so rounds of the two are not proven to be alike to the last frame.
- Its own tests: 7 and 61 passed, its package check too. One round over all six places: five passes complete, the last ended near its end with `camera_not_on_route`, as 40 of 160 long rounds did with 0.7.3.post1. The window was not in front throughout, so its frame rates count for nothing.
- Still fetched from another project's releases: `nvngx_latewarp.dll` for Frame Warp (optional, RTX). It is NVIDIA's file and its licence for passing it on is not clear, so it is not put into ours.

## An evening's play, and what stood behind it (2026-12-30, 0.1.4)

The user played for 100 minutes with 0.1.2 (frame generation 2x, cap 30) and found textures that came late or not at all, stutter while driving and a slight tick at an even frame rate. The log of the play and some sixty city rounds with frame generation on (`vice-city-downtown-1`, a build without whole-program optimisation compared with itself) gave four separate causes.

### Textures: a thread at idle priority
`LARP_STREAM_SCORE=1` shows how long a texture waits. A read takes 0.05 to 0.2 ms, yet in most rounds some stood in the queue for one to seven seconds. While they stood **all four readers were asleep** (`NtQueryInformationThread`: waiting, reason 37, their count of context switches unmoved), new wakes did not reach them, and neither did their own time limit of 100 ms. One of the title's threads that submits reads stands at **idle priority**. Submitting wakes the readers; Windows takes all sleepers off its list and then wakes them one by one, the first one woken takes the processor from the idle thread, and the rest sleep until that thread gets a turn, on six full cores after seconds.
| City, pacing off, three rounds each by turns | longest stand in the queue, by round | fps |
|---|---|---|
| as it was | 7.0 s, 0.4 s, 5.8 s | 22.1 ±1.3 |
| that thread at normal, and raised while it wakes (default) | 0.2, 0.2, 0.1 s | 21.1 ±0.4 |
| that thread above normal (`VI8_SUBMITTER=above`) | 0.2, 0.1, 0.1 s | 20.9 ±0.8 |

The frame less is probably no price of the raise: the one round of the old way that did not stall gave 21.1 too, the two that did were faster while less of the city was there. Not shown beyond that.
Tried before, without gain, and out again (`rejected/dstorage-*`): the readers above normal and at the highest priority, a lock nobody sleeps at, helpers off.

### Textures: room counted twice
On an 8 GB card the log said "thinned to level 2" for most of the evening: the target for the card's memory kept 384 MB free for the first generated pictures, though generation had long been running and its memory was in the use already. After it has run once, 128 MB are kept. With the budget held at 6300 MB (`VI8_CARD_BUDGET_MB`), two rounds each by turns: before, both thinned to level 2; now none thinned, the use stayed under the budget, frame rate alike.

### Stutter: no even pacing with generated pictures
Smooth frame pacing stepped aside whenever frame generation was on. It now stays on while DLSS is seen to generate. City, two rounds each: change from one real picture to the next 5.7 to 0.1 ms (median), 25 to 7 ms (95 %); late pictures 110 to 24 a minute; 1 % low of the shown pictures 18.2 to 20.7. *(Corrected the same day: this said it costs 12 % of the mean. The rounds without pacing had textures standing still, and a city that is not all there flies faster. In like rounds pacing is free: 21.1 real fps with, 20.9 without.)* FSR and XeSS keep their own pacing.

### The tick: the title's clock
The title moves its world by the time since its last tick, and its ticks begin unevenly though pictures come evenly. The three calls that read the time for a tick now get a clock that takes even steps (`steady.rs`): the step changes by 1.0 ms from tick to tick instead of 6.7 to 7.2. Known for title version 1.0.2.1 only; elsewhere nothing changes. How it looks was not judged by eye.

### What a finer picture costs with all this in (2026-12-30)
City, Ultra Quality, frame generation 2x, draw distance 70 %, crowd and traffic 75 %, by turns; pictures at the same number of draws, the card's memory with everything on the PC:
| | real fps | memory |
|---|---|---|
| the title's own (Series S) levels, 3 rounds | 21.2 ±0.5 | 6.3 GB |
| lighting, global illumination, parallax, skin, water, particles high, reflections medium, 2 rounds | 20.8 ±0.4 | 6.4 GB |
| the same and the shadows a step or two up, 2 rounds | 20.8 ±0.1 | 6.8 GB |
| the same, draw distance 80 %, tessellation medium, 2 rounds | 20.1 ±0.6 | 6.7 GB |

The card is busy for 57 % of the time: the processor sets the pace, so light and surfaces cost next to nothing. Shadows cost memory, which on 8 GB comes out of the textures in long drives. That these levels look better was not judged from pictures. *(Corrected the same day: for water "high" is 2, and the title itself asks for 4. It was a step down, not up; the other six are truly above the title's own.)*

### 0.1.4 before it went out (2026-12-30, 02:57)
The full build with its final settings (Ultra Quality, frame generation 2x, cap 30, lighting and surfaces above the console, shadows as the console), one flight each, two in the city:
| Place | real fps | shown | longest stand in the texture queue |
|---|---|---|---|
| City | 23.0, 23.1 | 45.2, 45.6 | 0.13 s, 0.35 s |
| Road | 30.0 (the cap) | 59.9 | 0.24 s |
| Port Gellhorn | 27.7 | 55.0 | 0.28 s |
| Jason's house, 2 flights | 24.2, 25.4 | 43.1, 50.7 | 0.48 s, not read |
| Fast drive | 20.7 over the whole flight | 40.9 | 0.74 s |

No texture thinned, none of the seven broke off. **The fast drive still queues for up to 0.7 s**: there it is more reads than two readers do, not a stall (0.1.2 beside it 1.5 s, and textures shown up to 3 s late; its flight broke off, so its 26 fps are of another stretch and do not compare).
The first flight at Jason's house showed 1.8 pictures for each real one and 358 gaps a minute; flown again by turns it did not come back: 0.1.2 175 gaps a minute, 0.1.4 87, without the even clock 56, without the pacing 156. One flight each, the first not explained.

## As fast as it goes with a weak processor (2026-12-30, 0.1.5)

### Three full rounds of 0.1.4 with the finest logs
All six places three times, 18 of 18 flights whole, no thinned texture, no refusal of memory. Shown pictures a second: road 59.9, 60.0, 59.9; city 48.5, 45.4, 46.4; coast 53.5, 52.5, 53.6; Port Gellhorn 55.7, 55.0, 54.8; Jason's house 50.5, 52.3, 50.6; fast drive 43.4, 43.2, 43.3. In about 30 minutes 427 pictures took over 60 ms, 271 of them waiting for the draw translators. With the textures in time, rounds of one build now differ by 0.3 real fps and not by 2.

### Where the processor's time goes in the city
Of six cores the title takes 2.5 to 2.9, flat, with no hot spot; our translators 1.3 to 1.5; the graphics driver 0.5; sound 0.4; the kernel 0.65 to 0.8 of all that. **0.37 to 0.48 of a core went into one thread of NVIDIA's frame generation** that waits for the display by asking the clock without end (`*.dlss_g.thread.flip-tracker`).

### A rest for that thread (`flip-rest`)
Its calls of the clock go through ours, for that thread alone; after 20 µs of nothing but asking it rests half a millisecond at a time. By turns, two rounds each: real 22.1 and 21.9 against 21.2 and 21.1, shown 42.8 against 41.4, late pictures 10 against 18 a minute. In.

### Twenty-three switches in twenty-four rounds, and what was left of them
A Plackett-Burman plan, the promising ones then by turns in the city:
| | rounds | real fps | shown | 1 % low | late pictures a minute |
|---|---|---|---|---|---|
| with the rest above alone | 3 | 22.1 | 42.7 | 23.2 | 18 |
| **more speed**: `LARP_SAFECOPY_COMPACT`, `LARP_UPLOAD_TAILS`, `LARP_DESCRIPTOR_SINGLE_PASS`, three readers and no helpers | 7 | 23.4 | 45.4 | 23.8 | 25 |
| **more even**: the same and translators that stay at normal priority (`LARP_THIN_PRIORITY=normal-unthrottled`) | 6 | 21.6 | 42.0 | 27.2 | 3 |
| the same and five helpers of the title's lists | 2 | 21.5 | 41.5 | 27.5 | 3 |
| the same and four translators | 3 | 21.6 | 41.9 | 20.9 | 35 |

Rounds that lost count of the display (below) are left out. Worse and not taken: two translators, `LARP_SUBRENDER_TARGETED_WAKE`, `LARP_PRELOAD_NO_DEPTH=auto`, `LARP_THIN_SPIN`; two translators at normal priority with `LARP_SUBMIT_AHEAD` fell to 17.6 fps.

### A stricter pacer does not give both
How many late pictures in twenty make the pacer slow down, with more speed: three (as it is) shown 45.0 and 44.7, 1 % low 23.7, 24 late a minute; two 44.0 and 44.6, 24.3, 21; one 43.4 and 44.0, 25.1, 14. The translators' priority does more for less, so it stays at three, and the switch `VI8_PACE_LATES` is out again.

### Generated pictures that go missing until the end of a round
In one start of six to ten NVIDIA's library says `RSYNC: Flip queue is empty!!!` within the first minute, and those rounds, and only those, show 1.7 to 1.8 pictures for each real one until they end (2 is full), 130 to 360 gaps a minute instead of 15 to 50. Three rounds flown before the rest of the thread above was written have it too, so that is not the cause; it is also what Jason's house showed before 0.1.4 went out. Gaps in every five seconds of the flight:
| | |
|---|---|
| nothing done about it, one of six such rounds | 24 25 21 23 20 18 23 28 28 27 23 24 |
| off for one picture and on again | 21 11 4 8 6 5 18 14 20 18 18 18 |
| released, off for 20 pictures, on again | 25 22 20 19 23 15 21 21 23 28 27 31 |
| **the display's buffers made again** (three times, 10 s apart, until it stayed away) | 13 5 6 6 5 5 3 6 4 7 1 5 |
| the same, two more rounds caught on purpose (once was enough) | 0 0 0 0 0 0 1 0 0 0 0 2, and 5 1 0 1 0 0 1 2 0 0 1 |
| a round without the fault | 10 4 2 4 2 1 3 3 4 4 1 2 |

Those three rounds showed 1.91, 1.98 and 1.95 pictures for each real one. So the buffers are made again a second after the library says it, and later each time it comes back. Caught by starting the city again and again until the line came (`build/tmp/catch.sh`, 48 starts, eight with the line; in five of the eight another window stood in front, where nothing is generated and nothing can be seen).

### Even or fast, at all six places, and a middle way that is none
Translators at normal priority all the time gave the city its even pictures, so both went to all six places, two rounds each by turns (shown pictures, late ones a minute; trial builds without whole-program optimisation, so not to be held beside a release):
| Place | even: shown | late | fast: shown | late |
|---|---|---|---|---|
| Road | 59.9, 59.8 | 8, 11 | 59.9, 59.9 | 3, 7 |
| City | 42.6, 42.0 | 3, 3 | 45.6, 44.9 | 16, 17 |
| Coast | 48.7, 48.6 | 31, 17 | 52.3, 51.2 | 42, 36 |
| Port Gellhorn | 51.1, 50.2 | 16, 6 | 53.5, 53.4 | 34, 11 |
| Jason's house | 46.9, 46.9 | 8, 13 | 49.4, 49.5 | 20, 25 |
| Fast drive | 39.2, 40.3 | 43, 36 | 45.1 | 29 |

In the fast drive "even" is worse at everything. Over whole rounds 271 of 275 and 81 of 85 of its pictures that took far too long waited mostly for a translator, some 60 ms each, that got no turn beside the title's threads; with "fast" 17 of 28 and 7 of 10. So a middle way was written (`rejected/patient-translators.patch`): normal priority, and raised only once a submission has waited so long. Two rounds each by turns:
| | city: shown | 1 % low | late | fast drive: shown | 1 % low | late |
|---|---|---|---|---|---|---|
| fast | 43.9, 44.2 | 23.4, 26.1 | 25, 11 | 48.2, 44.9 | 23.7, 22.4 | 32, 35 |
| raised after 1 ms | 45.5, 43.5 | 24.3, 25.2 | 21, 11 | 44.0, 44.4 | 21.6, 19.7 | 29, 46 |
| raised after 3 ms | 44.2, 43.9 | 26.5, 23.2 | 9, 21 | 43.4, 45.6 | 21.4, 23.4 | 30, 28 |
| raised after 8 ms | 42.4, 42.5 | 27.6, 25.1 | 5, 7 | 42.2, 41.3 | 21.1, 18.8 | 21, 43 |

It trades one for the other all the way: 1 and 3 ms are the fast one within its scatter in the city and no better in the drive, 8 ms is the even one. Taken out; the priority stays as it was in 0.1.4. `LARP_THIN_PRIORITY=normal-unthrottled` still gives the even city to who wants it.

### The even clock could end the title (found and mended on 2026-12-30, in 0.1.4 as published)
Three of 174 starts kept from 0.1.4 on closed by themselves (0xC0000409; u2b7MN, IfBIOe, pi6v9b), all while the title was starting, with `min > max` out of `steady.rs`. The clock never lets a tick be shorter than a quarter of the usual one and never runs ahead of the real time; at a very short tick right behind long ones both cannot be had, and `clamp` ends the program when its least is above its most. Loads and hitches bring such ticks, so it could happen in play too. Now the least gives way. A test sends 2000 times 200 ticks from a tenth of a microsecond to 250 ms through it; it failed before with the same message.
**It went out because the rounds that broke off were not read one by one**: the first of the three was missing from a table of that morning and nobody asked why. A round that is missing is a result.

### 0.1.5 at all six places beside 0.1.4, first build (2026-12-30, 14:18)
Three rounds each by turns, whole-program builds, frame generation 2x, cap 30, the player's settings; shown pictures a second, slowest 1 %, late ones a minute:
| Place | 0.1.4 | 0.1.5 | | 1 % low | late |
|---|---|---|---|---|---|
| Road, 3 and 3 | 59.9 | 59.9 | the cap | 45.1, 46.2 | 5, 4 |
| City, 3 and 2 | 46.1 | 49.9 | +8 % | 24.8, 26.0 | 25, 26 |
| Coast, 3 and 2 | 52.9 | 56.4 | +7 % | 27.6, 28.4 | 31, 36 |
| Port Gellhorn, 3 and 2 | 54.9 | 57.2 | +4 % | 25.2, 25.3 | 68, 78 |
| Jason's house, 2 and 2 | 52.4 | 52.7 | alike | 23.6, 25.9 | 68, 44 |
| Fast drive, 2 and 2 | 43.5 | 47.3 | +9 % | 18.7, 24.3 | 52, 30 |

The third round of 0.1.5 ended at the jump to the city with an illegal instruction inside the title (0xC000001D at +0x4dd1ba4, three of its threads at once): in none of some 160 rounds before, and not again in 19 more jumps with the same build (`build/tmp/jump.sh`). Not explained.

### 0.1.5 before it went out, with the clock mended (2026-12-30, 16:41)
Two more full rounds and ten starts with the road and the jump to the city: twelve starts and twelve jumps, no crash, nothing out of our own code. City 49.6 and 49.1 shown, coast 56.0 and 55.8, Port Gellhorn 58.1 and 57.9, Jason's house 54.1; one round ended there as Windows' load counters stopped, the other was marked by the benchmark, and its drive (55.3) is left out of every table. Together with the first build: city 49.6, coast 56.1, Port Gellhorn 57.6, Jason's house 53.2. In three of the starts count of the display's pictures was lost once or twice and set right each time.

## The illegal instruction at the jump, understood (2026-12-30, 0.1.6)
The user allowed 300 bytes of the title's code at that place, read from memory (`build/tmp/look300.ps1`, before and after a jump: the same). The crash at +0x4dd1ba4 lies **two bytes inside** an instruction: `mov qword [rsi],0` (48 c7 06 00000000) at +0x4dd1ba2. With its first byte written over by 1 it reads 01 c7, `add edi,eax`, two bytes long, and then 06, which is no instruction: the crash to the byte, for every thread that comes by, and three came at once.
Who writes a 1? The title's fault known since 0.0.18: at the jump to the city it sets a byte to 1 through a pointer from a pool member that is not filled yet, whatever the memory held before. +0x4dd1ba2 is where a call returns to, just what old stack memory holds. `jump_guard.rs` caught such a pointer only if the write faulted, and it did not: `large.rs` (0.0.15) puts the code into 2 MB pages that stay writable, for hooks set while the title runs.
Mended at the writer, not at the pages, as other programs' hooks (mods, the benchmark) need those writable: that one call goes to the setter by a check, and a pointer into the code is left out and counted. The setter's other callers are as they were. Not caught in the act: once in 34 jumps, and four more with the fix in, whole.
A guess that was wrong on the way: that our own guard, which steps over two bytes too, had done it. It asks for another instruction.
The loader's 60 tests now run with the others (`vi8-build.ps1 -Test`); they had not since VI8 began.

### 0.1.6 before it went out (2026-12-30, 18:46)
Nine starts and nine jumps to the city with the full build, all whole, nothing out of our own code. One full round beside one of 0.1.5, shown: city 50.2 and 50.4, coast 57.3 and 55.3, Port Gellhorn 58.1 and 57.9, Jason's house 52.8 and 55.3, fast drive 48.8 (0.1.5's round ended before it as Windows' load counters stopped; that of 0.1.6 at its end with the benchmark's own "camera not on route"). One round each: alike, no more than that.

## All of the title's code, read and watched for one round (2026-12-30, 0.1.6)
With the user's yes, from memory and the code alone (`tools/vi8-code`, `build/tmp/code-round.sh`; it keeps counts and changes, not the code): 95.2 MB, 26.7 million instructions, 1.5 million calls, 57,000 atomic ones, 2600 pauses. Of the kinds this processor lacks: 7 `clwb`, 4 `clzero`, 19 `extrq`/`insertq`, 4 `monitorx`/`mwaitx`. In play 130 to 2300 exceptions a second in all, whatever their cause (Windows' counter, 40 s around the first jump); at some microseconds each well under a hundredth of a core, by estimate: nothing to gain there.
Over the whole round of six places and five jumps, looked at 511 times in 540 s, **three places changed, all by our own hand**: three of the `clwb` became a jump over them (`console_insn.rs`, `jump_over`), as meant. No stray write this time and no pointer into the code counted, so this neither shows nor refutes what was found about the crash at the jump; the tool is there to catch it.

## Keys and mods (2026-12-30, 0.1.7)
Pitch and roll refused every key that also was a button, so the arrows (the D-pad) could not fly. In the pilot's seat they now yield; Quick Navigation, which D-pad down opens, asks in an aircraft only for a key that does not fly. The turn signals and the high beam are a script for VISE (`tools/vi8-vehicle-lights`), as VI8 has no way of its own to call the title's functions; the core only keeps the two keys quiet at the wheel. Tried in the title with a car made by a trial script: driver told from passenger by `GET_DRIVER_OF_VEHICLE`, left on and off without an error. Moving the player ends the benchmark's flight (`flight_position`), so the right side was not reached; it is the same call.
City rounds with mods and 0.1.6, shown, one each: VISE 1.2.2 alone 47.7, with a pack of 4.7 GB of signs and pictures 47.4 (1.1 GB of it kept in memory, card memory alike); without mods 48.4 and 50.2 the same day.
`native_actions/controls_log.rs` (`VI8_CONTROLS=1`) writes the title's table of controls and every change of what is active: wheel zoom, number keys for weapons and the phone all have controls of their own that the console leaves without a button. JF PC Native Controls (GPL-3.0) binds them all; VI8 already steps aside for it (`LARP_MNK=0`, set by the mod before VI8 reads its keys).
**A trap:** VISE loads through `xinput1_4.dll` beside the core, so it runs in benchmark rounds as well, whatever their mods folder. And a trainer that hooks the title as the benchmark's own module does (ViceX) crashes that module at the start: 0xC0000005 in `virage.dll`, not in VI8.

### 0.1.7 before it went out (2026-12-30, 23:59)
City alone, one round each by turns, shown: 0.1.7 47.3, 0.1.6 45.2, 0.1.7 with JF PC Native Controls 1.5.3 in the round's mods 48.4 (and 44.2 half an hour before, with its log on). No crash, nothing out of our own code: alike within what one round tells. With the mod VI8's keyboard is off, as meant.

## The keyboard built in, and mods as cards (2026-12-31, 0.1.8)
The keyboard is JF PC Native Controls 1.6.0-rc.3 with its pull request 80, built from `keyboard/` and loaded by the core itself (`load_keyboard` in `apps/vi8-runtime/src/mods.rs`) before the title is mapped, as the module wants it. Its copy in `mods` is then left out, else every key would be pressed twice. Benchmark rounds go without it (`LARP_MODS_DIR_ONLY=1`) unless `VI8_KEYBOARD=1`.
Why not the released 1.5.3 with the left mouse button added to the attack lines: the trigger that button plays draws a gun, and with a gun out it would hit whom one stands by; 1.5.3's lock-on in a fight also came only sometimes and Space rarely blocked. Both are mended in 1.6.0 and the pull request, which asks whether a gun is in the hand.
**A fault of our own, found by a test:** the script that makes VI8's key file cut the first three lines off with the head (the hotwire ring and the mouse in the lockpick games). A test now compares the names of all lines with the file it is made from.
Five of the module's menu tests fail on this PC, in the unchanged 1.6.0-rc.3 as well: they type letters, and the keyboard layout here is Persian.
**Updates of mods** were tried for real: Native Quit 0.5.1 to 0.6.0 by the button, by itself at the start, and back; the file is the maker's to the last bit.
Real Florida 3.2.3 to 3.2.4 (1.6 GB) went through the same button: 24 files replaced, and all 6295 files there now have the sums its maker lists. That long download showed a fault: PLAY was blocked meanwhile. Downloads now run beside everything, stop while the title runs and go on where they broke off; GitHub is asked once, not three times, as it answers sixty questions an hour.

### 0.1.8 before it went out (2026-12-31, 04:38 to 07:18)
**What the first rounds showed, and what was wrong with them.** The first ones flew as Series X: a click of mine while looking at the pages had changed that setting, noticed by comparing the rounds' own files. Put back; only the rounds after 05:12 are held against others.
**The keyboard cost speed.** The same core by turns, shown: with its keyboard 45.4 44.5 44.8 43.9, without 46.8 45.6 48.4. A stopwatch in the module said why: every tenth input update it walks over the title's controls, 5700 reads of a few bytes, each a question to Windows, 6.5 ms on the title's input thread and under its lock, at worst 23 ms; and 0.75 ms in every update for the rest, most of it asking for the same keys again.
Now a walk reads whole pages and keeps them for its length (`Pages`), what several steps ask about the mouse is looked up once an update, and Windows is asked for a key once an update (`windows_has`): 270 reads and 1.7 ms for the walk, 0.33 ms for the rest. Over an update that is 0.5 ms where it was 1.4.
City, twelve rounds by turns, all fair, shown:

| | Mean of four | 1 % low | Late pictures a minute | Longest |
|---|---|---|---|---|
| 0.1.8 with its keyboard | 47.5 (47.1 to 47.8) | 25.4 | 22 | 58 ms |
| 0.1.8 without it | 47.7 (46.9 to 48.5) | 23.9 | 30 | 70 ms |
| 0.1.7 | 47.1 (46.7 to 47.5) | 22.9 | 37 | 71 ms |

Alike in the mean; that the slowest pictures are no worse is all the last columns say with four rounds each.
All six places with the first keyboard, as Series X, one round: 59.8, 42.9, 51.9, 53.8, 49.8, 38.7. A second one as Series S broke off after three (59.8, 47.8, 53.2) as Windows' load counters stopped, no fault of the core.

**Three rounds that went wrong**, each read:
- run-eZim83 stood still at the start. Two threads were each inside `NtSuspendThread` and had stopped the other: the benchmark's module and VISE, both putting in hooks. Only a benchmark round has both (`build/tmp/whostops.ps1` shows it).
- run-OPDhGn, 0.1.8: the graphics driver called address 0 inside a Present, 26 s after the start, then no picture for five minutes. The second fault inside this driver in all rounds kept (the first: run-hnCQzm, 28 December). Not explained.
- run-2iaUkp, 0.1.8 without its keyboard: the title read address 0 at +0x164a335, in the second in which the mod Modmee had its model ready and began with the player's body; its log ends there. Never seen before in 800 rounds.
All three had the mods Swipe and Modmee in, 29 rounds; 20 rounds of the same night without them had no fault.
Afterwards nine more starts with Modmee alone: eight whole rounds without a fault (46.1 to 48.0 shown), one marked for load I made myself by publishing the source meanwhile. So one fault in some forty starts with it: its hand in that one is likely by the time, not proven.
All six places with the finished 0.1.8, its keyboard and both mods, as Series S, shown: road 60.0, city 46.8, coast 54.5, Port Gellhorn 56.2, Jason's house 53.3, fast drive 46.3 (the load counters stopped in the last place, near its end). No fault.

## The freezes of four to seven seconds (2026-12-31, 0.1.9)
**Whose they were.** The player said that 0.1.8 had been fine until the mods came, and was right. In 150 rounds kept: none over a second on 30 December, none in 33 rounds of the morning with Modmee in, one in a round that crashed; from 15:51 on, after OStimGTA had been put in at noon, ten rounds of eighteen.
By mod, city, the game on five of the six cores to bring it out (`build/tmp/arms.sh`), the core's rescuer off: no mods 0 freezes, OStimGTA out 0 and 0, Modmee out 4 (4.8 to 5.8 s), all in 4, 0 and 0.
**How.** OStimGTA hooks Barrier, Reset, CopyResource, RSSetViewports and ClearDepthStencilView of every command list, scene or not, and takes a lock there that loops on `_mm_pause()` without an end. The thread that held it lost its turn, the ones that waited were raised above it and kept every core. Caught in the act (`build/tmp/hogwhere.ps1`): during a picture of 1037 ms four threads, 45 of 48 looks at `OStimGTA.asi+0xd0a10`, the loop. Windows lifts a starved thread after some four seconds: that was the length of the freeze.
**Mended** in our builds of the mods with a lock that sleeps (SRWLOCK), in Modmee's `jiggle.inc` as well, which had the same loop. Three rounds with all mods, the rescuer off, five cores: no freeze over a second (longest in flight 75 to 95 ms), 37.1 shown on average where it was 35.9.
**The core's own net** (`vi8-gpu/src/stall/unstick.rs`): a picture 80 ms late has the threads above the usual priority that did nothing but run lowered for a moment. With the old mod: four freezes of 5.1 to 5.9 s without it, none with it, the same moments took 0.19 s. `VI8_UNSTICK=0` turns it off. A first draft counted by `GetThreadTimes`, whose steps of 15.6 ms are too coarse for looks 25 ms apart.
**VISE 1.2.5** puts its handler before ours and writes a line for every instruction of the console that this processor lacks and the core answers: 47000 in half a minute. `vi8-loader/src/console_first.rs` now answers them first; none in its log since.
**Wrong turns, for the record:** Swipe, Mandy's voice, the disk and Modmee's memory search were each suspected before; each was ruled out by measuring. Two crashes in some 55 starts with Modmee, both in the second in which it shapes the body: 0xC000000D in ntdll (a title thread returned to address 0) and run-2iaUkp. Not explained.
**0.1.9 as installed** (core 98DBFE7F5988, all six cores, all mods in, VISE 1.2.5, city, shown): 46.8 and 44.8 on average, 1 % low 25.3 and 25.0, longest in flight 55 and 53 ms, no freeze over a second; the rescuer acted three times and twice, at the start of the flight. 0.1.8 without mods gave 47.7 that morning.

### The Persian translation, once instead of twice (2026-12-31, evening)

`mods` held it as `.asi` and as `.dll`, the same bytes, and VI8 loads both kinds. By its own log the first copy did everything (texts, font, speaker names; 376 097 texts put in within ten minutes of play), the second found the title changed already, waited two minutes and gave up, with 49 MB of tables in memory. One file alone hooks the same places and has put in the same 38 texts by the time the title's menu stands. The benchmark cannot fly with the translation in: it changes the code `virage.dll` looks for ("xbox helper: unexpected code, nothing patched"), under any file name, and the round waits a quarter of an hour for the city. A control round without it: 47.0, 1 % low 25.4, longest 49 ms.

### The scene mod's menu (own build, not part of VI8)

Laid out like the trainer's: a banner, the name of the page with a counter, at most ten rows of one look, a line of help, and what the mouse does. Pages for what comes next, camera, people and clothes, place and settings instead of seventeen rows in one; the list of scenes begins with how people stand, sit or lie and where; each scene says so in words, from its own tags; changed settings are kept by themselves. Persian (`fa.h`), wheel and both buttons of the mouse. The check (`ostim-test`) draws every page in both languages at three sizes and walks through them by key: 234 of 234.

### The Full Mod package, from its ZIP in an empty folder (2026-12-31)

Unpacked, with settings of its own and a stand-in for the title: by itself five of the six mods were in after some twenty seconds, Real Florida (1.65 GB, at 0.7 to 1.5 MB/s) after half an hour; its models and pictures are file for file those of the install in use, Modmee's core was the mended one, the mark was gone. Native Quit 0.7.0 had come out minutes before: the launcher took it instead of the 0.6.0 in the package. Both setups lay down the same files as their ZIPs. Launcher: 673 tests of the program and 514 of the page passed.

## A second engine: Darner's native one beside VI8's core (2027-01-01, night, not published)

**What it is.** Darner (TrustNo1, from Hustler by CoinTosser, GPL-3.0-or-later) makes a Windows program of the title on the player's PC and draws it with a D3D12 renderer of its own. Built here from tag v2026.12.30.01 with `engines/native/vi8.patch`; `darner.exe` lies beside the core, finds the same mods, keyboard and runtimes there, and is chosen in Settings, Advanced, Engine. First start: 26 422 programs in about 7 minutes, then pipelines, 14 minutes before the first round and 25 before the second; later starts take seconds.

**City, no cap, no generated frames, same settings (1472x832 to 1080p), VIrage 1.1.2, by turns.** Native 31.7, 31.3, 32.2, 32.0, 31.7 (median 31 ms); VI8 21.7 and 21.8 (median 45 ms). VI8 flew with its large code pages off, which the new VIrage cannot change (`VI8_OFF=code-pages`).

**All places, cap 30.** Real frames, longest picture in ms:

| Place | VI8, 2x (4v6wO5) | Native, none generated (GWWtwY) | Native as finished, 2x by FSR (oNwGtP) |
|---|---|---|---|
| Abismo Key road | 29.9, 60 | 30.0, 44 | 30.0, 40 |
| City | 25.8, 59 | 29.5, 651 | 29.7, 83 |
| Coast | 29.9, 45 | 29.9, 308 | 30.0, 71 |
| Port Gellhorn road | 29.7, 92 | 30.0, 48 | 30.0, 47 |
| Jason's house | 28.2, 47 | 29.5, 326 | 30.0, 48 |
| Fast drive, 150 km/h | 22.3, 72 | 28.4, 919 | 27.0, 102 |
| Fast drive, 220 km/h | 21.3, 95 | 29.4, 337 | 26.4, 2658 |

The last 2658 is a program compiled for the first time (1628 ms by the log). Shown with generated frames: 56.6 on average. "Quality" in place of "Ultra Quality" gave the same: 29.7 in the city, 27.2 and 27.1 in the drive, so the processor is the limit there. Nor did Darner's own switches help in the drive (control 27.0, 27.0): five recording threads 26.2, 26.3; workers that do not look on for a next job 27.1, 27.1.

**The pauses.** Before the cure eight of thirteen passes had one of 0.3 to 1.1 s, most of them with the title on all six cores and next to nothing that Darner's own sums explain. It is the loop VI8 mended in its core on 30 December: workers wait for their turn in a ring (+0x2426c3) by trying without a pause. `engine/ring_turns.rs` brings that cure. Since then, city four times and the fast drive three times: no such pause; the longest 148 ms but for the compiled program above.

**Wrong turn.** First I brought `unstick` over, which lowers threads that do nothing but run. It acted and the pauses got longer (2.2, 2.2 and 3.1 s in one flight). Taken out again.

**Mods.** VISE 1.2.5 with its plugins, ViceX, the Persian translation and VI8's keyboard all loaded in it; the start screens were in Persian with the keyboard's keys on the prompts (no saves, an empty profile). VISE wrote a line for each of the console's instructions this processor lacks, 2757 in the menus; `console_first.rs` came over too. Not seen yet: the city with the mods in. VIrage 1.1.2 refuses to fly beside VISE.

**The translation off the phone.** `keyboard/apps/native-mod/src/translation.rs` stands at the one call fa_persian takes over and hands it to the title while the phone is out. With the real mod it went in 13 s after the start and the other texts stayed Persian. The phone itself was not looked at.

**RX 580.** See `notes/rx580.md`. Vodka Legacy 0.9.2-a against VODKA 0.9.2 merges into VI8 with two clashes in 148 files (branch `legacy-gpu`, not compiled, not committed).

### 1 January 2027, the morning: the engine by other people's rules, and with the unlocker

**By PortWatch's picture rules** (city, settings at their defaults, upscaler at Quality, no generated frames, no cap): Series S values, 720p to 1080p: native engine 30.2 real frames a second (1 % low 15.9), VI8's first core 22.8 (the round was disturbed). 1440p to 4K on the native engine: 22.4, but with the values of Series S by mistake, as rounds of that engine did not hear of the console until now; to be flown again. The first core ended at its start in 4K (0xC0000409), which is open.

**DLSS frame generation by the MFG unlocker in the native engine**, cap 30, 2x: city 29.3 real (longest 68 ms), fast drive 29.1 and 29.2 (153 and 137 ms).

**Upscaler mode Native (1920x1080 drawn) against Ultra Quality (1472x832)** there, same settings else, both rounds disturbed: city 28.9 against 29.3, 1 % low 15.8; fast drive 27.3 and 28.5 against 29.1 and 29.2, 1 % low 12.7. The card was 79 % busy on average and at 99 % at times, 74 °C and 187 W at the most, its memory at 7.1 GB of 8 in the drive.

**The core for old Radeons** starts here with its cold cache, and makes 106,000 pipelines in play then, one to five a second: nobody should play with it before its shaders are prepared. It keeps a cache of its own now.

**Series S and X, Ultra Quality and Quality, 0.2.0** (native engine, 1080p; 1 January 2027, one round each, all marked disturbed). From a nearly still camera in the city, cap 30, no generated frames, all four hold 30.0; the card's memory 5.6 GB (S, Ultra Quality), 5.5 (S, Quality), 6.3 (X, both), the card 62 to 68 % busy. Enlarged three times the two modes look alike but for slightly rougher edges of reflections in Quality; Series X adds shadows of far things and finer detail far away. In motion, 2x by DLSS, Series X with Quality: city 27.6 real (Series S with Ultra Quality 29.3), fast drive 26.6 and 26.9 (29.1, 29.2), memory up to 7.2 GB. The processor is the limit, so Quality gives nothing back for Series X.

### 1 January 2027, the evening: a game of three hours on 0.2.1 (Series S with better textures, all mods but OStimGTA)
322,500 pictures, 56,888 lines. No freeze of seconds; seven pictures over half a second: six waited for a program compiled for the first time, one (1025 ms) is unexplained. 21 to 27 real frames in drives, with 5.6 of 6 processors in use.

- **`unstick` was a wrong turn for the second time.** It acted on 61 or more pictures and lowered the threads that unpack the world (`pc-reads`, 36 times) and that compile what the picture waited for (22 times). It had been taken out on the morning of this day for making pauses longer, and brought back without reading that. Off now.
- **The flip tracker's rest was missing in the native engine.** NVIDIA's thread turned in all but a few of those pictures. Brought over (`render/flipwait.rs`), it takes hold in the game.
- **The pool of the streamed world was full twice** (16:11 and 16:26 UTC, 3977 MiB, textures 1459 of a budget of 691): 29,000 requests refused, roads and houses among them. Textures over their budget are made smaller from 15/16 of the pool on. Not seen acting yet.
- **Loading threads were 20 to 35 ms late in the player's drives, 3 to 8 ms in a flight without mods.** What makes the difference (mods, traffic, police) is open.
- One fast drive with all that (85bTby, marked disturbed): 28.3 and 28.0 real frames (29.0 and 26.9 before), pictures late by handing lists over 9 in 1000 (15.7 to 20.8 in four earlier drives of that length). No proof of more speed.
- Keys: a mouse button both selected and stepped to the next item in the trunk and the weapon wheel, as those two lines lacked `none`; the radio shared R with reload and prompts; picking up a weapon shared Tab with the wheel. JF's 1.7.0-rc.3 was tried for a merge: 17 files clash and it hooks the same calls as VI8's prompt guard; left for later.
