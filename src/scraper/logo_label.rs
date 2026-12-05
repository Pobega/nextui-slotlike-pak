use image::imageops::{resize, FilterType};
use image::{Rgba, RgbaImage};

use crate::cart_renderer::trim_transparent_rgba;

pub const LOGO_PRESET_COUNT: usize = 8;

const OPAQUE_ALPHA_MIN: u8 = 20;
const DARK_LOGO_LUMA_THRESHOLD: f32 = 110.0;
const RECT_LOGO_MAX_W_FRAC: f32 = 0.72;
const RECT_LOGO_MAX_H_FRAC: f32 = 0.66;
const CIRCULAR_LOGO_DIAMETER_FRAC: f32 = 0.62;
const SHADOW_ALPHA_SCALE: f32 = 0.38;
const SHADOW_OFFSET_DIVISOR: f32 = 90.0;

#[derive(Clone, Copy, Debug)]
pub struct LogoPreset {
    pub name: &'static str,
    pub deep: [u8; 3],
    pub pale: [u8; 3],
}

const CURATED_PRESETS: [LogoPreset; LOGO_PRESET_COUNT - 1] = [
    LogoPreset {
        name: "Deep Navy",
        deep: [18, 30, 58],
        pale: [46, 74, 124],
    },
    LogoPreset {
        name: "Forest Emerald",
        deep: [16, 48, 36],
        pale: [42, 102, 78],
    },
    LogoPreset {
        name: "Classic Crimson",
        deep: [68, 18, 26],
        pale: [132, 38, 52],
    },
    LogoPreset {
        name: "Sunset Amber",
        deep: [82, 38, 16],
        pale: [162, 86, 32],
    },
    LogoPreset {
        name: "Royal Plum",
        deep: [48, 22, 64],
        pale: [104, 52, 134],
    },
    LogoPreset {
        name: "Warm Ivory",
        deep: [224, 217, 202],
        pale: [248, 245, 238],
    },
    LogoPreset {
        name: "Matte Charcoal",
        deep: [32, 35, 42],
        pale: [66, 72, 84],
    },
];

const AUTO_SWATCH_RGB: [u8; 3] = [218, 224, 236];

pub fn preset_swatch_rgb(preset_idx: usize) -> [u8; 3] {
    let idx = preset_idx % LOGO_PRESET_COUNT;
    if idx == 0 {
        AUTO_SWATCH_RGB
    } else {
        CURATED_PRESETS[idx - 1].pale
    }
}

pub fn logo_preset_name(preset_idx: usize) -> &'static str {
    let idx = preset_idx % LOGO_PRESET_COUNT;
    if idx == 0 {
        "Auto"
    } else {
        CURATED_PRESETS[idx - 1].name
    }
}

fn trim_wheel_image(wheel_img: &RgbaImage) -> RgbaImage {
    let (raw, w, h) = trim_transparent_rgba(
        wheel_img.as_raw().clone(),
        wheel_img.width(),
        wheel_img.height(),
    );
    RgbaImage::from_raw(w.max(1), h.max(1), raw).unwrap_or_else(|| wheel_img.clone())
}

fn average_opaque_luma(img: &RgbaImage) -> f32 {
    let mut sum = 0.0f64;
    let mut count = 0u64;
    for px in img.as_raw().as_chunks::<4>().0.iter() {
        if px[3] > OPAQUE_ALPHA_MIN {
            let luma = 0.299 * px[0] as f64 + 0.587 * px[1] as f64 + 0.114 * px[2] as f64;
            sum += luma;
            count += 1;
        }
    }
    if count == 0 {
        128.0
    } else {
        (sum / count as f64) as f32
    }
}

fn title_seed_hue(seed: &str) -> u16 {
    let mut hash: u32 = 2_166_136_261;
    for b in seed.as_bytes() {
        hash ^= u32::from(*b);
        hash = hash.wrapping_mul(16_777_619);
    }
    let hue = (hash % 360) as u16;
    if (45..=75).contains(&hue) {
        38
    } else {
        hue
    }
}

