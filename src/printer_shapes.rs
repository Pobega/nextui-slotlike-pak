use image::RgbaImage;

use crate::cart_renderer::{
    annulus_coverage, sample_area_box, sample_bilinear, shift_color, PixelCanvas, RenderedCart,
};
use crate::sdl::Color;
use crate::svg_assets::{apply_tokens, color_hex, render_svg_to_rgba};
use crate::theme::{LayoutMode, Theme};

const PRINTER_BACK_SVG: &str = include_str!("../assets/svg/printer/sl80_back.svg");
const PRINTER_FRONT_SVG: &str = include_str!("../assets/svg/printer/sl80_front.svg");
const DECK_SVG_W: f32 = 608.0;
const DECK_SVG_H: f32 = 136.0;

const MIN_DECK_W: i32 = 360;
const MAX_DECK_W: i32 = 840;
const MIN_DECK_H: i32 = 90;
const MAX_DECK_H: i32 = 184;
const DECK_W_FRAC: f32 = 0.84;
const DECK_H_FRAC: f32 = 0.272;
const SLOT_X_FRAC: f32 = 182.0 / DECK_SVG_W;
const SLOT_W_FRAC: f32 = 244.0 / DECK_SVG_W;
const SLOT_Y_FRAC: f32 = 20.0 / DECK_SVG_H;
const SLOT_H_FRAC: f32 = 12.0 / DECK_SVG_H;
const SEAM_Y_FRAC: f32 = 22.0 / DECK_SVG_H;
const LCD_X_FRAC: f32 = 46.0 / DECK_SVG_W;
const LCD_Y_FRAC: f32 = 39.0 / DECK_SVG_H;
const LCD_W_FRAC: f32 = 240.0 / DECK_SVG_W;
const LCD_H_FRAC: f32 = 42.0 / DECK_SVG_H;
const KEY_ONLINE_X_FRAC: f32 = 394.0 / DECK_SVG_W;
const KEY_FEED_X_FRAC: f32 = 452.0 / DECK_SVG_W;
const KEY_CUT_X_FRAC: f32 = 510.0 / DECK_SVG_W;
const KEY_Y_FRAC: f32 = 42.0 / DECK_SVG_H;
const KEY_W_FRAC: f32 = 50.0 / DECK_SVG_W;
const KEY_H_FRAC: f32 = 36.0 / DECK_SVG_H;
const APRON_Y_SVG: f32 = 95.0;
const APRON_Y_FRAC: f32 = APRON_Y_SVG / DECK_SVG_H;
const BROWSE_PEEK_STAGE_FRAC: f32 = 0.22;
const MAX_STICKER_STAGE_FRAC: f32 = 0.62;

const PLATEN_REAR_BEIGE: Color = Color::rgb(214, 206, 188);
const PLATEN_FRONT_BEIGE: Color = Color::rgb(224, 218, 202);
const PLATEN_RIM: Color = Color::rgb(244, 240, 228);
const PLATEN_APRON: Color = Color::rgb(198, 190, 174);
const PLATEN_OUTLINE: Color = Color::rgb(118, 112, 100);
const PLATEN_RIB: Color = Color::rgb(154, 148, 134);
const PLATEN_APRON_RULE: Color = Color::rgb(148, 142, 130);
const PLATEN_SLOT: Color = Color::rgb(24, 26, 30);
const PLATEN_BAIL: Color = Color::rgb(186, 190, 196);
const PLATEN_ROLLER: Color = Color::rgb(46, 50, 56);
const PLATEN_TEAR_SHIELD: Color = Color::rgb(52, 60, 70);
const PLATEN_KNOB: Color = Color::rgb(64, 68, 76);
const PLATEN_KNOB_OUTLINE: Color = Color::rgb(28, 30, 34);
const PLATEN_KNOB_RIDGE: Color = Color::rgb(96, 102, 112);
const PLATEN_KNOB_SHAFT: Color = Color::rgb(166, 162, 152);
const PLATEN_FASCIA_BG: Color = Color::rgb(44, 48, 54);
const PLATEN_FASCIA_BORDER: Color = Color::rgb(146, 140, 128);
const PLATEN_LCD_BG: Color = Color::rgb(22, 32, 28);
const PLATEN_LCD_BORDER: Color = Color::rgb(72, 80, 86);
const PLATEN_KEY_SHADOW: Color = Color::rgb(28, 31, 36);

