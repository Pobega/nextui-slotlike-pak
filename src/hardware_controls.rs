use std::f32::consts::TAU;

use tiny_skia::{
    FillRule, GradientStop, LinearGradient, Mask, Paint, Path as SkiaPath, PathBuilder, Pixmap,
    Point, Rect, SpreadMode, Stroke, Transform,
};

use crate::cart_renderer::PixelCanvas;
use crate::sdl::Color;
use crate::svg_assets::pixmap_to_straight_rgba;
use crate::theme::{LayoutMode, Theme};

const REFERENCE_SCREEN_HEIGHT: f32 = 480.0;
const WHEEL_BASE_RADIUS_PX: f32 = 108.0;
const WHEEL_BASE_PEEK_PX: f32 = 24.0;
const WHEEL_SWEEP_DEG: f32 = 22.0;
const WHEEL_TEX_PAD_PX: f32 = 10.0;
const WHEEL_TOOTH_DEPTH_PX: f32 = 3.4;
const WHEEL_TOOTH_ARC_PITCH_PX: f32 = 8.0;
const WHEEL_INNER_RING_RATIO: f32 = 0.78;
const WHEEL_DIMPLE_RADIUS_PX: f32 = 4.0;
const WHEEL_DIMPLE_INSET_PX: f32 = 9.0;

const RAIL_BASE_W_PX: f32 = 7.0;
const RAIL_BASE_H_PX: f32 = 136.0;
const NUB_BASE_W_PX: f32 = 21.0;
const NUB_BASE_H_PX: f32 = 30.0;
const SWITCH_SHADOW_PAD_PX: f32 = 12.0;
const NUB_GRIP_RIB_COUNT: usize = 4;

const COLORTEMP_SPAN_SIN: f32 = 0.438371; // sin(26 deg) matching visible arc span

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HardwareControlGeometry {
    pub ui_scale: f32,
    pub wheel_radius: i32,
    pub wheel_peek: i32,
    pub wheel_tex_pad: i32,
    pub wheel_tex_size: i32,
    pub rail_w: i32,
    pub rail_h: i32,
    pub nub_w: i32,
    pub nub_h: i32,
    pub switch_pad: i32,
    pub center_y: f32,
}

impl HardwareControlGeometry {
    pub fn from_screen_height(screen_height: i32) -> Self {
        let ui_scale = (screen_height.max(240) as f32 / REFERENCE_SCREEN_HEIGHT).clamp(0.85, 1.75);
        let wheel_radius = (WHEEL_BASE_RADIUS_PX * ui_scale).round() as i32;
        let wheel_peek = (WHEEL_BASE_PEEK_PX * ui_scale).round() as i32;
        let wheel_tex_pad = (WHEEL_TEX_PAD_PX * ui_scale).round() as i32;
        let wheel_tex_size = (wheel_radius + wheel_tex_pad) * 2;
        let rail_w = (RAIL_BASE_W_PX * ui_scale).round() as i32;
        let rail_h = (RAIL_BASE_H_PX * ui_scale).round() as i32;
        let nub_w = (NUB_BASE_W_PX * ui_scale).round() as i32;
        let nub_h = (NUB_BASE_H_PX * ui_scale).round() as i32;
        let switch_pad = (SWITCH_SHADOW_PAD_PX * ui_scale).round() as i32;
        let center_y = screen_height as f32 * 0.5 - 10.0 * ui_scale;
        Self {
            ui_scale,
            wheel_radius,
            wheel_peek,
            wheel_tex_pad,
            wheel_tex_size,
            rail_w,
            rail_h,
            nub_w,
            nub_h,
            switch_pad,
            center_y,
        }
    }

    pub fn wheel_rotation_deg(display_frac: f32) -> f64 {
        let frac = display_frac.clamp(0.0, 1.0);
        f64::from(WHEEL_SWEEP_DEG * (1.0 - 2.0 * frac))
    }

    pub fn rail_top_y(&self) -> f32 {
        self.center_y - self.rail_h as f32 * 0.5
    }

