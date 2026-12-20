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

const CLAMSHELL_DECK_HEIGHT_MULTIPLIER: f32 = 1.20;
const CLAMSHELL_VIEWBOX_W: f32 = 400.0;
const CLAMSHELL_VIEWBOX_H: f32 = 144.0;
const CLAMSHELL_LID_VIEWBOX_W: f32 = 260.0;
const CLAMSHELL_LID_OUTER_RX_VB: f32 = 126.0;
const CLAMSHELL_LID_PAD_PX: i32 = 4;
pub const CLAMSHELL_OPEN_ANGLE_DEG: f32 = 38.0;
const CLAMSHELL_LID_RIM_THICKNESS_RATIO: f32 = 0.088;
const CLAMSHELL_LATCH_HEIGHT_PX: f32 = 3.5;
const CLAMSHELL_KNUCKLE_DROP_PX: f32 = 5.0;
const SPINDLE_CAP_WIDTH_RATIO: f32 = 0.36;
const SPINDLE_CAP_HEIGHT_RATIO: f32 = 0.50;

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
const SFC_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/sfc_back.svg"),
    include_str!("../assets/svg/consoles/sfc_front.svg"),
);
const N64_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/n64_back.svg"),
    include_str!("../assets/svg/consoles/n64_front.svg"),
);
const NES_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/nes_back.svg"),
    include_str!("../assets/svg/consoles/nes_front.svg"),
);
const FAMICOM_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/famicom_back.svg"),
    include_str!("../assets/svg/consoles/famicom_front.svg"),
);
const GENESIS_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/genesis_back.svg"),
    include_str!("../assets/svg/consoles/genesis_front.svg"),
);
const MEGADRIVE_JP_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/megadrive_jp_back.svg"),
    include_str!("../assets/svg/consoles/megadrive_jp_front.svg"),
);
const SEGA32X_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/sega32x_back.svg"),
    include_str!("../assets/svg/consoles/sega32x_front.svg"),
);
const SMS_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/sms_back.svg"),
    include_str!("../assets/svg/consoles/sms_front.svg"),
);
const MARK3_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/mark3_back.svg"),
    include_str!("../assets/svg/consoles/mark3_front.svg"),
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
const CLAMSHELL_SPINDLE_CAP_SVG: &str =
    include_str!("../assets/svg/consoles/clamshell_spindle_cap.svg");
const CLAMSHELL_LID_UNDER_SVG: &str =
    include_str!("../assets/svg/consoles/clamshell_lid_under.svg");
