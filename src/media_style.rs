use crate::sdl::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MediaShape {
    GameBoy,
    GameBoyColor,
    GameBoyAdvance,
    Nes,
    Snes,
    N64,
    Genesis,
    MasterSystem,
    GameGear,
    HuCard,
    NeoGeoPocket,
    WonderSwan,
    AtariCart,
    DsCard,
    JewelCase,
    DreamcastCase,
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

impl MediaShape {
    pub fn is_disc_based(self) -> bool {
        matches!(self, MediaShape::JewelCase | MediaShape::DreamcastCase)
    }

    pub fn flips_on_insert(self) -> bool {
        matches!(self, MediaShape::HuCard)
    }

    pub fn console_deck_kind(self) -> ConsoleDeckKind {
        match self {
            Self::GameBoyAdvance
            | Self::DsCard
            | Self::GameGear
            | Self::HuCard
            | Self::NeoGeoPocket
            | Self::WonderSwan
            | Self::UmdCase
            | Self::Pico8 => ConsoleDeckKind::HandheldFlush,
            Self::GameBoy | Self::GameBoyColor => ConsoleDeckKind::HandheldTall,
            Self::Snes
            | Self::N64
            | Self::Genesis
            | Self::AtariCart
            | Self::ArcadeMvs
            | Self::GenericCart => ConsoleDeckKind::HomeTopLoader,
            Self::Nes | Self::MasterSystem => ConsoleDeckKind::HomeFrontLoader,
            Self::JewelCase | Self::DreamcastCase => ConsoleDeckKind::OpticalDrive,
        }
    }

    pub fn relative_scale(self) -> f32 {
        match self {
            Self::Nes | Self::JewelCase | Self::DreamcastCase | Self::ArcadeMvs => 1.00,
            Self::Snes | Self::N64 | Self::AtariCart => 0.88,
            Self::Genesis | Self::MasterSystem => 0.86,
            Self::HuCard | Self::GenericCart => 0.84,
            Self::GameBoy | Self::GameBoyColor => 0.82,
            Self::GameGear => 0.80,
            Self::UmdCase | Self::Pico8 => 0.78,
            Self::NeoGeoPocket => 0.72,
            Self::GameBoyAdvance | Self::WonderSwan => 0.68,
            Self::DsCard => 0.62,
        }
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
        let mut style = base_style_for_shape(shape, &upper);
        if matches!(
            shape,
            MediaShape::GameBoy | MediaShape::GameBoyColor | MediaShape::GameBoyAdvance
        ) {
            if let Some(special) = iconic_handheld_shell(shape, game_title) {
                style.shell_color = special;
            }
        }
        style
    }
}

pub fn shape_from_tag(tag: &str) -> MediaShape {
    let upper = tag.trim().to_ascii_uppercase();
    match upper.as_str() {
        "GB" | "SGB" | "DMG" | "GAMBATTE" | "SAMEBOY" => MediaShape::GameBoy,
        "GBC" | "TGBDUAL" => MediaShape::GameBoyColor,
        "GBA" | "MGBA" | "ARMGBA" | "GPSP" | "VBA" | "VBAM" => MediaShape::GameBoyAdvance,
        "NES" | "FC" | "FDS" | "FCEUMM" | "NESTOPIA" => MediaShape::Nes,
        "SNES" | "SFC" | "SUPA" | "SNES9X" | "ARMSNES" | "BSNES" => MediaShape::Snes,
        "N64" | "ARMN64" | "MUPEN64" | "MUPEN64PLUS" | "PN64" | "PARALLEL" => MediaShape::N64,
        "MD" | "GEN" | "GENESIS" | "MEGADRIVE" | "SEGA32X" | "32X" | "PICODRIVE" => {
            MediaShape::Genesis
        }
        "SMS" | "SG1000" => MediaShape::MasterSystem,
        "GG" => MediaShape::GameGear,
        "PCE" | "TG16" => MediaShape::HuCard,
        "NGP" | "NGPC" | "PKM" | "POKEMINI" => MediaShape::NeoGeoPocket,
        "WS" | "WSC" | "LYNX" => MediaShape::WonderSwan,
        "A2600" | "A5200" | "A7800" | "COLECO" | "INTV" | "ATARI" | "VB" | "VBOY" => {
            MediaShape::AtariCart
        }
        "NDS" | "3DS" | "DRASTIC" | "MELONDS" => MediaShape::DsCard,
        "DC" | "FLYCAST" => MediaShape::DreamcastCase,
        "PS" | "PS1" | "PSX" | "PCSX" | "DUCKSTATION" | "SEGACD" | "PCECD" | "SAT" | "NEOCD"
        | "3DO" | "GC" | "PCFX" => MediaShape::JewelCase,
        "PSP" | "PPSSPP" => MediaShape::UmdCase,
        "FBA" | "FBNEO" | "FBN" | "MAME" | "NEOGEO" | "MVS" | "ARCADE" | "CPS1" | "CPS2"
        | "CPS3" => MediaShape::ArcadeMvs,
        "PICO" | "PICO8" | "P8" | "TIC80" => MediaShape::Pico8,
        _ => shape_from_tag_fallback(&upper),
    }
}

fn shape_from_tag_fallback(upper: &str) -> MediaShape {
    if upper.contains("GBA") {
        MediaShape::GameBoyAdvance
    } else if upper.contains("GBC") {
        MediaShape::GameBoyColor
    } else if upper.contains("SNES") || upper.contains("SFC") {
        MediaShape::Snes
    } else if upper.contains("N64") || upper.contains("MUPEN") {
        MediaShape::N64
    } else if upper.contains("PSX") || upper.contains("PS1") || upper.contains("PCSX") {
        MediaShape::JewelCase
    } else if upper.contains("NDS") {
        MediaShape::DsCard
    } else if upper.contains("PSP") {
        MediaShape::UmdCase
    } else if upper.contains("NES") {
        MediaShape::Nes
    } else {
        MediaShape::GenericCart
    }
}

fn base_style_for_shape(shape: MediaShape, tag: &str) -> MediaStyle {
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
        MediaShape::Snes => MediaStyle {
            shape,
            aspect_ratio: 1.56,
            shell_color: Color::rgb(162, 162, 170),
            accent_color: Color::rgb(108, 78, 176),
            backdrop_color: Color::rgb(25, 24, 34),
            slot_bezel_color: Color::rgb(38, 36, 48),
            band_text_color: Color::rgb(248, 246, 252),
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
        MediaShape::MasterSystem => MediaStyle {
            shape,
            aspect_ratio: 1.56,
            shell_color: Color::rgb(28, 30, 34),
            accent_color: Color::rgb(216, 48, 48),
            backdrop_color: Color::rgb(20, 22, 26),
            slot_bezel_color: Color::rgb(28, 30, 36),
            band_text_color: Color::rgb(248, 248, 250),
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
            shell_color: Color::rgb(236, 234, 226),
            accent_color: Color::rgb(228, 98, 42),
            backdrop_color: Color::rgb(31, 25, 22),
            slot_bezel_color: Color::rgb(44, 36, 32),
            band_text_color: Color::rgb(255, 250, 246),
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
        MediaShape::DsCard => MediaStyle {
            shape,
            aspect_ratio: 0.94,
            shell_color: Color::rgb(82, 85, 92),
            accent_color: Color::rgb(52, 152, 219),
            backdrop_color: Color::rgb(21, 26, 33),
            slot_bezel_color: Color::rgb(32, 37, 45),
            band_text_color: Color::rgb(245, 250, 255),
        },
        MediaShape::JewelCase => {
            let accent = if tag == "SAT" {
                Color::rgb(56, 128, 212)
            } else {
                Color::rgb(58, 124, 198)
            };
            MediaStyle {
                shape,
                aspect_ratio: 1.12,
                shell_color: Color::rgb(30, 33, 39),
                accent_color: accent,
                backdrop_color: Color::rgb(21, 25, 31),
                slot_bezel_color: Color::rgb(26, 28, 34),
                band_text_color: Color::rgb(245, 248, 252),
            }
        }
        MediaShape::DreamcastCase => MediaStyle {
            shape,
            aspect_ratio: 1.12,
            shell_color: Color::rgb(24, 26, 30),
            accent_color: Color::rgb(228, 108, 38),
            backdrop_color: Color::rgb(30, 24, 21),
            slot_bezel_color: Color::rgb(26, 28, 34),
            band_text_color: Color::rgb(245, 248, 252),
        },
        MediaShape::UmdCase => MediaStyle {
            shape,
            aspect_ratio: 1.02,
            shell_color: Color::rgb(240, 242, 246),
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

fn iconic_handheld_shell(shape: MediaShape, title: &str) -> Option<Color> {
    let lower = title.to_ascii_lowercase();
    if lower.contains("pokemon") || lower.contains("pokémon") {
        if lower.contains("firered") || lower.contains("fire red") {
            return Some(Color::rgb(218, 66, 36));
        }
        if lower.contains("leafgreen") || lower.contains("leaf green") {
            return Some(Color::rgb(68, 168, 72));
        }
        if lower.contains("emerald") {
            return Some(Color::rgb(32, 148, 86));
        }
        if lower.contains("ruby") {
            return Some(Color::rgb(174, 34, 48));
        }
        if lower.contains("sapphire") {
            return Some(Color::rgb(34, 78, 178));
        }
        if lower.contains("crystal") {
            return Some(Color::rgb(122, 196, 224));
        }
        if lower.contains("gold") {
            return Some(Color::rgb(204, 164, 58));
        }
        if lower.contains("silver") {
            return Some(Color::rgb(188, 194, 204));
        }
        if lower.contains("yellow") {
            return Some(Color::rgb(234, 196, 44));
        }
        if lower.contains("red") {
            return Some(Color::rgb(186, 42, 46));
        }
        if lower.contains("blue") {
            return Some(Color::rgb(42, 86, 182));
        }
    }
    if matches!(shape, MediaShape::GameBoy | MediaShape::GameBoyColor)
        && lower.contains("donkey kong land")
    {
        return Some(Color::rgb(228, 190, 44));
    }
    None
}
