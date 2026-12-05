pub mod client;
pub mod hasher;
pub mod logo_label;
pub mod systems;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use image::RgbaImage;

use crate::config::NextUiPaths;
use crate::library::{resolve_launch_rom_path, GameEntry};
use crate::scraper::client::{
    clean_rom_title, ensure_config_template, ArtOptionKind, GameMatch, ScrapeError,
    ScraperCredentials, ScreenScraperClient,
};
use crate::scraper::hasher::hash_rom_cached;
use crate::scraper::logo_label::synthesize_logo_label;
use crate::scraper::systems::{ScrapeKind, SystemSpec};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PreviewKey {
    pub game_id: String,
    pub option_idx: usize,
    pub tab_is_disc: bool,
    pub preset_idx: usize,
}

pub enum PrinterCommand {
    LookupGame {
        game: GameEntry,
        spec: SystemSpec,
        paths: NextUiPaths,
    },
    SearchTitle {
        system_id: u32,
        kind: ScrapeKind,
        query: String,
        paths: NextUiPaths,
    },
    FetchPreview {
        key: PreviewKey,
        url: String,
        title_seed: String,
        kind: ArtOptionKind,
        preset_idx: usize,
        canvas_w: u32,
        canvas_h: u32,
        circular: bool,
        paths: NextUiPaths,
    },
    Shutdown,
}

#[derive(Debug)]
pub enum PrinterEvent {
    Status(String),
    Matched(GameMatch),
    Candidates(Vec<GameMatch>),
    PreviewReady { key: PreviewKey, image: RgbaImage },
    Error(ScrapeError),
}

