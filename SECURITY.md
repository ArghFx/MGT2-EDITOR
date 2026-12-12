# Security

This tool only reads and writes local files: game saves, its own settings and backups and, in the
Creator edition, existing `.png` pictures inside the game folder you choose. It makes no network
connections and starts no other programs.

Safeguards: every write is verified (the new file must parse) before it replaces the old one, and is flushed to disk first;
picture packs use a strict custom format with bounds-checked fields and quarantine for anything rejected;
saves containing NaN/Infinity load safely; clippy denies unwrap/expect/panic; file reads are size-limited; pictures are decoded with dimension and memory limits;
the picture tools refuse symbolic links and anything outside the chosen folder; presets are
validated (known fields only, range-checked); "delete all backups" only removes this editor's own
backup folder.

Please report vulnerabilities privately through the repository's security advisory feature. Useful
reports include crafted saves, presets or images that crash the editor or make it write outside its
intended folders.
