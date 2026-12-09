use crate::cart_renderer::{
    disc_well_layout, load_image_rgba, shift_color, PixelCanvas, DISC_OUTER_WIDTH_RATIO,
    FDS_FLOPPY_WIDTH_RATIO, UMD_SHELL_WIDTH_RATIO,
};
use crate::media_style::MediaShape;
use crate::sdl::Color;
use crate::svg_assets::{apply_tokens, color_hex, render_svg_to_rgba};
use crate::theme::{LayoutGeometry, LayoutMode, Theme};

const GB_DECK_TOP_Y: i32 = 4;
const GB_FRONT_LIP_Y_RATIO: f32 = 86.0 / 120.0;
const GBC_FRONT_LIP_Y_RATIO: f32 = 85.0 / 120.0;
const GG_DECK_TOP_Y: i32 = 8;
const GG_FRONT_LIP_Y_RATIO: f32 = 68.0 / 120.0;
const NGP_DECK_TOP_Y: i32 = 7;
const NGP_FRONT_LIP_Y_RATIO: f32 = 68.0 / 120.0;
const WS_DECK_TOP_Y: i32 = 7;
const VB_CART_TOP_Y_RATIO: f32 = 43.0 / 120.0;
const N64_CART_CLIP_Y_RATIO: f32 = 58.0 / 120.0;
const FDS_CART_CLIP_Y_RATIO: f32 = 53.0 / 120.0;
const GENESIS_CART_CLIP_Y_RATIO: f32 = 61.0 / 120.0;
const SEGA32X_CART_CLIP_Y_RATIO: f32 = 52.0 / 120.0;
const GBA_DECK_TOP_Y: i32 = 7;
const CART_TOP_PAD_RATIO: f32 = 4.0 / 220.0;
const DISC_LAUNCH_POP_SCALE: f32 = 1.08;
const CART_SLOT_SCALE: f32 = 1.04;
const CART_SLOT_CLEARANCE_PX: f32 = 10.0;
const OPTICAL_SLOT_SCALE: f32 = 1.08;
const OPTICAL_SLOT_CLEARANCE_PX: f32 = 12.0;
const DECK_SCREEN_MARGIN_PX: i32 = 16;
const MAX_HOME_CONSOLE_WIDTH_MULTIPLIER: f32 = 2.4;
const MIN_DECK_SHOULDER_PAIR_PX: i32 = 24;
const HANDHELD_FLUSH_SEATED_DEPTH: f32 = 0.85;
const HUCARD_DECK_TOP_Y: i32 = 6;
const PSP_UMD_DOOR_X_RATIO: f32 = 116.0 / 400.0;
const PSP_UMD_DOOR_W_RATIO: f32 = 168.0 / 400.0;
const PSP_UMD_DOOR_OPEN_TOP_Y_RATIO: f32 = 38.5 / 120.0;
const PSP_UMD_DOOR_CLOSED_TOP_Y_RATIO: f32 = 24.0 / 120.0;

