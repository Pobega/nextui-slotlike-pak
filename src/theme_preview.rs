use std::fs;
use std::path::{Path, PathBuf};

use image::RgbaImage;

use crate::cart_renderer::{
    disc_well_layout, render_cartridge_for_theme, render_disc_media_for_theme, MediaRenderVariant,
    PixelCanvas, RenderedCart,
};
use crate::config::AppearanceMode;
use crate::console_shapes::{
    cart_slot_clip_y, clamshell_layout, console_top_y_for_shape, project_clamshell_lid,
    render_clamshell_lid_under, render_clamshell_spindle_cap, render_console_back_for_shape,
    render_console_front_for_shape, seated_cart_bottom_y, CLAMSHELL_OPEN_ANGLE_DEG,
};
use crate::library::GameEntry;
use crate::media_style::{GameRegion, MediaStyle};
use crate::preview;
use crate::sdl::Color;
use crate::text::TextEngine;
use crate::theme::{
    render_backdrop, shelf_bottom_rule_rect, LayoutGeometry, LayoutMode, Theme, ThemeRegistry,
};
use crate::ui::draw::compute_idle_carousel_poses;

const PREVIEW_WIDTH: i32 = 720;
const PREVIEW_HEIGHT: i32 = 480;
const FOCUSED_INDEX: usize = 1;
const SAMPLE_STATUS: &str = "11:15  84%";

