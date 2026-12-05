use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use fontdue::{Font, FontSettings};

use crate::sdl::{Color, SdlRect, SdlRenderer, SdlTexture};

const EMBEDDED_FONT: &[u8] = include_bytes!("../assets/font.ttf");
const MAX_TEXT_CACHE_ENTRIES: usize = 160;

#[derive(Hash, PartialEq, Eq, Clone)]
struct CacheKey {
    text: String,
    size_px: u16,
    rgba: u32,
}

struct CachedText {
    texture: SdlTexture,
    last_used: u64,
}

pub struct TextEngine {
    font: Arc<Font>,
    cache: HashMap<CacheKey, CachedText>,
    use_counter: u64,
}

impl TextEngine {
    pub fn load(system_font_path: Option<&Path>) -> Result<Self, String> {
        Self::load_with_fallback(system_font_path, None)
    }

    pub fn load_with_fallback(
        primary_font_path: Option<&Path>,
        fallback_font_path: Option<&Path>,
    ) -> Result<Self, String> {
        let bytes = primary_font_path
            .and_then(|p| fs::read(p).ok())
            .or_else(|| fallback_font_path.and_then(|p| fs::read(p).ok()))
            .unwrap_or_else(|| EMBEDDED_FONT.to_vec());
        let font = Font::from_bytes(bytes, FontSettings::default())
            .map_err(|e| format!("failed to parse font: {e}"))?;
        Ok(Self {
            font: Arc::new(font),
            cache: HashMap::new(),
            use_counter: 0,
        })
    }

    pub fn from_shared_font(font: Arc<Font>) -> Self {
        Self {
            font,
            cache: HashMap::new(),
            use_counter: 0,
        }
    }

    pub fn shared_font(&self) -> Arc<Font> {
        Arc::clone(&self.font)
    }

    pub fn reload_font(
        &mut self,
        primary_font_path: Option<&Path>,
        fallback_font_path: Option<&Path>,
    ) {
        let bytes = primary_font_path
            .and_then(|p| fs::read(p).ok())
            .or_else(|| fallback_font_path.and_then(|p| fs::read(p).ok()))
            .unwrap_or_else(|| EMBEDDED_FONT.to_vec());
        if let Ok(font) = Font::from_bytes(bytes, FontSettings::default()) {
            self.font = Arc::new(font);
            self.cache.clear();
        }
    }

    pub fn measure_width(&self, text: &str, size_px: f32) -> i32 {
        if text.is_empty() {
            return 0;
        }
        let mut pen_x = 0.0f32;
        let mut prev: Option<char> = None;
        for ch in text.chars() {
            if let Some(p) = prev {
                if let Some(kern) = self.font.horizontal_kern(p, ch, size_px) {
                    pen_x += kern;
                }
            }
            let metrics = self.font.metrics(ch, size_px);
            pen_x += metrics.advance_width;
            prev = Some(ch);
        }
        pen_x.ceil().max(0.0) as i32
    }

    pub fn line_height(&self, size_px: f32) -> i32 {
        if let Some(lm) = self.font.horizontal_line_metrics(size_px) {
            (lm.ascent - lm.descent).ceil().max(size_px) as i32
        } else {
            (size_px * 1.25).ceil() as i32
        }
    }

    pub fn visual_center_offset_y(&self, text: &str, size_px: f32) -> i32 {
        let baseline = self
            .font
            .horizontal_line_metrics(size_px)
            .map(|lm| lm.ascent)
            .unwrap_or(size_px * 0.8);
        let mut min_top: Option<i32> = None;
        let mut max_bottom: Option<i32> = None;
        for ch in text.chars() {
            let m = self.font.metrics(ch, size_px);
            if m.height == 0 {
                continue;
            }
            let top = 1 + (baseline - m.height as f32 - m.ymin as f32).round() as i32;
            let bottom = top + m.height as i32;
            min_top = Some(min_top.map_or(top, |cur| cur.min(top)));
            max_bottom = Some(max_bottom.map_or(bottom, |cur| cur.max(bottom)));
        }
        match (min_top, max_bottom) {
            (Some(top), Some(bottom)) => ((top + bottom) as f32 * 0.5).round() as i32,
            _ => (self.line_height(size_px) + 2) / 2,
        }
    }

