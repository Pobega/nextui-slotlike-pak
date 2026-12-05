use image::RgbaImage;

use crate::cart_renderer::{
    annulus_coverage, sample_area_box, sample_bilinear, shift_color, PixelCanvas, RenderedCart,
};
use crate::sdl::Color;
use crate::theme::{LayoutMode, Theme};

const MIN_DECK_W: i32 = 280;
const MAX_DECK_W: i32 = 560;
const MIN_DECK_H: i32 = 60;
const MAX_DECK_H: i32 = 92;
const DECK_W_FRAC: f32 = 0.62;
const DECK_H_FRAC: f32 = 0.138;
const DECK_BOTTOM_GAP_FRAC: f32 = 0.028;
const SLOT_W_FRAC: f32 = 0.64;
const SLOT_TOP_FRAC: f32 = 0.12;
const SLOT_H_FRAC: f32 = 0.09;
const SEAM_GAP_FRAC: f32 = 0.08;
const BROWSE_PEEK_STAGE_FRAC: f32 = 0.22;
const MAX_STICKER_STAGE_FRAC: f32 = 0.62;

const PUTTY_BODY: Color = Color::rgb(218, 215, 206);
const PUTTY_RIM: Color = Color::rgb(242, 239, 232);
const PUTTY_SEAM: Color = Color::rgb(178, 174, 165);
const PUTTY_SLOT: Color = Color::rgb(24, 26, 32);
const PUTTY_TEAR_BAR: Color = Color::rgb(154, 158, 166);

const CARRIER_PAPER: Color = Color::rgb(245, 242, 234);
const CARRIER_INK_PAPER: Color = Color::rgb(242, 238, 228);
const CARRIER_BORDER_DARK: Color = Color::rgb(198, 194, 184);
const CARRIER_BORDER_INK: Color = Color::rgb(38, 38, 42);
const DIECUT_EDGE: Color = Color::rgba(26, 28, 34, 110);

/// Responsive layout metrics for the tactile Label Printer workbench across all resolutions.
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
    pub sticker_w: i32,
    pub sticker_h: i32,
    pub browse_visible_h: i32,
    pub cart_cx: i32,
    pub cart_cy: i32,
    pub cart_w: i32,
    pub cart_h: i32,
    pub led_cx: i32,
    pub led_cy: i32,
    pub led_r: i32,
    pub status_x: i32,
    pub brand_cx: i32,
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
        let deck_bottom_gap =
            ((screen_h as f32 * DECK_BOTTOM_GAP_FRAC).round() as i32).clamp(12, 20);
        let footer_reserve = footer_h + deck_bottom_gap;

        let deck_h = ((screen_h as f32 * DECK_H_FRAC).round() as i32)
            .clamp(MIN_DECK_H, MAX_DECK_H)
            .min((screen_h - top_start - footer_reserve - 130).max(58));
        let deck_w = ((screen_w as f32 * DECK_W_FRAC).round() as i32)
            .clamp(MIN_DECK_W, MAX_DECK_W)
            .min(screen_w - 32);
        let deck_x = (screen_w - deck_w) / 2;
        let deck_y = screen_h - footer_reserve - deck_h;

        let slot_y = deck_y + (deck_h as f32 * SLOT_TOP_FRAC).round() as i32;
        let slot_h = ((deck_h as f32 * SLOT_H_FRAC).round() as i32).clamp(5, 9);
        let slot_w = ((deck_w as f32 * SLOT_W_FRAC).round() as i32).min(deck_w - 48);
        let slot_x = deck_x + (deck_w - slot_w) / 2;
        let seam_y = slot_y + slot_h + (deck_h as f32 * SEAM_GAP_FRAC).round() as i32;

        let vertical_stage = (slot_y - top_start).max(160);
        let browse_gap =
            ((vertical_stage as f32 * BROWSE_PEEK_STAGE_FRAC).round() as i32).clamp(42, 108);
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

        // Match the enlarged cartridge's exact 1:1 label recess dimensions, capping
        // proportionally only when a wide cover/disc would exceed the printer slot.
        let mut sticker_w = (cart_w as f32 * safe_nw).round().max(48.0) as i32;
        let mut sticker_h = (cart_h as f32 * safe_nh).round().max(40.0) as i32;
        let max_sticker_w = (slot_w - 18).max(48);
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

        let faceplate_top = seam_y + 3;
        let faceplate_h = (deck_y + deck_h - faceplate_top).max(28);
        let led_r = if deck_h >= 80 { 5 } else { 4 };
        let led_cx = deck_x + 22;
        let led_cy = faceplate_top + ((faceplate_h as f32 * 0.32).round() as i32).max(led_r + 5);
        let status_x = led_cx + led_r + 9;

        let brand_cx = deck_x + deck_w / 2;
        let swatch_cx = brand_cx;
        let swatch_y =
            faceplate_top + ((faceplate_h as f32 * 0.74).round() as i32).min(faceplate_h - 9);
        let swatch_step = 18;
        let swatch_r = 5;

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
            sticker_w,
            sticker_h,
            browse_visible_h,
            cart_cx,
            cart_cy,
            cart_w,
            cart_h,
            led_cx,
            led_cy,
            led_r,
            status_x,
            brand_cx,
            swatch_cx,
            swatch_y,
            swatch_step,
            swatch_r,
        }
    }
}

