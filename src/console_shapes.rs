use crate::cart_renderer::{
    disc_well_layout, load_image_rgba, shift_color, PixelCanvas, DISC_OUTER_WIDTH_RATIO,
    FDS_FLOPPY_WIDTH_RATIO, UMD_SHELL_WIDTH_RATIO,
};
use crate::media_style::MediaShape;
use crate::sdl::Color;
use crate::svg_assets::{apply_tokens, color_hex, render_svg_to_rgba};
use crate::theme::{LayoutGeometry, LayoutMode, Theme};

const GB_DECK_TOP_Y: i32 = 4;
const VB_DECK_TOP_Y: i32 = 5;
const GBA_DECK_TOP_Y: i32 = 7;
const CART_TOP_PAD_RATIO: f32 = 4.0 / 220.0;
const DISC_LAUNCH_POP_SCALE: f32 = 1.08;
const CART_SLOT_SCALE: f32 = 1.04;
const CART_SLOT_CLEARANCE_PX: f32 = 10.0;
const OPTICAL_SLOT_SCALE: f32 = 1.08;
const OPTICAL_SLOT_CLEARANCE_PX: f32 = 12.0;
const DECK_SCREEN_MARGIN_PX: i32 = 16;
const MIN_DECK_SHOULDER_PAIR_PX: i32 = 24;
const HANDHELD_FLUSH_SEATED_DEPTH: f32 = 0.85;
const NES_FRONT_LOADER_SEATED_DEPTH: f32 = 0.62;