const CARRIER_PAPER: Color = Color::rgb(245, 242, 234);
const CARRIER_INK_PAPER: Color = Color::rgb(242, 238, 228);
const CARRIER_BORDER_DARK: Color = Color::rgb(198, 194, 184);
const CARRIER_BORDER_INK: Color = Color::rgb(38, 38, 42);
const DIECUT_EDGE: Color = Color::rgba(26, 28, 34, 110);

/// Responsive layout metrics for the off-screen retro platen Label Printer workbench across all resolutions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrinterDeckLayout {
    pub deck_x: i32,
    pub deck_y: i32,
    pub deck_w: i32,
    pub deck_h: i32,
    pub slot_x: i32,
    pub slot_y: i32,
    pub slot_w: i32,
    pub slot_h: i32,
    pub seam_y: i32,
    pub lcd_x: i32,
    pub lcd_y: i32,
    pub lcd_w: i32,
    pub lcd_h: i32,
    pub key_online_x: i32,
    pub key_feed_x: i32,
    pub key_cut_x: i32,
    pub key_y: i32,
    pub key_w: i32,
    pub key_h: i32,
    pub apron_y: i32,
    pub sticker_w: i32,
    pub sticker_h: i32,
    pub browse_visible_h: i32,
    pub cart_cx: i32,
    pub cart_cy: i32,
    pub cart_w: i32,
    pub cart_h: i32,
    pub swatch_cx: i32,
    pub swatch_y: i32,
    pub swatch_step: i32,
    pub swatch_r: i32,
}

