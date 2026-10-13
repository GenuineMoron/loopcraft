# Attribution

Every non-code asset in LoopCraft, with its author, source and licence. Each file listed here also has
a `<file>.attribution` sidecar with full details. The rules are in [AGENTS.md](AGENTS.md) §1: no
iconography, images, sounds or other assets from Image-Line, Adobe, Avid or Autodesk products; open
licences only; every asset attributed. `cargo xtask assets` checks that this index and the sidecars
cover every asset in the repository.

## Asset files

| Asset | Author | Source | Licence |
|---|---|---|---|
| `assets/fonts/RobotoCondensed-Variable.ttf` | The Roboto Project Authors | https://github.com/google/fonts/tree/main/ofl/robotocondensed | OFL-1.1 (`assets/fonts/OFL-RobotoCondensed.txt`) |
| `docs/images/light-theme.png` | LoopCraft contributors | Original work: screenshot of LoopCraft (LoopCraft in its light theme with the demo song open) | MIT OR Apache-2.0 |
| `docs/images/loopcraft-hero.png` | LoopCraft contributors | Original work: screenshot of LoopCraft (LoopCraft with the built-in demo song "First Light": browser, playlist, channel rack and mixer) | MIT OR Apache-2.0 |
| `docs/images/piano-roll.png` | LoopCraft contributors | Original work: screenshot of LoopCraft (The piano roll editing the demo song's lead melody, with ghost notes and the velocity lane) | MIT OR Apache-2.0 |
| `docs/images/instrument-and-mixer.png` | LoopCraft contributors | Original work: screenshot of LoopCraft (The Triple Osc instrument editor over the playlist, channel rack and mixer) | MIT OR Apache-2.0 |
| `assets/app-icon/loopcraft.svg` | LoopCraft contributors | Original work: LoopCraft app icon (master vector) | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/loopcraft-small.svg` | LoopCraft contributors | Original work: LoopCraft app icon (lighter vector) | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/loopcraft-1024.png` | LoopCraft contributors | Original work: LoopCraft app icon, 1024 px | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/loopcraft-macos-512.png` | LoopCraft contributors | Original work: LoopCraft macOS runtime Dock icon, 512 px | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/loopcraft.icns` | LoopCraft contributors | Original work: LoopCraft macOS app icon | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/loopcraft.ico` | LoopCraft contributors | Original work: LoopCraft Windows app icon | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/hicolor/16x16/apps/ai.storyteller.loopcraft.png` | LoopCraft contributors | Original work: LoopCraft app icon, 16 px (Linux hicolor theme) | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/hicolor/24x24/apps/ai.storyteller.loopcraft.png` | LoopCraft contributors | Original work: LoopCraft app icon, 24 px (Linux hicolor theme) | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/hicolor/32x32/apps/ai.storyteller.loopcraft.png` | LoopCraft contributors | Original work: LoopCraft app icon, 32 px (Linux hicolor theme) | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/hicolor/48x48/apps/ai.storyteller.loopcraft.png` | LoopCraft contributors | Original work: LoopCraft app icon, 48 px (Linux hicolor theme) | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/hicolor/64x64/apps/ai.storyteller.loopcraft.png` | LoopCraft contributors | Original work: LoopCraft app icon, 64 px (Linux hicolor theme) | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/hicolor/128x128/apps/ai.storyteller.loopcraft.png` | LoopCraft contributors | Original work: LoopCraft app icon, 128 px (Linux hicolor theme) | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/hicolor/256x256/apps/ai.storyteller.loopcraft.png` | LoopCraft contributors | Original work: LoopCraft app icon, 256 px (Linux hicolor theme) | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/hicolor/512x512/apps/ai.storyteller.loopcraft.png` | LoopCraft contributors | Original work: LoopCraft app icon, 512 px (Linux hicolor theme) | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/hicolor/scalable/apps/ai.storyteller.loopcraft.svg` | LoopCraft contributors | Original work: LoopCraft app icon, scalable (Linux hicolor theme) | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `apps/loopcraft-web/favicon.svg` | LoopCraft contributors | Original work: LoopCraft web app icon (favicon) | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |

## Code-drawn and generated assets

These are original work by the LoopCraft contributors under the project licence (MIT OR Apache-2.0).
Nothing here was traced, sampled or copied from another product.

| Asset | Where | Notes |
|---|---|---|
| Toolbar and editor icons | `crates/ui-egui/src/widgets.rs` (`icon`) | Line-art glyphs drawn from rectangles, circles and triangles |
| Knobs, LEDs, faders, meters, step buttons, piano keys | `crates/ui-egui/src/widgets.rs`, panel modules | Painted with egui primitives |
| Colour scheme | `crates/ui-egui/src/theme.rs` | Our own palette in three themes (indigo slate with gold and mint, dark, light) |
| Drum sounds (kick, snare, clap, hats, tom) | `crates/audio/src/voice.rs` | Synthesised from sine sweeps and filtered noise; no samples |
| Demo song "First Light" | `crates/engine/src/demo.rs` | Original composition, written as code; plays only LoopCraft's synthesised instruments |
| Reverb | `crates/dsp/src/lib.rs` | Schroeder/Moorer comb-allpass design with the widely published public-domain delay tunings |

## First-party brand marks

The ArtCraft name, wordmark and logos are trademarks of the ArtCraft Team. They are **not** open source:
they may be used only unmodified and only in the context of LoopCraft,
under [`docs/brand/LICENSE-brand.txt`](docs/brand/LICENSE-brand.txt). Forks and modified versions must remove them
(AGENTS.md §1.8).

| Asset | Author | Source | Licence |
|---|---|---|---|
| `docs/brand/artcraft-logo-white.png` | ArtCraft Team | Original work: first-party ArtCraft brand mark (ArtCraft wordmark, light ink for dark backgrounds) | ArtCraft brand terms, not open source (`docs/brand/LICENSE-brand.txt`) |
| `docs/brand/artcraft-logo-white.svg` | ArtCraft Team | Original work: first-party ArtCraft brand mark (ArtCraft wordmark, light ink for dark backgrounds) | ArtCraft brand terms, not open source (`docs/brand/LICENSE-brand.txt`) |
| `docs/brand/artcraft-logo.png` | ArtCraft Team | Original work: first-party ArtCraft brand mark (ArtCraft wordmark (symbol + "ARTCRAFT"), dark ink for light backgrounds) | ArtCraft brand terms, not open source (`docs/brand/LICENSE-brand.txt`) |
| `docs/brand/artcraft-logo.svg` | ArtCraft Team | Original work: first-party ArtCraft brand mark (ArtCraft wordmark (symbol + "ARTCRAFT"), dark ink for light backgrounds) | ArtCraft brand terms, not open source (`docs/brand/LICENSE-brand.txt`) |
| `docs/brand/artcraft-mark-black.png` | ArtCraft Team | Original work: first-party ArtCraft brand mark (ArtCraft symbol ("A" mark), black) | ArtCraft brand terms, not open source (`docs/brand/LICENSE-brand.txt`) |
| `docs/brand/artcraft-mark-black.svg` | ArtCraft Team | Original work: first-party ArtCraft brand mark (ArtCraft symbol ("A" mark), black) | ArtCraft brand terms, not open source (`docs/brand/LICENSE-brand.txt`) |
| `docs/brand/artcraft-mark.png` | ArtCraft Team | Original work: first-party ArtCraft brand mark (ArtCraft symbol ("A" mark), blue) | ArtCraft brand terms, not open source (`docs/brand/LICENSE-brand.txt`) |
| `docs/brand/artcraft-mark.svg` | ArtCraft Team | Original work: first-party ArtCraft brand mark (ArtCraft symbol ("A" mark), blue) | ArtCraft brand terms, not open source (`docs/brand/LICENSE-brand.txt`) |