    pub fn brightness_nub_center_y(&self, display_frac: f32) -> f32 {
        let rail_top = self.rail_top_y();
        let rail_bot = self.center_y + self.rail_h as f32 * 0.5;
        let margin = 4.0 * self.ui_scale;
        let travel_top = rail_top + self.nub_h as f32 * 0.5 + margin;
        let travel_bot = rail_bot - self.nub_h as f32 * 0.5 - margin;
        let frac = display_frac.clamp(0.0, 1.0);
        travel_bot + (travel_top - travel_bot) * frac
    }

    pub fn backlight_glint_color(theme: &Theme) -> Color {
        if theme.layout == LayoutMode::EditorialInk {
            theme.resolved_accent(Color::rgb(217, 56, 41))
        } else if theme.is_light {
            Color::rgb(255, 206, 98)
        } else {
            Color::rgb(255, 214, 120)
        }
    }
}

pub struct HardwareControlCanvases {
    pub geom: HardwareControlGeometry,
    pub vol_shadow: PixelCanvas,
    pub vol_disc: PixelCanvas,
    pub vol_disc_muted: PixelCanvas,
    pub colortemp_backing: PixelCanvas,
    pub colortemp_ring: PixelCanvas,
    pub brightness_rail: PixelCanvas,
    pub brightness_nub: PixelCanvas,
}

#[derive(Clone, Copy)]
struct HardwareControlPalette {
    wheel_body: Color,
    wheel_tooth: Color,
    groove: Color,
    rim_spec: Color,
    dimple: Color,
    dimple_muted: Color,
    nub_body: Color,
    nub_hi: Color,
    shadow: Color,
    is_ink: bool,
    stroke_alpha: u8,
    ring_alpha: u8,
}

impl HardwareControlPalette {
    fn for_theme(theme: &Theme) -> Self {
        if theme.layout == LayoutMode::EditorialInk {
            let outline = theme.console_outline;
            let body = theme.console_body;
            let accent = theme.resolved_accent(Color::rgb(217, 56, 41));
            return Self {
                wheel_body: body,
                wheel_tooth: outline,
                groove: outline,
                rim_spec: outline,
                dimple: accent,
                dimple_muted: if theme.is_light {
                    Color::rgb(168, 164, 154)
                } else {
                    Color::rgb(82, 80, 76)
                },
                nub_body: body,
                nub_hi: outline,
                shadow: if theme.is_light {
                    outline
                } else {
                    Color::rgb(0, 0, 0)
                },
                is_ink: true,
                stroke_alpha: 255,
                ring_alpha: 200,
            };
        }

        if theme.is_light {
            Self {
                wheel_body: Color::rgb(30, 32, 36),
                wheel_tooth: Color::rgb(44, 47, 54),
                groove: Color::rgb(12, 13, 16),
                rim_spec: Color::rgb(116, 122, 134),
                dimple: Color::rgb(232, 228, 218),
                dimple_muted: Color::rgb(196, 68, 62),
                nub_body: Color::rgb(48, 51, 58),
                nub_hi: Color::rgb(124, 130, 142),
                shadow: Color::rgb(0, 0, 0),
                is_ink: false,
                stroke_alpha: 165,
                ring_alpha: 150,
            }
        } else {
            Self {
                wheel_body: Color::rgb(30, 32, 36),
                wheel_tooth: Color::rgb(48, 52, 60),
                groove: Color::rgb(12, 13, 16),
                rim_spec: Color::rgb(128, 134, 148),
                dimple: Color::rgb(232, 228, 218),
                dimple_muted: Color::rgb(214, 76, 68),
                nub_body: Color::rgb(72, 76, 86),
                nub_hi: Color::rgb(146, 152, 166),
                shadow: Color::rgb(0, 0, 0),
                is_ink: false,
                stroke_alpha: 165,
                ring_alpha: 150,
            }
        }
    }
}

