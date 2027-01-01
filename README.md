<p align="center"><img src="art/iran.svg" alt="Iran" width="92"></p>

<p align="center"><b>English</b> &nbsp;·&nbsp; <a href="README.fa.md">فارسی</a> &nbsp;·&nbsp; <a href="README.de.md">Deutsch</a> &nbsp;·&nbsp; <a href="README.ar.md">العربية</a></p>

<p align="center"><img src="art/banner.svg" alt="VI8" width="100%"></p>

<p align="center">
  <a href="https://github.com/miladateight/VI8/releases/latest"><img src="https://img.shields.io/github/v/release/miladateight/VI8?label=download&style=for-the-badge&labelColor=170d26&color=ff5f86" alt="Download"></a>
  <a href="https://github.com/miladateight/VI8/releases"><img src="https://img.shields.io/github/downloads/miladateight/VI8/total?label=downloads&style=for-the-badge&labelColor=170d26&color=ff7a6a" alt="Downloads"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-ff8a4c?style=for-the-badge&labelColor=170d26&color=ff8a4c" alt="Windows 10, 11 x64">
  <img src="https://img.shields.io/badge/Rust-core-ffa24d?style=for-the-badge&labelColor=170d26&color=ffa24d" alt="Rust">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-GPL--3.0-ffc15e?style=for-the-badge&labelColor=170d26&color=ffc15e" alt="GPL-3.0"></a>
</p>

<p align="center"><b><a href="#what">What it does</a> &nbsp;·&nbsp; <a href="#speed">How fast</a> &nbsp;·&nbsp; <a href="#download">Download</a> &nbsp;·&nbsp; <a href="#start">First start</a> &nbsp;·&nbsp; <a href="#pc">Will it run?</a> &nbsp;·&nbsp; <a href="#how">How it works</a></b></p>

**VI8 runs an Xbox Series title you own on a Windows PC.** It is no emulator: on your PC and from your own copy VI8 makes a Windows program of the title, whose own code runs directly on your processor, and answers for the console around it, from graphics to sound, storage and controllers. It is written in Rust and built for one thing above all: **pictures that come evenly**.

> [!IMPORTANT]
> No game files, game code, assets or saves are in here. You need your own copy of the title. VI8 is independent of the game's developer and publisher.

<p align="center"><img src="art/launcher.jpg" alt="VI8" width="92%"></p>

<p align="center"><img src="art/keyboard.jpg" alt="" width="46%"> &nbsp; <img src="art/mods.jpg" alt="" width="46%"></p>

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="what"></a>

## ✨ What it does for you

| | |
|---|---|
| 🎯 **Fits itself to your PC** | Flies three rounds over the city, measures, and writes a profile for your processor, card and memory |
| 🌊 **Keeps pictures even** | Smooth pacing brings each picture at a steady beat, also below the frame cap |
| ⚡ **A native engine** | The title as a Windows program with a Direct3D 12 renderer of its own: 31.7 frames a second in the city against 21.7 before (i5-9500, RTX 3070, same settings) |
| 🧊 **Avoids stalls** | Pipelines are ready in memory before they are needed |
| 🧠 **Puts spare memory to work** | With 32 GB the title's code and heaps lie in large pages, which spares the processor |
| 🛟 **Survives a known crash** | The title's crash at a jump to another area is caught, and the game goes on |
| 🖼️ **Modern upscaling** | DLSS, FSR and XeSS, at native resolution where the card has room |
| ⌨️ **Keys as on the PC** | Every action has a key of its own, shown on a picture of the keyboard and changed with one click |
| 🧩 **Mods in order** | One switch for each mod, updates from its maker's own page, and a way back |
| 🔄 **Keeps itself up to date** | Finds new versions, checks their sum, installs them on one click and opens again |
| 🎛️ **A launcher you will like** | Every setting explained, profiles, mods, saves and health checks, in 15 languages |

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="speed"></a>

## 🌆 How fast

Frames a second, place by place. The bright number is the average, the one inside the bar the slowest hundredth of the pictures. No generated frames.

<p align="center"><img src="art/speed.svg" alt="FPS" width="100%"></p>

<sub>**Measured with VI8's first engine, before 0.2.0**; the native one is faster, see [the versions](VERSIONS.md). Core i5-9500, RTX 3070, 1920×1080, DLSS at native resolution, cap 40, full crowds and traffic. Mean of eight flights in the city and five at every other place, December 2026: 8 to 18 % more than the original, flown by turns with the same settings. [All figures](VERSIONS.md).</sub>

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="download"></a>

