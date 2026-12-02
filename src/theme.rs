use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::cart_renderer::{load_image_rgba, shift_color, PixelCanvas};
use crate::config::NextUiPaths;
use crate::media_style::MediaShape;
use crate::sdl::Color;

const BUILTIN_THEMES: &[(&str, &str)] = &[
    ("single-zen", include_str!("../themes/single-zen/theme.cfg")),
    ("editorial-ink", include_str!("../themes/editorial-ink/theme.cfg")),
    (
        "hifi-geometric",
        include_str!("../themes/hifi-geometric/theme.cfg"),
    ),
    ("card-fan", include_str!("../themes/card-fan/theme.cfg")),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LayoutMode {
    SingleHero,
    EditorialInk,
    HifiGeometric,
    CardFan,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackdropPattern {
    Smooth,
    DotGrid,
    Scanlines,
    PaperGrain,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LabelRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub layout: LayoutMode,
    pub is_light: bool,
    pub asset_dir: Option<PathBuf>,
    pub backdrop_top: Color,
    pub backdrop_bottom: Color,
    pub backdrop_pattern: BackdropPattern,
    pub system_tint_strength: f32,
    pub spotlight_color: Option<Color>,
    pub spotlight_alpha: u8,
    pub text_primary: Color,
    pub text_muted: Color,
    pub accent_override: Option<Color>,
    pub led_color: Color,
    pub rule_color: Color,
    pub pill_bg: Color,
    pub pill_text: Color,
    pub console_body: Color,
    pub console_slot: Color,
    pub console_outline: Color,
    pub overlay_bg: Color,
    pub overlay_border: Color,
    pub overlay_scrim: Color,
    pub shadow_strength: f32,
    pub cart_scale_boost: f32,
    pub card_spacing: Option<f32>,
    pub fan_angle_deg: f32,
    pub fan_arc_drop: f32,
    pub media_labels: HashMap<String, LabelRect>,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            id: "single-zen".to_string(),
            name: "Single Hero Zen".to_string(),
            layout: LayoutMode::SingleHero,
            is_light: true,
            asset_dir: None,
            backdrop_top: Color::rgb(243, 241, 235),
            backdrop_bottom: Color::rgb(236, 233, 224),
            backdrop_pattern: BackdropPattern::Smooth,
            system_tint_strength: 0.04,
            spotlight_color: Some(Color::rgb(255, 255, 255)),
            spotlight_alpha: 24,
            text_primary: Color::rgb(28, 30, 34),
            text_muted: Color::rgb(120, 118, 112),
            accent_override: Some(Color::rgb(76, 217, 100)),
            led_color: Color::rgb(76, 217, 100),
            rule_color: Color::rgb(220, 216, 206),
            pill_bg: Color::rgb(228, 225, 216),
            pill_text: Color::rgb(78, 76, 70),
            console_body: Color::rgb(43, 45, 50),
            console_slot: Color::rgb(17, 19, 23),
            console_outline: Color::rgb(69, 72, 80),
            overlay_bg: Color::rgb(250, 248, 244),
            overlay_border: Color::rgb(216, 212, 201),
            overlay_scrim: Color::rgba(28, 30, 34, 136),
            shadow_strength: 0.85,
            cart_scale_boost: 1.02,
            card_spacing: None,
            fan_angle_deg: 6.0,
            fan_arc_drop: 18.0,
            media_labels: HashMap::new(),
        }
    }
}

impl Theme {
    pub fn parse_cfg(id: &str, raw: &str) -> Self {
        Self::parse_cfg_with_dir(id, raw, None)
    }

