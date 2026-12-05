use std::fs;
use std::path::Path;

use image::RgbaImage;

use crate::cart_shapes::{
    self, default_label_bounds, draw_ink_mono_interior, draw_post_label_overlay, render_ink_shell,
    render_shaded_shell, rounded_rect_4_sdf, rounded_rect_sdf, LabelBounds, ShellFinish,
};
use crate::library::GameEntry;
use crate::media_style::{MediaShape, MediaStyle};
use crate::sdl::Color;
use crate::text::TextEngine;
use crate::theme::{LayoutMode, Theme, ThemeRegistry};

use tiny_skia::{
    BlendMode, FillRule, GradientStop, Paint, Path as SkiaPath, PathBuilder, Pixmap,
    RadialGradient, SpreadMode, Stroke, Transform,
};

const BASE_CART_HEIGHT: i32 = 220;
const CIRCLE_BEZIER_KAPPA: f32 = 0.5522848;
const LABEL_PAPER_COLOR: Color = Color::rgb(242, 237, 224);
const LABEL_INK_COLOR: Color = Color::rgb(28, 30, 34);
const LABEL_MUTED_INK: Color = Color::rgb(96, 98, 104);
const EDITORIAL_PAPER: Color = Color::rgb(244, 241, 234);
const EDITORIAL_INK: Color = Color::rgb(23, 23, 23);
const ARTWORK_ALPHA_TRIM_THRESHOLD: u8 = 4;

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

    pub fn fill_label(&mut self, rect: &LabelBounds, c: Color) {
        let x0 = rect.x.max(0);
        let y0 = rect.y.max(0);
        let x1 = (rect.x + rect.w).min(self.width);
        let y1 = (rect.y + rect.h).min(self.height);
        for py in y0..y1 {
            for px in x0..x1 {
                let d = rect.sdf(px as f32 + 0.5, py as f32 + 0.5);
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let a = ((c.a as f32) * cov).round() as u8;
                    self.blend_px(px, py, c.with_alpha(a));
                }
            }
        }
    }

    pub fn fill_stroke_label(
        &mut self,
        rect: &LabelBounds,
        stroke_w: f32,
        fill: Color,
        stroke: Color,
    ) {
        let x0 = rect.x.max(0);
        let y0 = rect.y.max(0);
        let x1 = (rect.x + rect.w).min(self.width);
        let y1 = (rect.y + rect.h).min(self.height);
        for py in y0..y1 {
            for px in x0..x1 {
                let d = rect.sdf(px as f32 + 0.5, py as f32 + 0.5);
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                if stroke_w > 0.0 && d > -stroke_w - 0.5 {
                    let stroke_mix = (d + stroke_w + 0.5).clamp(0.0, 1.0);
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

    pub fn draw_recessed_label_well(&mut self, rect: &LabelBounds, shell: Color) {
        self.fill_label(&rect.offset(0, 0, 2), shift_color(shell, -38));
        self.fill_label(&rect.offset(0, 1, 0), shift_color(shell, 18));
        self.fill_label(rect, Color::rgb(26, 28, 32));
    }

    /// Recessed label pocket for top-wrapping stickers (Genesis, SMS, NES):
    /// expands slightly left, right, and down while staying flush with the top edge.
    pub fn draw_top_wrap_recessed_well(&mut self, rect: &LabelBounds, shell: Color, pad: i32) {
        let outer = LabelBounds::asymmetric(
            rect.x - pad,
            rect.y,
            rect.w + pad * 2,
            rect.h + pad + 1,
            0.0,
            rect.bottom_radius + pad as f32,
        );
        let lip = LabelBounds::asymmetric(
            rect.x - pad,
            rect.y,
            rect.w + pad * 2,
            rect.h + pad,
            0.0,
            rect.bottom_radius + pad as f32,
        );
        let inner_pad = (pad - 1).max(0);
        let tray = LabelBounds::asymmetric(
            rect.x - inner_pad,
            rect.y,
            rect.w + inner_pad * 2,
            rect.h + inner_pad,
            0.0,
            rect.bottom_radius + inner_pad as f32,
        );
        self.fill_label(&outer, shift_color(shell, 22));
        self.fill_label(&lip, shift_color(shell, -24));
        self.fill_label(&tray, shift_color(shell, -14));
    }

    pub fn blit_cover_fit_label(&mut self, src: &[u8], src_w: u32, src_h: u32, rect: &LabelBounds) {
        if src_w == 0 || src_h == 0 || rect.w <= 0 || rect.h <= 0 {
            return;
        }
        let scale_x = rect.w as f32 / src_w as f32;
        let scale_y = rect.h as f32 / src_h as f32;
        let scale = scale_x.max(scale_y);
        let crop_w = rect.w as f32 / scale;
        let crop_h = rect.h as f32 / scale;
        let crop_x0 = (src_w as f32 - crop_w) * 0.5;
        let crop_y0 = (src_h as f32 - crop_h) * 0.5;

        let step = 1.0 / scale;
        for py in rect.y.max(0)..(rect.y + rect.h).min(self.height) {
            for px in rect.x.max(0)..(rect.x + rect.w).min(self.width) {
                let d = rect.sdf(px as f32 + 0.5, py as f32 + 0.5);
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                let u = ((px - rect.x) as f32 + 0.5) / rect.w as f32;
                let v = ((py - rect.y) as f32 + 0.5) / rect.h as f32;
                let sx = (crop_x0 + u * crop_w).clamp(0.0, (src_w - 1) as f32);
                let sy = (crop_y0 + v * crop_h).clamp(0.0, (src_h - 1) as f32);
                let sampled = if step > 1.25 {
                    sample_area_box(src, src_w, src_h, sx, sy, step)
                } else {
                    sample_bilinear(src, src_w, src_h, sx, sy)
                };
                let a = ((sampled.a as f32) * cov).round() as u8;
                self.blend_px(px, py, sampled.with_alpha(a));
            }
        }
    }

    pub fn fill_rounded_rect(&mut self, x: i32, y: i32, w: i32, h: i32, radius: f32, c: Color) {
        self.fill_rounded_rect_tb(x, y, w, h, radius, radius, c);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn fill_rounded_rect_tb(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        top_radius: f32,
        bottom_radius: f32,
        c: Color,
    ) {
        if c.a == 0 || w <= 0 || h <= 0 {
            return;
        }
        let Some(path) = build_rounded_rect_path(
            x as f32,
            y as f32,
            w as f32,
            h as f32,
            top_radius,
            bottom_radius,
        ) else {
            return;
        };
        let paint = solid_paint(c);
        self.render_tiny_region(x, y, x + w, y + h, |pm, tx| {
            pm.fill_path(&path, &paint, FillRule::Winding, tx, None);
        });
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

    #[allow(clippy::too_many_arguments)]
    pub fn draw_recessed_well(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        top_radius: f32,
        bottom_radius: f32,
        shell: Color,
    ) {
        self.fill_rounded_rect_tb(
            x - 2,
            y - 2,
            w + 4,
            h + 4,
            top_radius + 1.5,
            bottom_radius + 1.5,
            shift_color(shell, -38),
        );
        self.fill_rounded_rect_tb(
            x,
            y + 1,
            w,
            h,
            top_radius,
            bottom_radius,
            shift_color(shell, 18),
        );
        self.fill_rounded_rect_tb(
            x,
            y,
            w,
            h,
            top_radius,
            bottom_radius,
            Color::rgb(26, 28, 32),
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn blit_cover_fit(
        &mut self,
        src: &[u8],
        src_w: u32,
        src_h: u32,
        dst_x: i32,
        dst_y: i32,
        dst_w: i32,
        dst_h: i32,
        top_radius: f32,
        bottom_radius: f32,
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
                let d = rounded_rect_4_sdf(
                    px as f32 + 0.5,
                    py as f32 + 0.5,
                    dst_x as f32,
                    dst_y as f32,
                    dst_w as f32,
                    dst_h as f32,
                    top_radius,
                    top_radius,
                    bottom_radius,
                    bottom_radius,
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

    pub fn draw_diagonal_sheen(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        top_radius: f32,
        bottom_radius: f32,
    ) {
        for py in y.max(0)..(y + h).min(self.height) {
            for px in x.max(0)..(x + w).min(self.width) {
                let d = rounded_rect_4_sdf(
                    px as f32 + 0.5,
                    py as f32 + 0.5,
                    x as f32,
                    y as f32,
                    w as f32,
                    h as f32,
                    top_radius,
                    top_radius,
                    bottom_radius,
                    bottom_radius,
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
        let Some(path) = PathBuilder::from_circle(cx, cy, radius) else {
            return;
        };
        let paint = solid_paint(c);
        self.render_tiny_region(
            (cx - radius - 1.0).floor() as i32,
            (cy - radius - 1.0).floor() as i32,
            (cx + radius + 1.0).ceil() as i32,
            (cy + radius + 1.0).ceil() as i32,
            |pm, tx| {
                pm.fill_path(&path, &paint, FillRule::Winding, tx, None);
            },
        );
    }

    pub fn stroke_circle(&mut self, cx: f32, cy: f32, radius: f32, thickness: f32, c: Color) {
        if c.a == 0 || radius <= 0.0 || thickness <= 0.0 {
            return;
        }
        let Some(path) = PathBuilder::from_circle(cx, cy, radius) else {
            return;
        };
        let r_out = radius + thickness * 0.5;
        let paint = solid_paint(c);
        let stroke = Stroke {
            width: thickness,
            ..Default::default()
        };
        self.render_tiny_region(
            (cx - r_out - 1.0).floor() as i32,
            (cy - r_out - 1.0).floor() as i32,
            (cx + r_out + 1.0).ceil() as i32,
            (cy + r_out + 1.0).ceil() as i32,
            |pm, tx| {
                pm.stroke_path(&path, &paint, &stroke, tx, None);
            },
        );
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
        self.fill_stroke_rounded_rect_tb(x, y, w, h, radius, radius, stroke_w, fill, stroke);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn fill_stroke_rounded_rect_tb(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        top_radius: f32,
        bottom_radius: f32,
        stroke_w: f32,
        fill: Color,
        stroke: Color,
    ) {
        if w <= 0 || h <= 0 || (fill.a == 0 && (stroke.a == 0 || stroke_w <= 0.0)) {
            return;
        }
        let sw = stroke_w.max(0.0).min((w.min(h) as f32) * 0.5);
        let stroke_path = if sw > 0.0 && stroke.a > 0 {
            build_rounded_rect_path(
                x as f32 + sw * 0.5,
                y as f32 + sw * 0.5,
                w as f32 - sw,
                h as f32 - sw,
                (top_radius - sw * 0.5).max(0.0),
                (bottom_radius - sw * 0.5).max(0.0),
            )
        } else {
            None
        };
        let fill_path = if fill.a > 0 {
            build_rounded_rect_path(
                x as f32,
                y as f32,
                w as f32,
                h as f32,
                top_radius,
                bottom_radius,
            )
        } else {
            None
        };

        self.render_tiny_region(x, y, x + w, y + h, |pm, tx| {
            if let Some(ref sp) = stroke_path {
                let paint = solid_paint(stroke);
                let stroke_style = Stroke {
                    width: sw,
                    ..Default::default()
                };
                pm.stroke_path(sp, &paint, &stroke_style, tx, None);
            }
            if let Some(ref fp) = fill_path {
                let mut paint = solid_paint(fill);
                if stroke_path.is_some() {
                    paint.blend_mode = BlendMode::DestinationOver;
                }
                pm.fill_path(fp, &paint, FillRule::Winding, tx, None);
            }
        });
    }

    pub fn draw_radial_glow(&mut self, cx: f32, cy: f32, radius: f32, c: Color, max_alpha: u8) {
        if radius <= 0.0 || max_alpha == 0 {
            return;
        }
        let Some(path) = PathBuilder::from_circle(cx, cy, radius) else {
            return;
        };
        let stops: Vec<GradientStop> = [0.0_f32, 0.25, 0.5, 0.75, 1.0]
            .into_iter()
            .map(|t| {
                let falloff = (1.0 - t * t).powi(2);
                let a = ((max_alpha as f32) * falloff).round().clamp(0.0, 255.0) as u8;
                GradientStop::new(t, tiny_skia::Color::from_rgba8(c.r, c.g, c.b, a))
            })
            .collect();
        let center = tiny_skia::Point::from_xy(cx, cy);
        let Some(shader) = RadialGradient::new(
            center,
            center,
            radius,
            stops,
            SpreadMode::Pad,
            Transform::identity(),
        ) else {
            return;
        };
        let paint = Paint {
            shader,
            anti_alias: true,
            ..Default::default()
        };
        self.render_tiny_region(
            (cx - radius).floor() as i32,
            (cy - radius).floor() as i32,
            (cx + radius).ceil() as i32,
            (cy + radius).ceil() as i32,
            |pm, tx| {
                pm.fill_path(&path, &paint, FillRule::Winding, tx, None);
            },
        );
    }

    fn render_tiny_region(
        &mut self,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        draw: impl FnOnce(&mut Pixmap, Transform),
    ) {
        let cx0 = x0.max(0);
        let cy0 = y0.max(0);
        let cx1 = x1.min(self.width);
        let cy1 = y1.min(self.height);
        if cx0 >= cx1 || cy0 >= cy1 {
            return;
        }
        let Some(mut pixmap) = Pixmap::new((cx1 - cx0) as u32, (cy1 - cy0) as u32) else {
            return;
        };
        let transform = Transform::from_translate(-cx0 as f32, -cy0 as f32);
        draw(&mut pixmap, transform);
        self.composite_pixmap_onto_canvas(&pixmap, cx0, cy0);
    }

    fn composite_pixmap_onto_canvas(&mut self, pixmap: &Pixmap, dst_x: i32, dst_y: i32) {
        let pw = pixmap.width() as i32;
        let ph = pixmap.height() as i32;
        let x0 = dst_x.max(0);
        let y0 = dst_y.max(0);
        let x1 = (dst_x + pw).min(self.width);
        let y1 = (dst_y + ph).min(self.height);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let src = pixmap.data();
        for py in y0..y1 {
            let sy = (py - dst_y) as usize;
            for px in x0..x1 {
                let sx = (px - dst_x) as usize;
                let s_idx = (sy * pw as usize + sx) * 4;
                let sa = src[s_idx + 3];
                if sa == 0 {
                    continue;
                }
                let d_idx = (py * self.width + px) as usize * 4;
                let sr = src[s_idx];
                let sg = src[s_idx + 1];
                let sb = src[s_idx + 2];
                if sa == 255 {
                    self.data[d_idx] = sr;
                    self.data[d_idx + 1] = sg;
                    self.data[d_idx + 2] = sb;
                    self.data[d_idx + 3] = 255;
                    continue;
                }
                let da = self.data[d_idx + 3] as u32;
                let sa_u = sa as u32;
                let inv = 255 - sa_u;
                if da == 255 {
                    let dr = self.data[d_idx] as u32;
                    let dg = self.data[d_idx + 1] as u32;
                    let db = self.data[d_idx + 2] as u32;
                    self.data[d_idx] = (sr as u32 + (dr * inv + 127) / 255).min(255) as u8;
                    self.data[d_idx + 1] = (sg as u32 + (dg * inv + 127) / 255).min(255) as u8;
                    self.data[d_idx + 2] = (sb as u32 + (db * inv + 127) / 255).min(255) as u8;
                    self.data[d_idx + 3] = 255;
                } else {
                    let out_a = sa_u + (da * inv + 127) / 255;
                    if out_a == 0 {
                        continue;
                    }
                    let d_weight = da * inv;
                    let r_pre = sr as u32 * 255 + (self.data[d_idx] as u32 * d_weight + 127) / 255;
                    let g_pre =
                        sg as u32 * 255 + (self.data[d_idx + 1] as u32 * d_weight + 127) / 255;
                    let b_pre =
                        sb as u32 * 255 + (self.data[d_idx + 2] as u32 * d_weight + 127) / 255;
                    let half = out_a / 2;
                    self.data[d_idx] = ((r_pre + half) / out_a).min(255) as u8;
                    self.data[d_idx + 1] = ((g_pre + half) / out_a).min(255) as u8;
                    self.data[d_idx + 2] = ((b_pre + half) / out_a).min(255) as u8;
                    self.data[d_idx + 3] = out_a.min(255) as u8;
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
        self.blit_cover_fit(src, src_w, src_h, dst_x, dst_y, dst_w, dst_h, 0.0, 0.0);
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

fn solid_paint(c: Color) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(c.r, c.g, c.b, c.a);
    paint.anti_alias = true;
    paint
}

fn build_rounded_rect_path(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    top_radius: f32,
    bottom_radius: f32,
) -> Option<SkiaPath> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let tr = top_radius.max(0.0).min(w * 0.5).min(h * 0.5);
    let br = bottom_radius.max(0.0).min(w * 0.5).min(h * 0.5);
    let k = CIRCLE_BEZIER_KAPPA;
    let mut pb = PathBuilder::new();
    pb.move_to(x + tr, y);
    pb.line_to(x + w - tr, y);
    if tr > 0.0 {
        pb.cubic_to(
            x + w - tr + tr * k,
            y,
            x + w,
            y + tr - tr * k,
            x + w,
            y + tr,
        );
    }
    pb.line_to(x + w, y + h - br);
    if br > 0.0 {
        pb.cubic_to(
            x + w,
            y + h - br + br * k,
            x + w - br + br * k,
            y + h,
            x + w - br,
            y + h,
        );
    }
    pb.line_to(x + br, y + h);
    if br > 0.0 {
        pb.cubic_to(
            x + br - br * k,
            y + h,
            x,
            y + h - br + br * k,
            x,
            y + h - br,
        );
    }
    pb.line_to(x, y + tr);
    if tr > 0.0 {
        pb.cubic_to(x, y + tr - tr * k, x + tr - tr * k, y, x + tr, y);
    }
    pb.close();
    pb.finish()
}

pub fn render_cartridge(game: &GameEntry, text_engine: &TextEngine) -> RenderedCart {
    let style = MediaStyle::for_game(game);
    render_standard_cartridge(game, text_engine, &style, ShellFinish::SoftStudio, None)
}

pub fn render_cartridge_for_theme(
    game: &GameEntry,
    text_engine: &TextEngine,
    theme: &Theme,
    variant: MediaRenderVariant,
) -> RenderedCart {
    render_cartridge_with_art_override(game, text_engine, theme, variant, None)
}

pub fn render_cartridge_with_art_override(
    game: &GameEntry,
    text_engine: &TextEngine,
    theme: &Theme,
    variant: MediaRenderVariant,
    art_override: Option<&RgbaImage>,
) -> RenderedCart {
    let style = MediaStyle::for_game(game);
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
                    art_override,
                );
            }
        }
    }

    match variant {
        MediaRenderVariant::Standard => render_standard_cartridge(
            game,
            text_engine,
            &style,
            ShellFinish::from_layout(theme.layout),
            art_override,
        ),
        MediaRenderVariant::InkColor => {
            render_ink_cartridge(game, text_engine, theme, &style, true, art_override)
        }
        MediaRenderVariant::InkMono => {
            render_ink_cartridge(game, text_engine, theme, &style, false, None)
        }
    }
}

/// Returns the label's normalized `(x, y, w, h)` bounds in `0.0..=1.0` inside the rendered
/// cartridge/case or disc texture so animated stickers land directly on the label well.
pub fn normalized_label_target(shape: MediaShape, is_disc_face: bool) -> (f32, f32, f32, f32) {
    if is_disc_face {
        if shape == MediaShape::UmdCase {
            const UMD_WIN_CX: f32 = 0.50;
            const UMD_WIN_CY: f32 = 0.4907;
            const UMD_WIN_R: f32 = 0.42;
            return (
                UMD_WIN_CX - UMD_WIN_R,
                UMD_WIN_CY - UMD_WIN_R,
                UMD_WIN_R * 2.0,
                UMD_WIN_R * 2.0,
            );
        }
        let diam_norm = (DISC_R_OUTER * 2.0) / DISC_TEXTURE_SIZE as f32;
        let margin = (1.0 - diam_norm) * 0.5;
        return (margin, margin, diam_norm, diam_norm);
    }

    let style = MediaStyle::for_shape(shape);
    let height = BASE_CART_HEIGHT;
    let width = ((height as f32) * style.aspect_ratio).round().max(1.0) as i32;
    let pad = 4;
    let label = default_label_bounds(shape, pad, pad, width - pad * 2, height - pad * 2);
    (
        (label.x as f32 / width as f32).clamp(0.0, 1.0),
        (label.y as f32 / height as f32).clamp(0.0, 1.0),
        (label.w as f32 / width as f32).clamp(0.0, 1.0),
        (label.h as f32 / height as f32).clamp(0.0, 1.0),
    )
}

fn resolve_cover_art_rgba(
    game: &GameEntry,
    shape: MediaShape,
    art_override: Option<&RgbaImage>,
) -> Option<(Vec<u8>, u32, u32)> {
    if let Some(img) = art_override {
        let (rgba, w, h) = trim_transparent_rgba(img.as_raw().clone(), img.width(), img.height());
        return Some(strip_jewel_baked_spine(rgba, w, h, shape));
    }
    game.boxart_path
        .as_deref()
        .and_then(|p| load_cover_artwork_rgba(p, shape))
}

fn render_standard_cartridge(
    game: &GameEntry,
    text_engine: &TextEngine,
    style: &MediaStyle,
    finish: ShellFinish,
    art_override: Option<&RgbaImage>,
) -> RenderedCart {
    let height = BASE_CART_HEIGHT;
    let width = ((height as f32) * style.aspect_ratio).round() as i32;
    let mut canvas = PixelCanvas::new(width, height);

    let pad = 4;
    let bx = pad;
    let by = pad;
    let bw = width - pad * 2;
    let bh = height - pad * 2;

    let label_rect = render_shaded_shell(&mut canvas, style, finish, bx, by, bw, bh);

    match style.shape {
        MediaShape::MasterSystem | MediaShape::Genesis | MediaShape::MsxCart => {
            canvas.draw_top_wrap_recessed_well(&label_rect, style.shell_color, 3);
        }
        MediaShape::Nes | MediaShape::Snes => {
            canvas.draw_top_wrap_recessed_well(&label_rect, style.shell_color, 1);
        }
        _ => {
            canvas.draw_recessed_label_well(&label_rect, style.shell_color);
        }
    }

    let loaded_art = resolve_cover_art_rgba(game, style.shape, art_override);
    let has_boxart = loaded_art.is_some();

    if let Some((art_rgba, aw, ah)) = loaded_art {
        blit_cart_label_artwork(&mut canvas, style.shape, &art_rgba, aw, ah, &label_rect);
    } else {
        draw_fallback_label(&mut canvas, &label_rect, style, game, text_engine);
    }

    if matches!(
        style.shape,
        MediaShape::JewelCase
            | MediaShape::SaturnLongbox
            | MediaShape::DreamcastCase
            | MediaShape::SegaCdCase
            | MediaShape::MasterSystem
            | MediaShape::Genesis
            | MediaShape::MsxCart
            | MediaShape::Nes
    ) {
        draw_post_label_overlay(
            &mut canvas,
            style.shape,
            &label_rect,
            bx,
            by,
            bw,
            bh,
            has_boxart,
            false,
            EDITORIAL_INK,
        );
    }
    if matches!(
        style.shape,
        MediaShape::JewelCase
            | MediaShape::SaturnLongbox
            | MediaShape::DreamcastCase
            | MediaShape::SegaCdCase
            | MediaShape::FamicomDisk
            | MediaShape::UmdCase
    ) {
        canvas.draw_diagonal_sheen(
            label_rect.x,
            label_rect.y,
            label_rect.w,
            label_rect.h,
            label_rect.top_radius,
            label_rect.bottom_radius,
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
    art_override: Option<&RgbaImage>,
) -> RenderedCart {
    let mut canvas = PixelCanvas::new(width, height);
    canvas.blit_stretch(shell_rgba, sw, sh, 0, 0, width, height);

    let label_rect = if let Some(norm) = theme.media_label_rect(&game.system_tag, style.shape) {
        LabelBounds::uniform(
            (norm.x * width as f32).round() as i32,
            (norm.y * height as f32).round() as i32,
            (norm.w * width as f32).round().max(12.0) as i32,
            (norm.h * height as f32).round().max(12.0) as i32,
            4.0,
        )
    } else {
        default_label_bounds(style.shape, 4, 4, width - 8, height - 8)
    };

    let loaded_art = resolve_cover_art_rgba(game, style.shape, art_override);
    if let Some((art_rgba, aw, ah)) = loaded_art {
        blit_cart_label_artwork(&mut canvas, style.shape, &art_rgba, aw, ah, &label_rect);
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
    art_override: Option<&RgbaImage>,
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

    let label_rect = render_ink_shell(&mut canvas, style.shape, bx, by, bw, bh, paper, ink);

    let mut has_boxart = false;
    if color_pop {
        let loaded_art = resolve_cover_art_rgba(game, style.shape, art_override);
        if let Some((art_rgba, aw, ah)) = loaded_art {
            has_boxart = true;
            let inner = label_rect.offset(0, 0, -2);
            blit_cart_label_artwork(&mut canvas, style.shape, &art_rgba, aw, ah, &inner);
            canvas.fill_stroke_label(&label_rect, 1.6, Color::rgba(0, 0, 0, 0), ink);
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
        canvas.fill_stroke_label(&label_rect, 1.5, paper, ink);
        draw_ink_mono_interior(&mut canvas, &label_rect, style.shape, bx, by, bw, bh, ink);
    }

    draw_post_label_overlay(
        &mut canvas,
        style.shape,
        &label_rect,
        bx,
        by,
        bw,
        bh,
        has_boxart,
        true,
        ink,
    );

    RenderedCart {
        width,
        height,
        rgba: canvas.data,
    }
}

fn blit_cart_label_artwork(
    canvas: &mut PixelCanvas,
    shape: MediaShape,
    src: &[u8],
    src_w: u32,
    src_h: u32,
    rect: &LabelBounds,
) {
    // Master System labels are wide textual strips whose scanned aspect ratios
    // vary between ~5.2:1 and ~7.0:1; fitting the full width avoids clipping
    // title lettering or the SEGA logo at the edges.
    if shape == MediaShape::MasterSystem && src_h > 0 && rect.h > 0 {
        let src_ar = src_w as f32 / src_h as f32;
        let dst_ar = rect.w as f32 / rect.h as f32;
        if src_ar >= 4.0 && src_ar > dst_ar && src_ar <= dst_ar * 1.45 {
            canvas.blit_stretch(src, src_w, src_h, rect.x, rect.y, rect.w, rect.h);
            return;
        }
    }
    canvas.blit_cover_fit_label(src, src_w, src_h, rect);
}

#[allow(clippy::too_many_arguments)]
fn draw_ink_fallback_label(
    canvas: &mut PixelCanvas,
    rect: &LabelBounds,
    style: &MediaStyle,
    game: &GameEntry,
    text_engine: &TextEngine,
    paper: Color,
    ink: Color,
    accent: Color,
) {
    if style.shape == MediaShape::MasterSystem {
        draw_sms_ink_fallback_label(canvas, rect, game, text_engine, paper, ink);
        return;
    }
    canvas.fill_stroke_label(rect, 1.6, paper, ink);

    let band_h = (rect.h / 5).clamp(20, 28);
    let band_col = accent.lerp(style.accent_color, 0.35);
    fill_clipped_top_band(canvas, &rect.offset(0, 0, -2), band_h, band_col);
    canvas.fill_rect_blend(rect.x + 2, rect.y + band_h + 2, rect.w - 4, 1, ink);

    let left_inset = if style.shape == MediaShape::DreamcastCase {
        (rect.w as f32 * 0.145).round() as i32
    } else {
        0
    };
    let text_x0 = rect.x + left_inset;
    let text_w = (rect.w - left_inset).max(24);

    let tag_size = (band_h as f32 * 0.54).clamp(11.0, 15.0);
    let tag_w = text_engine.measure_width(&game.system_tag, tag_size);
    let tag_x = text_x0 + (text_w - tag_w) / 2;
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

    let body_w = (text_w - 18).max(20);
    let title_size = if text_w >= 170 { 15.5 } else { 13.0 };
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
            text_x0 + (text_w - lw) / 2,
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
        text_x0 + (text_w - id_w) / 2,
        rect.y + rect.h - 16,
        id_size,
        ink.with_alpha(165),
    );
}

fn fill_clipped_top_band(canvas: &mut PixelCanvas, rect: &LabelBounds, band_h: i32, col: Color) {
    let x0 = rect.x.max(0);
    let y0 = rect.y.max(0);
    let x1 = (rect.x + rect.w).min(canvas.width);
    let y1 = (rect.y + band_h).min(rect.y + rect.h).min(canvas.height);
    for py in y0..y1 {
        for px in x0..x1 {
            let d = rect.sdf(px as f32 + 0.5, py as f32 + 0.5);
            let cov = (0.5 - d).clamp(0.0, 1.0);
            if cov > 0.0 {
                let a = ((col.a as f32) * cov).round() as u8;
                canvas.blend_px(px, py, col.with_alpha(a));
            }
        }
    }
}

fn draw_fallback_label(
    canvas: &mut PixelCanvas,
    rect: &LabelBounds,
    style: &MediaStyle,
    game: &GameEntry,
    text_engine: &TextEngine,
) {
    if style.shape == MediaShape::MasterSystem {
        draw_sms_fallback_label(canvas, rect, game, text_engine);
        return;
    }
    canvas.fill_label(rect, LABEL_PAPER_COLOR);

    let band_h = (rect.h / 5).clamp(20, 30);
    fill_clipped_top_band(canvas, rect, band_h, style.accent_color);

    let left_inset = if style.shape == MediaShape::DreamcastCase {
        (rect.w as f32 * 0.145).round() as i32
    } else {
        0
    };
    let text_x0 = rect.x + left_inset;
    let text_w = (rect.w - left_inset).max(24);

    let tag_size = (band_h as f32 * 0.56).clamp(11.0, 16.0);
    let tag_w = text_engine.measure_width(&game.system_tag, tag_size);
    let tag_x = text_x0 + (text_w - tag_w) / 2;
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
    let body_w = (text_w - title_pad * 2).max(20);
    let title_size = if text_w >= 170 { 16.0 } else { 13.5 };
    let lines = text_engine.wrap_lines(&game.title, title_size, body_w, 4);
    let lh = text_engine.line_height(title_size) + 2;
    let total_text_h = (lines.len() as i32) * lh;
    let body_top = rect.y + band_h + 6;
    let body_h = (rect.h - band_h - 26).max(lh);
    let start_y = body_top + ((body_h - total_text_h) / 2).max(2);

    for (idx, line) in lines.iter().enumerate() {
        let lw = text_engine.measure_width(line, title_size);
        let lx = text_x0 + (text_w - lw) / 2;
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
        text_x0 + (text_w - id_w) / 2,
        rect.y + rect.h - 17,
        id_size,
        LABEL_MUTED_INK,
    );
}

fn draw_sms_grid_lines(canvas: &mut PixelCanvas, rect: &LabelBounds, col: Color) {
    let cell = (rect.h as f32 / 5.0).round().max(8.0) as i32;
    let x0 = rect.x + 2;
    let y0 = rect.y + 2;
    let x1 = rect.x + rect.w - 2;
    let y1 = rect.y + rect.h - 2;
    let mut gx = x0 + cell;
    while gx < x1 {
        canvas.fill_rect_blend(gx, y0, 1, y1 - y0, col);
        gx += cell;
    }
    let mut gy = y0 + cell;
    while gy < y1 {
        canvas.fill_rect_blend(x0, gy, x1 - x0, 1, col);
        gy += cell;
    }
}

fn draw_sms_title_lines(
    canvas: &mut PixelCanvas,
    text_engine: &TextEngine,
    title: &str,
    text_x: i32,
    rect: &LabelBounds,
    max_w: i32,
    col: Color,
) {
    let font_size = 15.0;
    let lines = text_engine.wrap_lines(title, font_size, max_w.max(24), 2);
    let lh = text_engine.line_height(font_size) + 2;
    let total_h = (lines.len() as i32) * lh;
    let start_y = rect.y + ((rect.h - total_h) / 2).max(2);
    for (idx, line) in lines.iter().enumerate() {
        text_engine.draw_into_rgba(
            &mut canvas.data,
            canvas.width,
            canvas.height,
            line,
            text_x,
            start_y + idx as i32 * lh,
            font_size,
            col,
        );
    }
}

fn draw_sms_fallback_label(
    canvas: &mut PixelCanvas,
    rect: &LabelBounds,
    game: &GameEntry,
    text_engine: &TextEngine,
) {
    let sms_red = Color::rgb(176, 30, 28);
    let grid_col = Color::rgba(16, 16, 20, 205);
    canvas.fill_label(rect, sms_red);
    draw_sms_grid_lines(canvas, rect, grid_col);
    draw_sms_title_lines(
        canvas,
        text_engine,
        &game.title,
        rect.x + 14,
        rect,
        (rect.w - 28).max(24),
        Color::rgb(255, 255, 255),
    );
}

fn draw_sms_ink_fallback_label(
    canvas: &mut PixelCanvas,
    rect: &LabelBounds,
    game: &GameEntry,
    text_engine: &TextEngine,
    paper: Color,
    ink: Color,
) {
    canvas.fill_stroke_label(rect, 1.6, paper, ink);
    draw_sms_grid_lines(canvas, rect, ink.with_alpha(95));
    canvas.fill_rect_blend(rect.x + 4, rect.y + 4, 6, (rect.h - 8).max(4), ink);
    draw_sms_title_lines(
        canvas,
        text_engine,
        &game.title,
        rect.x + 16,
        rect,
        (rect.w - 28).max(24),
        ink,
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

pub fn trim_transparent_rgba(rgba: Vec<u8>, w: u32, h: u32) -> (Vec<u8>, u32, u32) {
    if w == 0 || h == 0 || rgba.len() < (w as usize * h as usize * 4) {
        return (rgba, w, h);
    }
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut found = false;

    for y in 0..h {
        let row_offset = (y * w) as usize;
        for x in 0..w {
            if rgba[(row_offset + x as usize) * 4 + 3] > ARTWORK_ALPHA_TRIM_THRESHOLD {
                found = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }

    if !found || (min_x == 0 && min_y == 0 && max_x + 1 == w && max_y + 1 == h) {
        return (rgba, w, h);
    }

    let trimmed_w = max_x - min_x + 1;
    let trimmed_h = max_y - min_y + 1;
    let mut out = Vec::with_capacity((trimmed_w * trimmed_h * 4) as usize);
    let src_stride = (w * 4) as usize;
    let x_start = (min_x * 4) as usize;
    let row_bytes = (trimmed_w * 4) as usize;
    for y in min_y..=max_y {
        let row_start = (y as usize) * src_stride + x_start;
        out.extend_from_slice(&rgba[row_start..row_start + row_bytes]);
    }
    (out, trimmed_w, trimmed_h)
}

const JEWEL_BAKED_SPINE_MIN_AR: f32 = 1.08;
const JEWEL_BAKED_SPINE_MAX_TRIM_RATIO: f32 = 0.112;

pub fn load_artwork_rgba(path: &Path) -> Option<(Vec<u8>, u32, u32)> {
    let (rgba, w, h) = load_image_rgba(path)?;
    Some(trim_transparent_rgba(rgba, w, h))
}

fn load_cover_artwork_rgba(path: &Path, shape: MediaShape) -> Option<(Vec<u8>, u32, u32)> {
    let (rgba, w, h) = load_artwork_rgba(path)?;
    Some(strip_jewel_baked_spine(rgba, w, h, shape))
}

fn strip_jewel_baked_spine(
    rgba: Vec<u8>,
    w: u32,
    h: u32,
    shape: MediaShape,
) -> (Vec<u8>, u32, u32) {
    if matches!(
        shape,
        MediaShape::JewelCase | MediaShape::DreamcastCase | MediaShape::SegaCdCase
    ) && h > 0
        && (w as f32 / h as f32) > JEWEL_BAKED_SPINE_MIN_AR
    {
        let max_trim = (w as f32 * JEWEL_BAKED_SPINE_MAX_TRIM_RATIO).round() as u32;
        let trim_left = w.saturating_sub(h).min(max_trim);
        if trim_left > 0 && trim_left < w {
            let new_w = w - trim_left;
            let mut out = vec![0u8; (new_w * h * 4) as usize];
            for y in 0..h {
                let src_off = ((y * w + trim_left) * 4) as usize;
                let dst_off = ((y * new_w) * 4) as usize;
                let row_bytes = (new_w * 4) as usize;
                out[dst_off..dst_off + row_bytes]
                    .copy_from_slice(&rgba[src_off..src_off + row_bytes]);
            }
            return (out, new_w, h);
        }
    }
    (rgba, w, h)
}

/// Premultiplied-alpha area-averaged box filter for crisp downscaling without
/// aliasing/doubling fine text and logos on high-res cartridge artwork.
pub(crate) fn sample_area_box(src: &[u8], w: u32, h: u32, cx: f32, cy: f32, step: f32) -> Color {
    let half = step * 0.5;
    let x0_f = (cx - half).clamp(0.0, w as f32);
    let x1_f = (cx + half).clamp(0.0, w as f32);
    let y0_f = (cy - half).clamp(0.0, h as f32);
    let y1_f = (cy + half).clamp(0.0, h as f32);

    let ix0 = (x0_f.floor() as u32).min(w.saturating_sub(1));
    let ix1 = ((x1_f.ceil() as u32).saturating_sub(1)).min(w.saturating_sub(1));
    let iy0 = (y0_f.floor() as u32).min(h.saturating_sub(1));
    let iy1 = ((y1_f.ceil() as u32).saturating_sub(1)).min(h.saturating_sub(1));

    let mut sum_r = 0.0_f32;
    let mut sum_g = 0.0_f32;
    let mut sum_b = 0.0_f32;
    let mut sum_a = 0.0_f32;
    let mut sum_w = 0.0_f32;

    for y in iy0..=iy1 {
        let wy = ((y as f32 + 1.0).min(y1_f) - (y as f32).max(y0_f)).max(0.0);
        if wy <= 0.0 {
            continue;
        }
        for x in ix0..=ix1 {
            let wx = ((x as f32 + 1.0).min(x1_f) - (x as f32).max(x0_f)).max(0.0);
            let weight = wx * wy;
            if weight <= 0.0 {
                continue;
            }
            let p = read_px(src, w, x, y);
            let a = (p.a as f32 / 255.0) * weight;
            sum_r += p.r as f32 * a;
            sum_g += p.g as f32 * a;
            sum_b += p.b as f32 * a;
            sum_a += a;
            sum_w += weight;
        }
    }

    if sum_w <= 1e-6 || sum_a <= 1e-6 {
        return Color::rgba(0, 0, 0, 0);
    }
    let out_a = ((sum_a / sum_w) * 255.0).round().clamp(0.0, 255.0) as u8;
    let inv_a = 1.0 / sum_a;
    Color::rgba(
        (sum_r * inv_a).round().clamp(0.0, 255.0) as u8,
        (sum_g * inv_a).round().clamp(0.0, 255.0) as u8,
        (sum_b * inv_a).round().clamp(0.0, 255.0) as u8,
        out_a,
    )
}

pub(crate) fn sample_bilinear(src: &[u8], w: u32, h: u32, x: f32, y: f32) -> Color {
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

    let weights = [
        (p00, (1.0 - fx) * (1.0 - fy)),
        (p10, fx * (1.0 - fy)),
        (p01, (1.0 - fx) * fy),
        (p11, fx * fy),
    ];

    let mut ra = 0.0f32;
    let mut ga = 0.0f32;
    let mut ba = 0.0f32;
    let mut a = 0.0f32;
    for (c, wt) in weights {
        let alpha_norm = c.a as f32 / 255.0;
        let pw = wt * alpha_norm;
        ra += c.r as f32 * pw;
        ga += c.g as f32 * pw;
        ba += c.b as f32 * pw;
        a += pw;
    }

    if a <= 1e-4 {
        return Color::rgba(0, 0, 0, 0);
    }
    let r = (ra / a).round().clamp(0.0, 255.0) as u8;
    let g = (ga / a).round().clamp(0.0, 255.0) as u8;
    let b = (ba / a).round().clamp(0.0, 255.0) as u8;
    let out_a = (a * 255.0).round().clamp(0.0, 255.0) as u8;
    Color::rgba(r, g, b, out_a)
}

fn read_px(src: &[u8], w: u32, x: u32, y: u32) -> Color {
    let idx = ((y * w + x) * 4) as usize;
    Color::rgba(src[idx], src[idx + 1], src[idx + 2], src[idx + 3])
}

pub fn shift_color(c: Color, delta: i16) -> Color {
    let apply = |v: u8| -> u8 { (v as i16 + delta).clamp(0, 255) as u8 };
    Color::rgba(apply(c.r), apply(c.g), apply(c.b), c.a)
}

pub(crate) const DISC_TEXTURE_SIZE: i32 = 196;
const DISC_R_OUTER: f32 = 95.0;
const DISC_R_RIM_INNER: f32 = 90.0;
const DISC_R_CLAMP: f32 = 27.0;
const DISC_R_HOLE: f32 = 12.5;
const TRAY_INTERIOR_COLOR: Color = Color::rgb(28, 31, 38);

pub const DISC_OUTER_WIDTH_RATIO: f32 = (DISC_R_OUTER * 2.0) / DISC_TEXTURE_SIZE as f32;
pub const FDS_FLOPPY_WIDTH_RATIO: f32 = 0.80;
pub const UMD_SHELL_WIDTH_RATIO: f32 = 0.90;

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
    if matches!(
        shape,
        MediaShape::JewelCase
            | MediaShape::SaturnLongbox
            | MediaShape::DreamcastCase
            | MediaShape::SegaCdCase
    ) {
        let spine_w = (bw as f32 * 0.095).round().max(12.0) as i32;
        let tray_x = pad + spine_w + 3;
        let tray_w = bw - spine_w - 6;
        let cx = tray_x as f32 + tray_w as f32 * 0.5;
        let cy = height as f32 * 0.5;
        let r = ((tray_w - 8).min(bh - 10) as f32 * 0.5).min(95.0);
        (cx, cy, r)
    } else if shape == MediaShape::FamicomDisk {
        let cx = width as f32 * 0.5;
        let cy = height as f32 * 0.5;
        let r = bh as f32 * 0.47;
        (cx, cy, r)
    } else if shape == MediaShape::UmdCase {
        let cx = width as f32 * 0.5;
        let cy = height as f32 * 0.5;
        let r = ((bw - 16).min(bh - 20) as f32 * 0.5).min(68.0);
        (cx, cy, r)
    } else {
        let cx = width as f32 * 0.5;
        let cy = height as f32 * 0.5;
        let r = ((bw - 12).min(bh - 12) as f32 * 0.5).min(72.0);
        (cx, cy, r)
    }
}

fn circle_coverage(dist: f32, radius: f32) -> f32 {
    (radius + 0.5 - dist).clamp(0.0, 1.0)
}

pub(crate) fn annulus_coverage(dist: f32, r_inner: f32, r_outer: f32) -> f32 {
    let inner = (dist - r_inner + 0.5).clamp(0.0, 1.0);
    let outer = (r_outer + 0.5 - dist).clamp(0.0, 1.0);
    inner.min(outer)
}

pub fn render_disc_tray_for_theme(game: &GameEntry, theme: &Theme) -> RenderedCart {
    let style = MediaStyle::for_game(game);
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

    if matches!(
        style.shape,
        MediaShape::JewelCase
            | MediaShape::SaturnLongbox
            | MediaShape::DreamcastCase
            | MediaShape::SegaCdCase
            | MediaShape::FamicomDisk
            | MediaShape::UmdCase
    ) {
        let _ = render_ink_shell(&mut canvas, style.shape, bx, by, bw, bh, paper, ink);
    } else {
        let w = bw as f32;
        let h = bh as f32;
        for py in by.max(0)..(by + bh).min(canvas.height) {
            for px in bx.max(0)..(bx + bw).min(canvas.width) {
                let rx = px as f32 + 0.5 - bx as f32;
                let ry = py as f32 + 0.5 - by as f32;
                let d = cart_shapes::shell_sdf(style.shape, rx, ry, w, h);
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                let base = if d > -2.5 {
                    paper.lerp(ink, (d + 2.5).clamp(0.0, 1.0))
                } else {
                    paper
                };
                canvas.blend_px(
                    px,
                    py,
                    base.with_alpha(((base.a as f32) * cov).round() as u8),
                );
            }
        }
    }

    if style.shape == MediaShape::FamicomDisk {
        let bay_x = bx + (bw as f32 * 0.09).round() as i32;
        let bay_y = by + (bh as f32 * 0.06).round() as i32;
        let bay_w = (bw as f32 * 0.82).round() as i32;
        let bay_h = (bh as f32 * 0.85).round() as i32;
        let bay = LabelBounds::uniform(bay_x, bay_y, bay_w, bay_h, 3.0);
        canvas.fill_stroke_label(&bay, 1.4, Color::rgba(0, 0, 0, 0), ink.with_alpha(170));
        let notch_w = (bay_w as f32 * 0.24).round() as i32;
        canvas.fill_rect_blend(
            bay_x + (bay_w - notch_w) / 2,
            bay_y + bay_h - 4,
            notch_w,
            3,
            ink.with_alpha(130),
        );
    } else if style.shape == MediaShape::UmdCase {
        let bay_w = (bw as f32 * 0.80).round() as i32;
        let bay_h = ((bay_w as f32 * 1.04).round() as i32).min(bh - 28);
        let bay_x = bx + (bw - bay_w) / 2;
        let bay_y = by + (bh - bay_h) / 2;
        let cradle_r = bay_w as f32 * 0.48;
        let bay = LabelBounds::asymmetric(bay_x, bay_y, bay_w, bay_h, cradle_r, 8.0);
        canvas.fill_stroke_label(&bay, 1.3, Color::rgba(0, 0, 0, 0), ink.with_alpha(170));
        let notch_w = (bay_w as f32 * 0.28).round() as i32;
        canvas.fill_rect_blend(
            bay_x + (bay_w - notch_w) / 2,
            bay_y + bay_h - 4,
            notch_w,
            3,
            ink.with_alpha(130),
        );
    } else {
        let (well_cx, well_cy, well_r) = compute_well_geometry(style.shape, width, height);
        canvas.stroke_circle(well_cx, well_cy, well_r, 1.5, ink.with_alpha(175));
        canvas.stroke_circle(well_cx, well_cy, 18.0, 1.5, ink);
        canvas.stroke_circle(well_cx, well_cy, 6.0, 1.5, ink);
    }

    RenderedCart {
        width,
        height,
        rgba: canvas.data,
    }
}

pub fn render_disc_tray(game: &GameEntry) -> RenderedCart {
    let style = MediaStyle::for_game(game);
    let height = BASE_CART_HEIGHT;
    let width = ((height as f32) * style.aspect_ratio).round() as i32;
    let mut canvas = PixelCanvas::new(width, height);

    let pad = 4;
    let bx = pad;
    let by = pad;
    let bw = width - pad * 2;
    let bh = height - pad * 2;

    if style.shape == MediaShape::UmdCase {
        canvas.fill_beveled_rounded_rect(bx, by, bw, bh, 5.0, Color::rgb(214, 220, 230));
        canvas.fill_rounded_rect(
            bx + 4,
            by + 4,
            bw - 8,
            bh - 8,
            4.0,
            Color::rgb(198, 206, 218),
        );
        canvas.fill_rounded_rect(
            bx + 3,
            by + 4,
            4,
            bh - 8,
            1.5,
            Color::rgba(255, 255, 255, 145),
        );
        let bay_w = (bw as f32 * 0.80).round() as i32;
        let bay_h = ((bay_w as f32 * 1.04).round() as i32).min(bh - 28);
        let bay_x = bx + (bw - bay_w) / 2;
        let bay_y = by + (bh - bay_h) / 2;
        let cradle_r = bay_w as f32 * 0.48;
        let bay_outer = LabelBounds::asymmetric(bay_x, bay_y, bay_w, bay_h, cradle_r, 8.0);
        canvas.fill_stroke_label(
            &bay_outer,
            1.5,
            Color::rgb(176, 184, 200),
            Color::rgb(142, 150, 166),
        );
        let bay_inner = LabelBounds::asymmetric(
            bay_x + 2,
            bay_y + 2,
            bay_w - 4,
            bay_h - 4,
            cradle_r - 2.0,
            6.5,
        );
        canvas.fill_stroke_label(
            &bay_inner,
            1.0,
            Color::rgb(176, 184, 200),
            Color::rgb(228, 234, 244),
        );
        let notch_w = (bay_w as f32 * 0.28).round() as i32;
        canvas.fill_rounded_rect(
            bay_x + (bay_w - notch_w) / 2,
            bay_y + bay_h - 5,
            notch_w,
            7,
            2.5,
            Color::rgb(156, 164, 180),
        );
        return RenderedCart {
            width,
            height,
            rgba: canvas.data,
        };
    }

    if style.shape == MediaShape::FamicomDisk {
        canvas.fill_beveled_rounded_rect(bx, by, bw, bh, 4.0, Color::rgb(214, 220, 230));
        canvas.fill_rounded_rect(
            bx + 4,
            by + 4,
            bw - 8,
            bh - 8,
            3.0,
            Color::rgb(196, 204, 218),
        );
        let bay_x = bx + (bw as f32 * 0.085).round() as i32;
        let bay_y = by + (bh as f32 * 0.055).round() as i32;
        let bay_w = (bw as f32 * 0.83).round() as i32;
        let bay_h = (bh as f32 * 0.85).round() as i32;
        canvas.fill_rounded_rect(
            bay_x,
            bay_y - 1,
            bay_w,
            bay_h + 1,
            3.0,
            Color::rgb(142, 150, 166),
        );
        canvas.fill_rounded_rect(
            bay_x,
            bay_y + 1,
            bay_w,
            bay_h,
            3.0,
            Color::rgb(230, 236, 244),
        );
        canvas.fill_rounded_rect(bay_x, bay_y, bay_w, bay_h, 3.0, Color::rgb(174, 182, 198));
        let notch_w = (bay_w as f32 * 0.28).round() as i32;
        canvas.fill_rounded_rect(
            bay_x + (bay_w - notch_w) / 2,
            bay_y + bay_h - 6,
            notch_w,
            8,
            2.5,
            Color::rgb(156, 164, 180),
        );
        return RenderedCart {
            width,
            height,
            rgba: canvas.data,
        };
    }

    if matches!(
        style.shape,
        MediaShape::JewelCase
            | MediaShape::SaturnLongbox
            | MediaShape::DreamcastCase
            | MediaShape::SegaCdCase
    ) {
        canvas.fill_beveled_rounded_rect(bx, by, bw, bh, 5.0, Color::rgb(190, 198, 212));
        let spine_w = (bw as f32 * 0.095).round().max(12.0) as i32;
        canvas.fill_rounded_rect(bx + 2, by + 2, spine_w, bh - 4, 3.0, Color::rgb(30, 32, 36));
        if style.shape == MediaShape::JewelCase {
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
        }
        canvas.fill_rounded_rect(
            bx + spine_w + 3,
            by + 3,
            bw - spine_w - 6,
            bh - 6,
            3.0,
            TRAY_INTERIOR_COLOR,
        );
        draw_tray_ribs(
            &mut canvas,
            bx + spine_w + 6,
            by + 6,
            bw - spine_w - 12,
            bh - 12,
        );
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
            let corner_diag = (angle.abs() - std::f32::consts::FRAC_PI_4)
                .abs()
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
                let ring_col = if dx + dy < 0.0 {
                    bevel_dark
                } else {
                    bevel_light
                };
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
                    let sector =
                        ((angle + std::f32::consts::PI) / (std::f32::consts::TAU / 3.0)).fract();
                    let is_notch = !(0.12..0.88).contains(&sector);
                    let tooth_col = if is_notch {
                        Color::rgb(17, 19, 25)
                    } else if dx + dy < 0.0 {
                        Color::rgb(86, 93, 108)
                    } else {
                        Color::rgb(58, 63, 74)
                    };
                    canvas.blend_px(
                        px,
                        py,
                        tooth_col.with_alpha((hub_cov * 255.0).round() as u8),
                    );
                } else {
                    let flange_col = if dist > 16.5 {
                        Color::rgb(18, 20, 26)
                    } else {
                        Color::rgb(40, 44, 54)
                    };
                    canvas.blend_px(
                        px,
                        py,
                        flange_col.with_alpha((hub_cov * 255.0).round() as u8),
                    );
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
    render_disc_with_art_override(game, text_engine, theme, None)
}

pub fn render_disc_with_art_override(
    game: &GameEntry,
    text_engine: &TextEngine,
    theme: &Theme,
    disc_override: Option<&RgbaImage>,
) -> RenderedCart {
    let style = MediaStyle::for_game(game);
    let size = DISC_TEXTURE_SIZE;
    let mut canvas = PixelCanvas::new(size, size);
    let is_ink = theme.layout == LayoutMode::EditorialInk;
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
    if style.shape == MediaShape::FamicomDisk {
        draw_fds_disk_card(&mut canvas, is_ink, paper, ink);
        return RenderedCart {
            width: size,
            height: size,
            rgba: canvas.data,
        };
    }
    if style.shape == MediaShape::UmdCase {
        draw_umd_shell_media(&mut canvas, game, &style, is_ink, paper, ink, disc_override);
        return RenderedCart {
            width: size,
            height: size,
            rgba: canvas.data,
        };
    }

    let overlay_path = theme.disc_overlay_path();
    render_optical_disc_canvas(
        game,
        &style,
        text_engine,
        overlay_path.as_deref(),
        disc_override,
    )
}

pub fn render_disc_media(game: &GameEntry, text_engine: &TextEngine) -> RenderedCart {
    let style = MediaStyle::for_game(game);
    if style.shape == MediaShape::FamicomDisk {
        let size = DISC_TEXTURE_SIZE;
        let mut canvas = PixelCanvas::new(size, size);
        draw_fds_disk_card(&mut canvas, false, EDITORIAL_PAPER, EDITORIAL_INK);
        return RenderedCart {
            width: size,
            height: size,
            rgba: canvas.data,
        };
    }
    if style.shape == MediaShape::UmdCase {
        let size = DISC_TEXTURE_SIZE;
        let mut canvas = PixelCanvas::new(size, size);
        draw_umd_shell_media(
            &mut canvas,
            game,
            &style,
            false,
            EDITORIAL_PAPER,
            EDITORIAL_INK,
            None,
        );
        return RenderedCart {
            width: size,
            height: size,
            rgba: canvas.data,
        };
    }
    render_optical_disc_canvas(game, &style, text_engine, None, None)
}

pub fn resolve_disc_art_path(game: &GameEntry) -> Option<std::path::PathBuf> {
    if let Some(boxart) = game.boxart_path.as_deref() {
        if let (Some(parent), Some(stem)) = (boxart.parent(), boxart.file_stem()) {
            let candidate = parent.join(format!("{}.disc.png", stem.to_string_lossy()));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    if let (Some(rom_dir), Some(stem)) = (game.rom_path.parent(), game.rom_path.file_stem()) {
        let candidate = rom_dir
            .join(".media")
            .join(format!("{}.disc.png", stem.to_string_lossy()));
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn resolve_dedicated_disc_rgba(
    game: &GameEntry,
    disc_override: Option<&RgbaImage>,
) -> Option<(Vec<u8>, u32, u32)> {
    if let Some(img) = disc_override {
        return Some(trim_transparent_rgba(
            img.as_raw().clone(),
            img.width(),
            img.height(),
        ));
    }
    resolve_disc_art_path(game)
        .as_deref()
        .and_then(load_artwork_rgba)
}

fn render_optical_disc_canvas(
    game: &GameEntry,
    style: &MediaStyle,
    text_engine: &TextEngine,
    overlay_path: Option<&Path>,
    disc_override: Option<&RgbaImage>,
) -> RenderedCart {
    let size = DISC_TEXTURE_SIZE;
    let mut canvas = PixelCanvas::new(size, size);
    let cx = size as f32 * 0.5;
    let cy = size as f32 * 0.5;

    if let Some((disc_rgba, dw, dh)) = resolve_dedicated_disc_rgba(game, disc_override) {
        draw_dedicated_disc_face(&mut canvas, cx, cy, &disc_rgba, dw, dh);
        if let Some(ov_path) = overlay_path {
            if let Some((ov_rgba, ow, oh)) = load_image_rgba(ov_path) {
                canvas.blit_stretch(&ov_rgba, ow, oh, 0, 0, size, size);
            }
        }
        draw_disc_sheen_only(&mut canvas, cx, cy);
    } else {
        let loaded_art = game
            .boxart_path
            .as_deref()
            .and_then(|p| load_cover_artwork_rgba(p, style.shape));
        if let Some((art_rgba, aw, ah)) = loaded_art {
            draw_disc_art_face(&mut canvas, cx, cy, &art_rgba, aw, ah);
        } else {
            draw_disc_fallback_face(&mut canvas, cx, cy, style, game, text_engine);
        }

        if let Some(ov_path) = overlay_path {
            if let Some((ov_rgba, ow, oh)) = load_image_rgba(ov_path) {
                canvas.blit_stretch(&ov_rgba, ow, oh, 0, 0, size, size);
            }
        }

        draw_disc_rings_and_sheen(&mut canvas, cx, cy);
    }

    RenderedCart {
        width: size,
        height: size,
        rgba: canvas.data,
    }
}

fn fds_card_sdf(rx: f32, ry: f32, w: f32, h: f32) -> f32 {
    let d_body = rounded_rect_sdf(rx, ry, 0.0, 0.0, w, h, 4.0);
    let notch_w = (w * 0.045).max(5.0);
    let notch_h = (h * 0.042).max(5.0);
    let nl = rounded_rect_sdf(rx, ry, -2.0, -2.0, notch_w + 2.0, notch_h + 2.0, 1.0);
    let nr = rounded_rect_sdf(rx, ry, w - notch_w, -2.0, notch_w + 2.0, notch_h + 2.0, 1.0);
    d_body.max(-nl).max(-nr)
}

fn draw_fds_disk_card(canvas: &mut PixelCanvas, is_ink: bool, paper: Color, ink: Color) {
    const FDS_YELLOW: Color = Color::rgb(242, 186, 18);
    const FDS_YELLOW_HI: Color = Color::rgb(252, 208, 60);
    const FDS_YELLOW_LO: Color = Color::rgb(206, 152, 10);
    const FDS_READ_DARK: Color = Color::rgb(24, 24, 28);
    const FDS_MAGNETIC: Color = Color::rgb(44, 38, 34);
    const FDS_HUB_SILVER: Color = Color::rgb(198, 204, 214);
    const FDS_LABEL_HEADER: Color = Color::rgb(42, 46, 54);
    const FDS_LABEL_BODY: Color = Color::rgb(220, 224, 230);

    let size = canvas.width.min(canvas.height);
    let cw = (size as f32 * FDS_FLOPPY_WIDTH_RATIO).round() as i32;
    let ch = (size as f32 * 0.92).round() as i32;
    let cx0 = (canvas.width - cw) / 2;
    let cy0 = (canvas.height - ch) / 2;
    let w = cw as f32;
    let h = ch as f32;

    for py in (cy0 - 1).max(0)..(cy0 + ch + 1).min(canvas.height) {
        for px in (cx0 - 1).max(0)..(cx0 + cw + 1).min(canvas.width) {
            let rx = px as f32 + 0.5 - cx0 as f32;
            let ry = py as f32 + 0.5 - cy0 as f32;
            let d = fds_card_sdf(rx, ry, w, h);
            let cov = (0.5 - d).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            let base = if is_ink {
                if d > -2.4 {
                    paper.lerp(ink, ((d + 2.4) / 1.2).clamp(0.0, 1.0))
                } else {
                    paper
                }
            } else {
                let mut col = FDS_YELLOW.lerp(FDS_YELLOW_LO, (ry / h) * 0.25);
                if d > -2.2 {
                    let shade = if ry < h * 0.5 && rx < w * 0.7 {
                        FDS_YELLOW_HI
                    } else {
                        FDS_YELLOW_LO
                    };
                    col = col.lerp(shade, ((d + 2.2) / 2.2).clamp(0.0, 0.75));
                }
                col
            };
            canvas.blend_px(
                px,
                py,
                base.with_alpha(((base.a as f32) * cov).round() as u8),
            );
        }
    }

    let win_w = (w * 0.105).round().max(12.0) as i32;
    let win_y = cy0 + (h * 0.042).round() as i32;
    let win_h = (h * 0.295).round() as i32;
    let win_x = cx0 + (cw - win_w) / 2;

    let guide_offset = (w * 0.085).round().max(10.0) as i32;
    let guide_col = if is_ink {
        ink.with_alpha(95)
    } else {
        FDS_YELLOW_LO
    };
    canvas.fill_rect_blend(win_x - guide_offset, win_y + 2, 2, win_h - 4, guide_col);
    canvas.fill_rect_blend(
        win_x + win_w + guide_offset - 2,
        win_y + 2,
        2,
        win_h - 4,
        guide_col,
    );

    if is_ink {
        canvas.fill_stroke_rounded_rect(win_x, win_y, win_w, win_h, 2.0, 1.2, paper, ink);
        canvas.fill_rect_blend(win_x + 3, win_y + 3, (win_w - 6).max(3), win_h - 6, ink);
    } else {
        canvas.fill_rounded_rect(
            win_x - 1,
            win_y - 1,
            win_w + 2,
            win_h + 2,
            2.5,
            FDS_YELLOW_LO,
        );
        canvas.fill_rounded_rect(win_x, win_y, win_w, win_h, 2.0, FDS_READ_DARK);
        canvas.fill_rect_blend(
            win_x + 3,
            win_y + 3,
            (win_w - 6).max(3),
            win_h - 6,
            FDS_MAGNETIC,
        );
    }

    let hub_cx = cx0 as f32 + w * 0.5;
    let hub_cy = cy0 as f32 + h * 0.46;
    let hub_outer_r = (w * 0.135).max(15.0);
    let hub_hole_r = (w * 0.042).max(5.0);
    if is_ink {
        canvas.fill_circle(hub_cx, hub_cy, hub_outer_r, paper);
        canvas.stroke_circle(hub_cx, hub_cy, hub_outer_r, 1.4, ink);
        canvas.stroke_circle(hub_cx, hub_cy, hub_hole_r, 1.2, ink);
        canvas.fill_circle(hub_cx + hub_outer_r * 0.48, hub_cy + 1.0, 2.2, ink);
    } else {
        canvas.fill_circle(hub_cx, hub_cy, hub_outer_r + 1.5, Color::rgb(78, 72, 54));
        canvas.fill_circle(hub_cx, hub_cy, hub_outer_r, FDS_HUB_SILVER);
        canvas.stroke_circle(
            hub_cx,
            hub_cy,
            hub_outer_r - 2.0,
            1.2,
            Color::rgb(232, 236, 244),
        );
        canvas.fill_circle(hub_cx, hub_cy, hub_hole_r + 1.0, FDS_READ_DARK);
        canvas.fill_circle(hub_cx, hub_cy, hub_hole_r, Color::rgb(236, 238, 242));
        canvas.fill_circle(
            hub_cx + hub_outer_r * 0.48,
            hub_cy + 1.0,
            2.4,
            Color::rgb(68, 74, 84),
        );
    }

    let lbl_w = (w * 0.72).round() as i32;
    let lbl_x = cx0 + (cw - lbl_w) / 2;
    let lbl_y = cy0 + (h * 0.62).round() as i32;
    let lbl_h = (h * 0.20).round().max(26.0) as i32;
    let header_h = (lbl_h as f32 * 0.22).round().max(4.0) as i32;
    let footer_h = (lbl_h as f32 * 0.16).round().max(3.0) as i32;
    if is_ink {
        canvas.fill_stroke_rounded_rect(lbl_x, lbl_y, lbl_w, lbl_h, 2.0, 1.2, paper, ink);
        canvas.fill_rect_blend(lbl_x, lbl_y, lbl_w, header_h, ink);
        canvas.fill_rect_blend(lbl_x, lbl_y + lbl_h - footer_h, lbl_w, footer_h, ink);
    } else {
        canvas.fill_rounded_rect(lbl_x, lbl_y, lbl_w, lbl_h, 2.0, FDS_LABEL_BODY);
        canvas.fill_rounded_rect(lbl_x, lbl_y, lbl_w, header_h, 1.5, FDS_LABEL_HEADER);
        canvas.fill_rounded_rect(
            lbl_x,
            lbl_y + lbl_h - footer_h,
            lbl_w,
            footer_h,
            1.5,
            FDS_LABEL_HEADER,
        );
    }

    let body_y = lbl_y + header_h + 2;
    let body_h = (lbl_h - header_h - footer_h - 4).max(8);
    let badge_s = (body_h - 2).clamp(8, 16);
    let badge_x = lbl_x + 5;
    let badge_y = body_y + (body_h - badge_s) / 2;
    let badge_bg = if is_ink { ink } else { FDS_LABEL_HEADER };
    let badge_fg = if is_ink { paper } else { FDS_LABEL_BODY };
    canvas.fill_rounded_rect(badge_x, badge_y, badge_s, badge_s, 1.5, badge_bg);
    canvas.fill_rect_blend(badge_x + 3, badge_y + 3, (badge_s - 6).max(2), 2, badge_fg);
    canvas.fill_rect_blend(
        badge_x + 3,
        badge_y + badge_s / 2,
        (badge_s - 6).max(2),
        2,
        badge_fg,
    );

    let line_x = badge_x + badge_s + 6;
    let line_w = (lbl_x + lbl_w - 6 - line_x).max(6);
    let line_col = if is_ink {
        ink.with_alpha(150)
    } else {
        Color::rgb(96, 104, 118)
    };
    canvas.fill_rect_blend(line_x, body_y + 3, line_w, 2, line_col);
    canvas.fill_rect_blend(line_x, body_y + 8, (line_w * 3) / 4, 2, line_col);

    let ridge_w = (w * 0.68).round() as i32;
    let ridge_x = cx0 + (cw - ridge_w) / 2;
    let ridge_y = cy0 + (h * 0.86).round() as i32;
    let ridge_h = (h * 0.085).round().max(8.0) as i32;
    if is_ink {
        canvas.fill_stroke_rounded_rect(
            ridge_x,
            ridge_y,
            ridge_w,
            ridge_h,
            2.0,
            1.1,
            paper,
            ink.with_alpha(165),
        );
    } else {
        canvas.fill_rounded_rect(
            ridge_x,
            ridge_y - 1,
            ridge_w,
            ridge_h + 1,
            2.0,
            FDS_YELLOW_LO,
        );
        canvas.fill_rounded_rect(ridge_x, ridge_y + 1, ridge_w, ridge_h, 2.0, FDS_YELLOW_HI);
        canvas.fill_rounded_rect(ridge_x, ridge_y, ridge_w, ridge_h, 2.0, FDS_YELLOW);
    }
}

fn umd_shell_sdf(rx: f32, ry: f32, w: f32, h: f32) -> f32 {
    let cy = h * 0.49;
    let r_top = (w * 0.49).min(cy);
    let dx = rx - w * 0.5;
    let dy = ry - cy;
    let d_circle = (dx * dx + dy * dy).sqrt() - r_top;
    let corner_r = (w * 0.145).round();
    let d_base = rounded_rect_4_sdf(
        rx,
        ry,
        w * 0.5 - r_top,
        cy,
        r_top * 2.0,
        h - cy,
        4.0,
        4.0,
        corner_r,
        corner_r,
    );
    d_circle.min(d_base)
}

fn draw_umd_shell_media(
    canvas: &mut PixelCanvas,
    game: &GameEntry,
    style: &MediaStyle,
    is_ink: bool,
    paper: Color,
    ink: Color,
    disc_override: Option<&RgbaImage>,
) {
    const UMD_SHELL_TOP: Color = Color::rgb(246, 248, 252);
    const UMD_SHELL_BOT: Color = Color::rgb(218, 222, 232);
    const UMD_SHELL_EDGE: Color = Color::rgb(154, 160, 174);
    const UMD_WINDOW_DARK: Color = Color::rgb(28, 30, 36);
    const UMD_SILVER_DISC: Color = Color::rgb(214, 220, 230);

    let size = canvas.width.min(canvas.height);
    let uw = (size as f32 * UMD_SHELL_WIDTH_RATIO).round() as i32;
    let uh = (size as f32 * 0.93).round() as i32;
    let ux0 = (canvas.width - uw) / 2;
    let uy0 = (canvas.height - uh) / 2;
    let w = uw as f32;
    let h = uh as f32;

    for py in (uy0 - 1).max(0)..(uy0 + uh + 1).min(canvas.height) {
        for px in (ux0 - 1).max(0)..(ux0 + uw + 1).min(canvas.width) {
            let rx = px as f32 + 0.5 - ux0 as f32;
            let ry = py as f32 + 0.5 - uy0 as f32;
            let d = umd_shell_sdf(rx, ry, w, h);
            let cov = (0.5 - d).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            let base = if is_ink {
                if d > -2.4 {
                    paper.lerp(ink, ((d + 2.4) / 1.2).clamp(0.0, 1.0))
                } else {
                    paper
                }
            } else {
                let mut col = UMD_SHELL_TOP.lerp(UMD_SHELL_BOT, (ry / h).clamp(0.0, 1.0));
                if d > -2.0 {
                    col = col.lerp(UMD_SHELL_EDGE, ((d + 2.0) / 2.0).clamp(0.0, 0.72));
                }
                col
            };
            canvas.blend_px(
                px,
                py,
                base.with_alpha(((base.a as f32) * cov).round() as u8),
            );
        }
    }

    let win_cx = ux0 as f32 + w * 0.5;
    let win_cy = uy0 as f32 + h * 0.49;
    let r_outer = size as f32 * 0.42;
    let r_hole = size as f32 * 0.16;

    if !is_ink {
        let dedicated_disc = resolve_dedicated_disc_rgba(game, disc_override);
        let fallback_cover = if dedicated_disc.is_none() {
            game.boxart_path
                .as_deref()
                .and_then(|p| load_cover_artwork_rgba(p, style.shape))
        } else {
            None
        };

        let diam = r_outer * 2.0;
        let x0 = ((win_cx - r_outer - 1.0).floor() as i32).max(0);
        let y0 = ((win_cy - r_outer - 1.0).floor() as i32).max(0);
        let x1 = ((win_cx + r_outer + 1.0).ceil() as i32).min(canvas.width);
        let y1 = ((win_cy + r_outer + 1.0).ceil() as i32).min(canvas.height);

        for py in y0..y1 {
            for px in x0..x1 {
                let fx = px as f32 + 0.5;
                let fy = py as f32 + 0.5;
                let dx = fx - win_cx;
                let dy = fy - win_cy;
                let dist = (dx * dx + dy * dy).sqrt();
                let cov = annulus_coverage(dist, r_hole, r_outer);
                if cov <= 0.0 {
                    continue;
                }
                canvas.blend_px(
                    px,
                    py,
                    UMD_WINDOW_DARK.with_alpha((cov * 255.0).round() as u8),
                );

                if let Some((ref disc_rgba, dw, dh)) = dedicated_disc {
                    let u = ((fx - (win_cx - r_outer)) / diam).clamp(0.0, 1.0);
                    let v = ((fy - (win_cy - r_outer)) / diam).clamp(0.0, 1.0);
                    let sx = (u * dw as f32).clamp(0.0, (dw - 1) as f32);
                    let sy = (v * dh as f32).clamp(0.0, (dh - 1) as f32);
                    let step = (dw as f32 / diam).max(dh as f32 / diam);
                    let sampled = if step > 1.25 {
                        sample_area_box(disc_rgba, dw, dh, sx, sy, step)
                    } else {
                        sample_bilinear(disc_rgba, dw, dh, sx, sy)
                    };
                    let a = ((sampled.a as f32) * cov).round() as u8;
                    if a > 0 {
                        canvas.blend_px(px, py, sampled.with_alpha(a));
                    }
                } else if let Some((ref art_rgba, aw, ah)) = fallback_cover {
                    let scale = (diam / aw as f32).max(diam / ah as f32);
                    let crop_w = diam / scale;
                    let crop_h = diam / scale;
                    let crop_x0 = (aw as f32 - crop_w) * 0.5;
                    let crop_y0 = (ah as f32 - crop_h) * 0.5;
                    let u = ((fx - (win_cx - r_outer)) / diam).clamp(0.0, 1.0);
                    let v = ((fy - (win_cy - r_outer)) / diam).clamp(0.0, 1.0);
                    let sx = (crop_x0 + u * crop_w).clamp(0.0, (aw - 1) as f32);
                    let sy = (crop_y0 + v * crop_h).clamp(0.0, (ah - 1) as f32);
                    let step = (crop_w / diam).max(crop_h / diam);
                    let sampled = if step > 1.25 {
                        sample_area_box(art_rgba, aw, ah, sx, sy, step)
                    } else {
                        sample_bilinear(art_rgba, aw, ah, sx, sy)
                    };
                    let a = ((sampled.a as f32) * cov).round() as u8;
                    if a > 0 {
                        canvas.blend_px(px, py, sampled.with_alpha(a));
                    }
                } else {
                    let groove = ((dist * 0.7).sin() * 5.0) as i16;
                    let col = if dy < -r_outer * 0.12 {
                        shift_color(style.accent_color, groove)
                    } else {
                        shift_color(UMD_SILVER_DISC, groove - (dy * 0.14) as i16)
                    };
                    canvas.blend_px(px, py, col.with_alpha((cov * 255.0).round() as u8));
                }

                let diag = (fx / canvas.width as f32) * 0.72 + (fy / canvas.height as f32) * 0.54;
                if (0.28..0.54).contains(&diag) {
                    let band = (diag - 0.28) / 0.26;
                    let peak = (band * std::f32::consts::PI).sin();
                    canvas.blend_px(
                        px,
                        py,
                        Color::rgba(255, 255, 255, (peak * 24.0 * cov).round() as u8),
                    );
                }
            }
        }
    }

    if is_ink {
        canvas.stroke_circle(win_cx, win_cy, r_outer, 1.4, ink);
        canvas.fill_circle(win_cx, win_cy, r_hole, paper);
        canvas.stroke_circle(win_cx, win_cy, r_hole, 1.4, ink);
        canvas.stroke_circle(win_cx, win_cy, r_hole * 0.40, 1.2, ink.with_alpha(175));
    } else {
        canvas.stroke_circle(win_cx, win_cy, r_outer + 0.5, 1.8, UMD_SHELL_EDGE);
        canvas.stroke_circle(
            win_cx,
            win_cy,
            r_outer - 1.0,
            1.1,
            Color::rgba(255, 255, 255, 165),
        );
        canvas.fill_circle(win_cx, win_cy, r_hole, UMD_SHELL_TOP);
        canvas.stroke_circle(win_cx, win_cy, r_hole, 1.3, UMD_SHELL_EDGE);
        canvas.fill_circle(win_cx, win_cy, r_hole * 0.44, Color::rgb(196, 202, 214));
        canvas.fill_circle(win_cx, win_cy, r_hole * 0.24, Color::rgb(44, 48, 56));
    }

    let notch_cx = ux0 + (w * 0.855).round() as i32;
    let notch_cy = uy0 + (h * 0.865).round() as i32;
    let notch_col = if is_ink {
        ink.with_alpha(170)
    } else {
        Color::rgb(138, 144, 158)
    };
    canvas.fill_rounded_rect(notch_cx - 5, notch_cy - 3, 10, 4, 1.5, notch_col);
    canvas.fill_circle(notch_cx as f32 - 3.5, notch_cy as f32 + 1.5, 2.1, notch_col);
    canvas.fill_circle(notch_cx as f32 + 3.5, notch_cy as f32 + 1.5, 2.1, notch_col);
}

fn draw_dedicated_disc_face(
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
    let diam = DISC_R_OUTER * 2.0;
    let step_x = src_w as f32 / diam;
    let step_y = src_h as f32 / diam;
    let use_box = step_x > 1.25 || step_y > 1.25;

    for py in 0..canvas.height {
        for px in 0..canvas.width {
            let fx = px as f32 + 0.5;
            let fy = py as f32 + 0.5;
            let dx = fx - cx;
            let dy = fy - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            let cov = annulus_coverage(dist, DISC_R_HOLE, DISC_R_OUTER);
            if cov <= 0.0 {
                continue;
            }
            let u = ((fx - (cx - DISC_R_OUTER)) / diam).clamp(0.0, 1.0);
            let v = ((fy - (cy - DISC_R_OUTER)) / diam).clamp(0.0, 1.0);
            let sx = (u * src_w as f32).clamp(0.0, (src_w - 1) as f32);
            let sy = (v * src_h as f32).clamp(0.0, (src_h - 1) as f32);
            let sampled = if use_box {
                sample_area_box(src, src_w, src_h, sx, sy, step_x.max(step_y))
            } else {
                sample_bilinear(src, src_w, src_h, sx, sy)
            };
            let a = ((sampled.a as f32) * cov).round() as u8;
            if a > 0 {
                canvas.blend_px(px, py, sampled.with_alpha(a));
            }
        }
    }
}

fn draw_disc_sheen_only(canvas: &mut PixelCanvas, cx: f32, cy: f32) {
    for py in 0..canvas.height {
        for px in 0..canvas.width {
            let fx = px as f32 + 0.5;
            let fy = py as f32 + 0.5;
            let dx = fx - cx;
            let dy = fy - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            if !(DISC_R_HOLE - 0.5..=DISC_R_OUTER + 0.5).contains(&dist) {
                let idx = ((py * canvas.width + px) * 4) as usize;
                canvas.data[idx..idx + 4].fill(0);
                continue;
            }
            // Subtle outer edge bevel and diagonal light sheen without obscuring real disc art
            if dist >= DISC_R_OUTER - 1.5 {
                let cov = annulus_coverage(dist, DISC_R_OUTER - 1.5, DISC_R_OUTER);
                canvas.blend_px(
                    px,
                    py,
                    Color::rgba(148, 154, 166, (cov * 150.0).round() as u8),
                );
                continue;
            }
            let u = fx / canvas.width as f32;
            let v = fy / canvas.height as f32;
            let diag = u * 0.72 + v * 0.54;
            if (0.28..0.54).contains(&diag) {
                let band = (diag - 0.28) / 0.26;
                let peak = (band * std::f32::consts::PI).sin();
                canvas.blend_px(
                    px,
                    py,
                    Color::rgba(255, 252, 246, (peak * 22.0).round() as u8),
                );
            }
        }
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
            if !(DISC_R_HOLE - 0.5..=DISC_R_OUTER + 0.5).contains(&dist) {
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

fn make_sample_entry(tag: &str, title: &str) -> GameEntry {
    GameEntry {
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
    }
}

fn render_contact_sheet(
    entries: &[(&str, &str)],
    text_engine: &TextEngine,
    theme: &Theme,
    variant: MediaRenderVariant,
    bg_color: Color,
    label_color: Color,
) -> RenderedCart {
    const COLS: i32 = 7;
    const CELL_W: i32 = 388;
    const CELL_H: i32 = 264;
    const MARGIN: i32 = 24;
    const TAG_FONT_SIZE: f32 = 15.0;

    let rows = ((entries.len() as i32) + COLS - 1) / COLS;
    let width = MARGIN * 2 + COLS * CELL_W;
    let height = MARGIN * 2 + rows * CELL_H;
    let mut canvas = PixelCanvas::new(width, height);
    canvas.fill_rect_blend(0, 0, width, height, bg_color);

    for (idx, (tag, title)) in entries.iter().enumerate() {
        let col = (idx as i32) % COLS;
        let row = (idx as i32) / COLS;
        let cell_x = MARGIN + col * CELL_W;
        let cell_y = MARGIN + row * CELL_H;

        let entry = make_sample_entry(tag, title);
        let style = MediaStyle::for_game(&entry);
        let rendered = render_cartridge_for_theme(&entry, text_engine, theme, variant);
        let rel = style.shape.relative_scale();
        let draw_w = ((rendered.width as f32) * rel).round().max(16.0) as i32;
        let draw_h = ((rendered.height as f32) * rel).round().max(16.0) as i32;
        let dst_x = cell_x + (CELL_W - draw_w) / 2;
        let dst_y = cell_y + (BASE_CART_HEIGHT - draw_h);
        canvas.blit_stretch(
            &rendered.rgba,
            rendered.width as u32,
            rendered.height as u32,
            dst_x,
            dst_y,
            draw_w,
            draw_h,
        );

        let tag_w = text_engine.measure_width(tag, TAG_FONT_SIZE);
        let tag_x = cell_x + (CELL_W - tag_w) / 2;
        let tag_y = cell_y + BASE_CART_HEIGHT + 10;
        text_engine.draw_into_rgba(
            &mut canvas.data,
            canvas.width,
            canvas.height,
            tag,
            tag_x,
            tag_y,
            TAG_FONT_SIZE,
            label_color,
        );
    }

    RenderedCart {
        width,
        height,
        rgba: canvas.data,
    }
}

pub fn render_sample_pack(out_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(out_dir)
        .map_err(|e| format!("failed to create sample dir {}: {e}", out_dir.display()))?;
    let text_engine = TextEngine::load(None)?;

    let samples = [
        ("GBA", "Super Mario Advance"),
        ("GB", "Tetris"),
        ("GBC", "The Legend of Zelda Oracle of Seasons"),
        ("SNES", "Chrono Trigger"),
        ("NES", "Super Mario Bros. 3"),
        ("FDS", "The Legend of Zelda"),
        ("N64", "The Legend of Zelda Ocarina of Time"),
        ("MD", "Sonic the Hedgehog 2"),
        ("32X", "Knuckles' Chaotix"),
        ("SMS", "Phantasy Star"),
        ("GG", "Sonic Chaos"),
        ("PCE", "Bonk's Adventure"),
        ("NGP", "SNK vs. Capcom Match of the Millennium"),
        ("WS", "Final Fantasy"),
        ("A2600", "Pitfall!"),
        ("MSX", "Metal Gear 2: Solid Snake"),
        ("VB", "Virtual Boy Wario Land"),
        ("NDS", "Mario Kart DS"),
        ("PS", "Metal Gear Solid"),
        ("DC", "Jet Set Radio"),
        ("SEGACD", "Sonic CD"),
        ("PSP", "Lumines"),
        ("MVS", "Metal Slug 3"),
        ("PICO", "Celeste Classic"),
    ];

    for (tag, title) in samples {
        let entry = make_sample_entry(tag, title);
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

    let themes = ThemeRegistry::builtin_only();
    let zen = themes.get(themes.find_index("single-zen"));
    let ink = themes.get(themes.find_index("editorial-ink"));

    let sheet_standard = render_contact_sheet(
        &samples,
        &text_engine,
        zen,
        MediaRenderVariant::Standard,
        Color::rgb(236, 233, 224),
        Color::rgb(32, 34, 38),
    );
    save_rendered_png(sheet_standard, &out_dir.join("contact_sheet_standard.png"))?;

    let sheet_ink = render_contact_sheet(
        &samples,
        &text_engine,
        ink,
        MediaRenderVariant::InkColor,
        Color::rgb(244, 241, 234),
        Color::rgb(23, 23, 23),
    );
    save_rendered_png(sheet_ink, &out_dir.join("contact_sheet_editorial_ink.png"))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn art_overrides_alter_rendered_cartridge_and_disc_buffers() {
        let text = TextEngine::load(None).expect("embedded font loads");
        let theme = ThemeRegistry::builtin_only()
            .get(0)
            .resolved_for_appearance(crate::config::AppearanceMode::Dark);

        let gba = make_sample_entry("GBA", "Override Test");
        let base_cart =
            render_cartridge_for_theme(&gba, &text, &theme, MediaRenderVariant::Standard);
        let solid = RgbaImage::from_pixel(128, 128, Rgba([240, 40, 80, 255]));
        let override_cart = render_cartridge_with_art_override(
            &gba,
            &text,
            &theme,
            MediaRenderVariant::Standard,
            Some(&solid),
        );
        assert_eq!(base_cart.width, override_cart.width);
        assert_eq!(base_cart.height, override_cart.height);
        assert_ne!(base_cart.rgba, override_cart.rgba);

        let ps = make_sample_entry("PS", "Disc Override Test");
        let base_disc = render_disc_media_for_theme(&ps, &text, &theme);
        let override_disc = render_disc_with_art_override(&ps, &text, &theme, Some(&solid));
        assert_eq!(base_disc.width, override_disc.width);
        assert_eq!(base_disc.height, override_disc.height);
        assert_ne!(base_disc.rgba, override_disc.rgba);
    }

    #[test]
    fn normalized_label_target_is_valid_across_all_shapes() {
        let all_shapes = [
            MediaShape::GameBoy,
            MediaShape::GameBoyColor,
            MediaShape::GameBoyAdvance,
            MediaShape::Nes,
            MediaShape::FamicomDisk,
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
            MediaShape::DreamcastCase,
            MediaShape::SegaCdCase,
            MediaShape::SaturnLongbox,
            MediaShape::UmdCase,
            MediaShape::ArcadeMvs,
            MediaShape::Pico8,
            MediaShape::GenericCart,
        ];
        for shape in all_shapes {
            for is_disc in [false, true] {
                let (x, y, w, h) = normalized_label_target(shape, is_disc);
                assert!(
                    x >= 0.0 && y >= 0.0,
                    "{shape:?} ({is_disc}) negative origin"
                );
                assert!(w > 0.2 && h > 0.2, "{shape:?} ({is_disc}) tiny label");
                assert!(
                    x + w <= 1.001 && y + h <= 1.001,
                    "{shape:?} ({is_disc}) overflows unit rect"
                );
            }
        }
    }
}