impl PrinterDeckLayout {
    #[allow(clippy::too_many_arguments)]
    pub fn compute(
        screen_w: i32,
        screen_h: i32,
        header_h: i32,
        footer_h: i32,
        cart_aspect: f32,
        cart_rel_scale: f32,
        label_nw: f32,
        label_nh: f32,
    ) -> Self {
        let safe_aspect = cart_aspect.clamp(0.45, 1.8);
        let safe_nw = label_nw.clamp(0.20, 0.96);
        let safe_nh = label_nh.clamp(0.20, 0.96);
        let top_start = header_h + 2;

        let min_apron_h = footer_h.max(24) as f32;
        let min_deck_h =
            ((min_apron_h * DECK_SVG_H / (DECK_SVG_H - APRON_Y_SVG)).ceil() as i32).max(MIN_DECK_H);
        let max_deck_h_stage = (((screen_h - top_start - 148) as f32 * DECK_SVG_H
            / (DECK_SVG_H - 20.0))
            .floor() as i32)
            .max(min_deck_h);

        let deck_h = ((screen_h as f32 * DECK_H_FRAC).round() as i32)
            .clamp(min_deck_h, MAX_DECK_H)
            .min(max_deck_h_stage);
        let deck_w = ((screen_w as f32 * DECK_W_FRAC).round() as i32)
            .clamp(MIN_DECK_W, MAX_DECK_W)
            .min(screen_w - 16);
        let deck_x = (screen_w - deck_w) / 2;
        let deck_y = screen_h - deck_h;

        let slot_x = deck_x + (deck_w as f32 * SLOT_X_FRAC).round() as i32;
        let slot_y = deck_y + (deck_h as f32 * SLOT_Y_FRAC).round() as i32;
        let slot_w = (deck_w as f32 * SLOT_W_FRAC).round() as i32;
        let slot_h = ((deck_h as f32 * SLOT_H_FRAC).round() as i32).max(7);
        let seam_y = deck_y + (deck_h as f32 * SEAM_Y_FRAC).round() as i32;

        let lcd_x = deck_x + (deck_w as f32 * LCD_X_FRAC).round() as i32;
        let lcd_y = deck_y + (deck_h as f32 * LCD_Y_FRAC).round() as i32;
        let lcd_w = (deck_w as f32 * LCD_W_FRAC).round() as i32;
        let lcd_h = (deck_h as f32 * LCD_H_FRAC).round() as i32;

        let key_online_x = deck_x + (deck_w as f32 * KEY_ONLINE_X_FRAC).round() as i32;
        let key_feed_x = deck_x + (deck_w as f32 * KEY_FEED_X_FRAC).round() as i32;
        let key_cut_x = deck_x + (deck_w as f32 * KEY_CUT_X_FRAC).round() as i32;
        let key_y = deck_y + (deck_h as f32 * KEY_Y_FRAC).round() as i32;
        let key_w = (deck_w as f32 * KEY_W_FRAC).round() as i32;
        let key_h = (deck_h as f32 * KEY_H_FRAC).round() as i32;
        let apron_y = deck_y + (deck_h as f32 * APRON_Y_FRAC).round() as i32;

        let vertical_stage = (slot_y - top_start).max(140);
        let browse_gap =
            ((vertical_stage as f32 * BROWSE_PEEK_STAGE_FRAC).round() as i32).clamp(40, 108);
        let cart_top_min = top_start + 2;
        let cart_bottom_max = (slot_y - browse_gap - 6).max(cart_top_min + 72);
        let cart_budget_h = (cart_bottom_max - cart_top_min).max(72);
        let mut cart_h = ((cart_budget_h as f32 * 0.98 * cart_rel_scale.clamp(0.92, 1.08)).round()
            as i32)
            .clamp(68, cart_budget_h);
        let mut cart_w = (cart_h as f32 * safe_aspect).round() as i32;
        let max_cart_w = (screen_w - 36).max(80);
        if cart_w > max_cart_w {
            cart_w = max_cart_w;
            cart_h = (cart_w as f32 / safe_aspect).round().max(56.0) as i32;
        }
        let cart_cx = screen_w / 2;
        let cart_cy = cart_top_min + cart_budget_h / 2;

        let mut sticker_w = (cart_w as f32 * safe_nw).round().max(48.0) as i32;
        let mut sticker_h = (cart_h as f32 * safe_nh).round().max(40.0) as i32;
        let max_sticker_w = (slot_w - 22).max(48);
        let max_sticker_h =
            ((vertical_stage as f32 * MAX_STICKER_STAGE_FRAC).round() as i32).max(64);
        if sticker_w > max_sticker_w {
            let scale = max_sticker_w as f32 / sticker_w as f32;
            sticker_w = max_sticker_w;
            sticker_h = (sticker_h as f32 * scale).round().max(36.0) as i32;
        }
        if sticker_h > max_sticker_h {
            let scale = max_sticker_h as f32 / sticker_h as f32;
            sticker_h = max_sticker_h;
            sticker_w = (sticker_w as f32 * scale).round().max(40.0) as i32;
        }
        let cart_bottom = cart_cy + cart_h / 2;
        let browse_visible_h = (slot_y - cart_bottom - 6).max(32).min(sticker_h);

        let swatch_cx = lcd_x + lcd_w / 2;
        let swatch_y = lcd_y + (lcd_h * 7) / 10;
        let swatch_step = ((lcd_w - 24) / 7).clamp(11, 22);
        let swatch_r = if lcd_h >= 40 { 5 } else { 4 };

        Self {
            deck_x,
            deck_y,
            deck_w,
            deck_h,
            slot_x,
            slot_y,
            slot_w,
            slot_h,
            seam_y,
            lcd_x,
            lcd_y,
            lcd_w,
            lcd_h,
            key_online_x,
            key_feed_x,
            key_cut_x,
            key_y,
            key_w,
            key_h,
            apron_y,
            sticker_w,
            sticker_h,
            browse_visible_h,
            cart_cx,
            cart_cy,
            cart_w,
            cart_h,
            swatch_cx,
            swatch_y,
            swatch_step,
            swatch_r,
        }
    }
}

struct PrinterPalette {
    rear_body: Color,
    front_body: Color,
    rim: Color,
    apron: Color,
    outline: Color,
    rib: Color,
    apron_rule: Color,
    slot: Color,
    bail: Color,
    roller: Color,
    tear_shield: Color,
    tear_opacity: &'static str,
    knob: Color,
    knob_outline: Color,
    knob_ridge: Color,
    knob_shaft: Color,
    fascia_bg: Color,
    fascia_border: Color,
    lcd_bg: Color,
    lcd_border: Color,
    key_shadow: Color,
    outline_w: &'static str,
    roller_stroke: &'static str,
    lcd_stroke: &'static str,
}

