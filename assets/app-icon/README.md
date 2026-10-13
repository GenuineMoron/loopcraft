# LoopCraft app icon

**Creature:** a woodpecker, engraved, with a metronome, a gear and a waveform worked into the drawing.

**Tile:** 512 × 512 viewBox, rounded square `rx=112`, no border.

**Palette** (exactly three colours):

| Colour | Hex | Used for |
|---|---|---|
| Ink | `#0b0b0c` | the engraving |
| Paper | `#efe9dc` | the bird and the trunk |
| Field | `#f4e506` | the full-bleed field |

**Provenance:** the project owner's drawing, vectorised with craftrules
`assets/logo-options/_tools/vectorize_tile.py` (the settings of craftrules `assets/app-icons/build.sh`);
no third-party material. Licence: see [LICENSE.txt](LICENSE.txt) (MIT OR Apache-2.0, like the repo).
To replace it, keep the `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">` header,
which `packaging/icons.sh` rewrites for the macOS grid, and regenerate.

## Files

| File | What |
|---|---|
| `loopcraft.svg` | master vector (canonical), traced at 2048 px |
| `loopcraft-small.svg` | lighter trace at 1024 px; also the Linux scalable icon and the web favicon |
| `loopcraft-1024.png` | 1024 px render |
| `loopcraft-macos-512.png` | runtime Dock icon on macOS, on Apple's 824/1024 grid |
| `loopcraft.icns` | macOS icon (Apple grid), 16–1024 px |
| `loopcraft.ico` | Windows icon, 16–256 px; embedded in `loopcraft.exe` by `apps/loopcraft/build.rs` |
| `hicolor/<n>x<n>/apps/ai.storyteller.loopcraft.png` | Linux icon theme, 16–512 px; the 256 px one is the runtime icon on Windows and Linux |
| `hicolor/scalable/apps/ai.storyteller.loopcraft.svg` | Linux scalable icon |

App ID: `ai.storyteller.loopcraft` (Wayland app ID, `packaging/linux/ai.storyteller.loopcraft.desktop`).

## Regenerate

Replace `loopcraft.svg` and `loopcraft-small.svg`, then run `packaging/icons.sh` (needs `resvg` and cargo; it runs on any OS).
It also refreshes `apps/loopcraft-web/favicon.svg`. Every file here has a `.attribution` sidecar
and a row in `ATTRIBUTION.md`; `cargo xtask assets` checks them.
