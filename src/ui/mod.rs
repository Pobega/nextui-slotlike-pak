pub mod anim;
pub mod draw;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use image::RgbaImage;

use crate::art_cache::ArtCache;
use crate::audio::{SoundBank, SoundEffect};
use crate::boot_hook;
use crate::cart_renderer::normalized_label_target;
use crate::config::{detect_resolution, resolve_resume_slot, CliOptions, NextUiPaths, UserConfig};
use crate::input::{Action, InputFrame, InputManager};
use crate::library::{
    add_to_collection, is_minarch_emu, list_rom_systems, load_collection,
    picker_disambiguation_tags, remove_from_collection, reorder_collection,
    resolve_launch_rom_path, save_region_override, scan_system_games, try_consume_auto_resume,
    write_next_launch_cmd, write_pak_launch_cmd, GameEntry, ShelfCollection, SystemFolder,
    DEFAULT_NEXT_PATH, DEFAULT_RESUME_SLOT_PATH,
};
use crate::media_style::{GameRegion, MediaShape, MediaStyle};
use crate::osd::{AudioOutput, HardwareOsd};
use crate::power::{enter_sleep_and_wait_for_wake, PowerEvent, PowerMonitor};
use crate::preview;
use crate::scraper::cache::ScraperCache;
use crate::scraper::client::{
    clean_rom_title, save_printed_png, ArtOption, ArtOptionKind, GameMatch, ScrapeError,
};
use crate::scraper::logo_label::{logo_preset_name, LOGO_PRESET_COUNT};
use crate::scraper::systems::{resolve_system, ScrapeKind, SystemSpec};
use crate::scraper::{has_cached_lookup, PreviewKey, PrinterCommand, PrinterEvent, PrinterWorker};
use crate::sdl::{
    self, Color, SdlContext, SdlRect, SdlRenderer, SdlWindow, SDL_INIT_AUDIO, SDL_INIT_JOYSTICK,
    SDL_INIT_VIDEO,
};
use crate::text::TextEngine;
use crate::theme::{Theme, ThemeRegistry};
use crate::ui::anim::{
    step_power_hold_visual, BackdropBlend, ConfirmHoldOutcome, ExitHoldState, InsertPhase,
    LaunchAnimKind, PostPrintAction, PrinterBenchPhase, RemoveHoldState, RemoveSettleAnim,
    ScreenFade, ShelfConfirmState, ShelfReorderAnim, Spring, ToastState, CASE_OPEN_HINGE_FRAC,
    POWER_HOLD_COMMIT_PROGRESS, PRINTER_FEED_PRINT_SECS, PRINT_ADMIRE_END_S, PRINT_APPLY_END_S,
};
use crate::ui::draw::{
    clamshell_disc_on_spindle, clamshell_lid_angle_deg, compute_power_down_shutter,
    console_led_active, console_rise_progress, draw_backdrop, draw_carousel,
    draw_clamshell_lid_back, draw_clamshell_lid_front, draw_clamshell_spindle_cap,
    draw_console_back, draw_console_front, draw_empty_state, draw_focus_caption,
    draw_game_picker_overlay, draw_hardware_osd, draw_header, draw_label_printer_workbench,
    draw_menu_overlay, draw_overlay_footer_hints, draw_picker_overlay, draw_power_down_shutter,
    draw_printer_footer_hints, draw_psp_umd_door, draw_shelf_bottom_rule, draw_toast,
    umd_door_close_progress, ErrorSheet, FlyingStickerView, RemoveSettleView, ShelfReorderView,
    SystemStatus, TitlePickerSheet, UiMetrics, WifiStatus, WorkbenchView,
};

const FRAME_BUDGET_MS: u32 = 16;
const CART_INSERT_ANIM_DURATION_S: f32 = 0.66;
const CART_EJECT_ANIM_DURATION_S: f32 = 0.54;
const CART_CHUNK_TRIGGER: f32 = 0.78;
const DISC_INSERT_ANIM_DURATION_S: f32 = 1.10;
const DISC_EJECT_ANIM_DURATION_S: f32 = 1.06;
const CLAMSHELL_INSERT_ANIM_DURATION_S: f32 = 1.42;
const CLAMSHELL_EJECT_ANIM_DURATION_S: f32 = 1.38;
const DISC_POP_TRIGGER: f32 = 0.34;
const DISC_INSERT_TRIGGER: f32 = 0.54;
const DISC_SNAP_IN_TRIGGER: f32 = 0.36;
const DISC_CASE_CLOSE_TRIGGER: f32 = 0.56;
const CLAMSHELL_DISC_POP_TRIGGER: f32 = 0.28;
const CLAMSHELL_DISC_INSERT_TRIGGER: f32 = 0.68;
const CLAMSHELL_DISC_SNAP_IN_TRIGGER: f32 = 0.56;
const CLAMSHELL_DISC_CASE_CLOSE_TRIGGER: f32 = 0.66;
const PREVIEW_HOLD_DURATION_S: f32 = 0.45;
const PREVIEW_DEFAULT_SIZE: (i32, i32) = (720, 480);
const SYSTEM_PAGE_STEP: usize = 6;
const GAME_PAGE_STEP: usize = 8;
const LOGO_CANVAS_MAX_DIM: u32 = 480;
const LOGO_CANVAS_MIN_DIM: u32 = 80;
const LOGO_CANVAS_DISC_SIZE: u32 = 400;
const NEIGHBOR_REVEAL_SECS: f32 = 0.16;

#[derive(Clone, Copy, PartialEq, Eq)]
enum MenuPage {
    Root,
    ShelfManagement,
    Settings,
    MinarchSettings,
}