fn palette_for_theme(theme: &Theme) -> PrinterPalette {
    if theme.layout == LayoutMode::EditorialInk {
        let paper = if theme.console_body.a > 0 {
            theme.console_body
        } else {
            CARRIER_INK_PAPER
        };
        let ink = if theme.console_outline.a > 0 {
            theme.console_outline
        } else {
            CARRIER_BORDER_INK
        };
        let accent = theme.resolved_accent(Color::rgb(217, 56, 41));
        return PrinterPalette {
            rear_body: paper,
            front_body: paper,
            rim: paper,
            apron: paper,
            outline: ink,
            rib: ink,
            apron_rule: ink,
            slot: ink,
            bail: paper,
            roller: accent,
            tear_shield: paper,
            tear_opacity: "0.0",
            knob: paper,
            knob_outline: ink,
            knob_ridge: ink,
            knob_shaft: paper,
            fascia_bg: paper,
            fascia_border: ink,
            lcd_bg: ink,
            lcd_border: ink,
            key_shadow: ink,
            outline_w: "2.2",
            roller_stroke: "1",
            lcd_stroke: "0",
        };
    }
    PrinterPalette {
        rear_body: PLATEN_REAR_BEIGE,
        front_body: PLATEN_FRONT_BEIGE,
        rim: PLATEN_RIM,
        apron: PLATEN_APRON,
        outline: PLATEN_OUTLINE,
        rib: PLATEN_RIB,
        apron_rule: PLATEN_APRON_RULE,
        slot: PLATEN_SLOT,
        bail: PLATEN_BAIL,
        roller: PLATEN_ROLLER,
        tear_shield: PLATEN_TEAR_SHIELD,
        tear_opacity: "0.82",
        knob: PLATEN_KNOB,
        knob_outline: PLATEN_KNOB_OUTLINE,
        knob_ridge: PLATEN_KNOB_RIDGE,
        knob_shaft: PLATEN_KNOB_SHAFT,
        fascia_bg: PLATEN_FASCIA_BG,
        fascia_border: PLATEN_FASCIA_BORDER,
        lcd_bg: PLATEN_LCD_BG,
        lcd_border: PLATEN_LCD_BORDER,
        key_shadow: PLATEN_KEY_SHADOW,
        outline_w: "1.5",
        roller_stroke: "0",
        lcd_stroke: "1",
    }
}

fn render_printer_layer(
    svg_template: &str,
    layout: &PrinterDeckLayout,
    theme: &Theme,
) -> RenderedCart {
    let pal = palette_for_theme(theme);
    let deck_w = layout.deck_w.max(1);
    let deck_h = layout.deck_h.max(1);

    let rear_body_hex = color_hex(pal.rear_body);
    let front_body_hex = color_hex(pal.front_body);
    let rim_hex = color_hex(pal.rim);
    let apron_hex = color_hex(pal.apron);
    let outline_hex = color_hex(pal.outline);
    let rib_hex = color_hex(pal.rib);
    let apron_rule_hex = color_hex(pal.apron_rule);
    let slot_hex = color_hex(pal.slot);
    let bail_hex = color_hex(pal.bail);
    let roller_hex = color_hex(pal.roller);
    let tear_shield_hex = color_hex(pal.tear_shield);
    let knob_hex = color_hex(pal.knob);
    let knob_outline_hex = color_hex(pal.knob_outline);
    let knob_ridge_hex = color_hex(pal.knob_ridge);
    let knob_shaft_hex = color_hex(pal.knob_shaft);
    let fascia_bg_hex = color_hex(pal.fascia_bg);
    let fascia_border_hex = color_hex(pal.fascia_border);
    let lcd_bg_hex = color_hex(pal.lcd_bg);
    let lcd_border_hex = color_hex(pal.lcd_border);
    let key_shadow_hex = color_hex(pal.key_shadow);

    let svg = apply_tokens(
        svg_template,
        &[
            ("REAR_BODY", &rear_body_hex),
            ("FRONT_BODY", &front_body_hex),
            ("RIM", &rim_hex),
            ("APRON", &apron_hex),
            ("OUTLINE_COLOR", &outline_hex),
            ("OUTLINE_W", pal.outline_w),
            ("RIB", &rib_hex),
            ("APRON_RULE", &apron_rule_hex),
            ("SLOT", &slot_hex),
            ("BAIL", &bail_hex),
            ("ROLLER", &roller_hex),
            ("ROLLER_STROKE", pal.roller_stroke),
            ("TEAR_SHIELD", &tear_shield_hex),
            ("TEAR_OPACITY", pal.tear_opacity),
            ("KNOB", &knob_hex),
            ("KNOB_OUTLINE", &knob_outline_hex),
            ("KNOB_RIDGE", &knob_ridge_hex),
            ("KNOB_SHAFT", &knob_shaft_hex),
            ("FASCIA_BG", &fascia_bg_hex),
            ("FASCIA_BORDER", &fascia_border_hex),
            ("LCD_BG", &lcd_bg_hex),
            ("LCD_BORDER", &lcd_border_hex),
            ("LCD_STROKE", pal.lcd_stroke),
            ("KEY_SHADOW", &key_shadow_hex),
        ],
    );

    let rgba = render_svg_to_rgba(&svg, deck_w as u32, deck_h as u32, false)
        .unwrap_or_else(|| vec![0u8; (deck_w * deck_h * 4) as usize]);

    RenderedCart {
        width: deck_w,
        height: deck_h,
        rgba,
    }
}

