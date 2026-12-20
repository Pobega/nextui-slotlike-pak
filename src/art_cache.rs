use std::collections::{HashSet, VecDeque};
use std::num::NonZeroUsize;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use fontdue::Font;
use image::RgbaImage;
use lru::LruCache;

use crate::cart_renderer::{
    render_cartridge_for_theme, render_cartridge_with_art_override, render_disc_media_for_theme,
    render_disc_tray_for_theme, render_disc_with_art_override, MediaRenderVariant, PixelCanvas,
    RenderedCart,
};
use crate::console_shapes::{
    render_clamshell_lid_rim, render_clamshell_lid_top, render_clamshell_lid_under,
    render_clamshell_spindle_cap, render_console_back_for_shape, render_console_front_for_shape,
    render_psp_umd_door,
};
use crate::hardware_controls::{render_hardware_control_canvases, HardwareControlGeometry};
use crate::library::GameEntry;
use crate::media_style::{MediaShape, MediaStyle};
use crate::osd::AudioOutput;
use crate::printer_shapes::{
    render_printer_back, render_printer_front, render_sticker_sheet, PrinterDeckLayout,
};
use crate::scraper::PreviewKey;
use crate::sdl::{Color, SdlRenderer, SdlTexture};
use crate::text::TextEngine;
use crate::theme::{render_backdrop, BackdropPattern, LayoutMode, Theme};
use crate::ui::anim::BackdropBlend;
use crate::ui::draw::{render_audio_icon_rgba, render_wifi_icon_canvas, WifiStatus};

const MAX_CACHE_SLOTS: NonZeroUsize = NonZeroUsize::new(64).unwrap();
const MAX_DISC_SLOTS: NonZeroUsize = NonZeroUsize::new(8).unwrap();
const MAX_BACKDROP_SLOTS: NonZeroUsize = NonZeroUsize::new(12).unwrap();
const MAX_CONSOLE_BACK_SLOTS: NonZeroUsize = NonZeroUsize::new(16).unwrap();
const MAX_CONSOLE_FRONT_SLOTS: NonZeroUsize = NonZeroUsize::new(32).unwrap();
const MAX_STICKER_SLOTS: NonZeroUsize = NonZeroUsize::new(12).unwrap();
const MAX_UPLOADS_PER_FRAME: usize = 2;
const PREWARM_NEIGHBOR_OFFSETS: [isize; 4] = [1, -1, 2, -2];
const CART_FADE_IN_MS: f32 = 120.0;

struct CachedCart {
    tex: SdlTexture,
    uploaded_at_ms: Option<u32>,
}

fn cart_fade_progress(uploaded_at_ms: Option<u32>, now_ms: u32) -> f32 {
    let Some(t) = uploaded_at_ms else {
        return 1.0;
    };
    let p = (now_ms.saturating_sub(t) as f32 / CART_FADE_IN_MS).clamp(0.0, 1.0);
    1.0 - (1.0 - p).powi(3)
}

