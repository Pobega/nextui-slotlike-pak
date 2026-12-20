use crate::cart_renderer::{shift_color, PixelCanvas};
use crate::media_style::{MediaShape, MediaStyle};
use crate::sdl::Color;
use crate::svg_assets::{apply_tokens, color_alpha_str, color_hex, render_svg_to_rgba};
use crate::theme::LayoutMode;

const GB_SHELL_SVG: &str = include_str!("../assets/svg/carts/gb.svg");
const GBA_SHELL_SVG: &str = include_str!("../assets/svg/carts/gba.svg");
const NES_SHELL_SVG: &str = include_str!("../assets/svg/carts/nes.svg");
const FAMICOM_SHELL_SVG: &str = include_str!("../assets/svg/carts/famicom.svg");
const SNES_SHELL_SVG: &str = include_str!("../assets/svg/carts/snes.svg");
const SFC_SHELL_SVG: &str = include_str!("../assets/svg/carts/sfc.svg");
const N64_SHELL_SVG: &str = include_str!("../assets/svg/carts/n64.svg");
const GENESIS_SHELL_SVG: &str = include_str!("../assets/svg/carts/genesis.svg");
const MEGADRIVE_JP_SHELL_SVG: &str = include_str!("../assets/svg/carts/megadrive_jp.svg");
const SEGA32X_SHELL_SVG: &str = include_str!("../assets/svg/carts/sega32x.svg");
const SMS_SHELL_SVG: &str = include_str!("../assets/svg/carts/sms.svg");
const MARK3_SHELL_SVG: &str = include_str!("../assets/svg/carts/mark3.svg");
const GAMEGEAR_SHELL_SVG: &str = include_str!("../assets/svg/carts/gamegear.svg");
const HUCARD_SHELL_SVG: &str = include_str!("../assets/svg/carts/hucard.svg");
const PCE_HUCARD_SHELL_SVG: &str = include_str!("../assets/svg/carts/pce_hucard.svg");
const NGP_SHELL_SVG: &str = include_str!("../assets/svg/carts/ngp.svg");
const WONDERSWAN_SHELL_SVG: &str = include_str!("../assets/svg/carts/wonderswan.svg");
const DS_SHELL_SVG: &str = include_str!("../assets/svg/carts/ds.svg");
const ATARI_SHELL_SVG: &str = include_str!("../assets/svg/carts/atari.svg");
const ATARI_BACK_SHELL_SVG: &str = include_str!("../assets/svg/carts/atari_back.svg");
const MSX_SHELL_SVG: &str = include_str!("../assets/svg/carts/msx.svg");
const VIRTUALBOY_SHELL_SVG: &str = include_str!("../assets/svg/carts/virtualboy.svg");
const MVS_SHELL_SVG: &str = include_str!("../assets/svg/carts/mvs.svg");
const PICO8_SHELL_SVG: &str = include_str!("../assets/svg/carts/pico8.svg");
const JEWEL_CASE_SVG: &str = include_str!("../assets/svg/carts/jewel_case.svg");
const DREAMCAST_CASE_SVG: &str = include_str!("../assets/svg/carts/dreamcast_case.svg");
const DREAMCAST_PAL_CASE_SHELL_SVG: &str =
    include_str!("../assets/svg/carts/dreamcast_pal_case.svg");
const LONGBOX_CASE_SVG: &str = include_str!("../assets/svg/carts/longbox_case.svg");
const FDS_CASE_SVG: &str = include_str!("../assets/svg/carts/fds_case.svg");
const UMD_CASE_SVG: &str = include_str!("../assets/svg/carts/umd_case.svg");

