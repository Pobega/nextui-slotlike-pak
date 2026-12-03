use std::fs;
use std::path::{Path, PathBuf};

use image::RgbaImage;

use crate::cart_renderer::{render_cartridge_for_theme, PixelCanvas, RenderedCart};
use crate::config::AppearanceMode;
use crate::library::GameEntry;
use crate::media_style::MediaStyle;
use crate::preview;
use crate::sdl::Color;
use crate::text::TextEngine;
use crate::theme::{render_backdrop, LayoutGeometry, LayoutMode, Theme, ThemeRegistry};
use crate::ui::draw::compute_idle_carousel_poses;

const PREVIEW_WIDTH: i32 = 720;
const PREVIEW_HEIGHT: i32 = 480;
const FOCUSED_INDEX: usize = 1;
const SAMPLE_STATUS: &str = "11:15  84%";

pub fn render_all_theme_screenshots(out_dir: &Path) -> Result<Vec<PathBuf>, String> {
    fs::create_dir_all(out_dir)
        .map_err(|e| format!("failed to create theme output dir {}: {e}", out_dir.display()))?;

    let default_text = TextEngine::load(None)?;
    let collection = preview::build_preview_library();
    let registry = ThemeRegistry::builtin_only();

    let focused_game = collection
        .games
        .get(FOCUSED_INDEX)
        .ok_or_else(|| "preview library missing focused game".to_string())?;
    let active_style = MediaStyle::for_system(&focused_game.system_tag, &focused_game.title);

    let mut out_paths = Vec::with_capacity(registry.len() * 2);
    for (idx, base_theme) in registry.themes().iter().enumerate() {
        let custom_text = base_theme
            .font_path()
            .and_then(|p| TextEngine::load(Some(&p)).ok());
        let text = custom_text.as_ref().unwrap_or(&default_text);

        for (mode, suffix) in [
            (AppearanceMode::Light, "light"),
            (AppearanceMode::Dark, "dark"),
        ] {
            let theme = base_theme.resolved_for_appearance(mode);
            let canvas = render_theme_frame(
                text,
                &theme,
                &collection.games,
                FOCUSED_INDEX,
                active_style,
            );

            let filename = format!("{:02}_{}_{}.png", idx + 1, theme.id, suffix);
            let path = out_dir.join(filename);
            let img = RgbaImage::from_raw(canvas.width as u32, canvas.height as u32, canvas.data)
                .ok_or_else(|| format!("invalid frame buffer for {}_{}", theme.id, suffix))?;
            img.save(&path)
                .map_err(|e| format!("failed to save {}: {e}", path.display()))?;
            out_paths.push(path);
        }
    }

    Ok(out_paths)
}

fn render_theme_frame(
    text: &TextEngine,
    theme: &Theme,
    games: &[GameEntry],
    focused_idx: usize,
    active_style: MediaStyle,
) -> PixelCanvas {
    let g = LayoutGeometry::new(PREVIEW_WIDTH, PREVIEW_HEIGHT, theme.layout);
    let mut canvas = render_backdrop(
        g.width,
        g.height,
        theme,
        active_style.backdrop_color,
        active_style.accent_color,
    );

    draw_canvas_header(&mut canvas, text, &g, theme);
    draw_canvas_carousel(&mut canvas, text, &g, games, focused_idx, theme);

    if let Some(game) = games.get(focused_idx) {
        draw_canvas_focus_caption(&mut canvas, text, &g, game, focused_idx, games.len(), theme);
    }

    canvas
}

fn draw_canvas_header(
    canvas: &mut PixelCanvas,
    text: &TextEngine,
    g: &LayoutGeometry,
    theme: &Theme,
) {
    let top_y = ((g.header_h - text.line_height(g.hint_size)) / 2).max(10);

    if theme.layout == LayoutMode::HifiGeometric {
        let brand_y = ((g.header_h - text.line_height(g.sub_size)) / 2).max(10);
        text.draw_on_canvas(
            canvas,
            "SLOTLIKE",
            g.pad_x,
            brand_y,
            g.sub_size,
            theme.text_primary,
        );
    }

    let sw = text.measure_width(SAMPLE_STATUS, g.hint_size);
    text.draw_on_canvas(
        canvas,
        SAMPLE_STATUS,
        g.width - g.pad_x - sw,
        top_y,
        g.hint_size,
        theme.text_muted,
    );
}