const SNES_SHELL_GREY: Color = Color::rgb(206, 205, 210);
const SNES_CENTER_FACEPLATE: Color = Color::rgb(180, 178, 186);
const SNES_LAVENDER: Color = Color::rgb(134, 115, 184);
const SNES_DEEP_PURPLE: Color = Color::rgb(100, 78, 156);
const N64_CHARCOAL: Color = Color::rgb(54, 56, 63);
const N64_RECESS: Color = Color::rgb(36, 38, 44);
const NES_UPPER_GREY: Color = Color::rgb(212, 210, 204);
const NES_LOWER_GREY: Color = Color::rgb(158, 156, 152);
const NES_JET_BLACK: Color = Color::rgb(32, 34, 38);
const FDS_CRIMSON: Color = Color::rgb(178, 28, 34);
const FDS_CREAM: Color = Color::rgb(236, 228, 210);
const GENESIS_BLACK: Color = Color::rgb(32, 34, 38);
const GENESIS_METALLIC_RING: Color = Color::rgb(152, 157, 168);
const GENESIS_GOLD: Color = Color::rgb(201, 164, 76);
const SEGA32X_BLACK: Color = Color::rgb(30, 32, 37);
const SEGA32X_GOLD: Color = Color::rgb(228, 178, 32);
const SEGA32X_RED_STRIPE: Color = Color::rgb(206, 44, 48);
const SMS_BLACK: Color = Color::rgb(30, 32, 36);
const SMS_CRIMSON: Color = Color::rgb(204, 38, 46);
const ATARI_BLACK: Color = Color::rgb(30, 32, 36);
const ATARI_GOLD_TRIM: Color = Color::rgb(214, 122, 40);
const ATARI_WALNUT: Color = Color::rgb(123, 74, 38);
const ATARI_SILVER_TOGGLE: Color = Color::rgb(200, 204, 210);
const MSX_CHARCOAL: Color = Color::rgb(38, 41, 48);
const MSX_CYAN_TRIM: Color = Color::rgb(52, 148, 212);
const MSX_SILVER_TRIM: Color = Color::rgb(186, 192, 202);
const VB_CRIMSON_RED: Color = Color::rgb(198, 28, 36);
const VB_VISOR_BLACK: Color = Color::rgb(26, 28, 34);
const GB_PUTTY: Color = Color::rgb(200, 198, 188);
const GBC_TEAL: Color = Color::rgb(15, 142, 155);
const GBC_IR_WINDOW: Color = Color::rgb(29, 25, 36);
const GBA_INDIGO: Color = Color::rgb(83, 75, 158);
const GBA_TRIGGER_GREY: Color = Color::rgb(185, 186, 192);
const DS_POLAR_WHITE: Color = Color::rgb(236, 238, 242);
const DS_TRIGGER_GREY: Color = Color::rgb(216, 220, 226);
const PS1_GREY: Color = Color::rgb(191, 190, 194);
const SATURN_CHARCOAL: Color = Color::rgb(40, 42, 48);
const DC_ALABASTER: Color = Color::rgb(229, 228, 222);
const DC_ORANGE_LED: Color = Color::rgb(240, 100, 24);
const SEGACD_BLACK: Color = Color::rgb(28, 30, 36);
const SEGACD_BLUE_TRIM: Color = Color::rgb(42, 108, 212);
const SEGACD_SILVER_TRIM: Color = Color::rgb(174, 182, 196);
const PSP_BLACK: Color = Color::rgb(27, 29, 34);
const PSP_TRIGGER_SMOKE: Color = Color::rgb(58, 62, 72);
const PSP_SILVER_TRIM: Color = Color::rgb(194, 198, 206);
const TG16_CHARCOAL: Color = Color::rgb(37, 39, 45);
const TG16_ORANGE: Color = Color::rgb(224, 100, 36);
const GG_CHARCOAL: Color = Color::rgb(44, 46, 52);
const GG_CYAN: Color = Color::rgb(43, 124, 233);
const GG_CRIMSON: Color = Color::rgb(217, 56, 41);
const NGPC_COBALT: Color = Color::rgb(54, 75, 110);
const NGPC_SILVER: Color = Color::rgb(188, 196, 208);
const WS_PEARL_BLUE: Color = Color::rgb(76, 124, 168);
const MVS_BLACK: Color = Color::rgb(28, 30, 34);
const MVS_GOLD: Color = Color::rgb(201, 164, 76);
const PICO_SLATE_NAVY: Color = Color::rgb(40, 44, 62);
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
const SMS_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/sms_back.svg"),
    include_str!("../assets/svg/consoles/sms_front.svg"),
);
const GB_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/gb_back.svg"),
    include_str!("../assets/svg/consoles/gb_front.svg"),
);
const GBA_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/gba_back.svg"),
    include_str!("../assets/svg/consoles/gba_front.svg"),
);
const PS1_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/ps1_back.svg"),
    include_str!("../assets/svg/consoles/ps1_front.svg"),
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
const HUCARD_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/hucard_back.svg"),
    include_str!("../assets/svg/consoles/hucard_front.svg"),
);
const HANDHELD_RETRO_SVG: (&str, &str) = (
    include_str!("../assets/svg/consoles/handheld_retro_back.svg"),
    include_str!("../assets/svg/consoles/handheld_retro_front.svg"),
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
            accent: shift_color(N64_CHARCOAL, 18),
            accent2: shift_color(N64_RECESS, -8),
            led: LED_RED,
            svgs: N64_SVG,
        },
        MediaShape::Nes => SystemSpec {
            body: NES_UPPER_GREY,
            trim: NES_LOWER_GREY,
            detail: shift_color(NES_LOWER_GREY, -30),
            accent: NES_JET_BLACK,
            accent2: NES_JET_BLACK,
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
            trim: shift_color(SEGA32X_BLACK, 14),
            detail: SEGA32X_GOLD,
            accent: SEGA32X_RED_STRIPE,
            accent2: SEGA32X_GOLD,
            led: LED_RED,
            svgs: GENESIS_SVG,
        },
        MediaShape::MasterSystem => SystemSpec {
            body: SMS_BLACK,
            trim: shift_color(SMS_BLACK, 12),
            detail: shift_color(SMS_BLACK, 38),
            accent: SMS_CRIMSON,
            accent2: shift_color(SMS_CRIMSON, -24),
            led: LED_RED,
            svgs: SMS_SVG,
        },
        MediaShape::GameBoy => SystemSpec {
            body: GB_PUTTY,
            trim: shift_color(GB_PUTTY, -16),
            detail: shift_color(GB_PUTTY, -44),
            accent: shift_color(GB_PUTTY, -22),
            accent2: shift_color(GB_PUTTY, -16),
            led: LED_RED,
            svgs: GB_SVG,
        },
        MediaShape::GameBoyColor => SystemSpec {
            body: GBC_TEAL,
            trim: shift_color(GBC_TEAL, -18),
            detail: shift_color(GBC_TEAL, 30),
            accent: shift_color(GBC_TEAL, -26),
            accent2: GBC_IR_WINDOW,
            led: LED_RED,
            svgs: GB_SVG,
        },
        MediaShape::GameBoyAdvance => SystemSpec {
            body: GBA_INDIGO,
            trim: shift_color(GBA_INDIGO, -18),
            detail: GBA_TRIGGER_GREY,
            accent: GBA_TRIGGER_GREY,
            accent2: shift_color(GBA_INDIGO, 22),
            led: LED_GREEN,
            svgs: GBA_SVG,
        },
        MediaShape::DsCard => SystemSpec {
            body: DS_POLAR_WHITE,
            trim: DS_TRIGGER_GREY,
            detail: shift_color(DS_TRIGGER_GREY, -36),
            accent: DS_TRIGGER_GREY,
            accent2: shift_color(DS_POLAR_WHITE, -12),
            led: LED_GREEN,
            svgs: GBA_SVG,
        },
        MediaShape::JewelCase => SystemSpec {
            body: PS1_GREY,
            trim: shift_color(PS1_GREY, -16),
            detail: shift_color(PS1_GREY, -38),
            accent: shift_color(PS1_GREY, -26),
            accent2: shift_color(PS1_GREY, 12),
            led: LED_GREEN,
            svgs: PS1_SVG,
        },
        MediaShape::SaturnLongbox => SystemSpec {
            body: SATURN_CHARCOAL,
            trim: shift_color(SATURN_CHARCOAL, -10),
            detail: shift_color(SATURN_CHARCOAL, 28),
            accent: shift_color(SATURN_CHARCOAL, 18),
            accent2: shift_color(SATURN_CHARCOAL, 36),
            led: LED_GREEN,
            svgs: PS1_SVG,
        },
        MediaShape::DreamcastCase => SystemSpec {
            body: DC_ALABASTER,
            trim: shift_color(DC_ALABASTER, -14),
            detail: shift_color(DC_ALABASTER, -38),
            accent: DC_ORANGE_LED,
            accent2: shift_color(DC_ALABASTER, -22),
            led: DC_ORANGE_LED,
            svgs: DREAMCAST_SVG,
        },
        MediaShape::SegaCdCase => SystemSpec {
            body: SEGACD_BLACK,
            trim: shift_color(SEGACD_BLACK, 12),
            detail: SEGACD_SILVER_TRIM,
            accent: SEGACD_BLUE_TRIM,
            accent2: SEGACD_SILVER_TRIM,
            led: LED_GREEN,
            svgs: SEGACD_SVG,
        },
        MediaShape::FamicomDisk => SystemSpec {
            body: FDS_CRIMSON,
            trim: FDS_CREAM,
            detail: shift_color(FDS_CREAM, -38),
            accent: shift_color(FDS_CRIMSON, -24),
            accent2: FDS_CREAM,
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
            detail: shift_color(TG16_CHARCOAL, 28),
            accent: TG16_ORANGE,
            accent2: shift_color(TG16_CHARCOAL, 18),
            led: LED_GREEN,
            svgs: HUCARD_SVG,
        },
        MediaShape::GameGear => SystemSpec {
            body: GG_CHARCOAL,
            trim: shift_color(GG_CHARCOAL, -12),
            detail: shift_color(GG_CHARCOAL, 30),
            accent: GG_CRIMSON,
            accent2: GG_CYAN,
            led: LED_RED,
            svgs: HANDHELD_RETRO_SVG,
        },
        MediaShape::NeoGeoPocket => SystemSpec {
            body: NGPC_COBALT,
            trim: shift_color(NGPC_COBALT, -16),
            detail: NGPC_SILVER,
            accent: NGPC_SILVER,
            accent2: shift_color(NGPC_COBALT, 24),
            led: LED_RED,
            svgs: HANDHELD_RETRO_SVG,
        },
        MediaShape::WonderSwan => SystemSpec {
            body: WS_PEARL_BLUE,
            trim: shift_color(WS_PEARL_BLUE, -16),
            detail: shift_color(WS_PEARL_BLUE, 34),
            accent: shift_color(WS_PEARL_BLUE, 28),
            accent2: shift_color(WS_PEARL_BLUE, -28),
            led: LED_RED,
            svgs: HANDHELD_RETRO_SVG,
        },
        MediaShape::VirtualBoy => SystemSpec {
            body: VB_CRIMSON_RED,
            trim: VB_VISOR_BLACK,
            detail: shift_color(VB_CRIMSON_RED, -34),
            accent: VB_VISOR_BLACK,
            accent2: shift_color(VB_CRIMSON_RED, 20),
            led: LED_RED,
            svgs: HANDHELD_RETRO_SVG,
        },
        MediaShape::Pico8 => SystemSpec {
            body: PICO_SLATE_NAVY,
            trim: shift_color(PICO_SLATE_NAVY, -12),
            detail: shift_color(PICO_SLATE_NAVY, 32),
            accent: PICO_CORAL,
            accent2: PICO_CYAN,
            led: PICO_MINT_LED,
            svgs: HANDHELD_RETRO_SVG,
        },
        MediaShape::AtariCart => SystemSpec {
            body: ATARI_BLACK,
            trim: ATARI_WALNUT,
            detail: ATARI_SILVER_TOGGLE,
            accent: ATARI_GOLD_TRIM,
            accent2: ATARI_SILVER_TOGGLE,
            led: LED_RED,
            svgs: CLASSIC_TOP_SVG,
        },
        MediaShape::MsxCart => SystemSpec {
            body: MSX_CHARCOAL,
            trim: shift_color(MSX_CHARCOAL, -10),
            detail: MSX_SILVER_TRIM,
            accent: MSX_CYAN_TRIM,
            accent2: MSX_SILVER_TRIM,
            led: LED_GREEN,
            svgs: CLASSIC_TOP_SVG,
        },
        MediaShape::ArcadeMvs => SystemSpec {
            body: MVS_BLACK,
            trim: shift_color(MVS_BLACK, 12),
            detail: MVS_GOLD,
            accent: MVS_GOLD,
            accent2: shift_color(MVS_BLACK, 32),
            led: LED_RED,
            svgs: CLASSIC_TOP_SVG,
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

fn slot_fill_ratio(shape: MediaShape) -> f32 {
    match shape {
        MediaShape::Snes | MediaShape::N64 | MediaShape::Genesis => 0.72,
        MediaShape::Sega32X | MediaShape::MasterSystem | MediaShape::MsxCart => 0.70,
        MediaShape::ArcadeMvs => 0.68,
        MediaShape::WonderSwan => 0.74,
        MediaShape::GameBoyAdvance => 0.72,
        MediaShape::NeoGeoPocket => 0.66,
        MediaShape::GameBoy | MediaShape::GameBoyColor | MediaShape::GameGear => 0.62,
        MediaShape::GenericCart => 0.62,
        MediaShape::Pico8 => 0.60,
        MediaShape::Nes => 0.56,
        MediaShape::VirtualBoy => 0.54,
        MediaShape::JewelCase
        | MediaShape::SaturnLongbox
        | MediaShape::DreamcastCase
        | MediaShape::SegaCdCase => 0.54,
        MediaShape::AtariCart | MediaShape::FamicomDisk => 0.52,
        MediaShape::DsCard => 0.50,
        MediaShape::UmdCase => 0.46,
        MediaShape::HuCard => 0.44,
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
    let max_deck_w = (g.width - DECK_SCREEN_MARGIN_PX).max(120);
    let slot_w = raw_slot_w.min(max_deck_w - MIN_DECK_SHOULDER_PAIR_PX);
    let desired_deck_w = (slot_w as f32 / slot_fill_ratio(shape)).round() as i32;
    let deck_w = desired_deck_w.clamp(slot_w + MIN_DECK_SHOULDER_PAIR_PX, max_deck_w);
    let deck_x = (g.width - deck_w) / 2;
    let slot_x = deck_x + (deck_w - slot_w) / 2;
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
            (g.console_y + VB_DECK_TOP_Y) as f32 + draw_h * (1.0 - CART_TOP_PAD_RATIO)
        }
        MediaShape::GameGear
        | MediaShape::HuCard
        | MediaShape::NeoGeoPocket
        | MediaShape::WonderSwan
        | MediaShape::DsCard
        | MediaShape::Pico8 => g.console_slot_y as f32 + HANDHELD_FLUSH_SEATED_DEPTH * draw_h,
        MediaShape::Nes => g.console_slot_y as f32 + NES_FRONT_LOADER_SEATED_DEPTH * draw_h,
        _ => g.console_slot_y as f32 + shape.cart_insert_depth_ratio() * draw_h,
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
    let is_ink = theme.layout == LayoutMode::EditorialInk;
    let hw_led = if is_ink { theme.led_color } else { spec.led };

    let (body_col, body_hi, body_lo, trim, detail, accent, accent2, slot, outline, outline_w) =
        if is_ink {
            let ink_accent2 = if shape == MediaShape::GameBoyColor {
                theme.console_outline
            } else {
                theme.console_body
            };
            (
                theme.console_body,
                theme.console_body,
                theme.console_body,
                theme.console_body,
                theme.console_outline,
                theme.console_body,
                ink_accent2,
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

    let template = if is_front { spec.svgs.1 } else { spec.svgs.0 };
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

    if let Some(rgba) = render_svg_to_rgba(&svg, cw_pos as u32, ch as u32, false) {
        let deck_canvas = PixelCanvas {
            width: cw_pos,
            height: ch,
            data: rgba,
        };
        canvas.blit_canvas(&deck_canvas, cx, 0);
    }

    canvas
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
                    deck_x >= 4 && deck_x + deck_w <= width - 4,
                    "{shape:?} at {width}x{height}: deck [{deck_x}..{}] out of screen bounds",
                    deck_x + deck_w
                );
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
        }
    }
}
