# The Native engine

[Darner](https://git.gtahub.st/TrustNo1/Darner) is by **TrustNo1** and its contributors, and the way it takes is from **Hustler** by **CoinTosser**; both are GPL-3.0-or-later. VI8 does not claim either. Since 0.2.0 VI8 plays with it unless the player chooses the first core (Settings → Advanced → Engine → Classic). Both use the same saves, settings, keys and mods; the saves are backed up before this engine first writes among them. Its logs are in `data-native`, its caches in `cache-native`.

Instead of hosting the title, this engine makes a Windows program of it on the player's PC, from the player's own copy, and draws it with a Direct3D 12 renderer of its own. The first start makes the title's shaders and takes long. Nothing of the title is part of this repository, and the title's folder is only read.

Built from tag `v2026.12.30.01`, commit `ff37fe3ab4c2653c641c1792d7e5d363b0c464c4`, with `vi8.patch`:

- **Freezes of a third of a second to some seconds on processors with few cores.** The title's workers wait for their turn in a ring by trying without a pause; on six cores they can keep every one of them from the very worker they wait for. They give the processor up now (`engine/ring_turns.rs`, as in VI8's own core; `DARNER_RING_TURNS=0` leaves it as it was).
- **Freezes of five to seven seconds on the same processors**, from other loops of that kind, of the engine's, the driver's or a mod's. `engine/unstick.rs` lowers the threads that did nothing but run while a picture was late. Off since the second build of 0.2.1, as it mostly met the threads that unpack the world and compile (`DARNER_UNSTICK=1` tries it).
- **Half a core for nothing.** The thread with which DLSS frame generation watches the display asks the clock without end; it rests between its looks (`render/flipwait.rs`, as in VI8's own core; `DARNER_FLIP_REST=0` leaves it out).
- **Roads and houses refused.** All of the streamed world lies in one pool. Once textures over their budget fill it, they are made smaller until there is room (`system/streamed.rs`; `DARNER_PC_TEXTURES_SHRINK=0` leaves them).
- **Frame generation that stayed off.** After two starts that ended early the engine left Streamline out for good, and on an RTX 20 or 30 nothing else of DLSS makes pictures. One start without it is enough now (`render/streamline.rs`).
- `DARNER_ONLY_PREPARE=1`: a start that makes everything that is made before play, says how far it is on its output, without a window, and ends (the launcher's *Prepare shaders*).
- **Names.** Both programs carry VI8's name, version and icon for Windows (`system/named.rs`), and the texts say VI8. The one that starts the engine is `VI8-Engine.exe` in a package.
- **A mod loader that writes a line for every illegal instruction.** The title uses some instructions of the console's processor that this PC's lacks, a thousand a second and more, and the engine answers each as an exception. VISE from 1.2.5 on takes them for crashes. They are answered before any mod sees them now (`darner-loader/console_first.rs`, as in VI8's own core).
- `DARNER_FORMER_KEYS=1`: options this engine has renamed stay in the settings file by the names VI8 knows them by (`darner-pc/settings/file.rs`).
- **VI8's own look** (`DARNER_VI8=1`, which the launcher sets): the menu is VI8's, laid out, named and ordered as in VI8's first core and painted by the same code (`vi8-overlay`; `panels/f1/overlay/vi8_menu.rs`, `panels/f1/vi8_rows.rs`), and so are the frame panel and the notices (`panels/overlay/vi8.rs`). Their keys come from VI8's settings (`DARNER_VI8_KEYS`). Darner's quick page, trainer and page for playing together are left out. What a setting does is Darner's, and so is whatever VI8's menu has no place for. Who made the engine stands in VI8's credits.
- `DARNER_NO_PROXIES=1` leaves the mod loader beside `darner.exe` out, for benchmark rounds.

`build.ps1` fetches that tag, applies the patch and makes `darner.exe` (`VI8-Engine.exe` in a package); `-Train` and `-Merge` make the profile of the game it is best compiled with.
