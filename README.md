# VI8

VI8 is a personal fork of [VODKA](https://vodka.build/) v0.9.2 (by **skuza**, itself a fork of `larp`), a Windows x64 compatibility layer for Xbox Series titles. It is tuned for **one PC** and has its own launcher:

| Part | |
|---|---|
| Processor | Intel Core i5-9500 (6 cores, 6 threads) |
| Card | NVIDIA RTX 3070, 8 GB, no Resizable BAR |
| Memory | 32 GB DDR4-2666 |
| Picture | 1920x1080 at 60 Hz, Windows 11 |

It is not an official VODKA build and not supported by its authors. On another PC the original is the better choice.

**No game files, game code, assets or saves are in here.** You need your own copy of the title. This project is independent of the game's developer and publisher.

## Download

[Releases](https://github.com/miladateight/VI8/releases): a setup and a portable zip for every version of which the exact build still exists. The setup installs into `%LOCALAPPDATA%\VI8`, beside an installed VODKA and without touching it. The programs are not signed, so Windows may ask before the first start.

## What is different from VODKA 0.9.2

- Spare RAM is used to spare the processor: all pipelines stay in memory, and the title's code and heaps lie in 2 MB pages.
- Fewer stalls: pipeline files packed into a few large ones, and a busy loop in the title's ring queue that now gives up the processor.
- Built with the profile of this very PC (PGO).
- A guard for the title's crash at a jump to another area.
- The C parts (sound decoder, unpacking, allocator) built with clang-cl.
- An own launcher, `VI8.exe`, with an own look and more frame caps (20, 25, 30, 35, 40, 60, 120).
- Tools that show where time goes: `tools/vi8-prof`, `vi8-freeze`, `vi8-why`, `vi8-map`, `vi8-pages`, `vi8-loop`.

Every version, what it changed and what was measured, including what did not work, is in [VERSIONS.md](VERSIONS.md). The tag `vodka-0.9.2` is the untouched source; `git diff vodka-0.9.2 main -- VI8-next` shows all changes.

## Layout

| Folder | |
|---|---|
| `VI8-next/` | the source: core, launcher, shaders, documents |
| `tools/` | measuring tools |
| `rejected/` | ideas that were tried and did not help |

## Building

Rust (stable, MSVC), the Windows SDK and Node.js are needed. See [VI8-next/README.md](VI8-next/README.md) and [CONTRIBUTING.md](VI8-next/CONTRIBUTING.md); the core is

```powershell
cargo build --release --locked -p larp --bin vodka --target x86_64-pc-windows-msvc
```

With LLVM's `clang-cl` on the path the C parts are built with it (`CC_PREFER_CLANG_CL_OVER_MSVC=1`): the sound decoder is 7 to 10 % faster and its samples stay the same to the last bit. `vi8-build.ps1` makes the profiled builds, `vi8-pack.ps1` the files of a release.

## Licence

GNU General Public License v3, as VODKA: see [LICENSE](LICENSE). Changed from the original since December 2026; the changes are in this repository's history. Thanks to skuza and all contributors of VODKA and `larp`.
