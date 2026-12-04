use crate::cart_renderer::{shift_color, PixelCanvas};
use crate::media_style::{MediaShape, MediaStyle};
use crate::sdl::Color;
use crate::theme::LayoutMode;

const INK_OUTLINE_WIDTH: f32 = 2.0;
const HIFI_OUTLINE_WIDTH: f32 = 1.1;
const HUCARD_PIN_COUNT: i32 = 22;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellFinish {
    SoftStudio,
    EditorialInk,
    PrecisionHifi,
    RichStudio,
}

impl ShellFinish {
    pub fn from_layout(layout: LayoutMode) -> Self {
        match layout {
            LayoutMode::SingleHero => Self::SoftStudio,
            LayoutMode::EditorialInk => Self::EditorialInk,
            LayoutMode::HifiGeometric => Self::PrecisionHifi,
            LayoutMode::CardFan => Self::RichStudio,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LabelBounds {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub top_radius: f32,
    pub bottom_radius: f32,
    pub bl_chamfer: f32,
    pub top_arch: f32,
}

impl LabelBounds {
    pub fn uniform(x: i32, y: i32, w: i32, h: i32, radius: f32) -> Self {
        Self {
            x,
            y,
            w,
            h,
            top_radius: radius,
            bottom_radius: radius,
            bl_chamfer: 0.0,
            top_arch: 0.0,
        }
    }

    pub fn asymmetric(x: i32, y: i32, w: i32, h: i32, top_radius: f32, bottom_radius: f32) -> Self {
        Self {
            x,
            y,
            w,
            h,
            top_radius,
            bottom_radius,
            bl_chamfer: 0.0,
            top_arch: 0.0,
        }
    }

    pub fn with_bl_chamfer(mut self, chamfer: f32) -> Self {
        self.bl_chamfer = chamfer;
        self
    }

    pub fn with_top_arch(mut self, arch: f32) -> Self {
        self.top_arch = arch;
        self
    }

    pub fn offset(self, dx: i32, dy: i32, expand: i32) -> Self {
        let dr = expand as f32 * 0.75;
        Self {
            x: self.x + dx - expand,
            y: self.y + dy - expand,
            w: (self.w + expand * 2).max(2),
            h: (self.h + expand * 2).max(2),
            top_radius: (self.top_radius + dr).max(1.0),
            bottom_radius: (self.bottom_radius + dr).max(1.0),
            bl_chamfer: if self.bl_chamfer > 0.0 {
                (self.bl_chamfer + expand as f32 * 0.6).max(0.0)
            } else {
                0.0
            },
            top_arch: self.top_arch,
        }
    }

    pub fn sdf(&self, px: f32, py: f32) -> f32 {
        let r_bl = if self.bl_chamfer > 0.0 {
            1.5
        } else {
            self.bottom_radius
        };
        let mut d = rounded_rect_4_sdf(
            px,
            py,
            self.x as f32,
            self.y as f32,
            self.w as f32,
            self.h as f32,
            self.top_radius,
            self.top_radius,
            self.bottom_radius,
            r_bl,
        );
        if self.top_arch > 0.0 {
            let hw = (self.w as f32 * 0.5).max(1.0);
            let s = self.top_arch;
            let arch_r = (hw * hw + s * s) / (2.0 * s);
            let cx = self.x as f32 + hw;
            let cy = self.y as f32 + arch_r;
            let d_arch = ((px - cx).hypot(py - cy)) - arch_r;
            d = smooth_intersect(d, d_arch, 5.5);
        }
        if self.bl_chamfer <= 0.0 {
            return d;
        }
        let diag = ((self.x as f32 + self.bl_chamfer - px)
            + (py - (self.y as f32 + self.h as f32 - self.bl_chamfer))
            - self.bl_chamfer)
            * std::f32::consts::FRAC_1_SQRT_2;
        d.max(diag)
    }
}

#[derive(Clone, Copy)]
struct SurfacePalette {
    is_ink: bool,
    groove_dark: Color,
    groove_light: Color,
    recess_fill: Color,
    seam_dark: Color,
    seam_light: Color,
    triangle_col: Color,
    gold_pin: Color,
    ic_chip: Color,
    paper: Color,
    ink: Color,
}

impl SurfacePalette {
    fn shaded(shell: Color, finish: ShellFinish) -> Self {
        let groove_delta = match finish {
            ShellFinish::RichStudio => -42,
            ShellFinish::PrecisionHifi => -28,
            _ => -34,
        };
        let light_delta = match finish {
            ShellFinish::RichStudio => 28,
            ShellFinish::PrecisionHifi => 14,
            _ => 20,
        };
        let is_dark = (shell.r as u16 + shell.g as u16 + shell.b as u16) < 240;
        let triangle_col = if is_dark {
            shift_color(shell, -18)
        } else {
            shift_color(shell, -34)
        };
        Self {
            is_ink: false,
            groove_dark: shift_color(shell, groove_delta),
            groove_light: shift_color(shell, light_delta),
            recess_fill: shift_color(shell, -20),
            seam_dark: shift_color(shell, groove_delta + 6),
            seam_light: shift_color(shell, light_delta - 4),
            triangle_col,
            gold_pin: Color::rgb(212, 172, 64),
            ic_chip: Color::rgb(34, 36, 42),
            paper: shell,
            ink: shift_color(shell, -42),
        }
    }

    fn ink(paper: Color, ink: Color) -> Self {
        Self {
            is_ink: true,
            groove_dark: ink.with_alpha(150),
            groove_light: paper,
            recess_fill: paper,
            seam_dark: ink.with_alpha(145),
            seam_light: paper,
            triangle_col: ink.with_alpha(165),
            gold_pin: ink.with_alpha(145),
            ic_chip: ink.with_alpha(185),
            paper,
            ink,
        }
    }
}

pub fn rounded_rect_sdf(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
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

#[allow(clippy::too_many_arguments)]
pub fn rounded_rect_4_sdf(
    px: f32,
    py: f32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r_tl: f32,
    r_tr: f32,
    r_br: f32,
    r_bl: f32,
) -> f32 {
    let half_w = w * 0.5;
    let half_h = h * 0.5;
    let dx_c = px - (x + half_w);
    let dy_c = py - (y + half_h);
    let r = if dx_c >= 0.0 {
        if dy_c >= 0.0 {
            r_br
        } else {
            r_tr
        }
    } else if dy_c >= 0.0 {
        r_bl
    } else {
        r_tl
    };
    let rad = r.min(half_w).min(half_h).max(0.0);
    let dx = dx_c.abs() - (half_w - rad);
    let dy = dy_c.abs() - (half_h - rad);
    let out = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
    let inside = dx.max(dy).min(0.0);
    out + inside - rad
}

fn ellipse_sdf(px: f32, py: f32, cx: f32, cy: f32, rx: f32, ry: f32) -> f32 {
    let rx_safe = rx.max(1.0);
    let ry_safe = ry.max(1.0);
    let nx = (px - cx) / rx_safe;
    let ny = (py - cy) / ry_safe;
    let k0 = (nx * nx + ny * ny).sqrt();
    if k0 < 1e-4 {
        return -rx_safe.min(ry_safe);
    }
    let k1 = ((nx / rx_safe).powi(2) + (ny / ry_safe).powi(2)).sqrt();
    k0 * (k0 - 1.0) / k1.max(1e-4)
}

fn smooth_intersect(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.max(b) + h * h * k * 0.25
}

const VB_TOP_CORNER_RADIUS: f32 = 9.5;
const VB_BODY_BOTTOM_RATIO: f32 = 0.835;
const VB_CAP_INSET_RATIO: f32 = 0.024;
const VB_CAP_CORNER_RADIUS: f32 = 3.5;

fn virtual_boy_shell_sdf(rx: f32, ry: f32, w: f32, h: f32) -> f32 {
    let body_h = h * VB_BODY_BOTTOM_RATIO;
    let d_body = rounded_rect_4_sdf(
        rx,
        ry,
        0.0,
        0.0,
        w,
        body_h,
        VB_TOP_CORNER_RADIUS,
        VB_TOP_CORNER_RADIUS,
        2.5,
        2.5,
    );
    let cap_inset = w * VB_CAP_INSET_RATIO;
    let cap_top = body_h - 3.0;
    let d_cap = rounded_rect_4_sdf(
        rx,
        ry,
        cap_inset,
        cap_top,
        w - cap_inset * 2.0,
        h - cap_top,
        1.5,
        1.5,
        VB_CAP_CORNER_RADIUS,
        VB_CAP_CORNER_RADIUS,
    );
    d_body.min(d_cap)
}

const THIRTY2X_TOP_CORNER_R: f32 = 12.0;
const THIRTY2X_BOT_CORNER_R: f32 = 3.5;

fn sega_32x_shell_sdf(rx: f32, ry: f32, w: f32, h: f32) -> f32 {
    let d_rect = rounded_rect_4_sdf(
        rx,
        ry,
        0.0,
        0.0,
        w,
        h,
        THIRTY2X_TOP_CORNER_R,
        THIRTY2X_TOP_CORNER_R,
        THIRTY2X_BOT_CORNER_R,
        THIRTY2X_BOT_CORNER_R,
    );
    let d_crown = ellipse_sdf(rx, ry, w * 0.5, h * 6.0, w * 6.0, h * 6.0);
    smooth_intersect(d_rect, d_crown, 3.0)
}

pub fn shell_sdf(shape: MediaShape, rx: f32, ry: f32, w: f32, h: f32) -> f32 {
    match shape {
        MediaShape::GameBoy | MediaShape::GameBoyColor => {
            let d_main = rounded_rect_4_sdf(rx, ry, 0.0, 0.0, w, h, 3.0, 2.5, 4.0, 4.0);
            let notch_w = (w * 0.09).round();
            let notch_h = (h * 0.056).round();
            let d_notch =
                rounded_rect_sdf(rx, ry, w - notch_w, -4.0, notch_w + 4.0, notch_h + 4.0, 1.0);
            d_main.max(-d_notch)
        }
        MediaShape::GameBoyAdvance => {
            let ear_h = h * 0.195;
            let d_ears = rounded_rect_4_sdf(rx, ry, 0.0, 0.0, w, ear_h, 11.0, 11.0, 3.0, 3.0);
            let inset = w * 0.028;
            let d_body = rounded_rect_4_sdf(
                rx,
                ry,
                inset,
                ear_h - 6.0,
                w - inset * 2.0,
                h - ear_h + 6.0,
                2.0,
                2.0,
                5.0,
                5.0,
            );
            d_ears.min(d_body)
        }
        MediaShape::Snes => {
            let d_center =
                rounded_rect_4_sdf(rx, ry, w * 0.145, 0.0, w * 0.710, h, 3.0, 3.0, 2.0, 2.0);
            let d_wings =
                rounded_rect_4_sdf(rx, ry, 0.0, h * 0.032, w, h * 0.968, 2.5, 2.5, 2.0, 2.0);
            d_center.min(d_wings)
        }
        MediaShape::Nes => {
            let d_upper = rounded_rect_sdf(rx, ry, 0.0, 0.0, w, h * 0.82, 2.5);
            let d_base = rounded_rect_sdf(rx, ry, w * 0.055, h * 0.78, w * 0.89, h * 0.22, 2.5);
            d_upper.min(d_base)
        }
        MediaShape::N64 => {
            let d_bounds = rounded_rect_4_sdf(rx, ry, 0.0, 0.0, w, h, 5.0, 5.0, 2.0, 2.0);
            let d_arch = ellipse_sdf(rx, ry, w * 0.5, h * 1.45, w * 1.15, h * 1.45);
            smooth_intersect(d_bounds, d_arch, 4.0)
        }
        MediaShape::Genesis => {
            // Straight vertical outer edges (no forward-tilt taper) with gentle
            // symmetric top/bottom foreshortening as the flanks curve backward.
            let cx = w * 0.5;
            let shoulder_t = (((rx - cx).abs() - w * 0.34) / (w * 0.16)).clamp(0.0, 1.0);
            let curve_foreshorten = shoulder_t * shoulder_t * 2.5;
            rounded_rect_4_sdf(
                rx,
                ry,
                0.0,
                curve_foreshorten,
                w,
                h - curve_foreshorten * 2.0,
                7.0,
                7.0,
                10.0,
                10.0,
            )
        }
        MediaShape::Sega32X => sega_32x_shell_sdf(rx, ry, w, h),
        MediaShape::MasterSystem => {
            let d_main = rounded_rect_sdf(rx, ry, 0.0, 0.0, w, h, 3.0);
            let notch_w = (w * 0.016).max(2.5);
            let notch_h = (h * 0.014).max(2.0);
            let mut d = d_main;
            for ratio in SMS_RIB_Y_RATIOS {
                let ny = h * ratio - notch_h * 0.5;
                let nl = rounded_rect_sdf(rx, ry, -2.0, ny, notch_w + 2.0, notch_h, 0.6);
                let nr = rounded_rect_sdf(rx, ry, w - notch_w, ny, notch_w + 2.0, notch_h, 0.6);
                d = d.max(-nl).max(-nr);
            }
            d
        }
        MediaShape::GameGear => rounded_rect_4_sdf(rx, ry, 0.0, 0.0, w, h, 5.5, 5.5, 3.0, 3.0),
        MediaShape::HuCard => rounded_rect_sdf(rx, ry, 0.0, 0.0, w, h, 5.5),
        MediaShape::NeoGeoPocket => {
            let lip_h = h * 0.135;
            let d_lip = rounded_rect_4_sdf(rx, ry, 0.0, 0.0, w, lip_h, 2.5, 2.5, 1.5, 1.5);
            let inset = w * 0.014;
            let d_body = rounded_rect_4_sdf(
                rx,
                ry,
                inset,
                lip_h - 4.0,
                w - inset * 2.0,
                h - lip_h + 4.0,
                1.5,
                1.5,
                2.5,
                2.5,
            );
            d_lip.min(d_body)
        }
        MediaShape::WonderSwan => {
            let d_main = rounded_rect_4_sdf(rx, ry, 0.0, 0.0, w, h, 3.5, 3.5, 3.0, 3.0);
            let notch_w = (w * 0.024).max(4.0);
            let notch_y = h * 0.77;
            let notch_h = h * 0.115;
            let nl = rounded_rect_sdf(rx, ry, -2.0, notch_y, notch_w + 2.0, notch_h, 1.2);
            let nr = rounded_rect_sdf(rx, ry, w - notch_w, notch_y, notch_w + 2.0, notch_h, 1.2);
            d_main.max(-nl).max(-nr)
        }
        MediaShape::AtariCart => rounded_rect_sdf(rx, ry, 0.0, 0.0, w, h, 3.0),
        MediaShape::MsxCart => rounded_rect_4_sdf(rx, ry, 0.0, 0.0, w, h, 8.0, 8.0, 5.0, 5.0),
        MediaShape::VirtualBoy => virtual_boy_shell_sdf(rx, ry, w, h),
        MediaShape::DsCard => {
            rounded_rect_4_sdf(rx, ry, 0.0, 0.0, w, h, 5.5, 5.5, 5.5, (w * 0.125).round())
        }
        MediaShape::JewelCase
        | MediaShape::SaturnLongbox
        | MediaShape::DreamcastCase
        | MediaShape::SegaCdCase => {
            let d_case = rounded_rect_sdf(rx, ry, 2.0, 0.0, w - 2.0, h, 3.5);
            let d_nub_top = rounded_rect_sdf(rx, ry, 0.0, h * 0.04, 5.0, h * 0.075, 1.5);
            let d_nub_bot = rounded_rect_sdf(rx, ry, 0.0, h * 0.885, 5.0, h * 0.075, 1.5);
            d_case.min(d_nub_top).min(d_nub_bot)
        }
        MediaShape::FamicomDisk => rounded_rect_sdf(rx, ry, 0.0, 0.0, w, h, 3.5),
        MediaShape::UmdCase => {
            let cy = h * 0.49;
            let r_top = (w * 0.49).min(cy);
            let d_circle = ellipse_sdf(rx, ry, w * 0.5, cy, r_top, r_top);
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
        MediaShape::ArcadeMvs => rounded_rect_sdf(rx, ry, 0.0, 0.0, w, h, 5.0),
        MediaShape::Pico8 | MediaShape::GenericCart => {
            let d_upper = rounded_rect_sdf(rx, ry, 0.0, 0.0, w, h * 0.87, 7.0);
            let d_lower = rounded_rect_sdf(rx, ry, w * 0.04, h * 0.78, w * 0.92, h * 0.22, 4.5);
            d_upper.min(d_lower)
        }
    }
}

pub fn default_label_bounds(shape: MediaShape, bx: i32, by: i32, bw: i32, bh: i32) -> LabelBounds {
    match shape {
        MediaShape::GameBoy | MediaShape::GameBoyColor => LabelBounds::uniform(
            bx + (bw as f32 * 0.124).round() as i32,
            by + (bh as f32 * 0.292).round() as i32,
            (bw as f32 * 0.752).round() as i32,
            (bh as f32 * 0.575).round() as i32,
            4.0,
        ),
        MediaShape::GameBoyAdvance => LabelBounds::uniform(
            bx + (bw as f32 * 0.124).round() as i32,
            by + (bh as f32 * 0.218).round() as i32,
            (bw as f32 * 0.752).round() as i32,
            (bh as f32 * 0.670).round() as i32,
            6.5,
        ),
        MediaShape::Nes => LabelBounds::asymmetric(
            bx + (bw as f32 * 0.418).round() as i32,
            by,
            (bw as f32 * 0.450).round() as i32,
            (bh as f32 * 0.675).round() as i32,
            0.0,
            2.5,
        ),
        MediaShape::Snes => LabelBounds::asymmetric(
            bx + (bw as f32 * 0.180).round() as i32,
            by,
            (bw as f32 * 0.640).round() as i32,
            (bh as f32 * 0.445).round() as i32,
            0.0,
            6.5,
        ),
        MediaShape::N64 => LabelBounds::asymmetric(
            bx + (bw as f32 * 0.255).round() as i32,
            by + (bh as f32 * 0.068).round() as i32,
            (bw as f32 * 0.490).round() as i32,
            (bh as f32 * 0.855).round() as i32,
            9.0,
            8.0,
        )
        .with_top_arch(7.5),
        MediaShape::Genesis => LabelBounds::asymmetric(
            bx + (bw as f32 * 0.160).round() as i32,
            by + 1,
            (bw as f32 * 0.680).round() as i32,
            (bh as f32 * 0.865).round() as i32,
            0.0,
            6.0,
        ),
        MediaShape::Sega32X => {
            let lw = (bw as f32 * 0.69).round() as i32;
            let lh = (bh as f32 * 0.60).round() as i32;
            LabelBounds::uniform(
                bx + (bw - lw) / 2,
                by + (bh as f32 * 0.095).round() as i32,
                lw,
                lh,
                7.0,
            )
        }
        MediaShape::MasterSystem => LabelBounds::asymmetric(
            bx + (bw as f32 * 0.032).round() as i32,
            by + 1,
            (bw as f32 * 0.936).round() as i32,
            (bh as f32 * 0.285).round() as i32,
            0.0,
            2.0,
        ),
        MediaShape::GameGear => LabelBounds::asymmetric(
            bx + (bw as f32 * 0.105).round() as i32,
            by + (bh as f32 * 0.185).round() as i32,
            (bw as f32 * 0.790).round() as i32,
            (bh as f32 * 0.600).round() as i32,
            18.0,
            3.5,
        ),
        MediaShape::HuCard => LabelBounds::uniform(
            bx + (bw as f32 * 0.055).round() as i32,
            by + (bh as f32 * 0.425).round() as i32,
            (bw as f32 * 0.89).round() as i32,
            (bh as f32 * 0.465).round() as i32,
            1.5,
        ),
        MediaShape::NeoGeoPocket => LabelBounds::uniform(
            bx + (bw as f32 * 0.105).round() as i32,
            by + (bh as f32 * 0.228).round() as i32,
            (bw as f32 * 0.790).round() as i32,
            (bh as f32 * 0.540).round() as i32,
            5.5,
        ),
        MediaShape::WonderSwan => LabelBounds::uniform(
            bx + (bw as f32 * 0.042).round() as i32,
            by + (bh as f32 * 0.148).round() as i32,
            (bw as f32 * 0.916).round() as i32,
            (bh as f32 * 0.562).round() as i32,
            4.5,
        ),
        MediaShape::AtariCart => LabelBounds::uniform(
            bx + (bw as f32 * 0.08).round() as i32,
            by + (bh as f32 * 0.048).round() as i32,
            (bw as f32 * 0.84).round() as i32,
            (bh as f32 * 0.885).round() as i32,
            4.0,
        ),
        MediaShape::MsxCart => {
            let lw = (bw as f32 * 0.72).round() as i32;
            let lh = (bh as f32 * 0.76).round() as i32;
            LabelBounds::asymmetric(bx + (bw - lw) / 2, by, lw, lh, 0.0, 4.0)
        }
        MediaShape::VirtualBoy => {
            let lw = (bw as f32 * 0.74).round() as i32;
            let lh = (bh as f32 * 0.595).round() as i32;
            LabelBounds::uniform(
                bx + (bw - lw) / 2,
                by + (bh as f32 * 0.095).round() as i32,
                lw,
                lh,
                2.5,
            )
        }
        MediaShape::DsCard => LabelBounds::uniform(
            bx + (bw as f32 * 0.092).round() as i32,
            by + (bh as f32 * 0.068).round() as i32,
            (bw as f32 * 0.816).round() as i32,
            (bh as f32 * 0.822).round() as i32,
            7.0,
        )
        .with_bl_chamfer((bw as f32 * 0.085).round()),
        MediaShape::JewelCase
        | MediaShape::SaturnLongbox
        | MediaShape::DreamcastCase
        | MediaShape::SegaCdCase => {
            let spine_w = (bw as f32 * 0.095).round() as i32;
            LabelBounds::uniform(bx + spine_w + 6, by + 5, bw - spine_w - 14, bh - 10, 1.5)
        }
        MediaShape::FamicomDisk => LabelBounds::uniform(
            bx + (bw as f32 * 0.055).round() as i32,
            by + (bh as f32 * 0.04).round() as i32,
            (bw as f32 * 0.89).round() as i32,
            (bh as f32 * 0.86).round() as i32,
            1.5,
        ),
        MediaShape::UmdCase => {
            let diam = (bw.min(bh) as f32 * 0.855).round() as i32;
            let lx = bx + (bw - diam) / 2;
            let ly = by + ((bh as f32 * 0.485) - diam as f32 * 0.5).round() as i32;
            LabelBounds::uniform(lx, ly, diam, diam, diam as f32 * 0.5)
        }
        MediaShape::ArcadeMvs => LabelBounds::uniform(bx + 18, by + 38, bw - 36, bh - 72, 4.0),
        MediaShape::Pico8 | MediaShape::GenericCart => {
            LabelBounds::uniform(bx + 18, by + 34, bw - 36, bh - 56, 5.0)
        }
    }
}

fn sdf_normal(shape: MediaShape, rx: f32, ry: f32, w: f32, h: f32) -> (f32, f32) {
    let eps = 0.75;
    let gx = shell_sdf(shape, rx + eps, ry, w, h) - shell_sdf(shape, rx - eps, ry, w, h);
    let gy = shell_sdf(shape, rx, ry + eps, w, h) - shell_sdf(shape, rx, ry - eps, w, h);
    let len = (gx * gx + gy * gy).sqrt();
    if len < 1e-4 {
        (0.0, -1.0)
    } else {
        (gx / len, gy / len)
    }
}

fn smooth_sdf_coverage(d: f32) -> f32 {
    let t = ((0.65 - d) / 1.30).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[allow(clippy::too_many_arguments)]
fn fill_sdf_shaded_shell(
    canvas: &mut PixelCanvas,
    shape: MediaShape,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    base: Color,
    finish: ShellFinish,
) {
    let w = bw as f32;
    let h = bh as f32;
    let (grad_range, bevel_w, hi_strength, lo_strength, edge_outline) = match finish {
        ShellFinish::SoftStudio => (14.0, 2.5, 0.55, 0.62, false),
        ShellFinish::PrecisionHifi => (7.0, 1.7, 0.32, 0.42, true),
        ShellFinish::RichStudio => (20.0, 2.8, 0.74, 0.78, false),
        ShellFinish::EditorialInk => (14.0, 2.5, 0.55, 0.62, false),
    };
    let light = shift_color(
        base,
        match finish {
            ShellFinish::RichStudio => 34,
            ShellFinish::PrecisionHifi => 18,
            _ => 26,
        },
    );
    let dark = shift_color(
        base,
        match finish {
            ShellFinish::RichStudio => -36,
            ShellFinish::PrecisionHifi => -20,
            _ => -28,
        },
    );
    let hifi_rim = shift_color(base, -44);

    let y0 = (by - 1).max(0);
    let y1 = (by + bh + 1).min(canvas.height);
    let x0 = (bx - 1).max(0);
    let x1 = (bx + bw + 1).min(canvas.width);

    for py in y0..y1 {
        let v_t = ((py - by) as f32 / h.max(1.0)).clamp(0.0, 1.0);
        let grad = shift_color(base, ((0.35 - v_t) * grad_range) as i16);
        for px in x0..x1 {
            let rx = px as f32 + 0.5 - bx as f32;
            let ry = py as f32 + 0.5 - by as f32;
            let d = shell_sdf(shape, rx, ry, w, h);
            let cov = smooth_sdf_coverage(d);
            if cov <= 0.0 {
                continue;
            }
            let mut col = grad;
            if d > -bevel_w {
                let (nx, ny) = sdf_normal(shape, rx, ry, w, h);
                let rim_t = ((d + bevel_w) / bevel_w).clamp(0.0, 1.0);
                let light_dot = -(nx * 0.45 + ny * 0.89);
                if light_dot >= 0.0 {
                    col = col.lerp(light, (0.35 + light_dot * 0.65) * hi_strength * rim_t);
                } else {
                    col = col.lerp(dark, (0.35 + (-light_dot) * 0.65) * lo_strength * rim_t);
                }
            }
            if edge_outline && d > -HIFI_OUTLINE_WIDTH - 0.35 {
                let edge_t = (d + HIFI_OUTLINE_WIDTH + 0.35).clamp(0.0, 1.0);
                col = col.lerp(hifi_rim, edge_t * 0.72);
            }
            let a = ((col.a as f32) * cov).round() as u8;
            canvas.blend_px(px, py, col.with_alpha(a));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn fill_sdf_ink_shell(
    canvas: &mut PixelCanvas,
    shape: MediaShape,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    paper: Color,
    ink: Color,
) {
    let w = bw as f32;
    let h = bh as f32;
    let y0 = (by - 1).max(0);
    let y1 = (by + bh + 1).min(canvas.height);
    let x0 = (bx - 1).max(0);
    let x1 = (bx + bw + 1).min(canvas.width);

    for py in y0..y1 {
        for px in x0..x1 {
            let rx = px as f32 + 0.5 - bx as f32;
            let ry = py as f32 + 0.5 - by as f32;
            let d = shell_sdf(shape, rx, ry, w, h);
            let cov = smooth_sdf_coverage(d);
            if cov <= 0.0 {
                continue;
            }
            let base = if d > -INK_OUTLINE_WIDTH - 0.65 {
                let u = ((d + INK_OUTLINE_WIDTH + 0.65) / 1.30).clamp(0.0, 1.0);
                let mix = u * u * (3.0 - 2.0 * u);
                paper.lerp(ink, mix)
            } else {
                paper
            };
            let a = ((base.a as f32) * cov).round() as u8;
            canvas.blend_px(px, py, base.with_alpha(a));
        }
    }
}

pub fn render_shaded_shell(
    canvas: &mut PixelCanvas,
    style: &MediaStyle,
    finish: ShellFinish,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
) -> LabelBounds {
    let shell_base = match style.shape {
        MediaShape::JewelCase
        | MediaShape::SaturnLongbox
        | MediaShape::DreamcastCase
        | MediaShape::SegaCdCase
        | MediaShape::FamicomDisk => Color::rgb(212, 218, 226),
        _ => style.shell_color,
    };
    fill_sdf_shaded_shell(canvas, style.shape, bx, by, bw, bh, shell_base, finish);

    let pal = SurfacePalette::shaded(style.shell_color, finish);
    draw_surface_details(canvas, style.shape, bx, by, bw, bh, &pal);
    default_label_bounds(style.shape, bx, by, bw, bh)
}

#[allow(clippy::too_many_arguments)]
pub fn render_ink_shell(
    canvas: &mut PixelCanvas,
    shape: MediaShape,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    paper: Color,
    ink: Color,
) -> LabelBounds {
    fill_sdf_ink_shell(canvas, shape, bx, by, bw, bh, paper, ink);
    let pal = SurfacePalette::ink(paper, ink);
    draw_surface_details(canvas, shape, bx, by, bw, bh, &pal);
    default_label_bounds(shape, bx, by, bw, bh)
}

#[allow(clippy::too_many_arguments)]
pub fn draw_ink_mono_interior(
    canvas: &mut PixelCanvas,
    rect: &LabelBounds,
    shape: MediaShape,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    ink: Color,
) {
    let faint = ink.with_alpha(68);
    let mid = ink.with_alpha(128);
    if matches!(
        shape,
        MediaShape::JewelCase
            | MediaShape::SaturnLongbox
            | MediaShape::DreamcastCase
            | MediaShape::SegaCdCase
            | MediaShape::UmdCase
    ) {
        let cx = rect.x as f32 + rect.w as f32 * 0.5;
        let cy = rect.y as f32 + rect.h as f32 * 0.5;
        let r = (rect.w.min(rect.h) as f32 * 0.36).max(16.0);
        canvas.stroke_circle(cx, cy, r, 1.3, faint);
        canvas.stroke_circle(cx, cy, (r * 0.24).max(5.0), 1.3, mid);
    } else if shape == MediaShape::FamicomDisk {
        let icon_s = (rect.w.min(rect.h) as f32 * 0.56).round().max(24.0) as i32;
        let ix = rect.x + (rect.w - icon_s) / 2;
        let iy = rect.y + (rect.h - icon_s) / 2;
        let card = LabelBounds::uniform(ix, iy, icon_s, icon_s, 3.0);
        canvas.fill_stroke_label(&card, 1.2, Color::rgba(0, 0, 0, 0), faint);
        let win_w = (icon_s as f32 * 0.14).round().max(4.0) as i32;
        let win_h = (icon_s as f32 * 0.30).round().max(8.0) as i32;
        canvas.fill_rect_blend(ix + (icon_s - win_w) / 2, iy + 3, win_w, win_h, mid);
        canvas.stroke_circle(
            ix as f32 + icon_s as f32 * 0.5,
            iy as f32 + icon_s as f32 * 0.54,
            (icon_s as f32 * 0.14).max(5.0),
            1.2,
            mid,
        );
    } else if shape == MediaShape::MasterSystem {
        let cell = (rect.h as f32 / 5.0).round().max(8.0) as i32;
        let mut gx = rect.x + cell;
        while gx < rect.x + rect.w - 2 {
            canvas.fill_rect_blend(gx, rect.y + 2, 1, (rect.h - 4).max(2), faint);
            gx += cell;
        }
        let mut gy = rect.y + cell;
        while gy < rect.y + rect.h - 2 {
            canvas.fill_rect_blend(rect.x + 2, gy, (rect.w - 4).max(2), 1, faint);
            gy += cell;
        }
    } else {
        canvas.fill_rect_blend(rect.x + 12, rect.y + 15, (rect.w - 24).max(4), 1, faint);
        canvas.fill_rect_blend(
            rect.x + 12,
            rect.y + 22,
            ((rect.w - 24) * 2 / 3).max(4),
            1,
            faint,
        );
        canvas.fill_rect_blend(
            rect.x + 12,
            rect.y + rect.h - 14,
            ((rect.w - 24) / 2).max(4),
            1,
            faint,
        );
    }

    if !matches!(
        shape,
        MediaShape::JewelCase
            | MediaShape::SaturnLongbox
            | MediaShape::DreamcastCase
            | MediaShape::SegaCdCase
            | MediaShape::FamicomDisk
            | MediaShape::UmdCase
            | MediaShape::HuCard
            | MediaShape::MasterSystem
            | MediaShape::MsxCart
            | MediaShape::VirtualBoy
    ) {
        let tri_cx = bx + bw / 2;
        let tri_y = by + bh - 12;
        draw_down_triangle_raw(canvas, tri_cx, tri_y, 5, mid);
    }
}

fn draw_grip_ribs(
    canvas: &mut PixelCanvas,
    x: i32,
    y: i32,
    w: i32,
    count: i32,
    pitch: i32,
    pal: &SurfacePalette,
) {
    if w <= 0 {
        return;
    }
    for i in 0..count {
        let gy = y + i * pitch;
        if pal.is_ink {
            canvas.fill_rect_blend(x, gy, w, 1, pal.groove_dark);
        } else {
            canvas.fill_rounded_rect(x, gy, w, 2, 0.8, pal.groove_dark);
            canvas.fill_rounded_rect(x, gy + 2, w, 1, 0.4, pal.groove_light);
        }
    }
}

fn draw_seam_h(canvas: &mut PixelCanvas, x: i32, y: i32, w: i32, pal: &SurfacePalette) {
    if w <= 0 {
        return;
    }
    if pal.is_ink {
        canvas.fill_rect_blend(x, y, w, 1, pal.seam_dark);
    } else {
        canvas.fill_rect_blend(x, y, w, 1, pal.seam_dark);
        canvas.fill_rect_blend(x, y + 1, w, 1, pal.seam_light);
    }
}

fn draw_seam_v(canvas: &mut PixelCanvas, x: i32, y: i32, h: i32, pal: &SurfacePalette) {
    if h <= 0 {
        return;
    }
    if pal.is_ink {
        canvas.fill_rect_blend(x, y, 1, h, pal.seam_dark);
    } else {
        canvas.fill_rect_blend(x, y, 1, h, pal.seam_dark);
        canvas.fill_rect_blend(x + 1, y, 1, h, pal.seam_light);
    }
}

fn draw_recessed_pill(
    canvas: &mut PixelCanvas,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    radius: f32,
    pal: &SurfacePalette,
) {
    if pal.is_ink {
        canvas.fill_stroke_rounded_rect(x, y, w, h, radius, 1.3, pal.paper, pal.ink);
    } else {
        canvas.fill_rounded_rect(x, y - 1, w, h + 1, radius, pal.groove_dark);
        canvas.fill_rounded_rect(x, y + 1, w, h, radius, pal.groove_light);
        canvas.fill_rounded_rect(x, y, w, h, radius, pal.recess_fill);
    }
}

fn draw_down_triangle_raw(canvas: &mut PixelCanvas, cx: i32, y: i32, half_w: i32, col: Color) {
    for row in 0..=half_w {
        let span = (half_w - row).max(0);
        if span == 0 {
            canvas.blend_px(cx, y + row, col);
        } else {
            canvas.fill_rect_blend(cx - span, y + row, span * 2 + 1, 1, col);
        }
    }
}

fn draw_down_triangle(
    canvas: &mut PixelCanvas,
    cx: i32,
    y: i32,
    half_w: i32,
    pal: &SurfacePalette,
) {
    if !pal.is_ink {
        draw_down_triangle_raw(canvas, cx, y + 1, half_w, pal.groove_light);
    }
    draw_down_triangle_raw(canvas, cx, y, half_w, pal.triangle_col);
}

fn draw_wide_down_triangle_raw(
    canvas: &mut PixelCanvas,
    cx: i32,
    y: i32,
    half_w: i32,
    height: i32,
    col: Color,
) {
    let h = height.max(2);
    for row in 0..h {
        let t = row as f32 / (h - 1).max(1) as f32;
        let span = ((1.0 - t) * half_w as f32).round() as i32;
        if span <= 0 {
            canvas.blend_px(cx, y + row, col);
        } else {
            canvas.fill_rect_blend(cx - span, y + row, span * 2 + 1, 1, col);
        }
    }
}

fn draw_wide_down_triangle(
    canvas: &mut PixelCanvas,
    cx: i32,
    y: i32,
    half_w: i32,
    height: i32,
    pal: &SurfacePalette,
) {
    if !pal.is_ink {
        draw_wide_down_triangle_raw(canvas, cx, y + 1, half_w, height, pal.groove_light);
    }
    draw_wide_down_triangle_raw(canvas, cx, y, half_w, height, pal.triangle_col);
}

fn draw_gba_crescent_brow(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    let cx = bx as f32 + bw as f32 * 0.5;
    let span_half = bw as f32 * 0.345;
    let tip_y = by as f32 + bh as f32 * 0.145;
    let outer_peak_y = by as f32 + bh as f32 * 0.042;
    let inner_peak_y = by as f32 + bh as f32 * 0.072;
    let x0 = ((cx - span_half - 2.0).floor() as i32).max(0);
    let x1 = ((cx + span_half + 2.0).ceil() as i32).min(canvas.width);
    let y0 = ((outer_peak_y - 3.0).floor() as i32).max(0);
    let y1 = ((tip_y + 3.0).ceil() as i32).min(canvas.height);

    for px in x0..x1 {
        let nx = ((px as f32 + 0.5) - cx) / span_half;
        if nx.abs() >= 1.0 {
            continue;
        }
        let arch = 1.0 - nx * nx;
        let y_top = tip_y - (tip_y - outer_peak_y) * arch;
        let y_bot = tip_y - (tip_y - inner_peak_y) * arch;
        for py in y0..y1 {
            let fy = py as f32 + 0.5;
            if pal.is_ink {
                let d_top = (fy - y_top).abs();
                let d_bot = (fy - y_bot).abs();
                let d = d_top.min(d_bot);
                let cov = (1.15 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let a = ((pal.ink.a as f32) * cov * 0.85).round() as u8;
                    canvas.blend_px(px, py, pal.ink.with_alpha(a));
                }
            } else {
                let cov_in =
                    ((fy - y_top + 0.5).clamp(0.0, 1.0)) * ((y_bot - fy + 0.5).clamp(0.0, 1.0));
                if cov_in > 0.0 {
                    let a = ((pal.groove_dark.a as f32) * cov_in).round() as u8;
                    canvas.blend_px(px, py, pal.groove_dark.with_alpha(a));
                }
                let rim_cov = (1.0 - (fy - (y_top - 1.0)).abs()).clamp(0.0, 1.0);
                if rim_cov > 0.0 {
                    let a = ((pal.groove_light.a as f32) * rim_cov * 0.65).round() as u8;
                    canvas.blend_px(px, py, pal.groove_light.with_alpha(a));
                }
            }
        }
    }
}

fn draw_surface_details(
    canvas: &mut PixelCanvas,
    shape: MediaShape,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    match shape {
        MediaShape::GameBoy | MediaShape::GameBoyColor => {
            draw_details_gb(canvas, bx, by, bw, bh, pal);
        }
        MediaShape::GameBoyAdvance => draw_details_gba(canvas, bx, by, bw, bh, pal),
        MediaShape::Snes => draw_details_snes(canvas, bx, by, bw, bh, pal),
        MediaShape::Nes => draw_details_nes(canvas, bx, by, bw, bh, pal),
        MediaShape::N64 => draw_details_n64(canvas, bx, by, bw, bh, pal),
        MediaShape::Genesis => draw_details_genesis(canvas, bx, by, bw, bh, pal),
        MediaShape::Sega32X => draw_details_32x(canvas, bx, by, bw, bh, pal),
        MediaShape::MasterSystem => draw_details_sms(canvas, bx, by, bw, bh, pal),
        MediaShape::GameGear => draw_details_gg(canvas, bx, by, bw, bh, pal),
        MediaShape::HuCard => draw_details_hucard(canvas, bx, by, bw, bh, pal),
        MediaShape::NeoGeoPocket => draw_details_ngp(canvas, bx, by, bw, bh, pal),
        MediaShape::WonderSwan => draw_details_wonderswan(canvas, bx, by, bw, bh, pal),
        MediaShape::AtariCart => draw_details_atari(canvas, bx, by, bw, bh, pal),
        MediaShape::MsxCart => draw_details_msx(canvas, bx, by, bw, bh, pal),
        MediaShape::VirtualBoy => draw_details_vb(canvas, bx, by, bw, bh, pal),
        MediaShape::DsCard => draw_details_ds(canvas, bx, by, bw, bh, pal),
        MediaShape::JewelCase | MediaShape::SaturnLongbox => {
            draw_details_jewel(canvas, bx, by, bw, bh, pal)
        }
        MediaShape::DreamcastCase => draw_details_dreamcast(canvas, bx, by, bw, bh, pal),
        MediaShape::SegaCdCase => draw_details_segacd_case(canvas, bx, by, bw, bh, pal),
        MediaShape::FamicomDisk => draw_details_fds_case(canvas, bx, by, bw, bh, pal),
        MediaShape::UmdCase => draw_details_umd(canvas, bx, by, bw, bh, pal),
        MediaShape::ArcadeMvs => draw_details_mvs(canvas, bx, by, bw, bh, pal),
        MediaShape::Pico8 | MediaShape::GenericCart => {
            draw_details_generic(canvas, bx, by, bw, bh, pal);
        }
    }
}

fn draw_details_gb(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    let pill_w = (bw as f32 * 0.68).round() as i32;
    let pill_h = (bh as f32 * 0.175).round() as i32;
    let pill_x = bx + (bw - pill_w) / 2;
    let pill_y = by + (bh as f32 * 0.082).round() as i32;
    let left_rib_w = (pill_x - bx - 4).max(8);
    let right_rib_x = pill_x + pill_w + 3;
    let right_rib_w = (bx + bw - 2 - right_rib_x).max(8);

    let rib_y = pill_y + 2;
    let rib_pitch = ((pill_h - 4) / 5).max(5);
    draw_grip_ribs(canvas, bx + 2, rib_y, left_rib_w, 5, rib_pitch, pal);
    draw_grip_ribs(canvas, right_rib_x, rib_y, right_rib_w, 5, rib_pitch, pal);

    let radius = pill_h as f32 * 0.5;
    draw_recessed_pill(canvas, pill_x, pill_y, pill_w, pill_h, radius, pal);
    if !pal.is_ink {
        canvas.fill_stroke_rounded_rect(
            pill_x + 3,
            pill_y + 3,
            pill_w - 6,
            pill_h - 6,
            (radius - 3.0).max(2.0),
            1.2,
            Color::rgba(0, 0, 0, 0),
            pal.groove_dark.with_alpha(120),
        );
    }

    let channel_w = (bw as f32 * 0.032).round().max(4.0) as i32;
    let channel_y = by + (bh as f32 * 0.44).round() as i32;
    let channel_h = bh - (channel_y - by) - 4;
    if pal.is_ink {
        canvas.fill_rect_blend(bx + channel_w, channel_y, 1, channel_h, pal.seam_dark);
        canvas.fill_rect_blend(bx + 1, channel_y, channel_w, 1, pal.seam_dark);
        canvas.fill_rect_blend(
            bx + bw - channel_w - 1,
            channel_y,
            1,
            channel_h,
            pal.seam_dark,
        );
        canvas.fill_rect_blend(
            bx + bw - channel_w - 1,
            channel_y,
            channel_w,
            1,
            pal.seam_dark,
        );
    } else {
        let recess = pal.groove_dark.with_alpha(115);
        canvas.fill_rect_blend(bx + 1, channel_y, channel_w, channel_h, recess);
        canvas.fill_rect_blend(
            bx + channel_w + 1,
            channel_y,
            1,
            channel_h,
            pal.groove_light.with_alpha(95),
        );
        canvas.fill_rect_blend(
            bx + bw - channel_w - 1,
            channel_y,
            channel_w,
            channel_h,
            recess,
        );
        canvas.fill_rect_blend(
            bx + bw - channel_w - 2,
            channel_y,
            1,
            channel_h,
            pal.groove_light.with_alpha(95),
        );
    }

    let tri_half_w = (bw as f32 * 0.095).round() as i32;
    let tri_h = (bh as f32 * 0.072).round() as i32;
    draw_wide_down_triangle(
        canvas,
        bx + bw / 2,
        by + (bh as f32 * 0.895).round() as i32,
        tri_half_w,
        tri_h,
        pal,
    );
}

fn draw_details_gba(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    draw_gba_crescent_brow(canvas, bx, by, bw, bh, pal);

    let inset = (bw as f32 * 0.028).round() as i32;
    let channel_w = (bw as f32 * 0.016).round().max(3.0) as i32;
    let rail_y = by + (bh as f32 * 0.195).round() as i32;
    let rail_h = bh - (rail_y - by) - 5;
    if !pal.is_ink {
        let recess = pal.groove_dark.with_alpha(110);
        canvas.fill_rect_blend(bx + inset + 1, rail_y, channel_w, rail_h, recess);
        canvas.fill_rect_blend(
            bx + bw - inset - channel_w - 1,
            rail_y,
            channel_w,
            rail_h,
            recess,
        );
    }

    let tri_half_w = (bw as f32 * 0.09).round() as i32;
    let tri_h = (bh as f32 * 0.062).round() as i32;
    draw_wide_down_triangle(
        canvas,
        bx + bw / 2,
        by + (bh as f32 * 0.908).round() as i32,
        tri_half_w,
        tri_h,
        pal,
    );
}

fn draw_details_snes(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    let col_l = bx + (bw as f32 * 0.145).round() as i32;
    let col_r = bx + (bw as f32 * 0.855).round() as i32;

    let left_w = (col_l - (bx + 2)).max(4);
    let right_x = col_r + 1;
    let right_w = (bx + bw - 2 - right_x).max(4);
    for i in 0..5 {
        let gy = by + (bh as f32 * (0.17 + i as f32 * 0.165)).round() as i32;
        if pal.is_ink {
            canvas.fill_rect_blend(bx + 2, gy, left_w, 2, pal.ink.with_alpha(175));
            canvas.fill_rect_blend(right_x, gy, right_w, 2, pal.ink.with_alpha(175));
        } else {
            let dark = pal.groove_dark.with_alpha(205);
            let light = pal.groove_light.with_alpha(150);
            canvas.fill_rect_blend(bx + 2, gy, left_w, 3, dark);
            canvas.fill_rect_blend(bx + 2, gy + 3, left_w, 1, light);
            canvas.fill_rect_blend(right_x, gy, right_w, 3, dark);
            canvas.fill_rect_blend(right_x, gy + 3, right_w, 1, light);
        }
    }

    let screw_y = by as f32 + bh as f32 * 0.91;
    for sx in [bx as f32 + bw as f32 * 0.072, bx as f32 + bw as f32 * 0.928] {
        if pal.is_ink {
            canvas.stroke_circle(sx, screw_y, 3.2, 1.2, pal.seam_dark);
        } else {
            canvas.fill_circle(sx, screw_y, 3.2, pal.groove_dark.with_alpha(155));
            canvas.fill_circle(sx, screw_y, 1.6, pal.ink.with_alpha(110));
        }
    }

    let seam_y = by + (bh as f32 * 0.042).round() as i32;
    let seam_h = bh - (bh as f32 * 0.055).round() as i32;
    draw_seam_v(canvas, col_l - 1, seam_y, seam_h, pal);
    draw_seam_v(canvas, col_r, seam_y, seam_h, pal);

    let bay_x = bx + (bw as f32 * 0.180).round() as i32;
    let bay_w = (bw as f32 * 0.640).round() as i32;
    let bay_y = by + (bh as f32 * 0.625).round() as i32;
    let bay_h = (by + bh - 2 - bay_y).max(10);
    if pal.is_ink {
        canvas.fill_stroke_rounded_rect(
            bay_x,
            bay_y,
            bay_w,
            bay_h,
            2.5,
            1.3,
            pal.paper,
            pal.seam_dark,
        );
    } else {
        for row in 0..8 {
            let fade = 1.0 - row as f32 / 8.0;
            let a = (fade * fade * 95.0).round() as u8;
            canvas.fill_rect_blend(
                bay_x + 1,
                bay_y + row,
                bay_w - 2,
                1,
                pal.groove_dark.with_alpha(a),
            );
        }
        canvas.fill_rect_blend(bay_x, bay_y - 1, bay_w, 1, pal.groove_light.with_alpha(135));
        canvas.fill_rect_blend(bay_x, bay_y, bay_w, 1, pal.groove_dark.with_alpha(165));
        draw_seam_v(canvas, bay_x, bay_y, bay_h, pal);
        draw_seam_v(canvas, bay_x + bay_w - 1, bay_y, bay_h, pal);
    }

    let lock_x = bx + (bw as f32 * 0.40).round() as i32;
    let lock_w = (bw as f32 * 0.20).round() as i32;
    let lock_y = by + (bh as f32 * 0.630).round() as i32;
    let lock_h = (bh as f32 * 0.21).round() as i32;
    if pal.is_ink {
        canvas.fill_stroke_rounded_rect(
            lock_x,
            lock_y,
            lock_w,
            lock_h,
            1.5,
            1.2,
            pal.paper,
            pal.ink.with_alpha(180),
        );
    } else {
        for row in 0..lock_h {
            let t = row as f32 / lock_h.max(1) as f32;
            let a = ((1.0 - t) * 82.0 + 14.0).round() as u8;
            canvas.fill_rect_blend(
                lock_x + 1,
                lock_y + row,
                lock_w - 2,
                1,
                pal.groove_dark.with_alpha(a),
            );
        }
        canvas.fill_rect_blend(lock_x, lock_y, lock_w, 2, pal.groove_dark.with_alpha(175));
        canvas.fill_rect_blend(lock_x, lock_y, 2, lock_h, pal.groove_dark.with_alpha(145));
        canvas.fill_rect_blend(
            lock_x + lock_w - 2,
            lock_y,
            1,
            lock_h,
            pal.groove_dark.with_alpha(90),
        );
        canvas.fill_rect_blend(
            lock_x + lock_w - 1,
            lock_y,
            1,
            lock_h,
            pal.groove_light.with_alpha(145),
        );
        canvas.fill_rect_blend(
            lock_x,
            lock_y + lock_h,
            lock_w,
            1,
            pal.groove_light.with_alpha(130),
        );
    }
}

fn draw_details_nes(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    let ch_x = bx + (bw as f32 * 0.16).round() as i32;
    let ch_w = (bw as f32 * 0.21).round() as i32;
    let ch_y = by + (bh as f32 * 0.01).round() as i32;
    let ch_end = by + (bh as f32 * 0.98).round() as i32;
    let ch_h = (ch_end - ch_y).max(4);

    if !pal.is_ink {
        canvas.fill_rect_blend(ch_x, ch_y, ch_w, ch_h, pal.groove_dark.with_alpha(26));
    }
    draw_seam_v(canvas, ch_x, ch_y, ch_h, pal);
    draw_seam_v(canvas, ch_x + ch_w, ch_y, ch_h, pal);

    let gy0 = by + (bh as f32 * 0.025).round() as i32;
    let gy1 = by + (bh as f32 * 0.87).round() as i32;
    let count = if pal.is_ink { 16 } else { 26 };
    for i in 0..count {
        let gy = gy0 + (i * (gy1 - gy0)) / count;
        canvas.fill_rect_blend(ch_x + 2, gy, ch_w - 4, 1, pal.groove_dark);
        if !pal.is_ink {
            canvas.fill_rect_blend(
                ch_x + 2,
                gy + 1,
                ch_w - 4,
                1,
                pal.groove_light.with_alpha(135),
            );
        }
    }

    let indent_y = by + (bh as f32 * 0.015).round() as i32;
    let indent_end = by + (bh as f32 * 0.14).round() as i32;
    let indent_h = (indent_end - indent_y).max(4);
    if pal.is_ink {
        canvas.fill_rect_blend(ch_x + 2, indent_end, ch_w - 4, 1, pal.ink.with_alpha(180));
    } else {
        for row in 0..indent_h {
            let t = row as f32 / indent_h.max(1) as f32;
            let a = ((1.0 - t * 0.65) * 90.0).round() as u8;
            canvas.fill_rect_blend(
                ch_x + 1,
                indent_y + row,
                ch_w - 2,
                1,
                pal.groove_dark.with_alpha(a),
            );
        }
        canvas.fill_rect_blend(
            ch_x + 1,
            indent_y,
            3,
            indent_h,
            pal.groove_dark.with_alpha(75),
        );
        canvas.fill_rect_blend(
            ch_x + 1,
            indent_end,
            ch_w - 2,
            1,
            pal.groove_light.with_alpha(160),
        );
    }

    let pad_y = by + (bh as f32 * 0.885).round() as i32;
    let pad_h = (ch_end - pad_y).max(4);
    if pal.is_ink {
        canvas.fill_stroke_rounded_rect(
            ch_x + 2,
            pad_y,
            ch_w - 4,
            pad_h,
            1.5,
            1.2,
            pal.paper,
            pal.seam_dark,
        );
    } else {
        canvas.fill_stroke_rounded_rect(
            ch_x + 2,
            pad_y,
            ch_w - 4,
            pad_h,
            1.5,
            1.0,
            Color::rgba(0, 0, 0, 0),
            pal.groove_dark.with_alpha(135),
        );
        canvas.fill_rect_blend(
            ch_x + 3,
            pad_y + 1,
            ch_w - 6,
            1,
            pal.groove_light.with_alpha(120),
        );
    }

    let tri_cx = bx + (bw as f32 * 0.505).round() as i32;
    let tri_y = by + (bh as f32 * 0.745).round() as i32;
    let tri_half_w = (bw as f32 * 0.044).round() as i32;
    let tri_h = (bh as f32 * 0.064).round() as i32;
    draw_wide_down_triangle(canvas, tri_cx, tri_y, tri_half_w, tri_h, pal);
}

fn draw_details_n64(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    let seam_l = bx + (bw as f32 * 0.205).round() as i32;
    let seam_r = bx + (bw as f32 * 0.795).round() as i32;
    let seam_y = by + (bh as f32 * 0.055).round() as i32;
    let seam_h = (by + bh - 2 - seam_y).max(8);
    draw_seam_v(canvas, seam_l, seam_y, seam_h, pal);
    draw_seam_v(canvas, seam_r, seam_y, seam_h, pal);

    let sc_w = (bw as f32 * 0.068).round() as i32;
    let sc_top = by + (bh as f32 * 0.65).round() as i32;
    let sc_curve_h = (bh as f32 * 0.075).round().max(8.0) as i32;
    let sc_bot = by + bh - 2;

    for py in sc_top..sc_bot {
        let curve_t = if py < sc_top + sc_curve_h {
            let u = (py - sc_top) as f32 / sc_curve_h as f32;
            1.0 - (1.0 - u) * (1.0 - u)
        } else {
            1.0
        };
        let cur_w = (sc_w as f32 * curve_t).round().max(1.0) as i32;
        let lx = bx + cur_w;
        let rx = bx + bw - cur_w - 1;
        if pal.is_ink {
            canvas.fill_rect_blend(lx, py, 2, 1, pal.seam_dark);
            canvas.fill_rect_blend(rx - 1, py, 2, 1, pal.seam_dark);
        } else {
            canvas.fill_rect_blend(
                bx + 1,
                py,
                cur_w.saturating_sub(1),
                1,
                pal.groove_dark.with_alpha(28),
            );
            canvas.fill_rect_blend(lx - 1, py, 2, 1, pal.groove_dark.with_alpha(155));
            canvas.fill_rect_blend(lx + 1, py, 1, 1, pal.groove_light.with_alpha(135));

            canvas.fill_rect_blend(
                rx + 1,
                py,
                cur_w.saturating_sub(1),
                1,
                pal.groove_dark.with_alpha(28),
            );
            canvas.fill_rect_blend(rx, py, 2, 1, pal.groove_dark.with_alpha(155));
            canvas.fill_rect_blend(rx - 1, py, 1, 1, pal.groove_light.with_alpha(135));
        }
    }
}

fn draw_details_genesis(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    let shoulder_w = (bw as f32 * 0.160).round().max(12.0) as i32;
    let sheen_y = by + (bh as f32 * 0.05).round() as i32;
    let sheen_h = (bh as f32 * 0.90).round() as i32;

    if pal.is_ink {
        let line_x_l = bx + (bw as f32 * 0.095).round() as i32;
        let line_x_r = bx + bw - (bw as f32 * 0.095).round() as i32 - 1;
        canvas.fill_rect_blend(line_x_l, sheen_y + 4, 1, sheen_h - 8, pal.seam_dark);
        canvas.fill_rect_blend(line_x_r, sheen_y + 4, 1, sheen_h - 8, pal.seam_dark);
        return;
    }

    let y0 = by.max(0);
    let y1 = (by + bh).min(canvas.height);
    for py in y0..y1 {
        let fy = py as f32 + 0.5;
        let ny = ((fy - by as f32) / bh.max(1) as f32).clamp(0.0, 1.0);
        let left_outer = bx as f32;
        let right_outer = bx as f32 + bw as f32;
        let v_fade = (ny / 0.05).min(1.0).min(((1.0 - ny) / 0.07).min(1.0));

        for side in 0..2 {
            let is_left = side == 0;
            let x_start = if is_left {
                left_outer.floor() as i32
            } else {
                (right_outer - shoulder_w as f32).floor() as i32
            };
            let x_end = if is_left {
                (left_outer + shoulder_w as f32).ceil() as i32
            } else {
                right_outer.ceil() as i32
            };

            for px in x_start.max(0)..x_end.min(canvas.width) {
                let fx = px as f32 + 0.5;
                if shell_sdf(
                    MediaShape::Genesis,
                    fx - bx as f32,
                    fy - by as f32,
                    bw as f32,
                    bh as f32,
                ) > -0.7
                {
                    continue;
                }
                // u = 0.0 at outer curved silhouette rim, 1.0 at flat label edge.
                let u = if is_left {
                    ((fx - left_outer) / shoulder_w as f32).clamp(0.0, 1.0)
                } else {
                    ((right_outer - fx) / shoulder_w as f32).clamp(0.0, 1.0)
                };
                // Cylindrical turn angle: 0 rad at flat center, ~pi/2 curving backward at rim.
                let theta = (1.0 - u) * (std::f32::consts::FRAC_PI_2 * 0.94);
                let wrap_dark = (1.0 - theta.cos()).powf(1.25);
                let dark_strength = if is_left { 155.0 } else { 185.0 };
                let dark_a = (wrap_dark * dark_strength * v_fade).round() as u8;
                if dark_a > 0 {
                    canvas.blend_px(px, py, Color::rgba(6, 7, 10, dark_a));
                }

                // Glossy cylindrical specular reflection band catching studio light
                // where the curved shoulder turns away from the flat front face.
                let peak_angle = if is_left { 0.62 } else { 0.78 };
                let spec_width = if is_left { 0.34 } else { 0.28 };
                let diff = (theta - peak_angle) / spec_width;
                let spec = (-diff * diff).exp();
                let spec_strength = if is_left { 112.0 } else { 88.0 };
                let spec_a = (spec * spec_strength * v_fade).round() as u8;
                if spec_a > 0 {
                    canvas.blend_px(px, py, pal.groove_light.with_alpha(spec_a));
                }

                // Crisp rim bounce light just inside the outer edge so the curved
                // silhouette reads cleanly against dark backgrounds too.
                if (0.04..0.16).contains(&u) {
                    let rim = 1.0 - ((u - 0.10) / 0.06).abs();
                    let rim_a = (rim * 34.0 * v_fade).round() as u8;
                    if rim_a > 0 {
                        canvas.blend_px(px, py, pal.groove_light.with_alpha(rim_a));
                    }
                }
            }
        }
    }
}

fn draw_32x_seam_stroke(
    canvas: &mut PixelCanvas,
    x: f32,
    y: f32,
    pal: &SurfacePalette,
    light_dx: i32,
    light_dy: i32,
) {
    let px = x.round() as i32;
    let py = y.round() as i32;
    if pal.is_ink {
        canvas.fill_rect_blend(px, py, 1, 1, pal.seam_dark);
    } else {
        canvas.fill_rect_blend(px, py, 2, 2, pal.seam_dark.with_alpha(200));
        canvas.fill_rect_blend(
            px + light_dx,
            py + light_dy,
            1,
            1,
            pal.seam_light.with_alpha(150),
        );
    }
}

fn draw_32x_inner_cradle(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    const TOP_X_RATIO: f32 = 0.092;
    const BOT_X_RATIO: f32 = 0.118;
    const CORNER_START_Y: f32 = 0.66;
    const ARC_EDGE_Y: f32 = 0.785;
    const ARC_CENTER_Y: f32 = 0.825;

    let left_top_x = bx as f32 + bw as f32 * TOP_X_RATIO;
    let left_bot_x = bx as f32 + bw as f32 * BOT_X_RATIO;
    let right_top_x = (bx + bw) as f32 - bw as f32 * TOP_X_RATIO - 1.0;
    let right_bot_x = (bx + bw) as f32 - bw as f32 * BOT_X_RATIO - 1.0;
    let y_top = by as f32 + 2.0;
    let y_corner_start = by as f32 + bh as f32 * CORNER_START_Y;
    let y_arc_edge = by as f32 + bh as f32 * ARC_EDGE_Y;
    let y_arc_center = by as f32 + bh as f32 * ARC_CENTER_Y;
    let corner_end_x_inset = (bw as f32 * 0.065).max(16.0);

    // Left and right sides descending from the top edge
    let side_steps = ((y_corner_start - y_top).ceil() as i32).max(1);
    for i in 0..=side_steps {
        let t = i as f32 / side_steps as f32;
        let py = y_top + t * (y_corner_start - y_top);
        let lx = left_top_x + t * (left_bot_x - left_top_x);
        let rx = right_top_x + t * (right_bot_x - right_top_x);
        draw_32x_seam_stroke(canvas, lx, py, pal, 2, 0);
        draw_32x_seam_stroke(canvas, rx, py, pal, -1, 0);
    }

    // Smooth quadratic corners curving from the sides into the bottom arc
    let corner_steps = 48;
    let lc_p0 = (left_bot_x, y_corner_start);
    let lc_p1 = (left_bot_x + 2.0, y_arc_edge);
    let lc_p2 = (left_bot_x + corner_end_x_inset, y_arc_edge);

    let rc_p0 = (right_bot_x, y_corner_start);
    let rc_p1 = (right_bot_x - 2.0, y_arc_edge);
    let rc_p2 = (right_bot_x - corner_end_x_inset, y_arc_edge);

    for i in 0..=corner_steps {
        let t = i as f32 / corner_steps as f32;
        let inv = 1.0 - t;
        let lx = inv * inv * lc_p0.0 + 2.0 * inv * t * lc_p1.0 + t * t * lc_p2.0;
        let ly = inv * inv * lc_p0.1 + 2.0 * inv * t * lc_p1.1 + t * t * lc_p2.1;
        draw_32x_seam_stroke(canvas, lx, ly, pal, 1, 2);

        let rx = inv * inv * rc_p0.0 + 2.0 * inv * t * rc_p1.0 + t * t * rc_p2.0;
        let ry = inv * inv * rc_p0.1 + 2.0 * inv * t * rc_p1.1 + t * t * rc_p2.1;
        draw_32x_seam_stroke(canvas, rx, ry, pal, -1, 2);
    }

    // Continuous shallow convex bottom arc connecting both corners beneath the label
    let arc_x0 = lc_p2.0;
    let arc_x1 = rc_p2.0;
    let arc_steps = ((arc_x1 - arc_x0).ceil() as i32).max(1);
    let arc_drop = y_arc_center - y_arc_edge;
    for i in 0..=arc_steps {
        let t = i as f32 / arc_steps as f32;
        let px = arc_x0 + t * (arc_x1 - arc_x0);
        let arch = (t * std::f32::consts::PI).sin();
        let py = y_arc_edge + arch * arc_drop;
        draw_32x_seam_stroke(canvas, px, py, pal, 0, 2);
    }
}

fn draw_32x_outer_cheeks(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    const START_Y_RATIO: f32 = 0.095;
    const KNEE_Y_RATIO: f32 = 0.785;
    const END_Y_RATIO: f32 = 0.905;
    const MAX_INSET_RATIO: f32 = 0.075;

    let y_start = by as f32 + bh as f32 * START_Y_RATIO;
    let y_knee = by as f32 + bh as f32 * KNEE_Y_RATIO;
    let y_end = by as f32 + bh as f32 * END_Y_RATIO;
    let max_inset = bw as f32 * MAX_INSET_RATIO;

    // Upper-to-knee sweep originating from the outer edge and curving gently inward
    let upper_steps = ((y_knee - y_start).ceil() as i32).max(1);
    for i in 0..=upper_steps {
        let t = i as f32 / upper_steps as f32;
        let py = y_start + t * (y_knee - y_start);
        // Quick initial curve off the outer wall, then long gentle inward slope
        let inset = max_inset * (0.28 * (1.0 - (1.0 - t).powi(3)) + 0.72 * t);
        let lx = bx as f32 + inset;
        let rx = (bx + bw) as f32 - inset - 1.0;
        draw_32x_seam_stroke(canvas, lx, py, pal, 2, 0);
        draw_32x_seam_stroke(canvas, rx, py, pal, -1, 0);
    }

    // Lower return curve sweeping smoothly back out to the outer edge near the bottom
    let lower_steps = 44;
    let l0 = (bx as f32 + max_inset, y_knee);
    let l1 = (
        bx as f32 + max_inset * 0.85,
        y_knee + (y_end - y_knee) * 0.55,
    );
    let l2 = (bx as f32 + 1.0, y_end);

    let r0 = ((bx + bw) as f32 - max_inset - 1.0, y_knee);
    let r1 = (
        (bx + bw) as f32 - max_inset * 0.85 - 1.0,
        y_knee + (y_end - y_knee) * 0.55,
    );
    let r2 = ((bx + bw) as f32 - 2.0, y_end);

    for i in 0..=lower_steps {
        let t = i as f32 / lower_steps as f32;
        let inv = 1.0 - t;
        let lx = inv * inv * l0.0 + 2.0 * inv * t * l1.0 + t * t * l2.0;
        let ly = inv * inv * l0.1 + 2.0 * inv * t * l1.1 + t * t * l2.1;
        draw_32x_seam_stroke(canvas, lx, ly, pal, 0, 2);

        let rx = inv * inv * r0.0 + 2.0 * inv * t * r1.0 + t * t * r2.0;
        let ry = inv * inv * r0.1 + 2.0 * inv * t * r1.1 + t * t * r2.1;
        draw_32x_seam_stroke(canvas, rx, ry, pal, 0, 2);
    }
}

fn draw_details_32x(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    const NOTCH_COUNT: i32 = 6;
    const NOTCH_SPAN_START: f32 = 0.24;
    const NOTCH_SPAN_END: f32 = 0.76;
    const NOTCH_TOP_RATIO: f32 = 0.875;
    const NOTCH_BOT_RATIO: f32 = 0.95;

    let label_rect = default_label_bounds(MediaShape::Sega32X, bx, by, bw, bh);
    let bevel = label_rect.offset(0, 0, 2);
    if pal.is_ink {
        canvas.fill_stroke_label(&bevel, 1.0, Color::rgba(0, 0, 0, 0), pal.seam_dark);
    } else {
        canvas.fill_rounded_rect(
            bevel.x,
            bevel.y - 1,
            bevel.w,
            bevel.h + 1,
            bevel.top_radius,
            pal.groove_dark.with_alpha(155),
        );
        canvas.fill_rounded_rect(
            bevel.x,
            bevel.y + 1,
            bevel.w,
            bevel.h,
            bevel.top_radius,
            pal.groove_light.with_alpha(90),
        );
    }

    draw_32x_outer_cheeks(canvas, bx, by, bw, bh, pal);
    draw_32x_inner_cradle(canvas, bx, by, bw, bh, pal);

    let notch_y = by + (bh as f32 * NOTCH_TOP_RATIO).round() as i32;
    let notch_h = (bh as f32 * (NOTCH_BOT_RATIO - NOTCH_TOP_RATIO))
        .round()
        .max(10.0) as i32;
    let notch_w = (bw as f32 * 0.016).round().max(4.0) as i32;
    let span_x0 = bx + (bw as f32 * NOTCH_SPAN_START).round() as i32;
    let span_x1 = bx + (bw as f32 * NOTCH_SPAN_END).round() as i32;
    let span_w = (span_x1 - span_x0).max(NOTCH_COUNT * notch_w);

    for i in 0..NOTCH_COUNT {
        let nx = span_x0 + (i * span_w) / (NOTCH_COUNT - 1) - notch_w / 2;
        if pal.is_ink {
            canvas.fill_stroke_rounded_rect(
                nx,
                notch_y,
                notch_w,
                notch_h,
                1.5,
                1.0,
                pal.paper,
                pal.ink.with_alpha(170),
            );
        } else {
            canvas.fill_rounded_rect(nx, notch_y - 1, notch_w, notch_h + 1, 1.5, pal.groove_dark);
            canvas.fill_rounded_rect(nx, notch_y + 1, notch_w, notch_h, 1.5, pal.groove_light);
            canvas.fill_rounded_rect(nx, notch_y, notch_w, notch_h, 1.5, pal.recess_fill);
        }
    }
}

const SMS_RIB_Y_RATIOS: [f32; 3] = [0.320, 0.350, 0.380];

fn draw_details_sms(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    for ratio in SMS_RIB_Y_RATIOS {
        let ry = by + (bh as f32 * ratio).round() as i32;
        if pal.is_ink {
            canvas.fill_rect_blend(bx + 2, ry, bw - 4, 1, pal.ink.with_alpha(175));
        } else {
            canvas.fill_rect_blend(bx + 1, ry - 1, bw - 2, 2, pal.groove_dark);
            canvas.fill_rect_blend(bx + 1, ry + 1, bw - 2, 1, pal.groove_light.with_alpha(120));
        }
    }
}

fn draw_details_gg(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    let ridge_w = (bw as f32 * 0.080).round().max(10.0);
    let cowl_x = bx as f32 + ridge_w;
    let cowl_y = by as f32 + bh as f32 * 0.088;
    let cowl_w = bw as f32 - ridge_w * 2.0;
    let cowl_bot = by as f32 + bh as f32 * 0.395;
    let cowl_r = (bw as f32 * 0.145).round().max(16.0);
    let wall_w = (bw as f32 * 0.032).round().max(4.5);
    let cap_r = (ridge_w * 0.24).clamp(3.0, 4.5);

    let x0 = bx.max(0);
    let x1 = (bx + bw).min(canvas.width);
    let y0 = (by + 2).max(0);
    let y1 = ((cowl_bot + wall_w + 4.0).ceil() as i32).min(canvas.height);

    for py in y0..y1 {
        let fy = py as f32 + 0.5;
        for px in x0..x1 {
            let fx = px as f32 + 0.5;
            if shell_sdf(
                MediaShape::GameGear,
                fx - bx as f32,
                fy - by as f32,
                bw as f32,
                bh as f32,
            ) > -0.8
            {
                continue;
            }
            let d_arch = rounded_rect_4_sdf(
                fx,
                fy,
                cowl_x,
                cowl_y,
                cowl_w,
                bh as f32 * 0.70,
                cowl_r,
                cowl_r,
                4.0,
                4.0,
            );
            let d_top_band = rounded_rect_sdf(
                fx,
                fy,
                bx as f32 - 4.0,
                by as f32 - 4.0,
                bw as f32 + 8.0,
                cowl_y - by as f32 + cowl_r + 4.0,
                0.0,
            );
            let d_left_arm = rounded_rect_4_sdf(
                fx,
                fy,
                bx as f32,
                by as f32,
                ridge_w,
                cowl_bot - by as f32,
                5.5,
                0.0,
                cap_r,
                cap_r,
            );
            let d_right_arm = rounded_rect_4_sdf(
                fx,
                fy,
                bx as f32 + bw as f32 - ridge_w,
                by as f32,
                ridge_w,
                cowl_bot - by as f32,
                0.0,
                5.5,
                cap_r,
                cap_r,
            );
            let d_hood = d_top_band.max(-d_arch).min(d_left_arm).min(d_right_arm);

            if pal.is_ink {
                let ring = (1.15 - d_hood.abs()).clamp(0.0, 1.0);
                if ring > 0.0
                    && fy > by as f32 + 4.0
                    && fx > bx as f32 + 2.5
                    && fx < bx as f32 + bw as f32 - 2.5
                {
                    let a = ((pal.ink.a as f32) * ring * 0.85).round() as u8;
                    canvas.blend_px(px, py, pal.ink.with_alpha(a));
                }
            } else if d_hood <= 0.0 {
                let hi = (1.0 - (-d_hood / 6.0).min(1.0)) * 34.0 + 18.0;
                canvas.blend_px(px, py, pal.groove_light.with_alpha(hi.round() as u8));
                let rim = (1.0 - (d_hood + 0.8).abs()).clamp(0.0, 1.0);
                if rim > 0.0
                    && fy > by as f32 + 4.0
                    && fx > bx as f32 + 2.5
                    && fx < bx as f32 + bw as f32 - 2.5
                {
                    canvas.blend_px(
                        px,
                        py,
                        pal.groove_light.with_alpha((rim * 115.0).round() as u8),
                    );
                }
            } else if d_hood < wall_w + 1.5 {
                let t = (d_hood / (wall_w + 1.5)).clamp(0.0, 1.0);
                let shadow_a = ((1.0 - t) * 155.0).round() as u8;
                canvas.blend_px(px, py, pal.groove_dark.with_alpha(shadow_a));
            } else if d_arch < 0.0 && fy < by as f32 + bh as f32 * 0.185 {
                canvas.blend_px(px, py, pal.groove_dark.with_alpha(50));
            }
        }
    }

    let rib_w = (bw as f32 * 0.44).round() as i32;
    let rib_x = bx + (bw - rib_w) / 2;
    let rib_y = by + (bh as f32 * 0.108).round() as i32;
    let rib_pitch = (bh as f32 * 0.020).round().max(4.0) as i32;
    draw_grip_ribs(canvas, rib_x, rib_y, rib_w, 3, rib_pitch, pal);

    let pill_w = (bw as f32 * 0.39).round() as i32;
    let pill_h = (bh as f32 * 0.092).round().max(14.0) as i32;
    let pill_x = bx + (bw - pill_w) / 2;
    let pill_y = by + (bh as f32 * 0.850).round() as i32;
    draw_recessed_pill(
        canvas,
        pill_x,
        pill_y,
        pill_w,
        pill_h,
        pill_h as f32 * 0.5,
        pal,
    );
}

fn draw_details_hucard(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    let chip_x = bx + (bw as f32 * 0.038).round() as i32;
    let chip_y = by + (bh as f32 * 0.020).round() as i32;
    let chip_w = (bw as f32 * 0.924).round() as i32;
    let chip_h = (bh as f32 * 0.375).round() as i32;
    let pin_y = chip_y + (bh as f32 * 0.006).round().max(1.0) as i32;
    let pin_h = (bh as f32 * 0.052).round().max(8.0) as i32;

    if pal.is_ink {
        canvas.fill_stroke_rounded_rect_tb(
            chip_x, chip_y, chip_w, chip_h, 1.5, 8.5, 1.5, pal.paper, pal.ink,
        );
        canvas.fill_rect_blend(chip_x + 2, pin_y + pin_h + 1, chip_w - 4, 1, pal.seam_dark);
    } else {
        canvas.fill_rounded_rect_tb(chip_x, chip_y, chip_w, chip_h, 1.5, 8.5, pal.ic_chip);
        let sheen_h = (chip_h / 3).max(8);
        for row in 0..sheen_h {
            let t = row as f32 / sheen_h as f32;
            let a = ((1.0 - t) * 18.0).round() as u8;
            canvas.fill_rect_blend(
                chip_x + 3,
                pin_y + pin_h + 2 + row,
                chip_w - 6,
                1,
                Color::rgba(255, 255, 255, a),
            );
        }
    }

    let pin_pad = (chip_w as f32 * 0.035).round().max(4.0) as i32;
    let span_w = (chip_w - pin_pad * 2).max(HUCARD_PIN_COUNT * 2);
    let step = span_w as f32 / HUCARD_PIN_COUNT as f32;
    let pin_w = (step * 0.56).floor().max(1.0) as i32;
    let pin_x0 = chip_x + pin_pad;
    for i in 0..HUCARD_PIN_COUNT {
        let px = pin_x0 + (i as f32 * step).round() as i32;
        if pal.is_ink {
            canvas.fill_rect_blend(px, pin_y + 1, pin_w, pin_h - 1, pal.gold_pin);
        } else {
            canvas.fill_rect_blend(px, pin_y, pin_w, pin_h, pal.gold_pin);
            canvas.fill_rect_blend(px, pin_y, pin_w, 2, Color::rgba(255, 236, 168, 120));
        }
    }

    let grip_w = (bw as f32 * 0.28).round() as i32;
    let grip_x = bx + (bw - grip_w) / 2;
    let grip_y = by + (bh as f32 * 0.935).round() as i32;
    let grip_h = (bh as f32 * 0.036).round().max(5.0) as i32;
    if pal.is_ink {
        canvas.fill_rect_blend(grip_x, grip_y + grip_h, grip_w, 1, pal.seam_dark);
        canvas.fill_rect_blend(grip_x + grip_w / 4, grip_y, grip_w / 2, 1, pal.seam_dark);
    } else {
        for row in 0..grip_h {
            let t = row as f32 / grip_h.max(1) as f32;
            let cur_w = ((grip_w as f32) * (0.45 + 0.55 * t)).round() as i32;
            let cx = bx + (bw - cur_w) / 2;
            let col = if row == 0 {
                pal.groove_light.with_alpha(130)
            } else {
                pal.groove_dark.with_alpha(45)
            };
            canvas.fill_rect_blend(cx, grip_y + row, cur_w, 1, col);
        }
    }
}

fn draw_details_ngp(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    let lip_h = (bh as f32 * 0.132).round() as i32;
    let rib_x = bx + (bw as f32 * 0.085).round() as i32;
    let rib_w = (bw as f32 * 0.83).round() as i32;
    let rib_y = by + (bh as f32 * 0.055).round() as i32;
    let rib_h = (bh as f32 * 0.145).round() as i32;

    if !pal.is_ink {
        // Cylindrical Z-axis shading across the raised rounded top bar.
        for row in 1..lip_h {
            let u = row as f32 / lip_h.max(1) as f32;
            let theta = (u - 0.5) * std::f32::consts::PI;
            let cyl = (theta + 0.35).cos();
            if cyl > 0.0 {
                let spec = cyl.powf(1.8);
                let a = (spec * 115.0).round() as u8;
                canvas.fill_rect_blend(bx + 2, by + row, bw - 4, 1, pal.groove_light.with_alpha(a));
            } else {
                let a = ((-cyl) * 145.0).round() as u8;
                canvas.fill_rect_blend(bx + 2, by + row, bw - 4, 1, pal.groove_dark.with_alpha(a));
            }
        }
        // Soft underside cast shadow directly beneath the raised top ridge.
        let drop_h = (bh as f32 * 0.036).round().max(6.0) as i32;
        for row in 0..drop_h {
            let t = row as f32 / drop_h.max(1) as f32;
            let a = ((1.0 - t) * 165.0).round() as u8;
            canvas.fill_rect_blend(
                bx + 3,
                by + lip_h + row,
                bw - 6,
                1,
                pal.groove_dark.with_alpha(a),
            );
        }
        // Subtle darker recessed trough behind the lower grip ribs.
        let trough_y = by + lip_h;
        let trough_h = (rib_y + rib_h - trough_y).max(4);
        canvas.fill_rect_blend(
            rib_x,
            trough_y,
            rib_w,
            trough_h,
            pal.groove_dark.with_alpha(70),
        );
    } else {
        canvas.fill_rect_blend(bx + 2, by + lip_h, bw - 4, 1, pal.ink.with_alpha(180));
        canvas.fill_rect_blend(bx + 4, by + (lip_h / 3).max(3), bw - 8, 1, pal.seam_dark);
    }

    let rib_count = 6;
    let rib_pitch = (rib_h / rib_count).max(4);
    draw_grip_ribs(canvas, rib_x, rib_y, rib_w, rib_count, rib_pitch, pal);

    let inset = (bw as f32 * 0.014).round().max(2.0) as i32;
    let seam_y = by + (bh as f32 * 0.790).round() as i32;
    draw_seam_h(canvas, bx + inset + 1, seam_y, bw - inset * 2 - 2, pal);

    let badge_y = by + (bh as f32 * 0.832).round() as i32;
    let badge_h = (bh as f32 * 0.118).round().max(16.0) as i32;
    let badge_w = (bw as f32 * 0.295).round() as i32;
    let left_x = bx + (bw as f32 * 0.088).round() as i32;
    let right_x = bx + bw - (bw as f32 * 0.088).round() as i32 - badge_w;
    draw_recessed_pill(canvas, left_x, badge_y, badge_w, badge_h, 2.0, pal);
    draw_recessed_pill(canvas, right_x, badge_y, badge_w, badge_h, 2.0, pal);

    let tri_half_w = (bw as f32 * 0.072).round() as i32;
    let tri_h = (bh as f32 * 0.112).round() as i32;
    draw_wide_down_triangle(canvas, bx + bw / 2, badge_y, tri_half_w, tri_h, pal);
}

fn draw_details_wonderswan(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    let pill_w = (bw as f32 * 0.44).round() as i32;
    let pill_h = (bh as f32 * 0.088).round().max(11.0) as i32;
    let pill_x = bx + (bw - pill_w) / 2;
    let pill_y = by + (bh as f32 * 0.032).round() as i32;
    draw_recessed_pill(
        canvas,
        pill_x,
        pill_y,
        pill_w,
        pill_h,
        pill_h as f32 * 0.5,
        pal,
    );

    let shelf_y = by + (bh as f32 * 0.742).round() as i32;
    let pcb_x = bx + (bw as f32 * 0.038).round() as i32;
    let pcb_w = (bw as f32 * 0.924).round() as i32;
    let pcb_y = shelf_y + (bh as f32 * 0.026).round().max(3.0) as i32;
    let pcb_h = (by + bh - 4 - pcb_y).max(16);
    let silk_h = (pcb_h as f32 * 0.28).round().max(4.0) as i32;
    let pin_y = pcb_y + silk_h;
    let pin_h = (pcb_h - silk_h - 1).max(8);

    if pal.is_ink {
        canvas.fill_rect_blend(bx + 2, shelf_y, bw - 4, 2, pal.ink);
        canvas.fill_stroke_rounded_rect(pcb_x, pcb_y, pcb_w, pcb_h, 1.5, 1.2, pal.paper, pal.ink);
        canvas.fill_rect_blend(pcb_x + 1, pin_y, pcb_w - 2, 1, pal.seam_dark);
    } else {
        canvas.fill_rect_blend(bx + 2, shelf_y, bw - 4, 3, pal.groove_dark.with_alpha(200));
        canvas.fill_rect_blend(
            bx + 2,
            shelf_y - 1,
            bw - 4,
            1,
            pal.groove_light.with_alpha(95),
        );
        canvas.fill_rounded_rect(
            pcb_x - 1,
            pcb_y - 1,
            pcb_w + 2,
            pcb_h + 2,
            2.0,
            Color::rgb(26, 28, 32),
        );
        canvas.fill_rounded_rect(pcb_x, pcb_y, pcb_w, pcb_h, 1.5, Color::rgb(50, 92, 76));
        canvas.fill_rect_blend(pcb_x, pcb_y, pcb_w, silk_h, Color::rgb(174, 192, 194));
        canvas.fill_rect_blend(pcb_x, pcb_y, pcb_w, 2, Color::rgba(18, 22, 26, 120));
        for ratio in [0.14_f32, 0.17, 0.56, 0.59, 0.72, 0.75, 0.86] {
            let vx = pcb_x + (pcb_w as f32 * ratio).round() as i32;
            canvas.fill_rect_blend(vx, pcb_y + silk_h / 2, 2, 2, Color::rgb(46, 54, 58));
        }
    }

    const WS_PIN_COUNT: i32 = 34;
    let pin_pad = (pcb_w as f32 * 0.022).round().max(3.0) as i32;
    let span_w = (pcb_w - pin_pad * 2).max(WS_PIN_COUNT * 2);
    let step = span_w as f32 / WS_PIN_COUNT as f32;
    let pin_w = (step * 0.58).floor().max(1.0) as i32;
    let pin_x0 = pcb_x + pin_pad;
    for i in 0..WS_PIN_COUNT {
        let px = pin_x0 + (i as f32 * step).round() as i32;
        let is_short_half = i >= WS_PIN_COUNT / 2;
        let top_off = if is_short_half { 2 } else { 0 };
        if pal.is_ink {
            canvas.fill_rect_blend(
                px,
                pin_y + top_off + 1,
                pin_w,
                (pin_h - top_off - 1).max(4),
                pal.gold_pin,
            );
        } else {
            canvas.fill_rect_blend(
                px,
                pin_y + top_off,
                pin_w,
                (pin_h - top_off).max(4),
                pal.gold_pin,
            );
            canvas.fill_rect_blend(
                px,
                pin_y + top_off,
                pin_w,
                2,
                Color::rgba(255, 240, 176, 115),
            );
        }
    }
}

fn draw_details_atari(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    let lip = (bw as f32 * 0.026).round().max(3.0) as i32;
    if pal.is_ink {
        canvas.fill_rect_blend(bx + lip, by + 3, 1, bh - 6, pal.seam_dark);
        canvas.fill_rect_blend(bx + bw - lip - 1, by + 3, 1, bh - 6, pal.seam_dark);
    } else {
        canvas.fill_rect_blend(bx + lip, by + 2, 1, bh - 4, pal.groove_light.with_alpha(55));
        canvas.fill_rect_blend(
            bx + bw - lip - 1,
            by + 2,
            1,
            bh - 4,
            pal.groove_dark.with_alpha(120),
        );
    }
}

fn draw_details_vb(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    const RAIL_INSET_RATIO: f32 = 0.088;
    const TOP_LIP_RATIO: f32 = 0.048;
    const ARROW_Y_RATIO: f32 = 0.755;

    let body_bottom_y = by + (bh as f32 * VB_BODY_BOTTOM_RATIO).round() as i32;
    let body_h = (body_bottom_y - by).max(16);
    let rail_offset = (bw as f32 * RAIL_INSET_RATIO).round().max(14.0) as i32;
    let seam_top = by + 4;
    let seam_h = (body_h - 6).max(12);
    let left_seam_x = bx + rail_offset;
    let right_seam_x = bx + bw - rail_offset - 2;

    if !pal.is_ink {
        canvas.fill_rounded_rect(
            bx + 2,
            by + 6,
            (rail_offset - 3).max(4),
            (body_h - 8).max(8),
            2.0,
            pal.groove_light.with_alpha(34),
        );
        canvas.fill_rounded_rect(
            right_seam_x + 2,
            by + 6,
            (rail_offset - 3).max(4),
            (body_h - 8).max(8),
            2.0,
            pal.groove_light.with_alpha(28),
        );
    }

    draw_seam_v(canvas, left_seam_x, seam_top, seam_h, pal);
    draw_seam_v(canvas, right_seam_x, seam_top, seam_h, pal);

    let top_lip_y = by + (bh as f32 * TOP_LIP_RATIO).round().max(7.0) as i32;
    let lip_color = if pal.is_ink {
        pal.seam_dark.with_alpha(120)
    } else {
        pal.groove_light.with_alpha(85)
    };
    canvas.fill_rect_blend(
        left_seam_x + 2,
        top_lip_y,
        (right_seam_x - left_seam_x - 2).max(4),
        1,
        lip_color,
    );

    let label_rect = default_label_bounds(MediaShape::VirtualBoy, bx, by, bw, bh);
    if pal.is_ink {
        let outer = label_rect.offset(0, 0, 2);
        canvas.fill_stroke_label(&outer, 1.0, Color::rgba(0, 0, 0, 0), pal.seam_dark);
    } else {
        let bevel = label_rect.offset(0, 0, 2);
        canvas.fill_rounded_rect(
            bevel.x,
            bevel.y - 1,
            bevel.w,
            bevel.h + 1,
            bevel.top_radius,
            pal.groove_dark.with_alpha(135),
        );
        canvas.fill_rounded_rect(
            bevel.x,
            bevel.y + 1,
            bevel.w,
            bevel.h,
            bevel.top_radius,
            pal.groove_light.with_alpha(110),
        );
    }

    let arrow_y = by + (bh as f32 * ARROW_Y_RATIO).round() as i32;
    draw_down_triangle(canvas, bx + bw / 2, arrow_y, 6, pal);

    // Slightly narrower matte-black bottom dust-cover section
    let cap_inset = (bw as f32 * VB_CAP_INSET_RATIO).round() as i32;
    let cap_x = bx + cap_inset;
    let cap_w = (bw - cap_inset * 2).max(16);
    let cap_h = (by + bh - body_bottom_y).max(12);
    if pal.is_ink {
        canvas.fill_rounded_rect(
            cap_x + 1,
            body_bottom_y,
            (cap_w - 2).max(8),
            (cap_h - 1).max(6),
            2.5,
            pal.seam_dark.with_alpha(230),
        );
        canvas.fill_rect_blend(cap_x, body_bottom_y, cap_w, 1, pal.seam_dark);
    } else {
        canvas.fill_rounded_rect(
            cap_x,
            body_bottom_y,
            cap_w,
            cap_h,
            VB_CAP_CORNER_RADIUS,
            Color::rgb(32, 34, 39),
        );
        // Subtle bevel at the gray-to-black step and along the bottom edge
        canvas.fill_rect_blend(
            cap_x + 2,
            body_bottom_y,
            (cap_w - 4).max(4),
            2,
            Color::rgba(14, 15, 18, 190),
        );
        canvas.fill_rect_blend(
            cap_x + 4,
            body_bottom_y + 2,
            (cap_w - 8).max(4),
            1,
            Color::rgba(74, 78, 88, 95),
        );
        canvas.fill_rect_blend(
            cap_x + 4,
            by + bh - 3,
            (cap_w - 8).max(4),
            1,
            Color::rgba(64, 68, 76, 85),
        );
        // Subtle embossed center grip strip where the Virtual Boy logo sits
        let emboss_w = (cap_w as f32 * 0.42).round() as i32;
        let emboss_h = (cap_h as f32 * 0.42).round().max(8.0) as i32;
        let emboss_x = cap_x + (cap_w - emboss_w) / 2;
        let emboss_y = body_bottom_y + (cap_h - emboss_h) / 2;
        canvas.fill_rounded_rect(
            emboss_x,
            emboss_y,
            emboss_w,
            emboss_h,
            2.0,
            Color::rgba(22, 24, 28, 130),
        );
        canvas.fill_rect_blend(
            emboss_x + 2,
            emboss_y + emboss_h - 1,
            (emboss_w - 4).max(4),
            1,
            Color::rgba(70, 74, 84, 70),
        );
    }
}

fn draw_details_msx(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    const SHOULDER_Y_RATIO: f32 = 0.12;
    const GRIP_TOP_RATIO: f32 = 0.14;
    const GRIP_BOT_RATIO: f32 = 0.82;
    const GRIP_PITCH: i32 = 4;
    const DIMPLE_CX_RATIO: f32 = 0.072;
    const DIMPLE_CY_RATIO: f32 = 0.72;
    const DIMPLE_RADIUS: f32 = 7.5;
    const TRIANGLE_Y_RATIO: f32 = 0.845;
    const TRIANGLE_H_RATIO: f32 = 0.08;
    const TRIANGLE_HALF_W_RATIO: f32 = 0.19;

    let label_rect = default_label_bounds(MediaShape::MsxCart, bx, by, bw, bh);
    let left_rib_x = bx + 4;
    let left_rib_w = (label_rect.x - 4 - left_rib_x).max(0);
    let right_rib_x = label_rect.x + label_rect.w + 4;
    let right_rib_w = (bx + bw - 4 - right_rib_x).max(0);

    let shoulder_y = by + (bh as f32 * SHOULDER_Y_RATIO).round() as i32;
    draw_seam_h(canvas, left_rib_x, shoulder_y, left_rib_w, pal);
    draw_seam_h(canvas, right_rib_x, shoulder_y, right_rib_w, pal);

    let dimple_cx = bx as f32 + bw as f32 * DIMPLE_CX_RATIO;
    let dimple_cy = by as f32 + bh as f32 * DIMPLE_CY_RATIO;
    let dimple_y_min = dimple_cy - DIMPLE_RADIUS - 2.0;
    let dimple_y_max = dimple_cy + DIMPLE_RADIUS + 2.0;

    let grip_y0 = by + (bh as f32 * GRIP_TOP_RATIO).round() as i32;
    let grip_y1 = by + (bh as f32 * GRIP_BOT_RATIO).round() as i32;
    for gy in (grip_y0..grip_y1).step_by(GRIP_PITCH as usize) {
        if right_rib_w > 0 {
            if pal.is_ink {
                canvas.fill_rect_blend(right_rib_x, gy, right_rib_w, 1, pal.groove_dark);
            } else {
                canvas.fill_rect_blend(right_rib_x, gy, right_rib_w, 1, pal.groove_dark);
                canvas.fill_rect_blend(right_rib_x, gy + 1, right_rib_w, 1, pal.groove_light);
            }
        }
        let fy = gy as f32;
        if left_rib_w > 0 && !(dimple_y_min..=dimple_y_max).contains(&fy) {
            if pal.is_ink {
                canvas.fill_rect_blend(left_rib_x, gy, left_rib_w, 1, pal.groove_dark);
            } else {
                canvas.fill_rect_blend(left_rib_x, gy, left_rib_w, 1, pal.groove_dark);
                canvas.fill_rect_blend(left_rib_x, gy + 1, left_rib_w, 1, pal.groove_light);
            }
        }
    }

    if pal.is_ink {
        canvas.fill_circle(dimple_cx, dimple_cy, DIMPLE_RADIUS, pal.paper);
        canvas.stroke_circle(dimple_cx, dimple_cy, DIMPLE_RADIUS, 1.3, pal.ink);
    } else {
        canvas.fill_circle(
            dimple_cx + 0.8,
            dimple_cy + 0.8,
            DIMPLE_RADIUS + 0.4,
            pal.groove_light.with_alpha(115),
        );
        canvas.fill_circle(
            dimple_cx - 0.5,
            dimple_cy - 0.5,
            DIMPLE_RADIUS + 0.3,
            pal.groove_dark.with_alpha(180),
        );
        canvas.fill_circle(dimple_cx, dimple_cy, DIMPLE_RADIUS - 1.0, pal.recess_fill);
    }

    draw_seam_v(
        canvas,
        label_rect.x - 1,
        label_rect.y + 1,
        label_rect.h,
        pal,
    );
    draw_seam_v(
        canvas,
        label_rect.x + label_rect.w,
        label_rect.y + 1,
        label_rect.h,
        pal,
    );
    draw_seam_h(
        canvas,
        label_rect.x,
        label_rect.y + label_rect.h,
        label_rect.w,
        pal,
    );

    let tri_cx = bx + bw / 2;
    let tri_y = by + (bh as f32 * TRIANGLE_Y_RATIO).round() as i32;
    let tri_half_w = (bw as f32 * TRIANGLE_HALF_W_RATIO).round() as i32;
    let tri_h = (bh as f32 * TRIANGLE_H_RATIO).round().max(10.0) as i32;
    if pal.is_ink {
        draw_wide_down_triangle_outline(canvas, tri_cx, tri_y, tri_half_w, tri_h, pal.ink);
    } else {
        draw_wide_down_triangle(canvas, tri_cx, tri_y, tri_half_w, tri_h, pal);
    }
}

fn draw_wide_down_triangle_outline(
    canvas: &mut PixelCanvas,
    cx: i32,
    y: i32,
    half_w: i32,
    height: i32,
    col: Color,
) {
    let h = height.max(3);
    canvas.fill_rect_blend(cx - half_w, y, half_w * 2 + 1, 1, col);
    for row in 1..h {
        let t = row as f32 / (h - 1) as f32;
        let span = ((1.0 - t) * half_w as f32).round() as i32;
        if span <= 0 {
            canvas.blend_px(cx, y + row, col);
        } else {
            canvas.fill_rect_blend(cx - span, y + row, 2, 1, col);
            canvas.fill_rect_blend(cx + span - 1, y + row, 2, 1, col);
        }
    }
}

fn draw_details_ds(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    let inset_x = (bw as f32 * 0.060).round() as i32;
    let inset_top = (bh as f32 * 0.042).round() as i32;
    let inset_bot = (bh as f32 * 0.082).round() as i32;
    let frame = LabelBounds::uniform(
        bx + inset_x,
        by + inset_top,
        bw - inset_x * 2,
        bh - inset_top - inset_bot,
        8.5,
    )
    .with_bl_chamfer((bw as f32 * 0.095).round());
    let frame_col = if pal.is_ink {
        pal.seam_dark
    } else {
        pal.groove_dark.with_alpha(125)
    };
    canvas.fill_stroke_label(&frame, 1.1, Color::rgba(0, 0, 0, 0), frame_col);

    let tri_half_w = (bw as f32 * 0.085).round() as i32;
    let tri_h = (bh as f32 * 0.062).round() as i32;
    draw_wide_down_triangle(
        canvas,
        bx + bw / 2,
        by + (bh as f32 * 0.912).round() as i32,
        tri_half_w,
        tri_h,
        pal,
    );
}

fn draw_jewel_acrylic_chrome(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    spine_w: i32,
    pal: &SurfacePalette,
) {
    let divider_x = bx + spine_w + 3;
    if pal.is_ink {
        canvas.fill_rect_blend(divider_x, by + 2, 2, bh - 4, pal.ink);
        canvas.fill_rect_blend(bx + bw - 6, by + 2, 1, bh - 4, pal.seam_dark);
    } else {
        canvas.fill_rect_blend(
            divider_x,
            by + 2,
            2,
            bh - 4,
            Color::rgba(255, 255, 255, 165),
        );
        canvas.fill_rect_blend(
            divider_x + 2,
            by + 2,
            1,
            bh - 4,
            Color::rgba(110, 120, 134, 150),
        );
        canvas.fill_rect_blend(
            bx + bw - 6,
            by + 3,
            2,
            bh - 6,
            Color::rgba(255, 255, 255, 120),
        );
        canvas.fill_rect_blend(
            bx + bw - 3,
            by + 3,
            1,
            bh - 6,
            Color::rgba(120, 130, 144, 145),
        );
    }
}

fn draw_details_jewel(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    let spine_w = (bw as f32 * 0.095).round() as i32;
    let spine_x = bx + 4;
    let spine_y = by + 5;
    let spine_h = bh - 10;
    let inner_w = (spine_w - 3).max(10);
    let bead_count = 18;
    let pitch = spine_h as f32 / bead_count as f32;
    let bead_h = (pitch - 1.5).floor().max(4.0) as i32;

    if pal.is_ink {
        canvas.fill_stroke_rounded_rect(
            spine_x, spine_y, inner_w, spine_h, 1.5, 1.1, pal.paper, pal.ink,
        );
        for i in 0..bead_count {
            let gy = spine_y + (i as f32 * pitch).round() as i32 + 1;
            canvas.fill_stroke_rounded_rect(
                spine_x + 2,
                gy,
                inner_w - 4,
                (bead_h - 1).max(3),
                (bead_h as f32 * 0.45).min(4.0),
                1.0,
                pal.paper,
                pal.ink.with_alpha(155),
            );
        }
    } else {
        canvas.fill_rounded_rect(
            spine_x,
            spine_y,
            inner_w,
            spine_h,
            1.5,
            Color::rgb(24, 26, 30),
        );
        for i in 0..bead_count {
            let gy = spine_y + (i as f32 * pitch).round() as i32 + 1;
            let bh_i = bead_h.min((spine_y + spine_h - 1 - gy).max(1));
            let r = (bh_i as f32 * 0.46).min(4.5);
            canvas.fill_rounded_rect(
                spine_x + 1,
                gy,
                inner_w - 2,
                bh_i,
                r,
                Color::rgb(52, 56, 64),
            );
            let hi_h = (bh_i / 2).max(2);
            canvas.fill_rounded_rect(
                spine_x + 3,
                gy + 1,
                (inner_w - 6).max(4),
                hi_h,
                r * 0.6,
                Color::rgba(132, 138, 152, 145),
            );
            canvas.fill_rect_blend(
                spine_x + 2,
                gy + bh_i - 1,
                inner_w - 4,
                1,
                Color::rgba(10, 12, 16, 170),
            );
        }
    }

    draw_jewel_acrylic_chrome(canvas, bx, by, bw, bh, spine_w, pal);
}

const SEGACD_STRIPE_DARK: Color = Color::rgb(24, 58, 138);
const SEGACD_STRIPE_LIGHT: Color = Color::rgb(62, 122, 212);
const SEGACD_BAND_PERIOD: f32 = 88.0;
const SEGACD_LIGHT_BAND_RATIO: f32 = 0.42;

#[allow(clippy::too_many_arguments)]
pub fn draw_segacd_barber_spine(
    canvas: &mut PixelCanvas,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    is_ink: bool,
    paper: Color,
    ink: Color,
) {
    if w <= 2 || h <= 2 {
        return;
    }
    let x0 = x.max(0);
    let y0 = y.max(0);
    let x1 = (x + w).min(canvas.width);
    let y1 = (y + h).min(canvas.height);

    for py in y0..y1 {
        for px in x0..x1 {
            // Broad, slow-sweeping diagonal blue ribbon (~2.5 bands over the spine height)
            let diag = (px - x) as f32 * 1.45 + (py - y) as f32;
            let phase = (diag / SEGACD_BAND_PERIOD).rem_euclid(1.0);
            let col = if is_ink {
                if phase < 0.08 {
                    ink.with_alpha(175)
                } else {
                    paper
                }
            } else {
                // Smoothly blend transitions so the wide blue bands read like printed foil/ink
                let band_t = if phase < 0.05 {
                    phase / 0.05
                } else if phase < SEGACD_LIGHT_BAND_RATIO {
                    1.0
                } else if phase < SEGACD_LIGHT_BAND_RATIO + 0.05 {
                    1.0 - (phase - SEGACD_LIGHT_BAND_RATIO) / 0.05
                } else {
                    0.0
                };
                SEGACD_STRIPE_DARK.lerp(SEGACD_STRIPE_LIGHT, band_t)
            };
            canvas.blend_px(px, py, col);
        }
    }

    if is_ink {
        canvas.fill_stroke_rounded_rect(x, y, w, h, 1.5, 1.1, Color::rgba(0, 0, 0, 0), ink);
    } else {
        let sheen_w = (w / 4).max(2);
        canvas.fill_rect_blend(x + 2, y + 1, sheen_w, h - 2, Color::rgba(255, 255, 255, 44));
        canvas.fill_rect_blend(x, y, 1, h, Color::rgb(148, 184, 236));
        canvas.fill_rect_blend(x + w - 1, y, 1, h, Color::rgb(20, 48, 108));
        canvas.fill_rect_blend(x, y, w, 1, Color::rgb(132, 172, 228));
        canvas.fill_rect_blend(x, y + h - 1, w, 1, Color::rgb(18, 42, 96));
    }
}

fn draw_details_segacd_case(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    let spine_w = (bw as f32 * 0.095).round() as i32;
    let inner_w = (spine_w - 2).max(10);
    draw_segacd_barber_spine(
        canvas,
        bx + 3,
        by + 3,
        inner_w,
        bh - 6,
        pal.is_ink,
        pal.paper,
        pal.ink,
    );
    draw_jewel_acrylic_chrome(canvas, bx, by, bw, bh, spine_w, pal);
}

fn draw_details_dreamcast(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    let spine_w = (bw as f32 * 0.095).round() as i32;
    let spine_x = bx + 4;
    let spine_y = by + 5;
    let spine_h = bh - 10;
    let inner_w = (spine_w - 3).max(10);

    if pal.is_ink {
        canvas.fill_stroke_rounded_rect(
            spine_x, spine_y, inner_w, spine_h, 1.5, 1.2, pal.paper, pal.ink,
        );
        canvas.fill_rect_blend(
            spine_x + inner_w / 2,
            spine_y + 4,
            1,
            spine_h - 8,
            pal.seam_dark,
        );
    } else {
        canvas.fill_rounded_rect(
            spine_x,
            spine_y,
            inner_w,
            spine_h,
            1.5,
            Color::rgb(26, 28, 32),
        );
        canvas.fill_rect_blend(
            spine_x + 3,
            spine_y + 2,
            2,
            spine_h - 4,
            Color::rgba(255, 255, 255, 36),
        );
    }

    draw_jewel_acrylic_chrome(canvas, bx, by, bw, bh, spine_w, pal);
}

fn draw_details_fds_case(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    let inset_x = (bw as f32 * 0.036).round().max(4.0) as i32;
    let inset_top = (bh as f32 * 0.024).round().max(3.0) as i32;
    let lip_top = by + (bh as f32 * 0.905).round() as i32;
    let tray_h = (lip_top - (by + inset_top) - 2).max(16);

    if pal.is_ink {
        let tray =
            LabelBounds::uniform(bx + inset_x, by + inset_top, bw - inset_x * 2, tray_h, 2.0);
        canvas.fill_stroke_label(&tray, 1.0, Color::rgba(0, 0, 0, 0), pal.seam_dark);
        canvas.fill_rect_blend(bx + 3, lip_top, bw - 6, 1, pal.ink.with_alpha(150));
        canvas.fill_rect_blend(
            bx + (bw as f32 * 0.28).round() as i32,
            lip_top + 3,
            (bw as f32 * 0.44).round() as i32,
            1,
            pal.seam_dark,
        );
        return;
    }

    canvas.fill_rect_blend(bx + 3, by + 2, bw - 6, 2, Color::rgba(255, 255, 255, 130));
    canvas.fill_rect_blend(bx + 3, by + 4, 2, bh - 8, Color::rgba(255, 255, 255, 110));
    canvas.fill_rect_blend(
        bx + bw - 5,
        by + 4,
        2,
        bh - 8,
        Color::rgba(130, 140, 156, 120),
    );

    let tray = LabelBounds::uniform(bx + inset_x, by + inset_top, bw - inset_x * 2, tray_h, 2.0);
    canvas.fill_stroke_label(
        &tray,
        1.1,
        Color::rgba(0, 0, 0, 0),
        Color::rgba(148, 158, 174, 150),
    );

    let lip_h = (by + bh - 3 - lip_top).max(6);
    canvas.fill_rounded_rect(
        bx + 4,
        lip_top,
        bw - 8,
        lip_h,
        2.0,
        Color::rgba(232, 238, 246, 115),
    );
    canvas.fill_rect_blend(bx + 5, lip_top, bw - 10, 1, Color::rgba(255, 255, 255, 185));
    canvas.fill_rect_blend(
        bx + 5,
        by + bh - 4,
        bw - 10,
        1,
        Color::rgba(116, 126, 142, 145),
    );
    for tab_x in [bx + bw / 3 - 8, bx + (bw * 2) / 3 - 8] {
        canvas.fill_rounded_rect(
            tab_x,
            lip_top + 2,
            16,
            3,
            1.0,
            Color::rgba(255, 255, 255, 165),
        );
    }
}

fn draw_top_wrap_label_fold(
    canvas: &mut PixelCanvas,
    shape: MediaShape,
    label_rect: &LabelBounds,
    is_ink: bool,
    ink: Color,
) {
    let x = label_rect.x;
    let y = label_rect.y;
    let w = label_rect.w.max(0);
    if w <= 0 || label_rect.h <= 8 {
        return;
    }
    if is_ink {
        canvas.fill_rect_blend(x, y, w, 1, ink);
        canvas.fill_rect_blend(x + 1, y + 4, (w - 2).max(1), 1, ink.with_alpha(120));
        return;
    }
    if shape == MediaShape::Nes {
        return;
    }
    // Simulated top-edge wrap fold for curved-top Sega carts: slight curve-back
    // shadow at the very top edge, a glossy specular crease where light catches
    // the bend, then soft grounding into the flat front face.
    let fold_rows: [(Color, i32); 7] = [
        (Color::rgba(14, 16, 20, 96), 0),
        (Color::rgba(14, 16, 20, 42), 1),
        (Color::rgba(255, 255, 255, 76), 2),
        (Color::rgba(255, 255, 255, 48), 3),
        (Color::rgba(255, 255, 255, 18), 4),
        (Color::rgba(0, 0, 0, 22), 5),
        (Color::rgba(0, 0, 0, 10), 6),
    ];
    for (col, dy) in fold_rows {
        canvas.fill_rect_blend(x, y + dy, w, 1, col);
    }
    // Subtle vertical seam edges along the left/right boundaries of the wrap.
    canvas.fill_rect_blend(x, y, 1, label_rect.h, Color::rgba(0, 0, 0, 72));
    canvas.fill_rect_blend(x + w - 1, y, 1, label_rect.h, Color::rgba(0, 0, 0, 72));
}

#[allow(clippy::too_many_arguments)]
pub fn draw_post_label_overlay(
    canvas: &mut PixelCanvas,
    shape: MediaShape,
    label_rect: &LabelBounds,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    has_boxart: bool,
    is_ink: bool,
    ink: Color,
) {
    if shape == MediaShape::UmdCase {
        let cx = label_rect.x as f32 + label_rect.w as f32 * 0.5;
        let cy = label_rect.y as f32 + label_rect.h as f32 * 0.5;
        let disc_r = label_rect.w.min(label_rect.h) as f32 * 0.5;
        if is_ink {
            canvas.stroke_circle(cx, cy, disc_r - 0.5, 1.4, ink);
            if has_boxart {
                canvas.fill_circle(cx, cy, disc_r * 0.36, Color::rgb(244, 241, 234));
                canvas.stroke_circle(cx, cy, disc_r * 0.36, 1.4, ink);
            }
        } else {
            canvas.stroke_circle(cx, cy, disc_r - 1.2, 2.2, Color::rgba(218, 224, 234, 185));
            if has_boxart {
                let hub_r = disc_r * 0.37;
                canvas.fill_circle(cx, cy, hub_r + 1.5, Color::rgba(28, 32, 40, 95));
                canvas.fill_circle(cx, cy, hub_r, Color::rgb(242, 244, 248));
                canvas.stroke_circle(cx, cy, hub_r - 0.5, 1.2, Color::rgba(182, 190, 204, 190));
            }
        }
        return;
    }

    if matches!(
        shape,
        MediaShape::MasterSystem | MediaShape::Genesis | MediaShape::MsxCart | MediaShape::Nes
    ) {
        draw_top_wrap_label_fold(canvas, shape, label_rect, is_ink, ink);
        return;
    }

    if !matches!(
        shape,
        MediaShape::JewelCase
            | MediaShape::SaturnLongbox
            | MediaShape::DreamcastCase
            | MediaShape::SegaCdCase
    ) {
        return;
    }

    if shape == MediaShape::DreamcastCase && !has_boxart {
        let band_edge_w = (label_rect.w as f32 * 0.165).max(24.0);
        let band_mid_w = (label_rect.w as f32 * 0.115).max(16.0);
        let sag = band_edge_w - band_mid_w;
        let half_h = (label_rect.h as f32 * 0.5).max(1.0);
        let mid_y = label_rect.y as f32 + half_h;
        let band_col = if is_ink { ink } else { Color::rgb(22, 24, 28) };

        let y0 = label_rect.y.max(0);
        let y1 = (label_rect.y + label_rect.h).min(canvas.height);
        let x0 = label_rect.x.max(0);
        let x1 = ((label_rect.x as f32 + band_edge_w + 2.0).ceil() as i32)
            .min(label_rect.x + label_rect.w)
            .min(canvas.width);

        for py in y0..y1 {
            let dy_norm = ((py as f32 + 0.5) - mid_y) / half_h;
            let curve_x = label_rect.x as f32 + band_mid_w + sag * dy_norm * dy_norm;
            for px in x0..x1 {
                let fx = px as f32 + 0.5;
                let d_label = label_rect.sdf(fx, py as f32 + 0.5);
                if d_label > 0.5 {
                    continue;
                }
                let d_edge = fx - curve_x;
                let cov_band = (0.5 - d_edge).clamp(0.0, 1.0);
                let cov_label = (0.5 - d_label).clamp(0.0, 1.0);
                let cov = cov_band.min(cov_label);
                if cov > 0.0 {
                    let a = ((band_col.a as f32) * cov).round() as u8;
                    canvas.blend_px(px, py, band_col.with_alpha(a));
                }
            }
        }
    }

    let spine_w = (bw as f32 * 0.095).round() as i32;
    let tab_col = if is_ink {
        ink.with_alpha(175)
    } else {
        Color::rgba(232, 238, 246, 175)
    };
    let tab_x1 = bx + spine_w + (bw - spine_w) / 3;
    let tab_x2 = bx + spine_w + ((bw - spine_w) * 2) / 3;
    canvas.fill_rounded_rect(tab_x1 - 7, by + 3, 14, 4, 2.0, tab_col);
    canvas.fill_rounded_rect(tab_x2 - 7, by + 3, 14, 4, 2.0, tab_col);
    canvas.fill_rounded_rect(tab_x1 - 7, by + bh - 7, 14, 4, 2.0, tab_col);
    canvas.fill_rounded_rect(tab_x2 - 7, by + bh - 7, 14, 4, 2.0, tab_col);
}

fn draw_details_umd(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    let cx = bx as f32 + bw as f32 * 0.50;
    let cy = by as f32 + bh as f32 * 0.485;
    let window_r = (bw.min(bh) as f32 * 0.442).max(20.0);
    let ring_col = if pal.is_ink {
        pal.seam_dark
    } else {
        Color::rgba(156, 164, 178, 175)
    };
    canvas.stroke_circle(cx, cy, window_r, 1.8, ring_col);
    if !pal.is_ink {
        canvas.stroke_circle(cx, cy, window_r + 1.5, 1.1, Color::rgba(255, 255, 255, 165));
    }

    // Tiny iconic gamepad orientation pip in the bottom-right white caddy corner.
    let pip_cx = bx + (bw as f32 * 0.865).round() as i32;
    let pip_cy = by + (bh as f32 * 0.875).round() as i32;
    let pip_col = if pal.is_ink {
        pal.ink.with_alpha(165)
    } else {
        Color::rgb(122, 128, 138)
    };
    canvas.fill_rounded_rect(pip_cx - 6, pip_cy - 3, 12, 5, 2.0, pip_col);
    canvas.fill_circle(pip_cx as f32 - 4.5, pip_cy as f32 + 1.8, 2.6, pip_col);
    canvas.fill_circle(pip_cx as f32 + 4.5, pip_cy as f32 + 1.8, 2.6, pip_col);
}

fn draw_details_mvs(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    draw_grip_ribs(canvas, bx + 12, by + 10, bw - 24, 4, 5, pal);
    draw_grip_ribs(canvas, bx + 12, by + bh - 28, bw - 24, 3, 5, pal);
    draw_seam_v(canvas, bx + 10, by + 34, bh - 68, pal);
    draw_seam_v(canvas, bx + bw - 12, by + 34, bh - 68, pal);
}

fn draw_details_generic(
    canvas: &mut PixelCanvas,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    pal: &SurfacePalette,
) {
    draw_grip_ribs(canvas, bx + 16, by + 10, bw - 32, 3, 5, pal);
    draw_seam_v(canvas, bx + 10, by + 30, bh - 52, pal);
    draw_seam_v(canvas, bx + bw - 12, by + 30, bh - 52, pal);
    draw_down_triangle(canvas, bx + bw / 2, by + bh - 16, 5, pal);
}
