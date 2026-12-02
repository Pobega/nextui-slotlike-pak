use std::fs;
use std::path::Path;

use image::RgbaImage;

use crate::library::GameEntry;
use crate::media_style::{MediaShape, MediaStyle};
use crate::sdl::Color;
use crate::text::TextEngine;
use crate::theme::{LayoutMode, Theme};

const BASE_CART_HEIGHT: i32 = 220;
const LABEL_PAPER_COLOR: Color = Color::rgb(242, 237, 224);
const LABEL_INK_COLOR: Color = Color::rgb(28, 30, 34);
const LABEL_MUTED_INK: Color = Color::rgb(96, 98, 104);
const EDITORIAL_PAPER: Color = Color::rgb(244, 241, 234);
const EDITORIAL_INK: Color = Color::rgb(23, 23, 23);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MediaRenderVariant {
    Standard,
    InkColor,
    InkMono,
}

pub struct RenderedCart {
    pub width: i32,
    pub height: i32,
    pub rgba: Vec<u8>,
}

pub struct PixelCanvas {
    pub width: i32,
    pub height: i32,
    pub data: Vec<u8>,
}

impl PixelCanvas {
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            width,
            height,
            data: vec![0u8; (width * height * 4) as usize],
        }
    }

    pub fn blend_px(&mut self, x: i32, y: i32, c: Color) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height || c.a == 0 {
            return;
        }
        let idx = ((y * self.width + x) * 4) as usize;
        let sa = c.a as u32;
        if sa == 255 {
            self.data[idx] = c.r;
            self.data[idx + 1] = c.g;
            self.data[idx + 2] = c.b;
            self.data[idx + 3] = 255;
            return;
        }
        let inv = 255 - sa;
        let da = self.data[idx + 3] as u32;
        self.data[idx] = ((c.r as u32 * sa + self.data[idx] as u32 * inv) / 255) as u8;
        self.data[idx + 1] = ((c.g as u32 * sa + self.data[idx + 1] as u32 * inv) / 255) as u8;
        self.data[idx + 2] = ((c.b as u32 * sa + self.data[idx + 2] as u32 * inv) / 255) as u8;
        self.data[idx + 3] = (sa + (da * inv) / 255).min(255) as u8;
    }

    pub fn fill_rounded_rect(&mut self, x: i32, y: i32, w: i32, h: i32, radius: f32, c: Color) {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.width);
        let y1 = (y + h).min(self.height);
        for py in y0..y1 {
            for px in x0..x1 {
                let d = rounded_rect_sdf(px as f32 + 0.5, py as f32 + 0.5, x as f32, y as f32, w as f32, h as f32, radius);
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let a = ((c.a as f32) * cov).round() as u8;
                    self.blend_px(px, py, c.with_alpha(a));
                }
            }
        }
    }

    pub fn fill_beveled_rounded_rect(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        radius: f32,
        base: Color,
    ) {
        let light = shift_color(base, 26);
        let dark = shift_color(base, -28);
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.width);
        let y1 = (y + h).min(self.height);
        for py in y0..y1 {
            let v_t = (py - y) as f32 / (h.max(1) as f32);
            let grad = shift_color(base, ((0.35 - v_t) * 18.0) as i16);
            for px in x0..x1 {
                let d = rounded_rect_sdf(
                    px as f32 + 0.5,
                    py as f32 + 0.5,
                    x as f32,
                    y as f32,
                    w as f32,
                    h as f32,
                    radius,
                );
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                let mut col = grad;
                if d > -2.4 {
                    if py - y < h / 2 {
                        col = col.lerp(light, 0.55);
                    } else {
                        col = col.lerp(dark, 0.65);
                    }
                }
                let a = ((col.a as f32) * cov).round() as u8;
                self.blend_px(px, py, col.with_alpha(a));
            }
        }
    }

    pub fn fill_gb_notched_shell(&mut self, x: i32, y: i32, w: i32, h: i32, base: Color) {
        let notch_w = (w as f32 * 0.14).round();
        let notch_h = (h as f32 * 0.11).round();
        let light = shift_color(base, 26);
        let dark = shift_color(base, -30);

        for py in y.max(0)..(y + h).min(self.height) {
            let v_t = (py - y) as f32 / (h.max(1) as f32);
            let grad = shift_color(base, ((0.35 - v_t) * 16.0) as i16);
            for px in x.max(0)..(x + w).min(self.width) {
                let rx = px as f32 + 0.5 - x as f32;
                let ry = py as f32 + 0.5 - y as f32;
                let d_main = rounded_rect_sdf(rx, ry, 0.0, 0.0, w as f32, h as f32, 7.0);
                let d_notch = (w as f32 - notch_w - rx).max(ry - notch_h);
                let d = d_main.max(-d_notch);
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                let mut col = grad;
                if d > -2.3 {
                    col = if ry < h as f32 * 0.5 {
                        col.lerp(light, 0.55)
                    } else {
                        col.lerp(dark, 0.65)
                    };
                }
                let a = ((col.a as f32) * cov).round() as u8;
                self.blend_px(px, py, col.with_alpha(a));
            }
        }
    }

    pub fn fill_ds_notched_shell(&mut self, x: i32, y: i32, w: i32, h: i32, base: Color) {
        let chamfer = (w as f32 * 0.14).round();
        let light = shift_color(base, 22);
        let dark = shift_color(base, -26);

        for py in y.max(0)..(y + h).min(self.height) {
            let v_t = (py - y) as f32 / (h.max(1) as f32);
            let grad = shift_color(base, ((0.3 - v_t) * 14.0) as i16);
            for px in x.max(0)..(x + w).min(self.width) {
                let rx = px as f32 + 0.5 - x as f32;
                let ry = py as f32 + 0.5 - y as f32;
                let d_main = rounded_rect_sdf(rx, ry, 0.0, 0.0, w as f32, h as f32, 6.0);
                let diag = (rx - (w as f32 - chamfer)) + (ry - (h as f32 - chamfer)) - chamfer;
                let d_chamfer = diag * std::f32::consts::FRAC_1_SQRT_2;
                let d = d_main.max(d_chamfer);
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                let mut col = grad;
                if d > -2.2 {
                    col = if ry < h as f32 * 0.5 {
                        col.lerp(light, 0.5)
                    } else {
                        col.lerp(dark, 0.6)
                    };
                }
                let a = ((col.a as f32) * cov).round() as u8;
                self.blend_px(px, py, col.with_alpha(a));
            }
        }
    }

    pub fn draw_horizontal_grooves(&mut self, x: i32, y: i32, w: i32, count: i32, pitch: i32, base: Color) {
        let groove_dark = shift_color(base, -34);
        let groove_light = shift_color(base, 18);
        for i in 0..count {
            let gy = y + i * pitch;
            self.fill_rounded_rect(x, gy, w, 2, 1.0, groove_dark);
            self.fill_rounded_rect(x, gy + 2, w, 1, 0.5, groove_light);
        }
    }

    pub fn draw_recessed_well(&mut self, x: i32, y: i32, w: i32, h: i32, radius: f32, shell: Color) {
        self.fill_rounded_rect(
            x - 2,
            y - 2,
            w + 4,
            h + 4,
            radius + 1.5,
            shift_color(shell, -38),
        );
        self.fill_rounded_rect(x, y + 1, w, h, radius, shift_color(shell, 18));
        self.fill_rounded_rect(x, y, w, h, radius, Color::rgb(26, 28, 32));
    }

    pub fn blit_cover_fit(
        &mut self,
        src: &[u8],
        src_w: u32,
        src_h: u32,
        dst_x: i32,
        dst_y: i32,
        dst_w: i32,
        dst_h: i32,
        radius: f32,
    ) {
        if src_w == 0 || src_h == 0 || dst_w <= 0 || dst_h <= 0 {
            return;
        }
        let scale_x = dst_w as f32 / src_w as f32;
        let scale_y = dst_h as f32 / src_h as f32;
        let scale = scale_x.max(scale_y);
        let crop_w = dst_w as f32 / scale;
        let crop_h = dst_h as f32 / scale;
        let crop_x0 = (src_w as f32 - crop_w) * 0.5;
        let crop_y0 = (src_h as f32 - crop_h) * 0.5;

        for py in dst_y.max(0)..(dst_y + dst_h).min(self.height) {
            for px in dst_x.max(0)..(dst_x + dst_w).min(self.width) {
                let d = rounded_rect_sdf(
                    px as f32 + 0.5,
                    py as f32 + 0.5,
                    dst_x as f32,
                    dst_y as f32,
                    dst_w as f32,
                    dst_h as f32,
                    radius,
                );
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                let u = ((px - dst_x) as f32 + 0.5) / dst_w as f32;
                let v = ((py - dst_y) as f32 + 0.5) / dst_h as f32;
                let sx = (crop_x0 + u * crop_w).clamp(0.0, (src_w - 1) as f32);
                let sy = (crop_y0 + v * crop_h).clamp(0.0, (src_h - 1) as f32);
                let sampled = sample_bilinear(src, src_w, src_h, sx, sy);
                let a = ((sampled.a as f32) * cov).round() as u8;
                self.blend_px(px, py, sampled.with_alpha(a));
            }
        }
    }

    pub fn draw_diagonal_sheen(&mut self, x: i32, y: i32, w: i32, h: i32, radius: f32) {
        for py in y.max(0)..(y + h).min(self.height) {
            for px in x.max(0)..(x + w).min(self.width) {
                let d = rounded_rect_sdf(
                    px as f32 + 0.5,
                    py as f32 + 0.5,
                    x as f32,
                    y as f32,
                    w as f32,
                    h as f32,
                    radius,
                );
                if d > 0.0 {
                    continue;
                }
                let u = (px - x) as f32 / w.max(1) as f32;
                let v = (py - y) as f32 / h.max(1) as f32;
                let diag = u * 0.72 + v * 0.55;
                if (0.28..0.46).contains(&diag) {
                    let peak = 1.0 - ((diag - 0.37).abs() / 0.09);
                    let alpha = (peak * 34.0).round() as u8;
                    self.blend_px(px, py, Color::rgba(255, 255, 255, alpha));
                }
            }
        }
    }

    pub fn fill_rect_blend(&mut self, x: i32, y: i32, w: i32, h: i32, col: Color) {
        if col.a == 0 || w <= 0 || h <= 0 {
            return;
        }
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.width);
        let y1 = (y + h).min(self.height);
        for py in y0..y1 {
            for px in x0..x1 {
                self.blend_px(px, py, col);
            }
        }
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, radius: f32, c: Color) {
        if c.a == 0 || radius <= 0.0 {
            return;
        }
        let x0 = ((cx - radius - 1.0).floor() as i32).max(0);
        let y0 = ((cy - radius - 1.0).floor() as i32).max(0);
        let x1 = ((cx + radius + 1.0).ceil() as i32).min(self.width);
        let y1 = ((cy + radius + 1.0).ceil() as i32).min(self.height);
        for py in y0..y1 {
            for px in x0..x1 {
                let dx = px as f32 + 0.5 - cx;
                let dy = py as f32 + 0.5 - cy;
                let dist = (dx * dx + dy * dy).sqrt();
                let cov = circle_coverage(dist, radius);
                if cov > 0.0 {
                    let a = ((c.a as f32) * cov).round() as u8;
                    self.blend_px(px, py, c.with_alpha(a));
                }
            }
        }
    }

    pub fn stroke_circle(&mut self, cx: f32, cy: f32, radius: f32, thickness: f32, c: Color) {
        if c.a == 0 || radius <= 0.0 || thickness <= 0.0 {
            return;
        }
        let r_in = (radius - thickness * 0.5).max(0.0);
        let r_out = radius + thickness * 0.5;
        let x0 = ((cx - r_out - 1.0).floor() as i32).max(0);
        let y0 = ((cy - r_out - 1.0).floor() as i32).max(0);
        let x1 = ((cx + r_out + 1.0).ceil() as i32).min(self.width);
        let y1 = ((cy + r_out + 1.0).ceil() as i32).min(self.height);
        for py in y0..y1 {
            for px in x0..x1 {
                let dx = px as f32 + 0.5 - cx;
                let dy = py as f32 + 0.5 - cy;
                let dist = (dx * dx + dy * dy).sqrt();
                let cov = annulus_coverage(dist, r_in, r_out);
                if cov > 0.0 {
                    let a = ((c.a as f32) * cov).round() as u8;
                    self.blend_px(px, py, c.with_alpha(a));
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn fill_stroke_rounded_rect(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        radius: f32,
        stroke_w: f32,
        fill: Color,
        stroke: Color,
    ) {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.width);
        let y1 = (y + h).min(self.height);
        for py in y0..y1 {
            for px in x0..x1 {
                let d = rounded_rect_sdf(
                    px as f32 + 0.5,
                    py as f32 + 0.5,
                    x as f32,
                    y as f32,
                    w as f32,
                    h as f32,
                    radius,
                );
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                if stroke_w > 0.0 && d > -stroke_w - 0.5 {
                    let stroke_mix = ((d + stroke_w + 0.5).clamp(0.0, 1.0)).min(1.0);
                    let base = if fill.a == 0 {
                        stroke.with_alpha(((stroke.a as f32) * stroke_mix).round() as u8)
                    } else {
                        fill.lerp(stroke, stroke_mix)
                    };
                    let a = ((base.a as f32) * cov).round() as u8;
                    self.blend_px(px, py, base.with_alpha(a));
                } else if fill.a > 0 {
                    let a = ((fill.a as f32) * cov).round() as u8;
                    self.blend_px(px, py, fill.with_alpha(a));
                }
            }
        }
    }

    pub fn draw_radial_glow(&mut self, cx: f32, cy: f32, radius: f32, c: Color, max_alpha: u8) {
        if radius <= 0.0 || max_alpha == 0 {
            return;
        }
        let x0 = ((cx - radius).floor() as i32).max(0);
        let y0 = ((cy - radius).floor() as i32).max(0);
        let x1 = ((cx + radius).ceil() as i32).min(self.width);
        let y1 = ((cy + radius).ceil() as i32).min(self.height);
        for py in y0..y1 {
            for px in x0..x1 {
                let dx = px as f32 + 0.5 - cx;
                let dy = py as f32 + 0.5 - cy;
                let norm = ((dx * dx + dy * dy).sqrt() / radius).clamp(0.0, 1.0);
                if norm < 1.0 {
                    let falloff = (1.0 - norm * norm).powi(2);
                    let a = ((max_alpha as f32) * falloff).round() as u8;
                    self.blend_px(px, py, c.with_alpha(a));
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn blit_stretch(
        &mut self,
        src: &[u8],
        src_w: u32,
        src_h: u32,
        dst_x: i32,
        dst_y: i32,
        dst_w: i32,
        dst_h: i32,
    ) {
        if src_w == 0 || src_h == 0 || dst_w <= 0 || dst_h <= 0 {
            return;
        }
        for py in dst_y.max(0)..(dst_y + dst_h).min(self.height) {
            for px in dst_x.max(0)..(dst_x + dst_w).min(self.width) {
                let u = ((px - dst_x) as f32 + 0.5) / dst_w as f32;
                let v = ((py - dst_y) as f32 + 0.5) / dst_h as f32;
                let sx = (u * (src_w - 1) as f32).clamp(0.0, (src_w - 1) as f32);
                let sy = (v * (src_h - 1) as f32).clamp(0.0, (src_h - 1) as f32);
                let sampled = sample_bilinear(src, src_w, src_h, sx, sy);
                self.blend_px(px, py, sampled);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn blit_cover_canvas(
        &mut self,
        src: &[u8],
        src_w: u32,
        src_h: u32,
        dst_x: i32,
        dst_y: i32,
        dst_w: i32,
        dst_h: i32,
    ) {
        self.blit_cover_fit(src, src_w, src_h, dst_x, dst_y, dst_w, dst_h, 0.0);
    }

    pub fn blit_canvas(&mut self, src: &PixelCanvas, dst_x: i32, dst_y: i32) {
        for py in 0..src.height {
            let ty = dst_y + py;
            if ty < 0 || ty >= self.height {
                continue;
            }
            for px in 0..src.width {
                let tx = dst_x + px;
                if tx < 0 || tx >= self.width {
                    continue;
                }
                let idx = ((py * src.width + px) * 4) as usize;
                let col = Color::rgba(
                    src.data[idx],
                    src.data[idx + 1],
                    src.data[idx + 2],
                    src.data[idx + 3],
                );
                self.blend_px(tx, ty, col);
            }
        }
    }
}

struct LabelRect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    radius: f32,
}

pub fn render_cartridge(game: &GameEntry, text_engine: &TextEngine) -> RenderedCart {
    let style = MediaStyle::for_system(&game.system_tag, &game.title);
    render_standard_cartridge(game, text_engine, &style)
}

pub fn render_cartridge_for_theme(
    game: &GameEntry,
    text_engine: &TextEngine,
    theme: &Theme,
    variant: MediaRenderVariant,
) -> RenderedCart {
    let style = MediaStyle::for_system(&game.system_tag, &game.title);
    let height = BASE_CART_HEIGHT;
    let width = ((height as f32) * style.aspect_ratio).round() as i32;

    if variant != MediaRenderVariant::InkMono {
        if let Some(shell_path) = theme.media_override_path(&game.system_tag, style.shape) {
            if let Some((shell_rgba, sw, sh)) = load_image_rgba(&shell_path) {
                return render_custom_shell_cart(
                    game,
                    text_engine,
                    theme,
                    &style,
                    &shell_rgba,
                    sw,
                    sh,
                    width,
                    height,
                );
            }
        }
    }

    match variant {
        MediaRenderVariant::Standard => render_standard_cartridge(game, text_engine, &style),
        MediaRenderVariant::InkColor => {
            render_ink_cartridge(game, text_engine, theme, &style, true)
        }
        MediaRenderVariant::InkMono => {
            render_ink_cartridge(game, text_engine, theme, &style, false)
        }
    }
}

fn render_standard_cartridge(
    game: &GameEntry,
    text_engine: &TextEngine,
    style: &MediaStyle,
) -> RenderedCart {
    let height = BASE_CART_HEIGHT;
    let width = ((height as f32) * style.aspect_ratio).round() as i32;
    let mut canvas = PixelCanvas::new(width, height);

    let pad = 4;
    let bx = pad;
    let by = pad;
    let bw = width - pad * 2;
    let bh = height - pad * 2;

    let label_rect = draw_shell_geometry(&mut canvas, style, bx, by, bw, bh);

    canvas.draw_recessed_well(
        label_rect.x,
        label_rect.y,
        label_rect.w,
        label_rect.h,
        label_rect.radius,
        style.shell_color,
    );

    let loaded_art = game
        .boxart_path
        .as_deref()
        .and_then(load_image_rgba);

    if let Some((art_rgba, aw, ah)) = loaded_art {
        canvas.blit_cover_fit(
            &art_rgba,
            aw,
            ah,
            label_rect.x,
            label_rect.y,
            label_rect.w,
            label_rect.h,
            label_rect.radius,
        );
    } else {
        draw_fallback_label(&mut canvas, &label_rect, style, game, text_engine);
    }

    if matches!(style.shape, MediaShape::JewelCase | MediaShape::UmdCase) {
        canvas.draw_diagonal_sheen(
            label_rect.x,
            label_rect.y,
            label_rect.w,
            label_rect.h,
            label_rect.radius,
        );
    }

    RenderedCart {
        width,
        height,
        rgba: canvas.data,
    }
}

#[allow(clippy::too_many_arguments)]
fn render_custom_shell_cart(
    game: &GameEntry,
    text_engine: &TextEngine,
    theme: &Theme,
    style: &MediaStyle,
    shell_rgba: &[u8],
    sw: u32,
    sh: u32,
    width: i32,
    height: i32,
) -> RenderedCart {
    let mut canvas = PixelCanvas::new(width, height);
    canvas.blit_stretch(shell_rgba, sw, sh, 0, 0, width, height);

    let label_rect = if let Some(norm) = theme.media_label_rect(&game.system_tag, style.shape) {
        LabelRect {
            x: (norm.x * width as f32).round() as i32,
            y: (norm.y * height as f32).round() as i32,
            w: (norm.w * width as f32).round().max(12.0) as i32,
            h: (norm.h * height as f32).round().max(12.0) as i32,
            radius: 4.0,
        }
    } else {
        default_label_rect(style.shape, 4, 4, width - 8, height - 8)
    };

    let loaded_art = game.boxart_path.as_deref().and_then(load_image_rgba);
    if let Some((art_rgba, aw, ah)) = loaded_art {
        canvas.blit_cover_fit(
            &art_rgba,
            aw,
            ah,
            label_rect.x,
            label_rect.y,
            label_rect.w,
            label_rect.h,
            label_rect.radius,
        );
    } else {
        draw_fallback_label(&mut canvas, &label_rect, style, game, text_engine);
    }

    RenderedCart {
        width,
        height,
        rgba: canvas.data,
    }
}

fn render_ink_cartridge(
    game: &GameEntry,
    text_engine: &TextEngine,
    theme: &Theme,
    style: &MediaStyle,
    color_pop: bool,
) -> RenderedCart {
    let height = BASE_CART_HEIGHT;
    let width = ((height as f32) * style.aspect_ratio).round() as i32;
    let mut canvas = PixelCanvas::new(width, height);

    let pad = 4;
    let bx = pad;
    let by = pad;
    let bw = width - pad * 2;
    let bh = height - pad * 2;

    let paper = if theme.console_body.a > 0 {
        theme.console_body
    } else {
        EDITORIAL_PAPER
    };
    let ink = if theme.console_outline.a > 0 {
        theme.console_outline
    } else {
        EDITORIAL_INK
    };

    let label_rect = draw_ink_shell_geometry(&mut canvas, style.shape, bx, by, bw, bh, paper, ink);

    if color_pop {
        let loaded_art = game.boxart_path.as_deref().and_then(load_image_rgba);
        if let Some((art_rgba, aw, ah)) = loaded_art {
            canvas.blit_cover_fit(
                &art_rgba,
                aw,
                ah,
                label_rect.x + 2,
                label_rect.y + 2,
                label_rect.w - 4,
                label_rect.h - 4,
                (label_rect.radius - 1.5).max(1.0),
            );
            canvas.fill_stroke_rounded_rect(
                label_rect.x,
                label_rect.y,
                label_rect.w,
                label_rect.h,
                label_rect.radius,
                1.6,
                Color::rgba(0, 0, 0, 0),
                ink,
            );
        } else {
            draw_ink_fallback_label(
                &mut canvas,
                &label_rect,
                style,
                game,
                text_engine,
                paper,
                ink,
                theme.led_color,
            );
        }
    } else {
        canvas.fill_stroke_rounded_rect(
            label_rect.x,
            label_rect.y,
            label_rect.w,
            label_rect.h,
            label_rect.radius,
            1.5,
            paper,
            ink,
        );
        draw_ink_mono_interior(&mut canvas, &label_rect, style.shape, bx, by, bw, bh, ink);
    }

    RenderedCart {
        width,
        height,
        rgba: canvas.data,
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_ink_shell_geometry(
    canvas: &mut PixelCanvas,
    shape: MediaShape,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    paper: Color,
    ink: Color,
) -> LabelRect {
    let soft_ink = ink.with_alpha(150);
    match shape {
        MediaShape::GameBoy | MediaShape::GameBoyColor => {
            fill_stroke_gb_notched_shell(canvas, bx, by, bw, bh, paper, ink, 2.0);
            for i in 0..3 {
                canvas.fill_rect_blend(bx + 10, by + 11 + i * 5, bw - 38, 1, soft_ink);
            }
            canvas.fill_stroke_rounded_rect(bx + 14, by + 29, bw - 28, 13, 6.0, 1.4, paper, ink);
        }
        MediaShape::GameBoyAdvance => {
            canvas.fill_stroke_rounded_rect(bx, by + 16, bw, bh - 16, 8.0, 2.0, paper, ink);
            canvas.fill_stroke_rounded_rect(bx + 8, by + 4, bw - 16, 22, 6.0, 2.0, paper, ink);
            canvas.fill_stroke_rounded_rect(
                bx + bw / 2 - 42,
                by + 10,
                84,
                10,
                4.0,
                1.3,
                paper,
                soft_ink,
            );
        }
        MediaShape::DsCard => {
            fill_stroke_ds_notched_shell(canvas, bx, by, bw, bh, paper, ink, 2.0);
            canvas.fill_rect_blend(bx + 16, by + 11, bw - 32, 2, soft_ink);
        }
        MediaShape::JewelCase => {
            canvas.fill_stroke_rounded_rect(bx, by, bw, bh, 5.0, 2.0, paper, ink);
            let spine_x = bx + 22;
            canvas.fill_rect_blend(spine_x, by + 2, 2, bh - 4, ink);
            for i in 0..((bh - 16) / 7) {
                canvas.fill_rect_blend(bx + 5, by + 9 + i * 7, 13, 1, soft_ink);
            }
        }
        MediaShape::UmdCase => {
            canvas.fill_stroke_rounded_rect(bx, by, bw, bh, 12.0, 2.0, paper, ink);
            canvas.fill_stroke_rounded_rect(
                bx + 6,
                by + 6,
                bw - 12,
                bh - 12,
                9.0,
                1.3,
                paper,
                soft_ink,
            );
        }
        MediaShape::N64 | MediaShape::Genesis => {
            canvas.fill_stroke_rounded_rect(bx, by + 10, bw, bh - 10, 13.0, 2.0, paper, ink);
            canvas.fill_stroke_rounded_rect(
                bx + 22,
                by,
                bw - 44,
                22,
                9.0,
                2.0,
                paper,
                ink,
            );
            for i in 0..3 {
                let gy = by + 32 + i * 6;
                canvas.fill_rect_blend(bx + 10, gy, 14, 1, soft_ink);
                canvas.fill_rect_blend(bx + bw - 24, gy, 14, 1, soft_ink);
            }
        }
        MediaShape::Nes => {
            canvas.fill_stroke_rounded_rect(bx, by, bw, bh, 5.0, 2.0, paper, ink);
            let grip_w = (bw as f32 * 0.24) as i32;
            for i in 0..8 {
                canvas.fill_rect_blend(bx + 8, by + 15 + i * 6, grip_w, 1, soft_ink);
            }
            canvas.fill_stroke_rounded_rect(
                bx + 12,
                by + bh - 25,
                bw - 24,
                11,
                2.0,
                1.3,
                paper,
                soft_ink,
            );
        }
        MediaShape::HuCard => {
            canvas.fill_stroke_rounded_rect(bx, by, bw, bh, 6.0, 2.0, paper, ink);
            let pin_y = by + bh - 15;
            let pin_count = 12;
            let step = (bw - 28) / pin_count;
            for i in 0..pin_count {
                canvas.fill_rect_blend(bx + 14 + i * step, pin_y, (step - 3).max(2), 9, soft_ink);
            }
        }
        _ => {
            canvas.fill_stroke_rounded_rect(bx, by, bw, bh, 7.0, 2.0, paper, ink);
            for i in 0..3 {
                canvas.fill_rect_blend(bx + 14, by + 11 + i * 5, bw - 28, 1, soft_ink);
            }
        }
    }
    default_label_rect(shape, bx, by, bw, bh)
}

#[allow(clippy::too_many_arguments)]
fn draw_ink_mono_interior(
    canvas: &mut PixelCanvas,
    rect: &LabelRect,
    shape: MediaShape,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    ink: Color,
) {
    let faint = ink.with_alpha(70);
    let mid = ink.with_alpha(130);
    if matches!(shape, MediaShape::JewelCase | MediaShape::UmdCase) {
        let cx = rect.x as f32 + rect.w as f32 * 0.5;
        let cy = rect.y as f32 + rect.h as f32 * 0.5;
        let r = (rect.w.min(rect.h) as f32 * 0.36).max(16.0);
        canvas.stroke_circle(cx, cy, r, 1.3, faint);
        canvas.stroke_circle(cx, cy, (r * 0.24).max(5.0), 1.3, mid);
    } else {
        canvas.fill_rect_blend(rect.x + 12, rect.y + 16, rect.w - 24, 1, faint);
        canvas.fill_rect_blend(rect.x + 12, rect.y + 23, (rect.w - 24) * 2 / 3, 1, faint);
    }

    // Small downward triangle notch indicating insertion direction
    let tri_cx = bx + bw / 2;
    let tri_y = by + bh - 12;
    for row in 0..5 {
        let half_w = 5 - row;
        canvas.fill_rect_blend(tri_cx - half_w, tri_y + row, half_w * 2, 1, mid);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_ink_fallback_label(
    canvas: &mut PixelCanvas,
    rect: &LabelRect,
    style: &MediaStyle,
    game: &GameEntry,
    text_engine: &TextEngine,
    paper: Color,
    ink: Color,
    accent: Color,
) {
    canvas.fill_stroke_rounded_rect(rect.x, rect.y, rect.w, rect.h, rect.radius, 1.6, paper, ink);

    let band_h = (rect.h / 5).clamp(20, 28);
    let band_col = accent.lerp(style.accent_color, 0.35);
    canvas.fill_rounded_rect(
        rect.x + 2,
        rect.y + 2,
        rect.w - 4,
        band_h,
        (rect.radius - 1.0).max(1.0),
        band_col,
    );
    canvas.fill_rect_blend(rect.x + 2, rect.y + band_h + 2, rect.w - 4, 1, ink);

    let tag_size = (band_h as f32 * 0.54).clamp(11.0, 15.0);
    let tag_w = text_engine.measure_width(&game.system_tag, tag_size);
    let tag_x = rect.x + (rect.w - tag_w) / 2;
    let tag_y = rect.y + 2 + (band_h - text_engine.line_height(tag_size)) / 2;
    text_engine.draw_into_rgba(
        &mut canvas.data,
        canvas.width,
        canvas.height,
        &game.system_tag,
        tag_x,
        tag_y,
        tag_size,
        Color::rgb(255, 255, 255),
    );

    let body_w = (rect.w - 18).max(20);
    let title_size = if rect.w >= 170 { 15.5 } else { 13.0 };
    let lines = text_engine.wrap_lines(&game.title, title_size, body_w, 4);
    let lh = text_engine.line_height(title_size) + 2;
    let total_h = (lines.len() as i32) * lh;
    let body_top = rect.y + band_h + 6;
    let body_h = (rect.h - band_h - 24).max(lh);
    let start_y = body_top + ((body_h - total_h) / 2).max(2);

    for (idx, line) in lines.iter().enumerate() {
        let lw = text_engine.measure_width(line, title_size);
        text_engine.draw_into_rgba(
            &mut canvas.data,
            canvas.width,
            canvas.height,
            line,
            rect.x + (rect.w - lw) / 2,
            start_y + idx as i32 * lh,
            title_size,
            ink,
        );
    }

    let catalog_id = make_catalog_id(&game.system_tag, &game.raw_name);
    let id_size = 10.0;
    let id_w = text_engine.measure_width(&catalog_id, id_size);
    text_engine.draw_into_rgba(
        &mut canvas.data,
        canvas.width,
        canvas.height,
        &catalog_id,
        rect.x + (rect.w - id_w) / 2,
        rect.y + rect.h - 16,
        id_size,
        ink.with_alpha(165),
    );
}

#[allow(clippy::too_many_arguments)]
fn fill_stroke_gb_notched_shell(
    canvas: &mut PixelCanvas,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    fill: Color,
    stroke: Color,
    stroke_w: f32,
) {
    let notch_w = (w as f32 * 0.14).round();
    let notch_h = (h as f32 * 0.11).round();
    for py in y.max(0)..(y + h).min(canvas.height) {
        for px in x.max(0)..(x + w).min(canvas.width) {
            let rx = px as f32 + 0.5 - x as f32;
            let ry = py as f32 + 0.5 - y as f32;
            let d_main = rounded_rect_sdf(rx, ry, 0.0, 0.0, w as f32, h as f32, 7.0);
            let d_notch = (w as f32 - notch_w - rx).max(ry - notch_h);
            let d = d_main.max(-d_notch);
            let cov = (0.5 - d).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            let base = if d > -stroke_w - 0.5 {
                let mix = (d + stroke_w + 0.5).clamp(0.0, 1.0);
                fill.lerp(stroke, mix)
            } else {
                fill
            };
            let a = ((base.a as f32) * cov).round() as u8;
            canvas.blend_px(px, py, base.with_alpha(a));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn fill_stroke_ds_notched_shell(
    canvas: &mut PixelCanvas,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    fill: Color,
    stroke: Color,
    stroke_w: f32,
) {
    let chamfer = (w as f32 * 0.14).round();
    for py in y.max(0)..(y + h).min(canvas.height) {
        for px in x.max(0)..(x + w).min(canvas.width) {
            let rx = px as f32 + 0.5 - x as f32;
            let ry = py as f32 + 0.5 - y as f32;
            let d_main = rounded_rect_sdf(rx, ry, 0.0, 0.0, w as f32, h as f32, 6.0);
            let diag = (rx - (w as f32 - chamfer)) + (ry - (h as f32 - chamfer)) - chamfer;
            let d = d_main.max(diag * std::f32::consts::FRAC_1_SQRT_2);
            let cov = (0.5 - d).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            let base = if d > -stroke_w - 0.5 {
                let mix = (d + stroke_w + 0.5).clamp(0.0, 1.0);
                fill.lerp(stroke, mix)
            } else {
                fill
            };
            let a = ((base.a as f32) * cov).round() as u8;
            canvas.blend_px(px, py, base.with_alpha(a));
        }
    }
}

fn default_label_rect(shape: MediaShape, bx: i32, by: i32, bw: i32, bh: i32) -> LabelRect {
    match shape {
        MediaShape::GameBoy | MediaShape::GameBoyColor => LabelRect {
            x: bx + 14,
            y: by + 50,
            w: bw - 28,
            h: bh - 68,
            radius: 5.0,
        },
        MediaShape::GameBoyAdvance => LabelRect {
            x: bx + 18,
            y: by + 32,
            w: bw - 36,
            h: bh - 50,
            radius: 6.0,
        },
        MediaShape::Nes => {
            let grip_w = (bw as f32 * 0.24) as i32;
            LabelRect {
                x: bx + grip_w + 16,
                y: by + 14,
                w: bw - grip_w - 28,
                h: bh - 48,
                radius: 4.0,
            }
        }
        MediaShape::Famicom => LabelRect {
            x: bx + 18,
            y: by + 28,
            w: bw - 36,
            h: bh - 44,
            radius: 5.0,
        },
        MediaShape::Snes => LabelRect {
            x: bx + 20,
            y: by + 28,
            w: bw - 40,
            h: bh - 56,
            radius: 6.0,
        },
        MediaShape::N64 => LabelRect {
            x: bx + 42,
            y: by + 26,
            w: bw - 84,
            h: bh - 46,
            radius: 8.0,
        },
        MediaShape::Genesis => LabelRect {
            x: bx + 28,
            y: by + 26,
            w: bw - 56,
            h: bh - 44,
            radius: 6.0,
        },
        MediaShape::GameGear => LabelRect {
            x: bx + 16,
            y: by + 28,
            w: bw - 32,
            h: bh - 44,
            radius: 5.0,
        },
        MediaShape::HuCard => LabelRect {
            x: bx + 12,
            y: by + 14,
            w: bw - 24,
            h: bh - 38,
            radius: 4.0,
        },
        MediaShape::DsCard => LabelRect {
            x: bx + 16,
            y: by + 22,
            w: bw - 32,
            h: bh - 44,
            radius: 5.0,
        },
        MediaShape::JewelCase => {
            let spine_w = 20;
            LabelRect {
                x: bx + spine_w + 6,
                y: by + 6,
                w: bw - spine_w - 12,
                h: bh - 12,
                radius: 3.0,
            }
        }
        MediaShape::UmdCase => LabelRect {
            x: bx + 12,
            y: by + 12,
            w: bw - 24,
            h: bh - 24,
            radius: 6.0,
        },
        MediaShape::ArcadeMvs => LabelRect {
            x: bx + 16,
            y: by + 36,
            w: bw - 32,
            h: bh - 68,
            radius: 4.0,
        },
        MediaShape::Pico8 | MediaShape::GenericCart => LabelRect {
            x: bx + 14,
            y: by + 30,
            w: bw - 28,
            h: bh - 46,
            radius: 5.0,
        },
    }
}

fn draw_shell_geometry(
    canvas: &mut PixelCanvas,
    style: &MediaStyle,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
) -> LabelRect {
    let shell = style.shell_color;
    match style.shape {
        MediaShape::GameBoy | MediaShape::GameBoyColor => {
            canvas.fill_gb_notched_shell(bx, by, bw, bh, shell);
            canvas.draw_horizontal_grooves(bx + 10, by + 10, bw - 36, 3, 5, shell);
            canvas.fill_rounded_rect(
                bx + 14,
                by + 28,
                bw - 28,
                16,
                7.0,
                shift_color(shell, -20),
            );
            LabelRect {
                x: bx + 14,
                y: by + 50,
                w: bw - 28,
                h: bh - 68,
                radius: 5.0,
            }
        }
        MediaShape::GameBoyAdvance => {
            canvas.fill_beveled_rounded_rect(bx, by + 16, bw, bh - 16, 8.0, shell);
            canvas.fill_beveled_rounded_rect(bx + 8, by + 4, bw - 16, 22, 6.0, shell);
            canvas.fill_rounded_rect(
                bx + bw / 2 - 42,
                by + 10,
                84,
                10,
                4.0,
                shift_color(shell, -22),
            );
            LabelRect {
                x: bx + 18,
                y: by + 32,
                w: bw - 36,
                h: bh - 50,
                radius: 6.0,
            }
        }
        MediaShape::Nes => {
            canvas.fill_beveled_rounded_rect(bx, by, bw, bh, 5.0, shell);
            let grip_w = (bw as f32 * 0.24) as i32;
            canvas.draw_horizontal_grooves(bx + 8, by + 14, grip_w, 8, 6, shell);
            canvas.fill_rounded_rect(
                bx + 12,
                by + bh - 26,
                bw - 24,
                12,
                3.0,
                shift_color(shell, -24),
            );
            LabelRect {
                x: bx + grip_w + 16,
                y: by + 14,
                w: bw - grip_w - 28,
                h: bh - 48,
                radius: 4.0,
            }
        }
        MediaShape::Famicom => {
            canvas.fill_beveled_rounded_rect(bx, by + 6, bw, bh - 6, 8.0, shell);
            canvas.draw_horizontal_grooves(bx + 14, by + 12, bw - 28, 2, 5, shell);
            LabelRect {
                x: bx + 18,
                y: by + 28,
                w: bw - 36,
                h: bh - 44,
                radius: 5.0,
            }
        }
        MediaShape::Snes => {
            canvas.fill_beveled_rounded_rect(bx, by, bw, bh, 9.0, shell);
            canvas.fill_rounded_rect(bx + 12, by + 8, bw - 24, 14, 4.0, shift_color(shell, -18));
            canvas.fill_rounded_rect(
                bx + 20,
                by + bh - 20,
                bw - 40,
                10,
                3.0,
                shift_color(shell, -22),
            );
            LabelRect {
                x: bx + 20,
                y: by + 28,
                w: bw - 40,
                h: bh - 56,
                radius: 6.0,
            }
        }
        MediaShape::N64 => {
            canvas.fill_beveled_rounded_rect(bx, by + 10, bw, bh - 10, 14.0, shell);
            canvas.fill_beveled_rounded_rect(bx + 26, by, bw - 52, 22, 10.0, shell);
            canvas.draw_horizontal_grooves(bx + 12, by + 30, 22, 4, 6, shell);
            canvas.draw_horizontal_grooves(bx + bw - 34, by + 30, 22, 4, 6, shell);
            LabelRect {
                x: bx + 42,
                y: by + 26,
                w: bw - 84,
                h: bh - 46,
                radius: 8.0,
            }
        }
        MediaShape::Genesis => {
            canvas.fill_beveled_rounded_rect(bx, by + 12, bw, bh - 12, 12.0, shell);
            canvas.fill_beveled_rounded_rect(bx + 16, by, bw - 32, 26, 10.0, shell);
            canvas.draw_horizontal_grooves(bx + 10, by + 34, 18, 3, 6, shell);
            canvas.draw_horizontal_grooves(bx + bw - 28, by + 34, 18, 3, 6, shell);
            LabelRect {
                x: bx + 28,
                y: by + 26,
                w: bw - 56,
                h: bh - 44,
                radius: 6.0,
            }
        }
        MediaShape::GameGear => {
            canvas.fill_beveled_rounded_rect(bx, by, bw, bh, 8.0, shell);
            canvas.draw_horizontal_grooves(bx + 16, by + 8, bw - 32, 3, 5, shell);
            LabelRect {
                x: bx + 16,
                y: by + 28,
                w: bw - 32,
                h: bh - 44,
                radius: 5.0,
            }
        }
        MediaShape::HuCard => {
            canvas.fill_beveled_rounded_rect(bx, by, bw, bh, 6.0, shell);
            let pin_y = by + bh - 16;
            let pin_count = 14;
            let total_pin_w = bw - 28;
            let step = total_pin_w / pin_count;
            for i in 0..pin_count {
                canvas.fill_rounded_rect(
                    bx + 14 + i * step,
                    pin_y,
                    (step - 2).max(2),
                    11,
                    1.0,
                    Color::rgb(206, 166, 62),
                );
            }
            LabelRect {
                x: bx + 12,
                y: by + 14,
                w: bw - 24,
                h: bh - 38,
                radius: 4.0,
            }
        }
        MediaShape::DsCard => {
            canvas.fill_ds_notched_shell(bx, by, bw, bh, shell);
            canvas.fill_rounded_rect(bx + 14, by + 8, bw - 28, 7, 3.0, shift_color(shell, -20));
            LabelRect {
                x: bx + 16,
                y: by + 22,
                w: bw - 32,
                h: bh - 44,
                radius: 5.0,
            }
        }
        MediaShape::JewelCase => {
            canvas.fill_beveled_rounded_rect(bx, by, bw, bh, 5.0, Color::rgb(198, 206, 218));
            let spine_w = 20;
            canvas.fill_rounded_rect(bx + 2, by + 2, spine_w, bh - 4, 3.0, shell);
            for i in 0..((bh - 16) / 6) {
                canvas.fill_rounded_rect(
                    bx + 5,
                    by + 8 + i * 6,
                    spine_w - 6,
                    2,
                    0.5,
                    shift_color(shell, 24),
                );
            }
            LabelRect {
                x: bx + spine_w + 6,
                y: by + 6,
                w: bw - spine_w - 12,
                h: bh - 12,
                radius: 3.0,
            }
        }
        MediaShape::UmdCase => {
            canvas.fill_beveled_rounded_rect(bx, by, bw, bh, 12.0, shell);
            canvas.fill_rounded_rect(bx + 6, by + 6, bw - 12, bh - 12, 9.0, Color::rgb(240, 243, 247));
            LabelRect {
                x: bx + 12,
                y: by + 12,
                w: bw - 24,
                h: bh - 24,
                radius: 6.0,
            }
        }
        MediaShape::ArcadeMvs => {
            canvas.fill_beveled_rounded_rect(bx, by, bw, bh, 5.0, shell);
            canvas.draw_horizontal_grooves(bx + 10, by + 10, bw - 20, 4, 5, shell);
            canvas.draw_horizontal_grooves(bx + 10, by + bh - 26, bw - 20, 3, 5, shell);
            LabelRect {
                x: bx + 16,
                y: by + 36,
                w: bw - 32,
                h: bh - 68,
                radius: 4.0,
            }
        }
        MediaShape::Pico8 | MediaShape::GenericCart => {
            canvas.fill_beveled_rounded_rect(bx, by, bw, bh, 7.0, shell);
            canvas.draw_horizontal_grooves(bx + 14, by + 10, bw - 28, 3, 5, shell);
            LabelRect {
                x: bx + 14,
                y: by + 30,
                w: bw - 28,
                h: bh - 46,
                radius: 5.0,
            }
        }
    }
}

fn draw_fallback_label(
    canvas: &mut PixelCanvas,
    rect: &LabelRect,
    style: &MediaStyle,
    game: &GameEntry,
    text_engine: &TextEngine,
) {
    canvas.fill_rounded_rect(rect.x, rect.y, rect.w, rect.h, rect.radius, LABEL_PAPER_COLOR);

    let band_h = (rect.h / 5).clamp(20, 30);
    canvas.fill_rounded_rect(
        rect.x,
        rect.y,
        rect.w,
        band_h,
        rect.radius,
        style.accent_color,
    );
    canvas.fill_rounded_rect(
        rect.x,
        rect.y + band_h / 2,
        rect.w,
        band_h - band_h / 2,
        0.0,
        style.accent_color,
    );

    let tag_size = (band_h as f32 * 0.56).clamp(11.0, 16.0);
    let tag_w = text_engine.measure_width(&game.system_tag, tag_size);
    let tag_x = rect.x + (rect.w - tag_w) / 2;
    let tag_y = rect.y + (band_h - text_engine.line_height(tag_size)) / 2;
    text_engine.draw_into_rgba(
        &mut canvas.data,
        canvas.width,
        canvas.height,
        &game.system_tag,
        tag_x,
        tag_y,
        tag_size,
        style.band_text_color,
    );

    let title_pad = 10;
    let body_w = (rect.w - title_pad * 2).max(20);
    let title_size = if rect.w >= 170 { 16.0 } else { 13.5 };
    let lines = text_engine.wrap_lines(&game.title, title_size, body_w, 4);
    let lh = text_engine.line_height(title_size) + 2;
    let total_text_h = (lines.len() as i32) * lh;
    let body_top = rect.y + band_h + 6;
    let body_h = (rect.h - band_h - 26).max(lh);
    let start_y = body_top + ((body_h - total_text_h) / 2).max(2);

    for (idx, line) in lines.iter().enumerate() {
        let lw = text_engine.measure_width(line, title_size);
        let lx = rect.x + (rect.w - lw) / 2;
        let ly = start_y + idx as i32 * lh;
        text_engine.draw_into_rgba(
            &mut canvas.data,
            canvas.width,
            canvas.height,
            line,
            lx,
            ly,
            title_size,
            LABEL_INK_COLOR,
        );
    }

    let catalog_id = make_catalog_id(&game.system_tag, &game.raw_name);
    let id_size = 10.5;
    let id_w = text_engine.measure_width(&catalog_id, id_size);
    text_engine.draw_into_rgba(
        &mut canvas.data,
        canvas.width,
        canvas.height,
        &catalog_id,
        rect.x + (rect.w - id_w) / 2,
        rect.y + rect.h - 17,
        id_size,
        LABEL_MUTED_INK,
    );
}

fn make_catalog_id(tag: &str, raw_name: &str) -> String {
    let mut hash: u32 = 0x811c_9dc5;
    for b in raw_name.as_bytes() {
        hash ^= *b as u32;
        hash = hash.wrapping_mul(0x0100_0193);
    }
    format!("{tag}-{:04X}", hash & 0xFFFF)
}

pub fn load_image_rgba(path: &Path) -> Option<(Vec<u8>, u32, u32)> {
    let img = image::open(path).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some((img.into_raw(), w, h))
}

fn rounded_rect_sdf(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let half_w = w * 0.5;
    let half_h = h * 0.5;
    let rad = r.min(half_w).min(half_h).max(0.0);
    let cx = x + half_w;
    let cy = y + half_h;
    let dx = (px - cx).abs() - (half_w - rad);
    let dy = (py - cy).abs() - (half_h - rad);
    let out = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
    let inside = dx.max(dy).min(0.0);
    out + inside - rad
}

fn sample_bilinear(src: &[u8], w: u32, h: u32, x: f32, y: f32) -> Color {
    let x0 = (x.floor() as u32).min(w - 1);
    let y0 = (y.floor() as u32).min(h - 1);
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;

    let p00 = read_px(src, w, x0, y0);
    let p10 = read_px(src, w, x1, y0);
    let p01 = read_px(src, w, x0, y1);
    let p11 = read_px(src, w, x1, y1);

    let top = p00.lerp(p10, fx);
    let bot = p01.lerp(p11, fx);
    top.lerp(bot, fy)
}

fn read_px(src: &[u8], w: u32, x: u32, y: u32) -> Color {
    let idx = ((y * w + x) * 4) as usize;
    Color::rgba(src[idx], src[idx + 1], src[idx + 2], src[idx + 3])
}

pub fn shift_color(c: Color, delta: i16) -> Color {
    let apply = |v: u8| -> u8 { (v as i16 + delta).clamp(0, 255) as u8 };
    Color::rgba(apply(c.r), apply(c.g), apply(c.b), c.a)
}

const DISC_TEXTURE_SIZE: i32 = 196;
const DISC_R_OUTER: f32 = 95.0;
const DISC_R_RIM_INNER: f32 = 90.0;
const DISC_R_CLAMP: f32 = 27.0;
const DISC_R_HOLE: f32 = 12.5;
const TRAY_INTERIOR_COLOR: Color = Color::rgb(28, 31, 38);

#[derive(Clone, Copy, Debug)]
pub struct DiscWellLayout {
    pub cx_norm: f32,
    pub cy_norm: f32,
    pub disc_size_norm: f32,
}

pub fn disc_well_layout(style: &MediaStyle) -> DiscWellLayout {
    let height = BASE_CART_HEIGHT;
    let width = ((height as f32) * style.aspect_ratio).round() as i32;
    let (well_cx, well_cy, well_r) = compute_well_geometry(style.shape, width, height);
    let disc_outer_frac = (DISC_R_OUTER * 2.0) / DISC_TEXTURE_SIZE as f32;
    let target_diam = (well_r - 2.0) * 2.0;
    DiscWellLayout {
        cx_norm: well_cx / width as f32,
        cy_norm: well_cy / height as f32,
        disc_size_norm: (target_diam / disc_outer_frac) / height as f32,
    }
}

fn compute_well_geometry(shape: MediaShape, width: i32, height: i32) -> (f32, f32, f32) {
    let pad = 4;
    let bw = width - pad * 2;
    let bh = height - pad * 2;
    if shape == MediaShape::JewelCase {
        let spine_w = 20;
        let inner_w = bw - spine_w - 8;
        let cx = (pad + spine_w) as f32 + inner_w as f32 * 0.5 + 2.0;
        let cy = height as f32 * 0.5;
        let r = (inner_w.min(bh - 12) as f32 * 0.5).min(97.0);
        (cx, cy, r)
    } else {
        let cx = width as f32 * 0.5;
        let cy = height as f32 * 0.5;
        let r = ((bw - 12).min(bh - 12) as f32 * 0.5).min(64.0);
        (cx, cy, r)
    }
}

fn circle_coverage(dist: f32, radius: f32) -> f32 {
    (radius + 0.5 - dist).clamp(0.0, 1.0)
}

fn annulus_coverage(dist: f32, r_inner: f32, r_outer: f32) -> f32 {
    let inner = (dist - r_inner + 0.5).clamp(0.0, 1.0);
    let outer = (r_outer + 0.5 - dist).clamp(0.0, 1.0);
    inner.min(outer)
}

pub fn render_disc_tray_for_theme(game: &GameEntry, theme: &Theme) -> RenderedCart {
    let style = MediaStyle::for_system(&game.system_tag, &game.title);
    let height = BASE_CART_HEIGHT;
    let width = ((height as f32) * style.aspect_ratio).round() as i32;

    if let Some(tray_path) = theme.disc_tray_override_path() {
        if let Some((rgba, sw, sh)) = load_image_rgba(&tray_path) {
            let mut canvas = PixelCanvas::new(width, height);
            canvas.blit_stretch(&rgba, sw, sh, 0, 0, width, height);
            return RenderedCart {
                width,
                height,
                rgba: canvas.data,
            };
        }
    }

    if theme.layout == LayoutMode::EditorialInk {
        return render_ink_disc_tray(&style, theme, width, height);
    }

    render_disc_tray(game)
}

fn render_ink_disc_tray(
    style: &MediaStyle,
    theme: &Theme,
    width: i32,
    height: i32,
) -> RenderedCart {
    let mut canvas = PixelCanvas::new(width, height);
    let paper = if theme.console_body.a > 0 {
        theme.console_body
    } else {
        EDITORIAL_PAPER
    };
    let ink = if theme.console_outline.a > 0 {
        theme.console_outline
    } else {
        EDITORIAL_INK
    };

    let pad = 4;
    let bx = pad;
    let by = pad;
    let bw = width - pad * 2;
    let bh = height - pad * 2;

    if style.shape == MediaShape::JewelCase {
        canvas.fill_stroke_rounded_rect(bx, by, bw, bh, 5.0, 2.0, paper, ink);
        let spine_x = bx + 22;
        canvas.fill_rect_blend(spine_x, by + 2, 2, bh - 4, ink);
        for i in 0..((bh - 16) / 7) {
            canvas.fill_rect_blend(bx + 5, by + 9 + i * 7, 13, 1, ink.with_alpha(150));
        }
    } else {
        canvas.fill_stroke_rounded_rect(bx, by, bw, bh, 12.0, 2.0, paper, ink);
    }

    let (well_cx, well_cy, well_r) = compute_well_geometry(style.shape, width, height);
    canvas.stroke_circle(well_cx, well_cy, well_r, 1.5, ink.with_alpha(175));
    canvas.stroke_circle(well_cx, well_cy, 18.0, 1.5, ink);
    canvas.stroke_circle(well_cx, well_cy, 6.0, 1.5, ink);

    RenderedCart {
        width,
        height,
        rgba: canvas.data,
    }
}

pub fn render_disc_tray(game: &GameEntry) -> RenderedCart {
    let style = MediaStyle::for_system(&game.system_tag, &game.title);
    let height = BASE_CART_HEIGHT;
    let width = ((height as f32) * style.aspect_ratio).round() as i32;
    let mut canvas = PixelCanvas::new(width, height);

    let pad = 4;
    let bx = pad;
    let by = pad;
    let bw = width - pad * 2;
    let bh = height - pad * 2;

    if style.shape == MediaShape::JewelCase {
        canvas.fill_beveled_rounded_rect(bx, by, bw, bh, 5.0, Color::rgb(190, 198, 212));
        let spine_w = 20;
        canvas.fill_rounded_rect(bx + 2, by + 2, spine_w, bh - 4, 3.0, Color::rgb(46, 52, 62));
        for i in 0..((bh - 16) / 6) {
            canvas.fill_rounded_rect(
                bx + 5,
                by + 8 + i * 6,
                spine_w - 6,
                2,
                0.5,
                Color::rgb(82, 90, 104),
            );
        }
        canvas.fill_rounded_rect(
            bx + spine_w + 3,
            by + 3,
            bw - spine_w - 6,
            bh - 6,
            3.0,
            TRAY_INTERIOR_COLOR,
        );
        draw_tray_ribs(&mut canvas, bx + spine_w + 6, by + 6, bw - spine_w - 12, bh - 12);
    } else {
        canvas.fill_beveled_rounded_rect(bx, by, bw, bh, 12.0, Color::rgb(214, 218, 226));
        canvas.fill_rounded_rect(bx + 5, by + 5, bw - 10, bh - 10, 9.0, TRAY_INTERIOR_COLOR);
        draw_tray_ribs(&mut canvas, bx + 8, by + 8, bw - 16, bh - 16);
    }

    let (well_cx, well_cy, well_r) = compute_well_geometry(style.shape, width, height);
    draw_disc_well_and_spindle(&mut canvas, well_cx, well_cy, well_r);

    RenderedCart {
        width,
        height,
        rgba: canvas.data,
    }
}

fn draw_tray_ribs(canvas: &mut PixelCanvas, x: i32, y: i32, w: i32, h: i32) {
    let rib_dark = shift_color(TRAY_INTERIOR_COLOR, -6);
    let rib_light = shift_color(TRAY_INTERIOR_COLOR, 8);
    for gx in (x + 4..x + w - 4).step_by(5) {
        canvas.fill_rounded_rect(gx, y + 4, 1, h - 8, 0.5, rib_dark);
        canvas.fill_rounded_rect(gx + 1, y + 4, 1, h - 8, 0.5, rib_light);
    }
}

fn draw_disc_well_and_spindle(canvas: &mut PixelCanvas, cx: f32, cy: f32, well_r: f32) {
    let x0 = ((cx - well_r - 8.0).floor() as i32).max(0);
    let y0 = ((cy - well_r - 8.0).floor() as i32).max(0);
    let x1 = ((cx + well_r + 8.0).ceil() as i32).min(canvas.width);
    let y1 = ((cy + well_r + 8.0).ceil() as i32).min(canvas.height);

    let well_base = Color::rgb(22, 25, 31);
    let bevel_dark = Color::rgb(13, 15, 19);
    let bevel_light = Color::rgb(48, 53, 64);

    for py in y0..y1 {
        for px in x0..x1 {
            let dx = px as f32 + 0.5 - cx;
            let dy = py as f32 + 0.5 - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            let angle = dy.atan2(dx);

            // Molded corner retainer tabs at 45-degree diagonals
            let corner_diag = (angle.abs() - std::f32::consts::FRAC_PI_4).abs()
                .min(((std::f32::consts::PI - angle.abs()) - std::f32::consts::FRAC_PI_4).abs());
            if corner_diag < 0.16 && dist >= well_r - 2.0 && dist <= well_r + 4.5 {
                let cov = annulus_coverage(dist, well_r - 2.0, well_r + 4.5);
                let tab_col = if dy < 0.0 {
                    Color::rgb(52, 57, 68)
                } else {
                    Color::rgb(38, 42, 50)
                };
                canvas.blend_px(px, py, tab_col.with_alpha((cov * 255.0).round() as u8));
            }

            // Well outer bevel ring
            if dist >= well_r - 1.0 && dist <= well_r + 2.5 {
                let cov = annulus_coverage(dist, well_r - 1.0, well_r + 2.5);
                let ring_col = if dx + dy < 0.0 { bevel_dark } else { bevel_light };
                canvas.blend_px(px, py, ring_col.with_alpha((cov * 235.0).round() as u8));
                continue;
            }

            // Recessed circular well floor with subtle molded rings
            if dist < well_r {
                let cov = circle_coverage(dist, well_r);
                let ring_wave = ((dist * 0.45).sin() * 2.5) as i16;
                let floor_col = shift_color(well_base, ring_wave);
                canvas.blend_px(px, py, floor_col.with_alpha((cov * 255.0).round() as u8));
            }

            // Raised center spindle hub (flange + 3-tooth rosette + hollow bore)
            if dist <= 18.5 {
                let hub_cov = circle_coverage(dist, 18.5);
                if dist < 5.8 {
                    let hole_col = Color::rgb(11, 13, 17);
                    canvas.blend_px(px, py, hole_col.with_alpha((hub_cov * 255.0).round() as u8));
                } else if dist < 12.8 {
                    let sector = ((angle + std::f32::consts::PI) / (std::f32::consts::TAU / 3.0))
                        .fract();
                    let is_notch = !(0.12..0.88).contains(&sector);
                    let tooth_col = if is_notch {
                        Color::rgb(17, 19, 25)
                    } else if dx + dy < 0.0 {
                        Color::rgb(86, 93, 108)
                    } else {
                        Color::rgb(58, 63, 74)
                    };
                    canvas.blend_px(px, py, tooth_col.with_alpha((hub_cov * 255.0).round() as u8));
                } else {
                    let flange_col = if dist > 16.5 {
                        Color::rgb(18, 20, 26)
                    } else {
                        Color::rgb(40, 44, 54)
                    };
                    canvas.blend_px(px, py, flange_col.with_alpha((hub_cov * 255.0).round() as u8));
                }
            }
        }
    }
}

pub fn render_disc_media_for_theme(
    game: &GameEntry,
    text_engine: &TextEngine,
    theme: &Theme,
) -> RenderedCart {
    let style = MediaStyle::for_system(&game.system_tag, &game.title);
    let size = DISC_TEXTURE_SIZE;
    let mut canvas = PixelCanvas::new(size, size);
    let cx = size as f32 * 0.5;
    let cy = size as f32 * 0.5;

    let loaded_art = game.boxart_path.as_deref().and_then(load_image_rgba);
    if let Some((art_rgba, aw, ah)) = loaded_art {
        draw_disc_art_face(&mut canvas, cx, cy, &art_rgba, aw, ah);
    } else {
        draw_disc_fallback_face(&mut canvas, cx, cy, &style, game, text_engine);
    }

    if let Some(overlay_path) = theme.disc_overlay_path() {
        if let Some((ov_rgba, ow, oh)) = load_image_rgba(&overlay_path) {
            canvas.blit_stretch(&ov_rgba, ow, oh, 0, 0, size, size);
        }
    }

    draw_disc_rings_and_sheen(&mut canvas, cx, cy);

    RenderedCart {
        width: size,
        height: size,
        rgba: canvas.data,
    }
}

pub fn render_disc_media(game: &GameEntry, text_engine: &TextEngine) -> RenderedCart {
    let style = MediaStyle::for_system(&game.system_tag, &game.title);
    let size = DISC_TEXTURE_SIZE;
    let mut canvas = PixelCanvas::new(size, size);
    let cx = size as f32 * 0.5;
    let cy = size as f32 * 0.5;

    let loaded_art = game.boxart_path.as_deref().and_then(load_image_rgba);
    if let Some((art_rgba, aw, ah)) = loaded_art {
        draw_disc_art_face(&mut canvas, cx, cy, &art_rgba, aw, ah);
    } else {
        draw_disc_fallback_face(&mut canvas, cx, cy, &style, game, text_engine);
    }

    draw_disc_rings_and_sheen(&mut canvas, cx, cy);

    RenderedCart {
        width: size,
        height: size,
        rgba: canvas.data,
    }
}

fn draw_disc_art_face(
    canvas: &mut PixelCanvas,
    cx: f32,
    cy: f32,
    src: &[u8],
    src_w: u32,
    src_h: u32,
) {
    if src_w == 0 || src_h == 0 {
        return;
    }
    let diam = DISC_R_RIM_INNER * 2.0;
    let scale = (diam / src_w as f32).max(diam / src_h as f32);
    let crop_w = diam / scale;
    let crop_h = diam / scale;
    let crop_x0 = (src_w as f32 - crop_w) * 0.5;
    let crop_y0 = (src_h as f32 - crop_h) * 0.5;

    for py in 0..canvas.height {
        for px in 0..canvas.width {
            let fx = px as f32 + 0.5;
            let fy = py as f32 + 0.5;
            let dx = fx - cx;
            let dy = fy - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            let cov = annulus_coverage(dist, DISC_R_CLAMP - 0.5, DISC_R_RIM_INNER + 0.5);
            if cov <= 0.0 {
                continue;
            }
            let u = ((fx - (cx - DISC_R_RIM_INNER)) / diam).clamp(0.0, 1.0);
            let v = ((fy - (cy - DISC_R_RIM_INNER)) / diam).clamp(0.0, 1.0);
            let sx = (crop_x0 + u * crop_w).clamp(0.0, (src_w - 1) as f32);
            let sy = (crop_y0 + v * crop_h).clamp(0.0, (src_h - 1) as f32);
            let sampled = sample_bilinear(src, src_w, src_h, sx, sy);
            let a = ((sampled.a as f32) * cov).round() as u8;
            canvas.blend_px(px, py, sampled.with_alpha(a));
        }
    }
}

fn draw_disc_fallback_face(
    canvas: &mut PixelCanvas,
    cx: f32,
    cy: f32,
    style: &MediaStyle,
    game: &GameEntry,
    text_engine: &TextEngine,
) {
    let silver_face = Color::rgb(220, 224, 232);
    for py in 0..canvas.height {
        for px in 0..canvas.width {
            let dx = px as f32 + 0.5 - cx;
            let dy = py as f32 + 0.5 - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            let cov = annulus_coverage(dist, DISC_R_CLAMP - 0.5, DISC_R_RIM_INNER + 0.5);
            if cov <= 0.0 {
                continue;
            }
            let groove = ((dist * 0.75).sin() * 4.0) as i16;
            let base = if dy < -6.0 {
                shift_color(style.accent_color, groove)
            } else if dy < -2.0 {
                shift_color(style.shell_color, 18)
            } else {
                shift_color(silver_face, groove - (dy * 0.14) as i16)
            };
            canvas.blend_px(px, py, base.with_alpha((cov * 255.0).round() as u8));
        }
    }

    let tag_size = 15.0;
    let tag_w = text_engine.measure_width(&game.system_tag, tag_size);
    text_engine.draw_into_rgba(
        &mut canvas.data,
        canvas.width,
        canvas.height,
        &game.system_tag,
        (cx - tag_w as f32 * 0.5).round() as i32,
        (cy - 62.0).round() as i32,
        tag_size,
        style.band_text_color,
    );

    let title_size = 12.5;
    let max_title_w = 124;
    let lines = text_engine.wrap_lines(&game.title, title_size, max_title_w, 3);
    let lh = text_engine.line_height(title_size) + 1;
    let start_y = (cy + 30.0) as i32;
    for (idx, line) in lines.iter().enumerate() {
        let lw = text_engine.measure_width(line, title_size);
        text_engine.draw_into_rgba(
            &mut canvas.data,
            canvas.width,
            canvas.height,
            line,
            (cx - lw as f32 * 0.5).round() as i32,
            start_y + idx as i32 * lh,
            title_size,
            LABEL_INK_COLOR,
        );
    }

    let cat_id = make_catalog_id(&game.system_tag, &game.raw_name);
    let id_size = 9.5;
    let id_w = text_engine.measure_width(&cat_id, id_size);
    text_engine.draw_into_rgba(
        &mut canvas.data,
        canvas.width,
        canvas.height,
        &cat_id,
        (cx - id_w as f32 * 0.5).round() as i32,
        (cy - 42.0).round() as i32,
        id_size,
        style.band_text_color.with_alpha(215),
    );

    // Mask out any text glyphs that spilled past the circular disc boundaries
    for py in 0..canvas.height {
        for px in 0..canvas.width {
            let dx = px as f32 + 0.5 - cx;
            let dy = py as f32 + 0.5 - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            let cov = annulus_coverage(dist, DISC_R_CLAMP, DISC_R_RIM_INNER);
            if cov < 1.0 {
                let idx = ((py * canvas.width + px) * 4 + 3) as usize;
                canvas.data[idx] = ((canvas.data[idx] as f32) * cov).round() as u8;
            }
        }
    }
}

fn draw_disc_rings_and_sheen(canvas: &mut PixelCanvas, cx: f32, cy: f32) {
    for py in 0..canvas.height {
        for px in 0..canvas.width {
            let fx = px as f32 + 0.5;
            let fy = py as f32 + 0.5;
            let dx = fx - cx;
            let dy = fy - cy;
            let dist = (dx * dx + dy * dy).sqrt();

            // Clear outside outer disc radius or inside center spindle hole
            if dist < DISC_R_HOLE - 0.5 || dist > DISC_R_OUTER + 0.5 {
                let idx = ((py * canvas.width + px) * 4) as usize;
                canvas.data[idx..idx + 4].fill(0);
                continue;
            }

            let angle = dy.atan2(dx);

            // Brushed metallic outer rim
            if dist >= DISC_R_RIM_INNER - 0.5 {
                let cov = annulus_coverage(dist, DISC_R_RIM_INNER - 0.5, DISC_R_OUTER);
                let shimmer = ((angle * 2.0 + 0.7).cos() * 24.0) as i16;
                let rim_col = if dist > DISC_R_OUTER - 1.3 {
                    Color::rgb(138, 144, 156)
                } else {
                    shift_color(Color::rgb(206, 212, 224), shimmer)
                };
                canvas.blend_px(px, py, rim_col.with_alpha((cov * 255.0).round() as u8));
                continue;
            }

            // Translucent polycarbonate clamping ring around center hole
            if dist <= DISC_R_CLAMP {
                let cov = annulus_coverage(dist, DISC_R_HOLE, DISC_R_CLAMP);
                let ring_col = if dist >= DISC_R_CLAMP - 2.0 {
                    Color::rgba(232, 238, 248, 215)
                } else if dist <= DISC_R_HOLE + 1.5 {
                    Color::rgba(224, 232, 244, 195)
                } else {
                    let rad_sheen = ((angle * 3.0).sin() * 14.0) as i16;
                    shift_color(Color::rgb(198, 206, 222), rad_sheen).with_alpha(132)
                };
                let a = ((ring_col.a as f32) * cov).round() as u8;
                canvas.blend_px(px, py, ring_col.with_alpha(a));
                continue;
            }

            // Diagonal iridescent sheen across printed disc face
            let u = fx / canvas.width as f32;
            let v = fy / canvas.height as f32;
            let diag = u * 0.72 + v * 0.54;
            if (0.28..0.54).contains(&diag) {
                let band = (diag - 0.28) / 0.26;
                let peak = (band * std::f32::consts::PI).sin();
                let iridescent = if band < 0.35 {
                    Color::rgba(110, 235, 255, (peak * 34.0).round() as u8)
                } else if band < 0.68 {
                    Color::rgba(255, 248, 238, (peak * 40.0).round() as u8)
                } else {
                    Color::rgba(245, 130, 230, (peak * 30.0).round() as u8)
                };
                canvas.blend_px(px, py, iridescent);
            }
        }
    }
}

fn save_rendered_png(rendered: RenderedCart, path: &Path) -> Result<(), String> {
    let img = RgbaImage::from_raw(rendered.width as u32, rendered.height as u32, rendered.rgba)
        .ok_or_else(|| format!("invalid image buffer for {}", path.display()))?;
    img.save(path)
        .map_err(|e| format!("failed to save {}: {e}", path.display()))
}

pub fn render_sample_pack(out_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(out_dir)
        .map_err(|e| format!("failed to create sample dir {}: {e}", out_dir.display()))?;
    let text_engine = TextEngine::load(None)?;

    let samples = [
        ("GB", "Pokemon Red Version"),
        ("GBC", "The Legend of Zelda Oracle of Seasons"),
        ("GBA", "Pokemon Emerald Version"),
        ("NES", "Super Mario Bros. 3"),
        ("SNES", "Chrono Trigger"),
        ("N64", "The Legend of Zelda Ocarina of Time"),
        ("MD", "Sonic the Hedgehog 2"),
        ("PCE", "Bonk's Adventure"),
        ("NDS", "Mario Kart DS"),
        ("PS", "Metal Gear Solid"),
        ("DC", "Jet Set Radio"),
        ("PICO", "Celeste Classic"),
    ];

    for (tag, title) in samples {
        let entry = GameEntry {
            id: format!("sample:{tag}"),
            title: title.to_string(),
            raw_name: format!("{title}.{tag}"),
            system_tag: tag.to_string(),
            system_name: tag.to_string(),
            rom_path: Path::new("/tmp/sample").to_path_buf(),
            emu_path: Path::new("/tmp/emu").to_path_buf(),
            boxart_path: None,
            rel_path: format!("/Roms/{tag}/{title}"),
            alias: None,
        };
        save_rendered_png(
            render_cartridge(&entry, &text_engine),
            &out_dir.join(format!("{tag}.png")),
        )?;
        if tag == "PS" {
            save_rendered_png(render_disc_tray(&entry), &out_dir.join("PS_tray.png"))?;
            save_rendered_png(
                render_disc_media(&entry, &text_engine),
                &out_dir.join("PS_disc.png"),
            )?;
        }
    }
    Ok(())
}
