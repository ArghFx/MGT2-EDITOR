# Coding etiquette: security and redundancy first

How I suggest we build every part of this project, and how to review new work. Examples are from this repository.

## 1. Treat every input as hostile
Saves, presets, picture packs, images, settings files and label packs all come from outside the program. For each one:
- **Cap the size before reading** (`read_capped`, pack and image limits).
- **Parse strictly, validate before use.** Presets are range-checked; pack slot paths must match a tight allow-list pattern; images are decoded with dimension and memory limits.
- **Allow-list, never block-list.** Accept exactly what you expect; reject the rest.
- **Never build paths from untrusted text.** Check the final path is inside the folder you mean to touch (canonicalize + `starts_with`), refuse symlinks, only touch files that already exist.
- **Fail closed.** If a check cannot be completed, refuse and say why in plain words.

## 2. Keep the attack surface tiny
- No network code and no other programs started. If that ever needs to change, it is a design decision, not a quick edit.
- `#![forbid(unsafe_code)]`, and clippy denies `unwrap`, `expect` and `panic` in non-test code.
- Few dependencies, with `default-features = false` where possible and optional features for optional tools (the picture library only exists in the Creator build).
- Run `cargo audit` and `cargo tree` before every release; keep `Cargo.lock` committed.
- CI runs with least privilege (`permissions: contents: read`) and does not keep credentials.

## 3. Redundancy: always have a way back
- **Back up before every write.** Keep the untouched original forever, plus snapshots.
- **Write atomically:** temp file, flush to disk, then rename.
- **Verify before replacing:** the new content must read back correctly before it replaces the old file.
- **Give every risky action an undo:** restore original, put the original picture back, restore all, delete only with a double confirmation.
- Make operations safe to repeat (applying a pack twice must not hurt).
- Defence in depth: validate in the UI **and** again in the data layer. Never rely on one check.

## 4. Privacy and legal hygiene
- Everything stays on the user's computer. No telemetry, no accounts.
- No game assets, text or data in the repository. Names shown in the app are our own wording; anything else lives in local, git-ignored files.
- Keep the terms honest and current: the user is responsible for what they use, we cannot see their files, online and multiplayer are not supported.

## 5. Test the unhappy paths
- Unit-test parsers and sanitizers with garbage, truncated and oversized input (see the tests in `save.rs` and `pics/pack.rs`).
- Try to break it, then use the restore path to prove it works.
- When a rule is "never", write a test that proves it.

## 6. Small, reviewable changes
- One idea per change; update the docs, `TERMS.md` and patch notes together.
- Before a release: build all three editions, run tests, click through every tab, try a narrow window, restore from a backup once, run `cargo audit`.
- If you are unsure whether something is safe, make it stricter first and loosen it later with evidence.

## 7. What we don't do
- In the words of Linus Torvalds WE DO NOT BREAK USERSPACE or in this case save space.
