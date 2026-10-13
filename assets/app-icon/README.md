# LoopCraft app icon

**Mark:** a loop arrow around five waveform bars.

**Tile:** 512 × 512 viewBox, rounded square `rx=112`, no border.

**Palette** (exactly three colours):

| Colour | Hex | Used for |
|---|---|---|
| Slate | `#141a21` | the full-bleed field |
| App colour (LoopCraft cyan) | `#2ec8e0` | the loop |
| Paper | `#efe9dc` | the waveform |

**Status: a stand-in.** The Crafting Apps' icons are engraved creature portraits that the project
owner draws in ArtCraft (craftrules `standards/icon-design.md`, "the owl template"). LoopCraft has
no creature yet, and that standard records that hand-written creature SVGs don't meet the bar, so
this is a plain geometric mark in the shared tile shape until the owner supplies the drawing. To
adopt it, replace `loopcraft.svg` (keep the `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">`
header, which `packaging/icons.sh` rewrites for the macOS grid) and regenerate.

**Provenance:** hand-written SVG, drawn from scratch for LoopCraft; no third-party material.
Licence: see [LICENSE.txt](LICENSE.txt) (MIT OR Apache-2.0, like the repo).

## Files

| File | What |
|---|---|
| `loopcraft.svg` | master vector (canonical); also the web favicon |
| `loopcraft-1024.png` | 1024 px render |
| `loopcraft-macos-512.png` | runtime Dock icon on macOS, on Apple's 824/1024 grid |
| `loopcraft.icns` | macOS icon (Apple grid), 16–1024 px |
| `loopcraft.ico` | Windows icon, 16–256 px; embedded in `loopcraft.exe` by `apps/loopcraft/build.rs` |
| `hicolor/<n>x<n>/apps/ai.storyteller.loopcraft.png` | Linux icon theme, 16–512 px; the 256 px one is the runtime icon on Windows and Linux |
| `hicolor/scalable/apps/ai.storyteller.loopcraft.svg` | Linux scalable icon |

App ID: `ai.storyteller.loopcraft` (Wayland app ID, `packaging/linux/ai.storyteller.loopcraft.desktop`).

## Regenerate

Edit `loopcraft.svg`, then run `packaging/icons.sh` (needs `resvg` and cargo; it runs on any OS).
It also refreshes `apps/loopcraft-web/favicon.svg`. Every file here has a `.attribution` sidecar
and a row in `ATTRIBUTION.md`; `cargo xtask assets` checks them.
