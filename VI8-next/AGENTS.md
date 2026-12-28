# Working on VI8

Make the problem reproducible and keep the change easy to review. If `AGENTS.local.md` is there, read it and keep it private. Claude reads this guide through CLAUDE.md.

- Look at the checkout and its local edits first; keep what others did. Prefer the smallest change that covers the actual fault. Follow the [architecture map](docs/development/architecture.md) to who makes a thing and to everyone who uses it.
- Keep personal settings, game files, dumps, saves, caches and local paths out of commits, packages and public text. Never replace an installation that is running. Say "the title" in public.
- Look at every way in: launcher, command line, F10, configuration, the 15 languages.
- Run the [checks](docs/development/testing.md). Say what was seen, what was not tested, and on which PC. A build alone proves nothing about play.
- For speed: rounds **by turns**, same settings, the game's window in front, three each or more, with the slowest pictures and not the mean alone ([measuring](docs/development/performance.md)). What did not help is written into `LAB.md` and taken out again.
- Before touching `crates/vi8-shader` or what `crates/vi8-gpu/src/pipeline/inline_v2.rs` lists, read [the shader cache](docs/development/shader-cache.md): a changed line there has every player's shaders made anew.
- Credit whose work it is.