const SNES_SHELL_GREY: Color = Color::rgb(206, 205, 210);
const SNES_CENTER_FACEPLATE: Color = Color::rgb(180, 178, 186);
const SNES_LAVENDER: Color = Color::rgb(134, 115, 184);
const SNES_DEEP_PURPLE: Color = Color::rgb(100, 78, 156);
const N64_CHARCOAL: Color = Color::rgb(54, 56, 63);
const N64_RECESS: Color = Color::rgb(36, 38, 44);
const N64_PORT_GREY: Color = Color::rgb(198, 200, 204);
const N64_BADGE_BLACK: Color = Color::rgb(18, 20, 24);
const NES_UPPER_GREY: Color = Color::rgb(214, 212, 206);
const NES_LOWER_GREY: Color = Color::rgb(138, 134, 136);
const NES_JET_BLACK: Color = Color::rgb(32, 34, 38);
const NES_POWER_RED: Color = Color::rgb(208, 42, 38);
const FDS_CRIMSON: Color = Color::rgb(178, 28, 34);
const FDS_BEZEL_BLACK: Color = Color::rgb(30, 32, 36);
const FDS_EJECT_YELLOW: Color = Color::rgb(252, 224, 64);
const GENESIS_BLACK: Color = Color::rgb(32, 34, 38);
const GENESIS_METALLIC_RING: Color = Color::rgb(152, 157, 168);
const GENESIS_GOLD: Color = Color::rgb(201, 164, 76);
const SEGA32X_BLACK: Color = Color::rgb(44, 46, 52);
const SEGA32X_SILVER: Color = Color::rgb(196, 200, 208);
const SEGA32X_GLOSS_BLACK: Color = Color::rgb(11, 12, 15);
const SMS_BLACK: Color = Color::rgb(34, 36, 42);
const SMS_CRIMSON: Color = Color::rgb(208, 36, 44);
const SMS_SILVER: Color = Color::rgb(206, 210, 216);
const ATARI_BLACK: Color = Color::rgb(30, 32, 36);
const ATARI_GOLD_TRIM: Color = Color::rgb(214, 122, 40);
const ATARI_WALNUT: Color = Color::rgb(123, 74, 38);
const ATARI_SILVER_TOGGLE: Color = Color::rgb(200, 204, 210);
const MSX_CHARCOAL: Color = Color::rgb(32, 34, 38);
const MSX_KEYCAP_ICE: Color = Color::rgb(210, 218, 222);
const MSX_FKEY_BLUE: Color = Color::rgb(112, 174, 232);
const MSX_SILVER_TRIM: Color = Color::rgb(204, 210, 218);
const MSX_HITBIT_RED: Color = Color::rgb(216, 48, 52);
const VB_CRIMSON_RED: Color = Color::rgb(210, 32, 30);
const VB_VISOR_BLACK: Color = Color::rgb(26, 28, 34);
const VB_DIAL_GREY: Color = Color::rgb(106, 110, 118);
const GB_PUTTY: Color = Color::rgb(200, 198, 188);
const GB_STICKER_PAPER: Color = Color::rgb(228, 224, 212);
const GBC_KIWI: Color = Color::rgb(130, 192, 46);
const GBC_SERIAL_STICKER: Color = Color::rgb(220, 226, 228);
const GBC_METAL_GLINT: Color = Color::rgb(198, 206, 210);
const GBA_INDIGO: Color = Color::rgb(83, 75, 158);
const GBA_TRIGGER_GREY: Color = Color::rgb(185, 186, 192);
const GBA_STICKER_CHARCOAL: Color = Color::rgb(46, 50, 58);
const DS_POLAR_WHITE: Color = Color::rgb(236, 238, 242);
const DS_TRIGGER_GREY: Color = Color::rgb(214, 213, 208);
const DS_RUBBER_FOOT: Color = Color::rgb(198, 200, 206);
const DS_PRINT_GREY: Color = Color::rgb(142, 146, 154);
const PS1_GREY: Color = Color::rgb(191, 190, 194);
const SATURN_CHARCOAL: Color = Color::rgb(36, 38, 44);
const SATURN_SILVER: Color = Color::rgb(206, 210, 218);
const SATURN_BUTTON_GREY: Color = Color::rgb(116, 120, 128);
const SATURN_GLOSS_BLACK: Color = Color::rgb(16, 18, 22);
const DC_ALABASTER: Color = Color::rgb(229, 228, 222);
const DC_ORANGE_LED: Color = Color::rgb(240, 100, 24);
const SEGACD_BLACK: Color = Color::rgb(36, 38, 44);
const SEGACD_GLOSS_BLACK: Color = Color::rgb(16, 18, 22);
const SEGACD_SILVER_TRIM: Color = Color::rgb(206, 210, 218);
const PSP_BLACK: Color = Color::rgb(27, 29, 34);
const PSP_TRIGGER_SMOKE: Color = Color::rgb(58, 62, 72);
const PSP_SILVER_TRIM: Color = Color::rgb(194, 198, 206);
const TG16_CHARCOAL: Color = Color::rgb(37, 39, 45);
const TG16_ORANGE: Color = Color::rgb(224, 100, 36);
const TG16_YELLOW: Color = Color::rgb(236, 198, 52);
const TG16_SILVER: Color = Color::rgb(176, 182, 192);
const GG_CHARCOAL: Color = Color::rgb(64, 70, 82);
const GG_POWER_ORANGE: Color = Color::rgb(228, 102, 46);
const GG_SERIAL_SILVER: Color = Color::rgb(214, 218, 224);
const NGPC_PLATINUM_BLUE: Color = Color::rgb(166, 178, 198);
const NGPC_STICKER_FOIL: Color = Color::rgb(212, 208, 196);
const NGPC_METAL_GLINT: Color = Color::rgb(206, 212, 220);
const WS_PEARL_BLUE: Color = Color::rgb(104, 146, 186);
const MVS_BLACK: Color = Color::rgb(28, 30, 34);
const MVS_GOLD: Color = Color::rgb(212, 174, 78);
const PICO_WARM_CREAM: Color = Color::rgb(223, 216, 200);
const PICO_CORAL: Color = Color::rgb(255, 0, 77);
const PICO_CYAN: Color = Color::rgb(41, 173, 255);
const PICO_MINT_LED: Color = Color::rgb(41, 232, 168);

const LED_RED: Color = Color::rgb(224, 46, 42);
const LED_GREEN: Color = Color::rgb(56, 216, 96);
const SLOT_CAVITY_DARK: Color = Color::rgb(15, 17, 21);

const SNES_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/snes_back.svg"),
    include_str!("../assets/svg/consoles/snes_front.svg"),
);
const N64_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/n64_back.svg"),
    include_str!("../assets/svg/consoles/n64_front.svg"),
);
const NES_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/nes_back.svg"),
    include_str!("../assets/svg/consoles/nes_front.svg"),
);
const GENESIS_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/genesis_back.svg"),
    include_str!("../assets/svg/consoles/genesis_front.svg"),
);
const SEGA32X_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/sega32x_back.svg"),
    include_str!("../assets/svg/consoles/sega32x_front.svg"),
);
const SMS_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/sms_back.svg"),
    include_str!("../assets/svg/consoles/sms_front.svg"),
);
const GB_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/gb_back.svg"),
    include_str!("../assets/svg/consoles/gb_front.svg"),
);
const GBC_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/gbc_back.svg"),
    include_str!("../assets/svg/consoles/gbc_front.svg"),
);
const GBA_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/gba_back.svg"),
    include_str!("../assets/svg/consoles/gba_front.svg"),
);
const NDS_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/nds_back.svg"),
    include_str!("../assets/svg/consoles/nds_front.svg"),
);
const PS1_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/ps1_back.svg"),
    include_str!("../assets/svg/consoles/ps1_front.svg"),
);
const SATURN_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/saturn_back.svg"),
    include_str!("../assets/svg/consoles/saturn_front.svg"),
);
const DREAMCAST_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/dreamcast_back.svg"),
    include_str!("../assets/svg/consoles/dreamcast_front.svg"),
);
const SEGACD_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/segacd_back.svg"),
    include_str!("../assets/svg/consoles/segacd_front.svg"),
);
const FDS_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/fds_back.svg"),
    include_str!("../assets/svg/consoles/fds_front.svg"),
);
const PSP_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/psp_back.svg"),
    include_str!("../assets/svg/consoles/psp_front.svg"),
);
const PSP_UMD_DOOR_SVG: &str = include_str!("../assets/svg/consoles/psp_umd_door.svg");
const HUCARD_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/hucard_back.svg"),
    include_str!("../assets/svg/consoles/hucard_front.svg"),
);
const GAMEGEAR_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/gamegear_back.svg"),
    include_str!("../assets/svg/consoles/gamegear_front.svg"),
);
const NGP_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/ngp_back.svg"),
    include_str!("../assets/svg/consoles/ngp_front.svg"),
);
const WONDERSWAN_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/wonderswan_back.svg"),
    include_str!("../assets/svg/consoles/wonderswan_front.svg"),
);
const PICO8_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/pico8_back.svg"),
    include_str!("../assets/svg/consoles/pico8_front.svg"),
);
const VIRTUALBOY_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/virtualboy_back.svg"),
    include_str!("../assets/svg/consoles/virtualboy_front.svg"),
);
const ATARI2600_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/atari2600_back.svg"),
    include_str!("../assets/svg/consoles/atari2600_front.svg"),
);
const MSX_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/msx_back.svg"),
    include_str!("../assets/svg/consoles/msx_front.svg"),
);
const MVS_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/mvs_back.svg"),
    include_str!("../assets/svg/consoles/mvs_front.svg"),
);
const CLASSIC_TOP_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/classic_top_back.svg"),
    include_str!("../assets/svg/consoles/classic_top_front.svg"),
);

