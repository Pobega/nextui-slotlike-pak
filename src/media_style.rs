use crate::library::GameEntry;
use crate::sdl::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GameRegion {
    Usa,
    Europe,
    Japan,
}

impl GameRegion {
    pub fn code(self) -> &'static str {
        match self {
            Self::Usa => "us",
            Self::Europe => "eu",
            Self::Japan => "jp",
        }
    }

    pub fn from_code(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "us" | "usa" | "na" | "u" => Some(Self::Usa),
            "eu" | "eur" | "europe" | "pal" | "e" | "uk" | "fr" | "de" | "es" | "it" | "au" => {
                Some(Self::Europe)
            }
            "jp" | "jpn" | "japan" | "j" => Some(Self::Japan),
            _ => None,
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Usa => "US",
            Self::Europe => "EU",
            Self::Japan => "JP",
        }
    }
}

pub fn parse_rom_region(raw_name: &str) -> Option<GameRegion> {
    let mut rest = raw_name;
    while let Some(open) = rest.find('(') {
        let after_open = &rest[open + 1..];
        let Some(close) = after_open.find(')') else {
            break;
        };
        let group = &after_open[..close];
        for token in group.split(',') {
            match token.trim().to_ascii_lowercase().as_str() {
                "japan" | "jpn" | "jp" | "j" => return Some(GameRegion::Japan),
                "europe" | "eur" | "eu" | "e" | "pal" | "uk" | "united kingdom" | "france"
                | "germany" | "spain" | "italy" | "australia" | "netherlands" | "sweden"
                | "scandinavia" => return Some(GameRegion::Europe),
                "usa" | "us" | "u" | "north america" | "canada" => return Some(GameRegion::Usa),
                _ => {}
            }
        }
        rest = &after_open[close + 1..];
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MediaShape {
    GameBoy,
    GameBoyColor,
    GameBoyAdvance,
    Nes,
    Famicom,
    Snes,
    SuperFamicom,
    N64,
    Genesis,
    MegaDriveJp,
    Sega32X,
    MasterSystem,
    SegaMark3,
    GameGear,
    HuCard,
    PcEngineHuCard,
    NeoGeoPocket,
    WonderSwan,
    AtariCart,
    MsxCart,
    VirtualBoy,
    DsCard,
    JewelCase,
    SaturnLongbox,
    SaturnJewelCase,
    DreamcastCase,
    DreamcastPalCase,
    SegaCdCase,
    MegaCdCase,
    FamicomDisk,
    UmdCase,
    ArcadeMvs,
    Pico8,
    GenericCart,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ConsoleDeckKind {
    HandheldFlush,
    HandheldTall,
    HomeTopLoader,
    HomeFrontLoader,
    OpticalDrive,
}

impl ConsoleDeckKind {
    pub fn cart_insert_depth_ratio(self) -> f32 {
        match self {
            Self::HandheldFlush => 0.94,
            Self::HandheldTall => 0.78,
            Self::HomeFrontLoader => 0.72,
            Self::HomeTopLoader => 0.50,
            Self::OpticalDrive => 1.0,
        }
    }
}

const NES_TOP_LOADER_DEPTH: f32 = 0.345;
const FAMICOM_TOP_LOADER_DEPTH: f32 = 0.36;
const SFC_TOP_LOADER_DEPTH: f32 = 0.44;
const FULL_LABEL_TOP_LOADER_DEPTH: f32 = 0.26;
const GENESIS_TOP_LOADER_DEPTH: f32 = 0.46;
const SMS_TOP_LOADER_DEPTH: f32 = 0.62;
const MARK3_FRONT_LOADER_DEPTH: f32 = 0.40;

impl MediaShape {
    pub fn base_family(self) -> Self {
        match self {
            Self::Famicom => Self::Nes,
            Self::SuperFamicom => Self::Snes,
            Self::MegaDriveJp => Self::Genesis,
            Self::SegaMark3 => Self::MasterSystem,
            Self::PcEngineHuCard => Self::HuCard,
            Self::SaturnJewelCase => Self::SaturnLongbox,
            Self::MegaCdCase => Self::SegaCdCase,
            Self::DreamcastPalCase => Self::DreamcastCase,
            other => other,
        }
    }

    pub fn resolve_regional_variant(self, region: GameRegion) -> Self {
        match (self.base_family(), region) {
            (Self::Nes, GameRegion::Japan) => Self::Famicom,
            (Self::Snes, GameRegion::Japan | GameRegion::Europe) => Self::SuperFamicom,
            (Self::Genesis, GameRegion::Japan) => Self::MegaDriveJp,
            (Self::MasterSystem, GameRegion::Japan) => Self::SegaMark3,
            (Self::HuCard, GameRegion::Japan) => Self::PcEngineHuCard,
            (Self::SaturnLongbox, GameRegion::Japan) => Self::SaturnJewelCase,
            (Self::SegaCdCase, GameRegion::Japan | GameRegion::Europe) => Self::MegaCdCase,
            (Self::DreamcastCase, GameRegion::Europe) => Self::DreamcastPalCase,
            (base, _) => base,
        }
    }

    pub fn has_regional_variant(self) -> bool {
        matches!(
            self.base_family(),
            Self::Nes
                | Self::Snes
                | Self::Genesis
                | Self::MasterSystem
                | Self::HuCard
                | Self::SaturnLongbox
                | Self::SegaCdCase
                | Self::DreamcastCase
        )
    }

    pub fn alternate_region(self, current: GameRegion) -> Option<GameRegion> {
        match self.base_family() {
            Self::Nes | Self::Genesis | Self::MasterSystem | Self::HuCard | Self::SaturnLongbox => {
                Some(match current {
                    GameRegion::Japan => GameRegion::Usa,
                    _ => GameRegion::Japan,
                })
            }
            Self::Snes | Self::SegaCdCase => Some(match current {
                GameRegion::Japan | GameRegion::Europe => GameRegion::Usa,
                GameRegion::Usa => GameRegion::Japan,
            }),
            Self::DreamcastCase => Some(match current {
                GameRegion::Europe => GameRegion::Usa,
                _ => GameRegion::Europe,
            }),
            _ => None,
        }
    }

    pub fn shell_region_label(self) -> Option<&'static str> {
        match self {
            Self::Nes => Some("NES"),
            Self::Famicom => Some("Famicom"),
            Self::Snes => Some("US SNES"),
            Self::SuperFamicom => Some("SFC/PAL"),
            Self::Genesis => Some("Genesis"),
            Self::MegaDriveJp => Some("MD JP"),
            Self::MasterSystem => Some("SMS"),
            Self::SegaMark3 => Some("Mark III"),
            Self::HuCard => Some("TG-16"),
            Self::PcEngineHuCard => Some("PCE"),
            Self::SaturnLongbox => Some("US/PAL"),
            Self::SaturnJewelCase => Some("JP Jewel"),
            Self::SegaCdCase => Some("Sega CD"),
            Self::MegaCdCase => Some("Mega CD"),
            Self::DreamcastCase => Some("US/JP"),
            Self::DreamcastPalCase => Some("PAL Blue"),
            _ => None,
        }
    }

    pub fn is_disc_based(self) -> bool {
        matches!(
            self,
            MediaShape::JewelCase
                | MediaShape::SaturnLongbox
                | MediaShape::SaturnJewelCase
                | MediaShape::DreamcastCase
                | MediaShape::DreamcastPalCase
                | MediaShape::SegaCdCase
                | MediaShape::MegaCdCase
                | MediaShape::FamicomDisk
                | MediaShape::UmdCase
        )
    }

    pub fn has_clamshell_lid(self) -> bool {
        matches!(
            self,
            MediaShape::JewelCase
                | MediaShape::SaturnLongbox
                | MediaShape::SaturnJewelCase
                | MediaShape::DreamcastCase
                | MediaShape::DreamcastPalCase
                | MediaShape::SegaCdCase
                | MediaShape::MegaCdCase
        )
    }

    pub fn spins_on_insert(self) -> bool {
        matches!(
            self,
            MediaShape::JewelCase
                | MediaShape::SaturnLongbox
                | MediaShape::SaturnJewelCase
                | MediaShape::DreamcastCase
                | MediaShape::DreamcastPalCase
                | MediaShape::SegaCdCase
                | MediaShape::MegaCdCase
        )
    }

    pub fn flips_on_insert(self) -> bool {
        matches!(
            self,
            MediaShape::HuCard
                | MediaShape::PcEngineHuCard
                | MediaShape::FamicomDisk
                | MediaShape::UmdCase
        )
    }

    pub fn flips_to_back_on_insert(self) -> bool {
        matches!(self, MediaShape::AtariCart)
    }

    pub fn cart_insert_depth_ratio(self) -> f32 {
        match self {
            // Top-loaders whose label runs down most of the front sit shallower
            // in the slot so the title and artwork stay clearly above the lip.
            Self::Nes => NES_TOP_LOADER_DEPTH,
            Self::Famicom => FAMICOM_TOP_LOADER_DEPTH,
            Self::SuperFamicom => SFC_TOP_LOADER_DEPTH,
            Self::AtariCart | Self::MsxCart | Self::ArcadeMvs | Self::Pico8 | Self::GenericCart => {
                FULL_LABEL_TOP_LOADER_DEPTH
            }
            Self::Genesis | Self::MegaDriveJp | Self::Sega32X => GENESIS_TOP_LOADER_DEPTH,
            Self::MasterSystem => SMS_TOP_LOADER_DEPTH,
            Self::SegaMark3 => MARK3_FRONT_LOADER_DEPTH,
            _ => self.console_deck_kind().cart_insert_depth_ratio(),
        }
    }

    pub fn console_deck_kind(self) -> ConsoleDeckKind {
        match self {
            Self::GameBoyAdvance
            | Self::VirtualBoy
            | Self::DsCard
            | Self::GameGear
            | Self::HuCard
            | Self::PcEngineHuCard
            | Self::NeoGeoPocket
            | Self::WonderSwan => ConsoleDeckKind::HandheldFlush,
            Self::GameBoy | Self::GameBoyColor => ConsoleDeckKind::HandheldTall,
            Self::Nes
            | Self::Famicom
            | Self::Snes
            | Self::SuperFamicom
            | Self::N64
            | Self::Genesis
            | Self::MegaDriveJp
            | Self::Sega32X
            | Self::AtariCart
            | Self::MsxCart
            | Self::ArcadeMvs
            | Self::Pico8
            | Self::GenericCart => ConsoleDeckKind::HomeTopLoader,
            Self::MasterSystem | Self::SegaMark3 => ConsoleDeckKind::HomeFrontLoader,
            Self::JewelCase
            | Self::SaturnLongbox
            | Self::SaturnJewelCase
            | Self::DreamcastCase
            | Self::DreamcastPalCase
            | Self::SegaCdCase
            | Self::MegaCdCase
            | Self::FamicomDisk
            | Self::UmdCase => ConsoleDeckKind::OpticalDrive,
        }
    }

    pub fn relative_scale(self) -> f32 {
        match self {
            Self::SaturnLongbox | Self::SegaCdCase | Self::UmdCase => 1.18,
            Self::JewelCase
            | Self::DreamcastCase
            | Self::SaturnJewelCase
            | Self::MegaCdCase
            | Self::DreamcastPalCase => 1.04,
            Self::Nes | Self::ArcadeMvs => 1.00,
            Self::FamicomDisk => 0.90,
            Self::Snes | Self::SuperFamicom | Self::N64 | Self::AtariCart => 0.88,
            Self::Genesis
            | Self::MegaDriveJp
            | Self::Sega32X
            | Self::MasterSystem
            | Self::SegaMark3 => 0.86,
            Self::HuCard | Self::PcEngineHuCard | Self::MsxCart | Self::GenericCart => 0.84,
            Self::GameBoy | Self::GameBoyColor => 0.82,
            Self::GameGear => 0.80,
            Self::Pico8 | Self::DsCard | Self::Famicom => 0.78,
            Self::VirtualBoy => 0.76,
            Self::NeoGeoPocket => 0.72,
            Self::GameBoyAdvance | Self::WonderSwan => 0.68,
        }
    }

    pub fn base_style(self) -> MediaStyle {
        base_style_for_shape(self)
    }

    pub fn aspect_ratio(self) -> f32 {
        base_style_for_shape(self).aspect_ratio
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MediaStyle {
    pub shape: MediaShape,
    pub aspect_ratio: f32,
    pub shell_color: Color,
    pub accent_color: Color,
    pub backdrop_color: Color,
    pub slot_bezel_color: Color,
    pub band_text_color: Color,
}

impl MediaStyle {
    pub fn for_system(tag: &str, game_title: &str) -> Self {
        let upper = tag.trim().to_ascii_uppercase();
        let shape = shape_from_tag(&upper);
        let mut style = base_style_for_shape(shape);
        if let Some(special) = iconic_special_shell(shape, game_title) {
            style.shell_color = special;
        }
        style
    }

    pub fn for_shape(shape: MediaShape) -> Self {
        base_style_for_shape(shape)
    }

    pub fn for_game(game: &GameEntry) -> Self {
        let upper = game.system_tag.trim().to_ascii_uppercase();
        let mut shape = shape_from_tag(&upper);
        if shape == MediaShape::GenericCart {
            shape = shape_from_system_name(&game.system_name);
        }
        if shape == MediaShape::HuCard && is_pce_cd_game(game) {
            shape = MediaShape::JewelCase;
        }
        shape = shape.resolve_regional_variant(game.effective_region());
        let mut style = base_style_for_shape(shape);
        if let Some(special) = iconic_special_shell(shape, &game.title) {
            style.shell_color = special;
        }
        style
    }
}

fn is_pce_cd_game(game: &GameEntry) -> bool {
    if game.system_name.to_ascii_uppercase().contains("CD") {
        return true;
    }
    game.rom_path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "chd" | "cue" | "iso" | "m3u"
            )
        })
}

pub fn shape_from_tag(tag: &str) -> MediaShape {
    let upper = tag.trim().to_ascii_uppercase();
    match upper.as_str() {
        "GB" | "SGB" | "DMG" | "GAMBATTE" | "SAMEBOY" => MediaShape::GameBoy,
        "GBC" | "TGBDUAL" => MediaShape::GameBoyColor,
        "GBA" | "MGBA" | "ARMGBA" | "ARQGBA" | "GPSP" | "VBA" | "VBAM" => {
            MediaShape::GameBoyAdvance
        }
        "NES" | "FC" | "FCEUMM" | "NESTOPIA" => MediaShape::Nes,
        "FDS" => MediaShape::FamicomDisk,
        "SNES" | "SFC" | "SUPA" | "SNES9X" | "ARMSNES" | "BSNES" => MediaShape::Snes,
        "N64" | "ARMN64" | "MUPEN64" | "MUPEN64PLUS" | "PN64" | "PARALLEL" => MediaShape::N64,
        "MD" | "GEN" | "GENESIS" | "MEGADRIVE" | "PICODRIVE" => MediaShape::Genesis,
        "SEGA32X" | "32X" => MediaShape::Sega32X,
        "SMS" | "SG1000" => MediaShape::MasterSystem,
        "GG" => MediaShape::GameGear,
        "PCE" | "TG16" => MediaShape::HuCard,
        "NGP" | "NGPC" | "PKM" | "POKEMINI" => MediaShape::NeoGeoPocket,
        "WS" | "WSC" | "LYNX" => MediaShape::WonderSwan,
        "A2600" | "A5200" | "A7800" | "COLECO" | "INTV" | "ATARI" => MediaShape::AtariCart,
        "MSX" | "MSX2" | "MSX2+" | "OPENMSX" | "BLUEMSX" | "FMSX" => MediaShape::MsxCart,
        "VB" | "VBOY" | "VIRTUALBOY" => MediaShape::VirtualBoy,
        "NDS" | "3DS" | "DRASTIC" | "MELONDS" | "DSP" | "DSPERATE" => MediaShape::DsCard,
        "DC" | "FLYCAST" => MediaShape::DreamcastCase,
        "SEGACD" | "MEGACD" | "MCD" | "SCD" => MediaShape::SegaCdCase,
        "SAT" | "SATURN" => MediaShape::SaturnLongbox,
        "PS" | "PS1" | "PSX" | "PCSX" | "DUCKSTATION" | "PCECD" | "NEOCD" | "3DO" | "GC"
        | "PCFX" => MediaShape::JewelCase,
        "PSP" | "PPSSPP" => MediaShape::UmdCase,
        "FBA" | "FBNEO" | "FBN" | "MAME" | "NEOGEO" | "MVS" | "ARCADE" | "CPS1" | "CPS2"
        | "CPS3" => MediaShape::ArcadeMvs,
        "PICO" | "PICO8" | "P8" | "TIC80" => MediaShape::Pico8,
        _ => shape_from_tag_fallback(&upper),
    }
}

fn shape_from_system_name(system_name: &str) -> MediaShape {
    let upper = system_name.trim().to_ascii_uppercase();
    if upper.contains("GAME BOY ADVANCE") {
        MediaShape::GameBoyAdvance
    } else if upper.contains("GAME BOY COLOR") {
        MediaShape::GameBoyColor
    } else if upper.contains("GAME BOY") {
        MediaShape::GameBoy
    } else if upper.contains("FAMICOM DISK") {
        MediaShape::FamicomDisk
    } else if upper.contains("SUPER NINTENDO") || upper.contains("SUPER FAMICOM") {
        MediaShape::Snes
    } else if upper.contains("NINTENDO 64") {
        MediaShape::N64
    } else if upper.contains("NINTENDO DS") {
        MediaShape::DsCard
    } else if upper.contains("NINTENDO ENTERTAINMENT") || upper.contains("FAMICOM") {
        MediaShape::Nes
    } else if upper.contains("VIRTUAL BOY") {
        MediaShape::VirtualBoy
    } else if upper.contains("SEGA 32X") {
        MediaShape::Sega32X
    } else if upper.contains("SEGA CD") || upper.contains("MEGA CD") {
        MediaShape::SegaCdCase
    } else if upper.contains("SATURN") {
        MediaShape::SaturnLongbox
    } else if upper.contains("DREAMCAST") {
        MediaShape::DreamcastCase
    } else if upper.contains("GENESIS") || upper.contains("MEGA DRIVE") {
        MediaShape::Genesis
    } else if upper.contains("MASTER SYSTEM") || upper.contains("SG-1000") {
        MediaShape::MasterSystem
    } else if upper.contains("GAME GEAR") {
        MediaShape::GameGear
    } else if upper.contains("PC ENGINE") || upper.contains("TURBOGRAFX") {
        if upper.contains("CD") {
            MediaShape::JewelCase
        } else {
            MediaShape::HuCard
        }
    } else if upper.contains("PLAYSTATION PORTABLE") || upper.contains("PSP") {
        MediaShape::UmdCase
    } else if upper.contains("PLAYSTATION") {
        MediaShape::JewelCase
    } else if upper.contains("NEO GEO POCKET") {
        MediaShape::NeoGeoPocket
    } else if upper.contains("NEO GEO") || upper.contains("ARCADE") {
        MediaShape::ArcadeMvs
    } else if upper.contains("WONDERSWAN") || upper.contains("LYNX") {
        MediaShape::WonderSwan
    } else if upper.contains("ATARI") || upper.contains("COLECO") || upper.contains("INTELLIVISION")
    {
        MediaShape::AtariCart
    } else if upper.contains("MSX") {
        MediaShape::MsxCart
    } else if upper.contains("PICO-8") || upper.contains("PICO8") {
        MediaShape::Pico8
    } else {
        shape_from_tag_fallback(&upper)
    }
}

fn shape_from_tag_fallback(upper: &str) -> MediaShape {
    if upper.contains("GBA") {
        MediaShape::GameBoyAdvance
    } else if upper.contains("GBC") {
        MediaShape::GameBoyColor
    } else if upper.contains("SNES") || upper.contains("SFC") {
        MediaShape::Snes
    } else if upper.contains("MSX") {
        MediaShape::MsxCart
    } else if upper.contains("32X") {
        MediaShape::Sega32X
    } else if upper.contains("N64") || upper.contains("MUPEN") {
        MediaShape::N64
    } else if upper.contains("VIRTUAL") || upper.contains("VBOY") {
        MediaShape::VirtualBoy
    } else if upper.contains("SEGACD") || upper.contains("MEGACD") {
        MediaShape::SegaCdCase
    } else if upper.contains("SATURN") {
        MediaShape::SaturnLongbox
    } else if upper.contains("PSX") || upper.contains("PS1") || upper.contains("PCSX") {
        MediaShape::JewelCase
    } else if upper.contains("NDS") {
        MediaShape::DsCard
    } else if upper.contains("PSP") {
        MediaShape::UmdCase
    } else if upper.contains("FDS") || upper.contains("FAMICOM DISK") {
        MediaShape::FamicomDisk
    } else if upper.contains("NES") {
        MediaShape::Nes
    } else {
        MediaShape::GenericCart
    }
}

fn base_style_for_shape(shape: MediaShape) -> MediaStyle {
    match shape {
        MediaShape::GameBoy => MediaStyle {
            shape,
            aspect_ratio: 0.88,
            shell_color: Color::rgb(168, 166, 158),
            accent_color: Color::rgb(138, 43, 98),
            backdrop_color: Color::rgb(26, 28, 25),
            slot_bezel_color: Color::rgb(42, 43, 39),
            band_text_color: Color::rgb(245, 243, 238),
        },
        MediaShape::GameBoyColor => MediaStyle {
            shape,
            aspect_ratio: 0.88,
            shell_color: Color::rgb(168, 166, 158),
            accent_color: Color::rgb(0, 168, 150),
            backdrop_color: Color::rgb(21, 27, 34),
            slot_bezel_color: Color::rgb(31, 36, 44),
            band_text_color: Color::rgb(245, 247, 250),
        },
        MediaShape::GameBoyAdvance => MediaStyle {
            shape,
            aspect_ratio: 1.72,
            shell_color: Color::rgb(52, 55, 60),
            accent_color: Color::rgb(106, 98, 210),
            backdrop_color: Color::rgb(23, 24, 35),
            slot_bezel_color: Color::rgb(34, 36, 52),
            band_text_color: Color::rgb(245, 245, 250),
        },
        MediaShape::Nes => MediaStyle {
            shape,
            aspect_ratio: 0.89,
            shell_color: Color::rgb(138, 136, 134),
            accent_color: Color::rgb(208, 46, 46),
            backdrop_color: Color::rgb(29, 24, 26),
            slot_bezel_color: Color::rgb(39, 36, 38),
            band_text_color: Color::rgb(250, 246, 246),
        },
        MediaShape::Famicom => MediaStyle {
            shape,
            aspect_ratio: 1.52,
            shell_color: Color::rgb(230, 194, 42),
            accent_color: Color::rgb(154, 30, 46),
            backdrop_color: Color::rgb(30, 22, 24),
            slot_bezel_color: Color::rgb(46, 30, 34),
            band_text_color: Color::rgb(250, 246, 238),
        },
        MediaShape::Snes => MediaStyle {
            shape,
            aspect_ratio: 1.60,
            shell_color: Color::rgb(162, 162, 170),
            accent_color: Color::rgb(108, 78, 176),
            backdrop_color: Color::rgb(25, 24, 34),
            slot_bezel_color: Color::rgb(38, 36, 48),
            band_text_color: Color::rgb(248, 246, 252),
        },
        MediaShape::SuperFamicom => MediaStyle {
            shape,
            aspect_ratio: 1.50,
            shell_color: Color::rgb(168, 168, 172),
            accent_color: Color::rgb(42, 114, 206),
            backdrop_color: Color::rgb(24, 26, 32),
            slot_bezel_color: Color::rgb(38, 40, 48),
            band_text_color: Color::rgb(248, 248, 252),
        },
        MediaShape::N64 => MediaStyle {
            shape,
            aspect_ratio: 1.54,
            shell_color: Color::rgb(142, 146, 152),
            accent_color: Color::rgb(220, 62, 54),
            backdrop_color: Color::rgb(24, 27, 30),
            slot_bezel_color: Color::rgb(34, 37, 41),
            band_text_color: Color::rgb(250, 248, 245),
        },
        MediaShape::Genesis => MediaStyle {
            shape,
            aspect_ratio: 1.54,
            shell_color: Color::rgb(34, 36, 40),
            accent_color: Color::rgb(210, 44, 52),
            backdrop_color: Color::rgb(21, 23, 28),
            slot_bezel_color: Color::rgb(28, 30, 36),
            band_text_color: Color::rgb(248, 248, 250),
        },
        MediaShape::MegaDriveJp => MediaStyle {
            shape,
            aspect_ratio: 1.54,
            shell_color: Color::rgb(32, 34, 38),
            accent_color: Color::rgb(198, 34, 86),
            backdrop_color: Color::rgb(22, 20, 28),
            slot_bezel_color: Color::rgb(30, 28, 36),
            band_text_color: Color::rgb(248, 246, 250),
        },
        MediaShape::Sega32X => MediaStyle {
            shape,
            aspect_ratio: 1.48,
            shell_color: Color::rgb(30, 32, 37),
            accent_color: Color::rgb(228, 178, 32),
            backdrop_color: Color::rgb(20, 20, 26),
            slot_bezel_color: Color::rgb(24, 26, 32),
            band_text_color: Color::rgb(246, 244, 236),
        },
        MediaShape::MasterSystem => MediaStyle {
            shape,
            aspect_ratio: 1.56,
            shell_color: Color::rgb(28, 30, 34),
            accent_color: Color::rgb(216, 48, 48),
            backdrop_color: Color::rgb(20, 22, 26),
            slot_bezel_color: Color::rgb(28, 30, 36),
            band_text_color: Color::rgb(248, 248, 250),
        },
        MediaShape::SegaMark3 => MediaStyle {
            shape,
            aspect_ratio: 1.56,
            shell_color: Color::rgb(202, 170, 84),
            accent_color: Color::rgb(208, 44, 48),
            backdrop_color: Color::rgb(26, 23, 20),
            slot_bezel_color: Color::rgb(38, 34, 30),
            band_text_color: Color::rgb(252, 248, 240),
        },
        MediaShape::GameGear => MediaStyle {
            shape,
            aspect_ratio: 1.04,
            shell_color: Color::rgb(52, 55, 60),
            accent_color: Color::rgb(42, 134, 214),
            backdrop_color: Color::rgb(20, 25, 34),
            slot_bezel_color: Color::rgb(30, 35, 46),
            band_text_color: Color::rgb(246, 250, 255),
        },
        MediaShape::HuCard => MediaStyle {
            shape,
            aspect_ratio: 0.64,
            shell_color: Color::rgb(34, 36, 40),
            accent_color: Color::rgb(228, 98, 42),
            backdrop_color: Color::rgb(31, 25, 22),
            slot_bezel_color: Color::rgb(44, 36, 32),
            band_text_color: Color::rgb(255, 250, 246),
        },
        MediaShape::PcEngineHuCard => MediaStyle {
            shape,
            aspect_ratio: 0.64,
            shell_color: Color::rgb(236, 234, 226),
            accent_color: Color::rgb(204, 42, 46),
            backdrop_color: Color::rgb(28, 24, 24),
            slot_bezel_color: Color::rgb(42, 36, 36),
            band_text_color: Color::rgb(254, 250, 248),
        },
        MediaShape::NeoGeoPocket => MediaStyle {
            shape,
            aspect_ratio: 1.28,
            shell_color: Color::rgb(52, 54, 60),
            accent_color: Color::rgb(46, 114, 198),
            backdrop_color: Color::rgb(22, 25, 32),
            slot_bezel_color: Color::rgb(34, 37, 45),
            band_text_color: Color::rgb(246, 248, 252),
        },
        MediaShape::WonderSwan => MediaStyle {
            shape,
            aspect_ratio: 1.78,
            shell_color: Color::rgb(58, 60, 66),
            accent_color: Color::rgb(52, 158, 174),
            backdrop_color: Color::rgb(22, 26, 30),
            slot_bezel_color: Color::rgb(34, 39, 44),
            band_text_color: Color::rgb(246, 250, 252),
        },
        MediaShape::AtariCart => MediaStyle {
            shape,
            aspect_ratio: 0.84,
            shell_color: Color::rgb(30, 32, 36),
            accent_color: Color::rgb(224, 96, 36),
            backdrop_color: Color::rgb(24, 21, 19),
            slot_bezel_color: Color::rgb(36, 32, 29),
            band_text_color: Color::rgb(252, 246, 240),
        },
        MediaShape::MsxCart => MediaStyle {
            shape,
            aspect_ratio: 1.56,
            shell_color: Color::rgb(30, 32, 37),
            accent_color: Color::rgb(52, 148, 212),
            backdrop_color: Color::rgb(18, 22, 28),
            slot_bezel_color: Color::rgb(26, 28, 34),
            band_text_color: Color::rgb(244, 246, 250),
        },
        MediaShape::VirtualBoy => MediaStyle {
            shape,
            aspect_ratio: 1.04,
            shell_color: Color::rgb(162, 164, 168),
            accent_color: Color::rgb(214, 34, 42),
            backdrop_color: Color::rgb(28, 14, 18),
            slot_bezel_color: Color::rgb(32, 34, 40),
            band_text_color: Color::rgb(244, 240, 240),
        },
        MediaShape::DsCard => MediaStyle {
            shape,
            aspect_ratio: 0.94,
            shell_color: Color::rgb(82, 85, 92),
            accent_color: Color::rgb(52, 152, 219),
            backdrop_color: Color::rgb(21, 26, 33),
            slot_bezel_color: Color::rgb(32, 37, 45),
            band_text_color: Color::rgb(245, 250, 255),
        },
        MediaShape::JewelCase => MediaStyle {
            shape,
            aspect_ratio: 1.12,
            shell_color: Color::rgb(30, 33, 39),
            accent_color: Color::rgb(58, 124, 198),
            backdrop_color: Color::rgb(21, 25, 31),
            slot_bezel_color: Color::rgb(26, 28, 34),
            band_text_color: Color::rgb(245, 248, 252),
        },
        MediaShape::SaturnLongbox => MediaStyle {
            shape,
            aspect_ratio: 0.80,
            shell_color: Color::rgb(26, 28, 34),
            accent_color: Color::rgb(46, 98, 206),
            backdrop_color: Color::rgb(18, 22, 30),
            slot_bezel_color: Color::rgb(28, 32, 42),
            band_text_color: Color::rgb(244, 246, 252),
        },
        MediaShape::SaturnJewelCase => MediaStyle {
            shape,
            aspect_ratio: 1.12,
            shell_color: Color::rgb(172, 178, 188),
            accent_color: Color::rgb(42, 112, 214),
            backdrop_color: Color::rgb(20, 24, 32),
            slot_bezel_color: Color::rgb(30, 36, 46),
            band_text_color: Color::rgb(244, 248, 254),
        },
        MediaShape::DreamcastCase => MediaStyle {
            shape,
            aspect_ratio: 1.12,
            shell_color: Color::rgb(24, 26, 30),
            accent_color: Color::rgb(228, 108, 38),
            backdrop_color: Color::rgb(30, 24, 21),
            slot_bezel_color: Color::rgb(26, 28, 34),
            band_text_color: Color::rgb(245, 248, 252),
        },
        MediaShape::DreamcastPalCase => MediaStyle {
            shape,
            aspect_ratio: 1.12,
            shell_color: Color::rgb(36, 108, 198),
            accent_color: Color::rgb(34, 120, 226),
            backdrop_color: Color::rgb(18, 24, 36),
            slot_bezel_color: Color::rgb(28, 38, 56),
            band_text_color: Color::rgb(244, 250, 255),
        },
        MediaShape::SegaCdCase => MediaStyle {
            shape,
            aspect_ratio: 0.80,
            shell_color: Color::rgb(26, 34, 52),
            accent_color: Color::rgb(42, 108, 212),
            backdrop_color: Color::rgb(16, 22, 36),
            slot_bezel_color: Color::rgb(24, 28, 38),
            band_text_color: Color::rgb(244, 248, 255),
        },
        MediaShape::MegaCdCase => MediaStyle {
            shape,
            aspect_ratio: 1.12,
            shell_color: Color::rgb(42, 46, 56),
            accent_color: Color::rgb(204, 42, 54),
            backdrop_color: Color::rgb(18, 20, 28),
            slot_bezel_color: Color::rgb(28, 32, 42),
            band_text_color: Color::rgb(244, 246, 252),
        },
        MediaShape::FamicomDisk => MediaStyle {
            shape,
            aspect_ratio: 0.96,
            shell_color: Color::rgb(218, 224, 232),
            accent_color: Color::rgb(240, 184, 18),
            backdrop_color: Color::rgb(34, 18, 18),
            slot_bezel_color: Color::rgb(42, 24, 24),
            band_text_color: Color::rgb(248, 244, 236),
        },
        MediaShape::UmdCase => MediaStyle {
            shape,
            aspect_ratio: 0.62,
            shell_color: Color::rgb(218, 224, 232),
            accent_color: Color::rgb(44, 118, 214),
            backdrop_color: Color::rgb(20, 24, 33),
            slot_bezel_color: Color::rgb(30, 35, 45),
            band_text_color: Color::rgb(248, 250, 255),
        },
        MediaShape::ArcadeMvs => MediaStyle {
            shape,
            aspect_ratio: 1.28,
            shell_color: Color::rgb(40, 42, 48),
            accent_color: Color::rgb(226, 166, 38),
            backdrop_color: Color::rgb(28, 24, 20),
            slot_bezel_color: Color::rgb(36, 32, 28),
            band_text_color: Color::rgb(24, 22, 18),
        },
        MediaShape::Pico8 => MediaStyle {
            shape,
            aspect_ratio: 0.92,
            shell_color: Color::rgb(234, 225, 206),
            accent_color: Color::rgb(255, 76, 118),
            backdrop_color: Color::rgb(29, 22, 30),
            slot_bezel_color: Color::rgb(42, 31, 43),
            band_text_color: Color::rgb(255, 248, 250),
        },
        MediaShape::GenericCart => MediaStyle {
            shape,
            aspect_ratio: 1.12,
            shell_color: Color::rgb(82, 86, 94),
            accent_color: Color::rgb(78, 162, 196),
            backdrop_color: Color::rgb(23, 26, 30),
            slot_bezel_color: Color::rgb(34, 38, 43),
            band_text_color: Color::rgb(245, 248, 252),
        },
    }
}

const SHELL_METALLIC_GOLD: Color = Color::rgb(208, 170, 56);
const SHELL_METALLIC_SILVER: Color = Color::rgb(188, 194, 204);
const SHELL_BANANA_YELLOW: Color = Color::rgb(232, 196, 40);
const SHELL_CRIMSON_RED: Color = Color::rgb(188, 38, 42);
const SHELL_FIRE_ORANGE_RED: Color = Color::rgb(218, 66, 36);
const SHELL_RUBY_RED: Color = Color::rgb(174, 34, 48);
const SHELL_ROYAL_BLUE: Color = Color::rgb(42, 88, 184);
const SHELL_SAPPHIRE_BLUE: Color = Color::rgb(34, 78, 178);
const SHELL_ELECTRIC_BLUE: Color = Color::rgb(42, 138, 210);
const SHELL_ICE_BLUE: Color = Color::rgb(122, 196, 224);
const SHELL_POWDER_BLUE: Color = Color::rgb(108, 152, 198);
const SHELL_EMERALD_GREEN: Color = Color::rgb(32, 148, 86);
const SHELL_LEAF_GREEN: Color = Color::rgb(68, 168, 72);
const SHELL_VIBRANT_GREEN: Color = Color::rgb(52, 152, 74);
const SHELL_ARMY_GREEN: Color = Color::rgb(78, 122, 66);
const SHELL_KIRBY_PINK: Color = Color::rgb(232, 118, 166);
const SHELL_MATTE_BLACK: Color = Color::rgb(40, 42, 48);
const SHELL_SOLAR_GREY: Color = Color::rgb(154, 162, 172);

fn iconic_special_shell(shape: MediaShape, title: &str) -> Option<Color> {
    let lower = title.to_ascii_lowercase();
    match shape {
        MediaShape::GameBoy | MediaShape::GameBoyColor => iconic_gb_shell(&lower),
        MediaShape::GameBoyAdvance => iconic_gba_shell(&lower),
        MediaShape::Nes => iconic_nes_shell(&lower),
        MediaShape::Famicom => {
            iconic_famicom_shell(&lower).or_else(|| Some(famicom_rainbow_shell(&lower)))
        }
        MediaShape::Snes | MediaShape::SuperFamicom => iconic_snes_shell(&lower),
        MediaShape::N64 => iconic_n64_shell(&lower),
        _ => None,
    }
}

fn is_pokemon_title(lower: &str) -> bool {
    lower.contains("pokemon") || lower.contains("pokémon")
}

fn iconic_gb_shell(lower: &str) -> Option<Color> {
    if is_pokemon_title(lower) {
        if lower.contains("crystal") {
            return Some(SHELL_ICE_BLUE);
        }
        if lower.contains("gold") {
            return Some(SHELL_METALLIC_GOLD);
        }
        if lower.contains("silver") {
            return Some(SHELL_METALLIC_SILVER);
        }
        if lower.contains("yellow") {
            return Some(SHELL_BANANA_YELLOW);
        }
        if lower.contains("red") {
            return Some(SHELL_CRIMSON_RED);
        }
        if lower.contains("blue") {
            return Some(SHELL_ROYAL_BLUE);
        }
        if lower.contains("green") {
            return Some(SHELL_VIBRANT_GREEN);
        }
        if lower.contains("pinball")
            || lower.contains("trading card")
            || lower.contains("puzzle challenge")
        {
            return Some(SHELL_MATTE_BLACK);
        }
    }
    if lower.contains("donkey kong land") {
        return Some(SHELL_BANANA_YELLOW);
    }
    if lower.contains("kirby tilt") || lower.contains("tamagotchi") {
        return Some(SHELL_KIRBY_PINK);
    }
    if lower.contains("link's awakening dx") || lower.contains("links awakening dx") {
        return Some(SHELL_MATTE_BLACK);
    }
    None
}

fn iconic_gba_shell(lower: &str) -> Option<Color> {
    if is_pokemon_title(lower) {
        if lower.contains("firered") || lower.contains("fire red") {
            return Some(SHELL_FIRE_ORANGE_RED);
        }
        if lower.contains("leafgreen") || lower.contains("leaf green") {
            return Some(SHELL_LEAF_GREEN);
        }
        if lower.contains("emerald") {
            return Some(SHELL_EMERALD_GREEN);
        }
        if lower.contains("ruby") {
            return Some(SHELL_RUBY_RED);
        }
        if lower.contains("sapphire") {
            return Some(SHELL_SAPPHIRE_BLUE);
        }
    }
    if lower.contains("boktai") {
        return Some(SHELL_SOLAR_GREY);
    }
    None
}

fn iconic_nes_shell(lower: &str) -> Option<Color> {
    if lower.contains("zelda") {
        return Some(SHELL_METALLIC_GOLD);
    }
    if lower.contains("tengen") {
        return Some(SHELL_MATTE_BLACK);
    }
    if lower.contains("bible adventures") || lower.contains("crystal mines") {
        return Some(SHELL_POWDER_BLUE);
    }
    None
}

const FAMICOM_RAINBOW_PALETTE: [Color; 8] = [
    Color::rgb(228, 192, 46),
    Color::rgb(186, 44, 54),
    Color::rgb(232, 226, 210),
    Color::rgb(48, 102, 184),
    Color::rgb(72, 164, 148),
    Color::rgb(46, 50, 58),
    Color::rgb(222, 122, 44),
    Color::rgb(92, 158, 96),
];

fn famicom_rainbow_shell(lower: &str) -> Color {
    let mut hash: u32 = 2_166_136_261;
    for &b in lower.as_bytes() {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(16_777_619);
    }
    FAMICOM_RAINBOW_PALETTE[(hash as usize) % FAMICOM_RAINBOW_PALETTE.len()]
}

fn iconic_famicom_shell(lower: &str) -> Option<Color> {
    if lower.contains("super mario bros. 3") || lower.contains("mario 3") {
        return Some(Color::rgb(226, 174, 36));
    }
    if lower.contains("super mario") {
        return Some(Color::rgb(230, 196, 44));
    }
    if lower.contains("mother") {
        return Some(Color::rgb(190, 40, 50));
    }
    if lower.contains("kirby") || lower.contains("hoshi no kirby") {
        return Some(Color::rgb(232, 138, 170));
    }
    if lower.contains("rockman") || lower.contains("mega man") {
        return Some(Color::rgb(46, 98, 186));
    }
    if lower.contains("dragon quest")
        || lower.contains("castlevania")
        || lower.contains("akumajou")
        || lower.contains("contra")
        || lower.contains("ninja")
        || lower.contains("batman")
    {
        return Some(Color::rgb(44, 48, 56));
    }
    if lower.contains("final fantasy") || lower.contains("famicom wars") {
        return Some(Color::rgb(234, 228, 212));
    }
    if lower.contains("donkey kong") || lower.contains("mario bros") {
        return Some(Color::rgb(184, 42, 54));
    }
    if lower.contains("ice climber") || lower.contains("balloon fight") {
        return Some(Color::rgb(76, 166, 186));
    }
    if lower.contains("gradius") || lower.contains("metroid") {
        return Some(Color::rgb(168, 174, 184));
    }
    if lower.contains("twinbee") || lower.contains("adventure island") {
        return Some(Color::rgb(78, 168, 116));
    }
    None
}

fn iconic_snes_shell(lower: &str) -> Option<Color> {
    if lower.contains("doom") || lower.contains("maximum carnage") {
        return Some(SHELL_CRIMSON_RED);
    }
    if lower.contains("killer instinct") {
        return Some(SHELL_MATTE_BLACK);
    }
    None
}

fn iconic_n64_shell(lower: &str) -> Option<Color> {
    if lower.contains("ocarina of time")
        || lower.contains("majora's mask")
        || lower.contains("majoras mask")
    {
        return Some(SHELL_METALLIC_GOLD);
    }
    if lower.contains("donkey kong 64")
        || lower.contains("dk64")
        || lower.contains("earthworm jim 3d")
    {
        return Some(SHELL_BANANA_YELLOW);
    }
    if lower.contains("tony hawk") {
        if lower.contains("3") {
            return Some(SHELL_MATTE_BLACK);
        }
        if lower.contains("2") {
            return Some(SHELL_BANANA_YELLOW);
        }
        return Some(SHELL_ROYAL_BLUE);
    }
    if lower.contains("spider-man")
        || lower.contains("spiderman")
        || lower.contains("rocket: robot")
        || lower.contains("rocket robot")
    {
        return Some(SHELL_CRIMSON_RED);
    }
    if lower.contains("world is not enough") {
        return Some(SHELL_ROYAL_BLUE);
    }
    if lower.contains("hydro thunder") {
        return Some(SHELL_ELECTRIC_BLUE);
    }
    if lower.contains("army men") {
        return Some(SHELL_ARMY_GREEN);
    }
    if lower.contains("rayman 2") {
        return Some(SHELL_VIBRANT_GREEN);
    }
    if lower.contains("turok 2") || lower.contains("rage wars") || lower.contains("road rash 64") {
        return Some(SHELL_MATTE_BLACK);
    }
    None
}
