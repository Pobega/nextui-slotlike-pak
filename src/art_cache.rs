use std::collections::HashMap;

use crate::cart_renderer::{
    render_cartridge_for_theme, render_disc_media_for_theme, render_disc_tray_for_theme,
    MediaRenderVariant,
};
use crate::console_shapes::{render_console_back_for_shape, render_console_front_for_shape};
use crate::library::GameEntry;
use crate::media_style::MediaShape;
use crate::sdl::{Color, SdlRenderer, SdlTexture};
use crate::text::TextEngine;
use crate::theme::{render_backdrop, LayoutMode, Theme};

const MAX_CACHE_SLOTS: usize = 36;
const MAX_RENDERS_PER_FRAME: usize = 3;

#[derive(Clone, PartialEq, Eq, Hash)]
struct CartCacheKey {
    game_id: String,
    theme_id: String,
    variant: MediaRenderVariant,
}

#[derive(Clone, PartialEq, Eq)]
struct DiscCacheKey {
    game_id: String,
    theme_id: String,
}

#[derive(Clone, PartialEq, Eq)]
struct BackdropKey {
    width: i32,
    height: i32,
    theme_id: String,
    layout: LayoutMode,
    system_bg_q: (u8, u8, u8),
    system_accent_q: (u8, u8, u8),
}

#[derive(Clone, PartialEq, Eq)]
struct ConsoleBackKey {
    width: i32,
    height: i32,
    theme_id: String,
    layout: LayoutMode,
    shape: MediaShape,
}

#[derive(Clone, PartialEq, Eq)]
struct ConsoleFrontKey {
    width: i32,
    height: i32,
    theme_id: String,
    layout: LayoutMode,
    shape: MediaShape,
    led_active: bool,
}

fn quantize_rgb(c: Color) -> (u8, u8, u8) {
    (c.r & !3, c.g & !3, c.b & !3)
}

struct CachedCart {
    texture: SdlTexture,
    last_used: u64,
}

pub struct ArtCache {
    slots: HashMap<CartCacheKey, CachedCart>,
    active_disc: Option<(DiscCacheKey, SdlTexture, SdlTexture)>,
    backdrop: Option<(BackdropKey, SdlTexture)>,
    console_back: Option<(ConsoleBackKey, SdlTexture)>,
    console_front: Option<(ConsoleFrontKey, SdlTexture)>,
    clock: u64,
    renders_this_frame: usize,
}

impl Default for ArtCache {
    fn default() -> Self {
        Self::new()
    }
}

impl ArtCache {
    pub fn new() -> Self {
        Self {
            slots: HashMap::with_capacity(MAX_CACHE_SLOTS),
            active_disc: None,
            backdrop: None,
            console_back: None,
            console_front: None,
            clock: 0,
            renders_this_frame: 0,
        }
    }

    pub fn begin_frame(&mut self) {
        self.renders_this_frame = 0;
    }

    pub fn clear(&mut self) {
        self.slots.clear();
        self.active_disc = None;
        self.backdrop = None;
        self.console_back = None;
        self.console_front = None;
    }

    pub fn get_or_render(
        &mut self,
        renderer: &SdlRenderer,
        text_engine: &TextEngine,
        game: &GameEntry,
        theme: &Theme,
        variant: MediaRenderVariant,
        priority: bool,
    ) -> Option<&SdlTexture> {
        self.clock = self.clock.wrapping_add(1);
        let stamp = self.clock;

        let key = CartCacheKey {
            game_id: game.id.clone(),
            theme_id: theme.cache_key(),
            variant,
        };

        if self.slots.contains_key(&key) {
            if let Some(slot) = self.slots.get_mut(&key) {
                slot.last_used = stamp;
            }
            return self.slots.get(&key).map(|s| &s.texture);
        }

        if !priority && self.renders_this_frame >= MAX_RENDERS_PER_FRAME {
            return None;
        }
        self.renders_this_frame += 1;

        if self.slots.len() >= MAX_CACHE_SLOTS {
            self.evict_lru();
        }

        let rendered = render_cartridge_for_theme(game, text_engine, theme, variant);
        let texture = renderer
            .create_texture_from_rgba(rendered.width, rendered.height, &rendered.rgba)
            .ok()?;

        self.slots.insert(
            key.clone(),
            CachedCart {
                texture,
                last_used: stamp,
            },
        );
        self.slots.get(&key).map(|s| &s.texture)
    }

