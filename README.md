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

## What is different from VODKA 0.9.2

- Spare RAM is used to spare the processor: decoded data and all pipelines stay in memory, and the title's code and heaps lie in 2 MB pages.
- Fewer stalls: pipeline files packed into a few large ones, and a busy loop in the title's ring queue that now gives up the processor.
- Built with the profile of this very PC (PGO).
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

## Licence

GNU General Public License v3, as VODKA: see [LICENSE](LICENSE). Changed from the original since December 2026; the changes are in this repository's history. Thanks to skuza and all contributors of VODKA and `larp`.