fn hsl_to_rgb(hue_deg: u16, sat: f32, light: f32) -> [u8; 3] {
    let c = (1.0 - (2.0 * light - 1.0).abs()) * sat;
    let h = hue_deg as f32 / 60.0;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r1, g1, b1) = match h as u8 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = light - c * 0.5;
    [
        ((r1 + m).clamp(0.0, 1.0) * 255.0).round() as u8,
        ((g1 + m).clamp(0.0, 1.0) * 255.0).round() as u8,
        ((b1 + m).clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

fn resolve_gradient_colors(
    title_seed: &str,
    logo_luma: f32,
    preset_idx: usize,
) -> ([u8; 3], [u8; 3]) {
    let idx = preset_idx % LOGO_PRESET_COUNT;
    if idx > 0 {
        let p = CURATED_PRESETS[idx - 1];
        return (p.deep, p.pale);
    }

    let hue = title_seed_hue(title_seed);
    if logo_luma < DARK_LOGO_LUMA_THRESHOLD {
        (hsl_to_rgb(hue, 0.44, 0.80), hsl_to_rgb(hue, 0.30, 0.94))
    } else {
        (hsl_to_rgb(hue, 0.58, 0.18), hsl_to_rgb(hue, 0.46, 0.34))
    }
}

fn lerp_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let mix = |ca: u8, cb: u8| -> u8 {
        (ca as f32 + (cb as f32 - ca as f32) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    [mix(a[0], b[0]), mix(a[1], b[1]), mix(a[2], b[2])]
}

fn blend_rgba_pixel(dst: &mut [u8; 4], src: [u8; 4]) {
    let sa = src[3] as f32 / 255.0;
    if sa <= 0.0 {
        return;
    }
    let inv = 1.0 - sa;
    dst[0] = (src[0] as f32 * sa + dst[0] as f32 * inv)
        .round()
        .clamp(0.0, 255.0) as u8;
    dst[1] = (src[1] as f32 * sa + dst[1] as f32 * inv)
        .round()
        .clamp(0.0, 255.0) as u8;
    dst[2] = (src[2] as f32 * sa + dst[2] as f32 * inv)
        .round()
        .clamp(0.0, 255.0) as u8;
    dst[3] = 255;
}

fn composite_logo_with_shadow(
    canvas: &mut RgbaImage,
    logo: &RgbaImage,
    offset_x: i32,
    offset_y: i32,
    shadow_shift: i32,
) {
    let cw = canvas.width() as i32;
    let ch = canvas.height() as i32;
    let lw = logo.width() as i32;
    let lh = logo.height() as i32;

    for ly in 0..lh {
        for lx in 0..lw {
            let src = logo.get_pixel(lx as u32, ly as u32).0;
            if src[3] == 0 {
                continue;
            }
            let sx = offset_x + lx + shadow_shift;
            let sy = offset_y + ly + shadow_shift;
            if sx >= 0 && sx < cw && sy >= 0 && sy < ch {
                let sa = (src[3] as f32 * SHADOW_ALPHA_SCALE).round() as u8;
                let dst = canvas.get_pixel_mut(sx as u32, sy as u32);
                blend_rgba_pixel(&mut dst.0, [0, 0, 0, sa]);
            }
        }
    }

    for ly in 0..lh {
        for lx in 0..lw {
            let src = logo.get_pixel(lx as u32, ly as u32).0;
            if src[3] == 0 {
                continue;
            }
            let dx = offset_x + lx;
            let dy = offset_y + ly;
            if dx >= 0 && dx < cw && dy >= 0 && dy < ch {
                let dst = canvas.get_pixel_mut(dx as u32, dy as u32);
                blend_rgba_pixel(&mut dst.0, src);
            }
        }
    }
}

pub fn synthesize_logo_label(
    wheel_img: &RgbaImage,
    title_seed: &str,
    preset_idx: usize,
    canvas_w: u32,
    canvas_h: u32,
    circular: bool,
) -> RgbaImage {
    let w = canvas_w.max(1);
    let h = canvas_h.max(1);
    let trimmed = trim_wheel_image(wheel_img);
    let luma = average_opaque_luma(&trimmed);
    let (deep, pale) = resolve_gradient_colors(title_seed, luma, preset_idx);

    let mut out = RgbaImage::new(w, h);
    let max_x = (w - 1).max(1) as f32;
    let max_y = (h - 1).max(1) as f32;
    for y in 0..h {
        let vy = y as f32 / max_y;
        for x in 0..w {
            let vx = x as f32 / max_x;
            let t = (vx * 0.62 + vy * 0.38).clamp(0.0, 1.0);
            let rgb = lerp_rgb(deep, pale, t);
            out.put_pixel(x, y, Rgba([rgb[0], rgb[1], rgb[2], 255]));
        }
    }

    let (max_logo_w, max_logo_h) = if circular {
        let diam = w.min(h) as f32 * CIRCULAR_LOGO_DIAMETER_FRAC;
        (diam, diam)
    } else {
        (
            w as f32 * RECT_LOGO_MAX_W_FRAC,
            h as f32 * RECT_LOGO_MAX_H_FRAC,
        )
    };

    let src_w = trimmed.width().max(1) as f32;
    let src_h = trimmed.height().max(1) as f32;
    let scale = (max_logo_w / src_w).min(max_logo_h / src_h);
    let target_w = (src_w * scale).round().max(1.0) as u32;
    let target_h = (src_h * scale).round().max(1.0) as u32;
    let fitted = resize(&trimmed, target_w, target_h, FilterType::Lanczos3);

    let offset_x = (w as i32 - target_w as i32) / 2;
    let offset_y = (h as i32 - target_h as i32) / 2;
    let shadow_shift = (w.min(h) as f32 / SHADOW_OFFSET_DIVISOR).round().max(2.0) as i32;
    composite_logo_with_shadow(&mut out, &fitted, offset_x, offset_y, shadow_shift);

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_wheel(rgb: [u8; 3]) -> RgbaImage {
        let mut img = RgbaImage::new(80, 40);
        for y in 10..30 {
            for x in 15..65 {
                img.put_pixel(x, y, Rgba([rgb[0], rgb[1], rgb[2], 255]));
            }
        }
        img
    }

    #[test]
    fn auto_preset_picks_high_contrast_background_for_dark_and_light_logos() {
        let dark_logo = sample_wheel([16, 18, 20]);
        let on_dark = synthesize_logo_label(&dark_logo, "Castlevania", 0, 240, 180, false);
        let corner_dark = on_dark.get_pixel(4, 4).0;
        let corner_dark_luma = 0.299 * corner_dark[0] as f32
            + 0.587 * corner_dark[1] as f32
            + 0.114 * corner_dark[2] as f32;
        assert!(corner_dark_luma > 160.0);

        let light_logo = sample_wheel([242, 244, 246]);
        let on_light = synthesize_logo_label(&light_logo, "Castlevania", 0, 240, 180, false);
        let corner_light = on_light.get_pixel(4, 4).0;
        let corner_light_luma = 0.299 * corner_light[0] as f32
            + 0.587 * corner_light[1] as f32
            + 0.114 * corner_light[2] as f32;
        assert!(corner_light_luma < 110.0);
    }

    #[test]
    fn presets_and_circular_disc_labels_render_cleanly() {
        let logo = sample_wheel([235, 220, 180]);
        for idx in 0..LOGO_PRESET_COUNT {
            assert!(!logo_preset_name(idx).is_empty());
            let rect = synthesize_logo_label(&logo, "Metroid", idx, 200, 150, false);
            assert_eq!(rect.dimensions(), (200, 150));
            let circ = synthesize_logo_label(&logo, "Metroid", idx, 220, 220, true);
            assert_eq!(circ.dimensions(), (220, 220));
            assert_ne!(circ.get_pixel(110, 110).0, circ.get_pixel(0, 0).0);
        }
    }
}