pub fn render_all_theme_screenshots(out_dir: &Path) -> Result<Vec<PathBuf>, String> {
    fs::create_dir_all(out_dir).map_err(|e| {
        format!(
            "failed to create theme output dir {}: {e}",
            out_dir.display()
        )
    })?;

    let default_text = TextEngine::load(None)?;
    let collection = preview::build_preview_library();
    let registry = ThemeRegistry::builtin_only();

    let focused_game = collection
        .games
        .get(FOCUSED_INDEX)
        .ok_or_else(|| "preview library missing focused game".to_string())?;
    let active_style = MediaStyle::for_game(focused_game);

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
            let canvas =
                render_theme_frame(text, &theme, &collection.games, FOCUSED_INDEX, active_style);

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

const CONSOLE_SAMPLES: &[(&str, &str, Option<GameRegion>)] = &[
    ("GBA", "Super Mario Advance", None),
    ("GB", "Tetris", None),
    ("GBC", "The Legend of Zelda Oracle of Seasons", None),
    ("SNES", "Chrono Trigger", None),
    ("SNES", "Donkey Kong Country 2", Some(GameRegion::Europe)),
    ("NES", "Super Mario Bros. 3", None),
    ("NES", "Super Mario Bros.", Some(GameRegion::Japan)),
    ("FDS", "The Legend of Zelda", None),
    ("N64", "The Legend of Zelda Ocarina of Time", None),
    ("MD", "Sonic the Hedgehog 2", None),
    ("MD", "Sonic the Hedgehog", Some(GameRegion::Japan)),
    ("32X", "Knuckles' Chaotix", None),
    ("SMS", "Phantasy Star", None),
    ("SMS", "Phantasy Star", Some(GameRegion::Japan)),
    ("GG", "Sonic Chaos", None),
    ("PCE", "Bonk's Adventure", None),
    ("PCE", "PC Genjin", Some(GameRegion::Japan)),
    ("NGP", "SNK vs. Capcom Match of the Millennium", None),
    ("WS", "Final Fantasy", None),
    ("A2600", "Pitfall!", None),
    ("MSX", "Metal Gear 2: Solid Snake", None),
    ("VB", "Virtual Boy Wario Land", None),
    ("NDS", "Mario Kart DS", None),
    ("PS", "Metal Gear Solid", None),
    ("DC", "Jet Set Radio", None),
    ("DC", "Shenmue", Some(GameRegion::Europe)),
    ("SEGACD", "Sonic CD", None),
    ("SEGACD", "Sonic CD", Some(GameRegion::Japan)),
    ("PSP", "Lumines", None),
    ("MVS", "Metal Slug 3", None),
    ("PICO", "Celeste Classic", None),
    ("SATURN", "Nights into Dreams", None),
    ("SATURN", "Radiant Silvergun", Some(GameRegion::Japan)),
];

pub fn render_all_console_screenshots(out_dir: &Path) -> Result<Vec<PathBuf>, String> {
    fs::create_dir_all(out_dir).map_err(|e| {
        format!(
            "failed to create console output dir {}: {e}",
            out_dir.display()
        )
    })?;

    let text = TextEngine::load(None)?;
    let registry = ThemeRegistry::builtin_only();
    let zen_light = registry
        .get(registry.find_index("single-zen"))
        .resolved_for_appearance(AppearanceMode::Light);
    let ink_dark = registry
        .get(registry.find_index("editorial-ink"))
        .resolved_for_appearance(AppearanceMode::Dark);

    let mut out_paths = Vec::with_capacity(CONSOLE_SAMPLES.len() + 2);
    let mut standard_tiles = Vec::with_capacity(CONSOLE_SAMPLES.len());
    let mut ink_tiles = Vec::with_capacity(CONSOLE_SAMPLES.len());

    for (idx, (tag, title, region)) in CONSOLE_SAMPLES.iter().enumerate() {
        let entry = make_console_sample_entry(tag, title, *region);
        let tile_std = render_console_closeup(&text, &zen_light, &entry);
        let suffix = region.map(|r| format!("_{}", r.code())).unwrap_or_default();
        let filename = format!("{:02}_{tag}{suffix}.png", idx + 1);
        let path = out_dir.join(filename);
        save_canvas_png(&tile_std, &path)?;
        out_paths.push(path);
        standard_tiles.push(tile_std);

        ink_tiles.push(render_console_closeup(&text, &ink_dark, &entry));
    }

    let sheet_std_path = out_dir.join("contact_sheet_consoles_standard.png");
    let sheet_std = compose_console_contact_sheet(&standard_tiles, zen_light.backdrop_bottom);
    save_canvas_png(&sheet_std, &sheet_std_path)?;
    out_paths.push(sheet_std_path);

    let sheet_ink_path = out_dir.join("contact_sheet_consoles_ink.png");
    let sheet_ink = compose_console_contact_sheet(&ink_tiles, ink_dark.backdrop_bottom);
    save_canvas_png(&sheet_ink, &sheet_ink_path)?;
    out_paths.push(sheet_ink_path);

    Ok(out_paths)
}

fn make_console_sample_entry(tag: &str, title: &str, region: Option<GameRegion>) -> GameEntry {
    GameEntry {
        id: format!("console-sample:{tag}:{region:?}"),
        title: title.to_string(),
        raw_name: format!("{title}.{tag}"),
        system_tag: tag.to_string(),
        system_name: tag.to_string(),
        rom_path: PathBuf::from("/tmp/sample.rom"),
        emu_path: PathBuf::from("/tmp/emu.sh"),
        boxart_path: None,
        rel_path: format!("/Roms/{tag}/{title}"),
        alias: None,
        region_override: region,
    }
}

fn render_console_closeup(text: &TextEngine, theme: &Theme, game: &GameEntry) -> PixelCanvas {
    const FRAME_W: i32 = 640;
    const FRAME_H: i32 = 480;
    const CROP_Y: i32 = 160;
    const CROP_H: i32 = FRAME_H - CROP_Y;

    let style = MediaStyle::for_game(game);
    let g = LayoutGeometry::new(FRAME_W, FRAME_H, theme.layout);
    let mut full = render_backdrop(
        g.width,
        g.height,
        theme,
        style.backdrop_color,
        style.accent_color,
    );

    let console_y = console_top_y_for_shape(&g, style.shape);
    if style.shape.has_clamshell_lid() {
        if let Some(clam) = clamshell_layout(&g, theme, style.shape) {
            let lid_under = render_clamshell_lid_under(g.width, g.height, theme, style.shape);
            let proj = project_clamshell_lid(&clam, CLAMSHELL_OPEN_ANGLE_DEG, 0.0);
            full.blit_canvas(&lid_under, proj.x.round() as i32, proj.y.round() as i32);

            let back = render_console_back_for_shape(g.width, g.height, theme, style.shape);
            full.blit_canvas(&back, 0, console_y);

            let disc = render_disc_media_for_theme(game, text, theme);
            let dst_w = clam.seated_disc_size;
            let dst_h = (clam.seated_disc_size * clam.flat_sy).max(2.0);
            let dst_x = clam.well_cx - dst_w * 0.5;
            let dst_y = clam.well_cy - dst_h * 0.5;
            blit_cart_rotated_clipped(
                &mut full, &disc, dst_x, dst_y, dst_w, dst_h, 0.0, 1.0, 1.0, FRAME_H,
            );

            let spindle = render_clamshell_spindle_cap(g.width, g.height, theme, style.shape);
            full.blit_canvas(
                &spindle,
                (clam.well_cx - spindle.width as f32 * 0.5).round() as i32,
                (clam.well_cy - spindle.height as f32 * 0.5).round() as i32,
            );

            let front = render_console_front_for_shape(g.width, g.height, theme, style.shape, true);
            full.blit_canvas(&front, 0, console_y);
        }
    } else {
        let back = render_console_back_for_shape(g.width, g.height, theme, style.shape);
        full.blit_canvas(&back, 0, console_y);

        let slot_clip_y = cart_slot_clip_y(&g, style.shape);
        if style.shape.is_disc_based() {
            let disc = render_disc_media_for_theme(game, text, theme);
            let layout = disc_well_layout(&style);
            let draw_h = (g.hero_h as f32) * style.shape.relative_scale();
            let disc_size = draw_h * layout.disc_size_norm * 1.08;
            let dst_x = (g.width as f32 - disc_size) * 0.5;
            let dst_y = g.console_slot_y as f32 - disc_size * 0.55;
            let angle = if style.shape.flips_on_insert() {
                180.0
            } else {
                0.0
            };
            blit_cart_rotated_clipped(
                &mut full,
                &disc,
                dst_x,
                dst_y,
                disc_size,
                disc_size,
                angle,
                1.0,
                1.0,
                slot_clip_y,
            );
        } else {
            let variant = if style.shape.flips_to_back_on_insert() {
                if theme.layout == LayoutMode::EditorialInk {
                    MediaRenderVariant::InkBack
                } else {
                    MediaRenderVariant::StandardBack
                }
            } else if theme.layout == LayoutMode::EditorialInk {
                MediaRenderVariant::InkColor
            } else {
                MediaRenderVariant::Standard
            };
            let cart = render_cartridge_for_theme(game, text, theme, variant);
            let draw_h = (g.hero_h as f32) * style.shape.relative_scale();
            let draw_w = draw_h * style.aspect_ratio;
            let target_bottom = seated_cart_bottom_y(&g, style.shape, draw_h);
            let dst_x = (g.width as f32 - draw_w) * 0.5;
            let dst_y = target_bottom - draw_h;
            let angle = if style.shape.flips_on_insert() {
                180.0
            } else {
                0.0
            };
            blit_cart_rotated_clipped(
                &mut full,
                &cart,
                dst_x,
                dst_y,
                draw_w,
                draw_h,
                angle,
                1.0,
                1.0,
                slot_clip_y,
            );
        }

        let front = render_console_front_for_shape(g.width, g.height, theme, style.shape, true);
        full.blit_canvas(&front, 0, console_y);
    }

    let mut cropped = PixelCanvas::new(FRAME_W, CROP_H);
    let src_start = (CROP_Y * FRAME_W * 4) as usize;
    cropped.data.copy_from_slice(&full.data[src_start..]);

    let tag_size = 16.0;
    let tag_w = text.measure_width(&game.system_tag, tag_size);
    let pill_w = tag_w + 18;
    let pill_h = text.line_height(tag_size) + 8;
    cropped.fill_stroke_rounded_rect(
        14,
        12,
        pill_w,
        pill_h,
        4.0,
        1.2,
        theme.pill_bg,
        theme.rule_color,
    );
    text.draw_on_canvas_centered(
        &mut cropped,
        &game.system_tag,
        14 + pill_w / 2,
        12 + (pill_h - text.line_height(tag_size)) / 2,
        tag_size,
        theme.pill_text,
    );

    cropped
}

fn compose_console_contact_sheet(tiles: &[PixelCanvas], bg_color: Color) -> PixelCanvas {
    const COLS: i32 = 5;
    const GAP: i32 = 16;
    let tile_w = tiles.first().map_or(640, |t| t.width);
    let tile_h = tiles.first().map_or(320, |t| t.height);
    let rows = ((tiles.len() as i32) + COLS - 1) / COLS;
    let width = GAP * (COLS + 1) + COLS * tile_w;
    let height = GAP * (rows + 1) + rows * tile_h;
    let mut sheet = PixelCanvas::new(width, height);
    sheet.fill_rect_blend(0, 0, width, height, bg_color);

    for (idx, tile) in tiles.iter().enumerate() {
        let col = (idx as i32) % COLS;
        let row = (idx as i32) / COLS;
        let x = GAP + col * (tile_w + GAP);
        let y = GAP + row * (tile_h + GAP);
        sheet.blit_canvas(tile, x, y);
    }

    sheet
}

fn save_canvas_png(canvas: &PixelCanvas, path: &Path) -> Result<(), String> {
    let img = RgbaImage::from_raw(
        canvas.width as u32,
        canvas.height as u32,
        canvas.data.clone(),
    )
    .ok_or_else(|| format!("invalid image buffer for {}", path.display()))?;
    img.save(path)
        .map_err(|e| format!("failed to save {}: {e}", path.display()))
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
    if let Some((x, y, w, h)) = shelf_bottom_rule_rect(&g, theme) {
        canvas.fill_rect_blend(x, y, w, h, theme.rule_color);
    }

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
    let top_y = ((g.header_h - text.line_height(g.status_size)) / 2).max(10);

    let sw = text.measure_width(SAMPLE_STATUS, g.status_size);
    text.draw_on_canvas(
        canvas,
        SAMPLE_STATUS,
        g.width - g.pad_x - sw,
        top_y,
        g.status_size,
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
    let poses = compute_idle_carousel_poses(g, games, focused_idx, focused_idx as f32, 0.0, theme);

    for pose in poses {
        let game = &games[pose.idx];
        let dst_y = pose.bottom_y - pose.draw_h;
        let dst_x = pose.cx - pose.draw_w * 0.5;

        if pose.shadow_alpha > 0.01
            && (theme.layout != LayoutMode::CardFan || pose.idx == focused_idx)
        {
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
    let left_col = theme
        .text_muted
        .with_alpha(if focused_idx > 0 { 96 } else { 32 });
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

fn draw_line_canvas(canvas: &mut PixelCanvas, x0: i32, y0: i32, x1: i32, y1: i32, col: Color) {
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
    let max_y = canvas.height;
    blit_cart_rotated_clipped(
        canvas, src, dst_x, dst_y, dst_w, dst_h, angle_deg, alpha_f, tint_f, max_y,
    );
}

#[allow(clippy::too_many_arguments)]
fn blit_cart_rotated_clipped(
    canvas: &mut PixelCanvas,
    src: &RenderedCart,
    dst_x: f32,
    dst_y: f32,
    dst_w: f32,
    dst_h: f32,
    angle_deg: f32,
    alpha_f: f32,
    tint_f: f32,
    clip_max_y: i32,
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
    let y1 = ((dst_y + dst_h).ceil() as i32 + pad)
        .min(canvas.height)
        .min(clip_max_y);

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
                            canvas.fill_rounded_rect(x, g.dots_y - 3, active_w, 6, 3.0, active_col);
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