fn svg_shell_template(shape: MediaShape) -> &'static str {
    match shape {
        MediaShape::GameBoy | MediaShape::GameBoyColor => GB_SHELL_SVG,
        MediaShape::GameBoyAdvance => GBA_SHELL_SVG,
        MediaShape::Nes => NES_SHELL_SVG,
        MediaShape::Famicom => FAMICOM_SHELL_SVG,
        MediaShape::Snes => SNES_SHELL_SVG,
        MediaShape::SuperFamicom => SFC_SHELL_SVG,
        MediaShape::N64 => N64_SHELL_SVG,
        MediaShape::Genesis => GENESIS_SHELL_SVG,
        MediaShape::MegaDriveJp => MEGADRIVE_JP_SHELL_SVG,
        MediaShape::Sega32X => SEGA32X_SHELL_SVG,
        MediaShape::MasterSystem => SMS_SHELL_SVG,
        MediaShape::SegaMark3 => MARK3_SHELL_SVG,
        MediaShape::GameGear => GAMEGEAR_SHELL_SVG,
        MediaShape::HuCard => HUCARD_SHELL_SVG,
        MediaShape::PcEngineHuCard => PCE_HUCARD_SHELL_SVG,
        MediaShape::NeoGeoPocket => NGP_SHELL_SVG,
        MediaShape::WonderSwan => WONDERSWAN_SHELL_SVG,
        MediaShape::DsCard => DS_SHELL_SVG,
        MediaShape::AtariCart => ATARI_SHELL_SVG,
        MediaShape::MsxCart => MSX_SHELL_SVG,
        MediaShape::VirtualBoy => VIRTUALBOY_SHELL_SVG,
        MediaShape::ArcadeMvs => MVS_SHELL_SVG,
        MediaShape::Pico8 | MediaShape::GenericCart => PICO8_SHELL_SVG,
        MediaShape::JewelCase | MediaShape::SaturnJewelCase | MediaShape::MegaCdCase => {
            JEWEL_CASE_SVG
        }
        MediaShape::DreamcastCase => DREAMCAST_CASE_SVG,
        MediaShape::DreamcastPalCase => DREAMCAST_PAL_CASE_SHELL_SVG,
        MediaShape::SaturnLongbox | MediaShape::SegaCdCase => LONGBOX_CASE_SVG,
        MediaShape::FamicomDisk => FDS_CASE_SVG,
        MediaShape::UmdCase => UMD_CASE_SVG,
    }
}

#[allow(clippy::too_many_arguments)]
fn render_svg_shell(
    canvas: &mut PixelCanvas,
    shape: MediaShape,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    base: Color,
    finish: ShellFinish,
    ink_pair: Option<(Color, Color)>,
) {
    render_svg_shell_template(
        canvas,
        svg_shell_template(shape),
        bx,
        by,
        bw,
        bh,
        base,
        finish,
        ink_pair,
    );
}

