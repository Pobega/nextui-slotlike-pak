use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::Hash;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use fontdue::Font;
use image::RgbaImage;

use crate::cart_renderer::{
    render_cartridge_for_theme, render_cartridge_with_art_override, render_disc_media_for_theme,
    render_disc_tray_for_theme, render_disc_with_art_override, MediaRenderVariant, PixelCanvas,
    RenderedCart,
};
use crate::console_shapes::{render_console_back_for_shape, render_console_front_for_shape};
use crate::library::GameEntry;
use crate::media_style::{MediaShape, MediaStyle};
use crate::printer_shapes::{render_printer_body, render_sticker_sheet, PrinterDeckLayout};
use crate::scraper::PreviewKey;
use crate::sdl::{Color, SdlRenderer, SdlTexture};
use crate::text::TextEngine;
use crate::theme::{render_backdrop, BackdropPattern, LayoutMode, Theme};
use crate::ui::anim::BackdropBlend;
use crate::ui::draw::{render_wifi_icon_canvas, WifiStatus};

const MAX_CACHE_SLOTS: usize = 64;
const MAX_DISC_SLOTS: usize = 8;
const MAX_BACKDROP_SLOTS: usize = 12;
const MAX_CONSOLE_BACK_SLOTS: usize = 16;
const MAX_CONSOLE_FRONT_SLOTS: usize = 32;
const MAX_STICKER_SLOTS: usize = 12;
const MAX_UPLOADS_PER_FRAME: usize = 2;
const PREWARM_NEIGHBOR_OFFSETS: [isize; 4] = [1, -1, 2, -2];