fn visible_neighbor_offsets(layout: LayoutMode) -> &'static [isize] {
    match layout {
        LayoutMode::SingleHero => &[],
        LayoutMode::EditorialInk | LayoutMode::HifiGeometric => &[1, -1],
        LayoutMode::CardFan => &[1, -1, 2, -2],
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct CartCacheKey {
    game_id: String,
    theme_id: String,
    variant: MediaRenderVariant,
    shape: MediaShape,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct DiscCacheKey {
    game_id: String,
    theme_id: String,
    shape: MediaShape,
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

pub struct ClamshellTextures {
    pub spindle_cap: SdlTexture,
    pub lid_top: SdlTexture,
    pub lid_under: SdlTexture,
    pub lid_rim: SdlTexture,
}

struct ClamshellCanvases {
    spindle_cap: PixelCanvas,
    lid_top: PixelCanvas,
    lid_under: PixelCanvas,
    lid_rim: PixelCanvas,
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

pub fn focused_cart_back_variant(theme: &Theme) -> MediaRenderVariant {
    match theme.layout {
        LayoutMode::EditorialInk => MediaRenderVariant::InkBack,
        _ => MediaRenderVariant::StandardBack,
    }
}

pub fn neighbor_cart_variant(theme: &Theme) -> MediaRenderVariant {
    match theme.layout {
        LayoutMode::EditorialInk => MediaRenderVariant::InkMono,
        _ => MediaRenderVariant::Standard,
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
    ClamshellAssets {
        generation: u64,
        key: ConsoleBackKey,
        theme: Theme,
    },
}

impl RenderJob {
    fn generation(&self) -> u64 {
        match self {
            Self::Cart { generation, .. }
            | Self::Disc { generation, .. }
            | Self::ConsoleBack { generation, .. }
            | Self::ConsoleFront { generation, .. }
            | Self::ClamshellAssets { generation, .. } => *generation,
        }
    }

    fn is_priority(&self) -> bool {
        match self {
            Self::Cart { priority, .. } => *priority,
            Self::Disc { .. }
            | Self::ConsoleBack { .. }
            | Self::ConsoleFront { .. }
            | Self::ClamshellAssets { .. } => true,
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
    ClamshellAssets {
        generation: u64,
        key: ConsoleBackKey,
        canvases: ClamshellCanvases,
    },
}

impl RenderOutput {
    fn generation(&self) -> u64 {
        match self {
            Self::Cart { generation, .. }
            | Self::Disc { generation, .. }
            | Self::ConsoleBack { generation, .. }
            | Self::ConsoleFront { generation, .. }
            | Self::ClamshellAssets { generation, .. } => *generation,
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
        RenderJob::ClamshellAssets {
            generation,
            key,
            theme,
        } => {
            let canvases = ClamshellCanvases {
                spindle_cap: render_clamshell_spindle_cap(key.width, key.height, &theme, key.shape),
                lid_top: render_clamshell_lid_top(key.width, key.height, &theme, key.shape),
                lid_under: render_clamshell_lid_under(key.width, key.height, &theme, key.shape),
                lid_rim: render_clamshell_lid_rim(key.width, key.height, &theme, key.shape),
            };
            RenderOutput::ClamshellAssets {
                generation,
                key,
                canvases,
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

#[derive(Clone, Copy, PartialEq, Eq)]
struct AudioIconKey {
    width: i32,
    height: i32,
    output: AudioOutput,
    rgba: (u8, u8, u8, u8),
}

pub struct HardwareControlTextures {
    pub geom: HardwareControlGeometry,
    pub vol_shadow: SdlTexture,
    pub vol_disc: SdlTexture,
    pub vol_disc_muted: SdlTexture,
    pub colortemp_backing: SdlTexture,
    pub colortemp_ring: SdlTexture,
    pub brightness_rail: SdlTexture,
    pub brightness_nub: SdlTexture,
}

#[derive(Clone, PartialEq, Eq)]
struct HardwareControlKey {
    screen_height: i32,
    theme_id: String,
    is_light: bool,
    layout: LayoutMode,
}

#[derive(Clone, PartialEq, Eq)]
struct PrinterPreviewKey {
    game_id: String,
    theme_id: String,
    variant: MediaRenderVariant,
    shape: MediaShape,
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
    slots: LruCache<CartCacheKey, CachedCart>,
    discs: LruCache<DiscCacheKey, (SdlTexture, SdlTexture)>,
    backdrops: LruCache<BackdropKey, SdlTexture>,
    console_backs: LruCache<ConsoleBackKey, SdlTexture>,
    console_fronts: LruCache<ConsoleFrontKey, SdlTexture>,
    psp_umd_doors: LruCache<ConsoleBackKey, SdlTexture>,
    clamshell_assets: LruCache<ConsoleBackKey, ClamshellTextures>,
    wifi_icon: Option<(WifiIconKey, SdlTexture)>,
    audio_icon: Option<(AudioIconKey, SdlTexture)>,
    hardware_controls: Option<(HardwareControlKey, HardwareControlTextures)>,
    printer_preview: Option<(PrinterPreviewKey, SdlTexture)>,
    printer_deck: Option<(PrinterDeckKey, SdlTexture, SdlTexture)>,
    printer_stickers: LruCache<PrinterStickerKey, SdlTexture>,
    generation: u64,
    job_tx: Option<Sender<RenderJob>>,
    result_rx: Receiver<RenderOutput>,
    ready: VecDeque<RenderOutput>,
    in_flight_carts: HashSet<CartCacheKey>,
    in_flight_discs: HashSet<DiscCacheKey>,
    in_flight_console_backs: HashSet<ConsoleBackKey>,
    in_flight_console_fronts: HashSet<ConsoleFrontKey>,
    in_flight_clamshells: HashSet<ConsoleBackKey>,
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
            psp_umd_doors: LruCache::new(MAX_CONSOLE_BACK_SLOTS),
            clamshell_assets: LruCache::new(MAX_CONSOLE_BACK_SLOTS),
            wifi_icon: None,
            audio_icon: None,
            hardware_controls: None,
            printer_preview: None,
            printer_deck: None,
            printer_stickers: LruCache::new(MAX_STICKER_SLOTS),
            generation: 1,
            job_tx: Some(job_tx),
            result_rx,
            ready: VecDeque::new(),
            in_flight_carts: HashSet::new(),
            in_flight_discs: HashSet::new(),
            in_flight_console_backs: HashSet::new(),
            in_flight_console_fronts: HashSet::new(),
            in_flight_clamshells: HashSet::new(),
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

    pub fn get_or_render_audio_icon(
        &mut self,
        renderer: &SdlRenderer,
        width: i32,
        height: i32,
        output: AudioOutput,
        color: Color,
    ) -> Option<&SdlTexture> {
        if output == AudioOutput::None {
            return None;
        }
        let w = width.max(12);
        let h = height.max(10);
        let key = AudioIconKey {
            width: w,
            height: h,
            output,
            rgba: (color.r, color.g, color.b, color.a),
        };
        let needs_render = !matches!(&self.audio_icon, Some((k, _)) if *k == key);
        if needs_render {
            let rgba = render_audio_icon_rgba(w, h, output, color)?;
            let tex = renderer.create_texture_from_rgba(w, h, &rgba).ok()?;
            self.audio_icon = Some((key, tex));
        }
        self.audio_icon.as_ref().map(|(_, tex)| tex)
    }

    pub fn get_or_render_hardware_controls(
        &mut self,
        renderer: &SdlRenderer,
        screen_height: i32,
        theme: &Theme,
    ) -> Option<&HardwareControlTextures> {
        let key = HardwareControlKey {
            screen_height,
            theme_id: theme.id.clone(),
            is_light: theme.is_light,
            layout: theme.layout,
        };
        let needs_render = !matches!(&self.hardware_controls, Some((k, _)) if *k == key);
        if needs_render {
            let canvases = render_hardware_control_canvases(screen_height, theme);
            let upload = |c: crate::cart_renderer::PixelCanvas| {
                renderer.create_texture_from_rgba(c.width, c.height, &c.data)
            };
            let tex = HardwareControlTextures {
                geom: canvases.geom,
                vol_shadow: upload(canvases.vol_shadow).ok()?,
                vol_disc: upload(canvases.vol_disc).ok()?,
                vol_disc_muted: upload(canvases.vol_disc_muted).ok()?,
                colortemp_backing: upload(canvases.colortemp_backing).ok()?,
                colortemp_ring: upload(canvases.colortemp_ring).ok()?,
                brightness_rail: upload(canvases.brightness_rail).ok()?,
                brightness_nub: upload(canvases.brightness_nub).ok()?,
            };
            self.hardware_controls = Some((key, tex));
        }
        self.hardware_controls.as_ref().map(|(_, tex)| tex)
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
        let shape = MediaStyle::for_game(game).shape;
        let key = PrinterPreviewKey {
            game_id: game.id.clone(),
            theme_id: theme.cache_key(),
            variant,
            shape,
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
    ) -> Option<(&SdlTexture, &SdlTexture)> {
        let key = PrinterDeckKey {
            theme_id: theme.cache_key(),
            layout: theme.layout,
            deck_w: layout.deck_w,
            deck_h: layout.deck_h,
        };
        let needs_render = !matches!(&self.printer_deck, Some((k, _, _)) if *k == key);
        if needs_render {
            let back = render_printer_back(layout, theme);
            let front = render_printer_front(layout, theme);
            let back_tex = renderer
                .create_texture_from_rgba(back.width, back.height, &back.rgba)
                .ok()?;
            let front_tex = renderer
                .create_texture_from_rgba(front.width, front.height, &front.rgba)
                .ok()?;
            self.printer_deck = Some((key, back_tex, front_tex));
        }
        self.printer_deck
            .as_ref()
            .map(|(_, back_tex, front_tex)| (back_tex, front_tex))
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
        if !self.printer_stickers.contains(&key) {
            let rendered = render_sticker_sheet(art, width, height, circular, with_carrier, is_ink);
            let tex = renderer
                .create_texture_from_rgba(rendered.width, rendered.height, &rendered.rgba)
                .ok()?;
            self.printer_stickers.put(key.clone(), tex);
        }
        self.printer_stickers.get(&key)
    }

    pub fn invalidate_game(&mut self, game_id: &str) {
        self.generation = self.generation.wrapping_add(1);
        evict_matching(&mut self.slots, |k| k.game_id == game_id);
        evict_matching(&mut self.discs, |k| k.game_id == game_id);
        evict_matching(&mut self.printer_stickers, |k| k.game_id == game_id);
        if matches!(&self.printer_preview, Some((k, _)) if k.game_id == game_id) {
            self.printer_preview = None;
        }
        self.ready.retain(|output| match output {
            RenderOutput::Cart { key, .. } => key.game_id != game_id,
            RenderOutput::Disc { key, .. } => key.game_id != game_id,
            RenderOutput::ConsoleBack { .. }
            | RenderOutput::ConsoleFront { .. }
            | RenderOutput::ClamshellAssets { .. } => true,
        });
        self.in_flight_carts.clear();
        self.in_flight_discs.clear();
        self.in_flight_console_backs.clear();
        self.in_flight_console_fronts.clear();
        self.in_flight_clamshells.clear();
    }

    pub fn clear(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.slots.clear();
        self.discs.clear();
        self.backdrops.clear();
        self.console_backs.clear();
        self.console_fronts.clear();
        self.psp_umd_doors.clear();
        self.clamshell_assets.clear();
        self.wifi_icon = None;
        self.audio_icon = None;
        self.hardware_controls = None;
        self.printer_preview = None;
        self.printer_deck = None;
        self.printer_stickers.clear();
        self.ready.clear();
        self.in_flight_carts.clear();
        self.in_flight_discs.clear();
        self.in_flight_console_backs.clear();
        self.in_flight_console_fronts.clear();
        self.in_flight_clamshells.clear();
    }

    fn drain_worker_results(&mut self) {
        while let Ok(output) = self.result_rx.try_recv() {
            if output.generation() != self.generation {
                continue;
            }
            match &output {
                RenderOutput::Cart { key, .. } => {
                    self.in_flight_carts.remove(key);
                    if self.slots.contains(key) {
                        continue;
                    }
                }
                RenderOutput::Disc { key, .. } => {
                    self.in_flight_discs.remove(key);
                    if self.discs.contains(key) {
                        continue;
                    }
                }
                RenderOutput::ConsoleBack { key, .. } => {
                    self.in_flight_console_backs.remove(key);
                    if self.console_backs.contains(key) {
                        continue;
                    }
                }
                RenderOutput::ConsoleFront { key, .. } => {
                    self.in_flight_console_fronts.remove(key);
                    if self.console_fronts.contains(key) {
                        continue;
                    }
                }
                RenderOutput::ClamshellAssets { key, .. } => {
                    self.in_flight_clamshells.remove(key);
                    if self.clamshell_assets.contains(key) {
                        continue;
                    }
                }
            }
            self.ready.push_back(output);
        }
    }

    pub fn pump_uploads(&mut self, renderer: &SdlRenderer, now_ms: u32) {
        self.drain_worker_results();

        let mut uploads = 0;
        while uploads < MAX_UPLOADS_PER_FRAME {
            let Some(output) = self.ready.pop_front() else {
                break;
            };
            if output.generation() != self.generation {
                continue;
            }
            match output {
                RenderOutput::Cart { key, rendered, .. } => {
                    if self.slots.contains(&key) {
                        continue;
                    }
                    if let Ok(tex) = renderer.create_texture_from_rgba(
                        rendered.width,
                        rendered.height,
                        &rendered.rgba,
                    ) {
                        self.slots.put(
                            key,
                            CachedCart {
                                tex,
                                uploaded_at_ms: Some(now_ms),
                            },
                        );
                        uploads += 1;
                    }
                }
                RenderOutput::Disc {
                    key, tray, disc, ..
                } => {
                    if self.discs.contains(&key) {
                        continue;
                    }
                    if let (Ok(tray_tex), Ok(disc_tex)) = (
                        renderer.create_texture_from_rgba(tray.width, tray.height, &tray.rgba),
                        renderer.create_texture_from_rgba(disc.width, disc.height, &disc.rgba),
                    ) {
                        self.discs.put(key, (tray_tex, disc_tex));
                        uploads += 1;
                    }
                }
                RenderOutput::ConsoleBack { key, canvas, .. } => {
                    if self.console_backs.contains(&key) {
                        continue;
                    }
                    if let Ok(tex) =
                        renderer.create_texture_from_rgba(canvas.width, canvas.height, &canvas.data)
                    {
                        self.console_backs.put(key, tex);
                        uploads += 1;
                    }
                }
                RenderOutput::ConsoleFront { key, canvas, .. } => {
                    if self.console_fronts.contains(&key) {
                        continue;
                    }
                    if let Ok(tex) =
                        renderer.create_texture_from_rgba(canvas.width, canvas.height, &canvas.data)
                    {
                        self.console_fronts.put(key, tex);
                        uploads += 1;
                    }
                }
                RenderOutput::ClamshellAssets { key, canvases, .. } => {
                    if self.clamshell_assets.contains(&key) {
                        continue;
                    }
                    if let Some(textures) = upload_clamshell_textures(renderer, &canvases) {
                        self.clamshell_assets.put(key, textures);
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
        let game_shape = MediaStyle::for_game(game).shape;
        for variant in [
            focused_cart_variant(theme),
            focused_cart_back_variant(theme),
        ] {
            if variant == focused_cart_back_variant(theme) && !game_shape.flips_to_back_on_insert()
            {
                continue;
            }
            let key = CartCacheKey {
                game_id: game.id.clone(),
                theme_id: theme.cache_key(),
                variant,
                shape: game_shape,
            };
            if self.slots.contains(&key) {
                continue;
            }
            let rendered = render_cartridge_for_theme(game, text_engine, theme, variant);
            if let Ok(tex) =
                renderer.create_texture_from_rgba(rendered.width, rendered.height, &rendered.rgba)
            {
                self.slots.put(
                    key,
                    CachedCart {
                        tex,
                        uploaded_at_ms: None,
                    },
                );
            }
        }
    }

    pub fn prewarm_neighbors(
        &mut self,
        text_engine: &TextEngine,
        games: &[GameEntry],
        focus_idx: usize,
        theme: &Theme,
    ) {
        if games.len() <= 1 {
            return;
        }
        let font = text_engine.shared_font();
        let focus_variant = focused_cart_variant(theme);
        let neighbor_variant = neighbor_cart_variant(theme);
        let len_isize = games.len() as isize;
        for offset in PREWARM_NEIGHBOR_OFFSETS {
            let idx = (focus_idx as isize + offset).rem_euclid(len_isize) as usize;
            if idx == focus_idx {
                continue;
            }
            self.enqueue_cart(&games[idx], theme, neighbor_variant, &font, false);
        }
        if focus_variant != neighbor_variant {
            for offset in [1isize, -1] {
                let idx = (focus_idx as isize + offset).rem_euclid(len_isize) as usize;
                if idx == focus_idx {
                    continue;
                }
                self.enqueue_cart(&games[idx], theme, focus_variant, &font, false);
            }
        }
    }

    pub fn are_visible_neighbors_ready(
        &self,
        games: &[GameEntry],
        focus_idx: usize,
        theme: &Theme,
    ) -> bool {
        if games.len() <= 1 {
            return true;
        }
        let offsets = visible_neighbor_offsets(theme.layout);
        if offsets.is_empty() {
            return true;
        }
        let neighbor_variant = neighbor_cart_variant(theme);
        let theme_id = theme.cache_key();
        let len_isize = games.len() as isize;
        for &offset in offsets {
            let idx = (focus_idx as isize + offset).rem_euclid(len_isize) as usize;
            if idx == focus_idx {
                continue;
            }
            let key = CartCacheKey {
                game_id: games[idx].id.clone(),
                theme_id: theme_id.clone(),
                variant: neighbor_variant,
                shape: MediaStyle::for_game(&games[idx]).shape,
            };
            if !self.slots.contains(&key) {
                return false;
            }
        }
        true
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
        if style.shape.flips_to_back_on_insert() {
            self.enqueue_cart(
                focused,
                theme,
                focused_cart_back_variant(theme),
                &font,
                true,
            );
        }
        if style.shape.is_disc_based() {
            self.enqueue_disc(focused, theme, &font);
        }
        self.enqueue_console_back(width, height, theme, style.shape);
        self.enqueue_console_front(width, height, theme, style.shape, false);
        self.enqueue_console_front(width, height, theme, style.shape, true);
        if style.shape.has_clamshell_lid() {
            self.enqueue_clamshell_assets(width, height, theme, style.shape);
        }

        self.prewarm_neighbors(text_engine, games, focus_idx, theme);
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
            shape: MediaStyle::for_game(game).shape,
        };
        if self.slots.contains(&key) || !self.in_flight_carts.insert(key.clone()) {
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
            shape: MediaStyle::for_game(game).shape,
        };
        if self.discs.contains(&key) || !self.in_flight_discs.insert(key.clone()) {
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
        if self.console_backs.contains(&key) || !self.in_flight_console_backs.insert(key.clone()) {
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
        if self.console_fronts.contains(&key) || !self.in_flight_console_fronts.insert(key.clone())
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

    fn enqueue_clamshell_assets(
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
        if self.clamshell_assets.contains(&key) || !self.in_flight_clamshells.insert(key.clone()) {
            return false;
        }
        if let Some(tx) = &self.job_tx {
            let sent = tx.send(RenderJob::ClamshellAssets {
                generation: self.generation,
                key: key.clone(),
                theme: theme.clone(),
            });
            if sent.is_ok() {
                return true;
            }
        }
        self.in_flight_clamshells.remove(&key);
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
        self.get_or_render_with_fade(text_engine, game, theme, variant, priority, u32::MAX)
            .map(|(tex, _)| tex)
    }

    pub fn get_or_render_with_fade(
        &mut self,
        text_engine: &TextEngine,
        game: &GameEntry,
        theme: &Theme,
        variant: MediaRenderVariant,
        priority: bool,
        now_ms: u32,
    ) -> Option<(&SdlTexture, f32)> {
        let key = CartCacheKey {
            game_id: game.id.clone(),
            theme_id: theme.cache_key(),
            variant,
            shape: MediaStyle::for_game(game).shape,
        };

        if self.slots.contains(&key) {
            return self
                .slots
                .get(&key)
                .map(|entry| (&entry.tex, cart_fade_progress(entry.uploaded_at_ms, now_ms)));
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
        let key = DiscCacheKey {
            game_id: game.id.clone(),
            theme_id: theme.cache_key(),
            shape: MediaStyle::for_game(game).shape,
        };
        if !self.discs.contains(&key) {
            let tray = render_disc_tray_for_theme(game, theme);
            let tray_tex = renderer
                .create_texture_from_rgba(tray.width, tray.height, &tray.rgba)
                .ok()?;
            let disc = render_disc_media_for_theme(game, text_engine, theme);
            let disc_tex = renderer
                .create_texture_from_rgba(disc.width, disc.height, &disc.rgba)
                .ok()?;
            self.in_flight_discs.remove(&key);
            self.discs.put(key.clone(), (tray_tex, disc_tex));
            return self
                .discs
                .peek(&key)
                .map(|(tray_tex, disc_tex)| (tray_tex, disc_tex));
        }
        self.discs
            .get(&key)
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
        if self.backdrops.contains(key) {
            let _ = self.backdrops.get(key);
            return;
        }
        let canvas = render_backdrop(key.width, key.height, theme, system_bg, system_accent);
        if let Ok(tex) =
            renderer.create_texture_from_rgba(canvas.width, canvas.height, &canvas.data)
        {
            self.backdrops.put(key.clone(), tex);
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
                    self.backdrops.peek(&prev_key),
                    self.backdrops.peek(&target_key),
                );
            }
        }

        (None, self.backdrops.peek(&target_key))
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
        if !self.console_backs.contains(&key) {
            let canvas = render_console_back_for_shape(width, height, theme, shape);
            let tex = renderer
                .create_texture_from_rgba(canvas.width, canvas.height, &canvas.data)
                .ok()?;
            self.in_flight_console_backs.remove(&key);
            self.console_backs.put(key.clone(), tex);
            return self.console_backs.peek(&key);
        }
        self.console_backs.get(&key)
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
        if !self.console_fronts.contains(&key) {
            let canvas = render_console_front_for_shape(width, height, theme, shape, led_active);
            let tex = renderer
                .create_texture_from_rgba(canvas.width, canvas.height, &canvas.data)
                .ok()?;
            self.in_flight_console_fronts.remove(&key);
            self.console_fronts.put(key.clone(), tex);
            return self.console_fronts.peek(&key);
        }
        self.console_fronts.get(&key)
    }

    pub fn get_or_render_psp_umd_door(
        &mut self,
        renderer: &SdlRenderer,
        width: i32,
        height: i32,
        theme: &Theme,
    ) -> Option<&SdlTexture> {
        let key = ConsoleBackKey {
            width,
            height,
            theme_id: theme.cache_key(),
            layout: theme.layout,
            shape: MediaShape::UmdCase,
        };
        if !self.psp_umd_doors.contains(&key) {
            let canvas = render_psp_umd_door(width, height, theme);
            let tex = renderer
                .create_texture_from_rgba(canvas.width, canvas.height, &canvas.data)
                .ok()?;
            self.psp_umd_doors.put(key.clone(), tex);
            return self.psp_umd_doors.peek(&key);
        }
        self.psp_umd_doors.get(&key)
    }

    pub fn get_or_render_clamshell_assets(
        &mut self,
        renderer: &SdlRenderer,
        width: i32,
        height: i32,
        theme: &Theme,
        shape: MediaShape,
    ) -> Option<&ClamshellTextures> {
        let key = ConsoleBackKey {
            width,
            height,
            theme_id: theme.cache_key(),
            layout: theme.layout,
            shape,
        };
        if !self.clamshell_assets.contains(&key) {
            let canvases = ClamshellCanvases {
                spindle_cap: render_clamshell_spindle_cap(width, height, theme, shape),
                lid_top: render_clamshell_lid_top(width, height, theme, shape),
                lid_under: render_clamshell_lid_under(width, height, theme, shape),
                lid_rim: render_clamshell_lid_rim(width, height, theme, shape),
            };
            let textures = upload_clamshell_textures(renderer, &canvases)?;
            self.in_flight_clamshells.remove(&key);
            self.clamshell_assets.put(key.clone(), textures);
            return self.clamshell_assets.peek(&key);
        }
        self.clamshell_assets.get(&key)
    }
}

fn upload_clamshell_textures(
    renderer: &SdlRenderer,
    canvases: &ClamshellCanvases,
) -> Option<ClamshellTextures> {
    let spindle_cap = renderer
        .create_texture_from_rgba(
            canvases.spindle_cap.width,
            canvases.spindle_cap.height,
            &canvases.spindle_cap.data,
        )
        .ok()?;
    let lid_top = renderer
        .create_texture_from_rgba(
            canvases.lid_top.width,
            canvases.lid_top.height,
            &canvases.lid_top.data,
        )
        .ok()?;
    let lid_under = renderer
        .create_texture_from_rgba(
            canvases.lid_under.width,
            canvases.lid_under.height,
            &canvases.lid_under.data,
        )
        .ok()?;
    let lid_rim = renderer
        .create_texture_from_rgba(
            canvases.lid_rim.width,
            canvases.lid_rim.height,
            &canvases.lid_rim.data,
        )
        .ok()?;
    Some(ClamshellTextures {
        spindle_cap,
        lid_top,
        lid_under,
        lid_rim,
    })
}

fn evict_matching<K: Eq + std::hash::Hash + Clone, V>(
    cache: &mut LruCache<K, V>,
    pred: impl Fn(&K) -> bool,
) {
    let keys: Vec<K> = cache
        .iter()
        .filter(|(k, _)| pred(k))
        .map(|(k, _)| k.clone())
        .collect();
    for key in keys {
        cache.pop(&key);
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
            region_override: None,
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
            shape: MediaStyle::for_game(&game).shape,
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
            shape: MediaStyle::for_game(&target).shape,
        };
        let other_key = CartCacheKey {
            game_id: other.id.clone(),
            theme_id: theme.cache_key(),
            variant: MediaRenderVariant::Standard,
            shape: MediaStyle::for_game(&other).shape,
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

    #[test]
    fn cart_fade_progress_is_immediate_when_prewarmed_and_eased_after_upload() {
        assert_eq!(cart_fade_progress(None, 500), 1.0);
        assert_eq!(cart_fade_progress(Some(1000), 1000), 0.0);
        let mid = cart_fade_progress(Some(1000), 1060);
        assert!(mid > 0.5 && mid < 1.0, "expected eased mid fade, got {mid}");
        assert_eq!(cart_fade_progress(Some(1000), 1120), 1.0);
        assert_eq!(cart_fade_progress(Some(1000), 2000), 1.0);
    }

    #[test]
    fn visible_neighbor_offsets_match_layout_visibility() {
        assert!(visible_neighbor_offsets(LayoutMode::SingleHero).is_empty());
        assert_eq!(visible_neighbor_offsets(LayoutMode::EditorialInk), &[1, -1]);
        assert_eq!(
            visible_neighbor_offsets(LayoutMode::HifiGeometric),
            &[1, -1]
        );
        assert_eq!(
            visible_neighbor_offsets(LayoutMode::CardFan),
            &[1, -1, 2, -2]
        );
    }

    #[test]
    fn are_visible_neighbors_ready_respects_single_game_and_single_hero() {
        let cache = ArtCache::new();
        let registry = ThemeRegistry::builtin_only();
        let fan_theme = registry
            .get(registry.find_index("card-fan"))
            .resolved_for_appearance(crate::config::AppearanceMode::Light);
        assert_eq!(fan_theme.layout, LayoutMode::CardFan);
        let hero_theme = registry
            .get(registry.find_index("single-zen"))
            .resolved_for_appearance(crate::config::AppearanceMode::Light);

        let one_game = vec![sample_game("only")];
        assert!(cache.are_visible_neighbors_ready(&one_game, 0, &fan_theme));

        let multi = vec![sample_game("a"), sample_game("b"), sample_game("c")];
        assert!(cache.are_visible_neighbors_ready(&multi, 0, &hero_theme));
        assert!(!cache.are_visible_neighbors_ready(&multi, 0, &fan_theme));
    }
}