/// Renders the rear platen deck layer (housing, cooling ribs, knurled side wheel, platen cavity & bail) drawn behind emerging stickers.
pub fn render_printer_back(layout: &PrinterDeckLayout, theme: &Theme) -> RenderedCart {
    render_printer_layer(PRINTER_BACK_SVG, layout, theme)
}

/// Renders the front platen bezel layer (smoked tear shield, console fascia, LCD bezel & lower apron) drawn over emerging stickers.
pub fn render_printer_front(layout: &PrinterDeckLayout, theme: &Theme) -> RenderedCart {
    render_printer_layer(PRINTER_FRONT_SVG, layout, theme)
}

/// Renders an extruded die-cut sticker sheet (rectangular or circular optical disc)
/// with or without the off-white perforated thermal backing carrier.
pub fn render_sticker_sheet(
    art: &RgbaImage,
    width: i32,
    height: i32,
    circular: bool,
    with_carrier: bool,
    is_ink: bool,
) -> RenderedCart {
    let w = width.max(24);
    let h = height.max(24);
    let mut canvas = PixelCanvas::new(w, h);

    if with_carrier {
        let paper = if is_ink {
            CARRIER_INK_PAPER
        } else {
            CARRIER_PAPER
        };
        let border = if is_ink {
            CARRIER_BORDER_INK
        } else {
            CARRIER_BORDER_DARK
        };
        canvas.fill_rounded_rect(0, 0, w, h, 4.0, border);
        canvas.fill_rounded_rect(1, 1, w - 2, h - 2, 3.0, paper);

        // Perforated thermal feed strip ticks near the bottom tear edge
        let tear_y = h - 5;
        let mut px = 5;
        while px + 4 < w - 4 {
            canvas.fill_rounded_rect(px, tear_y, 3, 2, 0.5, shift_color(border, -10));
            px += 7;
        }
    }

    let pad = if with_carrier {
        ((w.min(h) as f32 * 0.09).round() as i32).clamp(4, 10)
    } else {
        1
    };
    let bottom_pad = if with_carrier { pad + 4 } else { 1 };
    let art_w = (w - pad * 2).max(12);
    let art_h = (h - pad - bottom_pad).max(12);

    if circular {
        draw_circular_sticker(&mut canvas, art, w, h, pad, bottom_pad, with_carrier);
    } else {
        draw_rectangular_sticker(&mut canvas, art, pad, pad, art_w, art_h);
    }

    RenderedCart {
        width: w,
        height: h,
        rgba: canvas.data,
    }
}

fn draw_rectangular_sticker(
    canvas: &mut PixelCanvas,
    art: &RgbaImage,
    dst_x: i32,
    dst_y: i32,
    dst_w: i32,
    dst_h: i32,
) {
    let src = art.as_raw();
    let src_w = art.width().max(1);
    let src_h = art.height().max(1);

    let scale_x = dst_w as f32 / src_w as f32;
    let scale_y = dst_h as f32 / src_h as f32;
    let cover_scale = scale_x.max(scale_y);
    let vis_w = dst_w as f32 / cover_scale;
    let vis_h = dst_h as f32 / cover_scale;
    let src_ox = (src_w as f32 - vis_w) * 0.5;
    let src_oy = (src_h as f32 - vis_h) * 0.5;
    let downscale = 1.0 / cover_scale;
    let radius = 3.5;

    for dy in 0..dst_h {
        let sy = src_oy + (dy as f32 + 0.5) / cover_scale;
        for dx in 0..dst_w {
            let edge_cov = rect_aa_coverage(
                dx as f32 + 0.5,
                dy as f32 + 0.5,
                dst_w as f32,
                dst_h as f32,
                radius,
            );
            if edge_cov <= 0.0 {
                continue;
            }
            let sx = src_ox + (dx as f32 + 0.5) / cover_scale;
            let sample = sample_sticker_px(src, src_w, src_h, sx, sy, downscale);
            let out_a = ((sample.a as f32) * edge_cov).round() as u8;
            if out_a > 0 {
                canvas.blend_px(
                    dst_x + dx,
                    dst_y + dy,
                    Color::rgba(sample.r, sample.g, sample.b, out_a),
                );
            }
        }
    }

    // Crisp hairline die-cut edge outline
    for dy in 0..dst_h {
        for dx in 0..dst_w {
            let on_edge = dx == 0 || dx == dst_w - 1 || dy == 0 || dy == dst_h - 1;
            if on_edge {
                let cov = rect_aa_coverage(
                    dx as f32 + 0.5,
                    dy as f32 + 0.5,
                    dst_w as f32,
                    dst_h as f32,
                    radius,
                );
                if cov > 0.35 {
                    canvas.blend_px(dst_x + dx, dst_y + dy, DIECUT_EDGE);
                }
            }
        }
    }
}

