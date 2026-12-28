# The source of VI8

| Folder | |
|---|---|
| `apps/vi8-runtime` | the core, `vi8-runtime.exe`: starts the title, its hooks, preparing shaders |
| `crates/vi8-gpu` | graphics: the title's lists and draws on Direct3D 12, pipelines, upscalers, pacing |
| `crates/vi8-shader` | the title's shaders into DXIL |
| `crates/vi8-hle` | the console's system calls: memory, threads, files, input, sound |
| `crates/vi8-loader`, `vi8-pe` | the title's image into memory |
| `crates/vi8-core`, `vi8-game`, `vi8-pipeline`, `vi8-formats` | shared tools, what is known of the title, shader containers, file formats |
| `crates/vi8-opus`, `vi8-deflate` | sound decoder and unpacking, for the processor's vector units |
| `crates/vi8-overlay`, `vi8-ultrawide`, `vi8-tracy` | F9 and F10, wide pictures, profiling |
| `launcher` | `VI8.exe`: Tauri, with the fitting to a PC (`src/tune.ts`) and the updater (`src-tauri/src/own_update.rs`) |
| `shaders/replace` | our own shaders in the place of some of the title's |
| `docs` | [using VI8 in depth](docs/guide.md), [how it is made up](docs/development/architecture.md), [measuring](docs/development/performance.md), [the shader cache](docs/development/shader-cache.md) |

The switches keep their names (`LARP_...`), and so do the interfaces that mods and the benchmark use, so that both go on working.

Before a change: [helping VI8](../.github/CONTRIBUTING.md). Where the code comes from: [credits](../CREDITS.md).
