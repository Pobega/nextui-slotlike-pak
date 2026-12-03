use crate::sdl::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MediaShape {
    GameBoy,
    GameBoyColor,
    GameBoyAdvance,
    Nes,
    Famicom,
    Snes,
    N64,
    Genesis,
    GameGear,
    HuCard,
    DsCard,
    JewelCase,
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
        matches!(self, MediaShape::JewelCase | MediaShape::UmdCase)
    }

    pub fn console_deck_kind(self) -> ConsoleDeckKind {
        match self {
            Self::GameBoyAdvance
            | Self::DsCard
            | Self::GameGear
            | Self::HuCard
            | Self::Pico8 => ConsoleDeckKind::HandheldFlush,
            Self::GameBoy | Self::GameBoyColor => ConsoleDeckKind::HandheldTall,
            Self::Snes
            | Self::Famicom
            | Self::N64
            | Self::Genesis
            | Self::ArcadeMvs
            | Self::GenericCart => ConsoleDeckKind::HomeTopLoader,
            Self::Nes => ConsoleDeckKind::HomeFrontLoader,
            Self::JewelCase | Self::UmdCase => ConsoleDeckKind::OpticalDrive,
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
    match tag {
        "GB" | "SGB" => MediaShape::GameBoy,
        "GBC" => MediaShape::GameBoyColor,
        "GBA" | "MGBA" => MediaShape::GameBoyAdvance,
        "NES" => MediaShape::Nes,
        "FC" | "FDS" => MediaShape::Famicom,
        "SNES" | "SFC" | "SUPA" => MediaShape::Snes,
        "N64" => MediaShape::N64,
        "MD" | "GEN" | "MEGADRIVE" | "SEGA32X" | "32X" => MediaShape::Genesis,
        "SMS" | "GG" => MediaShape::GameGear,
        "PCE" | "TG16" => MediaShape::HuCard,
        "NDS" | "3DS" => MediaShape::DsCard,
        "PS" | "PS1" | "PSX" | "DC" | "SEGACD" | "PCECD" | "SAT" | "NEOCD" | "3DO" | "GC" => {
            MediaShape::JewelCase
        }
        "PSP" => MediaShape::UmdCase,
        "FBA" | "FBNEO" | "FBN" | "MAME" | "NEOGEO" | "ARCADE" => MediaShape::ArcadeMvs,
        "PICO" | "PICO8" | "P8" => MediaShape::Pico8,
        _ => MediaShape::GenericCart,
    }
}

fn base_style_for_shape(shape: MediaShape, tag: &str) -> MediaStyle {
    match shape {
        MediaShape::GameBoy => MediaStyle {
            shape,
            aspect_ratio: 0.88,
            shell_color: Color::rgb(176, 173, 162),
            accent_color: Color::rgb(138, 43, 98),
            backdrop_color: Color::rgb(26, 28, 25),
            slot_bezel_color: Color::rgb(42, 43, 39),
            band_text_color: Color::rgb(245, 243, 238),
        },
        MediaShape::GameBoyColor => MediaStyle {
            shape,
            aspect_ratio: 0.88,
            shell_color: Color::rgb(64, 67, 74),
            accent_color: Color::rgb(0, 168, 150),
            backdrop_color: Color::rgb(21, 27, 34),
            slot_bezel_color: Color::rgb(31, 36, 44),
            band_text_color: Color::rgb(245, 247, 250),
        },
        MediaShape::GameBoyAdvance => MediaStyle {
            shape,
            aspect_ratio: 1.56,
            shell_color: Color::rgb(58, 63, 74),
            accent_color: Color::rgb(106, 98, 210),
            backdrop_color: Color::rgb(23, 24, 35),
            slot_bezel_color: Color::rgb(34, 36, 52),
            band_text_color: Color::rgb(245, 245, 250),
        },
        MediaShape::Nes => MediaStyle {
            shape,
            aspect_ratio: 0.86,
            shell_color: Color::rgb(156, 160, 166),
            accent_color: Color::rgb(208, 46, 46),
            backdrop_color: Color::rgb(29, 24, 26),
            slot_bezel_color: Color::rgb(39, 36, 38),
            band_text_color: Color::rgb(250, 246, 246),
        },
        MediaShape::Famicom => MediaStyle {
            shape,
            aspect_ratio: 1.38,
            shell_color: Color::rgb(198, 48, 48),
            accent_color: Color::rgb(214, 174, 72),
            backdrop_color: Color::rgb(34, 21, 22),
            slot_bezel_color: Color::rgb(48, 28, 30),
            band_text_color: Color::rgb(255, 250, 240),
        },
        MediaShape::Snes => MediaStyle {
            shape,
            aspect_ratio: 1.34,
            shell_color: Color::rgb(154, 158, 165),
            accent_color: Color::rgb(108, 78, 176),
            backdrop_color: Color::rgb(25, 24, 34),
            slot_bezel_color: Color::rgb(38, 36, 48),
            band_text_color: Color::rgb(248, 246, 252),
        },
        MediaShape::N64 => MediaStyle {
            shape,
            aspect_ratio: 1.36,
            shell_color: Color::rgb(96, 100, 108),
            accent_color: Color::rgb(220, 62, 54),
            backdrop_color: Color::rgb(24, 27, 30),
            slot_bezel_color: Color::rgb(34, 37, 41),
            band_text_color: Color::rgb(250, 248, 245),
        },
        MediaShape::Genesis => MediaStyle {
            shape,
            aspect_ratio: 1.38,
            shell_color: Color::rgb(38, 40, 46),
            accent_color: Color::rgb(210, 44, 52),
            backdrop_color: Color::rgb(21, 23, 28),
            slot_bezel_color: Color::rgb(28, 30, 36),
            band_text_color: Color::rgb(248, 248, 250),
        },
        MediaShape::GameGear => MediaStyle {
            shape,
            aspect_ratio: 1.06,
            shell_color: Color::rgb(44, 48, 56),
            accent_color: Color::rgb(42, 134, 214),
            backdrop_color: Color::rgb(20, 25, 34),
            slot_bezel_color: Color::rgb(30, 35, 46),
            band_text_color: Color::rgb(246, 250, 255),
        },
        MediaShape::HuCard => MediaStyle {
            shape,
            aspect_ratio: 0.68,
            shell_color: Color::rgb(232, 229, 220),
            accent_color: Color::rgb(228, 98, 42),
            backdrop_color: Color::rgb(31, 25, 22),
            slot_bezel_color: Color::rgb(44, 36, 32),
            band_text_color: Color::rgb(255, 250, 246),
        },
        MediaShape::DsCard => MediaStyle {
            shape,
            aspect_ratio: 0.96,
            shell_color: Color::rgb(54, 58, 65),
            accent_color: Color::rgb(52, 152, 219),
            backdrop_color: Color::rgb(21, 26, 33),
            slot_bezel_color: Color::rgb(32, 37, 45),
            band_text_color: Color::rgb(245, 250, 255),
        },
        MediaShape::JewelCase => {
            let accent = if tag == "DC" {
                Color::rgb(228, 108, 38)
            } else if tag == "SAT" {
                Color::rgb(56, 128, 212)
            } else {
                Color::rgb(58, 124, 198)
            };
            let backdrop = if tag == "DC" {
                Color::rgb(30, 24, 21)
            } else {
                Color::rgb(21, 25, 31)
            };
            MediaStyle {
                shape,
                aspect_ratio: 1.06,
                shell_color: Color::rgb(30, 33, 39),
                accent_color: accent,
                backdrop_color: backdrop,
                slot_bezel_color: Color::rgb(26, 28, 34),
                band_text_color: Color::rgb(245, 248, 252),
            }
        }
        MediaShape::UmdCase => MediaStyle {
            shape,
            aspect_ratio: 0.66,
            shell_color: Color::rgb(226, 230, 236),
            accent_color: Color::rgb(44, 118, 214),
            backdrop_color: Color::rgb(20, 24, 33),
            slot_bezel_color: Color::rgb(30, 35, 45),
            band_text_color: Color::rgb(248, 250, 255),
        },
        MediaShape::ArcadeMvs => MediaStyle {
            shape,
            aspect_ratio: 0.86,
            shell_color: Color::rgb(40, 42, 48),
            accent_color: Color::rgb(226, 166, 38),
            backdrop_color: Color::rgb(28, 24, 20),
            slot_bezel_color: Color::rgb(36, 32, 28),
            band_text_color: Color::rgb(24, 22, 18),
        },
        MediaShape::Pico8 => MediaStyle {
            shape,
            aspect_ratio: 0.90,
            shell_color: Color::rgb(234, 225, 206),
            accent_color: Color::rgb(255, 76, 118),
            backdrop_color: Color::rgb(29, 22, 30),
            slot_bezel_color: Color::rgb(42, 31, 43),
            band_text_color: Color::rgb(255, 248, 250),
        },
        MediaShape::GenericCart => MediaStyle {
            shape,
            aspect_ratio: 0.94,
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