fn draw_circular_sticker(
    canvas: &mut PixelCanvas,
    art: &RgbaImage,
    w: i32,
    h: i32,
    pad: i32,
    bottom_pad: i32,
    with_carrier: bool,
) {
    let src = art.as_raw();
    let src_w = art.width().max(1);
    let src_h = art.height().max(1);

    let avail_w = (w - pad * 2).max(12) as f32;
    let avail_h = (h - pad - bottom_pad).max(12) as f32;
    let r_outer = avail_w.min(avail_h) * 0.5;
    let r_hole = (r_outer * 0.145).max(3.0);
    let cx = w as f32 * 0.5;
    let cy = pad as f32 + avail_h * 0.5;

    let diam = r_outer * 2.0;
    let cover_scale = (diam / src_w as f32).max(diam / src_h as f32);
    let downscale = 1.0 / cover_scale;

    for py in 0..h {
        let dy = py as f32 + 0.5 - cy;
        for px in 0..w {
            let dx = px as f32 + 0.5 - cx;
            let dist = (dx * dx + dy * dy).sqrt();
            let ring_cov = annulus_coverage(dist, r_hole, r_outer);
            if ring_cov <= 0.0 {
                continue;
            }
            let sx = src_w as f32 * 0.5 + dx / cover_scale;
            let sy = src_h as f32 * 0.5 + dy / cover_scale;
            let sample = sample_sticker_px(src, src_w, src_h, sx, sy, downscale);
            let out_a = ((sample.a as f32) * ring_cov).round() as u8;
            if out_a > 0 {
                canvas.blend_px(px, py, Color::rgba(sample.r, sample.g, sample.b, out_a));
            }
            if with_carrier && ((dist - r_outer).abs() <= 0.7 || (dist - r_hole).abs() <= 0.7) {
                canvas.blend_px(px, py, DIECUT_EDGE);
            }
        }
    }
}

fn sample_sticker_px(src: &[u8], w: u32, h: u32, sx: f32, sy: f32, downscale: f32) -> Color {
    let clamped_x = sx.clamp(0.0, (w - 1) as f32);
    let clamped_y = sy.clamp(0.0, (h - 1) as f32);
    if downscale > 1.25 {
        sample_area_box(src, w, h, clamped_x, clamped_y, downscale)
    } else {
        sample_bilinear(src, w, h, clamped_x, clamped_y)
    }
}