const CLAMSHELL_LID_RIM_SVG: &str = include_str!("../assets/svg/consoles/clamshell_lid_rim.svg");
const PS1_LID_TOP_SVG: &str = include_str!("../assets/svg/consoles/ps1_lid_top.svg");
const DREAMCAST_LID_TOP_SVG: &str = include_str!("../assets/svg/consoles/dreamcast_lid_top.svg");
const SATURN_LID_TOP_SVG: &str = include_str!("../assets/svg/consoles/saturn_lid_top.svg");
const SEGACD_LID_TOP_SVG: &str = include_str!("../assets/svg/consoles/segacd_lid_top.svg");
const HUCARD_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/hucard_back.svg"),
    include_str!("../assets/svg/consoles/hucard_front.svg"),
);
const PCENGINE_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/pcengine_back.svg"),
    include_str!("../assets/svg/consoles/pcengine_front.svg"),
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
        MediaShape::SuperFamicom => SystemSpec {
            body: Color::rgb(196, 196, 194),
            trim: Color::rgb(128, 130, 136),
            detail: Color::rgb(92, 94, 100),
            accent: Color::rgb(42, 114, 206),
            accent2: Color::rgb(212, 46, 46),
            led: LED_RED,
            svgs: SFC_SVG,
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
        MediaShape::Famicom => SystemSpec {
            body: Color::rgb(232, 226, 208),
            trim: Color::rgb(112, 22, 34),
            detail: Color::rgb(146, 138, 122),
            accent: Color::rgb(144, 28, 44),
            accent2: Color::rgb(198, 162, 74),
            led: LED_RED,
            svgs: FAMICOM_SVG,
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
        MediaShape::MegaDriveJp => SystemSpec {
            body: Color::rgb(34, 36, 40),
            trim: shift_color(Color::rgb(34, 36, 40), 12),
            detail: Color::rgb(172, 176, 184),
            accent: Color::rgb(198, 30, 84),
            accent2: Color::rgb(38, 114, 216),
            led: LED_RED,
            svgs: MEGADRIVE_JP_SVG,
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
        MediaShape::SegaMark3 => SystemSpec {
            body: Color::rgb(232, 230, 224),
            trim: Color::rgb(184, 186, 190),
            detail: Color::rgb(64, 68, 74),
            accent: Color::rgb(204, 38, 44),
            accent2: Color::rgb(154, 26, 32),
            led: LED_GREEN,
            svgs: MARK3_SVG,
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
        MediaShape::SaturnJewelCase => SystemSpec {
            body: Color::rgb(158, 165, 174),
            trim: Color::rgb(104, 110, 118),
            detail: Color::rgb(66, 72, 80),
            accent: Color::rgb(42, 112, 214),
            accent2: Color::rgb(92, 100, 110),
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
        MediaShape::DreamcastPalCase => SystemSpec {
            body: DC_ALABASTER,
            trim: shift_color(DC_ALABASTER, -14),
            detail: shift_color(DC_ALABASTER, -68),
            accent: Color::rgb(32, 118, 224),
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
        MediaShape::MegaCdCase => SystemSpec {
            body: Color::rgb(28, 30, 35),
            trim: shift_color(Color::rgb(28, 30, 35), 12),
            detail: Color::rgb(186, 190, 196),
            accent: Color::rgb(204, 42, 54),
            accent2: Color::rgb(20, 22, 26),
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
        MediaShape::PcEngineHuCard => SystemSpec {
            body: Color::rgb(234, 232, 226),
            trim: Color::rgb(210, 208, 200),
            detail: Color::rgb(118, 122, 128),
            accent: Color::rgb(204, 38, 44),
            accent2: Color::rgb(156, 28, 34),
            led: LED_RED,
            svgs: PCENGINE_SVG,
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
        MediaShape::Genesis | MediaShape::MegaDriveJp => 0.33,
        MediaShape::Sega32X => 0.55,
        MediaShape::MasterSystem => 0.28,
        MediaShape::SegaMark3 => 0.36,
        MediaShape::MsxCart => 0.24,
        MediaShape::ArcadeMvs => 0.55,
        MediaShape::Snes => 0.66,
        MediaShape::SuperFamicom => 0.65,
        MediaShape::Nes => 0.76,
        MediaShape::Famicom => 0.70,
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
        MediaShape::DreamcastCase | MediaShape::DreamcastPalCase => 0.58,
        MediaShape::SaturnLongbox | MediaShape::SaturnJewelCase => 0.48,
        MediaShape::SegaCdCase | MediaShape::MegaCdCase => 0.44,
        MediaShape::AtariCart => 0.25,
        MediaShape::FamicomDisk => 0.50,
        MediaShape::UmdCase => 0.32,
        MediaShape::HuCard => 0.15,
        MediaShape::PcEngineHuCard => 0.36,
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
        MediaShape::HuCard | MediaShape::PcEngineHuCard => {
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
        MediaShape::Genesis | MediaShape::MegaDriveJp => {
            g.console_y + ((g.console_h as f32) * GENESIS_CART_CLIP_Y_RATIO).round() as i32
        }
        MediaShape::Sega32X => {
            g.console_y + ((g.console_h as f32) * SEGA32X_CART_CLIP_Y_RATIO).round() as i32
        }
        MediaShape::HuCard | MediaShape::PcEngineHuCard => g.height - 1,
        _ => g.console_slot_y + 4,
    }
}

pub fn console_height_for_shape(g: &LayoutGeometry, shape: MediaShape) -> i32 {
    if shape.has_clamshell_lid() {
        ((g.console_h as f32) * CLAMSHELL_DECK_HEIGHT_MULTIPLIER).round() as i32
    } else {
        g.console_h
    }
}

pub fn console_top_y_for_shape(g: &LayoutGeometry, shape: MediaShape) -> i32 {
    g.height - console_height_for_shape(g, shape)
}

struct ClamshellSpec {
    well_cx_vb: f32,
    well_cy_vb: f32,
    well_rx_vb: f32,
    well_ry_vb: f32,
    lid_rx_vb: f32,
    lid_ry_vb: f32,
    lid_top_svg: &'static str,
}

fn clamshell_spec(shape: MediaShape) -> Option<ClamshellSpec> {
    match shape {
        MediaShape::JewelCase => Some(ClamshellSpec {
            well_cx_vb: 200.0,
            well_cy_vb: 46.5,
            well_rx_vb: 86.0,
            well_ry_vb: 35.0,
            lid_rx_vb: 91.5,
            lid_ry_vb: 38.0,
            lid_top_svg: PS1_LID_TOP_SVG,
        }),
        MediaShape::DreamcastCase | MediaShape::DreamcastPalCase => Some(ClamshellSpec {
            well_cx_vb: 200.0,
            well_cy_vb: 44.0,
            well_rx_vb: 110.0,
            well_ry_vb: 32.5,
            lid_rx_vb: 115.5,
            lid_ry_vb: 35.5,
            lid_top_svg: DREAMCAST_LID_TOP_SVG,
        }),
        MediaShape::SaturnLongbox | MediaShape::SaturnJewelCase => Some(ClamshellSpec {
            well_cx_vb: 200.0,
            well_cy_vb: 44.5,
            well_rx_vb: 94.0,
            well_ry_vb: 33.0,
            lid_rx_vb: 99.5,
            lid_ry_vb: 36.0,
            lid_top_svg: SATURN_LID_TOP_SVG,
        }),
        MediaShape::SegaCdCase | MediaShape::MegaCdCase => Some(ClamshellSpec {
            well_cx_vb: 200.0,
            well_cy_vb: 46.5,
            well_rx_vb: 86.0,
            well_ry_vb: 34.0,
            lid_rx_vb: 92.0,
            lid_ry_vb: 37.0,
            lid_top_svg: SEGACD_LID_TOP_SVG,
        }),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ClamshellLayout {
    pub deck_x: i32,
    pub deck_y: i32,
    pub deck_w: i32,
    pub deck_h: i32,
    pub well_cx: f32,
    pub well_cy: f32,
    pub well_rx: f32,
    pub well_ry: f32,
    pub lid_rx: f32,
    pub lid_ry: f32,
    pub hinge_y: f32,
    pub flat_sy: f32,
    pub cam_elev_deg: f32,
    pub world_len: f32,
    pub seated_disc_size: f32,
    pub spindle_w: i32,
    pub spindle_h: i32,
    pub lid_tex_w: i32,
    pub lid_closed_h: i32,
    pub lid_open_h: i32,
    pub lid_open_ry: f32,
    pub rim_thick_px: f32,
    pub lid_open_extrude_px: f32,
    pub lid_under_top_extra: f32,
    pub lid_under_bot_extra: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct ClamshellLidProjection {
    pub is_underside: bool,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub rim_slab_h: f32,
}

pub fn clamshell_layout(
    g: &LayoutGeometry,
    theme: &Theme,
    shape: MediaShape,
) -> Option<ClamshellLayout> {
    let spec = clamshell_spec(shape)?;
    let (deck_x, deck_w, _, _) = deck_and_slot_bounds(g, theme, shape);
    let deck_h = console_height_for_shape(g, shape);
    let deck_y = g.height - deck_h;

    let well_cx = deck_x as f32 + deck_w as f32 * (spec.well_cx_vb / CLAMSHELL_VIEWBOX_W);
    let well_cy = deck_y as f32 + deck_h as f32 * (spec.well_cy_vb / CLAMSHELL_VIEWBOX_H);
    let well_rx = deck_w as f32 * (spec.well_rx_vb / CLAMSHELL_VIEWBOX_W);
    let well_ry = deck_h as f32 * (spec.well_ry_vb / CLAMSHELL_VIEWBOX_H);
    let lid_rx = deck_w as f32 * (spec.lid_rx_vb / CLAMSHELL_VIEWBOX_W);
    let lid_ry = deck_h as f32 * (spec.lid_ry_vb / CLAMSHELL_VIEWBOX_H);

    let flat_sy = (well_ry / well_rx).clamp(0.15, 0.55);
    let cam_elev_rad = flat_sy.asin();
    let cam_elev_deg = cam_elev_rad.to_degrees();
    let hinge_y = well_cy - lid_ry;
    let world_len = (lid_ry * 2.0) / flat_sy;
    let seated_disc_size = ((well_rx * 2.0 - 8.0) / DISC_OUTER_WIDTH_RATIO).max(40.0);

    let spindle_w = (well_rx * 2.0 * SPINDLE_CAP_WIDTH_RATIO).round().max(12.0) as i32;
    let spindle_h = (well_ry * 2.0 * SPINDLE_CAP_HEIGHT_RATIO).round().max(8.0) as i32;

    let open_delta_rad = CLAMSHELL_OPEN_ANGLE_DEG.to_radians() - cam_elev_rad;
    let lid_open_ry = (world_len * open_delta_rad.sin() * 0.5).abs().max(2.0);
    let rim_thick_px = (lid_rx * CLAMSHELL_LID_RIM_THICKNESS_RATIO).clamp(6.0, 20.0);
    let lid_open_extrude_px = rim_thick_px * open_delta_rad.cos().abs().clamp(0.25, 1.0);
    let lid_under_top_extra =
        lid_open_extrude_px + CLAMSHELL_LATCH_HEIGHT_PX + CLAMSHELL_LID_PAD_PX as f32;
    let raw_bot_extra = CLAMSHELL_KNUCKLE_DROP_PX + CLAMSHELL_LID_PAD_PX as f32;

    let lid_tex_w = (lid_rx * 2.0 * (CLAMSHELL_LID_VIEWBOX_W / (CLAMSHELL_LID_OUTER_RX_VB * 2.0)))
        .round()
        .max(16.0) as i32;
    let lid_closed_h = ((lid_ry * 2.0).round() as i32 + CLAMSHELL_LID_PAD_PX * 2).max(9);
    let lid_open_h = (lid_open_ry * 2.0 + lid_under_top_extra + raw_bot_extra)
        .ceil()
        .max(12.0) as i32;
    let lid_under_bot_extra =
        (lid_open_h as f32 - (lid_open_ry * 2.0 + lid_under_top_extra)).max(raw_bot_extra);

    Some(ClamshellLayout {
        deck_x,
        deck_y,
        deck_w,
        deck_h,
        well_cx,
        well_cy,
        well_rx,
        well_ry,
        lid_rx,
        lid_ry,
        hinge_y,
        flat_sy,
        cam_elev_deg,
        world_len,
        seated_disc_size,
        spindle_w,
        spindle_h,
        lid_tex_w,
        lid_closed_h,
        lid_open_h,
        lid_open_ry,
        rim_thick_px,
        lid_open_extrude_px,
        lid_under_top_extra,
        lid_under_bot_extra,
    })
}

pub fn project_clamshell_lid(
    layout: &ClamshellLayout,
    lid_angle_deg: f32,
    rise_y_offset: f32,
) -> ClamshellLidProjection {
    let dy = layout.world_len * (layout.cam_elev_deg - lid_angle_deg).to_radians().sin();
    let is_underside = lid_angle_deg > layout.cam_elev_deg;
    let draw_ry = (dy.abs() * 0.5).max(1.5);
    let ell_cy = (layout.hinge_y + rise_y_offset) + dy * 0.5;
    let w = layout.lid_tex_w as f32;
    if is_underside {
        let scale_ry = (draw_ry / layout.lid_open_ry).clamp(0.0, 1.0);
        let cur_top = layout.rim_thick_px * 0.5
            + (layout.lid_under_top_extra - layout.rim_thick_px * 0.5) * scale_ry;
        let cur_bot = layout.lid_under_bot_extra * (0.45 + 0.55 * scale_ry);
        let h = (draw_ry * 2.0 + cur_top + cur_bot).max(layout.rim_thick_px);
        ClamshellLidProjection {
            is_underside: true,
            x: layout.well_cx - w * 0.5,
            y: (ell_cy - draw_ry) - cur_top,
            w,
            h,
            rim_slab_h: 0.0,
        }
    } else {
        let h = (layout.lid_closed_h as f32 * (draw_ry / layout.lid_ry)).max(3.0);
        let rim_slab_h = if lid_angle_deg <= 0.5 {
            0.0
        } else {
            layout.rim_thick_px * 0.85 * (lid_angle_deg / layout.cam_elev_deg).clamp(0.0, 1.0)
        };
        ClamshellLidProjection {
            is_underside: false,
            x: layout.well_cx - w * 0.5,
            y: ell_cy - h * 0.5,
            w,
            h,
            rim_slab_h,
        }
    }
}

pub fn render_clamshell_spindle_cap(
    width: i32,
    height: i32,
    theme: &Theme,
    shape: MediaShape,
) -> PixelCanvas {
    if theme.console_front_path().is_some() {
        return PixelCanvas::new(1, 1);
    }
    let g = LayoutGeometry::new(width, height, theme.layout);
    let Some(layout) = clamshell_layout(&g, theme, shape) else {
        return PixelCanvas::new(1, 1);
    };
    let mut canvas = PixelCanvas::new(layout.spindle_w, layout.spindle_h);
    if let Some(rgba) = render_templated_console_svg(
        CLAMSHELL_SPINDLE_CAP_SVG,
        layout.spindle_w as u32,
        layout.spindle_h as u32,
        theme,
        shape,
        false,
        &[],
    ) {
        let cap = PixelCanvas {
            width: layout.spindle_w,
            height: layout.spindle_h,
            data: rgba,
        };
        canvas.blit_canvas(&cap, 0, 0);
    }
    canvas
}

pub fn render_clamshell_lid_top(
    width: i32,
    height: i32,
    theme: &Theme,
    shape: MediaShape,
) -> PixelCanvas {
    render_clamshell_lid_surface(width, height, theme, shape, true)
}

pub fn render_clamshell_lid_under(
    width: i32,
    height: i32,
    theme: &Theme,
    shape: MediaShape,
) -> PixelCanvas {
    render_clamshell_lid_surface(width, height, theme, shape, false)
}

pub fn render_clamshell_lid_rim(
    width: i32,
    height: i32,
    theme: &Theme,
    shape: MediaShape,
) -> PixelCanvas {
    if theme.console_front_path().is_some() {
        return PixelCanvas::new(1, 1);
    }
    let g = LayoutGeometry::new(width, height, theme.layout);
    let Some(layout) = clamshell_layout(&g, theme, shape) else {
        return PixelCanvas::new(1, 1);
    };
    let px_per_vb = (layout.lid_tex_w as f32 / CLAMSHELL_LID_VIEWBOX_W).max(0.01);
    let vb_h = CLAMSHELL_LID_VIEWBOX_W * (layout.lid_closed_h as f32 / layout.lid_tex_w as f32);
    let vb_h_s = format!("{vb_h:.2}");
    let cy_s = format!("{:.2}", vb_h * 0.5);
    let ry_s = format!("{:.2}", (layout.lid_ry / px_per_vb).max(0.6));
    let rim_sw = if theme.layout == LayoutMode::EditorialInk {
        "3.2"
    } else {
        "2.6"
    };
    let mut canvas = PixelCanvas::new(layout.lid_tex_w, layout.lid_closed_h);
    if let Some(rgba) = render_templated_console_svg(
        CLAMSHELL_LID_RIM_SVG,
        layout.lid_tex_w as u32,
        layout.lid_closed_h as u32,
        theme,
        shape,
        false,
        &[
            ("VB_H", &vb_h_s),
            ("CY", &cy_s),
            ("RY", &ry_s),
            ("RIM_SW", rim_sw),
        ],
    ) {
        let surface = PixelCanvas {
            width: layout.lid_tex_w,
            height: layout.lid_closed_h,
            data: rgba,
        };
        canvas.blit_canvas(&surface, 0, 0);
    }
    canvas
}

fn render_clamshell_lid_surface(
    width: i32,
    height: i32,
    theme: &Theme,
    shape: MediaShape,
    is_top: bool,
) -> PixelCanvas {
    if theme.console_front_path().is_some() {
        return PixelCanvas::new(1, 1);
    }
    let g = LayoutGeometry::new(width, height, theme.layout);
    let (Some(layout), Some(spec)) = (clamshell_layout(&g, theme, shape), clamshell_spec(shape))
    else {
        return PixelCanvas::new(1, 1);
    };

    let (tex_h, ry_px, template) = if is_top {
        (layout.lid_closed_h, layout.lid_ry, spec.lid_top_svg)
    } else {
        (
            layout.lid_open_h,
            layout.lid_open_ry,
            CLAMSHELL_LID_UNDER_SVG,
        )
    };
    let px_per_vb = (layout.lid_tex_w as f32 / CLAMSHELL_LID_VIEWBOX_W).max(0.01);
    let vb_h = CLAMSHELL_LID_VIEWBOX_W * (tex_h as f32 / layout.lid_tex_w as f32);
    let cy = if is_top {
        vb_h * 0.5
    } else {
        (layout.lid_under_top_extra + layout.lid_open_ry) / px_per_vb
    };
    let ry_vb = (ry_px / px_per_vb).max(0.6);
    let ext_vb = layout.lid_open_extrude_px / px_per_vb;
    let ry_out_vb = ry_vb + ext_vb;
    let latch_h_vb = CLAMSHELL_LATCH_HEIGHT_PX / px_per_vb;
    let latch_y_vb = (cy - ry_out_vb - latch_h_vb).max(1.0);
    let latch_draw_h_vb = latch_h_vb * 2.0;
    let knuckle_y_vb = cy + ry_vb * 0.65;
    let knuckle_bot_vb = cy + ry_vb + (CLAMSHELL_KNUCKLE_DROP_PX / px_per_vb);
    let knuckle_h_vb = (knuckle_bot_vb - knuckle_y_vb).max(2.0);
    let rib_coords: Vec<String> = [-145.0f32, -90.0, -35.0, 35.0, 145.0]
        .into_iter()
        .flat_map(|deg| {
            let rad = deg.to_radians();
            let (sin_a, cos_a) = rad.sin_cos();
            [
                format!("{:.2}", 130.0 + CLAMSHELL_LID_OUTER_RX_VB * 0.25 * cos_a),
                format!("{:.2}", cy + ry_vb * 0.27 * sin_a),
                format!("{:.2}", 130.0 + CLAMSHELL_LID_OUTER_RX_VB * 0.72 * cos_a),
                format!("{:.2}", cy + ry_vb * 0.72 * sin_a),
            ]
        })
        .collect();
    let lid_sw = if theme.layout == LayoutMode::EditorialInk {
        "2.0"
    } else {
        "1.6"
    };

    let vb_h_s = format!("{vb_h:.2}");
    let cy_s = format!("{cy:.2}");
    let ry_s = format!("{ry_vb:.2}");
    let ry_out_s = format!("{ry_out_vb:.2}");
    let latch_y_s = format!("{latch_y_vb:.2}");
    let latch_h_s = format!("{latch_draw_h_vb:.2}");
    let knuckle_y_s = format!("{knuckle_y_vb:.2}");
    let knuckle_h_s = format!("{knuckle_h_vb:.2}");
    let ry_in_s = format!("{:.2}", (ry_vb * 0.79).max(0.5));
    let ry_in2_s = format!("{:.2}", (ry_vb * 0.75).max(0.5));
    let ry_cav_s = format!("{:.2}", (ry_vb * 0.92).max(0.6));
    let ry_hub_s = format!("{:.2}", (ry_vb * 0.22).max(0.5));
    let ry_hub2_s = format!("{:.2}", (ry_vb * 0.11).max(0.4));
    let ry_scoop_s = format!("{:.2}", (ry_vb * 0.29).max(0.5));
    let bar_sw_s = format!("{:.2}", (ry_vb * 0.08).clamp(1.2, 4.0));

    let mut canvas = PixelCanvas::new(layout.lid_tex_w, tex_h);
    if let Some(rgba) = render_templated_console_svg(
        template,
        layout.lid_tex_w as u32,
        tex_h as u32,
        theme,
        shape,
        false,
        &[
            ("VB_H", &vb_h_s),
            ("CY", &cy_s),
            ("RY", &ry_s),
            ("RY_OUT", &ry_out_s),
            ("LATCH_Y", &latch_y_s),
            ("LATCH_H", &latch_h_s),
            ("KNUCKLE_Y", &knuckle_y_s),
            ("KNUCKLE_H", &knuckle_h_s),
            ("RY_IN", &ry_in_s),
            ("RY_IN2", &ry_in2_s),
            ("RY_CAV", &ry_cav_s),
            ("RY_HUB", &ry_hub_s),
            ("RY_HUB2", &ry_hub2_s),
            ("RY_SCOOP", &ry_scoop_s),
            ("LID_SW", lid_sw),
            ("BAR_SW", &bar_sw_s),
            ("R0_X0", &rib_coords[0]),
            ("R0_Y0", &rib_coords[1]),
            ("R0_X1", &rib_coords[2]),
            ("R0_Y1", &rib_coords[3]),
            ("R1_X0", &rib_coords[4]),
            ("R1_Y0", &rib_coords[5]),
            ("R1_X1", &rib_coords[6]),
            ("R1_Y1", &rib_coords[7]),
            ("R2_X0", &rib_coords[8]),
            ("R2_Y0", &rib_coords[9]),
            ("R2_X1", &rib_coords[10]),
            ("R2_Y1", &rib_coords[11]),
            ("R3_X0", &rib_coords[12]),
            ("R3_Y0", &rib_coords[13]),
            ("R3_X1", &rib_coords[14]),
            ("R3_Y1", &rib_coords[15]),
            ("R4_X0", &rib_coords[16]),
            ("R4_Y0", &rib_coords[17]),
            ("R4_X1", &rib_coords[18]),
            ("R4_Y1", &rib_coords[19]),
        ],
    ) {
        let surface = PixelCanvas {
            width: layout.lid_tex_w,
            height: tex_h,
            data: rgba,
        };
        canvas.blit_canvas(&surface, 0, 0);
    }
    canvas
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
        &[],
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
    let console_h = console_height_for_shape(&g, shape);
    let mut canvas = PixelCanvas::new(g.width, console_h);

    let override_path = if is_front {
        theme.console_front_path()
    } else {
        theme.console_back_path()
    };
    if let Some(path) = override_path {
        if let Some((rgba, sw, sh)) = load_image_rgba(&path) {
            canvas.blit_stretch(&rgba, sw, sh, 0, 0, g.width, console_h);
            return canvas;
        }
    }

    let (cx, cw, _, _) = deck_and_slot_bounds(&g, theme, shape);
    let ch = console_h.max(1);
    let cw_pos = cw.max(1);

    let spec = system_spec(shape, theme);
    let template = if is_front { spec.svgs.1 } else { spec.svgs.0 };

    if let Some(rgba) = render_templated_console_svg(
        template,
        cw_pos as u32,
        ch as u32,
        theme,
        shape,
        led_active,
        &[],
    ) {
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
    extra_tokens: &[(&str, &str)],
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

    let shaded_a = if is_ink { "0" } else { "1" };
    let ink_a = if is_ink { "1" } else { "0" };

    let mut tokens: Vec<(&str, &str)> = vec![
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
        ("SHADED_A", shaded_a),
        ("INK_A", ink_a),
    ];
    tokens.extend_from_slice(extra_tokens);

    let svg = apply_tokens(template, &tokens);

    render_svg_to_rgba(&svg, width, height, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppearanceMode;
    use crate::theme::ThemeRegistry;

    const ALL_SHAPES: [MediaShape; 34] = [
        MediaShape::GameBoy,
        MediaShape::GameBoyColor,
        MediaShape::GameBoyAdvance,
        MediaShape::Nes,
        MediaShape::Famicom,
        MediaShape::Snes,
        MediaShape::SuperFamicom,
        MediaShape::N64,
        MediaShape::Genesis,
        MediaShape::MegaDriveJp,
        MediaShape::Sega32X,
        MediaShape::MasterSystem,
        MediaShape::SegaMark3,
        MediaShape::GameGear,
        MediaShape::HuCard,
        MediaShape::PcEngineHuCard,
        MediaShape::NeoGeoPocket,
        MediaShape::WonderSwan,
        MediaShape::AtariCart,
        MediaShape::MsxCart,
        MediaShape::VirtualBoy,
        MediaShape::DsCard,
        MediaShape::JewelCase,
        MediaShape::SaturnLongbox,
        MediaShape::SaturnJewelCase,
        MediaShape::DreamcastCase,
        MediaShape::DreamcastPalCase,
        MediaShape::SegaCdCase,
        MediaShape::MegaCdCase,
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
            | MediaShape::Famicom
            | MediaShape::Snes
            | MediaShape::SuperFamicom
            | MediaShape::N64
            | MediaShape::Genesis
            | MediaShape::MegaDriveJp
            | MediaShape::Sega32X
            | MediaShape::MasterSystem
            | MediaShape::SegaMark3
            | MediaShape::GameGear
            | MediaShape::HuCard
            | MediaShape::PcEngineHuCard
            | MediaShape::NeoGeoPocket
            | MediaShape::WonderSwan
            | MediaShape::AtariCart
            | MediaShape::MsxCart
            | MediaShape::VirtualBoy
            | MediaShape::DsCard
            | MediaShape::JewelCase
            | MediaShape::SaturnLongbox
            | MediaShape::SaturnJewelCase
            | MediaShape::DreamcastCase
            | MediaShape::DreamcastPalCase
            | MediaShape::SegaCdCase
            | MediaShape::MegaCdCase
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
            if let Some(clam) = clamshell_layout(&g, &theme, shape) {
                let rim_local_y =
                    ((clam.well_cy + clam.well_ry) as i32 - clam.deck_y).max(1) as usize;
                let rim_bytes = rim_local_y * front.width as usize * 4;
                let (rim_px, _) = front.data[..rim_bytes].as_chunks::<4>();
                assert!(
                    rim_px.iter().all(|px| px[3] == 0),
                    "{shape:?} clamshell front SVG drew non-transparent pixels above well rim y={rim_local_y}"
                );
            }
            let clip_y = cart_slot_clip_y(&g, shape);
            assert!(clip_y > g.console_y && clip_y < g.height);
            if matches!(
                shape,
                MediaShape::N64
                    | MediaShape::FamicomDisk
                    | MediaShape::Genesis
                    | MediaShape::MegaDriveJp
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

    #[test]
    fn clamshell_layers_and_lid_projection_render_for_all_cd_consoles() {
        let registry = ThemeRegistry::builtin_only();
        let shapes = [
            MediaShape::JewelCase,
            MediaShape::DreamcastCase,
            MediaShape::DreamcastPalCase,
            MediaShape::SaturnLongbox,
            MediaShape::SaturnJewelCase,
            MediaShape::SegaCdCase,
            MediaShape::MegaCdCase,
        ];
        for theme_id in ["single-zen", "editorial-ink"] {
            let theme = registry
                .get(registry.find_index(theme_id))
                .resolved_for_appearance(AppearanceMode::Dark);
            let g = LayoutGeometry::new(640, 480, theme.layout);
            for shape in shapes {
                assert!(shape.has_clamshell_lid());
                let layout = clamshell_layout(&g, &theme, shape).expect("clamshell layout");
                let closed = project_clamshell_lid(&layout, 0.0, 0.0);
                assert!(!closed.is_underside);
                assert_eq!(closed.rim_slab_h, 0.0);
                assert!((closed.h - layout.lid_closed_h as f32).abs() < 0.01);
                assert!(((closed.y + closed.h * 0.5) - layout.well_cy).abs() < 0.01);

                let mid_closing = project_clamshell_lid(&layout, 7.5, 0.0);
                assert!(!mid_closing.is_underside);
                assert!(mid_closing.rim_slab_h > 0.0);

                let open = project_clamshell_lid(&layout, CLAMSHELL_OPEN_ANGLE_DEG, 0.0);
                assert!(open.is_underside);
                assert_eq!(open.rim_slab_h, 0.0);
                assert!((open.h - layout.lid_open_h as f32).abs() < 0.01);
                assert!(open.y + open.h * 0.5 < layout.hinge_y);

                let spindle = render_clamshell_spindle_cap(640, 480, &theme, shape);
                let lid_top = render_clamshell_lid_top(640, 480, &theme, shape);
                let lid_under = render_clamshell_lid_under(640, 480, &theme, shape);
                let lid_rim = render_clamshell_lid_rim(640, 480, &theme, shape);
                assert_eq!(
                    (spindle.width, spindle.height),
                    (layout.spindle_w, layout.spindle_h)
                );
                assert_eq!(
                    (lid_top.width, lid_top.height),
                    (layout.lid_tex_w, layout.lid_closed_h)
                );
                assert_eq!(
                    (lid_under.width, lid_under.height),
                    (layout.lid_tex_w, layout.lid_open_h)
                );
                assert_eq!(
                    (lid_rim.width, lid_rim.height),
                    (layout.lid_tex_w, layout.lid_closed_h)
                );
                assert!(spindle.data.as_chunks::<4>().0.iter().any(|px| px[3] > 200));
                assert!(lid_top.data.as_chunks::<4>().0.iter().any(|px| px[3] > 200));
                assert!(lid_under
                    .data
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|px| px[3] > 200));
                assert!(lid_rim.data.as_chunks::<4>().0.iter().any(|px| px[3] > 200));
            }
        }
    }
}
