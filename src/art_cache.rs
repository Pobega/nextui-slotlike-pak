use std::collections::HashMap;

use crate::cart_renderer::{render_cartridge, render_disc_media, render_disc_tray};
use crate::library::GameEntry;
use crate::sdl::{SdlRenderer, SdlTexture};
use crate::text::TextEngine;

const MAX_CACHE_SLOTS: usize = 24;
const MAX_RENDERS_PER_FRAME: usize = 2;

struct CachedCart {
    texture: SdlTexture,
    last_used: u64,
}

pub struct ArtCache {
    slots: HashMap<String, CachedCart>,
    active_disc: Option<(String, SdlTexture, SdlTexture)>,
    clock: u64,
    renders_this_frame: usize,
}

impl ArtCache {
    pub fn new() -> Self {
        Self {
            slots: HashMap::with_capacity(MAX_CACHE_SLOTS),
            active_disc: None,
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
    }

    pub fn get_or_render(
        &mut self,
        renderer: &SdlRenderer,
        text_engine: &TextEngine,
        game: &GameEntry,
        priority: bool,
    ) -> Option<&SdlTexture> {
        self.clock = self.clock.wrapping_add(1);
        let stamp = self.clock;

        if self.slots.contains_key(&game.id) {
            if let Some(slot) = self.slots.get_mut(&game.id) {
                slot.last_used = stamp;
            }
            return self.slots.get(&game.id).map(|s| &s.texture);
        }

        if !priority && self.renders_this_frame >= MAX_RENDERS_PER_FRAME {
            return None;
        }
        self.renders_this_frame += 1;

        if self.slots.len() >= MAX_CACHE_SLOTS {
            self.evict_lru();
        }

        let rendered = render_cartridge(game, text_engine);
        let texture = renderer
            .create_texture_from_rgba(rendered.width, rendered.height, &rendered.rgba)
            .ok()?;

        self.slots.insert(
            game.id.clone(),
            CachedCart {
                texture,
                last_used: stamp,
            },
        );
        self.slots.get(&game.id).map(|s| &s.texture)
    }

    pub fn get_or_render_disc_assets(
        &mut self,
        renderer: &SdlRenderer,
        text_engine: &TextEngine,
        game: &GameEntry,
    ) -> Option<(&SdlTexture, &SdlTexture)> {
        let needs_render = !matches!(&self.active_disc, Some((id, _, _)) if id == &game.id);
        if needs_render {
            let tray = render_disc_tray(game);
            let tray_tex = renderer
                .create_texture_from_rgba(tray.width, tray.height, &tray.rgba)
                .ok()?;
            let disc = render_disc_media(game, text_engine);
            let disc_tex = renderer
                .create_texture_from_rgba(disc.width, disc.height, &disc.rgba)
                .ok()?;
            self.active_disc = Some((game.id.clone(), tray_tex, disc_tex));
        }
        self.active_disc
            .as_ref()
            .map(|(_, tray_tex, disc_tex)| (tray_tex, disc_tex))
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