fn rect_aa_coverage(x: f32, y: f32, w: f32, h: f32, radius: f32) -> f32 {
    let r = radius.min(w * 0.5).min(h * 0.5);
    let px = (x - w * 0.5).abs() - (w * 0.5 - r);
    let py = (y - h * 0.5).abs() - (h * 0.5 - r);
    let ox = px.max(0.0);
    let oy = py.max(0.0);
    let outside = (ox * ox + oy * oy).sqrt();
    let inside = px.max(py).min(0.0);
    let sdf = outside + inside - r;
    (0.5 - sdf).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppearanceMode;
    use crate::theme::ThemeRegistry;
    use image::Rgba;

    #[test]
    fn printer_deck_layout_never_overlaps_across_handheld_resolutions() {
        let resolutions = [
            (480, 320),
            (720, 480),
            (1080, 720),
            (640, 480),
            (720, 720),
            (1024, 768),
            (1280, 720),
        ];
        let footer_h = 26;
        for (w, h) in resolutions {
            for cart_aspect in [0.68, 0.80, 0.88, 1.38, 1.72] {
                for (nw, nh) in [(0.49, 0.455), (0.76, 0.52), (0.86, 0.86)] {
                    let l =
                        PrinterDeckLayout::compute(w, h, 42, footer_h, cart_aspect, 1.0, nw, nh);
                    assert!(
                        l.deck_x >= 0 && l.deck_x + l.deck_w <= w,
                        "{w}x{h} deck x overflow"
                    );
                    assert_eq!(l.deck_y + l.deck_h, h, "{w}x{h} deck not flush to bottom");
                    assert!(
                        l.apron_y <= h - footer_h,
                        "{w}x{h} deck apron footer clearance violation"
                    );
                    assert!(
                        l.slot_x >= l.deck_x && l.slot_x + l.slot_w <= l.deck_x + l.deck_w,
                        "{w}x{h} slot outside deck"
                    );
                    assert!(l.sticker_w <= l.slot_w, "{w}x{h} sticker wider than slot");
                    assert!(
                        l.lcd_x + l.lcd_w < l.key_online_x,
                        "{w}x{h} lcd overlaps online key"
                    );

                    let cart_top = l.cart_cy - l.cart_h / 2;
                    let cart_bottom = l.cart_cy + l.cart_h / 2;
                    let sticker_browse_top = l.slot_y - l.browse_visible_h;
                    assert!(cart_top >= 44, "{w}x{h} cart overlaps header: {cart_top}");
                    assert!(
                        cart_bottom <= sticker_browse_top,
                        "{w}x{h} cart ({cart_bottom}) overlaps browsing sticker ({sticker_browse_top})"
                    );
                }
            }
        }
    }

    #[test]
    fn printer_body_and_sticker_sheets_render_across_themes() {
        let reg = ThemeRegistry::builtin_only();
        let layout = PrinterDeckLayout::compute(720, 480, 42, 26, 0.80, 1.0, 0.78, 0.86);

        let dark_theme = reg.get(0).resolved_for_appearance(AppearanceMode::Dark);
        let light_theme = reg.get(0).resolved_for_appearance(AppearanceMode::Light);
        let ink_theme = reg
            .themes()
            .iter()
            .find(|t| t.layout == LayoutMode::EditorialInk)
            .expect("EditorialInk theme exists")
            .resolved_for_appearance(AppearanceMode::Light);

        let back_dark = render_printer_back(&layout, &dark_theme);
        let back_light = render_printer_back(&layout, &light_theme);
        let back_ink = render_printer_back(&layout, &ink_theme);
        let front_dark = render_printer_front(&layout, &dark_theme);
        let front_ink = render_printer_front(&layout, &ink_theme);

        assert_eq!(
            (back_dark.width, back_dark.height),
            (layout.deck_w, layout.deck_h)
        );
        assert_eq!(
            (front_dark.width, front_dark.height),
            (layout.deck_w, layout.deck_h)
        );
        assert_eq!(back_dark.rgba, back_light.rgba);
        assert_ne!(back_dark.rgba, back_ink.rgba);
        assert_ne!(front_dark.rgba, front_ink.rgba);
        assert!(back_dark
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .any(|px| px[3] > 200));
        assert!(front_dark
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .any(|px| px[3] > 200));
        // Top-left corner of front layer above housing remains transparent
        assert_eq!(front_dark.rgba[3], 0);

        let art = RgbaImage::from_pixel(64, 64, Rgba([220, 70, 50, 255]));
        let rect_carrier = render_sticker_sheet(&art, 96, 80, false, true, false);
        let rect_peeled = render_sticker_sheet(&art, 96, 80, false, false, false);
        let disc_carrier = render_sticker_sheet(&art, 96, 96, true, true, false);
        let disc_peeled = render_sticker_sheet(&art, 96, 96, true, false, false);

        assert_ne!(rect_carrier.rgba, rect_peeled.rgba);
        assert_ne!(disc_carrier.rgba, disc_peeled.rgba);
        // Corner of peeled circular sticker should be transparent
        assert_eq!(disc_peeled.rgba[3], 0);
        // Corner of carrier sheet should be opaque paper
        assert_eq!(
            disc_carrier.rgba[4 * 2 * (disc_carrier.width as usize) + 8 + 3],
            255
        );
    }
}
