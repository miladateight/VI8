<p align="center"><img src="art/banner.svg" alt="VI8: your Xbox Series title, smooth on Windows" width="100%"></p>

<p align="center">
  <a href="https://github.com/miladateight/VI8/releases/latest"><img src="https://img.shields.io/github/v/release/miladateight/VI8?style=for-the-badge&label=download&labelColor=170d26&color=ff5f86" alt="Newest version"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-ff8a4c?style=for-the-badge&labelColor=170d26" alt="Windows 10 and 11, 64 bits">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-GPL--3.0-ffc15e?style=for-the-badge&labelColor=170d26" alt="GPL 3.0"></a>
  <a href="VERSIONS.md"><img src="https://img.shields.io/badge/every%20version-measured-37e6c0?style=for-the-badge&labelColor=170d26" alt="Every version is measured"></a>
</p>

<p align="center"><b>
  <a href="#-download">Download</a> &nbsp;·&nbsp;
  <a href="#-first-start">First start</a> &nbsp;·&nbsp;
  <a href="#%EF%B8%8F-will-it-run-on-my-pc">Will it run on my PC?</a> &nbsp;·&nbsp;
  <a href="#-how-it-works">How it works</a> &nbsp;·&nbsp;
  <a href="VERSIONS.md">Versions</a>
</b></p>

**VI8 runs an Xbox Series title you own on a Windows PC.** It is no emulator: the title's own code runs directly on your processor, and VI8 answers for the console around it, from its graphics to its sound, storage and controllers. It is written in Rust and built for one thing above all: **pictures that come evenly**.

> [!IMPORTANT]
> No game files, game code, assets or saves are in here. You need your own copy of the title. VI8 is independent of the game's developer and publisher.

<p align="center"><img src="art/launcher.jpg" alt="The launcher, with the processor and card of the PC it runs on" width="92%"></p>

## ✨ What it does for you

| | |
|---|---|
| 🎯 **Fits itself to your PC** | Flies three rounds over the city, measures, and writes a profile for your processor, card and memory |
| 🌊 **Keeps pictures even** | Smooth pacing holds each picture so that they come at a steady beat, also below the frame cap |
| ⚡ **Uses every core it has** | The title's draw calls are translated by several threads at once, as many as your processor carries |
| 🧊 **Avoids stalls** | Pipelines are ready in memory before they are needed, and read from a few large files instead of thousands |
| 🧠 **Puts spare memory to work** | With 32 GB the title's code and heaps lie in large pages, which spares the processor |
| 🛟 **Survives a known crash** | The title's crash at a jump to another area is caught, and the game goes on |
| 🖼️ **Modern upscaling** | DLSS, FSR and XeSS, at native resolution where the card has room |
| 🎛️ **A launcher you will like** | Every setting explained, profiles, mods, saves, benchmark and health checks, in 15 languages |

## 🌆 How fast

<p align="center"><img src="art/speed.svg" alt="Frames a second, place by place" width="100%"></p>
<p align="center"><sub>SPEEDNOTE</sub></p>

## 🌴 Download

| | File on the [releases page](https://github.com/miladateight/VI8/releases/latest) | |
|---|---|---|
| **Setup** | `VI8-…-Setup.exe` | Installs for you alone, without administrator rights |
| **Portable** | `VI8-…-portable.zip` | Unpack it anywhere and start `VI8.exe` |

The programs are not signed, so Windows may ask before the first start. `SHA256SUMS.txt` on the same page tells whether a download is whole.

## 🌅 First start

1. **Choose your game folder.** The rest of VI8 is already in its place.
2. **Bring your saves**, or skip it.
3. **Prepare the shaders.** This takes a while, once.
4. **Lean back.** VI8 flies its three rounds, about ten minutes, and picks upscaler, sharpness, textures, draw distance and frame cap from what it measured. Leave the PC alone meanwhile.

Step 4 can be done again at any time, after a new card for example: **System → Benchmark → Fit to this PC**. It writes a profile of its own, so *Undo* brings your settings back.

## 🛣️ Will it run on my PC?

| | Needed | Good |
|---|---|---|
| **Card** | NVIDIA RTX, or AMD RX 6000 and newer | 8 GB of its own memory or more |
| **Processor** | 64 bits with AVX2 | 6 cores or more: in the city the processor is what counts |
| **Memory** | 16 GB | 32 GB |
| **Disk** | SSD | NVMe |
| **System** | Windows 10 or 11, 64 bits, with a new graphics driver | |

- Cards with 6 GB, such as the RTX 4050, get smaller textures.
- AMD cards get FSR in place of DLSS. Support for them is experimental.
- Older cards, such as the RX 580, **cannot run it**: they lack things the title's shaders are made of. VI8 asks your card and names what is missing.

**Tested on** so far:

| Processor | Card | Memory | Picture | System |
|---|---|---|---|---|
| Intel Core i5-9500, 6 cores | NVIDIA RTX 3070, 8 GB | 32 GB DDR4 | 1920×1080, 60 Hz | Windows 11 |

Other PCs should work and are not proven yet. If yours does, or does not, tell it in an [issue](https://github.com/miladateight/VI8/issues).

## 🔬 How it works

```mermaid
flowchart LR
  T["The title's code<br/>runs on your processor"] --> C["Calls to the console"]
  C --> G["Graphics<br/>written down, then translated<br/>by several threads"]
  C --> S["Sound, storage,<br/>input, saves"]
  G --> D["Direct3D 12"]
  D --> U["DLSS, FSR or XeSS"]
  U --> P["Even pacing"]
  P --> M["Your screen"]
```

- **The title is not emulated.** Console and PC share the same kind of processor, so its code runs as it is.
- **A draw call is only written down** when the title makes it. Threads of VI8 translate it beside the title, so that the title's own threads go on.
- **Shaders are translated once**, kept on disk and made ready before play.
- **The core is compiled from what it really does in play** (a profile taken in the game), its sound and unpacking code for the vector units of your processor.
- **Nothing is kept on faith.** A change stays only if rounds flown by turns show that it helps. What did *not* work is written down too, in [VERSIONS.md](VERSIONS.md).

<details>
<summary><b>Building it yourself</b></summary>

<br>

Rust (stable, MSVC), the Windows SDK and Node.js are needed. See [CONTRIBUTING.md](VI8-next/CONTRIBUTING.md). The core:

```powershell
cargo build --release --locked -p larp --bin vodka --target x86_64-pc-windows-msvc
```

With LLVM's `clang-cl` on the path the C parts are built with it (`CC_PREFER_CLANG_CL_OVER_MSVC=1`). `vi8-build.ps1` makes the profiled builds and `vi8-pack.ps1` the files of a release.

| Folder | |
|---|---|
| `VI8-next/` | the source: core, launcher, shaders, documents |
| `tools/` | measuring tools: `vi8-prof`, `vi8-freeze`, `vi8-why`, `vi8-map`, `vi8-pages`, `vi8-loop` |
| `rejected/` | ideas that were tried and did not help |

</details>

## 🌙 Licence and thanks

GNU General Public License v3, see [LICENSE](LICENSE). VI8 is a fork of [VODKA](https://vodka.build/) 0.9.2 by **skuza** and its contributors, changed since December 2026; every change is in this repository's history. Thank you to them, to everyone who worked on `larp` before, and to The VIrage Team for the benchmark.
