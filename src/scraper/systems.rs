use std::path::Path;

use crate::library::GameEntry;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScrapeKind {
    Cartridge,
    OpticalDisc,
    FloppyCase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SystemSpec {
    pub system_id: u32,
    pub kind: ScrapeKind,
    pub archive_as_rom: bool,
}

impl SystemSpec {
    const fn cartridge(system_id: u32) -> Self {
        Self {
            system_id,
            kind: ScrapeKind::Cartridge,
            archive_as_rom: false,
        }
    }

    const fn arcade(system_id: u32) -> Self {
        Self {
            system_id,
            kind: ScrapeKind::Cartridge,
            archive_as_rom: true,
        }
    }

    const fn optical(system_id: u32) -> Self {
        Self {
            system_id,
            kind: ScrapeKind::OpticalDisc,
            archive_as_rom: false,
        }
    }

    const fn floppy(system_id: u32) -> Self {
        Self {
            system_id,
            kind: ScrapeKind::FloppyCase,
            archive_as_rom: false,
        }
    }
}

pub fn resolve_system(game: &GameEntry) -> Option<SystemSpec> {
    resolve_system_by_tag(&game.system_tag, &game.system_name, &game.rom_path)
}

fn is_cd_media_hint(system_name: &str, rom_path: &Path) -> bool {
    if system_name.to_ascii_uppercase().contains("CD") {
        return true;
    }
    rom_path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "chd" | "cue" | "iso" | "m3u"
            )
        })
}

pub fn resolve_system_by_tag(tag: &str, system_name: &str, rom_path: &Path) -> Option<SystemSpec> {
    let upper = tag.trim().to_ascii_uppercase();
    let exact = match upper.as_str() {
        "GB" | "DMG" | "GAMBATTE" | "SAMEBOY" => Some(SystemSpec::cartridge(9)),
        "SGB" => Some(SystemSpec::cartridge(127)),
        "GBC" | "TGBDUAL" => Some(SystemSpec::cartridge(10)),
        "GBA" | "MGBA" | "ARMGBA" | "ARQGBA" | "GPSP" | "VBA" | "VBAM" => {
            Some(SystemSpec::cartridge(12))
        }
        "FC" | "NES" | "FCEUMM" | "NESTOPIA" => Some(SystemSpec::cartridge(3)),
        "FDS" => Some(SystemSpec::floppy(106)),
        "SFC" | "SNES" | "SUPA" | "SNES9X" | "ARMSNES" | "BSNES" => Some(SystemSpec::cartridge(4)),
        "N64" | "ARMN64" | "MUPEN64" | "MUPEN64PLUS" | "PN64" | "PARALLEL" => {
            Some(SystemSpec::cartridge(14))
        }
        "NDS" | "DRASTIC" | "MELONDS" | "DSP" | "DSPERATE" => Some(SystemSpec::cartridge(15)),
        "VB" | "VBOY" | "VIRTUALBOY" => Some(SystemSpec::cartridge(11)),
        "MD" | "GEN" | "GENESIS" | "MEGADRIVE" | "PICODRIVE" => Some(SystemSpec::cartridge(1)),
        "32X" | "SEGA32X" => Some(SystemSpec::cartridge(19)),
        "SMS" => Some(SystemSpec::cartridge(2)),
        "SG1000" => Some(SystemSpec::cartridge(109)),
        "GG" => Some(SystemSpec::cartridge(21)),
        "PCE" | "TG16" => {
            if is_cd_media_hint(system_name, rom_path) {
                Some(SystemSpec::optical(114))
            } else {
                Some(SystemSpec::cartridge(31))
            }
        }
        "PCECD" | "TGCD" => Some(SystemSpec::optical(114)),
        "NGP" => Some(SystemSpec::cartridge(25)),
        "NGPC" => Some(SystemSpec::cartridge(82)),
        "PKM" | "POKE" | "POKEMINI" => Some(SystemSpec::cartridge(211)),
        "WS" => Some(SystemSpec::cartridge(45)),
        "WSC" => Some(SystemSpec::cartridge(46)),
        "LYNX" => Some(SystemSpec::cartridge(28)),
        "A2600" => Some(SystemSpec::cartridge(26)),
        "A5200" => Some(SystemSpec::cartridge(40)),
        "A7800" => Some(SystemSpec::cartridge(41)),
        "COLECO" => Some(SystemSpec::cartridge(48)),
        "INTV" => Some(SystemSpec::cartridge(115)),
        "MSX" | "MSX2" | "MSX2+" | "OPENMSX" | "BLUEMSX" | "FMSX" => {
            Some(SystemSpec::cartridge(113))
        }
        "MVS" | "NEOGEO" => Some(SystemSpec::arcade(142)),
        "FBN" | "FBNEO" | "FBA" | "MAME" | "ARCADE" | "CPS1" | "CPS2" | "CPS3" => {
            Some(SystemSpec::arcade(75))
        }
        "PICO" | "PICO8" | "P8" => Some(SystemSpec::cartridge(234)),
        "PS" | "PS1" | "PSX" | "PCSX" | "DUCKSTATION" => Some(SystemSpec::optical(57)),
        "DC" | "FLYCAST" => Some(SystemSpec::optical(23)),
        "SAT" | "SATURN" => Some(SystemSpec::optical(22)),
        "SEGACD" | "MEGACD" | "MCD" | "SCD" => Some(SystemSpec::optical(20)),
        "PSP" | "PPSSPP" => Some(SystemSpec::optical(61)),
        "NEOCD" => Some(SystemSpec::optical(70)),
        "3DO" => Some(SystemSpec::optical(29)),
        "PCFX" => Some(SystemSpec::optical(72)),
        _ => None,
    };

    if exact.is_some() {
        return exact;
    }

    resolve_system_fallback(&upper).or_else(|| resolve_system_from_name(system_name, rom_path))
}