    pub fn parse_cfg_with_dir(id: &str, raw: &str, asset_dir: Option<PathBuf>) -> Self {
        let mut theme = Self {
            id: id.to_string(),
            name: title_from_id(id),
            asset_dir,
            ..Self::default()
        };

        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let Some((raw_key, raw_val)) = trimmed.split_once('=') else {
                continue;
            };
            let key = raw_key.trim();
            let val = raw_val.trim();
            if val.is_empty() {
                continue;
            }

            if let Some(media_key) = parse_media_label_key(key) {
                if let Some(rect) = parse_label_rect(val) {
                    theme.media_labels.insert(media_key, rect);
                }
                continue;
            }

            match key {
                "name" => theme.name = val.to_string(),
                "layout" => theme.layout = parse_layout(val),
                "is_light" => theme.is_light = parse_bool(val, theme.is_light),
                "backdrop_top" => assign_color(&mut theme.backdrop_top, val),
                "backdrop_bottom" => assign_color(&mut theme.backdrop_bottom, val),
                "backdrop_pattern" => theme.backdrop_pattern = parse_pattern(val),
                "system_tint_strength" => {
                    if let Ok(v) = val.parse::<f32>() {
                        theme.system_tint_strength = v.clamp(0.0, 1.0);
                    }
                }
                "spotlight_color" => {
                    if val.eq_ignore_ascii_case("none") || val.eq_ignore_ascii_case("system") {
                        theme.spotlight_color = None;
                    } else if let Some(c) = parse_hex_color(val) {
                        theme.spotlight_color = Some(c);
                    }
                }
                "spotlight_alpha" => {
                    if let Ok(v) = val.parse::<u8>() {
                        theme.spotlight_alpha = v;
                    }
                }
                "text_primary" => assign_color(&mut theme.text_primary, val),
                "text_muted" => assign_color(&mut theme.text_muted, val),
                "accent_override" => {
                    if val.eq_ignore_ascii_case("none") || val.eq_ignore_ascii_case("system") {
                        theme.accent_override = None;
                    } else if let Some(c) = parse_hex_color(val) {
                        theme.accent_override = Some(c);
                    }
                }
                "led_color" => assign_color(&mut theme.led_color, val),
                "rule_color" => assign_color(&mut theme.rule_color, val),
                "pill_bg" => assign_color(&mut theme.pill_bg, val),
                "pill_text" => assign_color(&mut theme.pill_text, val),
                "console_body" => assign_color(&mut theme.console_body, val),
                "console_slot" => assign_color(&mut theme.console_slot, val),
                "console_outline" => assign_color(&mut theme.console_outline, val),
                "overlay_bg" => assign_color(&mut theme.overlay_bg, val),
                "overlay_border" => assign_color(&mut theme.overlay_border, val),
                "overlay_scrim" => assign_color(&mut theme.overlay_scrim, val),
                "shadow_strength" => {
                    if let Ok(v) = val.parse::<f32>() {
                        theme.shadow_strength = v.clamp(0.0, 2.0);
                    }
                }
                "cart_scale_boost" => {
                    if let Ok(v) = val.parse::<f32>() {
                        theme.cart_scale_boost = v.clamp(0.85, 1.25);
                    }
                }
                "card_spacing" => {
                    if let Ok(v) = val.parse::<f32>() {
                        theme.card_spacing = Some(v.clamp(-0.20, 0.35));
                    }
                }
                "fan_angle_deg" => {
                    if let Ok(v) = val.parse::<f32>() {
                        theme.fan_angle_deg = v.clamp(0.0, 24.0);
                    }
                }
                "fan_arc_drop" => {
                    if let Ok(v) = val.parse::<f32>() {
                        theme.fan_arc_drop = v.clamp(0.0, 64.0);
                    }
                }
                _ => {}
            }
        }
        theme
    }

    pub fn resolved_accent(&self, system_accent: Color) -> Color {
        self.accent_override.unwrap_or(system_accent)
    }

    pub fn backdrop_image_path(&self) -> Option<PathBuf> {
        self.asset_file("backdrop.png")
    }

    pub fn console_back_path(&self) -> Option<PathBuf> {
        self.asset_file("console_back.png")
    }

    pub fn console_front_path(&self) -> Option<PathBuf> {
        self.asset_file("console_front.png")
    }

    pub fn font_path(&self) -> Option<PathBuf> {
        self.asset_file("font.ttf")
    }

    pub fn media_override_path(&self, tag: &str, shape: MediaShape) -> Option<PathBuf> {
        let lower_tag = tag.trim().to_ascii_lowercase();
        if !lower_tag.is_empty() {
            if let Some(p) = self.asset_file(&format!("media/{lower_tag}.png")) {
                return Some(p);
            }
        }
        self.asset_file(&format!("media/{}.png", shape_media_fallback_key(shape)))
    }

    pub fn disc_tray_override_path(&self) -> Option<PathBuf> {
        self.asset_file("media/jewel_tray.png")
    }

    pub fn disc_overlay_path(&self) -> Option<PathBuf> {
        self.asset_file("media/disc_overlay.png")
    }

    pub fn media_label_rect(&self, tag: &str, shape: MediaShape) -> Option<LabelRect> {
        let lower_tag = tag.trim().to_ascii_lowercase();
        if let Some(rect) = self.media_labels.get(&lower_tag) {
            return Some(*rect);
        }
        self.media_labels
            .get(shape_media_fallback_key(shape))
            .copied()
    }

    fn asset_file(&self, rel: &str) -> Option<PathBuf> {
        let dir = self.asset_dir.as_ref()?;
        let path = dir.join(rel);
        path.is_file().then_some(path)
    }
}