pub fn render_hardware_control_canvases(
    screen_height: i32,
    theme: &Theme,
) -> HardwareControlCanvases {
    let geom = HardwareControlGeometry::from_screen_height(screen_height);
    let pal = HardwareControlPalette::for_theme(theme);

    let vol_shadow = render_wheel_shadow(&geom, &pal);
    let vol_disc = render_wheel_disc(&geom, &pal, true, pal.dimple);
    let vol_disc_muted = render_wheel_disc(&geom, &pal, true, pal.dimple_muted);
    let colortemp_backing = render_colortemp_backing(&geom, &pal);
    let ct_dimple = if pal.is_ink {
        pal.wheel_body
    } else {
        Color::rgb(255, 255, 255)
    };
    let colortemp_ring = render_wheel_disc(&geom, &pal, false, ct_dimple);
    let brightness_rail = render_brightness_rail(&geom, &pal);
    let brightness_nub = render_brightness_nub(&geom, &pal);

    HardwareControlCanvases {
        geom,
        vol_shadow,
        vol_disc,
        vol_disc_muted,
        colortemp_backing,
        colortemp_ring,
        brightness_rail,
        brightness_nub,
    }
}

fn skia_color(c: Color, alpha: u8) -> tiny_skia::Color {
    tiny_skia::Color::from_rgba8(c.r, c.g, c.b, alpha)
}

fn solid_paint(c: Color, alpha: u8) -> Paint<'static> {
    let mut paint = Paint {
        anti_alias: true,
        ..Default::default()
    };
    paint.set_color(skia_color(c, alpha));
    paint
}

fn stroke_width(width: f32) -> Stroke {
    Stroke {
        width: width.max(1.0),
        ..Default::default()
    }
}

fn pixmap_to_canvas(pixmap: &Pixmap) -> PixelCanvas {
    PixelCanvas {
        width: pixmap.width() as i32,
        height: pixmap.height() as i32,
        data: pixmap_to_straight_rgba(pixmap),
    }
}