struct PrinterPalette {
    body: Color,
    rim: Color,
    seam: Color,
    slot: Color,
    tear_bar: Color,
    vent: Color,
    outline: Option<Color>,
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
        return PrinterPalette {
            body: paper,
            rim: shift_color(paper, 10),
            seam: ink,
            slot: ink,
            tear_bar: shift_color(paper, -22),
            vent: ink,
            outline: Some(ink),
        };
    }
    PrinterPalette {
        body: PUTTY_BODY,
        rim: PUTTY_RIM,
        seam: PUTTY_SEAM,
        slot: PUTTY_SLOT,
        tear_bar: PUTTY_TEAR_BAR,
        vent: PUTTY_SEAM,
        outline: None,
    }
}

/// Renders the classic retro putty thermal label printer deck (`SL-80 THERMAL`), or theme-matched line art in Editorial Ink.
pub fn render_printer_body(layout: &PrinterDeckLayout, theme: &Theme) -> RenderedCart {
    let mut canvas = PixelCanvas::new(layout.deck_w, layout.deck_h);
    let pal = palette_for_theme(theme);

    if let Some(outline) = pal.outline {
        canvas.fill_rounded_rect(0, 0, layout.deck_w, layout.deck_h, 12.0, outline);
        canvas.fill_rounded_rect(2, 2, layout.deck_w - 4, layout.deck_h - 4, 10.0, pal.body);
        canvas.fill_rounded_rect(6, 5, layout.deck_w - 12, 2, 1.0, pal.rim);
    } else {
        canvas.fill_beveled_rounded_rect(0, 0, layout.deck_w, layout.deck_h, 12.0, pal.body);
        canvas.fill_rounded_rect(6, 2, layout.deck_w - 12, 2, 1.0, pal.rim);
    }

    let local_seam_y = (layout.seam_y - layout.deck_y).clamp(16, layout.deck_h - 24);
    let local_slot_x = layout.slot_x - layout.deck_x;
    let local_slot_y = layout.slot_y - layout.deck_y;

    // Upper tray recess behind output slot
    let tray_col = shift_color(pal.body, -10);
    canvas.fill_rounded_rect(
        10,
        7,
        layout.deck_w - 20,
        (local_seam_y - 10).max(12),
        6.0,
        tray_col,
    );

    // Output slot throat & serrated metallic tear-bar
    canvas.fill_rounded_rect(
        local_slot_x - 3,
        local_slot_y - 2,
        layout.slot_w + 6,
        layout.slot_h + 4,
        3.0,
        pal.seam,
    );
    canvas.fill_rounded_rect(
        local_slot_x,
        local_slot_y,
        layout.slot_w,
        layout.slot_h,
        2.0,
        pal.slot,
    );
    draw_serrated_tear_bar(
        &mut canvas,
        local_slot_x + 4,
        local_slot_y + layout.slot_h - 1,
        layout.slot_w - 8,
        pal.tear_bar,
    );

    // Horizontal panel seam separating feed deck from controls
    canvas.fill_rounded_rect(4, local_seam_y, layout.deck_w - 8, 2, 0.5, pal.seam);
    canvas.fill_rounded_rect(4, local_seam_y + 2, layout.deck_w - 8, 1, 0.5, pal.rim);

    // Recessed LED bezel ring aligned to fill_circle_sdl pixel center
    let local_led_x = (layout.led_cx - layout.deck_x) as f32 + 0.5;
    let local_led_y = (layout.led_cy - layout.deck_y) as f32 + 0.5;
    canvas.fill_circle(
        local_led_x,
        local_led_y,
        (layout.led_r + 3) as f32,
        pal.seam,
    );
    canvas.fill_circle(
        local_led_x,
        local_led_y,
        (layout.led_r + 1) as f32,
        shift_color(pal.slot, 6),
    );

    // Four ventilation slits top-right of faceplate centered vertically on LED
    let vent_h = ((layout.deck_h as f32 * 0.16).round() as i32).clamp(9, 13);
    let vent_y = (layout.led_cy - layout.deck_y) - vent_h / 2;
    let start_x = layout.deck_w - 18 - 24;
    for i in 0..4 {
        canvas.fill_rounded_rect(start_x + i * 7, vent_y, 3, vent_h, 1.5, pal.vent);
    }

    RenderedCart {
        width: layout.deck_w,
        height: layout.deck_h,
        rgba: canvas.data,
    }
}

