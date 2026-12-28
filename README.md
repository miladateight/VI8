<p align="center"><img src="art/banner.svg" alt="VI8, a fork of VODKA" width="100%"></p>

<p align="center">
  <a href="https://github.com/miladateight/VI8/releases/latest"><img src="https://img.shields.io/github/v/release/miladateight/VI8?style=for-the-badge&label=download&labelColor=170d26&color=ff5f86" alt="Newest version"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-ff8a4c?style=for-the-badge&labelColor=170d26" alt="Windows 10 and 11, 64 bits">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-GPL--3.0-ffc15e?style=for-the-badge&labelColor=170d26" alt="GPL 3.0"></a>
  <a href="VERSIONS.md"><img src="https://img.shields.io/badge/every%20version-measured-37e6c0?style=for-the-badge&labelColor=170d26" alt="Every version is measured"></a>
</p>

<p align="center"><b>
  <a href="#-download">Download</a> &nbsp;·&nbsp;
  <a href="#-first-start">First start</a> &nbsp;·&nbsp;
  <a href="#-will-it-run-on-my-pc">Will it run on my PC?</a> &nbsp;·&nbsp;
  <a href="#-what-is-different">What is different</a> &nbsp;·&nbsp;
  <a href="VERSIONS.md">Versions</a>
</b></p>

VI8 is a fork of [VODKA](https://vodka.build/) 0.9.2, a Windows compatibility layer for Xbox Series titles. It goes after **even pictures**: fewer stalls, better slow moments, and a launcher that fits the settings to your PC by itself.

> [!IMPORTANT]
> No game files, game code, assets or saves are in here. You need your own copy of the title. VI8 is independent of the game's developer and publisher, and it is not an official VODKA build.

<p align="center"><img src="art/speed.svg" alt="In the city, average and 1 % low, VODKA 0.9.2 against VI8" width="100%"></p>
<p align="center"><sub>Five fair rounds each, flown by turns with the same settings: i5-9500, RTX 3070, 1080p, DLSS at native resolution.</sub></p>

<p align="center"><img src="art/launcher.jpg" alt="The launcher, with the processor and card of the PC it runs on" width="86%"></p>

## 🌴 Download

| | File on the [releases page](https://github.com/miladateight/VI8/releases/latest) | |
|---|---|---|
| **Setup** | `VI8-…-Setup.exe` | Installs for you alone, without administrator rights, beside an installed VODKA and without touching it |
| **Portable** | `VI8-…-portable.zip` | Unpack it anywhere and start `VI8.exe` |

The programs are not signed, so Windows may ask before the first start. `SHA256SUMS` on the same page tells whether a download is whole.

## 🌅 First start

1. **Choose your game folder.** The rest of VI8 is already in its place.
2. **Bring your saves**, or skip it.
3. **Prepare the shaders.** This takes a while, once.
4. **VI8 fits itself to your PC.** It reads your processor, card and memory, flies three rounds over the city and picks upscaler, sharpness, textures and frame cap from what it measured. About ten minutes; leave the PC alone meanwhile.

You can do step 4 again at any time, after a new card for example: **System → Benchmark → Fit to this PC**. *Undo* brings your own settings back.

## 🛣️ Will it run on my PC?

| | Needed | Good |
|---|---|---|
| **Card** | NVIDIA RTX, or AMD RX 6000 and newer | 8 GB of its own memory or more |
| **Processor** | 64 bits with AVX2 | 6 cores or more: in the city the processor is what counts |
| **Memory** | 16 GB | 32 GB, which VI8 uses to spare the processor |
| **Disk** | SSD | NVMe |
| **System** | Windows 10 or 11, 64 bits, with a new graphics driver | |

- Cards with 6 GB, such as the RTX 4050, get smaller textures.
- AMD cards get FSR in place of DLSS. Support for them is experimental, as in VODKA.
- Older cards, such as the RX 580, **cannot run it**: they lack things the title's shaders are made of. VI8 asks your card and names what is missing.

**Tested on** so far:

| Processor | Card | Memory | Picture | System |
|---|---|---|---|---|
| Intel Core i5-9500, 6 cores | NVIDIA RTX 3070, 8 GB | 32 GB DDR4 | 1920×1080, 60 Hz | Windows 11 |

Other PCs should work and are not proven yet. If yours does, or does not, tell it in an [issue](https://github.com/miladateight/VI8/issues).

## 🌆 What is different

| | |
|---|---|
| **Fits itself** | Three measured rounds instead of guessing at presets |
| **Fewer stalls** | Pipelines ready in memory, their files packed into a few large ones, and NVIDIA's model updater kept from running beside the game |
| **Spare RAM spares the processor** | With 32 GB the title's code and heaps lie in 2 MB pages |
| **A guard for a known crash** | The title's crash at a jump to another area is caught, and the game goes on |
| **Built with a profile** | The core is compiled from what it really does in play (PGO), its C parts with clang-cl |
| **More frame caps** | 20, 25, 30, 35, 40, 60 and 120, with smooth pacing below them |
| **Own launcher** | The night drive you see above, in 15 languages |

What each version changed and what was measured, including what did *not* work, is in **[VERSIONS.md](VERSIONS.md)**. The tag `vodka-0.9.2` is the untouched source, so `git diff vodka-0.9.2 main -- VI8-next` shows every change.

<details>
<summary><b>Building it yourself</b></summary>

<br>

Rust (stable, MSVC), the Windows SDK and Node.js are needed. See [VI8-next/README.md](VI8-next/README.md) and [CONTRIBUTING.md](VI8-next/CONTRIBUTING.md). The core:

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

GNU General Public License v3, as VODKA: see [LICENSE](LICENSE). Changed from the original since December 2026; the changes are in this repository's history. Thanks to **skuza** and everyone who worked on VODKA and `larp`, and to The VIrage Team for the benchmark.