struct SystemSpec {
    body: Color,
    trim: Color,
    detail: Color,
    accent: Color,
    accent2: Color,
    led: Color,
    svgs: (&'static str, &'static str),
}

fn system_spec(shape: MediaShape, theme: &Theme) -> SystemSpec {
    match shape {
        MediaShape::Snes => SystemSpec {
            body: SNES_SHELL_GREY,
            trim: SNES_CENTER_FACEPLATE,
            detail: shift_color(SNES_CENTER_FACEPLATE, -34),
            accent: SNES_LAVENDER,
            accent2: SNES_DEEP_PURPLE,
            led: LED_RED,
            svgs: SNES_SVG,
        },
        MediaShape::N64 => SystemSpec {
            body: N64_CHARCOAL,
            trim: N64_RECESS,
            detail: shift_color(N64_CHARCOAL, 28),
            accent: N64_PORT_GREY,
            accent2: N64_BADGE_BLACK,
            led: LED_RED,
            svgs: N64_SVG,
        },
        MediaShape::Nes => SystemSpec {
            body: NES_UPPER_GREY,
            trim: NES_LOWER_GREY,
            detail: shift_color(NES_LOWER_GREY, -30),
            accent: NES_JET_BLACK,
            accent2: NES_POWER_RED,
            led: LED_RED,
            svgs: NES_SVG,
        },
        MediaShape::Genesis => SystemSpec {
            body: GENESIS_BLACK,
            trim: shift_color(GENESIS_BLACK, 12),
            detail: GENESIS_METALLIC_RING,
            accent: GENESIS_METALLIC_RING,
            accent2: GENESIS_GOLD,
            led: LED_RED,
            svgs: GENESIS_SVG,
        },
        MediaShape::Sega32X => SystemSpec {
            body: SEGA32X_BLACK,
            trim: shift_color(SEGA32X_BLACK, 12),
            detail: SEGA32X_SILVER,
            accent: GENESIS_METALLIC_RING,
            accent2: SEGA32X_GLOSS_BLACK,
            led: LED_RED,
            svgs: SEGA32X_SVG,
        },
        MediaShape::MasterSystem => SystemSpec {
            body: SMS_BLACK,
            trim: shift_color(SMS_BLACK, 12),
            detail: SMS_SILVER,
            accent: SMS_CRIMSON,
            accent2: shift_color(SMS_CRIMSON, -24),
            led: LED_GREEN,
            svgs: SMS_SVG,
        },
        MediaShape::GameBoy => SystemSpec {
            body: GB_PUTTY,
            trim: shift_color(GB_PUTTY, -16),
            detail: shift_color(GB_PUTTY, -44),
            accent: GB_STICKER_PAPER,
            accent2: shift_color(GB_PUTTY, -28),
            led: LED_RED,
            svgs: GB_SVG,
        },
        MediaShape::GameBoyColor => SystemSpec {
            body: GBC_KIWI,
            trim: shift_color(GBC_KIWI, -28),
            detail: shift_color(GBC_KIWI, -60),
            accent: GBC_SERIAL_STICKER,
            accent2: GBC_METAL_GLINT,
            led: LED_RED,
            svgs: GBC_SVG,
        },
        MediaShape::GameBoyAdvance => SystemSpec {
            body: GBA_INDIGO,
            trim: shift_color(GBA_INDIGO, -24),
            detail: shift_color(GBA_INDIGO, -52),
            accent: GBA_TRIGGER_GREY,
            accent2: GBA_STICKER_CHARCOAL,
            led: LED_GREEN,
            svgs: GBA_SVG,
        },
        MediaShape::DsCard => SystemSpec {
            body: DS_POLAR_WHITE,
            trim: DS_RUBBER_FOOT,
            detail: DS_PRINT_GREY,
            accent: DS_TRIGGER_GREY,
            accent2: shift_color(DS_POLAR_WHITE, -10),
            led: LED_GREEN,
            svgs: NDS_SVG,
        },
        MediaShape::JewelCase => SystemSpec {
            body: PS1_GREY,
            trim: shift_color(PS1_GREY, -16),
            detail: shift_color(PS1_GREY, -62),
            accent: shift_color(PS1_GREY, -26),
            accent2: shift_color(PS1_GREY, 12),
            led: LED_GREEN,
            svgs: PS1_SVG,
        },
        MediaShape::SaturnLongbox => SystemSpec {
            body: SATURN_CHARCOAL,
            trim: shift_color(SATURN_CHARCOAL, 14),
            detail: SATURN_SILVER,
            accent: SATURN_BUTTON_GREY,
            accent2: SATURN_GLOSS_BLACK,
            led: LED_GREEN,
            svgs: SATURN_SVG,
        },
        MediaShape::DreamcastCase => SystemSpec {
            body: DC_ALABASTER,
            trim: shift_color(DC_ALABASTER, -14),
            detail: shift_color(DC_ALABASTER, -68),
            accent: DC_ORANGE_LED,
            accent2: shift_color(DC_ALABASTER, -22),
            led: DC_ORANGE_LED,
            svgs: DREAMCAST_SVG,
        },
        MediaShape::SegaCdCase => SystemSpec {
            body: SEGACD_BLACK,
            trim: shift_color(SEGACD_BLACK, 12),
            detail: SEGACD_SILVER_TRIM,
            accent: LED_RED,
            accent2: SEGACD_GLOSS_BLACK,
            led: LED_GREEN,
            svgs: SEGACD_SVG,
        },
        MediaShape::FamicomDisk => SystemSpec {
            body: FDS_CRIMSON,
            trim: FDS_BEZEL_BLACK,
            detail: shift_color(FDS_EJECT_YELLOW, -32),
            accent: FDS_EJECT_YELLOW,
            accent2: shift_color(FDS_EJECT_YELLOW, 12),
            led: LED_RED,
            svgs: FDS_SVG,
        },
        MediaShape::UmdCase => SystemSpec {
            body: PSP_BLACK,
            trim: shift_color(PSP_BLACK, 14),
            detail: PSP_SILVER_TRIM,
            accent: PSP_TRIGGER_SMOKE,
            accent2: PSP_SILVER_TRIM,
            led: LED_GREEN,
            svgs: PSP_SVG,
        },
        MediaShape::HuCard => SystemSpec {
            body: TG16_CHARCOAL,
            trim: shift_color(TG16_CHARCOAL, -10),
            detail: TG16_SILVER,
            accent: TG16_ORANGE,
            accent2: TG16_YELLOW,
            led: LED_GREEN,
            svgs: HUCARD_SVG,
        },
        MediaShape::GameGear => SystemSpec {
            body: GG_CHARCOAL,
            trim: shift_color(GG_CHARCOAL, -20),
            detail: shift_color(GG_CHARCOAL, -42),
            accent: GG_POWER_ORANGE,
            accent2: GG_SERIAL_SILVER,
            led: LED_RED,
            svgs: GAMEGEAR_SVG,
        },
        MediaShape::NeoGeoPocket => SystemSpec {
            body: NGPC_PLATINUM_BLUE,
            trim: shift_color(NGPC_PLATINUM_BLUE, -22),
            detail: shift_color(NGPC_PLATINUM_BLUE, -68),
            accent: NGPC_STICKER_FOIL,
            accent2: NGPC_METAL_GLINT,
            led: LED_RED,
            svgs: NGP_SVG,
        },
        MediaShape::WonderSwan => SystemSpec {
            body: WS_PEARL_BLUE,
            trim: shift_color(WS_PEARL_BLUE, -24),
            detail: shift_color(WS_PEARL_BLUE, -68),
            accent: shift_color(WS_PEARL_BLUE, 18),
            accent2: shift_color(WS_PEARL_BLUE, -14),
            led: LED_RED,
            svgs: WONDERSWAN_SVG,
        },
        MediaShape::VirtualBoy => SystemSpec {
            body: VB_CRIMSON_RED,
            trim: shift_color(VB_CRIMSON_RED, -28),
            detail: VB_VISOR_BLACK,
            accent: shift_color(VB_DIAL_GREY, -28),
            accent2: VB_DIAL_GREY,
            led: LED_RED,
            svgs: VIRTUALBOY_SVG,
        },
        MediaShape::Pico8 => SystemSpec {
            body: PICO_WARM_CREAM,
            trim: shift_color(PICO_WARM_CREAM, -18),
            detail: shift_color(PICO_WARM_CREAM, -48),
            accent: PICO_CORAL,
            accent2: PICO_CYAN,
            led: PICO_MINT_LED,
            svgs: PICO8_SVG,
        },
        MediaShape::AtariCart => SystemSpec {
            body: ATARI_BLACK,
            trim: ATARI_WALNUT,
            detail: ATARI_SILVER_TOGGLE,
            accent: ATARI_GOLD_TRIM,
            accent2: shift_color(ATARI_WALNUT, -22),
            led: LED_RED,
            svgs: ATARI2600_SVG,
        },
        MediaShape::MsxCart => SystemSpec {
            body: MSX_CHARCOAL,
            trim: MSX_KEYCAP_ICE,
            detail: MSX_SILVER_TRIM,
            accent: MSX_FKEY_BLUE,
            accent2: MSX_HITBIT_RED,
            led: LED_GREEN,
            svgs: MSX_SVG,
        },
        MediaShape::ArcadeMvs => SystemSpec {
            body: MVS_BLACK,
            trim: shift_color(MVS_BLACK, 10),
            detail: MVS_GOLD,
            accent: MVS_GOLD,
            accent2: shift_color(MVS_BLACK, 26),
            led: LED_RED,
            svgs: MVS_SVG,
        },
        MediaShape::GenericCart => SystemSpec {
            body: theme.console_body,
            trim: shift_color(theme.console_body, -14),
            detail: shift_color(theme.console_body, 28),
            accent: theme.console_outline,
            accent2: shift_color(theme.console_body, 20),
            led: theme.led_color,
            svgs: CLASSIC_TOP_SVG,
        },
    }
}

