# Slotlike (`Slotlike.pak`)

A tactile, physical-media shelf-like launcher for **[NextUI](https://github.com/LoveRetro/NextUI)**.

<p align="center">
  <img src="docs/images/hero_card_fan_dark.png" alt="Slotlike Card Fan Dark theme showing PlayStation jewel case flanked by GBA and SNES cartridges" width="640">
</p>

Slotlike displays a single curated carousel of games backed by your NextUI library. The game list is sourced from `Collections/Slotlike.txt` which can be managed in either NextUI or Slotlike directly.

It starts up pretty quick since it avoids scanning `/Roms/` and reuses your existing NextUI emulators, ROMs, settings and boxart.

## Why?

Because having 2500 games on an SD card sometimes gives my ADHD too much to focus on. Inspired by Slot, I wanted to create a similar experience that didn't require needing an entirely separate CFW from the one I already setup and loved.

## Features
- **Real-world physical media & 1:1 console decks**: Hardware-accurate game media and matching handheld and home console decks at 1:1 scale, with bespoke insert and eject animations.
- **Direct tactile shelf controls**: Hold `A` to lift and reorder games right on the shelf, hold `Y` to shrink and remove a game cleanly, and hold `B` to exit back to NextUI through a closing screen shutter (preventing accidental exits).
- **Diegetic hardware controls**: Adjusting volume, brightness, or color temperature slides physical controls out from the left edge instead of floating HUD pills.
- **Built-in Label Printer**: Fetch and print cartridge labels, box art, and synthesized Logo Labels from ScreenScraper right on your device.
- **Minarch settings**: allows overriding Minarch to get a really minimalist experience. You can flip Minarch to simple mode (replacing Options with Reset in the menu), or completely drop the Menu altogether.
- **Save&Exit, Load on boot**: The default experience binds Menu+Start to save & exit, which writes your current progress to save slot 0. Next time you load the game it will automatically start exactly where you left off!
- **Autoboot to Slotlike**: by turning this setting ON Slotlike will create a boot hook. Next time you restart your device it will immediately go into Slotlike! (Hold `B` or select "Exit to NextUI" anytime to get back to the full NextUI experience.) Note that you can also bypass this autoboot by holding B or Menu during startup to go directly into NextUI.

## Themes Showcase

*Clockwise from top-left: `Single Zen`, `Editorial Ink`, `Card Fan (Dark)`, and `Hi-Fi Geometric` (shown with original placeholder cover art).*

<p align="center">
  <img src="docs/images/themes_showcase.png" alt="Four built-in Slotlike themes: Single Zen, Editorial Ink, Hi-Fi Geometric, and Card Fan Dark" width="760">
</p>

## Feature Gallery

### Physical Media & Clamshell Disc Loading
*Every system uses bespoke insert and eject animations tailored to its real hardware, including rear-hinged 3D flip-top clamshell lids for top-loading CD consoles.*

<p align="center">
  <img src="docs/images/gallery_insert_clamshell.gif" alt="GBA cartridge insertion followed by PlayStation jewel case opening and flip-top clamshell disc loading" width="600">
</p>

### Direct Tactile Shelf Controls
*Hold `A` to lift and reorder games above a recessed landing well, hold `Y` to shrink and remove a title cleanly, and hold `B` to close the screen shutter and exit back to NextUI.*

<p align="center">
  <img src="docs/images/gallery_shelf_controls.gif" alt="Hold A to reorder, Hold Y to remove, and Hold B to exit with a closing screen shutter" width="600">
</p>

### Diegetic Left-Edge Hardware Controls
*Adjusting volume, brightness, or color temperature slides physical controls cleanly out from the left edge without floating OSD popups.*

<p align="center">
  <img src="docs/images/gallery_hardware_controls.gif" alt="Physical left-edge volume wheel, brightness slider, and color temperature wheel" width="600">
</p>

### SL-80 Label Printer Workbench
*Preview and print ScreenScraper stickers, box art, and synthesized Logo Labels right from the off-screen retro platen desk printer.*

<p align="center">
  <img src="docs/images/label_printer.png" alt="SL-80 Retro Platen Label Printer workbench with GBA cartridge and emerging thermal sticker" width="600">
</p>

### 25 Real-World Console Decks (1:1 Scale)
*Handheld and home console decks modeled from real hardware at 1:1 scale relative to their cartridges and discs.*

<p align="center">
  <img src="docs/images/consoles_showcase.png" alt="All 25 real-world 1:1 handheld and home console decks supported by Slotlike" width="760">
</p>

## Installation

1. Download `Slotlike.pak.zip` from the latest release (or build it with `make release`).
2. Extract `Slotlike.pak` into `/mnt/SDCARD/Tools/<platform>/Slotlike.pak/` on your SD card (`h700`, `tg5040`, or `tg5050`), or push directly over ADB (`make push`, which defaults to `h700`, or `make push PLATFORM=tg5040`).
3. Launch **Slotlike** from NextUI's **Tools** menu.

## Controls

| Button | Action |
|---|---|
| `Left` / `Right` | Scroll cartridges and jewel cases along the shelf (or slide the lifted game while reordering) |
| `A` *(tap)* | Insert cartridge or disc into the console & launch emulator |
| `A` *(hold)* | Lift the focused game to reorder it on the shelf (`Left`/`Right` to move, `A` to save, `B`/`Menu` to cancel) |
| `Y` *(hold)* | Shrink and remove the focused game from your shelf (quick taps gently recoil to avoid accidents) |
| `X` | Open **Label Printer** for the focused game (download artwork & synthesized Logo Labels) |
| `Start` / `Menu` | Open Slotlike menu (`Shelf Management >`, `Settings >`, `Minarch Settings >`, `Exit to NextUI`, `Power Off`) |
| `B` *(hold on shelf / tap in menus)* | Hold on the shelf to exit back to NextUI; tap to go back or close menus |
| `Menu + Start` *(in-game)* | Save & Quit back to Slotlike when **Disable Emulator Menus** is enabled |
| `Power` *(tap / hold)* | Tap to sleep; hold to power off with live closing-shutter feedback |

## Curating Your Shelf

- **Reorder on the shelf**: Hold **`A`** on any focused game to lift it above a recessed landing well, move it `Left`/`Right`, and press **`A`** to save (`B` or `Menu` cancels). Reordering preserves comments, aliases, unmatched lines, and subfolder `.m3u` paths in `Collections/Slotlike.txt`.
- **Remove on the shelf**: Hold **`Y`** on the focused game until it recedes and fades away cleanly (or use **Menu → Shelf Management → Remove Game**).
- **Add games in-app**: Press `Start` or `Menu`, open **Shelf Management → Add Game**, choose a system folder, and press `A` to toggle games on or off `Collections/Slotlike.txt` (`L`/`R` page through long lists). Duplicate titles display right-aligned region/variant tags, scanning and scrolling stay fast even on multi-thousand-ROM libraries, and multi-disc `.m3u` sets work in subfolders (including folders with region tags in parentheses).
- **Manual / custom collection**: Edit `/mnt/SDCARD/Collections/Slotlike.txt` directly, or set `collection=MyCollection` in `$USERDATA_PATH/slotlike.cfg`.

## Label Printer (ScreenScraper)

Press **`X`** on any focused game (or choose **Menu → Shelf Management → Label Printer**) while connected to WiFi to fetch and print physical-media artwork directly onto NextUI's `.media/` folder:

- **Hash-first matching**: Hashes the ROM (including single-file `.zip` cartridges) against ScreenScraper API v2 (`jeuInfos.php`) and falls back to fuzzy title search (`jeuRecherche.php`) or manual **`Y` Title** search for ROM hacks and multi-disc games.
- **Live physical preview**: Cycle regional **Sticker**, **Box Art**, and contrast-aware **Logo Label** (`Up`/`Down` swaps 8 retro gradient palettes) right on the cartridge, jewel case, or optical disc (`L1`/`R1` switches **Case Cover** and **Disc Face**). Press **`A`** to print `.media/<rom>.cover.png` (and `.media/<rom>.disc.png`) without overwriting NextUI's boxart, and refresh the shelf immediately.
- **Credentials**: Official release binaries include a baked ScreenScraper developer key. To use a personal ScreenScraper account (higher daily quota / priority queue) or change region order, edit `$USERDATA_PATH/screenscraper.cfg` (auto-created on first run with `ssid=`, `sspassword=`, and `regions=us,wor,eu,jp`).

## Themes & Custom Asset Packs

Switch themes live under **Menu → Settings → Theme** (or press `Q`/`E` directly on the shelf in `--preview` mode). Four structural layouts are built in:

- **`single-zen`** *(default)* — Warm ivory single-hero stage with minimal slot lip and emerald LED.
- **`editorial-ink`** — Archival paper with black-ink line-art flanks, vivid color cover pop on the focused title, and line-art console decks.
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
├── media/             # optional custom cartridge/case/disc PNGs (gba.png, gb.png, ps.png, cart_wide.png, cart_tall.png, jewel_case.png, jewel_tray.png, disc_overlay.png)
└── sfx/               # optional custom .wav sound effect overrides
```

Every PNG and font is optional — Slotlike falls back to its built-in renderer for omitted assets and automatically composites NextUI `.media/` boxart into custom media label boxes.

## Settings, Minarch Settings & Boot Failsafe

**Menu → Settings**:

- **Theme**: Switch between different themes.
- **Appearance**: `Theme Default`, `Light`, and `Dark`.
- **Clock Format**: `NextUI Default` (follows NextUI's `minuisettings.txt` `clock24h` setting), `12-Hour`, and `24-Hour`.
- **Boot into Slotlike**: Writes a NextUI boot hook to auto-boot into Slotlike. To bypass Slotlike on boot hold **`B`** or **`MENU`** during power on. Changing the setting back to `OFF` removes the hooks.
- **Sound Effects**: Toggles UI audio cues (`ON` / `OFF`).

**Menu → Minarch Settings** *(applied only to ROMs launched from Slotlike; never mutates stock NextUI config)*:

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

# Cross-compile for all platforms and build dist/Slotlike.pak.zip + dist/Tools/<platform>/Slotlike.pak/
make release

# Build and push to a handheld over ADB (PLATFORM defaults to h700; also supports push-h700 / push-tg5040 / push-tg5050)
make push
make push PLATFORM=tg5040

# Push an already-built package without rebuilding
make push-only
```

If you build inside a container/Toolbx or want a different default device, create an untracked `local.mk` alongside `Makefile` to override `PLATFORM`, `CONTAINER_RUNTIME`, or `ADB`.

## Special Thanks

- **[NextUI](https://github.com/LoveRetro/NextUI)** — For the clean, fast handheld CFW, MinArch, composable hook system, and cross-compilation toolchains that make Paks like this possible.
- **[Slot](https://github.com/slot-cfw/slot)** — For inspiring the tactile, physical-media cartridge-and-disc launcher experience that Slotlike is built around.

## AI Disclosure

I'll just be up front about this; this entire project was heavily developed using AI assistance.

Truthfully I am a full time software engineer and I wouldn't have the time to work on stuff like this without AI making it much easier. I have not audited every line of code in this project. I was heavily involved with the project, from design to testing to iterating, but most of the work was done by my LLM.

The one thing I do attempt to do is write the majority of the documentation, focus on thinking about real world edge cases, and try to keep a leash on my agents to make sure that changes we are making on your device are non-destructive and reasonable from an operating systems design perspective.

If that's a problem for you that's fine, there are other projects you can use.

## License

Released under the [MIT License](LICENSE).