fn draw_canvas_carousel(
    canvas: &mut PixelCanvas,
    text: &TextEngine,
    g: &LayoutGeometry,
    games: &[GameEntry],
    focused_idx: usize,
    theme: &Theme,
) {
    let poses =
        compute_idle_carousel_poses(g, games, focused_idx, focused_idx as f32, 0.0, theme);

    for pose in poses {
        let game = &games[pose.idx];
        let dst_y = pose.bottom_y - pose.draw_h;
        let dst_x = pose.cx - pose.draw_w * 0.5;

        if pose.shadow_alpha > 0.01 && (theme.layout != LayoutMode::CardFan || pose.idx == focused_idx) {
            draw_canvas_contact_shadow(
                canvas,
                pose.cx as i32,
                pose.bottom_y as i32 + 1,
                (pose.draw_w * 0.84) as i32,
                pose.shadow_alpha,
            );
        }

        let cart = render_cartridge_for_theme(game, text, theme, pose.variant);
        blit_cart_rotated(
            canvas,
            &cart,
            dst_x,
            dst_y,
            pose.draw_w,
            pose.draw_h,
            pose.angle_deg,
            pose.alpha,
            pose.tint,
        );
    }

    if theme.layout == LayoutMode::SingleHero && games.len() > 1 {
        draw_canvas_chevrons(canvas, g, focused_idx, games.len(), theme);
    }
}

fn draw_canvas_chevrons(
    canvas: &mut PixelCanvas,
    g: &LayoutGeometry,
    focused_idx: usize,
    total: usize,
    theme: &Theme,
) {
    let cy = (g.hero_resting_bottom - g.hero_h as f32 * 0.5).round() as i32;
    let size = 9;
    let left_col = theme.text_muted.with_alpha(if focused_idx > 0 { 96 } else { 32 });
    let right_col = theme
        .text_muted
        .with_alpha(if focused_idx + 1 < total { 96 } else { 32 });

    let lx = g.pad_x + 4;
    draw_line_canvas(canvas, lx + size, cy - size, lx, cy, left_col);
    draw_line_canvas(canvas, lx, cy, lx + size, cy + size, left_col);

    let rx = g.width - g.pad_x - 4;
    draw_line_canvas(canvas, rx - size, cy - size, rx, cy, right_col);
    draw_line_canvas(canvas, rx, cy, rx - size, cy + size, right_col);
}

fn draw_line_canvas(
    canvas: &mut PixelCanvas,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    col: Color,
) {
    let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let px = (x0 as f32 + (x1 - x0) as f32 * t).round() as i32;
        let py = (y0 as f32 + (y1 - y0) as f32 * t).round() as i32;
        canvas.blend_px(px, py, col);
    }
}

fn draw_canvas_contact_shadow(
    canvas: &mut PixelCanvas,
    cx: i32,
    y: i32,
    w: i32,
    shadow_alpha: f32,
) {
    let base_alpha = (shadow_alpha * 64.0).clamp(0.0, 160.0);
    if base_alpha < 1.0 {
        return;
    }
    canvas.fill_rounded_rect(
        cx - w / 2,
        y - 2,
        w,
        6,
        3.0,
        Color::rgba(0, 0, 0, (base_alpha * 0.45) as u8),
    );
    canvas.fill_rounded_rect(
        cx - (w * 3) / 8,
        y - 1,
        (w * 3) / 4,
        4,
        2.0,
        Color::rgba(0, 0, 0, base_alpha as u8),
    );
}

