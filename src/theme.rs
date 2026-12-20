use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::cart_renderer::{load_image_rgba, shift_color, PixelCanvas};
use crate::config::{parse_ini_str, AppearanceMode, NextUiPaths};
use crate::media_style::{ConsoleDeckKind, MediaShape};
use crate::sdl::Color;

const BUILTIN_THEMES: &[(&str, &str)] = &[
    ("single-zen", include_str!("../themes/single-zen/theme.cfg")),
    (
        "editorial-ink",
        include_str!("../themes/editorial-ink/theme.cfg"),
    ),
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

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThemePaletteOverride {
    pub backdrop_top: Option<Color>,
    pub backdrop_bottom: Option<Color>,
    pub spotlight_color: Option<Option<Color>>,
    pub spotlight_alpha: Option<u8>,
    pub text_primary: Option<Color>,
    pub text_muted: Option<Color>,
    pub accent_override: Option<Option<Color>>,
    pub led_color: Option<Color>,
    pub rule_color: Option<Color>,
    pub pill_bg: Option<Color>,
    pub pill_text: Option<Color>,
    pub console_body: Option<Color>,
    pub console_slot: Option<Color>,
    pub console_outline: Option<Color>,
    pub overlay_bg: Option<Color>,
    pub overlay_border: Option<Color>,
    pub overlay_scrim: Option<Color>,
    pub shadow_strength: Option<f32>,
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
    pub dark_override: Option<ThemePaletteOverride>,
    pub light_override: Option<ThemePaletteOverride>,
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
            dark_override: None,
            light_override: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CfgSection {
    Base,
    Dark,
    Light,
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
        let Ok(parsed) = parse_ini_str(raw) else {
            return theme;
        };

        for (sec_name, props) in parsed.iter() {
            let section = parse_cfg_section(sec_name);
            for (raw_key, raw_val) in props.iter() {
                let key = raw_key.trim();
                let val = raw_val.trim();
                if val.is_empty() {
                    continue;
                }
                match section {
                    CfgSection::Dark => {
                        let ov = theme
                            .dark_override
                            .get_or_insert_with(ThemePaletteOverride::default);
                        apply_palette_override_key(ov, key, val);
                    }
                    CfgSection::Light => {
                        let ov = theme
                            .light_override
                            .get_or_insert_with(ThemePaletteOverride::default);
                        apply_palette_override_key(ov, key, val);
                    }
                    CfgSection::Base => apply_base_theme_key(&mut theme, key, val),
                }
            }
        }
        theme
    }

    pub fn cache_key(&self) -> String {
        format!(
            "{}:{}",
            self.id,
            if self.is_light { "light" } else { "dark" }
        )
    }

    pub fn resolved_for_appearance(&self, mode: AppearanceMode) -> Theme {
        match mode {
            AppearanceMode::Auto => self.clone(),
            AppearanceMode::Light => {
                if self.is_light {
                    return self.clone();
                }
                let mut resolved = self.clone();
                resolved.is_light = true;
                if let Some(ov) = &self.light_override {
                    apply_palette_override(&mut resolved, ov);
                } else {
                    derive_auto_light(&mut resolved);
                }
                resolved
            }
            AppearanceMode::Dark => {
                if !self.is_light {
                    return self.clone();
                }
                let mut resolved = self.clone();
                resolved.is_light = false;
                if let Some(ov) = &self.dark_override {
                    apply_palette_override(&mut resolved, ov);
                } else {
                    derive_auto_dark(&mut resolved);
                }
                resolved
            }
        }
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
        if let Some(stem) = shape_override_key(shape) {
            if let Some(p) = self.asset_file(&format!("media/{stem}.png")) {
                return Some(p);
            }
        }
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
        if let Some(stem) = shape_override_key(shape) {
            if let Some(rect) = self.media_labels.get(stem) {
                return Some(*rect);
            }
        }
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

fn shape_override_key(shape: MediaShape) -> Option<&'static str> {
    match shape {
        MediaShape::SuperFamicom => Some("sfc"),
        MediaShape::Famicom => Some("famicom"),
        MediaShape::MegaDriveJp => Some("megadrive_jp"),
        MediaShape::SegaMark3 => Some("mark3"),
        MediaShape::PcEngineHuCard => Some("pce_hucard"),
        MediaShape::SaturnJewelCase => Some("saturn_jp"),
        MediaShape::MegaCdCase => Some("megacd"),
        MediaShape::DreamcastPalCase => Some("dreamcast_pal"),
        _ => None,
    }
}

fn shape_media_fallback_key(shape: MediaShape) -> &'static str {
    match shape {
        MediaShape::JewelCase
        | MediaShape::SaturnLongbox
        | MediaShape::SaturnJewelCase
        | MediaShape::DreamcastCase
        | MediaShape::DreamcastPalCase
        | MediaShape::SegaCdCase
        | MediaShape::MegaCdCase
        | MediaShape::FamicomDisk
        | MediaShape::UmdCase => "jewel_case",
        MediaShape::GameBoyAdvance
        | MediaShape::Snes
        | MediaShape::SuperFamicom
        | MediaShape::Famicom
        | MediaShape::N64
        | MediaShape::Genesis
        | MediaShape::MegaDriveJp
        | MediaShape::Sega32X
        | MediaShape::MasterSystem
        | MediaShape::SegaMark3
        | MediaShape::MsxCart
        | MediaShape::WonderSwan
        | MediaShape::ArcadeMvs => "cart_wide",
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
        let Some(dir_id) = folder
            .file_name()
            .and_then(|s| s.to_str())
            .map(str::to_string)
        else {
            continue;
        };
        let Ok(raw) = fs::read_to_string(folder.join("theme.cfg")) else {
            continue;
        };
        upsert_theme(
            themes,
            Theme::parse_cfg_with_dir(&dir_id, &raw, Some(folder)),
        );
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
    pub status_size: f32,
    pub hint_size: f32,
}

impl LayoutGeometry {
    pub fn new(width: i32, height: i32, layout: LayoutMode) -> Self {
        let w = width.max(320) as f32;
        let h = height.max(240) as f32;
        let pad_x = (w * 0.039).round() as i32;
        let title_size = (h * 0.060).clamp(24.0, 38.0);
        let sub_size = (h * 0.042).clamp(18.0, 26.0);
        let status_size = (h * 0.050).clamp(21.0, 32.0);
        let hint_size = (h * 0.035).clamp(15.0, 22.0);
        let header_h = (h * 0.115).round() as i32;

        let console_h = (h * 0.22).round().clamp(88.0, 155.0) as i32;
        let console_y = height - console_h;
        let slot_offset = (console_h * 30 / 100).max(20);
        let console_slot_y = console_y + slot_offset;

        match layout {
            LayoutMode::SingleHero => {
                let console_w = (w * 0.50).round() as i32;
                let console_x = (width - console_w) / 2;
                Self {
                    width,
                    height,
                    pad_x,
                    header_h,
                    hero_h: (h * 0.48).round().clamp(165.0, 340.0) as i32,
                    hero_resting_bottom: (h * 0.685).round(),
                    caption_y: (h * 0.745).round() as i32,
                    dots_y: (h * 0.89).round() as i32,
                    rule_top_y: None,
                    rule_bottom_y: None,
                    console_x,
                    console_y,
                    console_w,
                    console_h,
                    console_slot_y,
                    title_size,
                    sub_size,
                    status_size,
                    hint_size,
                }
            }
            LayoutMode::EditorialInk => {
                let console_w = (w * 0.50).round() as i32;
                let console_x = (width - console_w) / 2;
                Self {
                    width,
                    height,
                    pad_x,
                    header_h,
                    hero_h: (h * 0.47).round().clamp(160.0, 320.0) as i32,
                    hero_resting_bottom: (h * 0.69).round(),
                    caption_y: (h * 0.785).round() as i32,
                    dots_y: 0,
                    rule_top_y: None,
                    rule_bottom_y: Some((h * 0.745).round() as i32),
                    console_x,
                    console_y,
                    console_w,
                    console_h,
                    console_slot_y,
                    title_size,
                    sub_size,
                    status_size,
                    hint_size,
                }
            }
            LayoutMode::HifiGeometric => {
                let console_w = width - pad_x;
                let console_x = pad_x / 2;
                Self {
                    width,
                    height,
                    pad_x,
                    header_h,
                    hero_h: (h * 0.48).round().clamp(165.0, 340.0) as i32,
                    hero_resting_bottom: (h * 0.70).round(),
                    caption_y: (h * 0.815).round() as i32,
                    dots_y: 0,
                    rule_top_y: Some(header_h),
                    rule_bottom_y: Some((h * 0.77).round() as i32),
                    console_x,
                    console_y,
                    console_w,
                    console_h,
                    console_slot_y,
                    title_size,
                    sub_size,
                    status_size,
                    hint_size,
                }
            }
            LayoutMode::CardFan => {
                let console_w = (w * 0.50).round() as i32;
                let console_x = (width - console_w) / 2;
                Self {
                    width,
                    height,
                    pad_x,
                    header_h,
                    hero_h: (h * 0.45).round().clamp(155.0, 310.0) as i32,
                    hero_resting_bottom: (h * 0.645).round(),
                    caption_y: (h * 0.76).round() as i32,
                    dots_y: (h * 0.89).round() as i32,
                    rule_top_y: None,
                    rule_bottom_y: None,
                    console_x,
                    console_y,
                    console_w,
                    console_h,
                    console_slot_y,
                    title_size,
                    sub_size,
                    status_size,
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
    let top = theme
        .backdrop_top
        .lerp(system_bg, theme.system_tint_strength);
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

            col = apply_backdrop_pattern(col, px, py, g.height, theme, system_accent);
            canvas.blend_px(px, py, col.with_alpha(255));
        }
    }
}

pub fn shelf_bottom_rule_rect(g: &LayoutGeometry, theme: &Theme) -> Option<(i32, i32, i32, i32)> {
    match theme.layout {
        LayoutMode::HifiGeometric => g.rule_bottom_y.map(|ry| (0, ry, g.width, 1)),
        LayoutMode::EditorialInk => g
            .rule_bottom_y
            .map(|ry| (g.pad_x, ry, g.width - g.pad_x * 2, 2)),
        LayoutMode::SingleHero | LayoutMode::CardFan => None,
    }
}

fn draw_layout_rules(canvas: &mut PixelCanvas, g: &LayoutGeometry, theme: &Theme) {
    if theme.layout == LayoutMode::HifiGeometric {
        if let Some(ry) = g.rule_top_y {
            canvas.fill_rect_blend(0, ry, g.width, 1, theme.rule_color);
        }
    }
}

fn representative_shape_for_deck(deck_kind: ConsoleDeckKind) -> MediaShape {
    match deck_kind {
        ConsoleDeckKind::HandheldFlush => MediaShape::GameBoyAdvance,
        ConsoleDeckKind::HandheldTall => MediaShape::GameBoy,
        ConsoleDeckKind::HomeTopLoader => MediaShape::Snes,
        ConsoleDeckKind::HomeFrontLoader => MediaShape::Nes,
        ConsoleDeckKind::OpticalDrive => MediaShape::JewelCase,
    }
}

pub fn render_console_back(
    width: i32,
    height: i32,
    theme: &Theme,
    deck_kind: ConsoleDeckKind,
) -> PixelCanvas {
    crate::console_shapes::render_console_back_for_shape(
        width,
        height,
        theme,
        representative_shape_for_deck(deck_kind),
    )
}

pub fn render_console_front(
    width: i32,
    height: i32,
    theme: &Theme,
    deck_kind: ConsoleDeckKind,
    led_active: bool,
) -> PixelCanvas {
    crate::console_shapes::render_console_front_for_shape(
        width,
        height,
        theme,
        representative_shape_for_deck(deck_kind),
        led_active,
    )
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

fn parse_optional_color(val: &str) -> Option<Option<Color>> {
    if val.eq_ignore_ascii_case("none") || val.eq_ignore_ascii_case("system") {
        Some(None)
    } else {
        parse_hex_color(val).map(Some)
    }
}

fn apply_palette_override_key(ov: &mut ThemePaletteOverride, key: &str, val: &str) {
    match key {
        "backdrop_top" => ov.backdrop_top = parse_hex_color(val).or(ov.backdrop_top),
        "backdrop_bottom" => ov.backdrop_bottom = parse_hex_color(val).or(ov.backdrop_bottom),
        "spotlight_color" => {
            if let Some(parsed) = parse_optional_color(val) {
                ov.spotlight_color = Some(parsed);
            }
        }
        "spotlight_alpha" => {
            if let Ok(v) = val.parse::<u8>() {
                ov.spotlight_alpha = Some(v);
            }
        }
        "text_primary" => ov.text_primary = parse_hex_color(val).or(ov.text_primary),
        "text_muted" => ov.text_muted = parse_hex_color(val).or(ov.text_muted),
        "accent_override" => {
            if let Some(parsed) = parse_optional_color(val) {
                ov.accent_override = Some(parsed);
            }
        }
        "led_color" => ov.led_color = parse_hex_color(val).or(ov.led_color),
        "rule_color" => ov.rule_color = parse_hex_color(val).or(ov.rule_color),
        "pill_bg" => ov.pill_bg = parse_hex_color(val).or(ov.pill_bg),
        "pill_text" => ov.pill_text = parse_hex_color(val).or(ov.pill_text),
        "console_body" => ov.console_body = parse_hex_color(val).or(ov.console_body),
        "console_slot" => ov.console_slot = parse_hex_color(val).or(ov.console_slot),
        "console_outline" => ov.console_outline = parse_hex_color(val).or(ov.console_outline),
        "overlay_bg" => ov.overlay_bg = parse_hex_color(val).or(ov.overlay_bg),
        "overlay_border" => ov.overlay_border = parse_hex_color(val).or(ov.overlay_border),
        "overlay_scrim" => ov.overlay_scrim = parse_hex_color(val).or(ov.overlay_scrim),
        "shadow_strength" => {
            if let Ok(v) = val.parse::<f32>() {
                ov.shadow_strength = Some(v.clamp(0.0, 2.0));
            }
        }
        _ => {}
    }
}

fn apply_palette_override(theme: &mut Theme, ov: &ThemePaletteOverride) {
    if let Some(c) = ov.backdrop_top {
        theme.backdrop_top = c;
    }
    if let Some(c) = ov.backdrop_bottom {
        theme.backdrop_bottom = c;
    }
    if let Some(c) = ov.spotlight_color {
        theme.spotlight_color = c;
    }
    if let Some(a) = ov.spotlight_alpha {
        theme.spotlight_alpha = a;
    }
    if let Some(c) = ov.text_primary {
        theme.text_primary = c;
    }
    if let Some(c) = ov.text_muted {
        theme.text_muted = c;
    }
    if let Some(c) = ov.accent_override {
        theme.accent_override = c;
    }
    if let Some(c) = ov.led_color {
        theme.led_color = c;
    }
    if let Some(c) = ov.rule_color {
        theme.rule_color = c;
    }
    if let Some(c) = ov.pill_bg {
        theme.pill_bg = c;
    }
    if let Some(c) = ov.pill_text {
        theme.pill_text = c;
    }
    if let Some(c) = ov.console_body {
        theme.console_body = c;
    }
    if let Some(c) = ov.console_slot {
        theme.console_slot = c;
    }
    if let Some(c) = ov.console_outline {
        theme.console_outline = c;
    }
    if let Some(c) = ov.overlay_bg {
        theme.overlay_bg = c;
    }
    if let Some(c) = ov.overlay_border {
        theme.overlay_border = c;
    }
    if let Some(c) = ov.overlay_scrim {
        theme.overlay_scrim = c;
    }
    if let Some(s) = ov.shadow_strength {
        theme.shadow_strength = s;
    }
}

fn derive_auto_dark(theme: &mut Theme) {
    const DARK_TOP_BASE: Color = Color::rgb(23, 25, 29);
    const DARK_BOTTOM_BASE: Color = Color::rgb(17, 19, 23);
    const DARK_PRIMARY_TEXT: Color = Color::rgb(240, 239, 234);
    const DARK_MUTED_TEXT: Color = Color::rgb(144, 142, 136);

    theme.backdrop_top = DARK_TOP_BASE.lerp(theme.backdrop_top, 0.08);
    theme.backdrop_bottom = DARK_BOTTOM_BASE.lerp(theme.backdrop_bottom, 0.08);
    theme.text_primary = DARK_PRIMARY_TEXT;
    theme.text_muted = DARK_MUTED_TEXT;
    theme.overlay_bg = Color::rgb(29, 32, 37);
    theme.overlay_border = Color::rgb(56, 60, 68);
    theme.overlay_scrim = Color::rgba(9, 11, 14, 184);

    if theme.layout == LayoutMode::EditorialInk {
        theme.rule_color = DARK_PRIMARY_TEXT;
        theme.pill_bg = theme.backdrop_top;
        theme.pill_text = DARK_PRIMARY_TEXT;
        theme.console_body = theme.backdrop_top;
        theme.console_slot = Color::rgb(9, 9, 11);
        theme.console_outline = DARK_PRIMARY_TEXT;
        theme.overlay_bg = theme.backdrop_top;
        theme.overlay_border = DARK_PRIMARY_TEXT;
    } else {
        theme.rule_color = Color::rgb(52, 55, 62);
        theme.pill_bg = Color::rgb(40, 44, 52);
        theme.pill_text = Color::rgb(220, 218, 212);
        if theme.shadow_strength > 0.0 {
            theme.shadow_strength = (theme.shadow_strength * 1.25).min(1.5);
        }
    }

    if let Some(spot) = theme.spotlight_color {
        theme.spotlight_color = Some(spot.lerp(Color::rgb(42, 46, 54), 0.78));
    }
}

fn derive_auto_light(theme: &mut Theme) {
    const LIGHT_TOP_BASE: Color = Color::rgb(241, 240, 236);
    const LIGHT_BOTTOM_BASE: Color = Color::rgb(233, 231, 225);
    const LIGHT_PRIMARY_TEXT: Color = Color::rgb(26, 28, 32);
    const LIGHT_MUTED_TEXT: Color = Color::rgb(110, 108, 102);

    theme.backdrop_top = LIGHT_TOP_BASE.lerp(theme.backdrop_top, 0.06);
    theme.backdrop_bottom = LIGHT_BOTTOM_BASE.lerp(theme.backdrop_bottom, 0.06);
    theme.text_primary = LIGHT_PRIMARY_TEXT;
    theme.text_muted = LIGHT_MUTED_TEXT;
    theme.overlay_bg = Color::rgb(248, 246, 242);
    theme.overlay_border = Color::rgb(210, 206, 196);
    theme.overlay_scrim = Color::rgba(26, 28, 32, 136);

    if theme.layout == LayoutMode::EditorialInk {
        theme.rule_color = LIGHT_PRIMARY_TEXT;
        theme.pill_bg = theme.backdrop_top;
        theme.pill_text = LIGHT_PRIMARY_TEXT;
        theme.console_body = theme.backdrop_top;
        theme.console_slot = LIGHT_PRIMARY_TEXT;
        theme.console_outline = LIGHT_PRIMARY_TEXT;
        theme.overlay_bg = theme.backdrop_top;
        theme.overlay_border = LIGHT_PRIMARY_TEXT;
    } else {
        theme.rule_color = Color::rgb(212, 208, 198);
        theme.pill_bg = Color::rgb(224, 221, 214);
        theme.pill_text = Color::rgb(56, 54, 50);
        if theme.shadow_strength > 0.0 {
            theme.shadow_strength = (theme.shadow_strength * 0.80).max(0.55);
        }
    }

    if let Some(accent) = theme.accent_override {
        if accent.luminance() > 0.75 {
            theme.accent_override = Some(accent.lerp(Color::rgb(32, 42, 38), 0.45));
        }
    }
    if theme.spotlight_color.is_some() {
        theme.spotlight_color = Some(Color::rgb(255, 255, 255));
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

fn parse_cfg_section(section: Option<&str>) -> CfgSection {
    match section.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("dark") => CfgSection::Dark,
        Some("light") => CfgSection::Light,
        _ => CfgSection::Base,
    }
}

fn apply_base_theme_key(theme: &mut Theme, key: &str, val: &str) {
    if let Some(media_key) = parse_media_label_key(key) {
        if let Some(rect) = parse_label_rect(val) {
            theme.media_labels.insert(media_key, rect);
        }
        return;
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
            if let Some(parsed) = parse_optional_color(val) {
                theme.spotlight_color = parsed;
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
            if let Some(parsed) = parse_optional_color(val) {
                theme.accent_override = parsed;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_cfg_preserves_hash_hex_colors_comments_sections_and_unknown_keys() {
        let raw = "\
# Theme header comment\n\
; Semicolon comment\n\
name = Tokyo Night Test\n\
layout = card_fan\n\
is_light = false\n\
backdrop_top = #1a1b26\n\
backdrop_bottom = #16161e\n\
overlay_scrim = #0a0b1099\n\
unknown_theme_flag = ignored\n\
media.gb.label = 0.10, 0.20, 0.80, 0.60\n\
\n\
[DARK]\n\
backdrop_top = #0f1017\n\
text_primary = #c0caf5\n\
\n\
[light]\n\
backdrop_top = #d5d6db\n\
accent_override = #34548a\n";

        let theme = Theme::parse_cfg("tokyo-test", raw);
        assert_eq!(theme.name, "Tokyo Night Test");
        assert_eq!(theme.layout, LayoutMode::CardFan);
        assert!(!theme.is_light);
        assert_eq!(theme.backdrop_top, Color::rgb(0x1a, 0x1b, 0x26));
        assert_eq!(theme.backdrop_bottom, Color::rgb(0x16, 0x16, 0x1e));
        assert_eq!(theme.overlay_scrim, Color::rgba(0x0a, 0x0b, 0x10, 0x99));
        assert!(theme.media_labels.contains_key("gb"));

        let dark = theme.dark_override.as_ref().unwrap();
        assert_eq!(dark.backdrop_top, Some(Color::rgb(0x0f, 0x10, 0x17)));
        assert_eq!(dark.text_primary, Some(Color::rgb(0xc0, 0xca, 0xf5)));

        let light = theme.resolved_for_appearance(AppearanceMode::Light);
        assert_eq!(light.backdrop_top, Color::rgb(0xd5, 0xd6, 0xdb));
        assert_eq!(light.accent_override, Some(Color::rgb(0x34, 0x54, 0x8a)));
    }

    #[test]
    fn builtin_themes_parse_hex_colors_cleanly() {
        let registry = ThemeRegistry::builtin_only();
        assert_eq!(registry.len(), 4);
        assert_eq!(registry.get(0).backdrop_top, Color::rgb(0xF3, 0xF1, 0xEB));
        assert_eq!(
            registry.get(1).accent_override,
            Some(Color::rgb(0xD9, 0x38, 0x29))
        );
    }
}