## 🌴 Download

| | On the [releases page](https://github.com/miladateight/VI8/releases/latest) | |
|---|---|---|
| **Setup** | `VI8-…-Setup.exe` | Installs for you alone, without administrator rights |
| **Portable** | `VI8-…-portable.zip` | Unpack it anywhere and start `VI8.exe` |
| **Full Mod** | `VI8-Full-Mod-…` | VI8 with a set of good mods that go in by themselves: [which, and whose they are](mods/FULL-MOD.md). About 1.7 GB more come from the makers' pages at the first start |

The programs are not signed, so Windows may ask before the first start. `SHA256SUMS.txt` on the same page tells whether a download is whole. From 0.0.22 on VI8 updates itself.

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="start"></a>

## 🌅 First start

1. **Choose your game folder.** The rest of VI8 is already in its place.
2. **Bring your saves**, or skip it.
3. **Press PLAY.** The first start makes the game's program and its shaders on your PC and takes several minutes, once.
4. **Have it fitted.** **System → Benchmark → Fit to this PC**: VI8 flies three rounds, about ten minutes, and picks upscaler, sharpness, textures, draw distance and frame cap from what it measured. Leave the PC alone meanwhile.

Step 4 can be done at any time. It writes a profile of its own, and *Undo* brings yours back.

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="pc"></a>

## 🛣️ Will it run on my PC?

| | Needed | Good |
|---|---|---|
| **Card** | NVIDIA RTX, or AMD RX 6000 and newer | 8 GB of its own memory or more |
| **Processor** | 64 bits with AVX2 | 6 cores or more: in the city the processor is what counts |
| **Memory** | 16 GB | 32 GB |
| **Disk** | SSD | NVMe |
| **System** | Windows 10 or 11, 64 bits | A new graphics driver |

- Cards with 6 GB, such as the RTX 4050, get smaller textures.
- AMD cards get FSR in place of DLSS. Support for them is experimental.
- Radeon cards before the RX 6000, such as the RX 580, get a core of their own. **It has not been tried on a real one yet**; others report 8 to 18 frames a second there.

**Tested on** a Core i5-9500 with an RTX 3070 (8 GB), 32 GB of memory and Windows 11. Other PCs should work and are not proven yet: tell how it goes in an [issue](https://github.com/miladateight/VI8/issues).

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="how"></a>

## 🔬 How it works

```mermaid
flowchart LR
  T["The title's code<br/>on your processor"] --> C["Calls to the console"]
  C --> G["Graphics: written down,<br/>translated by several threads"]
  C --> S["Sound, storage, input, saves"]
  G --> D["Direct3D 12"] --> U["DLSS · FSR · XeSS"] --> P["Even pacing"] --> M["Your screen"]
  classDef a fill:#221436,stroke:#ff5f86,color:#fff5f8
  class T,C,G,S,D,U,P,M a
```

- **The title is not emulated.** Console and PC share the same kind of processor, so its code runs as it is.
- **Two engines.** The native one ([Darner](https://git.gtahub.st/TrustNo1/Darner) by TrustNo1, after Hustler by CoinTosser, with [VI8's changes](engines/native)) plays unless you choose otherwise. *Classic* is VI8's first one, in **Settings → Advanced → Engine**. Both use the same saves, settings and mods.
- **Shaders are translated once**, kept on disk and made ready before play.
- **The core is compiled from what it really does in play**, with a profile taken in the game.
- **Nothing is kept on faith.** A change stays only if rounds flown by turns show that it helps. What did *not* work is written down too, in [LAB.md](LAB.md).

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="build"></a>

## 🛠️ Building it yourself

Rust (stable, MSVC), the Windows SDK and Node.js are needed; see [CONTRIBUTING.md](VI8-next/CONTRIBUTING.md). `VI8-next/` holds the source, `engines/native/` what makes the native engine (`build.ps1`), `tools/` the measuring tools, `rejected/` ideas that did not help. The core:

```powershell
cargo build --release --locked -p vi8-runtime --bin vi8-runtime --target x86_64-pc-windows-msvc
```

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="thanks"></a>

## 🌙 Licence and thanks

GNU General Public License v3, see [LICENSE](LICENSE). VI8 is a fork of [VODKA](https://vodka.build/) 0.9.2 by **skuza** and its contributors, changed since December 2026; every change is in this repository's history. Everyone whose work is in it: [CREDITS.md](CREDITS.md). Thank you to them, to everyone who worked on `larp` before, and to The VIrage Team for the benchmark.