#[allow(clippy::too_many_arguments)]
fn blit_cart_rotated(
    canvas: &mut PixelCanvas,
    src: &RenderedCart,
    dst_x: f32,
    dst_y: f32,
    dst_w: f32,
    dst_h: f32,
    angle_deg: f32,
    alpha_f: f32,
    tint_f: f32,
) {
    if src.width <= 0 || src.height <= 0 || dst_w <= 1.0 || dst_h <= 1.0 {
        return;
    }
    let cx = dst_x + dst_w * 0.5;
    let cy = dst_y + dst_h * 0.5;
    let rad = (-angle_deg).to_radians();
    let cos_a = rad.cos();
    let sin_a = rad.sin();

    let pad = 28;
    let x0 = ((dst_x.floor() as i32) - pad).max(0);
    let y0 = ((dst_y.floor() as i32) - pad).max(0);
    let x1 = ((dst_x + dst_w).ceil() as i32 + pad).min(canvas.width);
    let y1 = ((dst_y + dst_h).ceil() as i32 + pad).min(canvas.height);

    for py in y0..y1 {
        for px in x0..x1 {
            let rx = (px as f32 + 0.5) - cx;
            let ry = (py as f32 + 0.5) - cy;
            let lx = rx * cos_a - ry * sin_a + dst_w * 0.5;
            let ly = rx * sin_a + ry * cos_a + dst_h * 0.5;
            if lx < 0.0 || ly < 0.0 || lx >= dst_w || ly >= dst_h {
                continue;
            }
            let sx = (lx / dst_w) * (src.width - 1) as f32;
            let sy = (ly / dst_h) * (src.height - 1) as f32;
            let sampled = sample_bilinear_cart(src, sx, sy);
            if sampled.a == 0 {
                continue;
            }
            let r = (sampled.r as f32 * tint_f).round().clamp(0.0, 255.0) as u8;
            let g = (sampled.g as f32 * tint_f).round().clamp(0.0, 255.0) as u8;
            let b = (sampled.b as f32 * tint_f).round().clamp(0.0, 255.0) as u8;
            let a = (sampled.a as f32 * alpha_f).round().clamp(0.0, 255.0) as u8;
            canvas.blend_px(px, py, Color::rgba(r, g, b, a));
        }
    }
}

fn sample_bilinear_cart(src: &RenderedCart, x: f32, y: f32) -> Color {
    let w = src.width as usize;
    let h = src.height as usize;
    let x0 = (x.floor() as usize).min(w - 1);
    let y0 = (y.floor() as usize).min(h - 1);
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;

    let read = |px: usize, py: usize| -> Color {
        let idx = (py * w + px) * 4;
        Color::rgba(
            src.rgba[idx],
            src.rgba[idx + 1],
            src.rgba[idx + 2],
            src.rgba[idx + 3],
        )
    };

    let top = read(x0, y0).lerp(read(x1, y0), fx);
    let bot = read(x0, y1).lerp(read(x1, y1), fx);
    top.lerp(bot, fy)
}