    pub fn get_or_render_disc_assets(
        &mut self,
        renderer: &SdlRenderer,
        text_engine: &TextEngine,
        game: &GameEntry,
        theme: &Theme,
    ) -> Option<(&SdlTexture, &SdlTexture)> {
        let key = DiscCacheKey {
            game_id: game.id.clone(),
            theme_id: theme.cache_key(),
        };
        let needs_render = !matches!(&self.active_disc, Some((k, _, _)) if k == &key);
        if needs_render {
            let tray = render_disc_tray_for_theme(game, theme);
            let tray_tex = renderer
                .create_texture_from_rgba(tray.width, tray.height, &tray.rgba)
                .ok()?;
            let disc = render_disc_media_for_theme(game, text_engine, theme);
            let disc_tex = renderer
                .create_texture_from_rgba(disc.width, disc.height, &disc.rgba)
                .ok()?;
            self.active_disc = Some((key, tray_tex, disc_tex));
        }
        self.active_disc
            .as_ref()
            .map(|(_, tray_tex, disc_tex)| (tray_tex, disc_tex))
    }

    pub fn get_or_render_backdrop(
        &mut self,
        renderer: &SdlRenderer,
        width: i32,
        height: i32,
        theme: &Theme,
        system_bg: Color,
        system_accent: Color,
    ) -> Option<&SdlTexture> {
        let key = BackdropKey {
            width,
            height,
            theme_id: theme.cache_key(),
            layout: theme.layout,
            system_bg_q: quantize_rgb(system_bg),
            system_accent_q: quantize_rgb(system_accent),
        };
        let needs_render = !matches!(&self.backdrop, Some((k, _)) if k == &key);
        if needs_render {
            let canvas = render_backdrop(width, height, theme, system_bg, system_accent);
            let tex = renderer
                .create_texture_from_rgba(canvas.width, canvas.height, &canvas.data)
                .ok()?;
            self.backdrop = Some((key, tex));
        }
        self.backdrop.as_ref().map(|(_, tex)| tex)
    }

    pub fn get_or_render_console_back(
        &mut self,
        renderer: &SdlRenderer,
        width: i32,
        height: i32,
        theme: &Theme,
        shape: MediaShape,
    ) -> Option<&SdlTexture> {
        let key = ConsoleBackKey {
            width,
            height,
            theme_id: theme.cache_key(),
            layout: theme.layout,
            shape,
        };
        let needs_render = !matches!(&self.console_back, Some((k, _)) if k == &key);
        if needs_render {
            let canvas = render_console_back_for_shape(width, height, theme, shape);
            let tex = renderer
                .create_texture_from_rgba(canvas.width, canvas.height, &canvas.data)
                .ok()?;
            self.console_back = Some((key, tex));
        }
        self.console_back.as_ref().map(|(_, tex)| tex)
    }

    pub fn get_or_render_console_front(
        &mut self,
        renderer: &SdlRenderer,
        width: i32,
        height: i32,
        theme: &Theme,
        shape: MediaShape,
        led_active: bool,
    ) -> Option<&SdlTexture> {
        let key = ConsoleFrontKey {
            width,
            height,
            theme_id: theme.cache_key(),
            layout: theme.layout,
            shape,
            led_active,
        };
        let needs_render = !matches!(&self.console_front, Some((k, _)) if k == &key);
        if needs_render {
            let canvas = render_console_front_for_shape(width, height, theme, shape, led_active);
            let tex = renderer
                .create_texture_from_rgba(canvas.width, canvas.height, &canvas.data)
                .ok()?;
            self.console_front = Some((key, tex));
        }
        self.console_front.as_ref().map(|(_, tex)| tex)
    }

    fn evict_lru(&mut self) {
        if let Some(oldest_key) = self
            .slots
            .iter()
            .min_by_key(|(_, v)| v.last_used)
            .map(|(k, _)| k.clone())
        {
            self.slots.remove(&oldest_key);
        }
    }
}
