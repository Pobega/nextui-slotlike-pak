# Slotlike (`Slotlike.pak`)

A tactile, physical-media shelf launcher UI (cartridges & optical discs) for NextUI on Anbernic H700 handhelds (`RG35XX Plus/H/SP/2024`, `RG34XX/SP`, `RG40XX H/V`, `RG CubeXX`, `RG28XX`).

Slotlike displays a **single curated shelf** backed by a standard NextUI collection file (`Collections/Slotlike.txt`, configurable via `collection=` in `slotlike.cfg`). It starts up instantly without scanning `/Roms/`, and reuses your existing NextUI emulators, `map.txt` aliases, `.m3u` multi-disc playlists, `.media/` boxart, and `recent.txt`.

## Installation

1. Download or build `Slotlike.pak.zip`.
2. Copy `Slotlike.pak` into `/mnt/SDCARD/Tools/h700/Slotlike.pak/` on your SD card (or run `make push` over ADB).
3. Launch **Slotlike** from NextUI's **Tools** menu.

## Controls

| Button | Action |
|---|---|
| `Left` / `Right` | Scroll cartridges and jewel cases along the shelf |
| `A` | Insert cartridge or disc into the console & launch emulator |
| `Start` / `Menu` | Open Slotlike menu (Add Game to Shelf, Remove, Boot hook, SFX, Exit, Power Off) |
| `B` | Close menu / Exit back to NextUI |

## Curating Your Shelf

- **In-app**: Press `Start` or `Menu`, select **Add Game to Shelf**, choose a system folder, and press `A` to toggle games on or off `Collections/Slotlike.txt` (`L`/`R` page through long lists). You can also select **Remove from Shelf** for the currently focused game.
- **Manual / custom collection**: Edit `/mnt/SDCARD/Collections/Slotlike.txt` directly, or set `collection=MyCollection` in `$USERDATA_PATH/slotlike.cfg`.

## Boot Directly Into Slotlike & Failsafe

Inside the Slotlike menu (`Start` or `Menu`), toggle **Boot into Slotlike** to `ON`. This writes a composable NextUI boot hook at:

```
$USERDATA_PATH/.hooks/boot.d/99-slotlike.sync.sh
```

To bypass Slotlike on boot and fall back into stock NextUI, hold **`B`** or **`MENU`** while the device powers on. Turning **Boot into Slotlike** to `OFF` removes the hook file cleanly.

## Building & Desktop Preview

```sh
# Desktop release build & unit tests (requires SDL2 development library)
make desktop
make test

# Self-contained desktop UI preview (no SD card folder required)
./target/release/slotlike --preview

# Render sample cartridge & disc PNGs for supported systems
./target/release/slotlike --render-samples /tmp/slotlike-samples

# Cross-compile for h700 and build dist/Slotlike.pak.zip
make package
```