fn resolve_system_from_name(system_name: &str, rom_path: &Path) -> Option<SystemSpec> {
    let upper = system_name.trim().to_ascii_uppercase();
    if upper.contains("GAME BOY ADVANCE") {
        Some(SystemSpec::cartridge(12))
    } else if upper.contains("GAME BOY COLOR") {
        Some(SystemSpec::cartridge(10))
    } else if upper.contains("SUPER GAME BOY") {
        Some(SystemSpec::cartridge(127))
    } else if upper.contains("GAME BOY") {
        Some(SystemSpec::cartridge(9))
    } else if upper.contains("FAMICOM DISK") {
        Some(SystemSpec::floppy(106))
    } else if upper.contains("SUPER NINTENDO") || upper.contains("SUPER FAMICOM") {
        Some(SystemSpec::cartridge(4))
    } else if upper.contains("NINTENDO 64") {
        Some(SystemSpec::cartridge(14))
    } else if upper.contains("NINTENDO DS") {
        Some(SystemSpec::cartridge(15))
    } else if upper.contains("NINTENDO ENTERTAINMENT") || upper.contains("FAMICOM") {
        Some(SystemSpec::cartridge(3))
    } else if upper.contains("VIRTUAL BOY") {
        Some(SystemSpec::cartridge(11))
    } else if upper.contains("SEGA 32X") {
        Some(SystemSpec::cartridge(19))
    } else if upper.contains("SEGA CD") || upper.contains("MEGA CD") {
        Some(SystemSpec::optical(20))
    } else if upper.contains("SATURN") {
        Some(SystemSpec::optical(22))
    } else if upper.contains("DREAMCAST") {
        Some(SystemSpec::optical(23))
    } else if upper.contains("GENESIS") || upper.contains("MEGA DRIVE") {
        Some(SystemSpec::cartridge(1))
    } else if upper.contains("MASTER SYSTEM") {
        Some(SystemSpec::cartridge(2))
    } else if upper.contains("SG-1000") {
        Some(SystemSpec::cartridge(109))
    } else if upper.contains("GAME GEAR") {
        Some(SystemSpec::cartridge(21))
    } else if upper.contains("PC ENGINE") || upper.contains("TURBOGRAFX") {
        if is_cd_media_hint(system_name, rom_path) {
            Some(SystemSpec::optical(114))
        } else {
            Some(SystemSpec::cartridge(31))
        }
    } else if upper.contains("PLAYSTATION PORTABLE") || upper.contains("PSP") {
        Some(SystemSpec::optical(61))
    } else if upper.contains("PLAYSTATION") {
        Some(SystemSpec::optical(57))
    } else if upper.contains("NEO GEO POCKET COLOR") {
        Some(SystemSpec::cartridge(82))
    } else if upper.contains("NEO GEO POCKET") {
        Some(SystemSpec::cartridge(25))
    } else if upper.contains("NEO GEO CD") {
        Some(SystemSpec::optical(70))
    } else if upper.contains("NEO GEO") {
        Some(SystemSpec::arcade(142))
    } else if upper.contains("WONDERSWAN COLOR") {
        Some(SystemSpec::cartridge(46))
    } else if upper.contains("WONDERSWAN") {
        Some(SystemSpec::cartridge(45))
    } else if upper.contains("LYNX") {
        Some(SystemSpec::cartridge(28))
    } else if upper.contains("ATARI 2600") {
        Some(SystemSpec::cartridge(26))
    } else if upper.contains("ATARI 5200") {
        Some(SystemSpec::cartridge(40))
    } else if upper.contains("ATARI 7800") {
        Some(SystemSpec::cartridge(41))
    } else if upper.contains("COLECO") {
        Some(SystemSpec::cartridge(48))
    } else if upper.contains("INTELLIVISION") {
        Some(SystemSpec::cartridge(115))
    } else if upper.contains("MSX") {
        Some(SystemSpec::cartridge(113))
    } else if upper.contains("PICO-8") || upper.contains("PICO8") {
        Some(SystemSpec::cartridge(234))
    } else if upper.contains("ARCADE") {
        Some(SystemSpec::arcade(75))
    } else {
        resolve_system_fallback(&upper)
    }
}