fn color_luma(c: Color) -> u16 {
    (c.r as u16 * 3 + c.g as u16 * 6 + c.b as u16) / 10
}

fn resolve_shell_outline(shell: Color, theme: &Theme) -> Color {
    let luma = color_luma(shell);
    if !theme.is_light && luma < 70 {
        shift_color(shell, 36)
    } else if luma < 70 {
        Color::rgb(12, 13, 16)
    } else {
        shift_color(shell, -46)
    }
}

fn deck_may_overflow_screen_width(shape: MediaShape) -> bool {
    !matches!(
        shape,
        MediaShape::GameBoy
            | MediaShape::GameBoyColor
            | MediaShape::GameBoyAdvance
            | MediaShape::GameGear
            | MediaShape::NeoGeoPocket
            | MediaShape::WonderSwan
            | MediaShape::DsCard
            | MediaShape::UmdCase
            | MediaShape::VirtualBoy
    )
}

fn slot_fill_ratio(shape: MediaShape) -> f32 {
    match shape {
        MediaShape::Genesis => 0.33,
        MediaShape::Sega32X => 0.55,
        MediaShape::MasterSystem => 0.28,
        MediaShape::MsxCart => 0.24,
        MediaShape::ArcadeMvs => 0.55,
        MediaShape::Snes => 0.66,
        MediaShape::Nes => 0.76,
        MediaShape::WonderSwan => 0.54,
        MediaShape::N64 => 0.48,
        MediaShape::GameBoyColor => 0.72,
        MediaShape::GameBoyAdvance => 0.50,
        MediaShape::NeoGeoPocket => 0.44,
        MediaShape::GameBoy => 0.62,
        MediaShape::GameGear => 0.36,
        MediaShape::GenericCart => 0.62,
        MediaShape::Pico8 => 0.48,
        MediaShape::DsCard => 0.32,
        MediaShape::VirtualBoy => 0.34,
        MediaShape::JewelCase => 0.44,
        MediaShape::DreamcastCase => 0.58,
        MediaShape::SaturnLongbox => 0.48,
        MediaShape::SegaCdCase => 0.44,
        MediaShape::AtariCart => 0.25,
        MediaShape::FamicomDisk => 0.50,
        MediaShape::UmdCase => 0.32,
        MediaShape::HuCard => 0.15,
    }
}