    pub fn truncate_to_width(&self, text: &str, size_px: f32, max_width: i32) -> String {
        if max_width <= 0 {
            return String::new();
        }
        if self.measure_width(text, size_px) <= max_width {
            return text.to_string();
        }
        let ellipsis = "...";
        let mut out = String::new();
        for ch in text.chars() {
            let mut candidate = out.clone();
            candidate.push(ch);
            candidate.push_str(ellipsis);
            if self.measure_width(&candidate, size_px) > max_width {
                break;
            }
            out.push(ch);
        }
        out.push_str(ellipsis);
        out
    }

    pub fn wrap_lines(
        &self,
        text: &str,
        size_px: f32,
        max_width: i32,
        max_lines: usize,
    ) -> Vec<String> {
        if max_lines == 0 || max_width <= 0 {
            return Vec::new();
        }
        let mut lines = Vec::new();
        let mut current = String::new();

        for word in text.split_whitespace() {
            let candidate = if current.is_empty() {
                word.to_string()
            } else {
                format!("{current} {word}")
            };

            if self.measure_width(&candidate, size_px) <= max_width {
                current = candidate;
                continue;
            }

            if !current.is_empty() {
                lines.push(current);
                if lines.len() >= max_lines {
                    let last = lines.pop().unwrap_or_default();
                    let truncated =
                        self.truncate_to_width(&format!("{last} {word}"), size_px, max_width);
                    lines.push(truncated);
                    return lines;
                }
                current = self.truncate_to_width(word, size_px, max_width);
            } else {
                lines.push(self.truncate_to_width(word, size_px, max_width));
                if lines.len() >= max_lines {
                    return lines;
                }
            }
        }

        if !current.is_empty() && lines.len() < max_lines {
            lines.push(current);
        }
        lines
    }

    pub fn draw_ui(
        &mut self,
        renderer: &SdlRenderer,
        text: &str,
        x: i32,
        y: i32,
        size_px: f32,
        color: Color,
    ) {
        if text.is_empty() || color.a == 0 {
            return;
        }
        let size_key = size_px.round().clamp(6.0, 200.0) as u16;
        let rgba_u32 = u32::from_le_bytes([color.r, color.g, color.b, 255]);
        let key = CacheKey {
            text: text.to_string(),
            size_px: size_key,
            rgba: rgba_u32,
        };

        self.use_counter = self.use_counter.wrapping_add(1);
        let stamp = self.use_counter;

        if !self.cache.contains_key(&key) {
            if self.cache.len() >= MAX_TEXT_CACHE_ENTRIES {
                self.evict_oldest();
            }
            if let Some(tex) = self.rasterize_to_texture(
                renderer,
                text,
                size_key as f32,
                Color::rgb(color.r, color.g, color.b),
            ) {
                self.cache.insert(
                    key.clone(),
                    CachedText {
                        texture: tex,
                        last_used: stamp,
                    },
                );
            }
        }

        if let Some(entry) = self.cache.get_mut(&key) {
            entry.last_used = stamp;
            entry.texture.set_alpha(color.a);
            let dst = SdlRect {
                x,
                y,
                w: entry.texture.width,
                h: entry.texture.height,
            };
            renderer.copy(&entry.texture, None, Some(dst));
        }
    }