pub struct PrinterWorker {
    cmd_tx: Option<Sender<PrinterCommand>>,
    evt_rx: Receiver<PrinterEvent>,
    cancelled: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl Default for PrinterWorker {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for PrinterWorker {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
        if let Some(tx) = self.cmd_tx.take() {
            let _ = tx.send(PrinterCommand::Shutdown);
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl PrinterWorker {
    pub fn new() -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (evt_tx, evt_rx) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);

        let handle = thread::spawn(move || worker_loop(cmd_rx, evt_tx, worker_cancelled));

        Self {
            cmd_tx: Some(cmd_tx),
            evt_rx,
            cancelled,
            handle: Some(handle),
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    pub fn send(&self, cmd: PrinterCommand) {
        if !matches!(cmd, PrinterCommand::Shutdown) {
            self.cancelled.store(false, Ordering::Relaxed);
        }
        if let Some(tx) = &self.cmd_tx {
            let _ = tx.send(cmd);
        }
    }

    pub fn try_recv(&self) -> Option<PrinterEvent> {
        self.evt_rx.try_recv().ok()
    }
}

fn load_client(paths: &NextUiPaths) -> Result<ScreenScraperClient, ScrapeError> {
    let cfg_path = paths.scraper_config_path();
    let _ = ensure_config_template(&cfg_path);
    let creds = ScraperCredentials::load(&cfg_path)?;
    Ok(ScreenScraperClient::new(creds))
}

fn worker_loop(
    cmd_rx: Receiver<PrinterCommand>,
    evt_tx: Sender<PrinterEvent>,
    cancelled: Arc<AtomicBool>,
) {
    let mut download_cache: HashMap<String, Vec<u8>> = HashMap::new();

    while let Ok(cmd) = cmd_rx.recv() {
        match cmd {
            PrinterCommand::Shutdown => break,
            PrinterCommand::LookupGame { game, spec, paths } => {
                handle_lookup_game(&game, spec, &paths, &evt_tx, &cancelled);
            }
            PrinterCommand::SearchTitle {
                system_id,
                kind,
                query,
                paths,
            } => {
                handle_search_title(system_id, kind, &query, &paths, &evt_tx, &cancelled);
            }
            PrinterCommand::FetchPreview {
                key,
                url,
                title_seed,
                kind,
                preset_idx,
                canvas_w,
                canvas_h,
                circular,
                paths,
            } => {
                let req = PreviewRequest {
                    key,
                    url,
                    title_seed,
                    kind,
                    preset_idx,
                    canvas_w,
                    canvas_h,
                    circular,
                };
                handle_fetch_preview(req, &paths, &mut download_cache, &evt_tx, &cancelled);
            }
        }
    }
}

fn handle_lookup_game(
    game: &GameEntry,
    spec: SystemSpec,
    paths: &NextUiPaths,
    evt_tx: &Sender<PrinterEvent>,
    cancelled: &AtomicBool,
) {
    let client = match load_client(paths) {
        Ok(c) => c,
        Err(e) => {
            let _ = evt_tx.send(PrinterEvent::Error(e));
            return;
        }
    };

    if cancelled.load(Ordering::Relaxed) {
        return;
    }
    let _ = evt_tx.send(PrinterEvent::Status("Hashing ROM...".to_string()));

    let target_rom = resolve_launch_rom_path(&game.rom_path);
    let cache_path = paths.hash_cache_path();
    let hashes = match hash_rom_cached(&target_rom, &paths.sdcard, &cache_path, spec.archive_as_rom)
    {
        Ok(h) => h,
        Err(e) => {
            let _ = evt_tx.send(PrinterEvent::Error(ScrapeError::Network(e.to_string())));
            return;
        }
    };

    if cancelled.load(Ordering::Relaxed) {
        return;
    }
    let _ = evt_tx.send(PrinterEvent::Status(
        "Searching ScreenScraper...".to_string(),
    ));

    if hashes.crc32.is_some() {
        match client.lookup_by_hash(spec.system_id, spec.kind, &hashes) {
            Ok(Some(matched)) => {
                if !cancelled.load(Ordering::Relaxed) {
                    let _ = evt_tx.send(PrinterEvent::Matched(matched));
                }
                return;
            }
            Ok(None) => {}
            Err(e) => {
                if !cancelled.load(Ordering::Relaxed) {
                    let _ = evt_tx.send(PrinterEvent::Error(e));
                }
                return;
            }
        }
    }

    if cancelled.load(Ordering::Relaxed) {
        return;
    }
    let query = clean_rom_title(&game.raw_name);
    match client.search_by_title(spec.system_id, spec.kind, &query) {
        Ok(candidates) => {
            if !cancelled.load(Ordering::Relaxed) {
                let _ = evt_tx.send(PrinterEvent::Candidates(candidates));
            }
        }
        Err(e) => {
            if !cancelled.load(Ordering::Relaxed) {
                let _ = evt_tx.send(PrinterEvent::Error(e));
            }
        }
    }
}

fn handle_search_title(
    system_id: u32,
    kind: ScrapeKind,
    query: &str,
    paths: &NextUiPaths,
    evt_tx: &Sender<PrinterEvent>,
    cancelled: &AtomicBool,
) {
    let client = match load_client(paths) {
        Ok(c) => c,
        Err(e) => {
            let _ = evt_tx.send(PrinterEvent::Error(e));
            return;
        }
    };
    if cancelled.load(Ordering::Relaxed) {
        return;
    }
    let _ = evt_tx.send(PrinterEvent::Status(
        "Searching ScreenScraper...".to_string(),
    ));
    match client.search_by_title(system_id, kind, query) {
        Ok(candidates) => {
            if !cancelled.load(Ordering::Relaxed) {
                let _ = evt_tx.send(PrinterEvent::Candidates(candidates));
            }
        }
        Err(e) => {
            if !cancelled.load(Ordering::Relaxed) {
                let _ = evt_tx.send(PrinterEvent::Error(e));
            }
        }
    }
}

struct PreviewRequest {
    key: PreviewKey,
    url: String,
    title_seed: String,
    kind: ArtOptionKind,
    preset_idx: usize,
    canvas_w: u32,
    canvas_h: u32,
    circular: bool,
}

fn handle_fetch_preview(
    req: PreviewRequest,
    paths: &NextUiPaths,
    download_cache: &mut HashMap<String, Vec<u8>>,
    evt_tx: &Sender<PrinterEvent>,
    cancelled: &AtomicBool,
) {
    if cancelled.load(Ordering::Relaxed) {
        return;
    }

    let raw_bytes = if let Some(cached) = download_cache.get(&req.url) {
        cached.clone()
    } else {
        let client = match load_client(paths) {
            Ok(c) => c,
            Err(e) => {
                let _ = evt_tx.send(PrinterEvent::Error(e));
                return;
            }
        };
        let _ = evt_tx.send(PrinterEvent::Status("Downloading artwork...".to_string()));
        match client.download_image(&req.url) {
            Ok(bytes) => {
                download_cache.insert(req.url.clone(), bytes.clone());
                bytes
            }
            Err(e) => {
                if !cancelled.load(Ordering::Relaxed) {
                    let _ = evt_tx.send(PrinterEvent::Error(e));
                }
                return;
            }
        }
    };

    if cancelled.load(Ordering::Relaxed) {
        return;
    }

    let decoded = match image::load_from_memory(&raw_bytes) {
        Ok(img) => img.to_rgba8(),
        Err(e) => {
            let _ = evt_tx.send(PrinterEvent::Error(ScrapeError::Network(format!(
                "invalid artwork image: {e}"
            ))));
            return;
        }
    };

    let image = if req.kind == ArtOptionKind::LogoLabel {
        synthesize_logo_label(
            &decoded,
            &req.title_seed,
            req.preset_idx,
            req.canvas_w,
            req.canvas_h,
            req.circular,
        )
    } else {
        decoded
    };

    if !cancelled.load(Ordering::Relaxed) {
        let _ = evt_tx.send(PrinterEvent::PreviewReady {
            key: req.key,
            image,
        });
    }
}