pub fn inserted_media_width(g: &LayoutGeometry, theme: &Theme, shape: MediaShape) -> f32 {
    let draw_h = (g.hero_h as f32) * theme.cart_scale_boost * shape.relative_scale();
    if shape.is_disc_based() {
        let style = shape.base_style();
        let layout = disc_well_layout(&style);
        let sprite_size = draw_h * layout.disc_size_norm * DISC_LAUNCH_POP_SCALE;
        let width_ratio = match shape {
            MediaShape::FamicomDisk => FDS_FLOPPY_WIDTH_RATIO,
            MediaShape::UmdCase => UMD_SHELL_WIDTH_RATIO,
            _ => DISC_OUTER_WIDTH_RATIO,
        };
        sprite_size * width_ratio
    } else {
        draw_h * shape.aspect_ratio()
    }
}

pub fn deck_and_slot_bounds(
    g: &LayoutGeometry,
    theme: &Theme,
    shape: MediaShape,
) -> (i32, i32, i32, i32) {
    let media_w = inserted_media_width(g, theme, shape);
    let raw_slot_w = if shape.is_disc_based() {
        (media_w * OPTICAL_SLOT_SCALE + OPTICAL_SLOT_CLEARANCE_PX).round() as i32
    } else {
        (media_w * CART_SLOT_SCALE + CART_SLOT_CLEARANCE_PX).round() as i32
    };
    let max_slot_container_w = (g.width - DECK_SCREEN_MARGIN_PX).max(120);
    let slot_w = raw_slot_w.min(max_slot_container_w - MIN_DECK_SHOULDER_PAIR_PX);
    let max_deck_w = if deck_may_overflow_screen_width(shape) {
        ((g.width as f32) * MAX_HOME_CONSOLE_WIDTH_MULTIPLIER).round() as i32
    } else {
        max_slot_container_w
    };
    let desired_deck_w = (slot_w as f32 / slot_fill_ratio(shape)).round() as i32;
    let deck_w = desired_deck_w.clamp(slot_w + MIN_DECK_SHOULDER_PAIR_PX, max_deck_w);
    let deck_x = (g.width - deck_w) / 2;
    let slot_x = (g.width - slot_w) / 2;
    (deck_x, deck_w, slot_x, slot_w)
}

pub fn seated_cart_bottom_y(g: &LayoutGeometry, shape: MediaShape, draw_h: f32) -> f32 {
    match shape {
        MediaShape::GameBoy | MediaShape::GameBoyColor => {
            (g.console_y + GB_DECK_TOP_Y) as f32 + draw_h * (1.0 - CART_TOP_PAD_RATIO)
        }
        MediaShape::GameBoyAdvance => {
            (g.console_y + GBA_DECK_TOP_Y) as f32 + draw_h * (1.0 - CART_TOP_PAD_RATIO)
        }
        MediaShape::VirtualBoy => {
            g.console_y as f32
                + (g.console_h as f32) * VB_CART_TOP_Y_RATIO
                + draw_h * (1.0 - CART_TOP_PAD_RATIO)
        }
        MediaShape::GameGear => {
            (g.console_y + GG_DECK_TOP_Y) as f32 + draw_h * (1.0 - CART_TOP_PAD_RATIO)
        }
        MediaShape::NeoGeoPocket => {
            (g.console_y + NGP_DECK_TOP_Y) as f32 + draw_h * (1.0 - CART_TOP_PAD_RATIO)
        }
        MediaShape::WonderSwan => {
            (g.console_y + WS_DECK_TOP_Y) as f32 + draw_h * (1.0 - CART_TOP_PAD_RATIO)
        }
        MediaShape::HuCard => {
            (g.console_y + HUCARD_DECK_TOP_Y) as f32 + draw_h * (1.0 - CART_TOP_PAD_RATIO)
        }
        MediaShape::DsCard => g.console_slot_y as f32 + HANDHELD_FLUSH_SEATED_DEPTH * draw_h,
        _ => g.console_slot_y as f32 + shape.cart_insert_depth_ratio() * draw_h,
    }
}