fn draw_canvas_focus_caption(
    canvas: &mut PixelCanvas,
    text: &TextEngine,
    g: &LayoutGeometry,
    game: &GameEntry,
    focused_idx: usize,
    total_games: usize,
    theme: &Theme,
) {
    let tag_size = (g.sub_size * 0.80).clamp(14.0, 20.0);
    let tag_text = game.system_tag.as_str();
    let tag_tw = text.measure_width(tag_text, tag_size);
    let pill_w = tag_tw + 16;
    let pill_h = (text.line_height(tag_size) + 6).max(20);
    let pill_y = g.caption_y + (text.line_height(g.title_size) - pill_h) / 2;

    match theme.layout {
        LayoutMode::SingleHero | LayoutMode::CardFan => {
            let max_title_w = g.width - g.pad_x * 2 - pill_w - 14;
            let title = text.truncate_to_width(&game.title, g.title_size, max_title_w);
            let title_w = text.measure_width(&title, g.title_size);
            let total_w = title_w + 12 + pill_w;
            let start_x = (g.width - total_w) / 2;

            text.draw_on_canvas(
                canvas,
                &title,
                start_x,
                g.caption_y,
                g.title_size,
                theme.text_primary,
            );

            let pill_x = start_x + title_w + 12;
            canvas.fill_rounded_rect(pill_x, pill_y, pill_w, pill_h, 6.0, theme.pill_bg);
            text.draw_on_canvas_centered(
                canvas,
                tag_text,
                pill_x + pill_w / 2,
                pill_y + (pill_h - text.line_height(tag_size)) / 2,
                tag_size,
                theme.pill_text,
            );

            if total_games > 1 {
                if theme.layout == LayoutMode::CardFan {
                    let active_w = 22;
                    let dot_d = 6;
                    let gap = 10;
                    let row_w = active_w
                        + (total_games as i32 - 1) * dot_d
                        + (total_games as i32 - 1) * gap;
                    let mut x = g.width / 2 - row_w / 2;
                    let active_col = theme.accent_override.unwrap_or(theme.text_primary);
                    for i in 0..total_games {
                        if i == focused_idx {
                            canvas.fill_rounded_rect(
                                x,
                                g.dots_y - 3,
                                active_w,
                                6,
                                3.0,
                                active_col,
                            );
                            x += active_w + gap;
                        } else {
                            canvas.fill_circle(
                                (x + dot_d / 2) as f32,
                                g.dots_y as f32,
                                dot_d as f32 * 0.5,
                                theme.text_muted.with_alpha(115),
                            );
                            x += dot_d + gap;
                        }
                    }
                } else {
                    let spacing = 16;
                    let row_w = (total_games as i32 - 1) * spacing;
                    let start_x = g.width / 2 - row_w / 2;
                    for i in 0..total_games {
                        let cx = (start_x + i as i32 * spacing) as f32;
                        if i == focused_idx {
                            canvas.fill_circle(cx, g.dots_y as f32, 4.0, theme.text_primary);
                        } else {
                            canvas.fill_circle(
                                cx,
                                g.dots_y as f32,
                                3.0,
                                theme.text_muted.with_alpha(110),
                            );
                        }
                    }
                }
            }
        }
        LayoutMode::EditorialInk => {
            let counter = format!("{:02}/{:02}", focused_idx + 1, total_games.max(1));
            let cw = text.measure_width(&counter, g.sub_size);
            let max_title_w = g.width - g.pad_x * 2 - cw - pill_w - 28;
            let upper_title = game.title.to_ascii_uppercase();
            let title = text.truncate_to_width(&upper_title, g.title_size, max_title_w);
            let title_w = text.measure_width(&title, g.title_size);

            text.draw_on_canvas(
                canvas,
                &title,
                g.pad_x,
                g.caption_y,
                g.title_size,
                theme.text_primary,
            );

            let pill_x = g.pad_x + title_w + 12;
            canvas.fill_stroke_rounded_rect(
                pill_x,
                pill_y,
                pill_w,
                pill_h,
                0.0,
                1.2,
                theme.pill_bg,
                theme.rule_color,
            );
            text.draw_on_canvas_centered(
                canvas,
                tag_text,
                pill_x + pill_w / 2,
                pill_y + (pill_h - text.line_height(tag_size)) / 2,
                tag_size,
                theme.pill_text,
            );

            let counter_y =
                g.caption_y + (text.line_height(g.title_size) - text.line_height(g.sub_size)) / 2;
            text.draw_on_canvas(
                canvas,
                &counter,
                g.width - g.pad_x - cw,
                counter_y,
                g.sub_size,
                theme.text_primary,
            );
        }
        LayoutMode::HifiGeometric => {
            let counter = format!("{:02} / {:02}", focused_idx + 1, total_games.max(1));
            let cw = text.measure_width(&counter, g.sub_size);
            let max_title_w = g.width - g.pad_x * 2 - cw - pill_w - 28;
            let title = text.truncate_to_width(&game.title, g.title_size, max_title_w);
            let title_w = text.measure_width(&title, g.title_size);

            text.draw_on_canvas(
                canvas,
                &title,
                g.pad_x,
                g.caption_y,
                g.title_size,
                theme.text_primary,
            );

            let pill_x = g.pad_x + title_w + 12;
            canvas.fill_rounded_rect(pill_x, pill_y, pill_w, pill_h, 6.0, theme.pill_bg);
            text.draw_on_canvas_centered(
                canvas,
                tag_text,
                pill_x + pill_w / 2,
                pill_y + (pill_h - text.line_height(tag_size)) / 2,
                tag_size,
                theme.pill_text,
            );

            let counter_y =
                g.caption_y + (text.line_height(g.title_size) - text.line_height(g.sub_size)) / 2;
            text.draw_on_canvas(
                canvas,
                &counter,
                g.width - g.pad_x - cw,
                counter_y,
                g.sub_size,
                theme.text_muted,
            );
        }
    }
}