impl MenuPage {
    fn title(self) -> &'static str {
        match self {
            Self::Root => "Slotlike Menu",
            Self::ShelfManagement => "Shelf Management",
            Self::Settings => "Slotlike Settings",
            Self::MinarchSettings => "Minarch Settings",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PrinterTab {
    Cover,
    Disc,
}

struct LabelPrinterPreviewData {
    game_match: GameMatch,
    active_tab: PrinterTab,
    cover_idx: usize,
    disc_idx: usize,
    cover_preset: usize,
    disc_preset: usize,
    images: HashMap<PreviewKey, RgbaImage>,
    pending: HashSet<PreviewKey>,
}

enum PrinterPhase {
    Loading {
        status: String,
    },
    TitlePicker {
        candidates: Vec<GameMatch>,
        idx: usize,
    },
    Preview(Box<LabelPrinterPreviewData>),
    Error {
        title: String,
        detail: String,
        allow_title_search: bool,
    },
}

struct FlyingSticker {
    preview_key: PreviewKey,
    image: RgbaImage,
    circular: bool,
    tab_is_disc: bool,
}

struct PendingPrintCommit {
    game_id: String,
    cover_dest: Option<PathBuf>,
    saved_cover: bool,
    region_override: Option<GameRegion>,
}

struct LabelPrinterState {
    game: GameEntry,
    spec: SystemSpec,
    worker: PrinterWorker,
    phase: PrinterPhase,
    bench_phase: PrinterBenchPhase,
    feed_bounce_elapsed: f32,
    cover_printed: bool,
    disc_printed: bool,
    slot_empty: bool,
    flying_art: Option<FlyingSticker>,
    pending_commit: Option<PendingPrintCommit>,
    base_shape: MediaShape,
    preview_region: GameRegion,
    manual_region_set: bool,
}

enum OverlayMode {
    None,
    Menu {
        page: MenuPage,
        idx: usize,
    },
    PickSystem {
        systems: Vec<SystemFolder>,
        idx: usize,
    },
    PickGame {
        systems: Vec<SystemFolder>,
        sys_idx: usize,
        games: Vec<GameEntry>,
        tags: Vec<Option<String>>,
        on_shelf: HashSet<String>,
        idx: usize,
    },
    LabelPrinter(Box<LabelPrinterState>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MenuAction {
    OpenShelfManagement,
    OpenSettings,
    OpenMinarchSettings,
    OpenNextUiSettings,
    AddGame,
    OpenLabelPrinter,
    RemoveGame,
    ClearLabelCache,
    CycleTheme,
    CycleAppearance,
    ToggleBootHook,
    ToggleDisableEmuMenus,
    ToggleSimpleMode,
    ToggleAutoResume,
    ToggleSfx,
    ExitToNextUi,
    PowerOff,
}

enum PendingLaunch {
    Game(Box<GameEntry>),
    Pak(PathBuf),
}

struct ShelfReorderState {
    original_games: Vec<GameEntry>,
    original_idx: usize,
}

struct AppState {
    paths: NextUiPaths,
    opts: CliOptions,
    cfg: UserConfig,
    themes: ThemeRegistry,
    theme_idx: usize,
    resolved_theme: Theme,
    loaded_theme_font: Option<PathBuf>,
    collection: ShelfCollection,
    game_idx: usize,
    scroll: Spring,
    backdrop: BackdropBlend,
    insert_phase: InsertPhase,
    exit_hold: ExitHoldState,
    confirm_hold: ShelfConfirmState,
    remove_hold: RemoveHoldState,
    remove_settle: RemoveSettleAnim,
    reorder: Option<ShelfReorderState>,
    reorder_anim: ShelfReorderAnim,
    neighbor_reveal: f32,
    screen_fade: ScreenFade,
    power_hold_visual: f32,
    overlay: OverlayMode,
    boot_enabled: bool,
    toast: ToastState,
    status: SystemStatus,
    evdev_audio_fallback: AudioOutput,
    osd: HardwareOsd,
    last_status_poll_ms: u32,
    clock_secs: f32,
    pending_launch: Option<PendingLaunch>,
    should_exit: bool,
}

pub fn run(paths: NextUiPaths, opts: CliOptions) -> Result<(), String> {
    if !opts.preview
        && !opts.returned
        && try_consume_auto_resume(
            &paths,
            Path::new(DEFAULT_NEXT_PATH),
            Path::new(DEFAULT_RESUME_SLOT_PATH),
            opts.mock_emus,
        )
    {
        return Ok(());
    }

    let sdl = SdlContext::init(SDL_INIT_VIDEO | SDL_INIT_JOYSTICK)?;
    let _audio_ready = sdl.try_init_subsystem(SDL_INIT_AUDIO);
    let (win_w, win_h) = if opts.preview {
        opts.size_override.unwrap_or(PREVIEW_DEFAULT_SIZE)
    } else {
        detect_resolution(&paths.platform, &paths.device, opts.size_override)
    };
    let window = SdlWindow::create("Slotlike", win_w, win_h)?;
    let renderer = SdlRenderer::create(&window)?;
    let (out_w, out_h) = renderer.output_size();
    let mut metrics = UiMetrics::from_size(out_w, out_h);

    let (cfg, collection, boot_enabled) = if opts.preview {
        (
            UserConfig::default(),
            preview::build_preview_library(),
            false,
        )
    } else {
        let cfg = UserConfig::load(&paths.config_path());
        let collection = load_collection(&paths, &cfg.collection, opts.mock_emus);
        let boot_enabled = boot_hook::is_enabled(&paths);
        (cfg, collection, boot_enabled)
    };
    let themes = ThemeRegistry::load(&paths);
    let theme_idx = themes.find_index(&cfg.theme);
    let resolved_theme = themes
        .get(theme_idx)
        .resolved_for_appearance(cfg.appearance);
    let initial_theme_font = resolved_theme.font_path();
    let mut text = TextEngine::load_with_fallback(
        initial_theme_font.as_deref(),
        Some(&paths.system_font_path()),
    )?;
    let mut art_cache = ArtCache::new();
    let game_idx = resolve_initial_cursor(&collection, &cfg);
    let initial_style = active_style(&collection, game_idx);
    if let Some(initial_game) = collection.games.get(game_idx) {
        art_cache.prewarm_initial_cart(&renderer, &text, initial_game, &resolved_theme);
    }
    art_cache.prewarm_neighbors(&text, &collection.games, game_idx, &resolved_theme);

    let mut input = InputManager::new(&paths.platform);
    let mut sfx = SoundBank::with_theme_dir(cfg.sfx_enabled, resolved_theme.asset_dir.as_deref());

    let insert_phase = if opts.returned && !opts.preview {
        if let Some(game) = collection.games.get(game_idx) {
            let kind = launch_kind_for_game(game);
            let is_clamshell = game_has_clamshell(Some(game));
            play_eject_open_sfx(kind, &sfx);
            InsertPhase::Ejecting {
                kind,
                elapsed: 0.0,
                total: eject_duration(kind, is_clamshell),
                audio_stage: 0,
            }
        } else {
            InsertPhase::Idle
        }
    } else {
        InsertPhase::Idle
    };

    let osd = HardwareOsd::new(&paths.platform);
    let mut status = SystemStatus::read_live();
    let evdev_audio_fallback = status.audio_output;
    let osd_audio = osd.audio_output();
    if osd_audio != AudioOutput::None {
        status.audio_output = osd_audio;
    }
    let mut app = AppState {
        paths,
        opts,
        cfg,
        themes,
        theme_idx,
        resolved_theme,
        loaded_theme_font: initial_theme_font,
        collection,
        game_idx,
        scroll: Spring::new(game_idx as f32, 210.0, 24.0),
        backdrop: BackdropBlend::new(initial_style.backdrop_color, initial_style.accent_color),
        insert_phase,
        exit_hold: ExitHoldState::new(),
        confirm_hold: ShelfConfirmState::new(),
        remove_hold: RemoveHoldState::new(),
        remove_settle: RemoveSettleAnim::new(),
        reorder: None,
        reorder_anim: ShelfReorderAnim::new(),
        neighbor_reveal: 0.0,
        screen_fade: ScreenFade::boot_fade_in(),
        power_hold_visual: 0.0,
        overlay: OverlayMode::None,
        boot_enabled,
        toast: ToastState::new(),
        status,
        evdev_audio_fallback,
        osd,
        last_status_poll_ms: sdl::ticks(),
        clock_secs: 0.0,
        pending_launch: None,
        should_exit: false,
    };

    let mut power_monitor = PowerMonitor::new(!app.opts.preview);
    let mut prev_ticks = sdl::ticks();
    let mut perf_logger = PerfLogger::new(prev_ticks);
    while !app.should_exit && app.pending_launch.is_none() {
        let now = sdl::ticks();
        let dt = ((now.saturating_sub(prev_ticks)) as f32 / 1000.0).clamp(0.001, 0.05);
        prev_ticks = now;

        if !app.screen_fade.is_powering_off() {
            if let Some(power_ev) = power_monitor.poll(now) {
                match power_ev {
                    PowerEvent::Sleep => {
                        enter_sleep_and_wait_for_wake(
                            &app.paths,
                            &mut power_monitor,
                            &mut sfx,
                            &renderer,
                        );
                        input.drain();
                        app.exit_hold.reset();
                        app.confirm_hold.reset();
                        app.remove_hold.reset();
                        app.remove_settle.clear();
                        app.power_hold_visual = 0.0;
                        app.osd.resync_silent();
                        app.status = SystemStatus::read_live();
                        app.evdev_audio_fallback = app.status.audio_output;
                        app.screen_fade = ScreenFade::wake_fade_in();
                        app.last_status_poll_ms = sdl::ticks();
                        prev_ticks = app.last_status_poll_ms;
                        continue;
                    }
                    PowerEvent::PowerOff => {
                        let start = app.power_hold_visual.max(POWER_HOLD_COMMIT_PROGRESS);
                        begin_power_off_from(&mut app, &sfx, start);
                    }
                }
            }
            if !app.screen_fade.is_powering_off() {
                app.power_hold_visual = step_power_hold_visual(
                    app.power_hold_visual,
                    power_monitor.hold_progress(now),
                    dt,
                );
            }
        }

        let (rw, rh) = renderer.output_size();
        if rw != metrics.width || rh != metrics.height {
            metrics = UiMetrics::from_size(rw, rh);
        }

        if now.saturating_sub(app.last_status_poll_ms) >= 5000 {
            app.status = SystemStatus::read_live();
            app.evdev_audio_fallback = app.status.audio_output;
            app.last_status_poll_ms = now;
        }

        let frame = input.poll(now);
        app.osd.poll(frame.hardware, dt);
        let osd_audio = app.osd.audio_output();
        app.status.audio_output = if osd_audio != AudioOutput::None {
            osd_audio
        } else {
            app.evdev_audio_fallback
        };
        let was_label_printer = matches!(app.overlay, OverlayMode::LabelPrinter(_));
        handle_input(&mut app, &frame, &mut sfx, &mut art_cache);
        poll_label_printer(&mut app, &mut sfx);
        let committed_print = step_animations(&mut app, dt, &frame, &sfx, &mut art_cache);
        sync_theme_font(&mut app, &mut text);

        if committed_print {
            art_cache.prewarm_for_focus(
                metrics.width,
                metrics.height,
                &text,
                &app.collection.games,
                app.game_idx,
                app.current_theme(),
            );
        }

        art_cache.begin_frame();
        art_cache.pump_uploads(&renderer, now);
        if was_label_printer && matches!(app.overlay, OverlayMode::None) {
            if let Some(game) = app.current_game() {
                art_cache.prewarm_initial_cart(&renderer, &text, game, app.current_theme());
            }
        }
        if app.neighbor_reveal < 1.0
            && art_cache.are_visible_neighbors_ready(
                &app.collection.games,
                app.game_idx,
                app.current_theme(),
            )
        {
            app.neighbor_reveal = (app.neighbor_reveal + dt / NEIGHBOR_REVEAL_SECS).min(1.0);
        }
        render_frame(&app, &renderer, &mut text, &mut art_cache, &metrics, now);
        if matches!(app.overlay, OverlayMode::None)
            && !matches!(
                app.insert_phase,
                InsertPhase::Inserting { .. } | InsertPhase::PreviewHold { .. }
            )
        {
            art_cache.prewarm_for_focus(
                metrics.width,
                metrics.height,
                &text,
                &app.collection.games,
                app.game_idx,
                app.current_theme(),
            );
        }
        renderer.present();

        let frame_elapsed = sdl::ticks().saturating_sub(now);
        perf_logger.record(sdl::ticks(), frame_elapsed);
        if frame_elapsed < FRAME_BUDGET_MS {
            sdl::delay(FRAME_BUDGET_MS - frame_elapsed);
        }
    }

    save_cursor_config(&mut app);
    sfx.shutdown();

    if !app.opts.preview {
        if let Some(launch) = app.pending_launch.take() {
            let resume_slot_path = Path::new(DEFAULT_RESUME_SLOT_PATH);
            match launch {
                PendingLaunch::Game(game) => {
                    if app.cfg.auto_resume && is_minarch_emu(&game.emu_path) {
                        let launch_rom = resolve_launch_rom_path(&game.rom_path);
                        let slot = resolve_resume_slot(&app.paths, &game.system_tag, &launch_rom);
                        let _ = fs::write(resume_slot_path, format!("{slot}\n"));
                    } else {
                        let _ = fs::remove_file(resume_slot_path);
                    }
                    write_next_launch_cmd(&app.paths, &game)
                        .map_err(|e| format!("failed to write /tmp/next: {e}"))?;
                }
                PendingLaunch::Pak(pak_path) => {
                    let _ = fs::remove_file(resume_slot_path);
                    write_pak_launch_cmd(Path::new(DEFAULT_NEXT_PATH), &pak_path)
                        .map_err(|e| format!("failed to write /tmp/next: {e}"))?;
                }
            }
        }
    }

    Ok(())
}

fn handle_input(
    app: &mut AppState,
    frame: &InputFrame,
    sfx: &mut SoundBank,
    art_cache: &mut ArtCache,
) {
    if app.screen_fade.is_powering_off() {
        return;
    }

    if frame.just(Action::Quit) {
        app.should_exit = true;
        return;
    }

    if app.insert_phase.is_busy() {
        return;
    }

    match &app.overlay {
        OverlayMode::Menu { .. } => handle_menu_input(app, frame, sfx),
        OverlayMode::PickSystem { .. } => handle_pick_system_input(app, frame, sfx),
        OverlayMode::PickGame { .. } => handle_pick_game_input(app, frame, sfx),
        OverlayMode::LabelPrinter(_) => handle_label_printer_input(app, frame, sfx, art_cache),
        OverlayMode::None => handle_shelf_input(app, frame, sfx),
    }
}

fn handle_shelf_input(app: &mut AppState, frame: &InputFrame, sfx: &mut SoundBank) {
    if app.reorder.is_some() {
        handle_reorder_input(app, frame, sfx);
        return;
    }

    if frame.just(Action::Menu) {
        app.exit_hold.reset();
        app.confirm_hold.reset();
        app.remove_hold.reset();
        app.remove_settle.clear();
        app.overlay = OverlayMode::Menu {
            page: MenuPage::Root,
            idx: 0,
        };
        sfx.play(SoundEffect::Toggle);
        return;
    }

    if frame.just(Action::Back) {
        app.confirm_hold.reset();
        app.remove_hold.reset();
        app.exit_hold.on_press();
        sfx.play(SoundEffect::Tick);
        return;
    }

    if app.opts.preview {
        if frame.just(Action::ShelfNext) {
            app.confirm_hold.reset();
            app.remove_hold.reset();
            app.remove_settle.clear();
            cycle_theme(app, 1, sfx);
            app.toast
                .show(format!("Theme: {}", app.current_theme().name));
            return;
        } else if frame.just(Action::ShelfPrev) {
            app.confirm_hold.reset();
            app.remove_hold.reset();
            app.remove_settle.clear();
            cycle_theme(app, -1, sfx);
            app.toast
                .show(format!("Theme: {}", app.current_theme().name));
            return;
        }
    }

    if app.collection.games.is_empty() {
        return;
    }

    if frame.triggered(Action::Left) {
        app.confirm_hold.reset();
        app.exit_hold.cancel_hold();
        app.remove_hold.cancel_hold();
        move_game(app, -1, sfx);
    } else if frame.triggered(Action::Right) {
        app.confirm_hold.reset();
        app.exit_hold.cancel_hold();
        app.remove_hold.cancel_hold();
        move_game(app, 1, sfx);
    } else if frame.just(Action::Info) {
        app.confirm_hold.reset();
        app.exit_hold.reset();
        app.remove_hold.reset();
        app.remove_settle.clear();
        open_label_printer(app, sfx);
    } else if frame.just(Action::Favorite) {
        app.confirm_hold.reset();
        app.exit_hold.cancel_hold();
        app.remove_settle.clear();
        app.remove_hold.on_press();
        sfx.play(SoundEffect::Tick);
    } else if frame.just(Action::Confirm) {
        app.exit_hold.cancel_hold();
        app.remove_hold.cancel_hold();
        if app.collection.games.len() <= 1 {
            begin_insert_animation(app, sfx);
        } else {
            app.confirm_hold.on_press();
        }
    }
}

fn handle_reorder_input(app: &mut AppState, frame: &InputFrame, sfx: &mut SoundBank) {
    if frame.triggered(Action::Left) {
        step_reorder_swap(app, -1, sfx);
    } else if frame.triggered(Action::Right) {
        step_reorder_swap(app, 1, sfx);
    } else if frame.just(Action::Confirm) {
        commit_reorder_mode(app, sfx);
    } else if frame.just(Action::Back) || frame.just(Action::Menu) {
        cancel_reorder_mode(app, sfx);
    }
}

fn enter_reorder_mode(app: &mut AppState, sfx: &SoundBank) {
    let count = app.collection.games.len();
    if count <= 1 || app.reorder.is_some() {
        return;
    }
    let len_f = count as f32;
    let shift = ((app.scroll.target - app.game_idx as f32) / len_f).round() * len_f;
    app.scroll.pos -= shift;
    app.scroll.target -= shift;
    app.exit_hold.reset();
    app.remove_hold.reset();
    app.remove_settle.clear();
    app.reorder_anim.clear_swap();
    app.reorder = Some(ShelfReorderState {
        original_games: app.collection.games.clone(),
        original_idx: app.game_idx,
    });
    sfx.play(SoundEffect::InsertLift);
}

fn wrapped_reorder_target(cur_idx: usize, len: usize, delta: isize) -> Option<usize> {
    if len <= 1 || delta == 0 {
        return None;
    }
    Some((cur_idx as isize + delta).rem_euclid(len as isize) as usize)
}

fn step_reorder_swap(app: &mut AppState, delta: isize, sfx: &SoundBank) {
    let Some(next_idx) = wrapped_reorder_target(app.game_idx, app.collection.games.len(), delta)
    else {
        return;
    };
    let old_idx = app.game_idx;
    let old_slot = app.scroll.target.round() as isize;
    app.collection.games.swap(old_idx, next_idx);
    app.game_idx = next_idx;
    app.scroll.target += delta as f32;
    app.reorder_anim.trigger_swap(old_slot, delta);
    sfx.play(SoundEffect::Tick);
}

fn commit_reorder_mode(app: &mut AppState, sfx: &SoundBank) {
    let Some(state) = app.reorder.take() else {
        return;
    };
    app.reorder_anim.clear_swap();
    if !app.opts.preview {
        let col_path = app.paths.collection_path(&app.cfg.collection);
        let ordered_rels: Vec<&str> = app
            .collection
            .games
            .iter()
            .map(|g| g.rel_path.as_str())
            .collect();
        if let Err(err) = reorder_collection(&col_path, &ordered_rels) {
            app.collection.games = state.original_games;
            app.game_idx = state.original_idx;
            clamp_cursor_and_snap(app);
            sfx.play(SoundEffect::Back);
            app.toast.show(format!("Collection error: {err}"));
            return;
        }
        save_cursor_config(app);
    }
    sfx.play(SoundEffect::Toggle);
}

fn cancel_reorder_mode(app: &mut AppState, sfx: &SoundBank) {
    let Some(state) = app.reorder.take() else {
        return;
    };
    app.collection.games = state.original_games;
    app.game_idx = state.original_idx;
    app.reorder_anim.clear_swap();
    clamp_cursor_and_snap(app);
    sfx.play(SoundEffect::Back);
}

fn handle_menu_input(app: &mut AppState, frame: &InputFrame, sfx: &mut SoundBank) {
    let OverlayMode::Menu { page, idx } = app.overlay else {
        return;
    };
    if frame.just(Action::Menu) {
        app.overlay = OverlayMode::None;
        sfx.play(SoundEffect::Back);
        return;
    }
    if frame.just(Action::Back) {
        app.overlay = match page {
            MenuPage::Root => OverlayMode::None,
            MenuPage::ShelfManagement => OverlayMode::Menu {
                page: MenuPage::Root,
                idx: root_menu_index_for(app, MenuAction::OpenShelfManagement),
            },
            MenuPage::Settings => OverlayMode::Menu {
                page: MenuPage::Root,
                idx: root_menu_index_for(app, MenuAction::OpenSettings),
            },
            MenuPage::MinarchSettings => OverlayMode::Menu {
                page: MenuPage::Root,
                idx: root_menu_index_for(app, MenuAction::OpenMinarchSettings),
            },
        };
        sfx.play(SoundEffect::Back);
        return;
    }

    let entries = build_menu_entries(app, page);
    if entries.is_empty() {
        return;
    }
    let cur = idx.min(entries.len() - 1);
    let (_, cur_action) = entries[cur];

    if frame.triggered(Action::Up) {
        let next = if cur == 0 { entries.len() - 1 } else { cur - 1 };
        app.overlay = OverlayMode::Menu { page, idx: next };
        sfx.play(SoundEffect::Tick);
    } else if frame.triggered(Action::Down) {
        let next = (cur + 1) % entries.len();
        app.overlay = OverlayMode::Menu { page, idx: next };
        sfx.play(SoundEffect::Tick);
    } else if cur_action == MenuAction::CycleTheme && frame.triggered(Action::Left) {
        cycle_theme(app, -1, sfx);
    } else if cur_action == MenuAction::CycleTheme && frame.triggered(Action::Right) {
        cycle_theme(app, 1, sfx);
    } else if cur_action == MenuAction::CycleAppearance && frame.triggered(Action::Left) {
        cycle_appearance(app, false, sfx);
    } else if cur_action == MenuAction::CycleAppearance && frame.triggered(Action::Right) {
        cycle_appearance(app, true, sfx);
    } else if frame.just(Action::Confirm) {
        execute_menu_action(app, cur_action, sfx);
    }
}

fn handle_pick_system_input(app: &mut AppState, frame: &InputFrame, sfx: &mut SoundBank) {
    if frame.just(Action::Menu) {
        app.overlay = OverlayMode::None;
        sfx.play(SoundEffect::Back);
        return;
    }
    if frame.just(Action::Back) {
        app.overlay = OverlayMode::Menu {
            page: MenuPage::ShelfManagement,
            idx: 0,
        };
        sfx.play(SoundEffect::Back);
        return;
    }

    let OverlayMode::PickSystem { systems, idx } = &mut app.overlay else {
        return;
    };
    if systems.is_empty() {
        return;
    }

    let len = systems.len();
    if let Some(next) = step_list_cursor(*idx, len, frame, SYSTEM_PAGE_STEP) {
        *idx = next;
        sfx.play(SoundEffect::Tick);
        return;
    }

    if frame.just(Action::Confirm) {
        let sys_idx = *idx;
        let games = scan_system_games(&app.paths, &systems[sys_idx]);
        let tags = picker_disambiguation_tags(&games);
        let on_shelf: HashSet<String> = app
            .collection
            .games
            .iter()
            .map(|g| g.rel_path.clone())
            .collect();
        let OverlayMode::PickSystem { systems, .. } =
            std::mem::replace(&mut app.overlay, OverlayMode::None)
        else {
            return;
        };
        sfx.play(SoundEffect::Toggle);
        app.overlay = OverlayMode::PickGame {
            systems,
            sys_idx,
            games,
            tags,
            on_shelf,
            idx: 0,
        };
    }
}

fn handle_pick_game_input(app: &mut AppState, frame: &InputFrame, sfx: &mut SoundBank) {
    if frame.just(Action::Menu) {
        app.overlay = OverlayMode::None;
        sfx.play(SoundEffect::Back);
        return;
    }
    if frame.just(Action::Back) {
        let OverlayMode::PickGame {
            systems, sys_idx, ..
        } = std::mem::replace(&mut app.overlay, OverlayMode::None)
        else {
            return;
        };
        sfx.play(SoundEffect::Back);
        app.overlay = OverlayMode::PickSystem {
            systems,
            idx: sys_idx,
        };
        return;
    }

    let (len, cur_idx) = match &app.overlay {
        OverlayMode::PickGame { games, idx, .. } => (games.len(), *idx),
        _ => return,
    };
    if len == 0 {
        return;
    }

    if let Some(next) = step_list_cursor(cur_idx, len, frame, GAME_PAGE_STEP) {
        if let OverlayMode::PickGame { idx, .. } = &mut app.overlay {
            *idx = next;
        }
        sfx.play(SoundEffect::Tick);
        return;
    }

    if frame.just(Action::Confirm) {
        let chosen_rel = match &app.overlay {
            OverlayMode::PickGame { games, idx, .. } => games[*idx].rel_path.clone(),
            _ => return,
        };
        toggle_game_in_collection(app, &chosen_rel, sfx);
    }
}

fn step_list_cursor(cur: usize, len: usize, frame: &InputFrame, page_step: usize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let next = if frame.triggered(Action::Up) {
        if cur == 0 {
            len - 1
        } else {
            cur - 1
        }
    } else if frame.triggered(Action::Down) {
        (cur + 1) % len
    } else if frame.triggered(Action::ShelfPrev) {
        cur.saturating_sub(page_step)
    } else if frame.triggered(Action::ShelfNext) {
        (cur + page_step).min(len - 1)
    } else {
        return None;
    };
    (next != cur).then_some(next)
}

fn execute_menu_action(app: &mut AppState, action: MenuAction, sfx: &mut SoundBank) {
    match action {
        MenuAction::OpenShelfManagement => {
            sfx.play(SoundEffect::Toggle);
            app.overlay = OverlayMode::Menu {
                page: MenuPage::ShelfManagement,
                idx: 0,
            };
        }
        MenuAction::OpenSettings => {
            sfx.play(SoundEffect::Toggle);
            app.overlay = OverlayMode::Menu {
                page: MenuPage::Settings,
                idx: 0,
            };
        }
        MenuAction::OpenMinarchSettings => {
            sfx.play(SoundEffect::Toggle);
            app.overlay = OverlayMode::Menu {
                page: MenuPage::MinarchSettings,
                idx: 0,
            };
        }
        MenuAction::OpenNextUiSettings => {
            sfx.play(SoundEffect::Toggle);
            app.pending_launch = Some(PendingLaunch::Pak(app.paths.nextui_settings_launch_path()));
            app.should_exit = true;
        }
        MenuAction::AddGame => {
            if app.opts.preview {
                sfx.play(SoundEffect::Toggle);
                app.toast.show("Preview mode (collection unchanged)");
                return;
            }
            let systems = list_rom_systems(&app.paths, app.opts.mock_emus);
            sfx.play(SoundEffect::Toggle);
            app.overlay = OverlayMode::PickSystem { systems, idx: 0 };
        }
        MenuAction::OpenLabelPrinter => {
            open_label_printer(app, sfx);
        }
        MenuAction::RemoveGame => {
            remove_current_from_shelf(app, sfx);
            app.overlay = OverlayMode::None;
        }
        MenuAction::ClearLabelCache => {
            let db_path = app.paths.scraper_cache_db_path();
            if let Err(err) = ScraperCache::clear(&db_path) {
                sfx.play(SoundEffect::Back);
                app.toast.show(format!("Failed to clear cache: {err}"));
            } else {
                sfx.play(SoundEffect::Toggle);
                app.toast.show("Cleared label cache");
            }
        }
        MenuAction::CycleTheme => {
            cycle_theme(app, 1, sfx);
        }
        MenuAction::CycleAppearance => {
            cycle_appearance(app, true, sfx);
        }
        MenuAction::ToggleBootHook => {
            if app.opts.preview {
                sfx.play(SoundEffect::Toggle);
                app.toast.show("Preview mode (boot hook unchanged)");
                return;
            }
            let next = !app.boot_enabled;
            match boot_hook::set_enabled(&app.paths, &app.paths.pak_dir, next) {
                Ok(()) => {
                    app.boot_enabled = next;
                    sfx.play(SoundEffect::Toggle);
                }
                Err(e) => {
                    app.toast.show(format!("Hook error: {e}"));
                }
            }
        }
        MenuAction::ToggleDisableEmuMenus => {
            app.cfg.disable_emu_menus = !app.cfg.disable_emu_menus;
            sfx.play(SoundEffect::Toggle);
            if !app.opts.preview {
                let _ = app.cfg.save(&app.paths.config_path());
            }
        }
        MenuAction::ToggleSimpleMode => {
            app.cfg.simple_mode = !app.cfg.simple_mode;
            sfx.play(SoundEffect::Toggle);
            if !app.opts.preview {
                let _ = app.cfg.save(&app.paths.config_path());
            }
        }
        MenuAction::ToggleAutoResume => {
            app.cfg.auto_resume = !app.cfg.auto_resume;
            sfx.play(SoundEffect::Toggle);
            if !app.opts.preview {
                let _ = app.cfg.save(&app.paths.config_path());
            }
        }
        MenuAction::ToggleSfx => {
            app.cfg.sfx_enabled = !app.cfg.sfx_enabled;
            sfx.set_enabled(app.cfg.sfx_enabled);
            if app.cfg.sfx_enabled {
                sfx.play(SoundEffect::Toggle);
            }
            if !app.opts.preview {
                let _ = app.cfg.save(&app.paths.config_path());
            }
        }
        MenuAction::ExitToNextUi => {
            sfx.play(SoundEffect::Back);
            app.should_exit = true;
        }
        MenuAction::PowerOff => {
            begin_power_off(app, sfx);
        }
    }
}

fn cycle_theme(app: &mut AppState, delta: isize, sfx: &mut SoundBank) {
    let count = app.themes.len();
    if count == 0 {
        return;
    }
    app.theme_idx = ((app.theme_idx as isize + delta).rem_euclid(count as isize)) as usize;
    app.neighbor_reveal = 0.0;
    app.refresh_resolved_theme();
    sfx.reload_theme_overrides(app.current_theme().asset_dir.as_deref());
    app.cfg.theme = app.current_theme().id.clone();
    sfx.play(SoundEffect::Toggle);
    if !app.opts.preview {
        let _ = app.cfg.save(&app.paths.config_path());
    }
}

fn cycle_appearance(app: &mut AppState, forward: bool, sfx: &SoundBank) {
    app.cfg.appearance = if forward {
        app.cfg.appearance.next()
    } else {
        app.cfg.appearance.prev()
    };
    app.neighbor_reveal = 0.0;
    app.refresh_resolved_theme();
    sfx.play(SoundEffect::Tick);
    if !app.opts.preview {
        let _ = app.cfg.save(&app.paths.config_path());
    }
    app.toast
        .show(format!("Appearance: {}", app.cfg.appearance.label()));
}

fn build_menu_entries(app: &AppState, page: MenuPage) -> Vec<(String, MenuAction)> {
    let mut items = Vec::new();
    match page {
        MenuPage::Root => {
            items.push((
                "Shelf Management >".to_string(),
                MenuAction::OpenShelfManagement,
            ));
            items.push(("Slotlike Settings >".to_string(), MenuAction::OpenSettings));
            items.push((
                "Minarch Settings >".to_string(),
                MenuAction::OpenMinarchSettings,
            ));
            if app.paths.nextui_settings_launch_path().is_file() {
                items.push((
                    "NextUI Settings".to_string(),
                    MenuAction::OpenNextUiSettings,
                ));
            }
            items.push(("Exit to NextUI".to_string(), MenuAction::ExitToNextUi));
            items.push(("Power Off".to_string(), MenuAction::PowerOff));
        }
        MenuPage::ShelfManagement => {
            items.push(("Add Game".to_string(), MenuAction::AddGame));
            if app.current_game().is_some() {
                items.push(("Label Printer".to_string(), MenuAction::OpenLabelPrinter));
                items.push(("Remove Game".to_string(), MenuAction::RemoveGame));
            }
            let db_bytes = ScraperCache::db_size_bytes(&app.paths.scraper_cache_db_path());
            items.push((
                format!("Clear Label Cache ({})", format_bytes_human(db_bytes)),
                MenuAction::ClearLabelCache,
            ));
        }
        MenuPage::Settings => {
            items.push((
                format!("Theme: {}", app.current_theme().name),
                MenuAction::CycleTheme,
            ));
            items.push((
                format!("Appearance: {}", app.cfg.appearance.label()),
                MenuAction::CycleAppearance,
            ));
            items.push((
                format!(
                    "Boot into Slotlike: {}",
                    if app.boot_enabled { "ON" } else { "OFF" }
                ),
                MenuAction::ToggleBootHook,
            ));
            items.push((
                format!(
                    "Sound Effects: {}",
                    if app.cfg.sfx_enabled { "ON" } else { "OFF" }
                ),
                MenuAction::ToggleSfx,
            ));
        }
        MenuPage::MinarchSettings => {
            items.push((
                format!(
                    "Disable Emulator Menus: {}",
                    if app.cfg.disable_emu_menus {
                        "ON"
                    } else {
                        "OFF"
                    }
                ),
                MenuAction::ToggleDisableEmuMenus,
            ));
            items.push((
                format!(
                    "Simple Mode: {}",
                    if app.cfg.simple_mode { "ON" } else { "OFF" }
                ),
                MenuAction::ToggleSimpleMode,
            ));
            items.push((
                format!(
                    "Resume Save State: {}",
                    if app.cfg.auto_resume { "ON" } else { "OFF" }
                ),
                MenuAction::ToggleAutoResume,
            ));
        }
    }
    items
}

fn root_menu_index_for(app: &AppState, target: MenuAction) -> usize {
    build_menu_entries(app, MenuPage::Root)
        .iter()
        .position(|(_, action)| *action == target)
        .unwrap_or(0)
}

fn toggle_game_in_collection(app: &mut AppState, rel_path: &str, sfx: &SoundBank) {
    let col_path = app.paths.collection_path(&app.cfg.collection);
    let already_on_shelf = app.collection.games.iter().any(|g| g.rel_path == rel_path);

    let res = if already_on_shelf {
        remove_from_collection(&col_path, rel_path)
    } else {
        add_to_collection(&col_path, rel_path)
    };

    match res {
        Ok(changed) => {
            if !changed {
                return;
            }
            reload_collection_preserving_cursor(
                app,
                if already_on_shelf {
                    None
                } else {
                    Some(rel_path)
                },
            );
            if let OverlayMode::PickGame { on_shelf, .. } = &mut app.overlay {
                if already_on_shelf {
                    on_shelf.remove(rel_path);
                } else {
                    on_shelf.insert(rel_path.to_string());
                }
            }
            sfx.play(SoundEffect::Toggle);
        }
        Err(e) => {
            app.toast.show(format!("Collection error: {e}"));
        }
    }
}

fn remove_current_from_shelf(app: &mut AppState, sfx: &SoundBank) {
    let Some(game) = app.current_game().cloned() else {
        return;
    };

    if app.opts.preview {
        if app.game_idx < app.collection.games.len() {
            app.collection.games.remove(app.game_idx);
        }
        clamp_cursor_and_snap(app);
        sfx.play(SoundEffect::Toggle);
        return;
    }

    let col_path = app.paths.collection_path(&app.cfg.collection);
    match remove_from_collection(&col_path, &game.rel_path) {
        Ok(_) => {
            reload_collection_preserving_cursor(app, None);
            sfx.play(SoundEffect::Toggle);
        }
        Err(e) => {
            app.toast.show(format!("Collection error: {e}"));
        }
    }
}

fn remove_current_from_shelf_animated(app: &mut AppState, sfx: &SoundBank) {
    app.remove_hold.reset();
    let old_idx = app.game_idx;
    let Some(game) = app.current_game().cloned() else {
        return;
    };
    let removed_style = MediaStyle::for_game(&game);
    let removed_width_factor = removed_style.shape.relative_scale() * removed_style.aspect_ratio;

    if app.opts.preview {
        if old_idx < app.collection.games.len() {
            app.collection.games.remove(old_idx);
        }
    } else {
        let col_path = app.paths.collection_path(&app.cfg.collection);
        if let Err(e) = remove_from_collection(&col_path, &game.rel_path) {
            app.toast.show(format!("Collection error: {e}"));
            sfx.play(SoundEffect::Back);
            return;
        }
        app.collection = load_collection(&app.paths, &app.cfg.collection, app.opts.mock_emus);
    }

    let new_len = app.collection.games.len();
    app.game_idx = old_idx.min(new_len.saturating_sub(1));
    app.scroll.snap(app.game_idx as f32);
    app.remove_settle
        .start(old_idx, new_len, removed_width_factor);
    update_backdrop_target(app);
    if !app.opts.preview {
        save_cursor_config(app);
    }
    sfx.play(SoundEffect::Back);
}

fn reload_collection_preserving_cursor(app: &mut AppState, focus_rel_path: Option<&str>) {
    let prev_rel = app.current_game().map(|g| g.rel_path.clone());
    app.collection = load_collection(&app.paths, &app.cfg.collection, app.opts.mock_emus);

    let target_rel = focus_rel_path.or(prev_rel.as_deref());
    if let Some(target) = target_rel {
        if let Some(pos) = app
            .collection
            .games
            .iter()
            .position(|g| g.rel_path == target)
        {
            app.game_idx = pos;
        }
    }
    clamp_cursor_and_snap(app);
}

fn clamp_cursor_and_snap(app: &mut AppState) {
    app.remove_settle.clear();
    let max_idx = app.collection.games.len().saturating_sub(1);
    app.game_idx = app.game_idx.min(max_idx);
    app.scroll.snap(app.game_idx as f32);
    update_backdrop_target(app);
}

fn move_game(app: &mut AppState, delta: isize, sfx: &SoundBank) {
    app.remove_settle.clear();
    let count = app.collection.games.len();
    if count <= 1 {
        return;
    }
    let len = count as isize;
    app.game_idx = (app.game_idx as isize + delta).rem_euclid(len) as usize;
    app.scroll.target += delta as f32;
    update_backdrop_target(app);
    sfx.play(SoundEffect::Tick);
}

fn launch_kind_for_game(game: &GameEntry) -> LaunchAnimKind {
    let style = MediaStyle::for_game(game);
    if style.shape.is_disc_based() {
        LaunchAnimKind::Disc
    } else {
        LaunchAnimKind::Cartridge
    }
}

fn game_has_clamshell(game: Option<&GameEntry>) -> bool {
    game.is_some_and(|g| MediaStyle::for_game(g).shape.has_clamshell_lid())
}

fn eject_duration(kind: LaunchAnimKind, is_clamshell: bool) -> f32 {
    match kind {
        LaunchAnimKind::Cartridge => CART_EJECT_ANIM_DURATION_S,
        LaunchAnimKind::Disc if is_clamshell => CLAMSHELL_EJECT_ANIM_DURATION_S,
        LaunchAnimKind::Disc => DISC_EJECT_ANIM_DURATION_S,
    }
}

fn play_eject_open_sfx(kind: LaunchAnimKind, sfx: &SoundBank) {
    match kind {
        LaunchAnimKind::Cartridge => sfx.play(SoundEffect::Eject),
        LaunchAnimKind::Disc => sfx.play(SoundEffect::DiscEject),
    }
}

fn begin_insert_animation(app: &mut AppState, sfx: &SoundBank) {
    app.remove_settle.clear();
    let Some(game) = app.current_game() else {
        return;
    };
    let kind = launch_kind_for_game(game);
    let is_clamshell = game_has_clamshell(Some(game));
    let total = match kind {
        LaunchAnimKind::Cartridge => {
            sfx.play(SoundEffect::InsertLift);
            CART_INSERT_ANIM_DURATION_S
        }
        LaunchAnimKind::Disc => {
            sfx.play(SoundEffect::DiscCaseOpen);
            if is_clamshell {
                CLAMSHELL_INSERT_ANIM_DURATION_S
            } else {
                DISC_INSERT_ANIM_DURATION_S
            }
        }
    };
    app.insert_phase = InsertPhase::Inserting {
        kind,
        elapsed: 0.0,
        total,
        audio_stage: 0,
    };
}

fn step_animations(
    app: &mut AppState,
    dt: f32,
    frame: &InputFrame,
    sfx: &SoundBank,
    art_cache: &mut ArtCache,
) -> bool {
    app.clock_secs += dt;

    let on_idle_shelf = matches!(app.overlay, OverlayMode::None)
        && !app.insert_phase.is_busy()
        && !app.screen_fade.is_powering_off();
    if on_idle_shelf && app.reorder.is_none() {
        app.remove_settle.step(dt);
        let back_held = frame.pressed[Action::Back as usize];
        let confirm_held = frame.pressed[Action::Confirm as usize];
        if app.exit_hold.step(back_held, dt) {
            sfx.play(SoundEffect::Back);
            app.should_exit = true;
            return false;
        }
        if app.collection.games.is_empty() {
            app.remove_hold.reset();
        } else {
            let remove_held = frame.pressed[Action::Favorite as usize];
            if app.remove_hold.step(remove_held, dt) {
                remove_current_from_shelf_animated(app, sfx);
            }
        }
        match app.confirm_hold.step(confirm_held, dt) {
            ConfirmHoldOutcome::Launch => begin_insert_animation(app, sfx),
            ConfirmHoldOutcome::EnterReorder => enter_reorder_mode(app, sfx),
            ConfirmHoldOutcome::None => {}
        }
    } else if !on_idle_shelf {
        app.exit_hold.reset();
        app.confirm_hold.reset();
        app.remove_hold.reset();
        app.remove_settle.clear();
    } else {
        app.remove_settle.clear();
    }
    app.reorder_anim.step(app.reorder.is_some(), dt);

    app.scroll.step(dt);
    let count = app.collection.games.len();
    if count > 1 && app.reorder.is_none() {
        let len_f = count as f32;
        if app.scroll.pos.abs() >= len_f * 2.0 {
            let shift = (app.scroll.target / len_f).floor() * len_f;
            app.scroll.pos -= shift;
            app.scroll.target -= shift;
        }
    }
    app.backdrop.step(dt);
    app.toast.step(dt);
    if app.screen_fade.step(dt) {
        if !app.opts.preview {
            let _ = fs::write(Path::new("/tmp/poweroff"), b"1\n");
        }
        app.should_exit = true;
        return false;
    }

    match app.insert_phase {
        InsertPhase::Idle => {}
        InsertPhase::Inserting {
            kind,
            elapsed,
            total,
            mut audio_stage,
        } => {
            let next_elapsed = elapsed + dt;
            let p = (next_elapsed / total).clamp(0.0, 1.0);
            match kind {
                LaunchAnimKind::Cartridge => {
                    if audio_stage == 0 && p >= CART_CHUNK_TRIGGER {
                        sfx.play(SoundEffect::InsertChunk);
                        audio_stage = 1;
                    }
                }
                LaunchAnimKind::Disc => {
                    let (pop_trigger, insert_trigger) = if game_has_clamshell(app.current_game()) {
                        (CLAMSHELL_DISC_POP_TRIGGER, CLAMSHELL_DISC_INSERT_TRIGGER)
                    } else {
                        (DISC_POP_TRIGGER, DISC_INSERT_TRIGGER)
                    };
                    if audio_stage == 0 && p >= pop_trigger {
                        sfx.play(SoundEffect::DiscPop);
                        audio_stage = 1;
                    }
                    if audio_stage == 1 && p >= insert_trigger {
                        sfx.play(SoundEffect::DiscInsert);
                        audio_stage = 2;
                    }
                }
            }
            if next_elapsed >= total {
                if app.opts.preview {
                    app.insert_phase = InsertPhase::PreviewHold {
                        kind,
                        elapsed: 0.0,
                        total: PREVIEW_HOLD_DURATION_S,
                    };
                } else {
                    app.insert_phase = InsertPhase::Inserting {
                        kind,
                        elapsed: total,
                        total,
                        audio_stage,
                    };
                    app.pending_launch = app
                        .current_game()
                        .cloned()
                        .map(|g| PendingLaunch::Game(Box::new(g)));
                }
            } else {
                app.insert_phase = InsertPhase::Inserting {
                    kind,
                    elapsed: next_elapsed,
                    total,
                    audio_stage,
                };
            }
        }
        InsertPhase::PreviewHold {
            kind,
            elapsed,
            total,
        } => {
            let next_elapsed = elapsed + dt;
            if next_elapsed >= total {
                let is_clamshell = game_has_clamshell(app.current_game());
                play_eject_open_sfx(kind, sfx);
                app.insert_phase = InsertPhase::Ejecting {
                    kind,
                    elapsed: 0.0,
                    total: eject_duration(kind, is_clamshell),
                    audio_stage: 0,
                };
            } else {
                app.insert_phase = InsertPhase::PreviewHold {
                    kind,
                    elapsed: next_elapsed,
                    total,
                };
            }
        }
        InsertPhase::Ejecting {
            kind,
            elapsed,
            total,
            mut audio_stage,
        } => {
            let next_elapsed = elapsed + dt;
            let p = (next_elapsed / total).clamp(0.0, 1.0);
            if kind == LaunchAnimKind::Disc {
                let (snap_trigger, close_trigger) = if game_has_clamshell(app.current_game()) {
                    (
                        CLAMSHELL_DISC_SNAP_IN_TRIGGER,
                        CLAMSHELL_DISC_CASE_CLOSE_TRIGGER,
                    )
                } else {
                    (DISC_SNAP_IN_TRIGGER, DISC_CASE_CLOSE_TRIGGER)
                };
                if audio_stage == 0 && p >= snap_trigger {
                    sfx.play(SoundEffect::DiscSnapIn);
                    audio_stage = 1;
                }
                if audio_stage == 1 && p >= close_trigger {
                    sfx.play(SoundEffect::DiscCaseClose);
                    audio_stage = 2;
                }
            }
            if next_elapsed >= total {
                app.insert_phase = InsertPhase::Idle;
            } else {
                app.insert_phase = InsertPhase::Ejecting {
                    kind,
                    elapsed: next_elapsed,
                    total,
                    audio_stage,
                };
            }
        }
    }

    let mut close_printer = false;
    let mut commit_ready: Option<PendingPrintCommit> = None;
    let mut committed_print = false;
    let paths = app.paths.clone();

    if let OverlayMode::LabelPrinter(lp) = &mut app.overlay {
        lp.feed_bounce_elapsed = (lp.feed_bounce_elapsed + dt).min(PRINTER_FEED_PRINT_SECS);
        match lp.bench_phase {
            PrinterBenchPhase::Entering { elapsed, total } => {
                let next = elapsed + dt;
                if next >= total {
                    lp.bench_phase = PrinterBenchPhase::Active;
                } else {
                    lp.bench_phase = PrinterBenchPhase::Entering {
                        elapsed: next,
                        total,
                    };
                }
            }
            PrinterBenchPhase::Active => {}
            PrinterBenchPhase::CaseTransition {
                opening,
                elapsed,
                total,
                mut audio_stage,
                exit_after,
            } => {
                let next = elapsed + dt;
                let u = if total <= 0.0 {
                    1.0
                } else {
                    (next / total).clamp(0.0, 1.0)
                };
                if opening && audio_stage == 0 && u >= CASE_OPEN_HINGE_FRAC * 0.90 {
                    sfx.play(SoundEffect::DiscPop);
                    audio_stage = 1;
                } else if !opening && audio_stage == 0 && u >= (1.0 - CASE_OPEN_HINGE_FRAC) * 0.85 {
                    sfx.play(SoundEffect::DiscCaseClose);
                    audio_stage = 1;
                }
                if next >= total {
                    if exit_after {
                        if let PrinterPhase::Preview(p) = &mut lp.phase {
                            p.active_tab = PrinterTab::Cover;
                        }
                        lp.bench_phase = PrinterBenchPhase::exiting();
                    } else {
                        lp.bench_phase = PrinterBenchPhase::Active;
                        let shell_shape = MediaStyle::for_game(&lp.game).shape;
                        let active_ready = if let PrinterPhase::Preview(p) = &lp.phase {
                            tab_preview_key(p, p.active_tab, shell_shape)
                                .is_some_and(|k| p.images.contains_key(&k))
                        } else {
                            false
                        };
                        if active_ready {
                            lp.slot_empty = false;
                            lp.feed_bounce_elapsed = 0.0;
                            sfx.play(SoundEffect::PrinterMotor);
                        }
                    }
                } else {
                    lp.bench_phase = PrinterBenchPhase::CaseTransition {
                        opening,
                        elapsed: next,
                        total,
                        audio_stage,
                        exit_after,
                    };
                }
            }
            PrinterBenchPhase::Printing {
                elapsed,
                mut audio_stage,
                mut stamped,
                post_action,
            } => {
                let next = elapsed + dt;
                if audio_stage == 0 {
                    sfx.play(SoundEffect::PrinterSnip);
                    audio_stage = 1;
                }
                if !stamped && next >= PRINT_APPLY_END_S {
                    stamped = true;
                    audio_stage = 2;
                    sfx.play(SoundEffect::LabelPrint);
                    commit_ready = lp.pending_commit.take();
                }
                if next >= PRINT_ADMIRE_END_S {
                    finish_print_admire(lp, post_action, &paths, sfx);
                } else {
                    lp.bench_phase = PrinterBenchPhase::Printing {
                        elapsed: next,
                        audio_stage,
                        stamped,
                        post_action,
                    };
                }
            }
            PrinterBenchPhase::Exiting { elapsed, total } => {
                let next = elapsed + dt;
                if next >= total {
                    lp.worker.cancel();
                    close_printer = true;
                } else {
                    lp.bench_phase = PrinterBenchPhase::Exiting {
                        elapsed: next,
                        total,
                    };
                }
            }
        }
    }

    if let Some(commit) = commit_ready {
        if commit.saved_cover {
            if let Some(cover_path) = &commit.cover_dest {
                if let Some(entry) = app
                    .collection
                    .games
                    .iter_mut()
                    .find(|g| g.id == commit.game_id)
                {
                    entry.boxart_path = Some(cover_path.clone());
                }
                if let OverlayMode::LabelPrinter(lp) = &mut app.overlay {
                    lp.game.boxart_path = Some(cover_path.clone());
                }
            }
        }
        if let Some(region) = commit.region_override {
            if let Some(entry) = app
                .collection
                .games
                .iter_mut()
                .find(|g| g.id == commit.game_id)
            {
                entry.region_override = Some(region);
            }
            if let OverlayMode::LabelPrinter(lp) = &mut app.overlay {
                lp.game.region_override = Some(region);
            }
        }
        art_cache.invalidate_game(&commit.game_id);
        committed_print = true;
    }

    if close_printer {
        app.overlay = OverlayMode::None;
    }

    committed_print
}

fn sync_theme_font(app: &mut AppState, text: &mut TextEngine) {
    let desired = app.current_theme().font_path();
    if desired != app.loaded_theme_font {
        text.reload_font(desired.as_deref(), Some(&app.paths.system_font_path()));
        app.loaded_theme_font = desired;
    }
}

fn render_frame(
    app: &AppState,
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    art_cache: &mut ArtCache,
    m: &UiMetrics,
    now_ms: u32,
) {
    let style = active_style(&app.collection, app.game_idx);
    let theme = app.current_theme();

    let shutter = if let Some(p) = app.screen_fade.power_off_progress() {
        compute_power_down_shutter(p, m.width, m.height, theme, true)
    } else if app.power_hold_visual > 0.005 {
        compute_power_down_shutter(app.power_hold_visual, m.width, m.height, theme, true)
    } else if matches!(app.overlay, OverlayMode::None)
        && !app.insert_phase.is_busy()
        && app.reorder_anim.lift_progress() <= 0.005
        && app.exit_hold.is_visible()
    {
        compute_power_down_shutter(
            app.exit_hold.visual_progress(),
            m.width,
            m.height,
            theme,
            false,
        )
    } else {
        None
    };

    if let Some(sh) = shutter {
        if sh.scale < 0.999 {
            renderer.clear(sh.bar_color);
            renderer.set_scale(sh.scale, sh.scale);
            renderer.set_viewport(Some(sh.viewport));
        }
    }

    draw_backdrop(renderer, art_cache, m, theme, &app.backdrop);

    draw_header(renderer, text, art_cache, m, &app.status, theme);

    if matches!(app.overlay, OverlayMode::None) {
        let rise = console_rise_progress(app.insert_phase);
        let led_active = console_led_active(app.insert_phase, style.shape);
        let has_clamshell = style.shape.has_clamshell_lid();
        let lid_angle_deg = clamshell_lid_angle_deg(app.insert_phase);
        let on_spindle = clamshell_disc_on_spindle(app.insert_phase);
        let (displaced_slot, displaced_slot_offset) = app.reorder_anim.displaced_slot_offset();
        let can_reorder_move = app.collection.games.len() > 1;
        let reorder_view = ShelfReorderView {
            active: app.reorder.is_some(),
            lift_progress: app.reorder_anim.lift_progress(),
            pre_lift_progress: app.confirm_hold.pre_lift_progress(),
            clock_secs: app.clock_secs,
            displaced_slot,
            displaced_slot_offset,
            can_move_left: can_reorder_move,
            can_move_right: can_reorder_move,
        };

        draw_shelf_bottom_rule(renderer, m, theme);
        if has_clamshell {
            draw_clamshell_lid_back(
                renderer,
                art_cache,
                m,
                theme,
                style.shape,
                rise,
                lid_angle_deg,
            );
        }
        draw_console_back(renderer, art_cache, m, theme, style.shape, rise);
        if has_clamshell && !on_spindle {
            draw_clamshell_spindle_cap(renderer, art_cache, m, theme, style.shape, rise);
        }

        let remove_progress =
            if app.reorder_anim.lift_progress() <= 0.005 && app.remove_hold.is_active() {
                app.remove_hold.visual_progress()
            } else {
                0.0
            };
        let remove_settle = if matches!(app.insert_phase, InsertPhase::Idle)
            && app.reorder_anim.lift_progress() <= 0.005
            && app.remove_settle.is_active()
        {
            RemoveSettleView {
                remaining: app.remove_settle.remaining(),
                direction: app.remove_settle.direction(),
                removed_width_factor: app.remove_settle.removed_width_factor(),
            }
        } else {
            RemoveSettleView::default()
        };

        if !app.collection.games.is_empty() {
            draw_carousel(
                renderer,
                text,
                art_cache,
                m,
                &app.collection.games,
                app.game_idx,
                app.scroll.pos,
                app.scroll.vel,
                app.insert_phase,
                app.neighbor_reveal,
                now_ms,
                theme,
                &reorder_view,
                remove_progress,
                remove_settle,
            );
        } else {
            draw_empty_state(renderer, text, m, &app.cfg.collection, theme);
        }

        if has_clamshell && on_spindle {
            draw_clamshell_spindle_cap(renderer, art_cache, m, theme, style.shape, rise);
        }
        draw_console_front(renderer, art_cache, m, theme, style.shape, led_active, rise);
        if has_clamshell {
            draw_clamshell_lid_front(
                renderer,
                art_cache,
                m,
                theme,
                style.shape,
                rise,
                lid_angle_deg,
            );
        }
        if style.shape == MediaShape::UmdCase {
            draw_psp_umd_door(
                renderer,
                art_cache,
                m,
                theme,
                rise,
                umd_door_close_progress(app.insert_phase),
            );
        }

        if let Some(game) = app.collection.games.get(app.game_idx) {
            draw_focus_caption(
                renderer,
                text,
                m,
                game,
                app.game_idx,
                app.collection.games.len(),
                app.insert_phase,
                theme,
                remove_progress,
                app.remove_settle.caption_alpha(),
            );
        }
    } else {
        let hints: String = match &app.overlay {
            OverlayMode::Menu {
                page: MenuPage::Root,
                ..
            } => "Up/Down Select   A Confirm   B Close".to_string(),
            OverlayMode::Menu { .. } => "Up/Down Select   A Confirm   B Back".to_string(),
            OverlayMode::PickSystem { .. } | OverlayMode::PickGame { .. } => {
                "Up/Down Browse   L/R Page   A Toggle   B Back".to_string()
            }
            OverlayMode::LabelPrinter(lp) => {
                if !matches!(lp.bench_phase, PrinterBenchPhase::Active) {
                    String::new()
                } else {
                    let shell_hint = if lp.base_shape.has_regional_variant() {
                        MediaStyle::for_game(&lp.game)
                            .shape
                            .shell_region_label()
                            .map(|label| format!("X Shell: {label}"))
                    } else {
                        None
                    };
                    match &lp.phase {
                        PrinterPhase::Loading { .. } => "B Cancel".to_string(),
                        PrinterPhase::TitlePicker { .. } => {
                            "Up/Down Select   L/R Page   A Choose   B Cancel".to_string()
                        }
                        PrinterPhase::Preview(p) => {
                            let is_optical = lp.spec.kind == ScrapeKind::OpticalDisc;
                            let is_disc = p.active_tab == PrinterTab::Disc;
                            let is_logo = active_option(p)
                                .is_some_and(|o| o.kind == ArtOptionKind::LogoLabel);
                            let mut parts: Vec<String> = Vec::new();
                            if is_optical {
                                parts.push(if is_disc {
                                    "L/R Close Case".to_string()
                                } else {
                                    "L/R Open Case".to_string()
                                });
                            }
                            parts.push("Left/Right Art".to_string());
                            if is_logo {
                                parts.push("Up/Down Color".to_string());
                            }
                            if let Some(sh) = shell_hint {
                                parts.push(sh);
                            }
                            parts.push("Y Title".to_string());
                            parts.push("A Print".to_string());
                            parts.push("B Back".to_string());
                            parts.join("  ")
                        }
                        PrinterPhase::Error {
                            allow_title_search, ..
                        } => {
                            let mut parts: Vec<String> = Vec::new();
                            if let Some(sh) = shell_hint {
                                parts.push(sh);
                            }
                            if *allow_title_search {
                                parts.push("Y Search Title".to_string());
                            }
                            parts.push("B Back".to_string());
                            parts.join("   ")
                        }
                    }
                }
            }
            OverlayMode::None => String::new(),
        };

        match &app.overlay {
            OverlayMode::None => {}
            OverlayMode::Menu { page, idx } => {
                let items: Vec<String> = build_menu_entries(app, *page)
                    .into_iter()
                    .map(|(label, _)| label)
                    .collect();
                let sel = (*idx).min(items.len().saturating_sub(1));
                draw_menu_overlay(
                    renderer,
                    text,
                    m,
                    page.title(),
                    &items,
                    sel,
                    theme,
                    style.accent_color,
                );
            }
            OverlayMode::PickSystem { systems, idx } => {
                let items: Vec<String> = systems
                    .iter()
                    .map(|s| format!("{} ({})", s.name, s.tag))
                    .collect();
                draw_picker_overlay(
                    renderer,
                    text,
                    m,
                    "Add Game to Shelf - System",
                    &items,
                    None,
                    *idx,
                    "No ROM folders with emulators found",
                    theme,
                    style.accent_color,
                );
            }
            OverlayMode::PickGame {
                systems,
                sys_idx,
                games,
                tags,
                on_shelf,
                idx,
            } => {
                let sys_name = systems
                    .get(*sys_idx)
                    .map(|s| s.name.as_str())
                    .unwrap_or("Games");
                draw_game_picker_overlay(
                    renderer,
                    text,
                    m,
                    sys_name,
                    games,
                    tags,
                    on_shelf,
                    *idx,
                    "No games found in this folder",
                    theme,
                    style.accent_color,
                );
            }
            OverlayMode::LabelPrinter(lp) => {
                let lp_accent = MediaStyle::for_game(&lp.game).accent_color;
                render_label_printer_workbench(
                    app, lp, renderer, text, art_cache, m, theme, lp_accent,
                );
            }
        }

        if let OverlayMode::LabelPrinter(lp) = &app.overlay {
            if !matches!(lp.phase, PrinterPhase::TitlePicker { .. }) {
                draw_printer_footer_hints(renderer, text, m, &hints, theme);
            } else {
                draw_overlay_footer_hints(renderer, text, m, &hints, theme);
            }
        } else {
            draw_overlay_footer_hints(renderer, text, m, &hints, theme);
        }
    }

    draw_toast(
        renderer,
        text,
        m,
        &app.toast.text,
        app.toast.alpha(),
        app.toast.slide(),
        theme,
    );

    if let Some(view) = app.osd.active_view() {
        draw_hardware_osd(renderer, art_cache, m, &view, theme);
    }

    if let Some(sh) = shutter {
        renderer.set_viewport(None);
        renderer.set_scale(1.0, 1.0);
        draw_power_down_shutter(renderer, m.width, m.height, sh);
    } else if !app.screen_fade.is_powering_off() {
        let fade_alpha = app.screen_fade.overlay_alpha();
        if fade_alpha > 0 {
            renderer.fill_rect(
                SdlRect {
                    x: 0,
                    y: 0,
                    w: m.width,
                    h: m.height,
                },
                Color::rgba(0, 0, 0, fade_alpha),
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_label_printer_workbench(
    app: &AppState,
    lp: &LabelPrinterState,
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    art_cache: &mut ArtCache,
    m: &UiMetrics,
    theme: &Theme,
    system_accent: Color,
) {
    let mut tab_is_disc = false;
    let mut option_label = String::new();
    let mut is_logo_option = false;
    let mut logo_preset_idx = 0usize;
    let mut has_options = false;
    let mut candidate_preview_key: Option<PreviewKey> = None;
    let mut candidate_art: Option<&RgbaImage> = None;
    let mut is_loading_art = false;
    let mut loading_status: Option<&str> = None;
    let mut picker_labels: Vec<String> = Vec::new();
    let mut picker_selected = 0usize;
    let mut error_card: Option<ErrorSheet<'_>> = None;

    match &lp.phase {
        PrinterPhase::Loading { status } => {
            loading_status = Some(status.as_str());
        }
        PrinterPhase::TitlePicker { candidates, idx } => {
            picker_labels = candidates
                .iter()
                .map(|c| {
                    if c.year.is_empty() {
                        format!("{} ({})", c.title, c.region)
                    } else {
                        format!("{} ({}, {})", c.title, c.region, c.year)
                    }
                })
                .collect();
            picker_selected = *idx;
        }
        PrinterPhase::Preview(p) => {
            let (opts, opt_idx, preset_idx, is_disc) = tab_fields(p, p.active_tab);
            tab_is_disc = is_disc;
            has_options = !opts.is_empty();
            let active_opt = opts.get(opt_idx);
            is_logo_option = active_opt.is_some_and(|o| o.kind == ArtOptionKind::LogoLabel);
            logo_preset_idx = preset_idx;
            option_label = format_option_pill(active_opt, opt_idx, opts.len(), preset_idx);
            if has_options {
                let shell_shape = MediaStyle::for_game(&lp.game).shape;
                let key = preview_key_for(
                    &p.game_match.id,
                    opt_idx,
                    is_disc,
                    active_opt,
                    preset_idx,
                    shell_shape,
                );
                candidate_art = p.images.get(&key);
                is_loading_art = candidate_art.is_none();
                candidate_preview_key = Some(key);
            }
        }
        PrinterPhase::Error { title, detail, .. } => {
            error_card = Some(ErrorSheet { title, detail });
        }
    }

    let on_disk_key = PreviewKey {
        game_id: "__on_disk__".to_string(),
        option_idx: usize::MAX,
        tab_is_disc,
        preset_idx: 0,
        shape: None,
    };

    let flying_art = lp.flying_art.as_ref().map(|f| FlyingStickerView {
        preview_key: &f.preview_key,
        image: &f.image,
        circular: f.circular,
        tab_is_disc: f.tab_is_disc,
    });

    let title_picker = if picker_labels.is_empty() {
        None
    } else {
        Some(TitlePickerSheet {
            candidates: &picker_labels,
            selected: picker_selected,
        })
    };

    draw_label_printer_workbench(
        renderer,
        text,
        art_cache,
        m,
        theme,
        system_accent,
        app.clock_secs,
        WorkbenchView {
            games: &app.collection.games,
            game_idx: app.game_idx,
            scroll_pos: app.scroll.pos,
            scroll_vel: app.scroll.vel,
            game: &lp.game,
            is_optical: lp.spec.kind == ScrapeKind::OpticalDisc,
            tab_is_disc,
            slot_empty: lp.slot_empty,
            bench_phase: lp.bench_phase,
            feed_bounce_elapsed: lp.feed_bounce_elapsed,
            option_label: &option_label,
            is_logo_option,
            logo_preset_idx,
            has_options,
            candidate_preview_key: candidate_preview_key.as_ref(),
            candidate_art,
            is_loading_art,
            flying_art,
            on_disk_key: &on_disk_key,
            loading_status,
            title_picker,
            error_card,
        },
    );
}

fn tab_fields(p: &LabelPrinterPreviewData, tab: PrinterTab) -> (&[ArtOption], usize, usize, bool) {
    match tab {
        PrinterTab::Cover => (
            &p.game_match.cover_options,
            p.cover_idx,
            p.cover_preset,
            false,
        ),
        PrinterTab::Disc => (&p.game_match.disc_options, p.disc_idx, p.disc_preset, true),
    }
}

fn active_option(p: &LabelPrinterPreviewData) -> Option<&ArtOption> {
    let (opts, idx, _, _) = tab_fields(p, p.active_tab);
    opts.get(idx)
}

fn preview_key_for(
    game_id: &str,
    opt_idx: usize,
    is_disc: bool,
    opt: Option<&ArtOption>,
    preset_idx: usize,
    shell_shape: MediaShape,
) -> PreviewKey {
    let (effective_preset, shape) = match opt {
        Some(o) if o.kind == ArtOptionKind::LogoLabel => (
            preset_idx % LOGO_PRESET_COUNT,
            (!is_disc).then_some(shell_shape),
        ),
        _ => (0, None),
    };
    PreviewKey {
        game_id: game_id.to_string(),
        option_idx: opt_idx,
        tab_is_disc: is_disc,
        preset_idx: effective_preset,
        shape,
    }
}

fn tab_preview_key(
    p: &LabelPrinterPreviewData,
    tab: PrinterTab,
    shell_shape: MediaShape,
) -> Option<PreviewKey> {
    let (opts, idx, preset, is_disc) = tab_fields(p, tab);
    let opt = opts.get(idx)?;
    Some(preview_key_for(
        &p.game_match.id,
        idx,
        is_disc,
        Some(opt),
        preset,
        shell_shape,
    ))
}

fn format_option_pill(
    opt: Option<&ArtOption>,
    idx: usize,
    total: usize,
    preset_idx: usize,
) -> String {
    let Some(opt) = opt else {
        return "No options".to_string();
    };
    if opt.kind == ArtOptionKind::LogoLabel {
        format!(
            "{} · {}  ({}/{})",
            opt.label,
            logo_preset_name(preset_idx),
            idx + 1,
            total
        )
    } else {
        format!("{} · {}  ({}/{})", opt.label, opt.region, idx + 1, total)
    }
}

fn format_bytes_human(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * 1024;
    if bytes < KB {
        format!("{bytes} B")
    } else if bytes < MB {
        format!("{} KB", (bytes + KB / 2) / KB)
    } else {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    }
}

fn sync_printer_shell_to_active_option(lp: &mut LabelPrinterState) {
    let PrinterPhase::Preview(p) = &lp.phase else {
        return;
    };
    let Some(opt) = p.game_match.cover_options.get(p.cover_idx) else {
        return;
    };
    if opt.kind == ArtOptionKind::LogoLabel {
        return;
    }
    if let Some(reg) = GameRegion::from_code(&opt.region) {
        lp.preview_region = reg;
        lp.game.region_override = Some(reg);
        lp.manual_region_set = false;
    }
}

fn open_label_printer(app: &mut AppState, sfx: &mut SoundBank) {
    let Some(game) = app.current_game().cloned() else {
        return;
    };
    if app.opts.preview {
        sfx.play(SoundEffect::Back);
        app.toast.show("Label Printer unavailable in preview mode");
        return;
    }
    let Some(spec) = resolve_system(&game) else {
        sfx.play(SoundEffect::Back);
        app.toast.show("Unsupported system for Label Printer");
        return;
    };
    if !matches!(app.status.wifi, WifiStatus::Connected(_)) {
        app.status = SystemStatus::read_live();
    }
    let base_shape = MediaStyle::for_game(&game).shape.base_family();
    let preview_region = game.effective_region();
    let is_offline_uncached = !matches!(app.status.wifi, WifiStatus::Connected(_))
        && !has_cached_lookup(&game, spec, &app.paths);
    if is_offline_uncached && !base_shape.has_regional_variant() {
        sfx.play(SoundEffect::Back);
        app.toast.show("Connect to WiFi to open Label Printer");
        return;
    }

    let worker = PrinterWorker::new();
    let phase = if is_offline_uncached {
        PrinterPhase::Error {
            title: "Offline".to_string(),
            detail: "Connect to WiFi for stickers, or press X to switch shell.".to_string(),
            allow_title_search: false,
        }
    } else {
        worker.send(PrinterCommand::LookupGame {
            game: game.clone(),
            spec,
            paths: app.paths.clone(),
        });
        PrinterPhase::Loading {
            status: "Hashing ROM...".to_string(),
        }
    };
    sfx.play(SoundEffect::Toggle);
    app.overlay = OverlayMode::LabelPrinter(Box::new(LabelPrinterState {
        game,
        spec,
        worker,
        phase,
        bench_phase: PrinterBenchPhase::entering(),
        feed_bounce_elapsed: PRINTER_FEED_PRINT_SECS,
        cover_printed: false,
        disc_printed: false,
        slot_empty: false,
        flying_art: None,
        pending_commit: None,
        base_shape,
        preview_region,
        manual_region_set: false,
    }));
}

fn request_preview_for(lp: &mut LabelPrinterState, tab: PrinterTab, paths: &NextUiPaths) {
    let shell_shape = MediaStyle::for_game(&lp.game).shape;
    let PrinterPhase::Preview(p) = &mut lp.phase else {
        return;
    };
    let (opts, idx, preset, is_disc) = tab_fields(p, tab);
    let Some(opt) = opts.get(idx).cloned() else {
        return;
    };
    let key = preview_key_for(
        &p.game_match.id,
        idx,
        is_disc,
        Some(&opt),
        preset,
        shell_shape,
    );
    if p.images.contains_key(&key) || !p.pending.insert(key.clone()) {
        return;
    }
    let (canvas_w, canvas_h) = if is_disc {
        (LOGO_CANVAS_DISC_SIZE, LOGO_CANVAS_DISC_SIZE)
    } else {
        let style = MediaStyle::for_game(&lp.game);
        let (_, _, nw, nh) = normalized_label_target(style.shape, false);
        let label_ar = ((nw * style.aspect_ratio) / nh.max(0.01)).clamp(0.45, 6.5);
        if label_ar >= 1.0 {
            let w = LOGO_CANVAS_MAX_DIM;
            let h = ((w as f32 / label_ar).round() as u32)
                .clamp(LOGO_CANVAS_MIN_DIM, LOGO_CANVAS_MAX_DIM);
            (w, h)
        } else {
            let h = LOGO_CANVAS_MAX_DIM;
            let w = ((h as f32 * label_ar).round() as u32)
                .clamp(LOGO_CANVAS_MIN_DIM, LOGO_CANVAS_MAX_DIM);
            (w, h)
        }
    };
    lp.worker.send(PrinterCommand::FetchPreview {
        key,
        url: opt.url,
        title_seed: lp.game.title.clone(),
        kind: opt.kind,
        preset_idx: preset,
        canvas_w,
        canvas_h,
        circular: is_disc,
        paths: paths.clone(),
    });
}

fn enter_preview_phase(lp: &mut LabelPrinterState, game_match: GameMatch, paths: &NextUiPaths) {
    lp.slot_empty = false;
    lp.phase = PrinterPhase::Preview(Box::new(LabelPrinterPreviewData {
        game_match,
        active_tab: PrinterTab::Cover,
        cover_idx: 0,
        disc_idx: 0,
        cover_preset: 0,
        disc_preset: 0,
        images: HashMap::new(),
        pending: HashSet::new(),
    }));
    sync_printer_shell_to_active_option(lp);
    request_preview_for(lp, PrinterTab::Cover, paths);
    if lp.spec.kind == ScrapeKind::OpticalDisc {
        request_preview_for(lp, PrinterTab::Disc, paths);
    }
}

fn error_phase_for(err: ScrapeError, title_seed: &str, cfg_path: &Path) -> PrinterPhase {
    match err {
        ScrapeError::MissingCredentials => PrinterPhase::Error {
            title: "Credentials Needed".to_string(),
            detail: format!("Configure devid/devpassword in {}", cfg_path.display()),
            allow_title_search: false,
        },
        ScrapeError::AuthRejected => PrinterPhase::Error {
            title: "Authentication Failed".to_string(),
            detail: format!("Check ssid/sspassword in {}", cfg_path.display()),
            allow_title_search: false,
        },
        ScrapeError::ClockSkew => PrinterPhase::Error {
            title: "Clock Sync Required".to_string(),
            detail: "HTTPS failed because the device clock is out of date.".to_string(),
            allow_title_search: false,
        },
        ScrapeError::RateLimited => PrinterPhase::Error {
            title: "ScreenScraper Busy".to_string(),
            detail: format!(
                "Daily/guest quota reached. Add personal ssid in {} or retry later.",
                cfg_path.display()
            ),
            allow_title_search: false,
        },
        ScrapeError::Offline => PrinterPhase::Error {
            title: "Offline".to_string(),
            detail: "Connect to WiFi and try again.".to_string(),
            allow_title_search: false,
        },
        ScrapeError::Network(msg) => PrinterPhase::Error {
            title: "Lookup Error".to_string(),
            detail: format!("Failed for \"{title_seed}\": {msg}"),
            allow_title_search: true,
        },
    }
}

fn poll_label_printer(app: &mut AppState, sfx: &mut SoundBank) {
    let OverlayMode::LabelPrinter(lp) = &mut app.overlay else {
        return;
    };
    let paths = &app.paths;
    while let Some(evt) = lp.worker.try_recv() {
        match evt {
            PrinterEvent::Status(msg) => {
                if let PrinterPhase::Loading { status } = &mut lp.phase {
                    *status = msg;
                }
            }
            PrinterEvent::Matched(m) => {
                enter_preview_phase(lp, m, paths);
            }
            PrinterEvent::Candidates(list) => {
                if list.is_empty() {
                    lp.phase = PrinterPhase::Error {
                        title: "No Matches Found".to_string(),
                        detail: format!(
                            "No ScreenScraper entries found for \"{}\".",
                            clean_rom_title(&lp.game.raw_name)
                        ),
                        allow_title_search: true,
                    };
                } else if list.len() == 1 {
                    let only = list.into_iter().next().unwrap();
                    enter_preview_phase(lp, only, paths);
                } else {
                    lp.phase = PrinterPhase::TitlePicker {
                        candidates: list,
                        idx: 0,
                    };
                }
            }
            PrinterEvent::PreviewReady { key, image } => {
                let mut active_arrived = false;
                let shell_shape = MediaStyle::for_game(&lp.game).shape;
                if let PrinterPhase::Preview(p) = &mut lp.phase {
                    p.pending.remove(&key);
                    active_arrived =
                        tab_preview_key(p, p.active_tab, shell_shape).as_ref() == Some(&key);
                    p.images.insert(key, image);
                }
                if active_arrived && matches!(lp.bench_phase, PrinterBenchPhase::Active) {
                    lp.slot_empty = false;
                    lp.feed_bounce_elapsed = 0.0;
                    sfx.play(SoundEffect::PrinterMotor);
                }
            }
            PrinterEvent::Error(err) => {
                let seed = clean_rom_title(&lp.game.raw_name);
                lp.phase = error_phase_for(err, &seed, &paths.scraper_config_path());
            }
        }
    }
}

fn trigger_title_search(lp: &mut LabelPrinterState, paths: &NextUiPaths) {
    let query = clean_rom_title(&lp.game.title);
    lp.phase = PrinterPhase::Loading {
        status: format!("Searching \"{query}\"..."),
    };
    lp.worker.send(PrinterCommand::SearchTitle {
        system_id: lp.spec.system_id,
        kind: lp.spec.kind,
        query,
        preferred_region: Some(lp.preview_region),
        paths: paths.clone(),
    });
}

fn finish_print_admire(
    lp: &mut LabelPrinterState,
    post_action: PostPrintAction,
    paths: &NextUiPaths,
    sfx: &SoundBank,
) {
    lp.flying_art = None;
    match post_action {
        PostPrintAction::StayActive => {
            lp.bench_phase = PrinterBenchPhase::Active;
        }
        PostPrintAction::ExitToShelf => {
            lp.bench_phase = PrinterBenchPhase::exiting();
        }
        PostPrintAction::OpenCaseForDisc => {
            if let PrinterPhase::Preview(p) = &mut lp.phase {
                p.active_tab = PrinterTab::Disc;
            }
            lp.slot_empty = true;
            request_preview_for(lp, PrinterTab::Disc, paths);
            lp.bench_phase = PrinterBenchPhase::case_transition(true, false);
            sfx.play(SoundEffect::DiscCaseOpen);
        }
        PostPrintAction::CloseCaseAndExit => {
            lp.slot_empty = true;
            lp.bench_phase = PrinterBenchPhase::case_transition(false, true);
            sfx.play(SoundEffect::DiscSnapIn);
        }
    }
}

fn print_active_label(app: &mut AppState, sfx: &mut SoundBank) {
    let OverlayMode::LabelPrinter(lp) = &mut app.overlay else {
        return;
    };
    let shell_shape = MediaStyle::for_game(&lp.game).shape;
    let PrinterPhase::Preview(p) = &lp.phase else {
        return;
    };

    let active_tab = p.active_tab;
    let Some(active_key) = tab_preview_key(p, active_tab, shell_shape) else {
        sfx.play(SoundEffect::Back);
        app.toast.show("No artwork selected");
        return;
    };
    let Some(active_img) = p.images.get(&active_key).cloned() else {
        sfx.play(SoundEffect::Back);
        app.toast.show("Preview still loading...");
        return;
    };

    let Some(rom_dir) = lp.game.rom_path.parent() else {
        return;
    };
    let Some(stem) = lp.game.rom_path.file_stem().and_then(|s| s.to_str()) else {
        return;
    };
    let media_dir = rom_dir.join(".media");
    let is_disc = active_tab == PrinterTab::Disc;
    let dest = if is_disc {
        media_dir.join(format!("{stem}.disc.png"))
    } else {
        media_dir.join(format!("{stem}.cover.png"))
    };

    let (opts, opt_idx, _, _) = tab_fields(p, active_tab);
    let trim = opts
        .get(opt_idx)
        .is_some_and(|o| o.kind == ArtOptionKind::Sticker);
    if let Err(err) = save_printed_png(&active_img, &dest, trim) {
        sfx.play(SoundEffect::Back);
        app.toast.show(format!("Print error: {err}"));
        return;
    }

    if is_disc {
        lp.disc_printed = true;
    } else {
        lp.cover_printed = true;
        if lp.base_shape.has_regional_variant() {
            let _ = save_region_override(&lp.game.rom_path, lp.preview_region);
        }
    }

    let post_action = if lp.spec.kind == ScrapeKind::OpticalDisc {
        if !is_disc {
            if !p.game_match.disc_options.is_empty() && !lp.disc_printed {
                PostPrintAction::OpenCaseForDisc
            } else {
                PostPrintAction::ExitToShelf
            }
        } else {
            PostPrintAction::CloseCaseAndExit
        }
    } else {
        PostPrintAction::ExitToShelf
    };

    let region_override =
        (!is_disc && lp.base_shape.has_regional_variant()).then_some(lp.preview_region);

    lp.slot_empty = true;
    lp.flying_art = Some(FlyingSticker {
        preview_key: active_key,
        image: active_img,
        circular: is_disc,
        tab_is_disc: is_disc,
    });
    lp.pending_commit = Some(PendingPrintCommit {
        game_id: lp.game.id.clone(),
        cover_dest: (!is_disc).then_some(dest),
        saved_cover: !is_disc,
        region_override,
    });
    lp.bench_phase = PrinterBenchPhase::printing(post_action);
}

fn handle_label_printer_input(
    app: &mut AppState,
    frame: &InputFrame,
    sfx: &mut SoundBank,
    art_cache: &mut ArtCache,
) {
    let paths = app.paths.clone();
    if let OverlayMode::LabelPrinter(lp) = &mut app.overlay {
        match lp.bench_phase {
            PrinterBenchPhase::Printing { .. } => {
                if let Some(post_action) = lp.bench_phase.fast_skip_admire() {
                    if frame.just(Action::Confirm)
                        || frame.just(Action::Back)
                        || frame.just(Action::Menu)
                    {
                        sfx.play(SoundEffect::Tick);
                        finish_print_admire(lp, post_action, &paths, sfx);
                    }
                }
                return;
            }
            PrinterBenchPhase::CaseTransition { exit_after, .. } => {
                if exit_after && (frame.just(Action::Back) || frame.just(Action::Menu)) {
                    lp.worker.cancel();
                    app.overlay = OverlayMode::None;
                    sfx.play(SoundEffect::Back);
                }
                return;
            }
            PrinterBenchPhase::Exiting { .. } => {
                if frame.just(Action::Back) || frame.just(Action::Menu) {
                    lp.worker.cancel();
                    app.overlay = OverlayMode::None;
                    sfx.play(SoundEffect::Back);
                }
                return;
            }
            PrinterBenchPhase::Entering { .. } | PrinterBenchPhase::Active => {}
        }
    }

    if frame.just(Action::Back) || frame.just(Action::Menu) {
        if let OverlayMode::LabelPrinter(lp) = &mut app.overlay {
            lp.worker.cancel();
            let close_open_case = lp.spec.kind == ScrapeKind::OpticalDisc
                && matches!(&lp.phase, PrinterPhase::Preview(p) if p.active_tab == PrinterTab::Disc);
            if close_open_case {
                lp.slot_empty = true;
                lp.bench_phase = PrinterBenchPhase::case_transition(false, true);
                sfx.play(SoundEffect::DiscSnapIn);
            } else {
                lp.bench_phase = PrinterBenchPhase::exiting();
                sfx.play(SoundEffect::Back);
            }
        }
        return;
    }

    let OverlayMode::LabelPrinter(lp) = &mut app.overlay else {
        return;
    };

    let mut chosen_candidate: Option<GameMatch> = None;
    let mut should_print = false;
    let mut should_search = false;
    let mut should_toggle_shell = false;
    let mut sync_cover_option = false;
    let mut request_tab: Option<PrinterTab> = None;
    let mut print_feed_now = false;
    let mut switch_case_tab: Option<PrinterTab> = None;
    let mut switched_region: Option<(String, GameRegion)> = None;

    let shell_shape = MediaStyle::for_game(&lp.game).shape;

    match &mut lp.phase {
        PrinterPhase::Loading { .. } => {}
        PrinterPhase::TitlePicker { candidates, idx } => {
            if candidates.is_empty() {
                return;
            }
            if let Some(next) = step_list_cursor(*idx, candidates.len(), frame, GAME_PAGE_STEP) {
                *idx = next;
                sfx.play(SoundEffect::Tick);
            } else if frame.just(Action::Confirm) {
                chosen_candidate = candidates.get(*idx).cloned();
                sfx.play(SoundEffect::Toggle);
            }
        }
        PrinterPhase::Preview(p) => {
            if frame.just(Action::Confirm) {
                should_print = true;
            } else if frame.just(Action::Info) {
                should_toggle_shell = true;
            } else if frame.just(Action::Favorite) {
                should_search = true;
                sfx.play(SoundEffect::Toggle);
            } else if lp.spec.kind == ScrapeKind::OpticalDisc
                && (frame.just(Action::ShelfPrev) || frame.just(Action::ShelfNext))
            {
                p.active_tab = match p.active_tab {
                    PrinterTab::Cover => PrinterTab::Disc,
                    PrinterTab::Disc => PrinterTab::Cover,
                };
                switch_case_tab = Some(p.active_tab);
            } else {
                let (len, is_logo) = {
                    let (opts, idx, _, _) = tab_fields(p, p.active_tab);
                    (
                        opts.len(),
                        opts.get(idx)
                            .is_some_and(|o| o.kind == ArtOptionKind::LogoLabel),
                    )
                };

                if len > 0 && (frame.triggered(Action::Left) || frame.triggered(Action::Right)) {
                    let forward = frame.triggered(Action::Right);
                    let target_idx = match p.active_tab {
                        PrinterTab::Cover => &mut p.cover_idx,
                        PrinterTab::Disc => &mut p.disc_idx,
                    };
                    *target_idx = if forward {
                        (*target_idx + 1) % len
                    } else if *target_idx == 0 {
                        len - 1
                    } else {
                        *target_idx - 1
                    };
                    let tab = p.active_tab;
                    if tab == PrinterTab::Cover {
                        sync_cover_option = true;
                    }
                    let cached = tab_preview_key(p, tab, shell_shape)
                        .is_some_and(|k| p.images.contains_key(&k));
                    if cached {
                        print_feed_now = true;
                    } else {
                        sfx.play(SoundEffect::PrinterFeedTick);
                    }
                    request_tab = Some(tab);
                } else if is_logo && (frame.triggered(Action::Up) || frame.triggered(Action::Down))
                {
                    let forward = frame.triggered(Action::Down);
                    let target_preset = match p.active_tab {
                        PrinterTab::Cover => &mut p.cover_preset,
                        PrinterTab::Disc => &mut p.disc_preset,
                    };
                    *target_preset = if forward {
                        (*target_preset + 1) % LOGO_PRESET_COUNT
                    } else if *target_preset == 0 {
                        LOGO_PRESET_COUNT - 1
                    } else {
                        *target_preset - 1
                    };
                    let tab = p.active_tab;
                    let cached = tab_preview_key(p, tab, shell_shape)
                        .is_some_and(|k| p.images.contains_key(&k));
                    if cached {
                        print_feed_now = true;
                    } else {
                        sfx.play(SoundEffect::PrinterFeedTick);
                    }
                    request_tab = Some(tab);
                }
            }
        }
        PrinterPhase::Error {
            allow_title_search, ..
        } => {
            if frame.just(Action::Info) {
                should_toggle_shell = true;
            } else if *allow_title_search && frame.just(Action::Favorite) {
                should_search = true;
                sfx.play(SoundEffect::Toggle);
            }
        }
    }

    if sync_cover_option {
        sync_printer_shell_to_active_option(lp);
    }
    if let Some(tab) = request_tab {
        request_preview_for(lp, tab, &paths);
    }
    if should_toggle_shell {
        if let Some(next_region) = lp.base_shape.alternate_region(lp.preview_region) {
            let old_shape = MediaStyle::for_game(&lp.game).shape;
            lp.preview_region = next_region;
            lp.game.region_override = Some(next_region);
            lp.manual_region_set = true;
            let new_shape = MediaStyle::for_game(&lp.game).shape;
            let _ = save_region_override(&lp.game.rom_path, next_region);
            switched_region = Some((lp.game.id.clone(), next_region));
            sfx.play(SoundEffect::Toggle);

            let mut re_request_cover_logo = false;
            if let PrinterPhase::Preview(p) = &mut lp.phase {
                if old_shape != new_shape {
                    let logo_indices: HashSet<usize> = p
                        .game_match
                        .cover_options
                        .iter()
                        .enumerate()
                        .filter(|(_, o)| o.kind == ArtOptionKind::LogoLabel)
                        .map(|(i, _)| i)
                        .collect();
                    p.images
                        .retain(|k, _| k.tab_is_disc || !logo_indices.contains(&k.option_idx));
                    p.pending
                        .retain(|k| k.tab_is_disc || !logo_indices.contains(&k.option_idx));
                }
                re_request_cover_logo = p.active_tab == PrinterTab::Cover
                    && p.game_match
                        .cover_options
                        .get(p.cover_idx)
                        .is_some_and(|o| o.kind == ArtOptionKind::LogoLabel);
            }
            if re_request_cover_logo {
                request_preview_for(lp, PrinterTab::Cover, &paths);
            }
        }
    }

    if let Some(tab) = switch_case_tab {
        let opening = tab == PrinterTab::Disc;
        lp.slot_empty = true;
        request_preview_for(lp, tab, &paths);
        lp.bench_phase = PrinterBenchPhase::case_transition(opening, false);
        sfx.play(if opening {
            SoundEffect::DiscCaseOpen
        } else {
            SoundEffect::DiscSnapIn
        });
    }
    if print_feed_now {
        lp.slot_empty = false;
        lp.feed_bounce_elapsed = 0.0;
        sfx.play(SoundEffect::PrinterMotor);
    }
    if let Some(candidate) = chosen_candidate {
        enter_preview_phase(lp, candidate, &paths);
        return;
    }
    if should_search {
        trigger_title_search(lp, &paths);
        return;
    }
    if let Some((game_id, next_region)) = switched_region {
        if let Some(entry) = app.collection.games.iter_mut().find(|g| g.id == game_id) {
            entry.region_override = Some(next_region);
        }
        art_cache.invalidate_game(&game_id);
    }
    if should_print {
        print_active_label(app, sfx);
    }
}

fn begin_power_off(app: &mut AppState, sfx: &SoundBank) {
    begin_power_off_from(app, sfx, 0.0);
}

fn begin_power_off_from(app: &mut AppState, sfx: &SoundBank, start_progress: f32) {
    if app.screen_fade.is_powering_off() {
        return;
    }
    sfx.play(SoundEffect::Back);
    app.power_hold_visual = 0.0;
    app.screen_fade = ScreenFade::power_off_from(start_progress);
}

impl AppState {
    fn current_game(&self) -> Option<&GameEntry> {
        self.collection.games.get(self.game_idx)
    }

    fn current_theme(&self) -> &Theme {
        &self.resolved_theme
    }

    fn refresh_resolved_theme(&mut self) {
        self.resolved_theme = self
            .themes
            .get(self.theme_idx)
            .resolved_for_appearance(self.cfg.appearance);
    }
}

fn active_style(collection: &ShelfCollection, game_idx: usize) -> MediaStyle {
    if let Some(game) = collection.games.get(game_idx) {
        return MediaStyle::for_game(game);
    }
    MediaStyle::for_system("GBA", "")
}

fn update_backdrop_target(app: &mut AppState) {
    let style = active_style(&app.collection, app.game_idx);
    app.backdrop
        .set_target(style.backdrop_color, style.accent_color);
}

struct PerfLogger {
    enabled: bool,
    window_start_ms: u32,
    frames: u32,
    total_frame_ms: u64,
    max_frame_ms: u32,
}

impl PerfLogger {
    fn new(now_ms: u32) -> Self {
        let enabled = std::env::var("SLOTLIKE_PERF").ok().as_deref() == Some("1");
        Self {
            enabled,
            window_start_ms: now_ms,
            frames: 0,
            total_frame_ms: 0,
            max_frame_ms: 0,
        }
    }

    fn record(&mut self, now_ms: u32, frame_ms: u32) {
        if !self.enabled {
            return;
        }
        self.frames += 1;
        self.total_frame_ms += frame_ms as u64;
        self.max_frame_ms = self.max_frame_ms.max(frame_ms);
        let elapsed_ms = now_ms.saturating_sub(self.window_start_ms);
        if elapsed_ms >= 1000 && self.frames > 0 {
            let fps = self.frames as f32 * 1000.0 / elapsed_ms as f32;
            let avg_ms = self.total_frame_ms as f32 / self.frames as f32;
            eprintln!(
                "[perf] fps={fps:.1} avg={avg_ms:.2}ms max={}ms frames={}",
                self.max_frame_ms, self.frames
            );
            self.window_start_ms = now_ms;
            self.frames = 0;
            self.total_frame_ms = 0;
            self.max_frame_ms = 0;
        }
    }
}

fn resolve_initial_cursor(collection: &ShelfCollection, cfg: &UserConfig) -> usize {
    if collection.games.is_empty() || cfg.last_game.is_empty() {
        return 0;
    }
    collection
        .games
        .iter()
        .position(|g| g.rel_path == cfg.last_game)
        .unwrap_or(0)
}

fn save_cursor_config(app: &mut AppState) {
    if app.opts.preview {
        return;
    }
    if let Some(game) = app.current_game() {
        app.cfg.last_game = game.rel_path.clone();
    } else {
        app.cfg.last_game.clear();
    }
    let _ = app.cfg.save(&app.paths.config_path());
}

#[cfg(test)]
mod tests {
    use super::wrapped_reorder_target;

    #[test]
    fn wrapped_reorder_target_loops_both_directions() {
        assert_eq!(wrapped_reorder_target(0, 0, -1), None);
        assert_eq!(wrapped_reorder_target(0, 1, 1), None);
        assert_eq!(wrapped_reorder_target(0, 4, 0), None);
        assert_eq!(wrapped_reorder_target(0, 4, -1), Some(3));
        assert_eq!(wrapped_reorder_target(3, 4, 1), Some(0));

        let original = ["a", "b", "c", "d"];
        let mut items = original;
        let mut idx = 0;

        let left = wrapped_reorder_target(idx, items.len(), -1).unwrap();
        items.swap(idx, left);
        idx = left;
        assert_eq!(idx, 3);
        assert_eq!(items, ["d", "b", "c", "a"]);

        let right = wrapped_reorder_target(idx, items.len(), 1).unwrap();
        items.swap(idx, right);
        idx = right;
        assert_eq!(idx, 0);
        assert_eq!(items, original);
    }
}

#[cfg(test)]
mod gallery_capture {
    use super::*;
    use crate::config::AppearanceMode;
    use crate::input::HardwareInput;
    use crate::osd::HardwareSettingsSnapshot;
    use crate::scraper::client::ArtOption;

    const DT: f32 = 1.0 / 60.0;
    const CAPTURE_EVERY_N: usize = 3; // 20fps real-time output
    const SCRATCH_CAPTURE_ROOT: &str =
        "/var/home/pobega/.gemini/antigravity/brain/1bc44a01-b1e1-40aa-94d3-f29a752b2ced/scratch/real_capture";

    fn idle_frame() -> InputFrame {
        InputFrame {
            pressed: [false; 12],
            just_pressed: [false; 12],
            repeated: [false; 12],
            hardware: HardwareInput::default(),
        }
    }

    fn save_rgba_png(path: &Path, w: i32, h: i32, rgba: Vec<u8>) {
        let img = RgbaImage::from_raw(w as u32, h as u32, rgba).expect("valid framebuffer size");
        image::DynamicImage::ImageRgba8(img)
            .to_rgb8()
            .save(path)
            .expect("save captured PNG");
    }

    #[allow(clippy::too_many_arguments)]
    fn prewarm_all(
        app: &mut AppState,
        renderer: &SdlRenderer,
        text: &mut TextEngine,
        art_cache: &mut ArtCache,
        metrics: &UiMetrics,
        sfx: &mut SoundBank,
        now_ms: &mut u32,
    ) {
        let theme = app.current_theme().clone();
        for idx in 0..app.collection.games.len() {
            art_cache.prewarm_for_focus(
                metrics.width,
                metrics.height,
                text,
                &app.collection.games,
                idx,
                &theme,
            );
        }
        let idle = idle_frame();
        for _ in 0..50 {
            *now_ms += 16;
            std::thread::sleep(std::time::Duration::from_millis(8));
            handle_input(app, &idle, sfx, art_cache);
            step_animations(app, DT, &idle, sfx, art_cache);
            art_cache.begin_frame();
            art_cache.pump_uploads(renderer, *now_ms);
            render_frame(app, renderer, text, art_cache, metrics, *now_ms);
            renderer.present();
            if app.neighbor_reveal < 1.0 {
                app.neighbor_reveal = 1.0;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn run_ticks(
        app: &mut AppState,
        frame: &InputFrame,
        ticks: usize,
        dir: Option<&Path>,
        frame_counter: &mut usize,
        tick_idx: &mut usize,
        renderer: &SdlRenderer,
        text: &mut TextEngine,
        art_cache: &mut ArtCache,
        sfx: &mut SoundBank,
        metrics: &UiMetrics,
        now_ms: &mut u32,
        osd_snap: Option<HardwareSettingsSnapshot>,
    ) {
        for _ in 0..ticks {
            *now_ms += 16;
            if let Some(snap) = osd_snap {
                app.osd.drive_snapshot(snap, frame.hardware, DT);
            }
            handle_input(app, frame, sfx, art_cache);
            step_animations(app, DT, frame, sfx, art_cache);
            art_cache.begin_frame();
            art_cache.pump_uploads(renderer, *now_ms);
            render_frame(app, renderer, text, art_cache, metrics, *now_ms);
            if let Some(out_dir) = dir {
                if (*tick_idx).is_multiple_of(CAPTURE_EVERY_N) {
                    let (w, h, rgba) = renderer.read_pixels_rgba().expect("read pixels");
                    let path = out_dir.join(format!("frame_{:04}.png", *frame_counter));
                    save_rgba_png(&path, w, h, rgba);
                    *frame_counter += 1;
                }
                *tick_idx += 1;
            }
            renderer.present();
        }
    }

    fn snap_focus(app: &mut AppState, idx: usize) {
        app.game_idx = idx;
        app.scroll.snap(idx as f32);
        app.insert_phase = InsertPhase::Idle;
        app.reorder = None;
        app.exit_hold.reset();
        app.confirm_hold.reset();
        app.remove_hold.reset();
        app.remove_settle.clear();
        app.neighbor_reveal = 1.0;
        app.should_exit = false;
        let style = active_style(&app.collection, idx);
        app.backdrop = BackdropBlend::new(style.backdrop_color, style.accent_color);
    }

    #[test]
    #[ignore]
    fn capture_real_gallery() {
        let root = Path::new(SCRATCH_CAPTURE_ROOT);
        let dir_insert = root.join("insert_clamshell");
        let dir_shelf = root.join("shelf_controls");
        let dir_hw = root.join("hardware_controls");
        for d in [&dir_insert, &dir_shelf, &dir_hw] {
            let _ = fs::remove_dir_all(d);
            fs::create_dir_all(d).expect("create capture dir");
        }

        let sdl = SdlContext::init(SDL_INIT_VIDEO).expect("init SDL video");
        let _keep_sdl = &sdl;
        let window = SdlWindow::create("Slotlike", 720, 480).expect("create SDL window");
        let renderer = SdlRenderer::create(&window).expect("create SDL renderer");
        let metrics = UiMetrics::from_size(720, 480);

        let paths = NextUiPaths::from_env(None, None);
        let opts =
            CliOptions::parse(["slotlike".to_string(), "--preview".to_string()]).expect("preview");
        let cfg = UserConfig {
            theme: "card-fan".to_string(),
            appearance: AppearanceMode::Dark,
            sfx_enabled: false,
            ..UserConfig::default()
        };

        let collection = preview::build_preview_library();
        let themes = ThemeRegistry::builtin_only();
        let theme_idx = themes.find_index("card-fan");
        let resolved_theme = themes
            .get(theme_idx)
            .resolved_for_appearance(AppearanceMode::Dark);
        let font_path = resolved_theme.font_path();
        let mut text = TextEngine::load_with_fallback(font_path.as_deref(), None).expect("font");
        let mut art_cache = ArtCache::new();
        let mut sfx = SoundBank::with_theme_dir(false, None);
        let initial_style = active_style(&collection, 0);

        let mut app = AppState {
            paths,
            opts,
            cfg,
            themes,
            theme_idx,
            resolved_theme,
            loaded_theme_font: font_path,
            collection: collection.clone(),
            game_idx: 0,
            scroll: Spring::new(0.0, 210.0, 24.0),
            backdrop: BackdropBlend::new(initial_style.backdrop_color, initial_style.accent_color),
            insert_phase: InsertPhase::Idle,
            exit_hold: ExitHoldState::new(),
            confirm_hold: ShelfConfirmState::new(),
            remove_hold: RemoveHoldState::new(),
            remove_settle: RemoveSettleAnim::new(),
            reorder: None,
            reorder_anim: ShelfReorderAnim::new(),
            neighbor_reveal: 1.0,
            screen_fade: ScreenFade::wake_fade_in(),
            power_hold_visual: 0.0,
            overlay: OverlayMode::None,
            boot_enabled: false,
            toast: ToastState::new(),
            status: SystemStatus {
                time_str: "11:15".to_string(),
                battery_pct: Some(84),
                charging: false,
                wifi: WifiStatus::Connected(3),
                audio_output: AudioOutput::None,
            },
            evdev_audio_fallback: AudioOutput::None,
            osd: HardwareOsd::new("h700"),
            last_status_poll_ms: 0,
            clock_secs: 0.0,
            pending_launch: None,
            should_exit: false,
        };

        let mut now_ms = 1000u32;
        prewarm_all(
            &mut app,
            &renderer,
            &mut text,
            &mut art_cache,
            &metrics,
            &mut sfx,
            &mut now_ms,
        );

        let idle = idle_frame();
        let mut tap_a = idle_frame();
        tap_a.pressed[Action::Confirm as usize] = true;
        tap_a.just_pressed[Action::Confirm as usize] = true;

        let mut hold_a = idle_frame();
        hold_a.pressed[Action::Confirm as usize] = true;

        let mut tap_right = idle_frame();
        tap_right.pressed[Action::Right as usize] = true;
        tap_right.just_pressed[Action::Right as usize] = true;

        let mut tap_y = idle_frame();
        tap_y.pressed[Action::Favorite as usize] = true;
        tap_y.just_pressed[Action::Favorite as usize] = true;

        let mut hold_y = idle_frame();
        hold_y.pressed[Action::Favorite as usize] = true;

        let mut tap_b = idle_frame();
        tap_b.pressed[Action::Back as usize] = true;
        tap_b.just_pressed[Action::Back as usize] = true;

        let mut hold_b = idle_frame();
        hold_b.pressed[Action::Back as usize] = true;

        // 1. Insert & Clamshell Animations (GBA then PSX)
        let mut fc = 0usize;
        let mut ti = 0usize;
        snap_focus(&mut app, 0);
        prewarm_all(
            &mut app,
            &renderer,
            &mut text,
            &mut art_cache,
            &metrics,
            &mut sfx,
            &mut now_ms,
        );
        run_ticks(
            &mut app,
            &idle,
            24,
            Some(&dir_insert),
            &mut fc,
            &mut ti,
            &renderer,
            &mut text,
            &mut art_cache,
            &mut sfx,
            &metrics,
            &mut now_ms,
            None,
        );
        run_ticks(
            &mut app,
            &tap_a,
            1,
            Some(&dir_insert),
            &mut fc,
            &mut ti,
            &renderer,
            &mut text,
            &mut art_cache,
            &mut sfx,
            &metrics,
            &mut now_ms,
            None,
        );
        run_ticks(
            &mut app,
            &idle,
            68,
            Some(&dir_insert),
            &mut fc,
            &mut ti,
            &renderer,
            &mut text,
            &mut art_cache,
            &mut sfx,
            &metrics,
            &mut now_ms,
            None,
        );

        snap_focus(&mut app, 1);
        prewarm_all(
            &mut app,
            &renderer,
            &mut text,
            &mut art_cache,
            &metrics,
            &mut sfx,
            &mut now_ms,
        );
        run_ticks(
            &mut app,
            &idle,
            24,
            Some(&dir_insert),
            &mut fc,
            &mut ti,
            &renderer,
            &mut text,
            &mut art_cache,
            &mut sfx,
            &metrics,
            &mut now_ms,
            None,
        );
        run_ticks(
            &mut app,
            &tap_a,
            1,
            Some(&dir_insert),
            &mut fc,
            &mut ti,
            &renderer,
            &mut text,
            &mut art_cache,
            &mut sfx,
            &metrics,
            &mut now_ms,
            None,
        );
        run_ticks(
            &mut app,
            &idle,
            108,
            Some(&dir_insert),
            &mut fc,
            &mut ti,
            &renderer,
            &mut text,
            &mut art_cache,
            &mut sfx,
            &metrics,
            &mut now_ms,
            None,
        );

        // 2. Direct Shelf Controls (Hold A Reorder -> Settle -> Hold Y Remove -> Neighbor Glide -> Hold B Shutter)
        fc = 0;
        ti = 0;
        app.collection = collection.clone();
        snap_focus(&mut app, 1);
        prewarm_all(
            &mut app,
            &renderer,
            &mut text,
            &mut art_cache,
            &metrics,
            &mut sfx,
            &mut now_ms,
        );
        run_ticks(
            &mut app,
            &idle,
            24,
            Some(&dir_shelf),
            &mut fc,
            &mut ti,
            &renderer,
            &mut text,
            &mut art_cache,
            &mut sfx,
            &metrics,
            &mut now_ms,
            None,
        );
        run_ticks(
            &mut app,
            &tap_a,
            1,
            Some(&dir_shelf),
            &mut fc,
            &mut ti,
            &renderer,
            &mut text,
            &mut art_cache,
            &mut sfx,
            &metrics,
            &mut now_ms,
            None,
        );
        run_ticks(
            &mut app,
            &hold_a,
            42,
            Some(&dir_shelf),
            &mut fc,
            &mut ti,
            &renderer,
            &mut text,
            &mut art_cache,
            &mut sfx,
            &metrics,
            &mut now_ms,
            None,
        );
        run_ticks(
            &mut app,
            &tap_right,
            1,
            Some(&dir_shelf),
            &mut fc,
            &mut ti,
            &renderer,
            &mut text,
            &mut art_cache,
            &mut sfx,
            &metrics,
            &mut now_ms,
            None,
        );
        run_ticks(
            &mut app,
            &idle,
            28,
            Some(&dir_shelf),
            &mut fc,
            &mut ti,
            &renderer,
            &mut text,
            &mut art_cache,
            &mut sfx,
            &metrics,
            &mut now_ms,
            None,
        );
        run_ticks(
            &mut app,
            &tap_a,
            1,
            Some(&dir_shelf),
            &mut fc,
            &mut ti,
            &renderer,
            &mut text,
            &mut art_cache,
            &mut sfx,
            &metrics,
            &mut now_ms,
            None,
        );
        run_ticks(
            &mut app,
            &idle,
            42,
            Some(&dir_shelf),
            &mut fc,
            &mut ti,
            &renderer,
            &mut text,
            &mut art_cache,
            &mut sfx,
            &metrics,
            &mut now_ms,
            None,
        );

        // Hold Y Remove from that exact settled state
        run_ticks(
            &mut app,
            &tap_y,
            1,
            Some(&dir_shelf),
            &mut fc,
            &mut ti,
            &renderer,
            &mut text,
            &mut art_cache,
            &mut sfx,
            &metrics,
            &mut now_ms,
            None,
        );
        run_ticks(
            &mut app,
            &hold_y,
            50,
            Some(&dir_shelf),
            &mut fc,
            &mut ti,
            &renderer,
            &mut text,
            &mut art_cache,
            &mut sfx,
            &metrics,
            &mut now_ms,
            None,
        );
        run_ticks(
            &mut app,
            &idle,
            64,
            Some(&dir_shelf),
            &mut fc,
            &mut ti,
            &renderer,
            &mut text,
            &mut art_cache,
            &mut sfx,
            &metrics,
            &mut now_ms,
            None,
        );

        // Hold B Closing Shutter from that exact settled state (up to ~97% closure just before exit)
        run_ticks(
            &mut app,
            &tap_b,
            1,
            Some(&dir_shelf),
            &mut fc,
            &mut ti,
            &renderer,
            &mut text,
            &mut art_cache,
            &mut sfx,
            &metrics,
            &mut now_ms,
            None,
        );
        run_ticks(
            &mut app,
            &hold_b,
            43,
            Some(&dir_shelf),
            &mut fc,
            &mut ti,
            &renderer,
            &mut text,
            &mut art_cache,
            &mut sfx,
            &metrics,
            &mut now_ms,
            None,
        );

        // 3. Hardware Controls (Volume -> Brightness -> Color Temp)
        fc = 0;
        ti = 0;
        app.collection = collection.clone();
        snap_focus(&mut app, 0);
        prewarm_all(
            &mut app,
            &renderer,
            &mut text,
            &mut art_cache,
            &metrics,
            &mut sfx,
            &mut now_ms,
        );
        let mut snap = HardwareSettingsSnapshot {
            brightness: 2,
            colortemp: 6,
            volume: 5,
            muted: false,
            headphones: false,
            audio_output: AudioOutput::None,
        };
        app.osd.resync_snapshot(snap);
        run_ticks(
            &mut app,
            &idle,
            12,
            Some(&dir_hw),
            &mut fc,
            &mut ti,
            &renderer,
            &mut text,
            &mut art_cache,
            &mut sfx,
            &metrics,
            &mut now_ms,
            Some(snap),
        );
        for v in 6..=17 {
            snap.volume = v;
            run_ticks(
                &mut app,
                &idle,
                4,
                Some(&dir_hw),
                &mut fc,
                &mut ti,
                &renderer,
                &mut text,
                &mut art_cache,
                &mut sfx,
                &metrics,
                &mut now_ms,
                Some(snap),
            );
        }
        run_ticks(
            &mut app,
            &idle,
            18,
            Some(&dir_hw),
            &mut fc,
            &mut ti,
            &renderer,
            &mut text,
            &mut art_cache,
            &mut sfx,
            &metrics,
            &mut now_ms,
            Some(snap),
        );
        for b in 3..=10 {
            snap.brightness = b;
            run_ticks(
                &mut app,
                &idle,
                6,
                Some(&dir_hw),
                &mut fc,
                &mut ti,
                &renderer,
                &mut text,
                &mut art_cache,
                &mut sfx,
                &metrics,
                &mut now_ms,
                Some(snap),
            );
        }
        run_ticks(
            &mut app,
            &idle,
            18,
            Some(&dir_hw),
            &mut fc,
            &mut ti,
            &renderer,
            &mut text,
            &mut art_cache,
            &mut sfx,
            &metrics,
            &mut now_ms,
            Some(snap),
        );
        for ct in (8..=38).step_by(3) {
            snap.colortemp = ct;
            run_ticks(
                &mut app,
                &idle,
                5,
                Some(&dir_hw),
                &mut fc,
                &mut ti,
                &renderer,
                &mut text,
                &mut art_cache,
                &mut sfx,
                &metrics,
                &mut now_ms,
                Some(snap),
            );
        }
        run_ticks(
            &mut app,
            &idle,
            24,
            Some(&dir_hw),
            &mut fc,
            &mut ti,
            &renderer,
            &mut text,
            &mut art_cache,
            &mut sfx,
            &metrics,
            &mut now_ms,
            Some(snap),
        );

        // 4. Label Printer Workbench Screenshot (Real 720x480 framebuffer)
        app.osd.resync_snapshot(snap);
        let gba_game = app.collection.games[0].clone();
        let spec = resolve_system(&gba_game).expect("GBA spec");
        let boxart_img = image::open(gba_game.boxart_path.as_ref().expect("gba preview art"))
            .expect("open gba art")
            .to_rgba8();
        let opt = ArtOption {
            kind: ArtOptionKind::BoxArt,
            label: "Box Art".to_string(),
            region: "US".to_string(),
            url: String::new(),
        };
        let pkey = preview_key_for(
            "preview_gba",
            0,
            false,
            Some(&opt),
            0,
            MediaShape::GameBoyAdvance,
        );
        let mut images = HashMap::new();
        images.insert(pkey, boxart_img);
        let gba_base_shape = MediaStyle::for_game(&gba_game).shape.base_family();
        let gba_region = gba_game.effective_region();
        app.overlay = OverlayMode::LabelPrinter(Box::new(LabelPrinterState {
            game: gba_game,
            spec,
            worker: PrinterWorker::new(),
            phase: PrinterPhase::Preview(Box::new(LabelPrinterPreviewData {
                game_match: GameMatch {
                    id: "preview_gba".to_string(),
                    title: "Metroid Fusion".to_string(),
                    region: "US".to_string(),
                    year: "2002".to_string(),
                    cover_options: vec![opt],
                    disc_options: Vec::new(),
                },
                active_tab: PrinterTab::Cover,
                cover_idx: 0,
                disc_idx: 0,
                cover_preset: 0,
                disc_preset: 0,
                images,
                pending: HashSet::new(),
            })),
            bench_phase: PrinterBenchPhase::Active,
            feed_bounce_elapsed: PRINTER_FEED_PRINT_SECS,
            cover_printed: false,
            disc_printed: false,
            slot_empty: false,
            flying_art: None,
            pending_commit: None,
            base_shape: gba_base_shape,
            preview_region: gba_region,
            manual_region_set: false,
        }));
        now_ms += 16;
        art_cache.begin_frame();
        art_cache.pump_uploads(&renderer, now_ms);
        render_frame(&app, &renderer, &mut text, &mut art_cache, &metrics, now_ms);
        let (pw, ph, prgba) = renderer.read_pixels_rgba().expect("read printer pixels");
        renderer.present();
        save_rgba_png(Path::new("docs/images/label_printer.png"), pw, ph, prgba);
    }
}