fn render_wheel_shadow(
    geom: &HardwareControlGeometry,
    pal: &HardwareControlPalette,
) -> PixelCanvas {
    let size = geom.wheel_tex_size.max(16) as u32;
    let mut pixmap = Pixmap::new(size, size).expect("valid shadow pixmap");
    let c = size as f32 * 0.5;
    let r = geom.wheel_radius as f32;

    if pal.is_ink {
        let off = 3.0 * geom.ui_scale;
        if let Some(path) = PathBuilder::from_circle(c + off, c + off, r) {
            let paint = solid_paint(pal.shadow, 255);
            pixmap.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
        return pixmap_to_canvas(&pixmap);
    }

    let y_off = 2.0 * geom.ui_scale;
    for step in 0..3 {
        let grow = (3 - step) as f32 * 2.2 * geom.ui_scale;
        let alpha = (18 + step * 20) as u8;
        if let Some(path) = PathBuilder::from_circle(c, c + y_off, r + grow) {
            let paint = solid_paint(pal.shadow, alpha);
            pixmap.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }
    pixmap_to_canvas(&pixmap)
}

fn render_wheel_disc(
    geom: &HardwareControlGeometry,
    pal: &HardwareControlPalette,
    fill_center: bool,
    dimple_fill: Color,
) -> PixelCanvas {
    let size = geom.wheel_tex_size.max(16) as u32;
    let mut pixmap = Pixmap::new(size, size).expect("valid wheel pixmap");
    let c = size as f32 * 0.5;
    let r_outer = geom.wheel_radius as f32;
    let s = geom.ui_scale;

    let tooth_depth = WHEEL_TOOTH_DEPTH_PX * s;
    let r_root = r_outer - tooth_depth;
    let n_teeth = ((TAU * r_outer) / (WHEEL_TOOTH_ARC_PITCH_PX * s))
        .round()
        .max(60.0) as usize;

    let tooth_paint = solid_paint(pal.wheel_tooth, 255);
    let mut teeth_pb = PathBuilder::new();
    for i in 0..n_teeth {
        let a0 = (i as f32 / n_teeth as f32) * TAU;
        let a1 = ((i as f32 + 0.52) / n_teeth as f32) * TAU;
        teeth_pb.move_to(
            c + (a0 - 0.012).cos() * r_root,
            c + (a0 - 0.012).sin() * r_root,
        );
        teeth_pb.line_to(
            c + (a0 + 0.006).cos() * r_outer,
            c + (a0 + 0.006).sin() * r_outer,
        );
        teeth_pb.line_to(c + a1.cos() * r_outer, c + a1.sin() * r_outer);
        teeth_pb.line_to(
            c + (a1 + 0.012).cos() * r_root,
            c + (a1 + 0.012).sin() * r_root,
        );
        teeth_pb.close();
    }
    if let Some(teeth_path) = teeth_pb.finish() {
        pixmap.fill_path(
            &teeth_path,
            &tooth_paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }

    let r_face = r_outer - tooth_depth * 0.65;
    if fill_center {
        if let Some(face_path) = PathBuilder::from_circle(c, c, r_face) {
            let paint = solid_paint(pal.wheel_body, 255);
            pixmap.fill_path(
                &face_path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }

    if let Some(rim_path) = PathBuilder::from_circle(c, c, r_face) {
        let rim_w = if pal.is_ink { 1.6 * s } else { 1.0 * s };
        let rim_paint = solid_paint(pal.rim_spec, pal.stroke_alpha);
        pixmap.stroke_path(
            &rim_path,
            &rim_paint,
            &stroke_width(rim_w),
            Transform::identity(),
            None,
        );
    }

    let r_inner = r_face * WHEEL_INNER_RING_RATIO;
    if let Some(inner_path) = PathBuilder::from_circle(c, c, r_inner) {
        let inner_paint = solid_paint(pal.groove, pal.ring_alpha);
        pixmap.stroke_path(
            &inner_path,
            &inner_paint,
            &stroke_width(1.0 * s),
            Transform::identity(),
            None,
        );
    }

    let dimple_r = WHEEL_DIMPLE_RADIUS_PX * s;
    let dimple_x = c + r_face - WHEEL_DIMPLE_INSET_PX * s;
    if let Some(dimple_outer) = PathBuilder::from_circle(dimple_x, c, dimple_r) {
        let paint = solid_paint(pal.groove, 245);
        pixmap.fill_path(
            &dimple_outer,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    if let Some(dimple_inner) = PathBuilder::from_circle(dimple_x, c, (dimple_r - s).max(1.0)) {
        let paint = solid_paint(dimple_fill, 245);
        pixmap.fill_path(
            &dimple_inner,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }

    pixmap_to_canvas(&pixmap)
}

fn render_colortemp_backing(
    geom: &HardwareControlGeometry,
    pal: &HardwareControlPalette,
) -> PixelCanvas {
    let size = geom.wheel_tex_size.max(16) as u32;
    let mut pixmap = Pixmap::new(size, size).expect("valid colortemp backing pixmap");
    let c = size as f32 * 0.5;
    let r_face = geom.wheel_radius as f32 - WHEEL_TOOTH_DEPTH_PX * geom.ui_scale * 0.65;
    let span_y = r_face * COLORTEMP_SPAN_SIN;

    let Some(face_path) = PathBuilder::from_circle(c, c, r_face) else {
        return pixmap_to_canvas(&pixmap);
    };

    if pal.is_ink {
        let base_paint = solid_paint(pal.wheel_body, 255);
        pixmap.fill_path(
            &face_path,
            &base_paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );

        let mut mask = Mask::new(size, size).expect("valid circle mask");
        mask.fill_path(&face_path, FillRule::Winding, true, Transform::identity());

        let band_half = r_face * 0.10;
        let warm_bottom = c - band_half;
        let cool_top = c + band_half;
        let size_f = size as f32;
        let s = geom.ui_scale;

        if let Some(warm_rect) = Rect::from_ltrb(0.0, 0.0, size_f, warm_bottom) {
            let warm_paint = solid_paint(pal.dimple, 255);
            pixmap.fill_rect(warm_rect, &warm_paint, Transform::identity(), Some(&mask));
        }

        let spacing = 4.5 * s;
        let zone_h = (size_f - cool_top).max(0.0);
        let mut hatch_pb = PathBuilder::new();
        let mut x = -zone_h;
        while x <= size_f + zone_h {
            hatch_pb.move_to(x, size_f);
            hatch_pb.line_to(x + zone_h, cool_top);
            x += spacing;
        }
        if let Some(hatch_path) = hatch_pb.finish() {
            let hatch_paint = solid_paint(pal.groove, 255);
            pixmap.stroke_path(
                &hatch_path,
                &hatch_paint,
                &stroke_width(1.2 * s),
                Transform::identity(),
                Some(&mask),
            );
        }

        let mut rule_pb = PathBuilder::new();
        rule_pb.move_to(0.0, warm_bottom);
        rule_pb.line_to(size_f, warm_bottom);
        rule_pb.move_to(0.0, cool_top);
        rule_pb.line_to(size_f, cool_top);
        if let Some(rule_path) = rule_pb.finish() {
            let rule_paint = solid_paint(pal.groove, 255);
            pixmap.stroke_path(
                &rule_path,
                &rule_paint,
                &stroke_width(1.0 * s),
                Transform::identity(),
                Some(&mask),
            );
        }

        return pixmap_to_canvas(&pixmap);
    }

    let stops = vec![
        GradientStop::new(0.0, tiny_skia::Color::from_rgba8(255, 162, 60, 255)),
        GradientStop::new(0.5, tiny_skia::Color::from_rgba8(246, 243, 234, 255)),
        GradientStop::new(1.0, tiny_skia::Color::from_rgba8(94, 172, 255, 255)),
    ];
    if let Some(shader) = LinearGradient::new(
        Point::from_xy(c, c - span_y),
        Point::from_xy(c, c + span_y),
        stops,
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        let paint = Paint {
            shader,
            anti_alias: true,
            ..Default::default()
        };
        pixmap.fill_path(
            &face_path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    pixmap_to_canvas(&pixmap)
}

fn push_right_rounded_rect(x0: f32, y0: f32, x1: f32, y1: f32, radius: f32) -> Option<SkiaPath> {
    let r = radius.min((x1 - x0) * 0.5).min((y1 - y0) * 0.5).max(1.0);
    let k = 0.5522848 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x0, y0);
    pb.line_to(x1 - r, y0);
    pb.cubic_to(x1 - r + k, y0, x1, y0 + r - k, x1, y0 + r);
    pb.line_to(x1, y1 - r);
    pb.cubic_to(x1, y1 - r + k, x1 - r + k, y1, x1 - r, y1);
    pb.line_to(x0, y1);
    pb.close();
    pb.finish()
}

fn render_brightness_rail(
    geom: &HardwareControlGeometry,
    pal: &HardwareControlPalette,
) -> PixelCanvas {
    let w = (geom.rail_w + geom.switch_pad).max(12) as u32;
    let h = (geom.rail_h + geom.switch_pad * 2).max(24) as u32;
    let mut pixmap = Pixmap::new(w, h).expect("valid rail pixmap");
    let s = geom.ui_scale;
    let pad = geom.switch_pad as f32;
    let rx1 = geom.rail_w as f32;
    let ry0 = pad;
    let ry1 = pad + geom.rail_h as f32;
    let radius = 3.0 * s;

    if pal.is_ink {
        let off = 3.0 * s;
        if let Some(sh_path) = push_right_rounded_rect(0.0, ry0 + off, rx1 + off, ry1 + off, radius)
        {
            let paint = solid_paint(pal.shadow, 255);
            pixmap.fill_path(
                &sh_path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    } else {
        for step in 0..3 {
            let grow = (3 - step) as f32 * 2.0 * s;
            let alpha = (16 + step * 18) as u8;
            if let Some(sh_path) =
                push_right_rounded_rect(0.0, ry0, rx1 + grow, ry1 + grow * 0.5, radius)
            {
                let paint = solid_paint(pal.shadow, alpha);
                pixmap.fill_path(
                    &sh_path,
                    &paint,
                    FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
        }
    }

    if let Some(rail_path) = push_right_rounded_rect(0.0, ry0, rx1, ry1, radius) {
        let fill = solid_paint(pal.groove, 255);
        pixmap.fill_path(
            &rail_path,
            &fill,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
        let border_w = if pal.is_ink { 1.5 * s } else { 1.0 * s };
        let border_a = if pal.is_ink { 255 } else { 130 };
        let rim = solid_paint(pal.rim_spec, border_a);
        pixmap.stroke_path(
            &rail_path,
            &rim,
            &stroke_width(border_w),
            Transform::identity(),
            None,
        );
    }

    pixmap_to_canvas(&pixmap)
}

fn render_brightness_nub(
    geom: &HardwareControlGeometry,
    pal: &HardwareControlPalette,
) -> PixelCanvas {
    let w = (geom.nub_w + geom.switch_pad).max(16) as u32;
    let h = (geom.nub_h + geom.switch_pad * 2).max(24) as u32;
    let mut pixmap = Pixmap::new(w, h).expect("valid nub pixmap");
    let s = geom.ui_scale;
    let pad = geom.switch_pad as f32;
    let nx1 = geom.nub_w as f32;
    let ny0 = pad;
    let ny1 = pad + geom.nub_h as f32;
    let radius = 6.0 * s;

    if pal.is_ink {
        let off = 3.0 * s;
        if let Some(sh_path) = push_right_rounded_rect(0.0, ny0 + off, nx1 + off, ny1 + off, radius)
        {
            let paint = solid_paint(pal.shadow, 255);
            pixmap.fill_path(
                &sh_path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    } else {
        for step in 0..3 {
            let grow = (3 - step) as f32 * 2.0 * s;
            let alpha = (16 + step * 18) as u8;
            if let Some(sh_path) = push_right_rounded_rect(
                0.0,
                ny0 + s,
                nx1 + grow,
                ny1 + 2.0 * s + grow * 0.6,
                radius,
            ) {
                let paint = solid_paint(pal.shadow, alpha);
                pixmap.fill_path(
                    &sh_path,
                    &paint,
                    FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
        }
    }

    if let Some(nub_path) = push_right_rounded_rect(0.0, ny0, nx1, ny1, radius) {
        let fill = solid_paint(pal.nub_body, 255);
        pixmap.fill_path(
            &nub_path,
            &fill,
            FillRule::Winding,
            Transform::identity(),
            None,
        );

        let border_w = if pal.is_ink { 1.8 * s } else { 1.0 * s };
        let border_a = if pal.is_ink { 255 } else { 165 };
        let rim = solid_paint(pal.rim_spec, border_a);
        pixmap.stroke_path(
            &nub_path,
            &rim,
            &stroke_width(border_w),
            Transform::identity(),
            None,
        );
    }

    if !pal.is_ink {
        let mut hl_pb = PathBuilder::new();
        hl_pb.move_to(1.0 * s, ny0 + 1.2 * s);
        hl_pb.line_to(nx1 - radius, ny0 + 1.2 * s);
        if let Some(hl_path) = hl_pb.finish() {
            let paint = solid_paint(pal.nub_hi, 180);
            pixmap.stroke_path(
                &hl_path,
                &paint,
                &stroke_width(s),
                Transform::identity(),
                None,
            );
        }
    }

    let gx0 = 3.0 * s;
    let gx1 = (nx1 - 5.0 * s).max(gx0 + 2.0);
    for idx in 0..NUB_GRIP_RIB_COUNT {
        let t = idx as f32 / (NUB_GRIP_RIB_COUNT - 1) as f32;
        let gy = (ny0 + 7.0 * s) + ((ny1 - 7.0 * s) - (ny0 + 7.0 * s)) * t;
        if pal.is_ink {
            let mut pb = PathBuilder::new();
            pb.move_to(gx0, gy);
            pb.line_to(gx1, gy);
            if let Some(path) = pb.finish() {
                let paint = solid_paint(pal.rim_spec, 255);
                pixmap.stroke_path(
                    &path,
                    &paint,
                    &stroke_width(1.4 * s),
                    Transform::identity(),
                    None,
                );
            }
        } else {
            let mut hi_pb = PathBuilder::new();
            hi_pb.move_to(gx0, gy - 0.8 * s);
            hi_pb.line_to(gx1, gy - 0.8 * s);
            if let Some(hi_path) = hi_pb.finish() {
                let paint = solid_paint(pal.nub_hi, 170);
                pixmap.stroke_path(
                    &hi_path,
                    &paint,
                    &stroke_width(s),
                    Transform::identity(),
                    None,
                );
            }
            let mut lo_pb = PathBuilder::new();
            lo_pb.move_to(gx0, gy + 0.8 * s);
            lo_pb.line_to(gx1, gy + 0.8 * s);
            if let Some(lo_path) = lo_pb.finish() {
                let paint = solid_paint(pal.groove, 220);
                pixmap.stroke_path(
                    &lo_path,
                    &paint,
                    &stroke_width(s),
                    Transform::identity(),
                    None,
                );
            }
        }
    }

    pixmap_to_canvas(&pixmap)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeRegistry;

    fn has_visible_pixels(canvas: &PixelCanvas) -> bool {
        canvas.data.as_chunks::<4>().0.iter().any(|px| px[3] > 20)
    }

    #[test]
    fn wheel_rotation_sweeps_bottom_to_top_across_fraction() {
        assert!((HardwareControlGeometry::wheel_rotation_deg(0.0) - 22.0).abs() < 1e-6);
        assert!(HardwareControlGeometry::wheel_rotation_deg(0.5).abs() < 1e-6);
        assert!((HardwareControlGeometry::wheel_rotation_deg(1.0) + 22.0).abs() < 1e-6);
    }

    #[test]
    fn renders_all_hardware_control_canvases_across_themes_and_resolutions() {
        let registry = ThemeRegistry::builtin_only();
        for theme_id in ["single-zen", "editorial-ink"] {
            let base = registry.get(registry.find_index(theme_id));
            for appearance in [
                crate::config::AppearanceMode::Light,
                crate::config::AppearanceMode::Dark,
            ] {
                let resolved = base.resolved_for_appearance(appearance);
                for height in [480, 720] {
                    let set = render_hardware_control_canvases(height, &resolved);
                    assert!(set.geom.wheel_tex_size > 200);
                    assert!(
                        set.geom.brightness_nub_center_y(1.0)
                            < set.geom.brightness_nub_center_y(0.0)
                    );
                    assert!(has_visible_pixels(&set.vol_shadow));
                    assert!(has_visible_pixels(&set.vol_disc));
                    assert!(has_visible_pixels(&set.vol_disc_muted));
                    assert!(has_visible_pixels(&set.colortemp_backing));
                    assert!(has_visible_pixels(&set.colortemp_ring));
                    assert!(has_visible_pixels(&set.brightness_rail));
                    assert!(has_visible_pixels(&set.brightness_nub));
                }
            }
        }
    }

    #[test]
    fn editorial_ink_hardware_controls_stay_within_three_color_palette() {
        let registry = ThemeRegistry::builtin_only();
        let ink = registry.get(registry.find_index("editorial-ink"));
        for appearance in [
            crate::config::AppearanceMode::Light,
            crate::config::AppearanceMode::Dark,
        ] {
            let resolved = ink.resolved_for_appearance(appearance);
            assert_eq!(
                HardwareControlGeometry::backlight_glint_color(&resolved),
                resolved.resolved_accent(Color::rgb(217, 56, 41))
            );
            let set = render_hardware_control_canvases(480, &resolved);
            let has_blue_tint = set
                .colortemp_backing
                .data
                .as_chunks::<4>()
                .0
                .iter()
                .any(|px| px[3] > 20 && i16::from(px[2]) > i16::from(px[0]) + 40);
            assert!(!has_blue_tint);
        }
    }
}