    pub fn draw_ui_centered(
        &mut self,
        renderer: &SdlRenderer,
        text: &str,
        center_x: i32,
        y: i32,
        size_px: f32,
        color: Color,
    ) {
        let w = self.measure_width(text, size_px);
        self.draw_ui(renderer, text, center_x - w / 2, y, size_px, color);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_into_rgba(
        &self,
        buf: &mut [u8],
        buf_w: i32,
        buf_h: i32,
        text: &str,
        x: i32,
        y: i32,
        size_px: f32,
        color: Color,
    ) {
        if text.is_empty() || buf_w <= 0 || buf_h <= 0 {
            return;
        }
        let baseline = self
            .font
            .horizontal_line_metrics(size_px)
            .map(|lm| lm.ascent)
            .unwrap_or(size_px * 0.8);

        let mut pen_x = x as f32;
        let mut prev: Option<char> = None;

        for ch in text.chars() {
            if let Some(p) = prev {
                if let Some(kern) = self.font.horizontal_kern(p, ch, size_px) {
                    pen_x += kern;
                }
            }
            let (metrics, bitmap) = self.font.rasterize(ch, size_px);
            let gx = pen_x.round() as i32 + metrics.xmin;
            let gy = y + (baseline - metrics.height as f32 - metrics.ymin as f32).round() as i32;

            for row in 0..metrics.height {
                let py = gy + row as i32;
                if py < 0 || py >= buf_h {
                    continue;
                }
                for col in 0..metrics.width {
                    let px = gx + col as i32;
                    if px < 0 || px >= buf_w {
                        continue;
                    }
                    let cov = bitmap[row * metrics.width + col];
                    if cov == 0 {
                        continue;
                    }
                    let alpha = ((cov as u32 * color.a as u32) / 255) as u8;
                    blend_pixel_raw(
                        buf,
                        buf_w,
                        px,
                        py,
                        Color::rgba(color.r, color.g, color.b, alpha),
                    );
                }
            }

            pen_x += metrics.advance_width;
            prev = Some(ch);
        }
    }

    pub fn draw_on_canvas(
        &self,
        canvas: &mut crate::cart_renderer::PixelCanvas,
        text: &str,
        x: i32,
        y: i32,
        size_px: f32,
        color: Color,
    ) {
        self.draw_into_rgba(
            &mut canvas.data,
            canvas.width,
            canvas.height,
            text,
            x,
            y,
            size_px,
            color,
        );
    }

    pub fn draw_on_canvas_centered(
        &self,
        canvas: &mut crate::cart_renderer::PixelCanvas,
        text: &str,
        center_x: i32,
        y: i32,
        size_px: f32,
        color: Color,
    ) {
        let w = self.measure_width(text, size_px);
        self.draw_on_canvas(canvas, text, center_x - w / 2, y, size_px, color);
    }

    fn rasterize_to_texture(
        &self,
        renderer: &SdlRenderer,
        text: &str,
        size_px: f32,
        color: Color,
    ) -> Option<SdlTexture> {
        let w = self.measure_width(text, size_px).max(1) + 2;
        let h = self.line_height(size_px).max(1) + 2;
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        self.draw_into_rgba(&mut pixels, w, h, text, 1, 1, size_px, color);
        renderer.create_texture_from_rgba(w, h, &pixels).ok()
    }

    fn evict_oldest(&mut self) {
        if let Some(oldest_key) = self
            .cache
            .iter()
            .min_by_key(|(_, v)| v.last_used)
            .map(|(k, _)| k.clone())
        {
            self.cache.remove(&oldest_key);
        }
    }
}

fn blend_pixel_raw(buf: &mut [u8], buf_w: i32, x: i32, y: i32, src: Color) {
    if src.a == 0 {
        return;
    }
    let idx = ((y * buf_w + x) * 4) as usize;
    let sa = src.a as u32;
    let inv = 255 - sa;
    let da = buf[idx + 3] as u32;
    buf[idx] = ((src.r as u32 * sa + buf[idx] as u32 * inv) / 255) as u8;
    buf[idx + 1] = ((src.g as u32 * sa + buf[idx + 1] as u32 * inv) / 255) as u8;
    buf[idx + 2] = ((src.b as u32 * sa + buf[idx + 2] as u32 * inv) / 255) as u8;
    buf[idx + 3] = (sa + (da * inv) / 255).min(255) as u8;
}
