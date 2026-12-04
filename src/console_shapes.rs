use crate::cart_renderer::{
    disc_well_layout, load_image_rgba, shift_color, PixelCanvas, DISC_OUTER_WIDTH_RATIO,
    FDS_FLOPPY_WIDTH_RATIO, UMD_SHELL_WIDTH_RATIO,
};
use crate::media_style::MediaShape;
use crate::sdl::Color;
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
const ATARI_WOOD_STREAK: Color = Color::rgb(93, 53, 24);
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
const NGPC_COBALT: Color = Color::rgb(54, 75, 110);
const NGPC_SILVER: Color = Color::rgb(188, 196, 208);
const WS_PEARL_BLUE: Color = Color::rgb(76, 124, 168);
const MVS_BLACK: Color = Color::rgb(28, 30, 34);
const MVS_GOLD: Color = Color::rgb(201, 164, 76);
const PICO_SLATE_NAVY: Color = Color::rgb(40, 44, 62);
const PICO_MINT_LED: Color = Color::rgb(41, 232, 168);

const LED_RED: Color = Color::rgb(224, 46, 42);
const LED_GREEN: Color = Color::rgb(56, 216, 96);
const LED_AMBER_RED: Color = Color::rgb(240, 88, 40);

const GG_RGB_PIPS: [Color; 3] = [
    Color::rgb(217, 56, 41),
    Color::rgb(46, 184, 92),
    Color::rgb(43, 124, 233),
];

const PICO_RAINBOW: [Color; 5] = [
    Color::rgb(255, 0, 77),
    Color::rgb(255, 163, 0),
    Color::rgb(255, 236, 39),
    Color::rgb(0, 228, 54),
    Color::rgb(41, 173, 255),
];

struct ConsolePalette {
    is_ink: bool,
    body: Color,
    slot: Color,
    outline: Color,
    recess: Color,
    rim_highlight: Color,
    stroke_w: f32,
    theme_led: Color,
}

impl ConsolePalette {
    fn for_shape(theme: &Theme, shape: MediaShape) -> Self {
        if theme.layout == LayoutMode::EditorialInk {
            return Self {
                is_ink: true,
                body: theme.console_body,
                slot: theme.console_slot,
                outline: theme.console_outline,
                recess: theme.console_outline.with_alpha(52),
                rim_highlight: theme.console_outline.with_alpha(130),
                stroke_w: 2.0,
                theme_led: theme.led_color,
            };
        }

        let body = authentic_shell_color(shape, theme);
        let outline = resolve_shell_outline(body, theme);
        let is_dark_shell = color_luma(body) < 110;
        let rim_highlight = if is_dark_shell {
            Color::rgba(255, 255, 255, 42)
        } else {
            Color::rgba(255, 255, 255, 84)
        };
        Self {
            is_ink: false,
            body,
            slot: Color::rgb(15, 17, 21),
            outline,
            recess: Color::rgba(0, 0, 0, if is_dark_shell { 105 } else { 72 }),
            rim_highlight,
            stroke_w: 1.5,
            theme_led: theme.led_color,
        }
    }

    fn tint(&self, shaded: Color) -> Color {
        if self.is_ink {
            self.body
        } else {
            shaded
        }
    }

    fn detail_stroke(&self, shaded: Color) -> Color {
        if self.is_ink {
            self.outline
        } else {
            shaded
        }
    }

