```text
                                 .-'
                              .'
                           .-'
                           |
                           |
,-------------------,------|------,-------------------,
|                   |             |                   |
|                   '-------------'                   |
|                                                     |
|       ,----,      ---------------                   |
|       |    |      ---------------                   |
|  ,----|----|----, ---------------                   |
|  |    |    |    |                                   |
|  '----|----|----'                  ,-----, ,-----,  |
|       |    |        MGT2 EDITOR    | ,-. | | ,-. |  |
|       '----'                       |(   )| |(   )|  |
|                   ,,,,,,,  ,,,,,,  | `-' | | `-' |  |
|                   '`'  ''  '`' ''  '-----' '-----'  |
|                                                     |
'-----------------------------------------------------'
```
# MGT2 Save Editor (uno
# MGT2 Save Editor (unofficial, fan-made)

A free, open-source editor for the save files of **Mad Games Tycoon 2** (MGT2), made by a fan.

> **Unofficial.** This project is not affiliated with, endorsed by or connected to the game's
> developer or publisher and has nothing to do with them. It is simply a fan-made file editor.
> All names and trademarks belong to their respective owners. It contains **no game assets, game
> text or extracted game data** - only knowledge of the save-file layout (slot numbers) that was
> worked out by experiments on the authors' own saves.

If the game's developer, publisher or any rights holder has a concern about this project, please
**leave a comment on the project's page** and it will be addressed.

## Three editions

| Edition | Program | For whom |
|---|---|---|
| **Lite** | `mgt2-lite` | Just the essentials: finds your saves, edits the main numbers. Plain black-and-white text, no themes, nothing else. |
| **Standard** | `mgt2-editor` | Everything for saves: themes, staff, achievements, presets, backups, advanced view. |
| **Creator** | `mgt2-creator` | Standard + picture tools for replacing logos, console icons and game pictures with your own images. One button at the top switches between save editing and picture tools (the saves list is hidden in picture mode). |

Build them (Rust 1.75+):

    cargo build --release --bin mgt2-lite
    cargo build --release --bin mgt2-editor
    cargo build --release --features pics --bin mgt2-creator

`cargo run --release` starts the Standard edition. Pass a save file as an argument to open it directly.
Only the Creator edition pulls in the image library, so Lite and Standard stay small.

## What it can do

Pages and tabs slide sideways when the window is too narrow, so nothing is ever cut off.

- **Company** - cash, loan (with repair), fans, reputation, in-game date
- **Game rules** - difficulty, game speed, development time, competition, randomness options
- **Presets** (Standard, Creator) - share just the rules as a small `.mgtpreset` file; never touches
  company, people or progress. To share an exact game, share the `.sav` file.
- **People** (Standard, Creator) - names, motivation, skills, perks
- **Achievements** (Standard, Creator) - in-game only; Steam does not register them
- **Advanced** (Standard, Creator) - raw values, behind an "experimental" warning
- **Pictures** (Creator) - pick a picture of your own; it is cropped (or padded) to the right size and
  converted to PNG, then replaces the chosen picture in **your own** game folder. The original is kept
  so it can be put back.
- **Backups** - the original save is kept the first time you open it, a snapshot is made before every
  save, and you can restore, turn backups off, or delete them all.

## Where the saves are

- Windows: `%USERPROFILE%\AppData\LocalLow\Eggcode\Mad Games Tycoon 2\`
- Linux (Steam/Proton): `<library>/steamapps/compatdata/1342330/pfx/drive_c/users/steamuser/AppData/LocalLow/Eggcode/Mad Games Tycoon 2/`
- macOS: `~/Library/Application Support/Eggcode/Mad Games Tycoon 2/`

Saves are `savegame0.sav` (autosave) and `savegame1.sav` ... `savegame20.sav`. The editor can find them
for you (it asks on first start). Picture folder (Creator): `<library>/steamapps/common/Mad Games Tycoon 2/Mad Games Tycoon 2_Data/Extern`.

## Picture tools: what to expect

- Company logos and console icons update **while the game is running**. Replacing a logo overwrites the
  game's own picture in its main files, so it changes in **every save** that uses it - at your own risk.
- Game pictures update while the game is running, but the game picks its pictures at random, so yours may
  take a while to appear.
- Genre icons do **not** update while the game is running; restart the game.
- The editor keeps a copy of each original so you can put it back (unless backups are turned off).

## Important

- Use at your own risk and keep backups on. See [TERMS.md](TERMS.md) for the full list of terms,
  including that **you alone are responsible** for how you use the app and for any pictures you use.
- **Online and multiplayer play are not officially supported** - they cannot be tested here.
- The game can stay open while you edit, but reload the save in the game afterwards.
- Steam Cloud may overwrite edited saves; the game's file verification or an update may undo picture changes.


## Install guide
You can find the install guide on the [How to start](https://github.com/ArghFx/MGT2-EDITOR/wiki/How-to-start%3F) page.


## Picture packs (Creator)

- **Save my changed pictures as a pack** writes every picture you changed into one `.mgtpack` file.
- **Apply a pack** puts them all back in one go - handy after a game update or a file check resets the
  pictures, or to share a look with friends (only share pictures you have the right to share).
- Packs use our own tiny format, not zip. Every picture is decoded and re-drawn into a clean PNG;
  anything that fails the checks is copied to the **Shame Corner** quarantine folder and never opened.

## Project layout

    src/app.rs        window, state, top bar and the update loop
    src/views/        one file per tab (company, rules, people, achievements, advanced, backups, help)
    src/pics/         Creator picture tools (catalog, ops, packs, view) - only built with --features pics
    src/save.rs       save model, backups, safe writes, NaN/Infinity handling
    src/prefs.rs      saved preferences
    src/data.rs       slot numbers and what values mean (no game text)

See CODING_ETIQUETTE.md before contributing.

## Local label pack (optional, never committed)

By default achievements and perks have our own plain descriptions. If you want different names on your
own machine, create `labels.local.txt` in the editor's data folder:

    ach.0 = ...
    perk.14 = ...

That file is in `.gitignore` and must not be committed or shared.

## License

GPL-3.0-or-later. See `LICENSE`. Copyright (C) 2026 ArghFx and contributors.
This program comes with ABSOLUTELY NO WARRANTY.

## Security

No network code, no other programs started, `#![forbid(unsafe_code)]`, size-limited file reads, validated
presets, and picture tools that only touch existing `.png` files inside the chosen pictures folder.
Run `cargo audit` and `cargo tree` before releases. See [SECURITY.md](SECURITY.md).
