# Helping VI8

Thank you for looking in. The most useful thing right now is **how VI8 runs on your PC**: there is only one that it is proven on.

## Telling how it runs

Open an [issue](https://github.com/miladateight/VI8/issues/new/choose) with your processor, card, memory and Windows version. In the launcher **System → Health → Copy diagnostics** gathers most of it and takes personal paths out. What *Fit to this PC* chose, and the frames it measured, say a lot.

Never attach game files, saves, caches or crash dumps.

## Changing the code

1. The source is in `VI8-next/`. How to build it is in the [README](../README.md); how it is made up is in [the architecture map](../VI8-next/docs/development/architecture.md).
2. One change, one pull request, as small as it can be.
3. A change for speed needs rounds flown **by turns**, with and without it, three each or more, with the same settings and the game's window in front. One round proves nothing: the same program differs by 2 to 3 frames from round to round.
4. Say what you could not test.
5. Leave `larp-gpu/src/pipeline.rs` and what else is part of the shader cache's identity alone unless it must be: a changed line there has every player's shaders made anew. A test catches it.

By sending a change you agree that it is under the GNU General Public License v3.