fn resolve_system_fallback(upper: &str) -> Option<SystemSpec> {
    if upper.contains("GBA") {
        Some(SystemSpec::cartridge(12))
    } else if upper.contains("GBC") {
        Some(SystemSpec::cartridge(10))
    } else if upper.contains("SNES") || upper.contains("SFC") {
        Some(SystemSpec::cartridge(4))
    } else if upper.contains("MSX") {
        Some(SystemSpec::cartridge(113))
    } else if upper.contains("32X") {
        Some(SystemSpec::cartridge(19))
    } else if upper.contains("N64") || upper.contains("MUPEN") {
        Some(SystemSpec::cartridge(14))
    } else if upper.contains("VIRTUAL") || upper.contains("VBOY") {
        Some(SystemSpec::cartridge(11))
    } else if upper.contains("SEGACD") || upper.contains("MEGACD") {
        Some(SystemSpec::optical(20))
    } else if upper.contains("SATURN") {
        Some(SystemSpec::optical(22))
    } else if upper.contains("PSX") || upper.contains("PS1") || upper.contains("PCSX") {
        Some(SystemSpec::optical(57))
    } else if upper.contains("NDS") {
        Some(SystemSpec::cartridge(15))
    } else if upper.contains("PSP") {
        Some(SystemSpec::optical(61))
    } else if upper.contains("FDS") || upper.contains("FAMICOM DISK") {
        Some(SystemSpec::floppy(106))
    } else if upper.contains("NES") {
        Some(SystemSpec::cartridge(3))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn spec_for(tag: &str, sys_name: &str, file: &str) -> Option<SystemSpec> {
        resolve_system_by_tag(tag, sys_name, Path::new(file))
    }

    #[test]
    fn resolves_core_tags_and_fallbacks_accurately() {
        assert_eq!(
            spec_for("MGBA", "Game Boy Advance", "/roms/GBA/minish.gba"),
            Some(SystemSpec::cartridge(12))
        );
        assert_eq!(
            spec_for("ARMGBA", "Game Boy Advance", "/roms/ARMGBA/golden.gba"),
            Some(SystemSpec::cartridge(12))
        );
        assert_eq!(
            spec_for("ARQGBA", "Game Boy Advance", "/roms/ARQGBA/minish.gba"),
            Some(SystemSpec::cartridge(12))
        );
        assert_eq!(
            spec_for("CUSTOM_GBA_CORE", "GBA", "/roms/g.gba"),
            Some(SystemSpec::cartridge(12))
        );
        assert_eq!(
            spec_for("ARMN64", "Nintendo 64", "/roms/N64/mario.z64"),
            Some(SystemSpec::cartridge(14))
        );
        assert_eq!(
            spec_for("FLYCAST", "Dreamcast", "/roms/DC/sa2.chd"),
            Some(SystemSpec::optical(23))
        );
        assert_eq!(
            spec_for("FDS", "Famicom Disk System", "/roms/FDS/zelda.fds"),
            Some(SystemSpec::floppy(106))
        );
        assert_eq!(
            spec_for("MVS", "Neo Geo", "/roms/NEOGEO/mslug.zip"),
            Some(SystemSpec::arcade(142))
        );
        assert_eq!(
            spec_for("FBNEO", "Arcade", "/roms/FBN/sf2.zip"),
            Some(SystemSpec::arcade(75))
        );
        assert_eq!(
            spec_for("SAT", "Sega Saturn", "/roms/SAT/astal.chd"),
            Some(SystemSpec::optical(22))
        );
        assert_eq!(
            spec_for("SEGACD", "Sega CD", "/roms/SEGACD/soniccd.chd"),
            Some(SystemSpec::optical(20))
        );
        assert_eq!(
            spec_for("32X", "Sega 32X", "/roms/32X/knuckles.32x"),
            Some(SystemSpec::cartridge(19))
        );
        assert_eq!(
            spec_for("MSX2", "MSX", "/roms/MSX/mg2.rom"),
            Some(SystemSpec::cartridge(113))
        );
        assert_eq!(
            spec_for("VB", "Virtual Boy", "/roms/VB/wario.vb"),
            Some(SystemSpec::cartridge(11))
        );
        assert_eq!(
            spec_for("DSP", "Nintendo DS", "/roms/Nintendo DS (DSP)/mario.nds"),
            Some(SystemSpec::cartridge(15))
        );
        assert_eq!(
            spec_for(
                "CUSTOM_EMU",
                "Nintendo DS",
                "/roms/Nintendo DS (CUSTOM_EMU)/zelda.nds"
            ),
            Some(SystemSpec::cartridge(15))
        );
        assert_eq!(spec_for("UNKNOWN_EMU", "Unknown", "/roms/foo.bin"), None);
    }

    #[test]
    fn resolves_pce_hucard_vs_pce_cd() {
        assert_eq!(
            spec_for("PCE", "PC Engine", "/roms/PCE/bonk.pce"),
            Some(SystemSpec::cartridge(31))
        );
        assert_eq!(
            spec_for("PCE", "PC Engine CD", "/roms/PCE/dracula.bin"),
            Some(SystemSpec::optical(114))
        );
        assert_eq!(
            spec_for("PCE", "PC Engine", "/roms/PCE/dracula.chd"),
            Some(SystemSpec::optical(114))
        );
        assert_eq!(
            spec_for("PCECD", "PC Engine CD", "/roms/PCECD/ys.cue"),
            Some(SystemSpec::optical(114))
        );

        let game = GameEntry {
            id: "1".to_string(),
            title: "Rondo".to_string(),
            raw_name: "Rondo".to_string(),
            system_tag: "PCE".to_string(),
            system_name: "PC Engine CD".to_string(),
            rom_path: PathBuf::from("/roms/PCE/rondo.chd"),
            emu_path: PathBuf::from("/Emus/h700/PCE.pak/launch.sh"),
            boxart_path: None,
            rel_path: "Roms/PCE/rondo.chd".to_string(),
            alias: None,
            region_override: None,
        };
        assert_eq!(resolve_system(&game), Some(SystemSpec::optical(114)));
    }
}