fn shape_media_fallback_key(shape: MediaShape) -> &'static str {
    match shape {
        MediaShape::JewelCase | MediaShape::UmdCase => "jewel_case",
        MediaShape::GameBoyAdvance
        | MediaShape::Famicom
        | MediaShape::Snes
        | MediaShape::N64
        | MediaShape::Genesis => "cart_wide",
        _ => "cart_tall",
    }
}

pub struct ThemeRegistry {
    themes: Vec<Theme>,
}

impl ThemeRegistry {
    pub fn load(paths: &NextUiPaths) -> Self {
        let mut themes: Vec<Theme> = BUILTIN_THEMES
            .iter()
            .map(|(id, raw)| Theme::parse_cfg(id, raw))
            .collect();

        load_dir_themes(&mut themes, &paths.pak_dir.join("themes"));
        load_dir_themes(&mut themes, &paths.user_themes_dir());

        Self { themes }
    }

    pub fn builtin_only() -> Self {
        let themes = BUILTIN_THEMES
            .iter()
            .map(|(id, raw)| Theme::parse_cfg(id, raw))
            .collect();
        Self { themes }
    }

    pub fn find_index(&self, id: &str) -> usize {
        self.themes
            .iter()
            .position(|t| t.id.eq_ignore_ascii_case(id))
            .unwrap_or(0)
    }

    pub fn get(&self, idx: usize) -> &Theme {
        self.themes.get(idx).unwrap_or(&self.themes[0])
    }

    pub fn len(&self) -> usize {
        self.themes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.themes.is_empty()
    }

    pub fn themes(&self) -> &[Theme] {
        &self.themes
    }
}

fn load_dir_themes(themes: &mut Vec<Theme>, dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    let mut standalone_cfgs = Vec::new();
    let mut folder_packs = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("cfg"))
        {
            standalone_cfgs.push(path);
        } else if path.is_dir() && path.join("theme.cfg").is_file() {
            folder_packs.push(path);
        }
    }

    standalone_cfgs.sort();
    folder_packs.sort();

    for path in standalone_cfgs {
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        upsert_theme(themes, Theme::parse_cfg_with_dir(stem, &raw, None));
    }

    for folder in folder_packs {
        let Some(dir_id) = folder.file_name().and_then(|s| s.to_str()).map(str::to_string) else {
            continue;
        };
        let Ok(raw) = fs::read_to_string(folder.join("theme.cfg")) else {
            continue;
        };
        upsert_theme(themes, Theme::parse_cfg_with_dir(&dir_id, &raw, Some(folder)));
    }
}