fn draw_serrated_tear_bar(canvas: &mut PixelCanvas, x: i32, y: i32, w: i32, tooth_col: Color) {
    canvas.fill_rounded_rect(x, y, w, 2, 0.5, shift_color(tooth_col, -20));
    let mut tx = x + 3;
    while tx + 3 <= x + w {
        canvas.fill_rounded_rect(tx, y - 2, 2, 2, 0.5, tooth_col);
        tx += 6;
    }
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
            for cart_aspect in [0.68, 0.88, 1.38] {
                for (nw, nh) in [(0.49, 0.455), (0.76, 0.52), (0.86, 0.86)] {
                    let l =
                        PrinterDeckLayout::compute(w, h, 42, footer_h, cart_aspect, 1.0, nw, nh);
                    assert!(
                        l.deck_x >= 0 && l.deck_x + l.deck_w <= w,
                        "{w}x{h} deck x overflow"
                    );
                    assert!(
                        l.deck_y >= 0 && l.deck_y + l.deck_h + 10 <= h - footer_h,
                        "{w}x{h} deck footer clearance violation"
                    );
                    assert!(
                        l.slot_x >= l.deck_x && l.slot_x + l.slot_w <= l.deck_x + l.deck_w,
                        "{w}x{h} slot outside deck"
                    );
                    assert!(l.sticker_w <= l.slot_w, "{w}x{h} sticker wider than slot");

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
        let layout = PrinterDeckLayout::compute(640, 480, 42, 26, 0.88, 1.0, 0.68, 0.56);

        let dark_theme = reg.get(0).resolved_for_appearance(AppearanceMode::Dark);
        let light_theme = reg.get(0).resolved_for_appearance(AppearanceMode::Light);
        let ink_theme = reg
            .themes()
            .iter()
            .find(|t| t.layout == LayoutMode::EditorialInk)
            .expect("EditorialInk theme exists")
            .resolved_for_appearance(AppearanceMode::Light);

        let body_dark = render_printer_body(&layout, &dark_theme);
        let body_light = render_printer_body(&layout, &light_theme);
        let body_ink = render_printer_body(&layout, &ink_theme);
        assert_eq!(
            (body_dark.width, body_dark.height),
            (layout.deck_w, layout.deck_h)
        );
        assert_eq!(body_dark.rgba, body_light.rgba);
        assert_ne!(body_dark.rgba, body_ink.rgba);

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