#[allow(clippy::too_many_arguments)]
fn render_svg_shell_template(
    canvas: &mut PixelCanvas,
    template: &str,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    base: Color,
    finish: ShellFinish,
    ink_pair: Option<(Color, Color)>,
) {
    if bw <= 0 || bh <= 0 {
        return;
    }

    let (
        shell_top,
        shell_mid,
        shell_bot,
        bevel_hi,
        bevel_lo,
        outline,
        outline_w,
        outline_a,
        pal,
        shaded_a,
        ink_a,
        groove_light_a,
    ) = if let Some((paper, ink)) = ink_pair {
        (
            paper,
            paper,
            paper,
            paper,
            ink,
            ink,
            "1.6",
            "1.000",
            SurfacePalette::ink(paper, ink),
            "0.000",
            "1.000",
            "0.000",
        )
    } else {
        let grad_range = match finish {
            ShellFinish::PrecisionHifi => 7.0,
            ShellFinish::RichStudio => 20.0,
            _ => 14.0,
        };
        let (hi_delta, lo_delta) = match finish {
            ShellFinish::RichStudio => (34, -36),
            ShellFinish::PrecisionHifi => (18, -20),
            _ => (26, -28),
        };
        let (outline_col, ow, oa) = match finish {
            ShellFinish::PrecisionHifi => (shift_color(base, -44), "1.2", "0.720"),
            _ => (shift_color(base, -34), "0.8", "0.320"),
        };
        (
            shift_color(base, (0.35 * grad_range) as i16),
            base,
            shift_color(base, (-0.65 * grad_range) as i16),
            shift_color(base, hi_delta),
            shift_color(base, lo_delta),
            outline_col,
            ow,
            oa,
            SurfacePalette::shaded(base, finish),
            "1.000",
            "0.000",
            "0.750",
        )
    };

    let shell_top_hex = color_hex(shell_top);
    let shell_hex = color_hex(shell_mid);
    let shell_bot_hex = color_hex(shell_bot);
    let bevel_hi_hex = color_hex(bevel_hi);
    let bevel_lo_hex = color_hex(bevel_lo);
    let outline_hex = color_hex(outline);
    let groove_dark_hex = color_hex(pal.groove_dark);
    let groove_dark_a = color_alpha_str(pal.groove_dark);
    let groove_light_hex = color_hex(pal.groove_light);
    let recess_hex = color_hex(pal.recess_fill);
    let seam_dark_hex = color_hex(pal.seam_dark);
    let seam_dark_a = color_alpha_str(pal.seam_dark);
    let tri_hex = color_hex(pal.triangle_col);
    let tri_a = color_alpha_str(pal.triangle_col);
    let gold_pin_hex = color_hex(pal.gold_pin);
    let ic_chip_hex = color_hex(pal.ic_chip);

    let svg = apply_tokens(
        template,
        &[
            ("SHELL_TOP", &shell_top_hex),
            ("SHELL", &shell_hex),
            ("SHELL_BOT", &shell_bot_hex),
            ("BEVEL_HI", &bevel_hi_hex),
            ("BEVEL_LO", &bevel_lo_hex),
            ("OUTLINE", &outline_hex),
            ("OUTLINE_W", outline_w),
            ("OUTLINE_A", outline_a),
            ("GROOVE_DARK", &groove_dark_hex),
            ("GROOVE_DARK_A", &groove_dark_a),
            ("GROOVE_LIGHT", &groove_light_hex),
            ("GROOVE_LIGHT_A", groove_light_a),
            ("RECESS", &recess_hex),
            ("SEAM_DARK", &seam_dark_hex),
            ("SEAM_DARK_A", &seam_dark_a),
            ("TRI_FILL", &tri_hex),
            ("TRI_A", &tri_a),
            ("GOLD_PIN", &gold_pin_hex),
            ("IC_CHIP", &ic_chip_hex),
            ("SHADED_A", shaded_a),
            ("INK_A", ink_a),
        ],
    );

    if let Some(rgba) = render_svg_to_rgba(&svg, bw as u32, bh as u32, false) {
        let shell_canvas = PixelCanvas {
            width: bw,
            height: bh,
            data: rgba,
        };
        canvas.blit_canvas(&shell_canvas, bx, by);
    }
}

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
    groove_dark: Color,
    groove_light: Color,
    recess_fill: Color,
    seam_dark: Color,
    triangle_col: Color,
    gold_pin: Color,
    ic_chip: Color,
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
            groove_dark: shift_color(shell, groove_delta),
            groove_light: shift_color(shell, light_delta),
            recess_fill: shift_color(shell, -20),
            seam_dark: shift_color(shell, groove_delta + 6),
            triangle_col,
            gold_pin: Color::rgb(212, 172, 64),
            ic_chip: Color::rgb(34, 36, 42),
        }
    }

    fn ink(paper: Color, ink: Color) -> Self {
        Self {
            groove_dark: ink.with_alpha(150),
            groove_light: paper,
            recess_fill: paper,
            seam_dark: ink.with_alpha(145),
            triangle_col: ink.with_alpha(165),
            gold_pin: ink.with_alpha(145),
            ic_chip: ink.with_alpha(185),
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

fn smooth_intersect(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.max(b) + h * h * k * 0.25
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
        MediaShape::Famicom => LabelBounds::uniform(
            bx + (bw as f32 * 0.085).round() as i32,
            by + (bh as f32 * 0.193).round() as i32,
            (bw as f32 * 0.830).round() as i32,
            (bh as f32 * 0.620).round() as i32,
            4.0,
        ),
        MediaShape::Snes => LabelBounds::asymmetric(
            bx + (bw as f32 * 0.180).round() as i32,
            by,
            (bw as f32 * 0.640).round() as i32,
            (bh as f32 * 0.445).round() as i32,
            0.0,
            6.5,
        ),
        MediaShape::SuperFamicom => LabelBounds::uniform(
            bx + (bw as f32 * 0.095).round() as i32,
            by + (bh as f32 * 0.140).round() as i32,
            (bw as f32 * 0.810).round() as i32,
            (bh as f32 * 0.420).round() as i32,
            6.0,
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
        MediaShape::MegaDriveJp => LabelBounds::asymmetric(
            bx + (bw as f32 * 0.130).round() as i32,
            by + 1,
            (bw as f32 * 0.740).round() as i32,
            (bh as f32 * 0.870).round() as i32,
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
            (bh as f32 * 0.250).round() as i32,
            0.0,
            2.0,
        ),
        MediaShape::SegaMark3 => LabelBounds::uniform(
            bx + (bw as f32 * 0.195).round() as i32,
            by + (bh as f32 * 0.138).round() as i32,
            (bw as f32 * 0.610).round() as i32,
            (bh as f32 * 0.610).round() as i32,
            3.5,
        ),
        MediaShape::GameGear => LabelBounds::asymmetric(
            bx + (bw as f32 * 0.105).round() as i32,
            by + (bh as f32 * 0.185).round() as i32,
            (bw as f32 * 0.790).round() as i32,
            (bh as f32 * 0.600).round() as i32,
            18.0,
            3.5,
        ),
        MediaShape::HuCard | MediaShape::PcEngineHuCard => LabelBounds::uniform(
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
            bx + (bw as f32 * 0.102).round() as i32,
            by + (bh as f32 * 0.062).round() as i32,
            (bw as f32 * 0.796).round() as i32,
            (bh as f32 * 0.832).round() as i32,
            7.0,
        )
        .with_bl_chamfer((bw as f32 * 0.085).round()),
        MediaShape::JewelCase
        | MediaShape::SaturnLongbox
        | MediaShape::SaturnJewelCase
        | MediaShape::DreamcastCase
        | MediaShape::DreamcastPalCase
        | MediaShape::SegaCdCase
        | MediaShape::MegaCdCase => {
            let spine_w = (bw as f32 * 0.095).round() as i32;
            LabelBounds::uniform(bx + spine_w + 4, by + 5, bw - spine_w - 8, bh - 10, 1.5)
        }
        MediaShape::FamicomDisk => LabelBounds::uniform(
            bx + (bw as f32 * 0.055).round() as i32,
            by + (bh as f32 * 0.04).round() as i32,
            (bw as f32 * 0.89).round() as i32,
            (bh as f32 * 0.86).round() as i32,
            1.5,
        ),
        MediaShape::UmdCase => LabelBounds::uniform(
            bx + (bw as f32 * 0.06).round() as i32,
            by + (bh as f32 * 0.035).round() as i32,
            (bw as f32 * 0.88).round() as i32,
            (bh as f32 * 0.93).round() as i32,
            2.0,
        ),
        MediaShape::ArcadeMvs => LabelBounds::uniform(bx + 18, by + 38, bw - 36, bh - 72, 4.0),
        MediaShape::Pico8 | MediaShape::GenericCart => {
            LabelBounds::uniform(bx + 18, by + 34, bw - 36, bh - 56, 5.0)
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
        | MediaShape::SaturnJewelCase
        | MediaShape::DreamcastCase
        | MediaShape::SegaCdCase
        | MediaShape::MegaCdCase
        | MediaShape::FamicomDisk
        | MediaShape::UmdCase => Color::rgb(212, 218, 226),
        _ => style.shell_color,
    };
    render_svg_shell(
        canvas,
        style.shape,
        bx,
        by,
        bw,
        bh,
        shell_base,
        finish,
        None,
    );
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
    render_svg_shell(
        canvas,
        shape,
        bx,
        by,
        bw,
        bh,
        paper,
        ShellFinish::EditorialInk,
        Some((paper, ink)),
    );
    default_label_bounds(shape, bx, by, bw, bh)
}

#[allow(clippy::too_many_arguments)]
pub fn render_atari_back_shell(
    canvas: &mut PixelCanvas,
    style: &MediaStyle,
    finish: ShellFinish,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    ink_pair: Option<(Color, Color)>,
) -> LabelBounds {
    let base = ink_pair.map_or(style.shell_color, |(paper, _)| paper);
    render_svg_shell_template(
        canvas,
        ATARI_BACK_SHELL_SVG,
        bx,
        by,
        bw,
        bh,
        base,
        finish,
        ink_pair,
    );
    LabelBounds::uniform(
        bx + (bw as f32 * 0.065).round() as i32,
        by + (bh as f32 * 0.025).round() as i32,
        (bw as f32 * 0.87).round() as i32,
        (bh as f32 * 0.115).round() as i32,
        2.5,
    )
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
            | MediaShape::SaturnJewelCase
            | MediaShape::DreamcastCase
            | MediaShape::DreamcastPalCase
            | MediaShape::SegaCdCase
            | MediaShape::MegaCdCase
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
            | MediaShape::SaturnJewelCase
            | MediaShape::DreamcastCase
            | MediaShape::DreamcastPalCase
            | MediaShape::SegaCdCase
            | MediaShape::MegaCdCase
            | MediaShape::FamicomDisk
            | MediaShape::UmdCase
            | MediaShape::HuCard
            | MediaShape::PcEngineHuCard
            | MediaShape::MasterSystem
            | MediaShape::MsxCart
            | MediaShape::VirtualBoy
    ) {
        let tri_cx = bx + bw / 2;
        let tri_y = by + bh - 12;
        draw_down_triangle_raw(canvas, tri_cx, tri_y, 5, mid);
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
    if matches!(
        shape,
        MediaShape::MasterSystem
            | MediaShape::Genesis
            | MediaShape::MegaDriveJp
            | MediaShape::MsxCart
            | MediaShape::Nes
    ) {
        draw_top_wrap_label_fold(canvas, shape, label_rect, is_ink, ink);
        return;
    }

    if !matches!(
        shape,
        MediaShape::JewelCase
            | MediaShape::SaturnLongbox
            | MediaShape::SaturnJewelCase
            | MediaShape::DreamcastCase
            | MediaShape::DreamcastPalCase
            | MediaShape::SegaCdCase
            | MediaShape::MegaCdCase
    ) {
        return;
    }

    if matches!(
        shape,
        MediaShape::DreamcastCase | MediaShape::DreamcastPalCase
    ) && !has_boxart
    {
        let band_edge_w = (label_rect.w as f32 * 0.165).max(24.0);
        let band_mid_w = (label_rect.w as f32 * 0.115).max(16.0);
        let sag = band_edge_w - band_mid_w;
        let half_h = (label_rect.h as f32 * 0.5).max(1.0);
        let mid_y = label_rect.y as f32 + half_h;
        let band_col = if is_ink {
            ink
        } else if shape == MediaShape::DreamcastPalCase {
            Color::rgb(34, 120, 226)
        } else {
            Color::rgb(22, 24, 28)
        };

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

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn all_26_cart_shells_rasterize_in_standard_and_ink_variants() {
        let bh = 212;
        for shape in ALL_SHAPES {
            let style = MediaStyle::for_shape(shape);
            let bw = ((220.0 * style.aspect_ratio).round() as i32 - 8).max(40);
            for finish in [
                ShellFinish::SoftStudio,
                ShellFinish::PrecisionHifi,
                ShellFinish::RichStudio,
            ] {
                let mut shaded = PixelCanvas::new(bw + 8, bh + 8);
                let _ = render_shaded_shell(&mut shaded, &style, finish, 4, 4, bw, bh);
                assert!(
                    shaded.data.as_chunks::<4>().0.iter().any(|px| px[3] > 0),
                    "{shape:?} ({finish:?}) shaded SVG rendered empty"
                );
            }

            let mut ink = PixelCanvas::new(bw + 8, bh + 8);
            let _ = render_ink_shell(
                &mut ink,
                shape,
                4,
                4,
                bw,
                bh,
                Color::rgb(244, 241, 234),
                Color::rgb(23, 23, 23),
            );
            assert!(
                ink.data.as_chunks::<4>().0.iter().any(|px| px[3] > 0),
                "{shape:?} editorial ink SVG rendered empty"
            );
        }
    }
}