#[derive(Clone, PartialEq, Eq, Hash)]
struct CartCacheKey {
    game_id: String,
    theme_id: String,
    variant: MediaRenderVariant,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct DiscCacheKey {
    game_id: String,
    theme_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct BackdropKey {
    width: i32,
    height: i32,
    theme_id: String,
    layout: LayoutMode,
    system_bg_q: (u8, u8, u8),
    system_accent_q: (u8, u8, u8),
}

impl BackdropKey {
    fn from_inputs(
        width: i32,
        height: i32,
        theme: &Theme,
        system_bg: Color,
        system_accent: Color,
    ) -> Self {
        let system_bg_q = if theme.system_tint_strength <= 0.001 {
            (0, 0, 0)
        } else {
            quantize_rgb(system_bg)
        };
        let system_accent_q = if theme.spotlight_color.is_some()
            && theme.backdrop_pattern != BackdropPattern::Scanlines
        {
            (0, 0, 0)
        } else {
            quantize_rgb(system_accent)
        };
        Self {
            width,
            height,
            theme_id: theme.cache_key(),
            layout: theme.layout,
            system_bg_q,
            system_accent_q,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct ConsoleBackKey {
    width: i32,
    height: i32,
    theme_id: String,
    layout: LayoutMode,
    shape: MediaShape,
}

#[derive(Clone, PartialEq, Eq, Hash)]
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

pub fn focused_cart_variant(theme: &Theme) -> MediaRenderVariant {
    match theme.layout {
        LayoutMode::EditorialInk => MediaRenderVariant::InkColor,
        _ => MediaRenderVariant::Standard,
    }
}

pub fn neighbor_cart_variant(theme: &Theme) -> MediaRenderVariant {
    match theme.layout {
        LayoutMode::EditorialInk => MediaRenderVariant::InkMono,
        _ => MediaRenderVariant::Standard,
    }
}

struct LruEntry<V> {
    value: V,
    last_used: u64,
}

struct LruCache<K, V> {
    map: HashMap<K, LruEntry<V>>,
    max_slots: usize,
}

impl<K: Eq + Hash + Clone, V> LruCache<K, V> {
    fn new(max_slots: usize) -> Self {
        Self {
            map: HashMap::with_capacity(max_slots),
            max_slots,
        }
    }

    fn clear(&mut self) {
        self.map.clear();
    }

    fn contains_key(&self, key: &K) -> bool {
        self.map.contains_key(key)
    }

    fn get(&self, key: &K) -> Option<&V> {
        self.map.get(key).map(|entry| &entry.value)
    }

    fn touch_and_get(&mut self, key: &K, stamp: u64) -> Option<&V> {
        if let Some(entry) = self.map.get_mut(key) {
            entry.last_used = stamp;
        }
        self.map.get(key).map(|entry| &entry.value)
    }

    fn insert(&mut self, key: K, value: V, stamp: u64) {
        if !self.map.contains_key(&key) && self.map.len() >= self.max_slots {
            self.evict_oldest();
        }
        self.map.insert(
            key,
            LruEntry {
                value,
                last_used: stamp,
            },
        );
    }

    fn evict_oldest(&mut self) {
        if let Some(oldest_key) = self
            .map
            .iter()
            .min_by_key(|(_, entry)| entry.last_used)
            .map(|(k, _)| k.clone())
        {
            self.map.remove(&oldest_key);
        }
    }
}

enum RenderJob {
    Cart {
        generation: u64,
        key: CartCacheKey,
        game: GameEntry,
        theme: Theme,
        font: Arc<Font>,
        priority: bool,
    },
    Disc {
        generation: u64,
        key: DiscCacheKey,
        game: GameEntry,
        theme: Theme,
        font: Arc<Font>,
    },
    ConsoleBack {
        generation: u64,
        key: ConsoleBackKey,
        theme: Theme,
    },
    ConsoleFront {
        generation: u64,
        key: ConsoleFrontKey,
        theme: Theme,
    },
}

impl RenderJob {
    fn generation(&self) -> u64 {
        match self {
            Self::Cart { generation, .. }
            | Self::Disc { generation, .. }
            | Self::ConsoleBack { generation, .. }
            | Self::ConsoleFront { generation, .. } => *generation,
        }
    }

    fn is_priority(&self) -> bool {
        match self {
            Self::Cart { priority, .. } => *priority,
            Self::Disc { .. } | Self::ConsoleBack { .. } | Self::ConsoleFront { .. } => true,
        }
    }
}

enum RenderOutput {
    Cart {
        generation: u64,
        key: CartCacheKey,
        rendered: RenderedCart,
    },
    Disc {
        generation: u64,
        key: DiscCacheKey,
        tray: RenderedCart,
        disc: RenderedCart,
    },
    ConsoleBack {
        generation: u64,
        key: ConsoleBackKey,
        canvas: PixelCanvas,
    },
    ConsoleFront {
        generation: u64,
        key: ConsoleFrontKey,
        canvas: PixelCanvas,
    },
}

impl RenderOutput {
    fn generation(&self) -> u64 {
        match self {
            Self::Cart { generation, .. }
            | Self::Disc { generation, .. }
            | Self::ConsoleBack { generation, .. }
            | Self::ConsoleFront { generation, .. } => *generation,
        }
    }
}

fn worker_loop(job_rx: Receiver<RenderJob>, result_tx: Sender<RenderOutput>) {
    let mut pending: VecDeque<RenderJob> = VecDeque::new();
    let mut latest_gen: u64 = 0;

    loop {
        if pending.is_empty() {
            let Ok(first) = job_rx.recv() else {
                break;
            };
            latest_gen = latest_gen.max(first.generation());
            pending.push_back(first);
        }

        while let Ok(next) = job_rx.try_recv() {
            latest_gen = latest_gen.max(next.generation());
            pending.push_back(next);
        }

        pending.retain(|job| job.generation() >= latest_gen);
        let Some(pick_idx) = pending
            .iter()
            .position(RenderJob::is_priority)
            .or((!pending.is_empty()).then_some(0))
        else {
            continue;
        };
        let Some(job) = pending.remove(pick_idx) else {
            continue;
        };

        let output = execute_render_job(job);
        if result_tx.send(output).is_err() {
            break;
        }
    }
}

fn execute_render_job(job: RenderJob) -> RenderOutput {
    match job {
        RenderJob::Cart {
            generation,
            key,
            game,
            theme,
            font,
            ..
        } => {
            let text_engine = TextEngine::from_shared_font(font);
            let rendered = render_cartridge_for_theme(&game, &text_engine, &theme, key.variant);
            RenderOutput::Cart {
                generation,
                key,
                rendered,
            }
        }
        RenderJob::Disc {
            generation,
            key,
            game,
            theme,
            font,
        } => {
            let text_engine = TextEngine::from_shared_font(font);
            let tray = render_disc_tray_for_theme(&game, &theme);
            let disc = render_disc_media_for_theme(&game, &text_engine, &theme);
            RenderOutput::Disc {
                generation,
                key,
                tray,
                disc,
            }
        }
        RenderJob::ConsoleBack {
            generation,
            key,
            theme,
        } => {
            let canvas = render_console_back_for_shape(key.width, key.height, &theme, key.shape);
            RenderOutput::ConsoleBack {
                generation,
                key,
                canvas,
            }
        }
        RenderJob::ConsoleFront {
            generation,
            key,
            theme,
        } => {
            let canvas = render_console_front_for_shape(
                key.width,
                key.height,
                &theme,
                key.shape,
                key.led_active,
            );
            RenderOutput::ConsoleFront {
                generation,
                key,
                canvas,
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct WifiIconKey {
    width: i32,
    height: i32,
    status: WifiStatus,
    rgba: (u8, u8, u8, u8),
}

#[derive(Clone, PartialEq, Eq)]
struct PrinterPreviewKey {
    game_id: String,
    theme_id: String,
    variant: MediaRenderVariant,
    preview_key: PreviewKey,
    is_disc: bool,
    has_override: bool,
}

#[derive(Clone, PartialEq, Eq)]
struct PrinterDeckKey {
    theme_id: String,
    layout: LayoutMode,
    deck_w: i32,
    deck_h: i32,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct PrinterStickerKey {
    game_id: String,
    preview_key: PreviewKey,
    width: i32,
    height: i32,
    circular: bool,
    with_carrier: bool,
    is_ink: bool,
}

pub struct ArtCache {
    slots: LruCache<CartCacheKey, SdlTexture>,
    discs: LruCache<DiscCacheKey, (SdlTexture, SdlTexture)>,
    backdrops: LruCache<BackdropKey, SdlTexture>,
    console_backs: LruCache<ConsoleBackKey, SdlTexture>,
    console_fronts: LruCache<ConsoleFrontKey, SdlTexture>,
    wifi_icon: Option<(WifiIconKey, SdlTexture)>,
    printer_preview: Option<(PrinterPreviewKey, SdlTexture)>,
    printer_deck: Option<(PrinterDeckKey, SdlTexture)>,
    printer_stickers: LruCache<PrinterStickerKey, SdlTexture>,
    clock: u64,
    generation: u64,
    job_tx: Option<Sender<RenderJob>>,
    result_rx: Receiver<RenderOutput>,
    ready: VecDeque<RenderOutput>,
    in_flight_carts: HashSet<CartCacheKey>,
    in_flight_discs: HashSet<DiscCacheKey>,
    in_flight_console_backs: HashSet<ConsoleBackKey>,
    in_flight_console_fronts: HashSet<ConsoleFrontKey>,
    worker_handle: Option<JoinHandle<()>>,
}

impl Default for ArtCache {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ArtCache {
    fn drop(&mut self) {
        self.job_tx.take();
        if let Some(handle) = self.worker_handle.take() {
            let _ = handle.join();
        }
    }
}

impl ArtCache {
    pub fn new() -> Self {
        let (job_tx, job_rx) = mpsc::channel();
        let (result_tx, result_rx) = mpsc::channel();
        let worker_handle = thread::spawn(move || worker_loop(job_rx, result_tx));

        Self {
            slots: LruCache::new(MAX_CACHE_SLOTS),
            discs: LruCache::new(MAX_DISC_SLOTS),
            backdrops: LruCache::new(MAX_BACKDROP_SLOTS),
            console_backs: LruCache::new(MAX_CONSOLE_BACK_SLOTS),
            console_fronts: LruCache::new(MAX_CONSOLE_FRONT_SLOTS),
            wifi_icon: None,
            printer_preview: None,
            printer_deck: None,
            printer_stickers: LruCache::new(MAX_STICKER_SLOTS),
            clock: 0,
            generation: 1,
            job_tx: Some(job_tx),
            result_rx,
            ready: VecDeque::new(),
            in_flight_carts: HashSet::new(),
            in_flight_discs: HashSet::new(),
            in_flight_console_backs: HashSet::new(),
            in_flight_console_fronts: HashSet::new(),
            worker_handle: Some(worker_handle),
        }
    }

    pub fn begin_frame(&mut self) {}

    pub fn get_or_render_wifi_icon(
        &mut self,
        renderer: &SdlRenderer,
        width: i32,
        height: i32,
        status: WifiStatus,
        color: Color,
    ) -> Option<&SdlTexture> {
        let key = WifiIconKey {
            width,
            height,
            status,
            rgba: (color.r, color.g, color.b, color.a),
        };
        let needs_render = !matches!(&self.wifi_icon, Some((k, _)) if *k == key);
        if needs_render {
            let canvas = render_wifi_icon_canvas(width, height, status, color);
            let tex = renderer
                .create_texture_from_rgba(canvas.width, canvas.height, &canvas.data)
                .ok()?;
            self.wifi_icon = Some((key, tex));
        }
        self.wifi_icon.as_ref().map(|(_, tex)| tex)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn get_or_render_printer_preview(
        &mut self,
        renderer: &SdlRenderer,
        text_engine: &TextEngine,
        game: &GameEntry,
        theme: &Theme,
        preview_key: &PreviewKey,
        art_override: Option<&RgbaImage>,
        is_disc: bool,
    ) -> Option<&SdlTexture> {
        let variant = focused_cart_variant(theme);
        let key = PrinterPreviewKey {
            game_id: game.id.clone(),
            theme_id: theme.cache_key(),
            variant,
            preview_key: preview_key.clone(),
            is_disc,
            has_override: art_override.is_some(),
        };
        let needs_render = !matches!(&self.printer_preview, Some((k, _)) if *k == key);
        if needs_render {
            let rendered = if is_disc {
                render_disc_with_art_override(game, text_engine, theme, art_override)
            } else {
                render_cartridge_with_art_override(game, text_engine, theme, variant, art_override)
            };
            let tex = renderer
                .create_texture_from_rgba(rendered.width, rendered.height, &rendered.rgba)
                .ok()?;
            self.printer_preview = Some((key, tex));
        }
        self.printer_preview.as_ref().map(|(_, tex)| tex)
    }

    pub fn get_or_render_printer_deck(
        &mut self,
        renderer: &SdlRenderer,
        layout: &PrinterDeckLayout,
        theme: &Theme,
    ) -> Option<&SdlTexture> {
        let key = PrinterDeckKey {
            theme_id: theme.cache_key(),
            layout: theme.layout,
            deck_w: layout.deck_w,
            deck_h: layout.deck_h,
        };
        let needs_render = !matches!(&self.printer_deck, Some((k, _)) if *k == key);
        if needs_render {
            let rendered = render_printer_body(layout, theme);
            let tex = renderer
                .create_texture_from_rgba(rendered.width, rendered.height, &rendered.rgba)
                .ok()?;
            self.printer_deck = Some((key, tex));
        }
        self.printer_deck.as_ref().map(|(_, tex)| tex)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn get_or_render_printer_sticker(
        &mut self,
        renderer: &SdlRenderer,
        game_id: &str,
        preview_key: &PreviewKey,
        art: &RgbaImage,
        width: i32,
        height: i32,
        circular: bool,
        with_carrier: bool,
        is_ink: bool,
    ) -> Option<&SdlTexture> {
        let key = PrinterStickerKey {
            game_id: game_id.to_string(),
            preview_key: preview_key.clone(),
            width,
            height,
            circular,
            with_carrier,
            is_ink,
        };
        if !self.printer_stickers.contains_key(&key) {
            let rendered = render_sticker_sheet(art, width, height, circular, with_carrier, is_ink);
            let tex = renderer
                .create_texture_from_rgba(rendered.width, rendered.height, &rendered.rgba)
                .ok()?;
            let stamp = self.next_stamp();
            self.printer_stickers.insert(key.clone(), tex, stamp);
        }
        let stamp = self.next_stamp();
        self.printer_stickers.touch_and_get(&key, stamp)
    }

    pub fn invalidate_game(&mut self, game_id: &str) {
        self.generation = self.generation.wrapping_add(1);
        self.slots.map.retain(|k, _| k.game_id != game_id);
        self.discs.map.retain(|k, _| k.game_id != game_id);
        self.printer_stickers
            .map
            .retain(|k, _| k.game_id != game_id);
        if matches!(&self.printer_preview, Some((k, _)) if k.game_id == game_id) {
            self.printer_preview = None;
        }
        self.ready.retain(|output| match output {
            RenderOutput::Cart { key, .. } => key.game_id != game_id,
            RenderOutput::Disc { key, .. } => key.game_id != game_id,
            RenderOutput::ConsoleBack { .. } | RenderOutput::ConsoleFront { .. } => true,
        });
        self.in_flight_carts.clear();
        self.in_flight_discs.clear();
        self.in_flight_console_backs.clear();
        self.in_flight_console_fronts.clear();
    }

    pub fn clear(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.slots.clear();
        self.discs.clear();
        self.backdrops.clear();
        self.console_backs.clear();
        self.console_fronts.clear();
        self.wifi_icon = None;
        self.printer_preview = None;
        self.printer_deck = None;
        self.printer_stickers.clear();
        self.ready.clear();
        self.in_flight_carts.clear();
        self.in_flight_discs.clear();
        self.in_flight_console_backs.clear();
        self.in_flight_console_fronts.clear();
    }

    fn next_stamp(&mut self) -> u64 {
        self.clock = self.clock.wrapping_add(1);
        self.clock
    }

    fn drain_worker_results(&mut self) {
        while let Ok(output) = self.result_rx.try_recv() {
            if output.generation() != self.generation {
                continue;
            }
            match &output {
                RenderOutput::Cart { key, .. } => {
                    self.in_flight_carts.remove(key);
                    if self.slots.contains_key(key) {
                        continue;
                    }
                }
                RenderOutput::Disc { key, .. } => {
                    self.in_flight_discs.remove(key);
                    if self.discs.contains_key(key) {
                        continue;
                    }
                }
                RenderOutput::ConsoleBack { key, .. } => {
                    self.in_flight_console_backs.remove(key);
                    if self.console_backs.contains_key(key) {
                        continue;
                    }
                }
                RenderOutput::ConsoleFront { key, .. } => {
                    self.in_flight_console_fronts.remove(key);
                    if self.console_fronts.contains_key(key) {
                        continue;
                    }
                }
            }
            self.ready.push_back(output);
        }
    }

    pub fn pump_uploads(&mut self, renderer: &SdlRenderer) {
        self.drain_worker_results();

        let mut uploads = 0;
        while uploads < MAX_UPLOADS_PER_FRAME {
            let Some(output) = self.ready.pop_front() else {
                break;
            };
            if output.generation() != self.generation {
                continue;
            }
            let stamp = self.next_stamp();
            match output {
                RenderOutput::Cart { key, rendered, .. } => {
                    if self.slots.contains_key(&key) {
                        continue;
                    }
                    if let Ok(tex) = renderer.create_texture_from_rgba(
                        rendered.width,
                        rendered.height,
                        &rendered.rgba,
                    ) {
                        self.slots.insert(key, tex, stamp);
                        uploads += 1;
                    }
                }
                RenderOutput::Disc {
                    key, tray, disc, ..
                } => {
                    if self.discs.contains_key(&key) {
                        continue;
                    }
                    if let (Ok(tray_tex), Ok(disc_tex)) = (
                        renderer.create_texture_from_rgba(tray.width, tray.height, &tray.rgba),
                        renderer.create_texture_from_rgba(disc.width, disc.height, &disc.rgba),
                    ) {
                        self.discs.insert(key, (tray_tex, disc_tex), stamp);
                        uploads += 1;
                    }
                }
                RenderOutput::ConsoleBack { key, canvas, .. } => {
                    if self.console_backs.contains_key(&key) {
                        continue;
                    }
                    if let Ok(tex) =
                        renderer.create_texture_from_rgba(canvas.width, canvas.height, &canvas.data)
                    {
                        self.console_backs.insert(key, tex, stamp);
                        uploads += 1;
                    }
                }
                RenderOutput::ConsoleFront { key, canvas, .. } => {
                    if self.console_fronts.contains_key(&key) {
                        continue;
                    }
                    if let Ok(tex) =
                        renderer.create_texture_from_rgba(canvas.width, canvas.height, &canvas.data)
                    {
                        self.console_fronts.insert(key, tex, stamp);
                        uploads += 1;
                    }
                }
            }
        }
    }

    pub fn prewarm_initial_cart(
        &mut self,
        renderer: &SdlRenderer,
        text_engine: &TextEngine,
        game: &GameEntry,
        theme: &Theme,
    ) {
        let variant = focused_cart_variant(theme);
        let key = CartCacheKey {
            game_id: game.id.clone(),
            theme_id: theme.cache_key(),
            variant,
        };
        if self.slots.contains_key(&key) {
            return;
        }
        let rendered = render_cartridge_for_theme(game, text_engine, theme, variant);
        if let Ok(tex) =
            renderer.create_texture_from_rgba(rendered.width, rendered.height, &rendered.rgba)
        {
            let stamp = self.next_stamp();
            self.slots.insert(key, tex, stamp);
        }
    }

    pub fn prewarm_for_focus(
        &mut self,
        width: i32,
        height: i32,
        text_engine: &TextEngine,
        games: &[GameEntry],
        focus_idx: usize,
        theme: &Theme,
    ) {
        let Some(focused) = games.get(focus_idx) else {
            return;
        };
        let font = text_engine.shared_font();
        let focus_variant = focused_cart_variant(theme);
        self.enqueue_cart(focused, theme, focus_variant, &font, true);

        let style = MediaStyle::for_game(focused);
        if style.shape.is_disc_based() {
            self.enqueue_disc(focused, theme, &font);
        }
        self.enqueue_console_back(width, height, theme, style.shape);
        self.enqueue_console_front(width, height, theme, style.shape, false);
        self.enqueue_console_front(width, height, theme, style.shape, true);

        if games.len() <= 1 {
            return;
        }
        let neighbor_variant = neighbor_cart_variant(theme);
        let len_isize = games.len() as isize;
        for offset in PREWARM_NEIGHBOR_OFFSETS {
            let idx = (focus_idx as isize + offset).rem_euclid(len_isize) as usize;
            if idx == focus_idx {
                continue;
            }
            let neighbor = &games[idx];
            self.enqueue_cart(neighbor, theme, neighbor_variant, &font, false);
            if offset.abs() == 1 && focus_variant != neighbor_variant {
                self.enqueue_cart(neighbor, theme, focus_variant, &font, false);
            }
        }
    }

    fn enqueue_cart(
        &mut self,
        game: &GameEntry,
        theme: &Theme,
        variant: MediaRenderVariant,
        font: &Arc<Font>,
        priority: bool,
    ) -> bool {
        let key = CartCacheKey {
            game_id: game.id.clone(),
            theme_id: theme.cache_key(),
            variant,
        };
        if self.slots.contains_key(&key) || !self.in_flight_carts.insert(key.clone()) {
            return false;
        }
        if let Some(tx) = &self.job_tx {
            let sent = tx.send(RenderJob::Cart {
                generation: self.generation,
                key: key.clone(),
                game: game.clone(),
                theme: theme.clone(),
                font: Arc::clone(font),
                priority,
            });
            if sent.is_ok() {
                return true;
            }
        }
        self.in_flight_carts.remove(&key);
        false
    }

    fn enqueue_disc(&mut self, game: &GameEntry, theme: &Theme, font: &Arc<Font>) -> bool {
        let key = DiscCacheKey {
            game_id: game.id.clone(),
            theme_id: theme.cache_key(),
        };
        if self.discs.contains_key(&key) || !self.in_flight_discs.insert(key.clone()) {
            return false;
        }
        if let Some(tx) = &self.job_tx {
            let sent = tx.send(RenderJob::Disc {
                generation: self.generation,
                key: key.clone(),
                game: game.clone(),
                theme: theme.clone(),
                font: Arc::clone(font),
            });
            if sent.is_ok() {
                return true;
            }
        }
        self.in_flight_discs.remove(&key);
        false
    }

    fn enqueue_console_back(
        &mut self,
        width: i32,
        height: i32,
        theme: &Theme,
        shape: MediaShape,
    ) -> bool {
        let key = ConsoleBackKey {
            width,
            height,
            theme_id: theme.cache_key(),
            layout: theme.layout,
            shape,
        };
        if self.console_backs.contains_key(&key)
            || !self.in_flight_console_backs.insert(key.clone())
        {
            return false;
        }
        if let Some(tx) = &self.job_tx {
            let sent = tx.send(RenderJob::ConsoleBack {
                generation: self.generation,
                key: key.clone(),
                theme: theme.clone(),
            });
            if sent.is_ok() {
                return true;
            }
        }
        self.in_flight_console_backs.remove(&key);
        false
    }

    fn enqueue_console_front(
        &mut self,
        width: i32,
        height: i32,
        theme: &Theme,
        shape: MediaShape,
        led_active: bool,
    ) -> bool {
        let key = ConsoleFrontKey {
            width,
            height,
            theme_id: theme.cache_key(),
            layout: theme.layout,
            shape,
            led_active,
        };
        if self.console_fronts.contains_key(&key)
            || !self.in_flight_console_fronts.insert(key.clone())
        {
            return false;
        }
        if let Some(tx) = &self.job_tx {
            let sent = tx.send(RenderJob::ConsoleFront {
                generation: self.generation,
                key: key.clone(),
                theme: theme.clone(),
            });
            if sent.is_ok() {
                return true;
            }
        }
        self.in_flight_console_fronts.remove(&key);
        false
    }

    pub fn get_or_render(
        &mut self,
        text_engine: &TextEngine,
        game: &GameEntry,
        theme: &Theme,
        variant: MediaRenderVariant,
        priority: bool,
    ) -> Option<&SdlTexture> {
        let stamp = self.next_stamp();
        let key = CartCacheKey {
            game_id: game.id.clone(),
            theme_id: theme.cache_key(),
            variant,
        };

        if self.slots.contains_key(&key) {
            return self.slots.touch_and_get(&key, stamp);
        }

        let font = text_engine.shared_font();
        self.enqueue_cart(game, theme, variant, &font, priority);
        None
    }

    pub fn get_or_render_disc_assets(
        &mut self,
        renderer: &SdlRenderer,
        text_engine: &TextEngine,
        game: &GameEntry,
        theme: &Theme,
    ) -> Option<(&SdlTexture, &SdlTexture)> {
        let stamp = self.next_stamp();
        let key = DiscCacheKey {
            game_id: game.id.clone(),
            theme_id: theme.cache_key(),
        };
        if !self.discs.contains_key(&key) {
            let tray = render_disc_tray_for_theme(game, theme);
            let tray_tex = renderer
                .create_texture_from_rgba(tray.width, tray.height, &tray.rgba)
                .ok()?;
            let disc = render_disc_media_for_theme(game, text_engine, theme);
            let disc_tex = renderer
                .create_texture_from_rgba(disc.width, disc.height, &disc.rgba)
                .ok()?;
            self.in_flight_discs.remove(&key);
            self.discs.insert(key.clone(), (tray_tex, disc_tex), stamp);
            return self
                .discs
                .get(&key)
                .map(|(tray_tex, disc_tex)| (tray_tex, disc_tex));
        }
        self.discs
            .touch_and_get(&key, stamp)
            .map(|(tray_tex, disc_tex)| (tray_tex, disc_tex))
    }

    fn ensure_backdrop(
        &mut self,
        renderer: &SdlRenderer,
        key: &BackdropKey,
        theme: &Theme,
        system_bg: Color,
        system_accent: Color,
    ) {
        let stamp = self.next_stamp();
        if self.backdrops.contains_key(key) {
            let _ = self.backdrops.touch_and_get(key, stamp);
            return;
        }
        let canvas = render_backdrop(key.width, key.height, theme, system_bg, system_accent);
        if let Ok(tex) =
            renderer.create_texture_from_rgba(canvas.width, canvas.height, &canvas.data)
        {
            self.backdrops.insert(key.clone(), tex, stamp);
        }
    }

    pub fn get_backdrop_pair(
        &mut self,
        renderer: &SdlRenderer,
        width: i32,
        height: i32,
        theme: &Theme,
        blend: &BackdropBlend,
    ) -> (Option<&SdlTexture>, Option<&SdlTexture>) {
        let target_key =
            BackdropKey::from_inputs(width, height, theme, blend.target_bg, blend.target_accent);
        self.ensure_backdrop(
            renderer,
            &target_key,
            theme,
            blend.target_bg,
            blend.target_accent,
        );

        if blend.prev_overlay_alpha() > 0 {
            let prev_key =
                BackdropKey::from_inputs(width, height, theme, blend.prev_bg, blend.prev_accent);
            if prev_key != target_key {
                self.ensure_backdrop(renderer, &prev_key, theme, blend.prev_bg, blend.prev_accent);
                return (
                    self.backdrops.get(&prev_key),
                    self.backdrops.get(&target_key),
                );
            }
        }

        (None, self.backdrops.get(&target_key))
    }

    pub fn get_or_render_console_back(
        &mut self,
        renderer: &SdlRenderer,
        width: i32,
        height: i32,
        theme: &Theme,
        shape: MediaShape,
    ) -> Option<&SdlTexture> {
        let stamp = self.next_stamp();
        let key = ConsoleBackKey {
            width,
            height,
            theme_id: theme.cache_key(),
            layout: theme.layout,
            shape,
        };
        if !self.console_backs.contains_key(&key) {
            let canvas = render_console_back_for_shape(width, height, theme, shape);
            let tex = renderer
                .create_texture_from_rgba(canvas.width, canvas.height, &canvas.data)
                .ok()?;
            self.in_flight_console_backs.remove(&key);
            self.console_backs.insert(key.clone(), tex, stamp);
            return self.console_backs.get(&key);
        }
        self.console_backs.touch_and_get(&key, stamp)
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
        let stamp = self.next_stamp();
        let key = ConsoleFrontKey {
            width,
            height,
            theme_id: theme.cache_key(),
            layout: theme.layout,
            shape,
            led_active,
        };
        if !self.console_fronts.contains_key(&key) {
            let canvas = render_console_front_for_shape(width, height, theme, shape, led_active);
            let tex = renderer
                .create_texture_from_rgba(canvas.width, canvas.height, &canvas.data)
                .ok()?;
            self.in_flight_console_fronts.remove(&key);
            self.console_fronts.insert(key.clone(), tex, stamp);
            return self.console_fronts.get(&key);
        }
        self.console_fronts.touch_and_get(&key, stamp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeRegistry;
    use std::path::PathBuf;

    fn sample_game(id: &str) -> GameEntry {
        GameEntry {
            id: id.to_string(),
            title: id.to_string(),
            raw_name: id.to_string(),
            system_tag: "GBA".to_string(),
            system_name: "Game Boy Advance".to_string(),
            rom_path: PathBuf::from(format!("/roms/GBA/{id}.gba")),
            emu_path: PathBuf::from("/Emus/tg5040/GBA.pak/launch.sh"),
            boxart_path: None,
            rel_path: format!("GBA/{id}.gba"),
            alias: None,
        }
    }

    #[test]
    fn backdrop_key_normalizes_unused_system_colors() {
        let registry = ThemeRegistry::builtin_only();
        let mut theme = registry
            .get(0)
            .resolved_for_appearance(crate::config::AppearanceMode::Dark);
        theme.system_tint_strength = 0.0;
        theme.spotlight_color = Some(Color::rgb(255, 255, 255));
        theme.backdrop_pattern = BackdropPattern::Smooth;

        let k1 = BackdropKey::from_inputs(
            640,
            480,
            &theme,
            Color::rgb(20, 40, 60),
            Color::rgb(200, 100, 50),
        );
        let k2 = BackdropKey::from_inputs(
            640,
            480,
            &theme,
            Color::rgb(90, 120, 150),
            Color::rgb(10, 220, 180),
        );
        assert_eq!(k1.system_bg_q, (0, 0, 0));
        assert_eq!(k1.system_accent_q, (0, 0, 0));
        assert_eq!(k1, k2);

        theme.backdrop_pattern = BackdropPattern::Scanlines;
        let k_scan_a = BackdropKey::from_inputs(
            640,
            480,
            &theme,
            Color::rgb(20, 40, 60),
            Color::rgb(200, 100, 50),
        );
        let k_scan_b = BackdropKey::from_inputs(
            640,
            480,
            &theme,
            Color::rgb(20, 40, 60),
            Color::rgb(12, 220, 180),
        );
        assert_ne!(k_scan_a.system_accent_q, (0, 0, 0));
        assert_ne!(k_scan_a, k_scan_b);
    }

    #[test]
    fn worker_queue_deduplicates_and_invalidates_stale_generations() {
        let mut cache = ArtCache::new();
        let text = TextEngine::load(None).expect("embedded font loads");
        let font = text.shared_font();
        let theme = ThemeRegistry::builtin_only()
            .get(0)
            .resolved_for_appearance(crate::config::AppearanceMode::Dark);
        let game = sample_game("test_game");

        assert!(cache.enqueue_cart(&game, &theme, MediaRenderVariant::Standard, &font, true));
        assert!(!cache.enqueue_cart(&game, &theme, MediaRenderVariant::Standard, &font, true));
        assert_eq!(cache.in_flight_carts.len(), 1);

        let stale_gen = cache.generation;
        cache.clear();
        assert_ne!(cache.generation, stale_gen);
        assert!(cache.in_flight_carts.is_empty());

        let key = CartCacheKey {
            game_id: game.id.clone(),
            theme_id: theme.cache_key(),
            variant: MediaRenderVariant::Standard,
        };
        let rendered =
            render_cartridge_for_theme(&game, &text, &theme, MediaRenderVariant::Standard);
        cache.ready.push_back(RenderOutput::Cart {
            generation: stale_gen,
            key: key.clone(),
            rendered,
        });

        let popped = cache.ready.pop_front().unwrap();
        assert_ne!(popped.generation(), cache.generation);
        assert!(cache.enqueue_cart(&game, &theme, MediaRenderVariant::Standard, &font, true));
    }

    #[test]
    fn invalidate_game_evicts_target_and_bumps_generation() {
        let mut cache = ArtCache::new();
        let text = TextEngine::load(None).expect("embedded font loads");
        let theme = ThemeRegistry::builtin_only()
            .get(0)
            .resolved_for_appearance(crate::config::AppearanceMode::Dark);
        let target = sample_game("target_game");
        let other = sample_game("other_game");

        let target_key = CartCacheKey {
            game_id: target.id.clone(),
            theme_id: theme.cache_key(),
            variant: MediaRenderVariant::Standard,
        };
        let other_key = CartCacheKey {
            game_id: other.id.clone(),
            theme_id: theme.cache_key(),
            variant: MediaRenderVariant::Standard,
        };

        cache.ready.push_back(RenderOutput::Cart {
            generation: cache.generation,
            key: target_key.clone(),
            rendered: render_cartridge_for_theme(
                &target,
                &text,
                &theme,
                MediaRenderVariant::Standard,
            ),
        });
        cache.ready.push_back(RenderOutput::Cart {
            generation: cache.generation,
            key: other_key.clone(),
            rendered: render_cartridge_for_theme(
                &other,
                &text,
                &theme,
                MediaRenderVariant::Standard,
            ),
        });
        cache.in_flight_carts.insert(target_key.clone());

        let prev_gen = cache.generation;
        cache.invalidate_game(&target.id);

        assert_ne!(cache.generation, prev_gen);
        assert!(cache.in_flight_carts.is_empty());
        assert_eq!(cache.ready.len(), 1);
        assert!(matches!(
            cache.ready.front(),
            Some(RenderOutput::Cart { key, .. }) if key == &other_key
        ));
    }
}
