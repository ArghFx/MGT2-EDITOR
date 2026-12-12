# Patch notes - 1.5

## Highlights
- **Picture packs (Creator).** Save all the pictures you changed into one `.mgtpack`, and apply it again in one click - perfect after a game update or file check resets the pictures. Packs use our own simple format and every picture is re-drawn into a clean PNG. Anything that fails the checks goes to the **Shame Corner** quarantine folder and is never opened.
- **One button for picture mode (Creator).** Switch between save editing and picture tools; the saves list hides so the pictures get the whole window.
- **Everything slides sideways.** Tabs and pages scroll horizontally when the window is too narrow, so nothing is cut off.
- **Lite is now white on black.** Plain, high-contrast, no themes.
- **Older saves open.** Saves that contain `NaN` / `Infinity` values (some older saves do) now load and are written back unchanged.

## More changes
- People: perks are split into **Positive perks** and **Negative traits**.
- Pictures: the restore-all and picture-pack controls are pinned to the bottom of the page so they can never be pushed off-screen.
- Pictures: per-category notes about what updates while the game runs; a clear warning for company logos.
- Terms: 15 points, including picture packs and overwriting game files.
- Safer saving: the new file is checked (it must read back correctly) and flushed to disk before it replaces your save.
- The code is split into smaller files (`src/views/`, `src/pics/`, `src/prefs.rs`); no change in behaviour.
- Build: explicit lints (no `unwrap`/`expect`/`panic`), unit tests, and a CI workflow with least-privilege permissions.

## Good to know
- Pictures can be replaced, not added: only existing picture slots are touched.
- Genre icons do not update while the game is running; restart the game.
- On macOS pick the pictures folder manually.
- Online and multiplayer play are not officially supported.
