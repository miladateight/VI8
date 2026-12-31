# VI8's keyboard and mouse

PC keys and mouse for VI8, built as `keyboard\vi8-keyboard.dll` beside the core, which loads it (`apps/vi8-runtime/src/mods.rs`).
The launcher's page Keyboard shows and changes its files.

This is [JF PC Native Controls](https://git.gtahub.st/jfmmm/jf-pc-native-controls) by jfmmm and its contributors
(GPL-3.0-or-later), version 1.6.0-rc.3, with its pull request 80 (punching with the left mouse button), and these changes of VI8:

- its files lie in the folder of the DLL when that is called `keyboard`;
- its own menu may sit on any key, and sits on none until the player gives it one (`docs/vi8-input.ini`);
- the high beam has a key (`HighBeam`);
- it holds the title's input thread for a third of the time: memory is read in whole pages, and each key asked for once an update
  (`Pages` and `windows_has` in `apps/native-mod/src/native_input.rs`);
- other default keys: `docs/vi8-bindings.ini`, made from `docs/native-bindings.example.ini` by `docs/vi8-bindings.pl`.

Its own description, with everything it can do: [UPSTREAM.md](UPSTREAM.md). Its pictures are left out here.

Build: `cargo build --release --locked -p native-mod` in this folder; `target/release/native_input.dll` is VI8's
`keyboard\vi8-keyboard.dll`. Tests: `cargo test --locked -p native-mod --lib`. (Some tests of its menu type letters and want a
Latin keyboard layout.)