    fn resolve_led(&self, hardware_led: Color) -> Color {
        if self.is_ink {
            self.theme_led
        } else {
            hardware_led
        }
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

fn authentic_shell_color(shape: MediaShape, theme: &Theme) -> Color {
    match shape {
        MediaShape::Snes => SNES_SHELL_GREY,
        MediaShape::N64 => N64_CHARCOAL,
        MediaShape::Nes => NES_UPPER_GREY,
        MediaShape::Genesis => GENESIS_BLACK,
        MediaShape::Sega32X => SEGA32X_BLACK,
        MediaShape::MasterSystem => SMS_BLACK,
        MediaShape::AtariCart => ATARI_BLACK,
        MediaShape::MsxCart => MSX_CHARCOAL,
        MediaShape::VirtualBoy => VB_CRIMSON_RED,
        MediaShape::GameBoy => GB_PUTTY,
        MediaShape::GameBoyColor => GBC_TEAL,
        MediaShape::GameBoyAdvance => GBA_INDIGO,
        MediaShape::DsCard => DS_POLAR_WHITE,
        MediaShape::JewelCase => PS1_GREY,
        MediaShape::SaturnLongbox => SATURN_CHARCOAL,
        MediaShape::DreamcastCase => DC_ALABASTER,
        MediaShape::SegaCdCase => SEGACD_BLACK,
        MediaShape::FamicomDisk => FDS_CRIMSON,
        MediaShape::UmdCase => PSP_BLACK,
        MediaShape::HuCard => TG16_CHARCOAL,
        MediaShape::GameGear => GG_CHARCOAL,
        MediaShape::NeoGeoPocket => NGPC_COBALT,
        MediaShape::WonderSwan => WS_PEARL_BLUE,
        MediaShape::ArcadeMvs => MVS_BLACK,
        MediaShape::Pico8 => PICO_SLATE_NAVY,
        MediaShape::GenericCart => theme.console_body,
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
    let g = LayoutGeometry::new(width, height, theme.layout);
    let mut canvas = PixelCanvas::new(g.width, g.console_h);

    if let Some(back_path) = theme.console_back_path() {
        if let Some((rgba, sw, sh)) = load_image_rgba(&back_path) {
            canvas.blit_stretch(&rgba, sw, sh, 0, 0, g.width, g.console_h);
            return canvas;
        }
    }

    let pal = ConsolePalette::for_shape(theme, shape);
    let slot_y = g.console_slot_y - g.console_y;
    let (cx, cw, mx, mw) = deck_and_slot_bounds(&g, theme, shape);
    let ch = g.console_h;

    match shape {
        MediaShape::Snes => draw_snes_back(&mut canvas, cx, cw, ch, slot_y, mx, mw, &pal),
        MediaShape::N64 => draw_n64_back(&mut canvas, cx, cw, ch, slot_y, mx, mw, &pal),
        MediaShape::Nes => draw_nes_back(&mut canvas, cx, cw, ch, slot_y, mx, mw, &pal),
        MediaShape::Genesis => draw_genesis_back(&mut canvas, cx, cw, ch, slot_y, mx, mw, &pal),
        MediaShape::Sega32X => draw_32x_back(&mut canvas, cx, cw, ch, slot_y, mx, mw, &pal),
        MediaShape::MasterSystem => draw_sms_back(&mut canvas, cx, cw, ch, slot_y, mx, mw, &pal),
        MediaShape::AtariCart => draw_atari_back(&mut canvas, cx, cw, ch, slot_y, mx, mw, &pal),
        MediaShape::MsxCart => draw_msx_back(&mut canvas, cx, cw, ch, slot_y, mx, mw, &pal),
        MediaShape::VirtualBoy => draw_vb_back(&mut canvas, cx, cw, ch, slot_y, mx, mw, &pal),
        MediaShape::GameBoy => draw_gb_back(&mut canvas, cx, cw, ch, slot_y, mx, mw, &pal),
        MediaShape::GameBoyColor => draw_gbc_back(&mut canvas, cx, cw, ch, slot_y, mx, mw, &pal),
        MediaShape::GameBoyAdvance => draw_gba_back(&mut canvas, cx, cw, ch, slot_y, mx, mw, &pal),
        MediaShape::DsCard => draw_ds_back(&mut canvas, cx, cw, ch, slot_y, mx, mw, &pal),
        MediaShape::JewelCase | MediaShape::SaturnLongbox => {
            draw_ps1_back(&mut canvas, cx, cw, ch, slot_y, mx, mw, &pal)
        }
        MediaShape::DreamcastCase => {
            draw_dreamcast_back(&mut canvas, cx, cw, ch, slot_y, mx, mw, &pal)
        }
        MediaShape::SegaCdCase => draw_segacd_back(&mut canvas, cx, cw, ch, slot_y, mx, mw, &pal),
        MediaShape::FamicomDisk => draw_fds_back(&mut canvas, cx, cw, ch, slot_y, mx, mw, &pal),
        MediaShape::UmdCase => draw_psp_back(&mut canvas, cx, cw, ch, slot_y, mx, mw, &pal),
        MediaShape::HuCard => draw_tg16_back(&mut canvas, cx, cw, ch, slot_y, mx, mw, &pal),
        MediaShape::GameGear => draw_gg_back(&mut canvas, cx, cw, ch, slot_y, mx, mw, &pal),
        MediaShape::NeoGeoPocket => draw_ngpc_back(&mut canvas, cx, cw, ch, slot_y, mx, mw, &pal),
        MediaShape::WonderSwan => draw_ws_back(&mut canvas, cx, cw, ch, slot_y, mx, mw, &pal),
        MediaShape::ArcadeMvs => draw_mvs_back(&mut canvas, cx, cw, ch, slot_y, mx, mw, &pal),
        MediaShape::Pico8 => draw_pico_back(&mut canvas, cx, cw, ch, slot_y, mx, mw, &pal),
        MediaShape::GenericCart => draw_generic_back(&mut canvas, cx, cw, ch, slot_y, mx, mw, &pal),
    }

    canvas
}

pub fn render_console_front_for_shape(
    width: i32,
    height: i32,
    theme: &Theme,
    shape: MediaShape,
    led_active: bool,
) -> PixelCanvas {
    let g = LayoutGeometry::new(width, height, theme.layout);
    let mut canvas = PixelCanvas::new(g.width, g.console_h);

    if let Some(front_path) = theme.console_front_path() {
        if let Some((rgba, sw, sh)) = load_image_rgba(&front_path) {
            canvas.blit_stretch(&rgba, sw, sh, 0, 0, g.width, g.console_h);
            return canvas;
        }
    }

    let pal = ConsolePalette::for_shape(theme, shape);
    let slot_y = g.console_slot_y - g.console_y;
    let (cx, cw, mx, mw) = deck_and_slot_bounds(&g, theme, shape);
    let front_y = slot_y + 2;
    let front_h = g.console_h - front_y + 12;

    match shape {
        MediaShape::Snes => draw_snes_front(
            &mut canvas,
            cx,
            front_y,
            cw,
            front_h,
            mx,
            mw,
            led_active,
            &pal,
        ),
        MediaShape::N64 => draw_n64_front(
            &mut canvas,
            cx,
            front_y,
            cw,
            front_h,
            mx,
            mw,
            led_active,
            &pal,
        ),
        MediaShape::Nes => draw_nes_front(
            &mut canvas,
            cx,
            front_y,
            cw,
            front_h,
            mx,
            mw,
            led_active,
            &pal,
        ),
        MediaShape::Genesis => draw_genesis_front(
            &mut canvas,
            cx,
            front_y,
            cw,
            front_h,
            mx,
            mw,
            led_active,
            &pal,
        ),
        MediaShape::Sega32X => draw_32x_front(
            &mut canvas,
            cx,
            front_y,
            cw,
            front_h,
            mx,
            mw,
            led_active,
            &pal,
        ),
        MediaShape::MasterSystem => draw_sms_front(
            &mut canvas,
            cx,
            front_y,
            cw,
            front_h,
            mx,
            mw,
            led_active,
            &pal,
        ),
        MediaShape::AtariCart => draw_atari_front(
            &mut canvas,
            cx,
            front_y,
            cw,
            front_h,
            mx,
            mw,
            led_active,
            &pal,
        ),
        MediaShape::MsxCart => draw_msx_front(
            &mut canvas,
            cx,
            front_y,
            cw,
            front_h,
            mx,
            mw,
            led_active,
            &pal,
        ),
        MediaShape::VirtualBoy => draw_vb_front(
            &mut canvas,
            cx,
            front_y,
            cw,
            front_h,
            mx,
            mw,
            led_active,
            &pal,
        ),
        MediaShape::GameBoy => draw_gb_front(&mut canvas, cx, front_y, cw, front_h, mx, mw, &pal),
        MediaShape::GameBoyColor => {
            draw_gbc_front(&mut canvas, cx, front_y, cw, front_h, mx, mw, &pal)
        }
        MediaShape::GameBoyAdvance => {
            draw_gba_front(&mut canvas, cx, front_y, cw, front_h, mx, mw, &pal)
        }
        MediaShape::DsCard => draw_ds_front(
            &mut canvas,
            cx,
            front_y,
            cw,
            front_h,
            mx,
            mw,
            led_active,
            &pal,
        ),
        MediaShape::JewelCase | MediaShape::SaturnLongbox => draw_ps1_front(
            &mut canvas,
            cx,
            front_y,
            cw,
            front_h,
            mx,
            mw,
            led_active,
            &pal,
        ),
        MediaShape::DreamcastCase => draw_dreamcast_front(
            &mut canvas,
            cx,
            front_y,
            cw,
            front_h,
            mx,
            mw,
            led_active,
            &pal,
        ),
        MediaShape::SegaCdCase => draw_segacd_front(
            &mut canvas,
            cx,
            front_y,
            cw,
            front_h,
            mx,
            mw,
            led_active,
            &pal,
        ),
        MediaShape::FamicomDisk => draw_fds_front(
            &mut canvas,
            cx,
            front_y,
            cw,
            front_h,
            mx,
            mw,
            led_active,
            &pal,
        ),
        MediaShape::UmdCase => draw_psp_front(
            &mut canvas,
            cx,
            front_y,
            cw,
            front_h,
            mx,
            mw,
            led_active,
            &pal,
        ),
        MediaShape::HuCard => draw_tg16_front(
            &mut canvas,
            cx,
            front_y,
            cw,
            front_h,
            mx,
            mw,
            led_active,
            &pal,
        ),
        MediaShape::GameGear => draw_gg_front(
            &mut canvas,
            cx,
            front_y,
            cw,
            front_h,
            mx,
            mw,
            led_active,
            &pal,
        ),
        MediaShape::NeoGeoPocket => draw_ngpc_front(
            &mut canvas,
            cx,
            front_y,
            cw,
            front_h,
            mx,
            mw,
            led_active,
            &pal,
        ),
        MediaShape::WonderSwan => draw_ws_front(
            &mut canvas,
            cx,
            front_y,
            cw,
            front_h,
            mx,
            mw,
            led_active,
            &pal,
        ),
        MediaShape::ArcadeMvs => draw_mvs_front(
            &mut canvas,
            cx,
            front_y,
            cw,
            front_h,
            mx,
            mw,
            led_active,
            &pal,
        ),
        MediaShape::Pico8 => draw_pico_front(
            &mut canvas,
            cx,
            front_y,
            cw,
            front_h,
            mx,
            mw,
            led_active,
            &pal,
        ),
        MediaShape::GenericCart => draw_generic_front(
            &mut canvas,
            cx,
            front_y,
            cw,
            front_h,
            mx,
            mw,
            led_active,
            &pal,
        ),
    }

    canvas
}

#[allow(clippy::too_many_arguments)]
fn draw_deck_back_box(
    canvas: &mut PixelCanvas,
    cx: i32,
    y: i32,
    cw: i32,
    ch: i32,
    radius: f32,
    pal: &ConsolePalette,
) {
    canvas.fill_stroke_rounded_rect(
        cx,
        y,
        cw,
        ch + 12,
        radius,
        pal.stroke_w,
        pal.body,
        pal.outline,
    );
    if !pal.is_ink {
        canvas.fill_rect_blend(cx + 8, y + 2, cw - 16, 1, pal.rim_highlight);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_flush_top_bay(
    canvas: &mut PixelCanvas,
    mx: i32,
    top_y: i32,
    slot_y: i32,
    mw: i32,
    bezel_pad: i32,
    pal: &ConsolePalette,
) {
    let bay_h = (slot_y + 8 - top_y).max(10);
    if pal.is_ink {
        for py in top_y.max(0)..(top_y + bay_h).min(canvas.height) {
            for px in mx.max(0)..(mx + mw).min(canvas.width) {
                let idx = ((py * canvas.width + px) * 4) as usize;
                canvas.data[idx] = pal.body.r;
                canvas.data[idx + 1] = pal.body.g;
                canvas.data[idx + 2] = pal.body.b;
                canvas.data[idx + 3] = pal.body.a;
            }
        }
        canvas.fill_rect_blend(mx, slot_y - 4, mw, 12, pal.slot);
        canvas.fill_rect_blend(mx - 1, top_y, 2, bay_h, pal.outline);
        canvas.fill_rect_blend(mx + mw - 1, top_y, 2, bay_h, pal.outline);
        canvas.fill_rect_blend(
            mx - bezel_pad,
            top_y + 1,
            1,
            bay_h - 1,
            pal.outline.with_alpha(120),
        );
        canvas.fill_rect_blend(
            mx + mw + bezel_pad - 1,
            top_y + 1,
            1,
            bay_h - 1,
            pal.outline.with_alpha(120),
        );
    } else {
        let bay_well = pal.body.lerp(pal.slot, 0.72);
        canvas.fill_rect_blend(mx - bezel_pad, top_y + 1, bezel_pad, bay_h - 1, pal.recess);
        canvas.fill_rect_blend(mx + mw, top_y + 1, bezel_pad, bay_h - 1, pal.recess);
        canvas.fill_rect_blend(mx, top_y, mw, bay_h, bay_well);
        canvas.fill_rect_blend(mx, slot_y - 4, mw, 12, pal.slot);
        canvas.fill_rect_blend(mx, top_y, 1, bay_h, pal.outline);
        canvas.fill_rect_blend(mx + mw - 1, top_y, 1, bay_h, pal.outline);
    }
}

fn draw_screw_well(canvas: &mut PixelCanvas, cx: f32, cy: f32, pal: &ConsolePalette) {
    if pal.is_ink {
        canvas.stroke_circle(cx, cy, 3.4, 1.2, pal.outline.with_alpha(175));
        canvas.fill_circle(cx, cy, 1.0, pal.outline.with_alpha(160));
    } else {
        canvas.fill_circle(cx, cy, 3.6, shift_color(pal.body, -48));
        canvas.fill_circle(cx, cy, 1.7, shift_color(pal.body, -82));
        canvas.fill_circle(cx - 0.8, cy - 0.8, 0.8, pal.rim_highlight);
    }
}

fn draw_rear_model_sticker(
    canvas: &mut PixelCanvas,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    header_col: Color,
    pal: &ConsolePalette,
) {
    let paper = if pal.is_ink {
        pal.body
    } else {
        Color::rgb(230, 232, 236)
    };
    let border = if pal.is_ink {
        pal.outline
    } else {
        shift_color(pal.body, -58)
    };
    canvas.fill_stroke_rounded_rect(x, y, w, h, 2.5, 1.2, paper, border);

    let band_h = (h * 28 / 100).max(6);
    if pal.is_ink {
        canvas.fill_rect_blend(x + 2, y + band_h, w - 4, 1, pal.outline);
        canvas.fill_rect_blend(
            x + 8,
            y + band_h / 2,
            w - 16,
            1,
            pal.outline.with_alpha(150),
        );
    } else {
        canvas.fill_rounded_rect(x + 1, y + 1, w - 2, band_h, 1.5, header_col);
    }

    let text_col = if pal.is_ink {
        pal.outline.with_alpha(145)
    } else {
        Color::rgb(98, 102, 110)
    };
    let line_y = y + band_h + 4;
    canvas.fill_rect_blend(x + 6, line_y, w - 12, 1, text_col);
    canvas.fill_rect_blend(x + 6, line_y + 3, (w - 12) * 2 / 3, 1, text_col);

    let bar_y = y + h - (h * 30 / 100).max(7) - 2;
    let bar_h = (y + h - 3 - bar_y).max(3);
    let bar_col = if pal.is_ink {
        pal.outline.with_alpha(180)
    } else {
        Color::rgb(38, 40, 46)
    };
    let mut bx = x + 8;
    let max_x = x + w - 8;
    let mut idx = 0;
    while bx < max_x {
        let bw = if idx % 3 == 0 { 2 } else { 1 };
        if bx + bw <= max_x {
            canvas.fill_rect_blend(bx, bar_y, bw, bar_h, bar_col);
        }
        bx += bw + if idx % 2 == 0 { 2 } else { 3 };
        idx += 1;
    }
}

fn draw_thumb_notch(
    canvas: &mut PixelCanvas,
    cx: i32,
    y: i32,
    w: i32,
    depth: i32,
    pal: &ConsolePalette,
) {
    let x = cx - w / 2;
    if pal.is_ink {
        canvas.fill_stroke_rounded_rect(x, y - 1, w, depth + 2, 3.0, 1.2, pal.body, pal.outline);
    } else {
        canvas.fill_rounded_rect(x, y, w, depth, 3.0, pal.recess);
        canvas.fill_rect_blend(x + 3, y + depth, w - 6, 1, pal.rim_highlight);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_slot_cavity(
    canvas: &mut PixelCanvas,
    mx: i32,
    slot_y: i32,
    mw: i32,
    bezel_pad: i32,
    radius: f32,
    pal: &ConsolePalette,
) {
    canvas.fill_rounded_rect(
        mx - bezel_pad,
        slot_y - 11,
        mw + bezel_pad * 2,
        19,
        radius + 1.0,
        pal.recess,
    );
    if pal.is_ink {
        canvas.fill_stroke_rounded_rect(mx, slot_y - 7, mw, 15, radius, 1.4, pal.slot, pal.outline);
    } else {
        canvas.fill_rounded_rect(mx, slot_y - 7, mw, 15, radius, pal.slot);
        canvas.fill_rect_blend(mx + 4, slot_y - 2, mw - 8, 1, pal.rim_highlight);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_front_lip_shell(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    radius: f32,
    mouth_x: i32,
    mouth_w: i32,
    pal: &ConsolePalette,
) {
    canvas.fill_stroke_rounded_rect(
        cx,
        front_y,
        cw,
        front_h,
        radius,
        pal.stroke_w,
        pal.body,
        pal.outline,
    );
    canvas.fill_rect_blend(mouth_x, front_y, mouth_w, 1, pal.rim_highlight);
}

fn draw_led_dot(
    canvas: &mut PixelCanvas,
    cx: f32,
    cy: f32,
    radius: f32,
    hardware_led: Color,
    active: bool,
    pal: &ConsolePalette,
) {
    let led = pal.resolve_led(hardware_led);
    if pal.is_ink {
        if active {
            canvas.fill_circle(cx, cy, radius, led);
            canvas.stroke_circle(cx, cy, radius + 0.5, 1.0, pal.outline);
        } else {
            canvas.stroke_circle(cx, cy, radius, 1.2, pal.outline.with_alpha(150));
        }
        return;
    }

    let glow_r = if active { radius * 4.4 } else { radius * 2.0 };
    let glow_a = if active { 145 } else { 36 };
    canvas.draw_radial_glow(cx, cy, glow_r, led, glow_a);
    let body_col = if active {
        led
    } else {
        led.lerp(pal.slot, 0.55)
    };
    canvas.fill_circle(cx, cy, radius, body_col);
    canvas.fill_circle(
        cx - radius * 0.28,
        cy - radius * 0.28,
        (radius * 0.34).max(0.8),
        Color::rgba(255, 255, 255, if active { 220 } else { 95 }),
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_led_triangle(
    canvas: &mut PixelCanvas,
    cx: i32,
    top_y: i32,
    half_w: i32,
    height: i32,
    hardware_led: Color,
    active: bool,
    pal: &ConsolePalette,
) {
    let led = pal.resolve_led(hardware_led);
    let cy = top_y as f32 + height as f32 * 0.45;
    if !pal.is_ink {
        let glow_r = if active { 20.0 } else { 8.0 };
        let glow_a = if active { 155 } else { 40 };
        canvas.draw_radial_glow(cx as f32, cy, glow_r, led, glow_a);
    }

    let col = if pal.is_ink {
        if active {
            led
        } else {
            pal.outline.with_alpha(160)
        }
    } else if active {
        led
    } else {
        led.lerp(pal.body, 0.45)
    };

    let h = height.max(3);
    for row in 0..h {
        let t = row as f32 / (h - 1).max(1) as f32;
        let span = ((1.0 - t) * half_w as f32).round() as i32;
        if span <= 0 {
            canvas.blend_px(cx, top_y + row, col);
        } else {
            canvas.fill_rect_blend(cx - span, top_y + row, span * 2 + 1, 1, col);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_shoulder_triggers(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    trig_w: i32,
    trig_h: i32,
    radius: f32,
    trig_col: Color,
    pal: &ConsolePalette,
) {
    let col = pal.tint(trig_col);
    canvas.fill_stroke_rounded_rect(
        cx + 6,
        2,
        trig_w,
        trig_h,
        radius,
        pal.stroke_w,
        col,
        pal.outline,
    );
    canvas.fill_stroke_rounded_rect(
        cx + cw - trig_w - 6,
        2,
        trig_w,
        trig_h,
        radius,
        pal.stroke_w,
        col,
        pal.outline,
    );
    if !pal.is_ink {
        canvas.fill_rect_blend(cx + 12, 4, trig_w - 12, 1, pal.rim_highlight);
        canvas.fill_rect_blend(cx + cw - trig_w, 4, trig_w - 12, 1, pal.rim_highlight);
    }
}

fn draw_vent_louvers(
    canvas: &mut PixelCanvas,
    x: i32,
    y: i32,
    w: i32,
    count: i32,
    pitch: i32,
    pal: &ConsolePalette,
) {
    for i in 0..count {
        let gy = y + i * pitch;
        if pal.is_ink {
            canvas.fill_rect_blend(x, gy, w, 1, pal.outline.with_alpha(155));
        } else {
            canvas.fill_rect_blend(x, gy, w, 2, pal.recess);
            canvas.fill_rect_blend(x, gy + 2, w, 1, pal.rim_highlight);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_slider_switch(
    canvas: &mut PixelCanvas,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    knob_top: bool,
    switch_col: Color,
    pal: &ConsolePalette,
) {
    canvas.fill_stroke_rounded_rect(
        x,
        y,
        w,
        h,
        2.5,
        1.1,
        if pal.is_ink { pal.body } else { pal.recess },
        pal.detail_stroke(pal.outline),
    );
    let knob_h = (h * 45 / 100).max(6);
    let knob_y = if knob_top { y + 2 } else { y + h - knob_h - 2 };
    canvas.fill_stroke_rounded_rect(
        x + 2,
        knob_y,
        w - 4,
        knob_h,
        2.0,
        1.0,
        pal.tint(switch_col),
        pal.outline,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_snes_back(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    ch: i32,
    slot_y: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    draw_deck_back_box(canvas, cx, 4, cw, ch, 8.0, pal);

    let bay_pad = ((mx - cx) - 18).clamp(6, 18);
    let bay_x = mx - bay_pad;
    let bay_w = mw + bay_pad * 2;
    canvas.fill_stroke_rounded_rect(
        bay_x,
        7,
        bay_w,
        ch,
        5.0,
        1.2,
        pal.tint(SNES_CENTER_FACEPLATE),
        pal.detail_stroke(shift_color(SNES_CENTER_FACEPLATE, -34)),
    );

    let strip_w = 8;
    let strip_col = pal.tint(SNES_LAVENDER);
    canvas.fill_stroke_rounded_rect(
        bay_x - strip_w - 4,
        10,
        strip_w,
        ch - 4,
        2.0,
        1.0,
        strip_col,
        pal.outline.with_alpha(150),
    );
    canvas.fill_stroke_rounded_rect(
        bay_x + bay_w + 4,
        10,
        strip_w,
        ch - 4,
        2.0,
        1.0,
        strip_col,
        pal.outline.with_alpha(150),
    );

    draw_slot_cavity(canvas, mx, slot_y, mw, 6, 3.0, pal);
}

#[allow(clippy::too_many_arguments)]
fn draw_snes_front(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    mx: i32,
    mw: i32,
    led_active: bool,
    pal: &ConsolePalette,
) {
    draw_front_lip_shell(canvas, cx, front_y, cw, front_h, 6.0, mx, mw, pal);

    let bay_pad = ((mx - cx) - 18).clamp(6, 18);
    let bay_x = mx - bay_pad;
    let bay_w = mw + bay_pad * 2;
    canvas.fill_stroke_rounded_rect(
        bay_x,
        front_y + 2,
        bay_w,
        front_h - 4,
        4.0,
        1.2,
        pal.tint(SNES_CENTER_FACEPLATE),
        pal.detail_stroke(shift_color(SNES_CENTER_FACEPLATE, -32)),
    );

    let strip_w = 8;
    let strip_col = pal.tint(SNES_LAVENDER);
    canvas.fill_stroke_rounded_rect(
        bay_x - strip_w - 4,
        front_y + 4,
        strip_w,
        front_h - 14,
        2.0,
        1.0,
        strip_col,
        pal.outline.with_alpha(150),
    );
    canvas.fill_stroke_rounded_rect(
        bay_x + bay_w + 4,
        front_y + 4,
        strip_w,
        front_h - 14,
        2.0,
        1.0,
        strip_col,
        pal.outline.with_alpha(150),
    );

    let power_x = bay_x + 14;
    draw_led_dot(
        canvas,
        (power_x - 7) as f32,
        (front_y + 18) as f32,
        2.8,
        LED_RED,
        led_active,
        pal,
    );
    draw_slider_switch(
        canvas,
        power_x,
        front_y + 8,
        14,
        24,
        led_active,
        SNES_DEEP_PURPLE,
        pal,
    );

    let eject_w = (mw * 38 / 100).min((bay_w - 68).max(40)).max(44);
    let eject_x = cx + (cw - eject_w) / 2;
    canvas.fill_stroke_rounded_rect(
        eject_x,
        front_y + 9,
        eject_w,
        14,
        2.5,
        1.2,
        pal.tint(SNES_SHELL_GREY),
        pal.outline,
    );

    let reset_x = bay_x + bay_w - 28;
    draw_slider_switch(
        canvas,
        reset_x,
        front_y + 8,
        14,
        24,
        true,
        SNES_DEEP_PURPLE,
        pal,
    );

    let port_w = (cw * 18 / 100).max(46);
    let port_y = front_y + 42;
    for px in [cx + cw / 4 - port_w / 2, cx + (cw * 3) / 4 - port_w / 2] {
        canvas.fill_stroke_rounded_rect(
            px,
            port_y,
            port_w,
            16,
            3.0,
            1.1,
            if pal.is_ink {
                pal.body
            } else {
                Color::rgb(68, 70, 78)
            },
            pal.outline,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_n64_back(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    ch: i32,
    slot_y: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    let hump_w = (cw * 22 / 100).max(48);
    canvas.fill_stroke_rounded_rect(
        cx + 8,
        2,
        hump_w,
        22,
        11.0,
        pal.stroke_w,
        pal.body,
        pal.outline,
    );
    canvas.fill_stroke_rounded_rect(
        cx + cw - hump_w - 8,
        2,
        hump_w,
        22,
        11.0,
        pal.stroke_w,
        pal.body,
        pal.outline,
    );

    draw_deck_back_box(canvas, cx, 7, cw, ch, 14.0, pal);

    let recess_pad = ((mx - cx) - 4).clamp(4, 12);
    canvas.fill_stroke_rounded_rect(
        mx - recess_pad,
        slot_y - 12,
        mw + recess_pad * 2,
        21,
        5.0,
        1.2,
        pal.tint(N64_RECESS),
        pal.detail_stroke(pal.outline),
    );
    draw_slot_cavity(canvas, mx, slot_y, mw, 4, 3.0, pal);
}

#[allow(clippy::too_many_arguments)]
fn draw_n64_front(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    mx: i32,
    mw: i32,
    led_active: bool,
    pal: &ConsolePalette,
) {
    draw_front_lip_shell(canvas, cx, front_y, cw, front_h, 12.0, mx, mw, pal);

    let nose_w = (cw * 24 / 100).max(68);
    let nose_x = cx + (cw - nose_w) / 2;
    canvas.fill_stroke_rounded_rect(
        nose_x,
        front_y + 4,
        nose_w,
        front_h - 8,
        10.0,
        1.2,
        pal.tint(shift_color(N64_CHARCOAL, -6)),
        pal.detail_stroke(pal.outline),
    );

    canvas.fill_stroke_rounded_rect(
        cx + 34,
        front_y + 12,
        28,
        13,
        6.5,
        1.1,
        pal.tint(N64_RECESS),
        pal.outline,
    );
    canvas.fill_stroke_rounded_rect(
        cx + cw - 62,
        front_y + 12,
        28,
        13,
        6.5,
        1.1,
        pal.tint(N64_RECESS),
        pal.outline,
    );

    let mid_x = cx + cw / 2;
    canvas.fill_stroke_rounded_rect(
        mid_x - 16,
        front_y + 10,
        32,
        11,
        3.0,
        1.0,
        pal.tint(Color::rgb(32, 34, 40)),
        pal.outline,
    );
    draw_led_dot(
        canvas,
        mid_x as f32,
        (front_y + 30) as f32,
        4.0,
        LED_RED,
        led_active,
        pal,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_nes_back(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    ch: i32,
    slot_y: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    draw_deck_back_box(canvas, cx, 4, cw, ch, 3.0, pal);
    draw_slot_cavity(canvas, mx, slot_y, mw, 6, 2.0, pal);
}

#[allow(clippy::too_many_arguments)]
fn draw_nes_front(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    mx: i32,
    mw: i32,
    led_active: bool,
    pal: &ConsolePalette,
) {
    let lower_col = pal.tint(NES_LOWER_GREY);
    canvas.fill_stroke_rounded_rect(
        cx,
        front_y,
        cw,
        front_h,
        3.0,
        pal.stroke_w,
        lower_col,
        pal.outline,
    );

    let upper_h = 19;
    canvas.fill_stroke_rounded_rect(
        cx,
        front_y,
        cw,
        upper_h,
        2.0,
        1.2,
        pal.tint(NES_UPPER_GREY),
        pal.outline,
    );
    canvas.fill_rect_blend(mx, front_y, mw, 1, pal.rim_highlight);

    canvas.fill_stroke_rounded_rect(
        mx - 4,
        front_y + 4,
        mw + 8,
        12,
        2.0,
        1.1,
        pal.tint(shift_color(NES_UPPER_GREY, -18)),
        pal.outline,
    );
    canvas.fill_rect_blend(cx + cw / 2 - 14, front_y + 13, 28, 3, pal.recess);

    let stripe_x = cx + (cw * 46 / 100);
    let stripe_w = cw - (stripe_x - cx) - 10;
    let stripe_y = front_y + 22;
    let stripe_h = 26;
    canvas.fill_stroke_rounded_rect(
        stripe_x,
        stripe_y,
        stripe_w,
        stripe_h,
        2.0,
        1.2,
        if pal.is_ink { pal.slot } else { NES_JET_BLACK },
        pal.outline,
    );

    let port_w = (stripe_w * 32 / 100).max(26);
    for px in [stripe_x + 14, stripe_x + stripe_w - port_w - 14] {
        canvas.fill_stroke_rounded_rect(
            px,
            stripe_y + 5,
            port_w,
            16,
            2.0,
            1.0,
            if pal.is_ink {
                pal.body
            } else {
                Color::rgb(52, 54, 60)
            },
            pal.outline,
        );
    }

    let led_x = cx + 18;
    let led_y = front_y + 32;
    let led = pal.resolve_led(LED_RED);
    if !pal.is_ink && led_active {
        canvas.draw_radial_glow((led_x + 5) as f32, (led_y + 3) as f32, 13.0, led, 140);
    }
    let led_fill = if pal.is_ink && !led_active {
        pal.body
    } else {
        led
    };
    canvas.fill_stroke_rounded_rect(led_x, led_y, 10, 6, 1.0, 1.0, led_fill, pal.outline);

    for bx in [cx + 36, cx + 66] {
        canvas.fill_stroke_rounded_rect(
            bx,
            front_y + 26,
            22,
            16,
            2.0,
            1.1,
            pal.tint(NES_UPPER_GREY),
            pal.outline,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_fds_back(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    ch: i32,
    slot_y: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    draw_deck_back_box(canvas, cx, 5, cw, ch, 7.0, pal);

    let trim_col = if pal.is_ink {
        pal.outline.with_alpha(150)
    } else {
        FDS_CREAM
    };
    canvas.fill_rect_blend(cx + 10, 9, cw - 20, 3, trim_col);
    draw_slot_cavity(canvas, mx, slot_y, mw, 6, 2.5, pal);
}

#[allow(clippy::too_many_arguments)]
fn draw_fds_front(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    mx: i32,
    mw: i32,
    led_active: bool,
    pal: &ConsolePalette,
) {
    draw_front_lip_shell(canvas, cx, front_y, cw, front_h, 6.0, mx, mw, pal);

    let apron_y = front_y + 18;
    let apron_h = (front_h - 24).max(16);
    canvas.fill_stroke_rounded_rect(
        cx + 8,
        apron_y,
        cw - 16,
        apron_h,
        4.0,
        1.1,
        pal.tint(FDS_CREAM),
        pal.outline,
    );

    canvas.fill_stroke_rounded_rect(
        mx - 4,
        front_y + 3,
        mw + 8,
        8,
        2.0,
        1.0,
        pal.slot,
        pal.outline,
    );

    let led_x = cx + 24;
    let led_y = apron_y + 10;
    let led = pal.resolve_led(LED_AMBER_RED);
    if !pal.is_ink && led_active {
        canvas.draw_radial_glow((led_x + 5) as f32, (led_y + 3) as f32, 13.0, led, 145);
    }
    let led_fill = if pal.is_ink && !led_active {
        pal.body
    } else {
        led
    };
    canvas.fill_stroke_rounded_rect(led_x, led_y, 11, 6, 1.5, 1.0, led_fill, pal.outline);

    let eject_w = 28;
    let eject_h = 14;
    let eject_x = cx + cw - eject_w - 20;
    let eject_y = apron_y + 6;
    canvas.fill_stroke_rounded_rect(
        eject_x,
        eject_y,
        eject_w,
        eject_h,
        2.0,
        1.1,
        pal.tint(shift_color(FDS_CREAM, -14)),
        pal.outline,
    );
    canvas.fill_rect_blend(
        eject_x + 4,
        eject_y + eject_h / 2,
        eject_w - 8,
        2,
        pal.recess,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_genesis_back(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    ch: i32,
    slot_y: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    draw_deck_back_box(canvas, cx, 5, cw, ch, 10.0, pal);

    let ring_cx = cx as f32 + cw as f32 * 0.5;
    let ring_cy = slot_y as f32 + 12.0;
    let ring_r = (mw as f32 * 0.48).min(88.0);
    canvas.stroke_circle(
        ring_cx,
        ring_cy,
        ring_r,
        2.0,
        pal.detail_stroke(GENESIS_METALLIC_RING),
    );
    draw_slot_cavity(canvas, mx, slot_y, mw, 6, 3.0, pal);
}

#[allow(clippy::too_many_arguments)]
fn draw_genesis_front(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    mx: i32,
    mw: i32,
    led_active: bool,
    pal: &ConsolePalette,
) {
    draw_front_lip_shell(canvas, cx, front_y, cw, front_h, 8.0, mx, mw, pal);

    let mid_x = cx + cw / 2;
    canvas.fill_rounded_rect(
        mid_x - 36,
        front_y + 8,
        72,
        4,
        1.5,
        if pal.is_ink {
            pal.outline.with_alpha(175)
        } else {
            GENESIS_GOLD
        },
    );

    let vol_x = cx + 22;
    draw_vent_louvers(canvas, vol_x - 6, front_y + 10, 5, 4, 5, pal);
    draw_slider_switch(
        canvas,
        vol_x,
        front_y + 8,
        10,
        24,
        false,
        Color::rgb(96, 102, 114),
        pal,
    );
    draw_slider_switch(
        canvas,
        vol_x + 18,
        front_y + 8,
        14,
        24,
        led_active,
        Color::rgb(198, 52, 48),
        pal,
    );
    draw_led_dot(
        canvas,
        (vol_x + 42) as f32,
        (front_y + 20) as f32,
        3.4,
        LED_RED,
        led_active,
        pal,
    );

    canvas.fill_stroke_rounded_rect(
        cx + cw - 42,
        front_y + 12,
        18,
        13,
        2.5,
        1.1,
        pal.tint(Color::rgb(78, 82, 92)),
        pal.outline,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_32x_back(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    ch: i32,
    slot_y: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    draw_deck_back_box(canvas, cx, 4, cw, ch, 22.0, pal);

    let side_w = ((mx - cx) - 24).max(16);
    draw_vent_louvers(canvas, cx + 14, 12, side_w, 3, 4, pal);
    draw_vent_louvers(canvas, mx + mw + 10, 12, side_w, 3, 4, pal);
    canvas.fill_rect_blend(cx + 28, 8, cw - 56, 2, pal.rim_highlight);

    draw_slot_cavity(canvas, mx, slot_y, mw, 6, 3.0, pal);
}

#[allow(clippy::too_many_arguments)]
fn draw_32x_front(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    mx: i32,
    mw: i32,
    led_active: bool,
    pal: &ConsolePalette,
) {
    draw_front_lip_shell(canvas, cx, front_y, cw, front_h, 16.0, mx, mw, pal);

    let side_w = ((mx - cx) - 24).max(16);
    draw_vent_louvers(canvas, cx + 14, front_y + 8, side_w, 3, 5, pal);
    draw_vent_louvers(canvas, mx + mw + 10, front_y + 8, side_w, 3, 5, pal);

    draw_led_dot(
        canvas,
        (cx + 24) as f32,
        (front_y + 30) as f32,
        3.2,
        LED_RED,
        led_active,
        pal,
    );

    let badge_w = 92;
    let badge_h = 16;
    let badge_x = cx + (cw - badge_w) / 2;
    let badge_y = front_y + 12;
    canvas.fill_stroke_rounded_rect(
        badge_x,
        badge_y,
        badge_w,
        badge_h,
        3.0,
        1.1,
        pal.tint(shift_color(SEGA32X_BLACK, -10)),
        pal.outline,
    );

    let gold_col = if pal.is_ink {
        pal.outline
    } else {
        SEGA32X_GOLD
    };
    let red_col = if pal.is_ink {
        pal.outline.with_alpha(150)
    } else {
        SEGA32X_RED_STRIPE
    };
    canvas.fill_rounded_rect(badge_x + 8, badge_y + 4, badge_w - 16, 3, 1.0, gold_col);
    canvas.fill_rounded_rect(badge_x + 14, badge_y + 9, badge_w - 28, 3, 1.0, red_col);
}

#[allow(clippy::too_many_arguments)]
fn draw_sms_back(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    ch: i32,
    slot_y: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    draw_deck_back_box(canvas, cx, 4, cw, ch, 3.0, pal);
    canvas.fill_rect_blend(
        cx + 8,
        8,
        cw - 16,
        3,
        if pal.is_ink { pal.outline } else { SMS_CRIMSON },
    );
    draw_slot_cavity(canvas, mx, slot_y, mw, 6, 2.0, pal);
}

#[allow(clippy::too_many_arguments)]
fn draw_sms_front(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    mx: i32,
    mw: i32,
    led_active: bool,
    pal: &ConsolePalette,
) {
    draw_front_lip_shell(canvas, cx, front_y, cw, front_h, 3.0, mx, mw, pal);

    let stripe_col = if pal.is_ink { pal.outline } else { SMS_CRIMSON };
    canvas.fill_rect_blend(cx + 6, front_y + 5, cw - 12, 3, stripe_col);

    let grid_col = if pal.is_ink {
        pal.outline.with_alpha(95)
    } else {
        Color::rgba(220, 224, 232, 130)
    };
    let gx = cx + 14;
    let gy = front_y + 12;
    for i in 0..4 {
        canvas.fill_rect_blend(gx + i * 11, gy, 1, 28, grid_col);
    }
    for j in 0..3 {
        canvas.fill_rect_blend(gx, gy + j * 10, 34, 1, grid_col);
    }

    draw_led_dot(
        canvas,
        (cx + 62) as f32,
        (front_y + 20) as f32,
        3.2,
        LED_RED,
        led_active,
        pal,
    );
    for bx in [cx + 78, cx + 106] {
        canvas.fill_stroke_rounded_rect(
            bx,
            front_y + 13,
            20,
            13,
            2.0,
            1.1,
            pal.tint(Color::rgb(138, 142, 150)),
            pal.outline,
        );
    }

    let card_w = (cw * 16 / 100).max(46);
    canvas.fill_stroke_rounded_rect(
        cx + cw - card_w - 16,
        front_y + 28,
        card_w,
        7,
        1.5,
        1.0,
        pal.slot,
        pal.outline,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_atari_back(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    ch: i32,
    slot_y: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    draw_deck_back_box(canvas, cx, 4, cw, ch, 5.0, pal);

    let side_w = ((mx - cx) - 18).max(16);
    draw_vent_louvers(canvas, cx + 10, 9, side_w, 4, 4, pal);
    draw_vent_louvers(canvas, mx + mw + 8, 9, side_w, 4, 4, pal);

    let trim_col = if pal.is_ink {
        pal.outline.with_alpha(150)
    } else {
        ATARI_GOLD_TRIM
    };
    canvas.fill_rect_blend(cx + 8, slot_y + 1, cw - 16, 2, trim_col);
    draw_slot_cavity(canvas, mx, slot_y, mw, 5, 2.5, pal);
}

#[allow(clippy::too_many_arguments)]
fn draw_atari_front(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    mx: i32,
    mw: i32,
    led_active: bool,
    pal: &ConsolePalette,
) {
    draw_front_lip_shell(canvas, cx, front_y, cw, front_h, 5.0, mx, mw, pal);

    let trim_col = if pal.is_ink {
        pal.outline.with_alpha(160)
    } else {
        ATARI_GOLD_TRIM
    };
    canvas.fill_rect_blend(cx + 8, front_y + 3, cw - 16, 2, trim_col);

    let switch_span = cw - 72;
    for i in 0..4 {
        let sx = cx + 36 + (i * switch_span) / 3 - 4;
        canvas.fill_stroke_rounded_rect(
            sx,
            front_y + 8,
            8,
            13,
            2.0,
            1.0,
            pal.tint(ATARI_SILVER_TOGGLE),
            pal.outline,
        );
    }

    draw_led_dot(
        canvas,
        (cx + 18) as f32,
        (front_y + 15) as f32,
        2.8,
        LED_RED,
        led_active,
        pal,
    );

    let wood_y = front_y + 25;
    let wood_h = (front_h - 32).max(16);
    canvas.fill_stroke_rounded_rect(
        cx + 8,
        wood_y,
        cw - 16,
        wood_h,
        3.0,
        1.1,
        pal.tint(ATARI_WALNUT),
        pal.outline,
    );
    let streak_col = if pal.is_ink {
        pal.outline.with_alpha(75)
    } else {
        ATARI_WOOD_STREAK
    };
    for i in 0..4 {
        canvas.fill_rect_blend(cx + 12, wood_y + 4 + i * 6, cw - 24, 1, streak_col);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_msx_back(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    ch: i32,
    slot_y: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    draw_deck_back_box(canvas, cx, 4, cw, ch, 5.0, pal);

    let right_w = ((cx + cw) - (mx + mw) - 18).max(16);
    draw_vent_louvers(canvas, mx + mw + 8, 9, right_w, 4, 4, pal);

    let trim_col = if pal.is_ink {
        pal.outline.with_alpha(145)
    } else {
        MSX_SILVER_TRIM
    };
    canvas.fill_rect_blend(cx + 10, slot_y + 1, (mx - cx - 18).max(12), 2, trim_col);
    draw_slot_cavity(canvas, mx, slot_y, mw, 6, 2.5, pal);
}

#[allow(clippy::too_many_arguments)]
fn draw_msx_front(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    mx: i32,
    mw: i32,
    led_active: bool,
    pal: &ConsolePalette,
) {
    draw_front_lip_shell(canvas, cx, front_y, cw, front_h, 5.0, mx, mw, pal);

    let silver_col = if pal.is_ink {
        pal.outline.with_alpha(150)
    } else {
        MSX_SILVER_TRIM
    };
    let cyan_col = if pal.is_ink {
        pal.outline
    } else {
        MSX_CYAN_TRIM
    };
    canvas.fill_rect_blend(cx + 10, front_y + 6, cw - 20, 2, silver_col);
    canvas.fill_rect_blend(cx + 10, front_y + 9, cw - 20, 2, cyan_col);

    draw_led_dot(
        canvas,
        (cx + 22) as f32,
        (front_y + 24) as f32,
        3.0,
        LED_GREEN,
        led_active,
        pal,
    );
    draw_led_dot(
        canvas,
        (cx + 36) as f32,
        (front_y + 24) as f32,
        3.0,
        LED_RED,
        led_active,
        pal,
    );

    let right_vent_x = cx + cw - 72;
    draw_vent_louvers(canvas, right_vent_x, front_y + 18, 56, 3, 5, pal);

    let key_y = front_y + 24;
    let key_span = (right_vent_x - (cx + 58)).max(64);
    for i in 0..4 {
        let kx = cx + 52 + (i * key_span) / 4;
        canvas.fill_stroke_rounded_rect(
            kx,
            key_y,
            12,
            10,
            1.5,
            1.0,
            pal.tint(shift_color(MSX_CHARCOAL, 18)),
            pal.outline,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_vb_back(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    ch: i32,
    slot_y: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    draw_deck_back_box(canvas, cx, VB_DECK_TOP_Y, cw, ch, 8.0, pal);
    draw_flush_top_bay(canvas, mx, VB_DECK_TOP_Y, slot_y, mw, 4, pal);

    let side_w = ((mx - cx) - 18).max(16);
    draw_vent_louvers(canvas, cx + 10, 10, side_w, 3, 4, pal);
    draw_vent_louvers(canvas, mx + mw + 8, 10, side_w, 3, 4, pal);

    let visor_trim = if pal.is_ink {
        pal.outline.with_alpha(150)
    } else {
        VB_VISOR_BLACK
    };
    canvas.fill_rect_blend(cx + 8, slot_y + 1, cw - 16, 2, visor_trim);
    draw_slot_cavity(canvas, mx, slot_y, mw, 5, 2.5, pal);
}

#[allow(clippy::too_many_arguments)]
fn draw_vb_front(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    mx: i32,
    mw: i32,
    led_active: bool,
    pal: &ConsolePalette,
) {
    draw_front_lip_shell(canvas, cx, front_y, cw, front_h, 7.0, mx, mw, pal);

    let side_w = ((mx - cx) - 18).max(18);
    draw_vent_louvers(canvas, cx + 10, front_y + 6, side_w, 2, 4, pal);
    draw_vent_louvers(canvas, mx + mw + 8, front_y + 6, side_w, 2, 4, pal);

    draw_led_dot(
        canvas,
        (cx + 18) as f32,
        (front_y + 18) as f32,
        2.8,
        LED_RED,
        led_active,
        pal,
    );

    let visor_y = front_y + 24;
    let visor_h = (front_h - 30).max(18);
    let visor_fill = if pal.is_ink { pal.slot } else { VB_VISOR_BLACK };
    canvas.fill_stroke_rounded_rect(
        cx + 8,
        visor_y,
        cw - 16,
        visor_h,
        6.0,
        1.2,
        visor_fill,
        pal.outline,
    );

    let eye_w = ((cw - 44) / 2).max(24);
    let eye_h = (visor_h - 10).max(10);
    let eye_y = visor_y + 5;
    let eye_fill = if pal.is_ink {
        pal.body
    } else {
        shift_color(VB_VISOR_BLACK, 12)
    };
    let eye_border = if pal.is_ink {
        pal.outline
    } else {
        shift_color(VB_VISOR_BLACK, 32)
    };
    canvas.fill_stroke_rounded_rect(cx + 16, eye_y, eye_w, eye_h, 4.0, 1.0, eye_fill, eye_border);
    canvas.fill_stroke_rounded_rect(
        cx + cw - 16 - eye_w,
        eye_y,
        eye_w,
        eye_h,
        4.0,
        1.0,
        eye_fill,
        eye_border,
    );

    let slider_w = 14;
    canvas.fill_stroke_rounded_rect(
        cx + (cw - slider_w) / 2,
        visor_y - 3,
        slider_w,
        7,
        2.0,
        1.0,
        pal.tint(shift_color(VB_CRIMSON_RED, -24)),
        pal.outline,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_gb_back(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    ch: i32,
    slot_y: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    draw_deck_back_box(canvas, cx, GB_DECK_TOP_Y, cw, ch, 14.0, pal);
    draw_flush_top_bay(canvas, mx, GB_DECK_TOP_Y, slot_y, mw, 4, pal);

    canvas.fill_stroke_rounded_rect(
        cx + cw - 34,
        GB_DECK_TOP_Y - 2,
        18,
        6,
        2.5,
        1.0,
        pal.tint(shift_color(GB_PUTTY, -24)),
        pal.outline,
    );

    let left_w = ((mx - cx) - 18).max(10);
    let right_x = mx + mw + 8;
    let right_w = ((cx + cw - 10) - right_x).max(10);
    draw_vent_louvers(canvas, cx + 10, 14, left_w, 3, 5, pal);
    draw_vent_louvers(canvas, right_x, 14, right_w, 3, 5, pal);
}

#[allow(clippy::too_many_arguments)]
fn draw_gb_front(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    draw_front_lip_shell(canvas, cx, front_y, cw, front_h, 4.0, mx, mw, pal);
    draw_thumb_notch(canvas, mx + mw / 2, front_y, 42, 6, pal);

    draw_screw_well(canvas, (cx + 20) as f32, (front_y + 14) as f32, pal);
    draw_screw_well(canvas, (cx + cw - 20) as f32, (front_y + 14) as f32, pal);

    let sticker_w = (cw * 46 / 100).max(96);
    let sticker_x = cx + (cw - sticker_w) / 2;
    draw_rear_model_sticker(
        canvas,
        sticker_x,
        front_y + 11,
        sticker_w,
        30,
        Color::rgb(64, 68, 76),
        pal,
    );

    let door_w = (cw * 58 / 100).max(116);
    let door_x = cx + (cw - door_w) / 2;
    let door_y = front_y + 46;
    let door_h = (front_h - 48).max(18);
    canvas.fill_stroke_rounded_rect(
        door_x,
        door_y,
        door_w,
        door_h,
        4.0,
        1.2,
        pal.tint(shift_color(GB_PUTTY, -10)),
        pal.detail_stroke(shift_color(GB_PUTTY, -44)),
    );
    let rib_col = if pal.is_ink {
        pal.outline.with_alpha(130)
    } else {
        pal.recess
    };
    let rib_start = cx + cw / 2 - 18;
    for i in 0..7 {
        canvas.fill_rect_blend(rib_start + i * 6, door_y + 4, 2, 10, rib_col);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_gbc_back(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    ch: i32,
    slot_y: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    draw_deck_back_box(canvas, cx, GB_DECK_TOP_Y, cw, ch, 18.0, pal);
    draw_flush_top_bay(canvas, mx, GB_DECK_TOP_Y, slot_y, mw, 4, pal);
    canvas.fill_stroke_rounded_rect(
        cx + cw - 40,
        6,
        20,
        8,
        3.0,
        1.1,
        if pal.is_ink { pal.slot } else { GBC_IR_WINDOW },
        pal.outline,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_gbc_front(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    draw_front_lip_shell(canvas, cx, front_y, cw, front_h, 6.0, mx, mw, pal);
    draw_thumb_notch(canvas, mx + mw / 2, front_y, 38, 5, pal);
    canvas.fill_rect_blend(
        cx + 12,
        front_y + 7,
        cw - 24,
        1,
        pal.detail_stroke(shift_color(GBC_TEAL, -28)),
    );

    draw_screw_well(canvas, (cx + 22) as f32, (front_y + 15) as f32, pal);
    draw_screw_well(canvas, (cx + cw - 22) as f32, (front_y + 15) as f32, pal);

    let pill_w = 40;
    canvas.fill_stroke_rounded_rect(
        cx + (cw - pill_w) / 2,
        front_y + 9,
        pill_w,
        9,
        4.5,
        1.0,
        pal.tint(shift_color(GBC_TEAL, -12)),
        pal.detail_stroke(shift_color(GBC_TEAL, -38)),
    );

    let sticker_w = (cw * 44 / 100).max(92);
    let sticker_x = cx + (cw - sticker_w) / 2;
    draw_rear_model_sticker(
        canvas,
        sticker_x,
        front_y + 22,
        sticker_w,
        26,
        Color::rgb(52, 58, 66),
        pal,
    );

    let door_w = (cw * 54 / 100).max(108);
    let door_x = cx + (cw - door_w) / 2;
    let door_y = front_y + 52;
    let door_h = (front_h - 54).max(14);
    canvas.fill_stroke_rounded_rect(
        door_x,
        door_y,
        door_w,
        door_h,
        5.0,
        1.2,
        pal.tint(shift_color(GBC_TEAL, -10)),
        pal.detail_stroke(shift_color(GBC_TEAL, -40)),
    );
    canvas.fill_stroke_rounded_rect(
        cx + cw / 2 - 12,
        door_y - 3,
        24,
        6,
        2.0,
        1.0,
        pal.tint(shift_color(GBC_TEAL, -18)),
        pal.outline,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_gba_back(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    ch: i32,
    slot_y: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    let trig_w = (cw * 15 / 100).max(40);
    draw_shoulder_triggers(canvas, cx, cw, trig_w, 18, 9.0, GBA_TRIGGER_GREY, pal);
    draw_deck_back_box(canvas, cx, GBA_DECK_TOP_Y, cw, ch, 20.0, pal);
    draw_flush_top_bay(canvas, mx, GBA_DECK_TOP_Y, slot_y, mw, 3, pal);
}

#[allow(clippy::too_many_arguments)]
fn draw_gba_front(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    draw_front_lip_shell(canvas, cx, front_y, cw, front_h, 12.0, mx, mw, pal);

    let contour_col = pal.detail_stroke(shift_color(GBA_INDIGO, -32));
    canvas.fill_stroke_rounded_rect(
        cx + 12,
        front_y + 10,
        (cw * 20 / 100).max(52),
        front_h - 14,
        14.0,
        1.1,
        pal.tint(shift_color(GBA_INDIGO, -6)),
        contour_col,
    );
    canvas.fill_stroke_rounded_rect(
        cx + cw - (cw * 20 / 100).max(52) - 12,
        front_y + 10,
        (cw * 20 / 100).max(52),
        front_h - 14,
        14.0,
        1.1,
        pal.tint(shift_color(GBA_INDIGO, -6)),
        contour_col,
    );

    draw_screw_well(canvas, (cx + 22) as f32, (front_y + 14) as f32, pal);
    draw_screw_well(canvas, (cx + cw - 22) as f32, (front_y + 14) as f32, pal);
    draw_screw_well(canvas, (cx + 42) as f32, (front_y + 46) as f32, pal);
    draw_screw_well(canvas, (cx + cw - 42) as f32, (front_y + 46) as f32, pal);

    let door_w = (cw * 38 / 100).max(110);
    let door_x = cx + (cw - door_w) / 2;
    let door_y = front_y + 10;
    let door_h = (front_h - 14).max(36);
    canvas.fill_stroke_rounded_rect(
        door_x,
        door_y,
        door_w,
        door_h,
        5.0,
        1.3,
        pal.tint(shift_color(GBA_INDIGO, -10)),
        pal.outline,
    );
    canvas.fill_stroke_rounded_rect(
        cx + cw / 2 - 12,
        front_y + 6,
        24,
        6,
        2.0,
        1.0,
        pal.tint(shift_color(GBA_INDIGO, -20)),
        pal.outline,
    );

    let sticker_w = (door_w - 24).max(76);
    let sticker_x = cx + (cw - sticker_w) / 2;
    draw_rear_model_sticker(
        canvas,
        sticker_x,
        front_y + 18,
        sticker_w,
        28,
        Color::rgb(62, 56, 118),
        pal,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_ds_back(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    ch: i32,
    slot_y: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    let trig_w = (cw * 16 / 100).max(42);
    draw_shoulder_triggers(canvas, cx, cw, trig_w, 15, 7.0, DS_TRIGGER_GREY, pal);
    draw_deck_back_box(canvas, cx, 6, cw, ch, 14.0, pal);
    draw_slot_cavity(canvas, mx, slot_y, mw, 3, 2.5, pal);
}

#[allow(clippy::too_many_arguments)]
fn draw_ds_front(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    mx: i32,
    mw: i32,
    led_active: bool,
    pal: &ConsolePalette,
) {
    draw_front_lip_shell(canvas, cx, front_y, cw, front_h, 10.0, mx, mw, pal);

    let hinge_y = front_y + 18;
    canvas.fill_rect_blend(
        cx + 12,
        hinge_y,
        cw - 24,
        2,
        pal.detail_stroke(Color::rgb(192, 196, 204)),
    );
    canvas.fill_stroke_rounded_rect(
        cx + cw / 2 - 42,
        hinge_y - 4,
        84,
        9,
        4.5,
        1.0,
        pal.body,
        pal.detail_stroke(Color::rgb(176, 180, 190)),
    );

    draw_led_dot(
        canvas,
        (cx + cw - 22) as f32,
        (front_y + 12) as f32,
        2.6,
        LED_GREEN,
        led_active,
        pal,
    );
    draw_led_dot(
        canvas,
        (cx + cw - 32) as f32,
        (front_y + 12) as f32,
        2.6,
        LED_GREEN,
        false,
        pal,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_ps1_back(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    ch: i32,
    slot_y: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    draw_deck_back_box(canvas, cx, 5, cw, ch, 6.0, pal);

    let lid_r = (mw as f32 * 0.44).min(86.0);
    let lid_stroke = if color_luma(pal.body) < 110 {
        shift_color(pal.body, 22)
    } else {
        shift_color(pal.body, -46)
    };
    canvas.stroke_circle(
        cx as f32 + cw as f32 * 0.5,
        slot_y as f32 + 12.0,
        lid_r,
        1.5,
        pal.detail_stroke(lid_stroke),
    );
    draw_slot_cavity(canvas, mx, slot_y, mw, 4, 2.5, pal);
}

#[allow(clippy::too_many_arguments)]
fn draw_ps1_front(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    mx: i32,
    mw: i32,
    led_active: bool,
    pal: &ConsolePalette,
) {
    draw_front_lip_shell(canvas, cx, front_y, cw, front_h, 5.0, mx, mw, pal);

    let btn_y = (front_y + 22) as f32;
    let btn_fill = pal.tint(if color_luma(pal.body) < 110 {
        shift_color(pal.body, 16)
    } else {
        shift_color(pal.body, -18)
    });
    canvas.fill_circle((cx + 30) as f32, btn_y, 11.0, btn_fill);
    canvas.stroke_circle((cx + 30) as f32, btn_y, 11.0, 1.3, pal.outline);

    canvas.fill_circle((cx + 54) as f32, btn_y + 3.0, 6.5, btn_fill);
    canvas.stroke_circle((cx + 54) as f32, btn_y + 3.0, 6.5, 1.2, pal.outline);

    draw_led_dot(
        canvas,
        (cx + 72) as f32,
        btn_y - 4.0,
        3.0,
        LED_GREEN,
        led_active,
        pal,
    );

    let open_x = (cx + cw - 30) as f32;
    canvas.fill_circle(open_x, btn_y, 11.0, btn_fill);
    canvas.stroke_circle(open_x, btn_y, 11.0, 1.3, pal.outline);
}

#[allow(clippy::too_many_arguments)]
fn draw_dreamcast_back(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    ch: i32,
    slot_y: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    draw_deck_back_box(canvas, cx, 5, cw, ch, 14.0, pal);

    let lid_r = (mw as f32 * 0.44).min(86.0);
    canvas.stroke_circle(
        cx as f32 + cw as f32 * 0.5,
        slot_y as f32 + 12.0,
        lid_r,
        1.5,
        pal.detail_stroke(shift_color(DC_ALABASTER, -44)),
    );

    let vent_w = ((mx - cx) - 18).max(14);
    draw_vent_louvers(canvas, cx + 10, 11, vent_w, 3, 5, pal);
    draw_vent_louvers(canvas, cx + cw - 10 - vent_w, 11, vent_w, 3, 5, pal);
    draw_slot_cavity(canvas, mx, slot_y, mw, 4, 3.0, pal);
}

#[allow(clippy::too_many_arguments)]
fn draw_dreamcast_front(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    mx: i32,
    mw: i32,
    led_active: bool,
    pal: &ConsolePalette,
) {
    draw_front_lip_shell(canvas, cx, front_y, cw, front_h, 12.0, mx, mw, pal);

    canvas.fill_stroke_rounded_rect(
        cx + 22,
        front_y + 12,
        24,
        14,
        6.0,
        1.2,
        pal.tint(shift_color(DC_ALABASTER, -14)),
        pal.outline,
    );
    canvas.fill_stroke_rounded_rect(
        cx + cw - 46,
        front_y + 12,
        24,
        14,
        6.0,
        1.2,
        pal.tint(shift_color(DC_ALABASTER, -14)),
        pal.outline,
    );

    draw_led_triangle(
        canvas,
        cx + cw / 2,
        front_y + 14,
        7,
        10,
        DC_ORANGE_LED,
        led_active,
        pal,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_segacd_back(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    ch: i32,
    slot_y: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    draw_deck_back_box(canvas, cx, 5, cw, ch, 8.0, pal);

    let lid_r = (mw as f32 * 0.44).min(86.0);
    let lid_stroke = if pal.is_ink {
        pal.outline
    } else {
        shift_color(SEGACD_BLACK, 24)
    };
    canvas.stroke_circle(
        cx as f32 + cw as f32 * 0.5,
        slot_y as f32 + 12.0,
        lid_r,
        1.5,
        lid_stroke,
    );

    let side_w = ((mx - cx) - 18).max(14);
    draw_vent_louvers(canvas, cx + 10, 11, side_w, 3, 5, pal);
    draw_vent_louvers(canvas, mx + mw + 8, 11, side_w, 3, 5, pal);
    draw_slot_cavity(canvas, mx, slot_y, mw, 5, 2.5, pal);
}

#[allow(clippy::too_many_arguments)]
fn draw_segacd_front(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    mx: i32,
    mw: i32,
    led_active: bool,
    pal: &ConsolePalette,
) {
    draw_front_lip_shell(canvas, cx, front_y, cw, front_h, 6.0, mx, mw, pal);

    draw_led_dot(
        canvas,
        (cx + 24) as f32,
        (front_y + 18) as f32,
        3.2,
        LED_GREEN,
        led_active,
        pal,
    );
    draw_led_dot(
        canvas,
        (cx + 38) as f32,
        (front_y + 18) as f32,
        3.2,
        LED_RED,
        led_active,
        pal,
    );

    let trim_w = (cw * 46 / 100).max(96);
    let trim_x = cx + (cw - trim_w) / 2;
    let trim_y = front_y + 14;
    let blue_col = if pal.is_ink {
        pal.outline
    } else {
        SEGACD_BLUE_TRIM
    };
    let silver_col = if pal.is_ink {
        pal.outline.with_alpha(150)
    } else {
        SEGACD_SILVER_TRIM
    };
    canvas.fill_rounded_rect(trim_x, trim_y, trim_w, 4, 1.5, blue_col);
    canvas.fill_rounded_rect(trim_x + 10, trim_y + 6, trim_w - 20, 2, 1.0, silver_col);

    canvas.fill_stroke_rounded_rect(
        cx + cw - 42,
        front_y + 12,
        20,
        12,
        3.0,
        1.1,
        pal.tint(shift_color(SEGACD_BLACK, 18)),
        pal.outline,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_psp_back(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    ch: i32,
    slot_y: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    let trig_w = (cw * 18 / 100).max(46);
    draw_shoulder_triggers(canvas, cx, cw, trig_w, 16, 8.0, PSP_TRIGGER_SMOKE, pal);
    draw_deck_back_box(canvas, cx, 6, cw, ch, 20.0, pal);

    let trim_col = if pal.is_ink {
        pal.outline
    } else {
        PSP_SILVER_TRIM
    };
    canvas.fill_rect_blend(cx + 22, 10, cw - 44, 2, trim_col);
    draw_slot_cavity(canvas, mx, slot_y, mw, 4, 3.0, pal);
}

#[allow(clippy::too_many_arguments)]
fn draw_psp_front(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    mx: i32,
    mw: i32,
    led_active: bool,
    pal: &ConsolePalette,
) {
    draw_front_lip_shell(canvas, cx, front_y, cw, front_h, 14.0, mx, mw, pal);
    let trim_col = if pal.is_ink {
        pal.outline
    } else {
        PSP_SILVER_TRIM
    };
    canvas.fill_rect_blend(cx + 24, front_y + 6, cw - 48, 2, trim_col);
    canvas.fill_stroke_rounded_rect(
        cx + 36,
        front_y + 16,
        cw - 72,
        front_h - 18,
        8.0,
        1.1,
        pal.tint(Color::rgb(18, 20, 24)),
        pal.outline,
    );
    draw_led_dot(
        canvas,
        (cx + cw - 24) as f32,
        (front_y + 24) as f32,
        3.2,
        LED_GREEN,
        led_active,
        pal,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_tg16_back(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    ch: i32,
    slot_y: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    draw_deck_back_box(canvas, cx, 5, cw, ch, 7.0, pal);
    let vent_w = ((mx - cx) - 18).max(16);
    draw_vent_louvers(canvas, cx + 10, 10, vent_w, 4, 4, pal);
    draw_vent_louvers(canvas, mx + mw + 8, 10, vent_w, 4, 4, pal);
    canvas.fill_rect_blend(
        cx + 10,
        slot_y - 10,
        cw - 20,
        3,
        if pal.is_ink { pal.outline } else { TG16_ORANGE },
    );
    draw_slot_cavity(canvas, mx, slot_y, mw, 4, 2.0, pal);
}

#[allow(clippy::too_many_arguments)]
fn draw_tg16_front(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    mx: i32,
    mw: i32,
    led_active: bool,
    pal: &ConsolePalette,
) {
    draw_front_lip_shell(canvas, cx, front_y, cw, front_h, 6.0, mx, mw, pal);
    canvas.fill_rect_blend(
        cx + 10,
        front_y + 7,
        cw - 20,
        4,
        if pal.is_ink { pal.outline } else { TG16_ORANGE },
    );
    draw_slider_switch(
        canvas,
        cx + 22,
        front_y + 16,
        22,
        11,
        led_active,
        Color::rgb(68, 72, 82),
        pal,
    );
    draw_led_dot(
        canvas,
        (cx + 54) as f32,
        (front_y + 22) as f32,
        3.2,
        LED_AMBER_RED,
        led_active,
        pal,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_gg_back(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    ch: i32,
    slot_y: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    draw_deck_back_box(canvas, cx, 5, cw, ch, 22.0, pal);
    draw_slot_cavity(canvas, mx, slot_y, mw, 5, 3.0, pal);
}

#[allow(clippy::too_many_arguments)]
fn draw_gg_front(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    mx: i32,
    mw: i32,
    led_active: bool,
    pal: &ConsolePalette,
) {
    draw_front_lip_shell(canvas, cx, front_y, cw, front_h, 14.0, mx, mw, pal);
    draw_led_dot(
        canvas,
        (cx + 26) as f32,
        (front_y + 20) as f32,
        3.2,
        LED_RED,
        led_active,
        pal,
    );

    let pip_start = cx + cw / 2 - 18;
    for (idx, col) in GG_RGB_PIPS.iter().enumerate() {
        let px = pip_start + idx as i32 * 14;
        let pip_col = if pal.is_ink { pal.outline } else { *col };
        canvas.fill_stroke_rounded_rect(px, front_y + 16, 10, 6, 2.0, 0.9, pip_col, pal.outline);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_ngpc_back(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    ch: i32,
    slot_y: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    draw_deck_back_box(canvas, cx, 5, cw, ch, 18.0, pal);
    canvas.fill_rect_blend(
        cx + 18,
        9,
        cw - 36,
        2,
        if pal.is_ink { pal.outline } else { NGPC_SILVER },
    );
    canvas.stroke_circle((cx + 22) as f32, 16.0, 4.0, 1.3, pal.outline);
    draw_slot_cavity(canvas, mx, slot_y, mw, 4, 3.0, pal);
}

#[allow(clippy::too_many_arguments)]
fn draw_ngpc_front(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    mx: i32,
    mw: i32,
    led_active: bool,
    pal: &ConsolePalette,
) {
    draw_front_lip_shell(canvas, cx, front_y, cw, front_h, 10.0, mx, mw, pal);
    canvas.fill_rect_blend(
        cx + 20,
        front_y + 6,
        cw - 40,
        2,
        if pal.is_ink { pal.outline } else { NGPC_SILVER },
    );
    draw_led_dot(
        canvas,
        (cx + cw - 24) as f32,
        (front_y + 22) as f32,
        3.2,
        LED_GREEN,
        led_active,
        pal,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_ws_back(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    ch: i32,
    slot_y: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    draw_deck_back_box(canvas, cx, 5, cw, ch, 14.0, pal);
    canvas.fill_stroke_rounded_rect(
        cx + 12,
        3,
        18,
        6,
        2.0,
        1.0,
        pal.tint(shift_color(WS_PEARL_BLUE, -28)),
        pal.outline,
    );
    draw_slot_cavity(canvas, mx, slot_y, mw, 3, 2.5, pal);
}

#[allow(clippy::too_many_arguments)]
fn draw_ws_front(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    mx: i32,
    mw: i32,
    led_active: bool,
    pal: &ConsolePalette,
) {
    draw_front_lip_shell(canvas, cx, front_y, cw, front_h, 10.0, mx, mw, pal);
    draw_slider_switch(
        canvas,
        cx + 22,
        front_y + 12,
        18,
        9,
        true,
        shift_color(WS_PEARL_BLUE, -24),
        pal,
    );
    draw_led_dot(
        canvas,
        (cx + cw - 24) as f32,
        (front_y + 20) as f32,
        3.2,
        LED_GREEN,
        led_active,
        pal,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_mvs_back(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    ch: i32,
    slot_y: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    draw_deck_back_box(canvas, cx, 4, cw, ch, 6.0, pal);
    canvas.fill_rect_blend(
        cx + 14,
        10,
        cw - 28,
        2,
        if pal.is_ink { pal.outline } else { MVS_GOLD },
    );
    draw_slot_cavity(canvas, mx, slot_y, mw, 8, 3.0, pal);
}

#[allow(clippy::too_many_arguments)]
fn draw_mvs_front(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    mx: i32,
    mw: i32,
    led_active: bool,
    pal: &ConsolePalette,
) {
    draw_front_lip_shell(canvas, cx, front_y, cw, front_h, 5.0, mx, mw, pal);
    canvas.fill_rect_blend(
        cx + 14,
        front_y + 7,
        cw - 28,
        3,
        if pal.is_ink { pal.outline } else { MVS_GOLD },
    );
    draw_slider_switch(
        canvas,
        cx + 24,
        front_y + 16,
        10,
        22,
        true,
        Color::rgb(78, 82, 92),
        pal,
    );
    draw_led_dot(
        canvas,
        (cx + cw - 26) as f32,
        (front_y + 22) as f32,
        3.6,
        LED_RED,
        led_active,
        pal,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_pico_back(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    ch: i32,
    slot_y: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    draw_deck_back_box(canvas, cx, 4, cw, ch, 12.0, pal);
    draw_slot_cavity(canvas, mx, slot_y, mw, 4, 3.0, pal);
}

#[allow(clippy::too_many_arguments)]
fn draw_pico_front(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    mx: i32,
    mw: i32,
    led_active: bool,
    pal: &ConsolePalette,
) {
    draw_front_lip_shell(canvas, cx, front_y, cw, front_h, 8.0, mx, mw, pal);
    let dot_start = cx + 24;
    for (idx, col) in PICO_RAINBOW.iter().enumerate() {
        let px = dot_start + idx as i32 * 14;
        let dot_col = if pal.is_ink { pal.outline } else { *col };
        canvas.fill_circle((px + 4) as f32, (front_y + 20) as f32, 3.8, dot_col);
    }
    draw_led_dot(
        canvas,
        (cx + cw - 24) as f32,
        (front_y + 20) as f32,
        3.6,
        PICO_MINT_LED,
        led_active,
        pal,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_generic_back(
    canvas: &mut PixelCanvas,
    cx: i32,
    cw: i32,
    ch: i32,
    slot_y: i32,
    mx: i32,
    mw: i32,
    pal: &ConsolePalette,
) {
    draw_deck_back_box(canvas, cx, 4, cw, ch, 10.0, pal);
    draw_slot_cavity(canvas, mx, slot_y, mw, 5, 3.0, pal);
}

#[allow(clippy::too_many_arguments)]
fn draw_generic_front(
    canvas: &mut PixelCanvas,
    cx: i32,
    front_y: i32,
    cw: i32,
    front_h: i32,
    mx: i32,
    mw: i32,
    led_active: bool,
    pal: &ConsolePalette,
) {
    draw_front_lip_shell(canvas, cx, front_y, cw, front_h, 6.0, mx, mw, pal);
    draw_vent_louvers(canvas, cx + 18, front_y + 13, 34, 4, 5, pal);
    draw_led_dot(
        canvas,
        (cx + cw - 24) as f32,
        (front_y + 20) as f32,
        3.5,
        pal.theme_led,
        led_active,
        pal,
    );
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
}
