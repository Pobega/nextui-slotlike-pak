use resvg::usvg;
use tiny_skia;

use crate::sdl::Color;

/// Formats a `Color`'s RGB channels as lowercase `#rrggbb` for SVG attribute tokens.
pub fn color_hex(c: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

/// Formats a `Color`'s alpha byte as a 3-decimal CSS opacity string (`0.000`..`1.000`).
pub fn color_alpha_str(c: Color) -> String {
    format!("{:.3}", f32::from(c.a) / 255.0)
}

/// Substitutes `{{KEY}}` placeholders in an SVG template without double-expanding replaced values.
pub fn apply_tokens(template: &str, tokens: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after_open = &rest[start + 2..];
        if let Some(end) = after_open.find("}}") {
            let key = &after_open[..end];
            if let Some(&(_, val)) = tokens.iter().find(|&&(k, _)| k == key) {
                out.push_str(val);
            } else {
                out.push_str("{{");
                out.push_str(key);
                out.push_str("}}");
            }
            rest = &after_open[end + 2..];
        } else {
            out.push_str("{{");
            rest = after_open;
        }
    }
    out.push_str(rest);
    out
}

/// Parses and rasterizes an SVG string into a premultiplied `tiny_skia::Pixmap`.
pub fn render_svg_to_pixmap(
    svg_source: &str,
    target_w: u32,
    target_h: u32,
    fit_aspect: bool,
) -> Option<tiny_skia::Pixmap> {
    if target_w == 0 || target_h == 0 {
        return None;
    }
    let opts = usvg::Options::default();
    let tree = usvg::Tree::from_str(svg_source, &opts).ok()?;
    let svg_size = tree.size();
    let sw = svg_size.width();
    let sh = svg_size.height();
    if sw <= 0.0 || sh <= 0.0 {
        return None;
    }

    let mut pixmap = tiny_skia::Pixmap::new(target_w, target_h)?;
    let transform = if fit_aspect {
        let scale = (target_w as f32 / sw).min(target_h as f32 / sh);
        let dx = (target_w as f32 - sw * scale) * 0.5;
        let dy = (target_h as f32 - sh * scale) * 0.5;
        tiny_skia::Transform::from_scale(scale, scale).post_translate(dx, dy)
    } else {
        tiny_skia::Transform::from_scale(target_w as f32 / sw, target_h as f32 / sh)
    };
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Some(pixmap)
}

/// Converts a premultiplied `tiny_skia::Pixmap` to straight RGBA8888 without dark edge halos.
pub fn pixmap_to_straight_rgba(pixmap: &tiny_skia::Pixmap) -> Vec<u8> {
    let src = pixmap.data();
    let mut out = Vec::with_capacity(src.len());
    let (chunks, _) = src.as_chunks::<4>();
    for &[r, g, b, a] in chunks {
        match a {
            0 => out.extend_from_slice(&[0, 0, 0, 0]),
            255 => out.extend_from_slice(&[r, g, b, 255]),
            _ => {
                let alpha = a as u32;
                let half = alpha / 2;
                let ur = (((r as u32) * 255 + half) / alpha).min(255) as u8;
                let ug = (((g as u32) * 255 + half) / alpha).min(255) as u8;
                let ub = (((b as u32) * 255 + half) / alpha).min(255) as u8;
                out.extend_from_slice(&[ur, ug, ub, a]);
            }
        }
    }
    out
}

/// Rasterizes an SVG string directly to straight RGBA8888 pixels.
pub fn render_svg_to_rgba(
    svg_source: &str,
    target_w: u32,
    target_h: u32,
    fit_aspect: bool,
) -> Option<Vec<u8>> {
    render_svg_to_pixmap(svg_source, target_w, target_h, fit_aspect)
        .map(|pm| pixmap_to_straight_rgba(&pm))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixmap_to_straight_rgba_unpremultiplies_cleanly() {
        let mut pixmap = tiny_skia::Pixmap::new(3, 1).unwrap();
        let data = pixmap.data_mut();
        // Transparent pixel
        data[0..4].copy_from_slice(&[0, 0, 0, 0]);
        // Half-alpha red premultiplied (128, 0, 0, 128) -> straight (255, 0, 0, 128)
        data[4..8].copy_from_slice(&[128, 0, 0, 128]);
        // Opaque green
        data[8..12].copy_from_slice(&[20, 210, 40, 255]);

        let straight = pixmap_to_straight_rgba(&pixmap);
        assert_eq!(&straight[0..4], &[0, 0, 0, 0]);
        assert_eq!(&straight[4..8], &[255, 0, 0, 128]);
        assert_eq!(&straight[8..12], &[20, 210, 40, 255]);
    }

    #[test]
    fn svg_token_substitution_and_rasterization_work() {
        let template = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16">
            <rect x="2" y="2" width="12" height="12" fill="{{BG}}" fill-opacity="{{ALPHA}}"/>
        </svg>"##;
        let hex = color_hex(Color::rgb(240, 80, 40));
        let alpha = color_alpha_str(Color::rgba(240, 80, 40, 255));
        let svg = apply_tokens(template, &[("BG", &hex), ("ALPHA", &alpha)]);
        assert!(!svg.contains("{{BG}}"));
        assert!(!svg.contains("{{ALPHA}}"));

        let rgba = render_svg_to_rgba(&svg, 16, 16, true).expect("svg rasterizes");
        assert_eq!(rgba.len(), 16 * 16 * 4);
        // Top-left corner stays transparent
        assert_eq!(&rgba[0..4], &[0, 0, 0, 0]);
        // Center pixel is the filled color
        let center_idx = (8 * 16 + 8) * 4;
        assert_eq!(&rgba[center_idx..center_idx + 4], &[240, 80, 40, 255]);
    }
}
