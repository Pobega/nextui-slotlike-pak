# Slotlike (`Slotlike.pak`)

A tactile, physical-media shelf launcher UI (cartridges & optical discs) for NextUI on Anbernic H700 handhelds (`RG35XX Plus/H/SP/2024`, `RG34XX/SP`, `RG40XX H/V`, `RG CubeXX`, `RG28XX`) and TrimUI `tg5040` handhelds (`TrimUI Smart Pro`, `TrimUI Brick`).

Slotlike displays a **single curated shelf** backed by a standard NextUI collection file (`Collections/Slotlike.txt`, configurable via `collection=` in `slotlike.cfg`). It starts up instantly without scanning `/Roms/`, and reuses your existing NextUI emulators, `map.txt` aliases, `.m3u` multi-disc playlists, `.media/` boxart, and `recent.txt`.

## Installation

1. Download or build `Slotlike.pak.zip`.
2. Copy `Slotlike.pak` into `/mnt/SDCARD/Tools/<platform>/Slotlike.pak/` on your SD card (`h700` or `tg5040`), or push directly over ADB (`make push PUSH_PLATFORM=tg5040` or `make push PUSH_PLATFORM=h700`).
3. Launch **Slotlike** from NextUI's **Tools** menu.

## Controls

| Button | Action |
|---|---|
| `Left` / `Right` | Scroll cartridges and jewel cases along the shelf |
| `A` | Insert cartridge or disc into the console & launch emulator |
| `Start` / `Menu` | Open Slotlike menu (`Shelf Management >`, `Settings >`, `Minarch Settings >`, `Exit to NextUI`, `Power Off`) |
| `B` | Back / Close menu / Exit back to NextUI |
| `Menu + Start` *(in-game)* | Save & Quit back to Slotlike when **Disable Emulator Menus** is enabled |

## Curating Your Shelf

- **In-app**: Press `Start` or `Menu`, open **Shelf Management → Add Game**, choose a system folder, and press `A` to toggle games on or off `Collections/Slotlike.txt` (`L`/`R` page through long lists). Use **Shelf Management → Remove Game** to remove the focused title.
- **Manual / custom collection**: Edit `/mnt/SDCARD/Collections/Slotlike.txt` directly, or set `collection=MyCollection` in `$USERDATA_PATH/slotlike.cfg`.

## Themes & Custom Asset Packs

Switch themes live under **Menu → Settings → Theme** (or press `Q`/`E` directly on the shelf in `--preview` mode). Four structural layouts are built in:

- **`single-zen`** *(default)* — Warm ivory single-hero stage with minimal slot lip and emerald LED.
- **`editorial-ink`** — Archival paper with black-ink line-art flanks, vivid color cover pop on the focused title, and line-art fantasy console deck.
- **`hifi-geometric`** — Matte light-gray divided by crisp 1px rules with ghosted edge silhouettes and a full-width dark slot bar.
- **`card-fan`** — Deep sage-charcoal studio with a gentle wide-fanned arc and pill pagination.

To add or override themes without recompiling, drop a theme folder into `$USERDATA_PATH/slotlike-themes/<your-theme>/` (or `<Slotlike.pak>/themes/<your-theme>/`):

```text
slotlike-themes/<your-theme>/
├── theme.cfg          # layout=single_hero|editorial_ink|hifi_geometric|card_fan, palette, card_spacing, fan_angle_deg, media.<key>.label=x,y,w,h
├── backdrop.png       # optional background image
├── font.ttf           # optional custom TTF font
├── console_back.png   # optional bottom console back layer (drawn behind inserting media)
├── console_front.png  # optional bottom console front lip (drawn over inserting media)
└── media/             # optional custom cartridge/case/disc PNGs (gba.png, gb.png, ps.png, cart_wide.png, cart_tall.png, jewel_case.png, jewel_tray.png, disc_overlay.png)
```

Every PNG and font is optional — Slotlike falls back to its built-in renderer for omitted assets and automatically composites NextUI `.media/` boxart into custom media label boxes.

## Settings, Minarch Settings & Boot Failsafe

Inside **Menu → Settings**:

- **Theme**: Cycles between built-in and custom themes.
- **Appearance**: Switches between `Theme Default`, `Light`, and `Dark` variants.
- **Boot into Slotlike**: Writes a composable NextUI boot hook at `$USERDATA_PATH/.hooks/boot.d/99-slotlike.sync.sh`. To bypass Slotlike on boot and fall back into stock NextUI, hold **`B`** or **`MENU`** while the device powers on. Turning it to `OFF` removes the hook file cleanly.
- **Sound Effects**: Toggles UI audio cues (`ON` / `OFF`).

Inside **Menu → Minarch Settings** *(applied only to ROMs launched from Slotlike; never mutates stock NextUI config)*:

- **Disable Emulator Menus** *(default `ON`)*: Swallows plain `Menu` taps in MinArch and binds **`Menu + Start`** to **Save & Quit** in memory via `libslotlike_simple.so` (`Menu + Vol±` brightness chords keep working).
- **Simple Mode** *(default `OFF`)*: Enables MinArch's built-in Simple Mode in memory (hiding Options/Save/Load if emulator menus are enabled) without writing `enable-simple-mode` to your SD card.
- **Resume Save State** *(default `ON`)*: Automatically loads your last-used save state slot (falling back to slot `0`) on launch via `/tmp/resume_slot.txt`, matching NextUI's `X` button. Set to `OFF` to always boot games fresh.

## Building & Desktop Preview

```sh
# Format check, clippy, unit tests, shim smoke test, and launch.sh syntax check
make check

# Self-contained desktop UI preview (no SD card folder required; Q/E cycles themes)
make preview

# Render screenshots and sample assets to build/renders/
make render-themes
make render-consoles
make render-samples

# Cross-compile for h700 + tg5040 and build dist/Slotlike.pak.zip + dist/Tools/<platform>/Slotlike.pak/
make release

# Build and push to a handheld over ADB (PUSH_PLATFORM defaults to tg5040)
make push PUSH_PLATFORM=h700

# Push an already-built package without rebuilding
make push-only PUSH_PLATFORM=h700
```