pub fn cart_slot_clip_y(g: &LayoutGeometry, shape: MediaShape) -> i32 {
    match shape {
        MediaShape::GameBoy => {
            g.console_y + ((g.console_h as f32) * GB_FRONT_LIP_Y_RATIO).round() as i32 + 4
        }
        MediaShape::GameBoyColor => {
            g.console_y + ((g.console_h as f32) * GBC_FRONT_LIP_Y_RATIO).round() as i32 + 4
        }
        MediaShape::GameGear => {
            g.console_y + ((g.console_h as f32) * GG_FRONT_LIP_Y_RATIO).round() as i32 + 4
        }
        MediaShape::NeoGeoPocket => {
            g.console_y + ((g.console_h as f32) * NGP_FRONT_LIP_Y_RATIO).round() as i32 + 4
        }
        MediaShape::WonderSwan => g.height - 1,
        MediaShape::VirtualBoy => g.console_slot_y + 7,
        MediaShape::N64 => {
            g.console_y + ((g.console_h as f32) * N64_CART_CLIP_Y_RATIO).round() as i32
        }
        MediaShape::FamicomDisk => {
            g.console_y + ((g.console_h as f32) * FDS_CART_CLIP_Y_RATIO).round() as i32
        }
        MediaShape::Genesis => {
            g.console_y + ((g.console_h as f32) * GENESIS_CART_CLIP_Y_RATIO).round() as i32
        }
        MediaShape::Sega32X => {
            g.console_y + ((g.console_h as f32) * SEGA32X_CART_CLIP_Y_RATIO).round() as i32
        }
        MediaShape::HuCard => g.height - 1,
        _ => g.console_slot_y + 4,
    }
}

pub fn render_console_back_for_shape(
    width: i32,
    height: i32,
    theme: &Theme,
    shape: MediaShape,
) -> PixelCanvas {
    render_console_layer(width, height, theme, shape, false, false)
}

pub fn render_console_front_for_shape(
    width: i32,
    height: i32,
    theme: &Theme,
    shape: MediaShape,
    led_active: bool,
) -> PixelCanvas {
    render_console_layer(width, height, theme, shape, true, led_active)
}

pub fn psp_umd_door_rect(
    g: &LayoutGeometry,
    theme: &Theme,
    close_progress: f32,
) -> (i32, i32, i32, i32) {
    let (deck_x, deck_w, _, _) = deck_and_slot_bounds(g, theme, MediaShape::UmdCase);
    let p = close_progress.clamp(0.0, 1.0);
    let top_y_ratio = PSP_UMD_DOOR_OPEN_TOP_Y_RATIO
        + (PSP_UMD_DOOR_CLOSED_TOP_Y_RATIO - PSP_UMD_DOOR_OPEN_TOP_Y_RATIO) * p;
    let door_x = deck_x + ((deck_w as f32) * PSP_UMD_DOOR_X_RATIO).round() as i32;
    let door_w = ((deck_w as f32) * PSP_UMD_DOOR_W_RATIO).round() as i32;
    let door_y = g.console_y + ((g.console_h as f32) * top_y_ratio).round() as i32;
    let door_h = (g.console_y + g.console_h) - door_y;
    (door_x, door_y, door_w.max(1), door_h.max(1))
}

pub fn render_psp_umd_door(width: i32, height: i32, theme: &Theme) -> PixelCanvas {
    if theme.console_front_path().is_some() {
        return PixelCanvas::new(1, 1);
    }
    let g = LayoutGeometry::new(width, height, theme.layout);
    let (_, _, door_w, door_h) = psp_umd_door_rect(&g, theme, 1.0);
    let mut canvas = PixelCanvas::new(door_w, door_h);
    if let Some(rgba) = render_templated_console_svg(
        PSP_UMD_DOOR_SVG,
        door_w as u32,
        door_h as u32,
        theme,
        MediaShape::UmdCase,
        false,
    ) {
        let door_canvas = PixelCanvas {
            width: door_w,
            height: door_h,
            data: rgba,
        };
        canvas.blit_canvas(&door_canvas, 0, 0);
    }
    canvas
}

fn render_console_layer(
    width: i32,
    height: i32,
    theme: &Theme,
    shape: MediaShape,
    is_front: bool,
    led_active: bool,
) -> PixelCanvas {
    let g = LayoutGeometry::new(width, height, theme.layout);
    let mut canvas = PixelCanvas::new(g.width, g.console_h);

    let override_path = if is_front {
        theme.console_front_path()
    } else {
        theme.console_back_path()
    };
    if let Some(path) = override_path {
        if let Some((rgba, sw, sh)) = load_image_rgba(&path) {
            canvas.blit_stretch(&rgba, sw, sh, 0, 0, g.width, g.console_h);
            return canvas;
        }
    }

    let (cx, cw, _, _) = deck_and_slot_bounds(&g, theme, shape);
    let ch = g.console_h.max(1);
    let cw_pos = cw.max(1);

    let spec = system_spec(shape, theme);
    let template = if is_front { spec.svgs.1 } else { spec.svgs.0 };

    if let Some(rgba) =
        render_templated_console_svg(template, cw_pos as u32, ch as u32, theme, shape, led_active)
    {
        let deck_canvas = PixelCanvas {
            width: cw_pos,
            height: ch,
            data: rgba,
        };
        canvas.blit_canvas(&deck_canvas, cx, 0);
    }

    canvas
}

