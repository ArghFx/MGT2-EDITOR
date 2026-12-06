# Security

This tool only reads and writes local files: game saves, its own settings and backups and, in the
Creator edition, existing `.png` pictures inside the game folder you choose. It makes no network
connections and starts no other programs.

Safeguards: file reads are size-limited; pictures are decoded with dimension and memory limits;
the picture tools refuse symbolic links and anything outside the chosen folder; presets are
validated (known fields only, range-checked); "delete all backups" only removes this editor's own
backup folder.

Please report vulnerabilities privately through the repository's security advisory feature. Useful
reports include crafted saves, presets or images that crash the editor or make it write outside its
intended folders.