fn upsert_theme(themes: &mut Vec<Theme>, parsed: Theme) {
    if let Some(pos) = themes
        .iter()
        .position(|t| t.id.eq_ignore_ascii_case(&parsed.id))
    {
        themes[pos] = parsed;
    } else {
        themes.push(parsed);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LayoutGeometry {
    pub width: i32,
    pub height: i32,
    pub pad_x: i32,
    pub header_h: i32,
    pub hero_h: i32,
    pub hero_resting_bottom: f32,
    pub caption_y: i32,
    pub dots_y: i32,
    pub rule_top_y: Option<i32>,
    pub rule_bottom_y: Option<i32>,
    pub console_x: i32,
    pub console_y: i32,
    pub console_w: i32,
    pub console_h: i32,
    pub console_slot_y: i32,
    pub title_size: f32,
    pub sub_size: f32,
    pub hint_size: f32,
}

impl LayoutGeometry {
    pub fn new(width: i32, height: i32, layout: LayoutMode) -> Self {
        let w = width.max(320) as f32;
        let h = height.max(240) as f32;
        let pad_x = (w * 0.039).round() as i32;
        let title_size = (h * 0.044).clamp(17.0, 28.0);
        let sub_size = (h * 0.028).clamp(12.0, 18.0);
        let hint_size = (h * 0.026).clamp(11.5, 16.0);

        match layout {
            LayoutMode::SingleHero => {
                let console_h = (h * 0.125).round().clamp(48.0, 78.0) as i32;
                let console_w = (w * 0.48).round() as i32;
                let console_x = (width - console_w) / 2;
                let console_y = height - console_h;
                let slot_offset = (console_h * 30 / 100).max(12);
                Self {
                    width,
                    height,
                    pad_x,
                    header_h: (h * 0.10).round() as i32,
                    hero_h: (h * 0.47).round().clamp(160.0, 310.0) as i32,
                    hero_resting_bottom: (h * 0.625).round(),
                    caption_y: (h * 0.675).round() as i32,
                    dots_y: (h * 0.775).round() as i32,
                    rule_top_y: None,
                    rule_bottom_y: None,
                    console_x,
                    console_y,
                    console_w,
                    console_h,
                    console_slot_y: console_y + slot_offset,
                    title_size,
                    sub_size,
                    hint_size,
                }
            }
            LayoutMode::EditorialInk => {
                let console_h = (h * 0.195).round().clamp(72.0, 120.0) as i32;
                let console_w = (w * 0.46).round() as i32;
                let console_x = (width - console_w) / 2;
                let console_y = height - console_h;
                let slot_offset = (console_h * 32 / 100).max(20);
                Self {
                    width,
                    height,
                    pad_x,
                    header_h: (h * 0.095).round() as i32,
                    hero_h: (h * 0.44).round().clamp(150.0, 290.0) as i32,
                    hero_resting_bottom: (h * 0.605).round(),
                    caption_y: (h * 0.68).round() as i32,
                    dots_y: 0,
                    rule_top_y: None,
                    rule_bottom_y: Some((h * 0.65).round() as i32),
                    console_x,
                    console_y,
                    console_w,
                    console_h,
                    console_slot_y: console_y + slot_offset,
                    title_size,
                    sub_size,
                    hint_size,
                }
            }
            LayoutMode::HifiGeometric => {
                let header_h = (h * 0.10).round() as i32;
                let console_h = (h * 0.115).round().clamp(46.0, 72.0) as i32;
                let console_w = width - pad_x;
                let console_x = pad_x / 2;
                let console_y = height - console_h;
                let slot_offset = (console_h * 28 / 100).max(12);
                Self {
                    width,
                    height,
                    pad_x,
                    header_h,
                    hero_h: (h * 0.47).round().clamp(160.0, 310.0) as i32,
                    hero_resting_bottom: (h * 0.685).round(),
                    caption_y: (h * 0.79).round() as i32,
                    dots_y: 0,
                    rule_top_y: Some(header_h),
                    rule_bottom_y: Some((h * 0.765).round() as i32),
                    console_x,
                    console_y,
                    console_w,
                    console_h,
                    console_slot_y: console_y + slot_offset,
                    title_size,
                    sub_size,
                    hint_size,
                }
            }
            LayoutMode::CardFan => {
                let console_h = (h * 0.10).round().clamp(40.0, 68.0) as i32;
                let console_w = (w * 0.50).round() as i32;
                let console_x = (width - console_w) / 2;
                let console_y = height - console_h;
                let slot_offset = (console_h * 30 / 100).max(11);
                Self {
                    width,
                    height,
                    pad_x,
                    header_h: (h * 0.10).round() as i32,
                    hero_h: (h * 0.44).round().clamp(150.0, 290.0) as i32,
                    hero_resting_bottom: (h * 0.585).round(),
                    caption_y: (h * 0.705).round() as i32,
                    dots_y: (h * 0.795).round() as i32,
                    rule_top_y: None,
                    rule_bottom_y: None,
                    console_x,
                    console_y,
                    console_w,
                    console_h,
                    console_slot_y: console_y + slot_offset,
                    title_size,
                    sub_size,
                    hint_size,
                }
            }
        }
    }
}

pub fn render_backdrop(
    width: i32,
    height: i32,
    theme: &Theme,
    system_bg: Color,
    system_accent: Color,
) -> PixelCanvas {
    let w = width.max(1);
    let h = height.max(1);
    let mut canvas = PixelCanvas::new(w, h);
    let g = LayoutGeometry::new(w, h, theme.layout);

    let custom_loaded = theme
        .backdrop_image_path()
        .as_deref()
        .and_then(load_image_rgba);

    if let Some((rgba, sw, sh)) = custom_loaded {
        canvas.blit_cover_canvas(&rgba, sw, sh, 0, 0, w, h);
    } else {
        render_procedural_backdrop(&mut canvas, &g, theme, system_bg, system_accent);
    }

    draw_layout_rules(&mut canvas, &g, theme);
    canvas
}

fn render_procedural_backdrop(
    canvas: &mut PixelCanvas,
    g: &LayoutGeometry,
    theme: &Theme,
    system_bg: Color,
    system_accent: Color,
) {
    let w = g.width;
    let h = g.height;
    let top = theme.backdrop_top.lerp(system_bg, theme.system_tint_strength);
    let bottom = theme
        .backdrop_bottom
        .lerp(system_bg, theme.system_tint_strength);
    let spot_color = theme.spotlight_color.unwrap_or(system_accent);

    let spot_cx = w as f32 * 0.5;
    let spot_cy = g.hero_resting_bottom - g.hero_h as f32 * 0.48;
    let spot_rx = (w as f32 * 0.42).max(1.0);
    let spot_ry = (h as f32 * 0.38).max(1.0);

    for py in 0..h {
        let v = py as f32 / (h - 1).max(1) as f32;
        let row_base = top.lerp(bottom, v);
        for px in 0..w {
            let mut col = row_base;

            if theme.spotlight_alpha > 0 {
                let nx = (px as f32 - spot_cx) / spot_rx;
                let ny = (py as f32 - spot_cy) / spot_ry;
                let r2 = nx * nx + ny * ny;
                if r2 < 1.0 {
                    let falloff = (1.0 - r2).powi(2);
                    let a = (theme.spotlight_alpha as f32 * falloff) / 255.0;
                    col = col.lerp(spot_color, a);
                }
            }

            col = apply_backdrop_pattern(col, px, py, g.console_y, theme, system_accent);
            canvas.blend_px(px, py, col.with_alpha(255));
        }
    }
}

fn draw_layout_rules(canvas: &mut PixelCanvas, g: &LayoutGeometry, theme: &Theme) {
    match theme.layout {
        LayoutMode::HifiGeometric => {
            if let Some(ry) = g.rule_top_y {
                canvas.fill_rect_blend(0, ry, g.width, 1, theme.rule_color);
            }
            if let Some(ry) = g.rule_bottom_y {
                canvas.fill_rect_blend(0, ry, g.width, 1, theme.rule_color);
            }
        }
        LayoutMode::EditorialInk => {
            if let Some(ry) = g.rule_bottom_y {
                canvas.fill_rect_blend(g.pad_x, ry, g.width - g.pad_x * 2, 2, theme.rule_color);
            }
        }
        LayoutMode::SingleHero | LayoutMode::CardFan => {}
    }
}

pub fn render_console_back(width: i32, height: i32, theme: &Theme) -> PixelCanvas {
    let g = LayoutGeometry::new(width, height, theme.layout);
    let mut canvas = PixelCanvas::new(g.width, g.console_h);

    if let Some(back_path) = theme.console_back_path() {
        if let Some((rgba, sw, sh)) = load_image_rgba(&back_path) {
            canvas.blit_stretch(&rgba, sw, sh, 0, 0, g.width, g.console_h);
            return canvas;
        }
    }

    let slot_local_y = g.console_slot_y - g.console_y;
    let cx_box = g.console_x;
    let cw = g.console_w;
    let ch = g.console_h;

    match theme.layout {
        LayoutMode::SingleHero => {
            canvas.fill_stroke_rounded_rect(
                cx_box,
                4,
                cw,
                ch + 12,
                14.0,
                1.5,
                theme.console_body,
                theme.console_outline,
            );
            let mouth_w = (cw as f32 * 0.68).round() as i32;
            let mouth_x = cx_box + (cw - mouth_w) / 2;
            canvas.fill_rounded_rect(
                mouth_x,
                slot_local_y - 5,
                mouth_w,
                14,
                4.0,
                theme.console_slot,
            );
        }
        LayoutMode::EditorialInk => {
            canvas.fill_stroke_rounded_rect(
                cx_box,
                6,
                cw,
                ch - 10,
                9.0,
                2.0,
                theme.console_body,
                theme.console_outline,
            );
            let slot_w = (cw / 2) - 18;
            canvas.fill_rounded_rect(
                cx_box + 20,
                slot_local_y - 6,
                slot_w,
                12,
                2.0,
                theme.console_slot,
            );
            let lid_cx = (cx_box + cw - 66) as f32;
            let lid_cy = (slot_local_y + 18) as f32;
            canvas.stroke_circle(lid_cx, lid_cy, 33.0, 1.5, theme.console_outline.with_alpha(150));
        }
        LayoutMode::HifiGeometric => {
            canvas.fill_stroke_rounded_rect(
                cx_box,
                2,
                cw,
                ch + 12,
                8.0,
                1.0,
                theme.console_body,
                theme.console_outline,
            );
            let mouth_w = (cw as f32 * 0.44).round() as i32;
            let mouth_x = cx_box + (cw - mouth_w) / 2;
            canvas.fill_rounded_rect(
                mouth_x,
                slot_local_y - 5,
                mouth_w,
                13,
                3.0,
                theme.console_slot,
            );
        }
        LayoutMode::CardFan => {
            canvas.fill_stroke_rounded_rect(
                cx_box,
                2,
                cw,
                ch + 16,
                20.0,
                1.2,
                theme.console_body,
                theme.console_outline,
            );
            let mouth_w = (cw as f32 * 0.62).round() as i32;
            let mouth_x = cx_box + (cw - mouth_w) / 2;
            canvas.fill_rounded_rect(
                mouth_x,
                slot_local_y - 4,
                mouth_w,
                12,
                4.0,
                theme.console_slot,
            );
        }
    }

    canvas
}

pub fn render_console_front(
    width: i32,
    height: i32,
    theme: &Theme,
    led_active: bool,
) -> PixelCanvas {
    let g = LayoutGeometry::new(width, height, theme.layout);
    let mut canvas = PixelCanvas::new(g.width, g.console_h);
    let slot_local_y = g.console_slot_y - g.console_y;
    let cx_box = g.console_x;
    let cw = g.console_w;
    let ch = g.console_h;

    if let Some(front_path) = theme.console_front_path() {
        if let Some((rgba, sw, sh)) = load_image_rgba(&front_path) {
            canvas.blit_stretch(&rgba, sw, sh, 0, 0, g.width, g.console_h);
            return canvas;
        }
    }

    match theme.layout {
        LayoutMode::SingleHero => {
            let front_y = slot_local_y + 3;
            let front_h = ch - front_y + 12;
            canvas.fill_rounded_rect(cx_box, front_y, cw, front_h, 4.0, theme.console_body);
            canvas.fill_rect_blend(
                cx_box + 2,
                front_y,
                cw - 4,
                1,
                theme.console_outline,
            );
            canvas.fill_rect_blend(cx_box, front_y, 1, front_h, theme.console_outline);
            canvas.fill_rect_blend(cx_box + cw - 1, front_y, 1, front_h, theme.console_outline);

            let mouth_w = (cw as f32 * 0.68).round() as i32;
            let mouth_x = cx_box + (cw - mouth_w) / 2;
            canvas.fill_rect_blend(
                mouth_x,
                front_y,
                mouth_w,
                1,
                Color::rgba(255, 255, 255, 58),
            );

            draw_led_dot(
                &mut canvas,
                (cx_box + cw - 28) as f32,
                (front_y + 18) as f32,
                3.5,
                theme.led_color,
                led_active,
            );
        }
        LayoutMode::EditorialInk => {
            let front_y = slot_local_y + 2;
            let front_h = ch - front_y - 4;
            canvas.fill_stroke_rounded_rect(
                cx_box,
                front_y,
                cw,
                front_h,
                6.0,
                2.0,
                theme.console_body,
                theme.console_outline,
            );
            // Crisp horizontal deck seam & subtle disc tray circular line art
            canvas.fill_rect_blend(
                cx_box + 12,
                front_y + 16,
                cw / 2 - 6,
                1,
                theme.console_outline.with_alpha(95),
            );
            let lid_cx = (cx_box + cw - 66) as f32;
            let lid_cy = (front_y + 16) as f32;
            canvas.stroke_circle(lid_cx, lid_cy, 25.0, 1.4, theme.console_outline);
            canvas.stroke_circle(lid_cx, lid_cy, 8.0, 1.3, theme.console_outline);

            // Eject outline button
            let eject_cx = (cx_box + 32) as f32;
            let eject_cy = (front_y + front_h - 17) as f32;
            canvas.stroke_circle(eject_cx, eject_cy, 5.5, 1.4, theme.console_outline);

            draw_led_dot(
                &mut canvas,
                (cx_box + cw - 22) as f32,
                (front_y + 16) as f32,
                3.8,
                theme.led_color,
                led_active,
            );
        }
        LayoutMode::HifiGeometric => {
            let front_y = slot_local_y + 2;
            let front_h = ch - front_y + 12;
            canvas.fill_rounded_rect(cx_box, front_y, cw, front_h, 3.0, theme.console_body);
            canvas.fill_rect_blend(cx_box + 2, front_y, cw - 4, 1, theme.console_outline);
            canvas.fill_rect_blend(cx_box, front_y, 1, front_h, theme.console_outline);
            canvas.fill_rect_blend(cx_box + cw - 1, front_y, 1, front_h, theme.console_outline);

            let mouth_w = (cw as f32 * 0.44).round() as i32;
            let mouth_x = cx_box + (cw - mouth_w) / 2;
            canvas.fill_rect_blend(
                mouth_x,
                front_y,
                mouth_w,
                1,
                Color::rgba(255, 255, 255, 52),
            );

            // Subtle precision index tick on left side of bar
            canvas.fill_rect_blend(
                cx_box + 20,
                front_y + 15,
                14,
                2,
                theme.console_outline,
            );

            draw_led_dot(
                &mut canvas,
                (cx_box + cw - 26) as f32,
                (front_y + 16) as f32,
                3.6,
                theme.led_color,
                led_active,
            );
        }
        LayoutMode::CardFan => {
            let front_y = slot_local_y + 2;
            let front_h = ch - front_y + 16;
            canvas.fill_rounded_rect(cx_box, front_y, cw, front_h, 10.0, theme.console_body);
            canvas.fill_rect_blend(
                cx_box + 10,
                front_y,
                cw - 20,
                1,
                theme.console_outline,
            );
            let mouth_w = (cw as f32 * 0.62).round() as i32;
            let mouth_x = cx_box + (cw - mouth_w) / 2;
            canvas.fill_rect_blend(
                mouth_x,
                front_y,
                mouth_w,
                1,
                Color::rgba(255, 255, 255, 42),
            );

            draw_led_dot(
                &mut canvas,
                (cx_box + cw - 30) as f32,
                (front_y + 15) as f32,
                3.2,
                theme.led_color,
                led_active,
            );
        }
    }

    canvas
}

fn draw_led_dot(
    canvas: &mut PixelCanvas,
    cx: f32,
    cy: f32,
    radius: f32,
    led: Color,
    active: bool,
) {
    let glow_r = if active { radius * 4.2 } else { radius * 2.2 };
    let glow_a = if active { 125 } else { 42 };
    canvas.draw_radial_glow(cx, cy, glow_r, led, glow_a);
    let body_col = if active {
        led
    } else {
        led.lerp(Color::rgb(255, 255, 255), 0.1)
    };
    canvas.fill_circle(cx, cy, radius, body_col);
    canvas.fill_circle(
        cx - radius * 0.28,
        cy - radius * 0.28,
        (radius * 0.34).max(0.8),
        Color::rgba(255, 255, 255, if active { 210 } else { 130 }),
    );
}

fn apply_backdrop_pattern(
    col: Color,
    px: i32,
    py: i32,
    console_y: i32,
    theme: &Theme,
    system_accent: Color,
) -> Color {
    match theme.backdrop_pattern {
        BackdropPattern::Smooth => col,
        BackdropPattern::DotGrid => {
            if py < console_y && px % 16 == 8 && py % 16 == 8 {
                let dot = if theme.is_light {
                    Color::rgb(90, 86, 78)
                } else {
                    Color::rgb(220, 226, 236)
                };
                col.lerp(dot, 0.14)
            } else {
                col
            }
        }
        BackdropPattern::Scanlines => {
            let mut out = col;
            if py < console_y && py > console_y - 44 {
                let glow_t = 1.0 - ((console_y - py) as f32 / 44.0);
                out = out.lerp(theme.resolved_accent(system_accent), glow_t * glow_t * 0.16);
            }
            if py % 3 == 0 {
                out.lerp(Color::rgb(0, 0, 0), 0.20)
            } else {
                out
            }
        }
        BackdropPattern::PaperGrain => {
            let hash = ((px as u32).wrapping_mul(374_761_393)
                ^ (py as u32).wrapping_mul(668_265_263))
                & 0x1F;
            let delta = (hash as i16) - 16;
            shift_color(col, delta / 7)
        }
    }
}

fn assign_color(dst: &mut Color, val: &str) {
    if let Some(c) = parse_hex_color(val) {
        *dst = c;
    }
}

fn parse_media_label_key(key: &str) -> Option<String> {
    let rest = key.strip_prefix("media.")?;
    let media_key = rest.strip_suffix(".label")?.trim().to_ascii_lowercase();
    (!media_key.is_empty()).then_some(media_key)
}

fn parse_label_rect(val: &str) -> Option<LabelRect> {
    let parts: Vec<&str> = val.split(',').map(str::trim).collect();
    if parts.len() != 4 {
        return None;
    }
    let x = parts[0].parse::<f32>().ok()?.clamp(0.0, 1.0);
    let y = parts[1].parse::<f32>().ok()?.clamp(0.0, 1.0);
    let w = parts[2].parse::<f32>().ok()?;
    let h = parts[3].parse::<f32>().ok()?;
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    Some(LabelRect {
        x,
        y,
        w: w.clamp(0.01, 1.0),
        h: h.clamp(0.01, 1.0),
    })
}

fn parse_hex_color(raw: &str) -> Option<Color> {
    let hex = raw.trim().strip_prefix('#').unwrap_or(raw.trim());
    match hex.len() {
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some(Color::rgb(r, g, b))
        }
        8 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
            Some(Color::rgba(r, g, b, a))
        }
        _ => None,
    }
}

fn parse_bool(raw: &str, default: bool) -> bool {
    match raw.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => true,
        "0" | "false" | "no" | "off" => false,
        _ => default,
    }
}

fn parse_layout(raw: &str) -> LayoutMode {
    match raw.to_ascii_lowercase().as_str() {
        "editorial_ink" | "editorial" | "ink" | "ux05" => LayoutMode::EditorialInk,
        "hifi_geometric" | "hifi" | "geometric" | "ux07" => LayoutMode::HifiGeometric,
        "card_fan" | "cardfan" | "fan" | "ux08" => LayoutMode::CardFan,
        _ => LayoutMode::SingleHero,
    }
}

fn parse_pattern(raw: &str) -> BackdropPattern {
    match raw.to_ascii_lowercase().as_str() {
        "dot_grid" | "dotgrid" | "dots" => BackdropPattern::DotGrid,
        "scanlines" | "crt" => BackdropPattern::Scanlines,
        "paper_grain" | "papergrain" | "grain" => BackdropPattern::PaperGrain,
        _ => BackdropPattern::Smooth,
    }
}

fn title_from_id(id: &str) -> String {
    id.split(['-', '_'])
        .filter(|s| !s.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