fn render_templated_console_svg(
    template: &str,
    width: u32,
    height: u32,
    theme: &Theme,
    shape: MediaShape,
    led_active: bool,
) -> Option<Vec<u8>> {
    let spec = system_spec(shape, theme);
    let is_ink = theme.layout == LayoutMode::EditorialInk;
    let hw_led = if is_ink { theme.led_color } else { spec.led };

    let (body_col, body_hi, body_lo, trim, detail, accent, accent2, slot, outline, outline_w) =
        if is_ink {
            (
                theme.console_body,
                theme.console_body,
                theme.console_body,
                theme.console_body,
                theme.console_outline,
                theme.console_body,
                theme.console_body,
                theme.console_slot,
                theme.console_outline,
                "2.2",
            )
        } else {
            (
                spec.body,
                shift_color(spec.body, 14),
                shift_color(spec.body, -14),
                spec.trim,
                spec.detail,
                spec.accent,
                spec.accent2,
                SLOT_CAVITY_DARK,
                resolve_shell_outline(spec.body, theme),
                "1.5",
            )
        };

    let led_col = if led_active {
        hw_led
    } else if is_ink {
        shift_color(theme.console_body, -28)
    } else {
        hw_led.lerp(outline, 0.72)
    };
    let led_glow_a = if led_active { "0.420" } else { "0.000" };

    let body_hex = color_hex(body_col);
    let body_hi_hex = color_hex(body_hi);
    let body_lo_hex = color_hex(body_lo);
    let trim_hex = color_hex(trim);
    let detail_hex = color_hex(detail);
    let accent_hex = color_hex(accent);
    let accent2_hex = color_hex(accent2);
    let slot_hex = color_hex(slot);
    let outline_hex = color_hex(outline);
    let led_hex = color_hex(led_col);
    let led_glow_hex = color_hex(hw_led);

    let svg = apply_tokens(
        template,
        &[
            ("BODY", &body_hex),
            ("BODY_HI", &body_hi_hex),
            ("BODY_LO", &body_lo_hex),
            ("TRIM", &trim_hex),
            ("DETAIL", &detail_hex),
            ("ACCENT", &accent_hex),
            ("ACCENT2", &accent2_hex),
            ("SLOT", &slot_hex),
            ("OUTLINE", &outline_hex),
            ("OUTLINE_W", outline_w),
            ("LED", &led_hex),
            ("LED_GLOW", &led_glow_hex),
            ("LED_GLOW_A", led_glow_a),
        ],
    );

    render_svg_to_rgba(&svg, width, height, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppearanceMode;
    use crate::theme::ThemeRegistry;

    const ALL_SHAPES: [MediaShape; 26] = [
        MediaShape::GameBoy,
        MediaShape::GameBoyColor,
        MediaShape::GameBoyAdvance,
        MediaShape::Nes,
        MediaShape::Snes,
        MediaShape::N64,
        MediaShape::Genesis,
        MediaShape::Sega32X,
        MediaShape::MasterSystem,
        MediaShape::GameGear,
        MediaShape::HuCard,
        MediaShape::NeoGeoPocket,
        MediaShape::WonderSwan,
        MediaShape::AtariCart,
        MediaShape::MsxCart,
        MediaShape::VirtualBoy,
        MediaShape::DsCard,
        MediaShape::JewelCase,
        MediaShape::SaturnLongbox,
        MediaShape::DreamcastCase,
        MediaShape::SegaCdCase,
        MediaShape::FamicomDisk,
        MediaShape::UmdCase,
        MediaShape::ArcadeMvs,
        MediaShape::Pico8,
        MediaShape::GenericCart,
    ];

    fn assert_exhaustive(shape: MediaShape) {
        match shape {
            MediaShape::GameBoy
            | MediaShape::GameBoyColor
            | MediaShape::GameBoyAdvance
            | MediaShape::Nes
            | MediaShape::Snes
            | MediaShape::N64
            | MediaShape::Genesis
            | MediaShape::Sega32X
            | MediaShape::MasterSystem
            | MediaShape::GameGear
            | MediaShape::HuCard
            | MediaShape::NeoGeoPocket
            | MediaShape::WonderSwan
            | MediaShape::AtariCart
            | MediaShape::MsxCart
            | MediaShape::VirtualBoy
            | MediaShape::DsCard
            | MediaShape::JewelCase
            | MediaShape::SaturnLongbox
            | MediaShape::DreamcastCase
            | MediaShape::SegaCdCase
            | MediaShape::FamicomDisk
            | MediaShape::UmdCase
            | MediaShape::ArcadeMvs
            | MediaShape::Pico8
            | MediaShape::GenericCart => {}
        }
    }

    #[test]
    fn deck_and_slot_bounds_fit_all_shapes_across_resolutions() {
        let registry = ThemeRegistry::builtin_only();
        let theme = registry
            .get(registry.find_index("single-zen"))
            .resolved_for_appearance(AppearanceMode::Light);

        for (width, height) in [(640, 480), (720, 720), (1024, 768), (1280, 720)] {
            let g = LayoutGeometry::new(width, height, theme.layout);
            for shape in ALL_SHAPES {
                assert_exhaustive(shape);
                let media_w = inserted_media_width(&g, &theme, shape);
                let (deck_x, deck_w, slot_x, slot_w) = deck_and_slot_bounds(&g, &theme, shape);
                let max_slot_w = (media_w * 1.25 + 20.0).round() as i32;

                assert!(
                    slot_w > media_w.round() as i32,
                    "{shape:?} at {width}x{height}: slot_w={slot_w} must exceed media_w={media_w:.1}"
                );
                assert!(
                    slot_w <= max_slot_w,
                    "{shape:?} at {width}x{height}: slot_w={slot_w} exceeds max={max_slot_w} (media_w={media_w:.1})"
                );
                assert!(
                    deck_w >= slot_w + 20,
                    "{shape:?} at {width}x{height}: deck_w={deck_w} too tight for slot_w={slot_w}"
                );
                assert!(
                    slot_x >= 4 && slot_x + slot_w <= width - 4,
                    "{shape:?} at {width}x{height}: slot [{slot_x}..{}] out of screen bounds",
                    slot_x + slot_w
                );
                if deck_may_overflow_screen_width(shape) {
                    let max_home_w =
                        ((width as f32) * MAX_HOME_CONSOLE_WIDTH_MULTIPLIER).round() as i32;
                    assert!(
                        deck_w <= max_home_w,
                        "{shape:?} at {width}x{height}: deck_w={deck_w} exceeds max={max_home_w}"
                    );
                    assert!(
                        (deck_x + (deck_x + deck_w) - width).abs() <= 1,
                        "{shape:?} at {width}x{height}: deck [{deck_x}..{}] must stay centered",
                        deck_x + deck_w
                    );
                } else {
                    assert!(
                        deck_x >= 4 && deck_x + deck_w <= width - 4,
                        "{shape:?} at {width}x{height}: deck [{deck_x}..{}] out of screen bounds",
                        deck_x + deck_w
                    );
                }
                assert!(
                    slot_x >= deck_x + 10 && slot_x + slot_w <= deck_x + deck_w - 10,
                    "{shape:?} at {width}x{height}: slot [{slot_x}..{}] out of deck [{deck_x}..{}]",
                    slot_x + slot_w,
                    deck_x + deck_w
                );
            }
        }
    }

    #[test]
    fn front_console_layers_stay_transparent_above_slot_line() {
        let registry = ThemeRegistry::builtin_only();
        let theme = registry
            .get(registry.find_index("single-zen"))
            .resolved_for_appearance(AppearanceMode::Dark);
        let g = LayoutGeometry::new(720, 480, theme.layout);
        let slot_local_y = (g.console_slot_y - g.console_y).max(1) as usize;

        for shape in ALL_SHAPES {
            let front = render_console_front_for_shape(720, 480, &theme, shape, true);
            let upper_bytes = slot_local_y * front.width as usize * 4;
            let (upper_px, _) = front.data[..upper_bytes].as_chunks::<4>();
            assert!(
                upper_px.iter().all(|px| px[3] == 0),
                "{shape:?} front SVG drew non-transparent pixels above slot_y={slot_local_y}"
            );
            let clip_y = cart_slot_clip_y(&g, shape);
            assert!(clip_y > g.console_y && clip_y < g.height);
            if matches!(
                shape,
                MediaShape::N64
                    | MediaShape::FamicomDisk
                    | MediaShape::Genesis
                    | MediaShape::Sega32X
            ) {
                let (_, _, slot_x, slot_w) = deck_and_slot_bounds(&g, &theme, shape);
                let clip_local_y = (clip_y - g.console_y) as usize;
                let row_start = clip_local_y * front.width as usize * 4;
                let (row_px, _) = front.data[row_start..].as_chunks::<4>();
                assert!(
                    row_px[slot_x as usize..(slot_x + slot_w) as usize]
                        .iter()
                        .all(|px| px[3] > 200),
                    "{shape:?} front SVG must mask clipped cartridge bottom across slot_x={slot_x}..{}",
                    slot_x + slot_w
                );
            } else {
                let clear_local_y = (clip_y - 8 - g.console_y).max(1) as usize;
                let clear_bytes = clear_local_y * front.width as usize * 4;
                let (clear_px, _) = front.data[..clear_bytes].as_chunks::<4>();
                assert!(
                    clear_px.iter().all(|px| px[3] == 0),
                    "{shape:?} front SVG drew non-transparent pixels above clip clear_y={clear_local_y}"
                );
            }
        }
    }

    #[test]
    fn psp_umd_door_closes_over_umd_bay_and_renders() {
        let registry = ThemeRegistry::builtin_only();
        for theme_id in ["single-zen", "editorial-ink"] {
            let theme = registry
                .get(registry.find_index(theme_id))
                .resolved_for_appearance(AppearanceMode::Light);
            let g = LayoutGeometry::new(640, 480, theme.layout);
            let (ox, oy, ow, oh) = psp_umd_door_rect(&g, &theme, 0.0);
            let (cx, cy, cw, ch) = psp_umd_door_rect(&g, &theme, 1.0);
            assert_eq!(ox, cx);
            assert_eq!(ow, cw);
            assert!(
                cy < oy && ch > oh,
                "{theme_id}: door must rise as it closes"
            );
            assert_eq!(oy + oh, g.console_y + g.console_h);
            assert_eq!(cy + ch, g.console_y + g.console_h);

            let door = render_psp_umd_door(640, 480, &theme);
            assert_eq!((door.width, door.height), (cw, ch));
            assert!(
                door.data.as_chunks::<4>().0.iter().any(|px| px[3] > 200),
                "{theme_id}: rendered PSP UMD door must contain opaque pixels"
            );
        }
    }
}
