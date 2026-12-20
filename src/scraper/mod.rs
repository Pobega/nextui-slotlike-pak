pub mod cache;
pub mod client;
pub mod hasher;
pub mod logo_label;
pub mod systems;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;

use image::RgbaImage;

use crate::config::NextUiPaths;
use crate::library::{resolve_launch_rom_path, GameEntry};
use crate::media_style::{GameRegion, MediaShape};
use crate::scraper::cache::{
    encode_cached_artwork, meta_hash_key, meta_search_key, ScraperCache, META_TTL_SECS,
    SEARCH_TTL_SECS,
};
use crate::scraper::client::{
    clean_rom_title, ensure_config_template, load_regions_preference_for_game, ArtOptionKind,
    CachedGameRecord, GameMatch, ScrapeError, ScraperCredentials, ScreenScraperClient,
};
use crate::scraper::hasher::{hash_rom_cached, lookup_cached_hashes};
use crate::scraper::logo_label::synthesize_logo_label;
use crate::scraper::systems::{ScrapeKind, SystemSpec};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PreviewKey {
    pub game_id: String,
    pub option_idx: usize,
    pub tab_is_disc: bool,
    pub preset_idx: usize,
    pub shape: Option<MediaShape>,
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
        preferred_region: Option<GameRegion>,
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
}

impl Default for PrinterWorker {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for PrinterWorker {
    fn drop(&mut self) {
        // Detach rather than joining so exiting the Label Printer never stalls the UI
        // thread while an in-flight ScreenScraper HTTP request is still resolving.
        self.cancelled.store(true, Ordering::Relaxed);
        if let Some(tx) = self.cmd_tx.take() {
            let _ = tx.send(PrinterCommand::Shutdown);
        }
    }
}

impl PrinterWorker {
    pub fn new() -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (evt_tx, evt_rx) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);

        let _ = thread::Builder::new()
            .name("slotlike-scraper".to_string())
            .spawn(move || worker_loop(cmd_rx, evt_tx, worker_cancelled));
        Self {
            cmd_tx: Some(cmd_tx),
            evt_rx,
            cancelled,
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

pub fn has_cached_lookup(game: &GameEntry, spec: SystemSpec, paths: &NextUiPaths) -> bool {
    let db_path = paths.scraper_cache_db_path();
    if !db_path.is_file() {
        return false;
    }
    let Some(cache) = ScraperCache::open(&db_path) else {
        return false;
    };

    let target_rom = resolve_launch_rom_path(&game.rom_path);
    if let Some(hashes) = lookup_cached_hashes(&target_rom, &paths.sdcard, &paths.hash_cache_path())
    {
        if let Some(crc) = hashes.crc32.as_deref() {
            let hash_key = meta_hash_key(spec.system_id, crc, hashes.md5.as_deref());
            if cache.has_meta_key(&hash_key, META_TTL_SECS) {
                return true;
            }
        }
    }

    let query = clean_rom_title(&game.raw_name);
    let search_key = meta_search_key(spec.system_id, &query);
    cache.has_meta_key(&search_key, SEARCH_TTL_SECS)
}

fn load_client(paths: &NextUiPaths) -> Result<ScreenScraperClient, ScrapeError> {
    let cfg_path = paths.scraper_config_path();
    let _ = ensure_config_template(&cfg_path);
    let creds = ScraperCredentials::load(&cfg_path)?;
    Ok(ScreenScraperClient::new(creds))
}

fn ensure_disk_cache<'a>(
    slot: &'a mut Option<ScraperCache>,
    paths: &NextUiPaths,
) -> Option<&'a mut ScraperCache> {
    if slot.is_none() {
        *slot = ScraperCache::open(&paths.scraper_cache_db_path());
    }
    slot.as_mut()
}

fn worker_loop(
    cmd_rx: Receiver<PrinterCommand>,
    evt_tx: Sender<PrinterEvent>,
    cancelled: Arc<AtomicBool>,
) {
    let mut download_cache: HashMap<String, Vec<u8>> = HashMap::new();
    let mut disk_cache: Option<ScraperCache> = None;

    while let Ok(cmd) = cmd_rx.recv() {
        match cmd {
            PrinterCommand::Shutdown => break,
            PrinterCommand::LookupGame { game, spec, paths } => {
                handle_lookup_game(&game, spec, &paths, &mut disk_cache, &evt_tx, &cancelled);
            }
            PrinterCommand::SearchTitle {
                system_id,
                kind,
                query,
                preferred_region,
                paths,
            } => {
                handle_search_title(
                    system_id,
                    kind,
                    &query,
                    preferred_region,
                    &paths,
                    &mut disk_cache,
                    &evt_tx,
                    &cancelled,
                );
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
                handle_fetch_preview(
                    req,
                    &paths,
                    &mut download_cache,
                    &mut disk_cache,
                    &evt_tx,
                    &cancelled,
                );
            }
        }
        // Release the exclusive redb file lock while idle so another Label Printer
        // session (or offline cache check) can always open the cache immediately.
        disk_cache = None;
    }
}

fn handle_lookup_game(
    game: &GameEntry,
    spec: SystemSpec,
    paths: &NextUiPaths,
    disk_cache: &mut Option<ScraperCache>,
    evt_tx: &Sender<PrinterEvent>,
    cancelled: &AtomicBool,
) {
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

    let regions =
        load_regions_preference_for_game(&paths.scraper_config_path(), game.explicit_region());
    let hash_key = hashes
        .crc32
        .as_deref()
        .map(|crc| meta_hash_key(spec.system_id, crc, hashes.md5.as_deref()));

    if let Some(key) = &hash_key {
        if let Some(cache) = ensure_disk_cache(disk_cache, paths) {
            if let Some(rec) = cache.get_json::<CachedGameRecord>(key, META_TTL_SECS) {
                if !cancelled.load(Ordering::Relaxed) {
                    let _ = evt_tx.send(PrinterEvent::Matched(
                        rec.into_game_match(spec.kind, &regions),
                    ));
                }
                return;
            }
        }
    }

    let query = clean_rom_title(&game.raw_name);
    let search_key = meta_search_key(spec.system_id, &query);
    let mut client_opt: Option<ScreenScraperClient> = None;

    if hashes.crc32.is_some() {
        match load_client(paths) {
            Ok(client) => {
                let _ = evt_tx.send(PrinterEvent::Status(
                    "Searching ScreenScraper...".to_string(),
                ));
                *disk_cache = None;
                let lookup_res =
                    client.lookup_record_by_hash_for_regions(spec.system_id, &hashes, &regions);
                if cancelled.load(Ordering::Relaxed) {
                    return;
                }
                match lookup_res {
                    Ok(Some(rec)) => {
                        if let Some(key) = &hash_key {
                            if let Some(cache) = ensure_disk_cache(disk_cache, paths) {
                                cache.put_json(key, &rec);
                            }
                        }
                        let _ = evt_tx.send(PrinterEvent::Matched(
                            rec.into_game_match(spec.kind, &regions),
                        ));
                        return;
                    }
                    Ok(None) => {
                        client_opt = Some(client);
                    }
                    Err(e) => {
                        if let Some(cache) = ensure_disk_cache(disk_cache, paths) {
                            if let Some(recs) = cache
                                .get_json::<Vec<CachedGameRecord>>(&search_key, SEARCH_TTL_SECS)
                            {
                                let matches: Vec<GameMatch> = recs
                                    .into_iter()
                                    .map(|r| r.into_game_match(spec.kind, &regions))
                                    .collect();
                                if !cancelled.load(Ordering::Relaxed) {
                                    let _ = evt_tx.send(PrinterEvent::Candidates(matches));
                                }
                                return;
                            }
                        }
                        if !cancelled.load(Ordering::Relaxed) {
                            let _ = evt_tx.send(PrinterEvent::Error(e));
                        }
                        return;
                    }
                }
            }
            Err(e) => {
                if let Some(cache) = ensure_disk_cache(disk_cache, paths) {
                    if let Some(recs) =
                        cache.get_json::<Vec<CachedGameRecord>>(&search_key, SEARCH_TTL_SECS)
                    {
                        let matches: Vec<GameMatch> = recs
                            .into_iter()
                            .map(|r| r.into_game_match(spec.kind, &regions))
                            .collect();
                        if !cancelled.load(Ordering::Relaxed) {
                            let _ = evt_tx.send(PrinterEvent::Candidates(matches));
                        }
                        return;
                    }
                }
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

    if let Some(cache) = ensure_disk_cache(disk_cache, paths) {
        if let Some(recs) = cache.get_json::<Vec<CachedGameRecord>>(&search_key, SEARCH_TTL_SECS) {
            let matches: Vec<GameMatch> = recs
                .into_iter()
                .map(|r| r.into_game_match(spec.kind, &regions))
                .collect();
            if !cancelled.load(Ordering::Relaxed) {
                let _ = evt_tx.send(PrinterEvent::Candidates(matches));
            }
            return;
        }
    }

    let client = match client_opt {
        Some(c) => c,
        None => match load_client(paths) {
            Ok(c) => c,
            Err(e) => {
                let _ = evt_tx.send(PrinterEvent::Error(e));
                return;
            }
        },
    };

    if cancelled.load(Ordering::Relaxed) {
        return;
    }
    let _ = evt_tx.send(PrinterEvent::Status(
        "Searching ScreenScraper...".to_string(),
    ));
    *disk_cache = None;
    let search_res =
        client.search_records_by_title_for_regions(spec.system_id, spec.kind, &query, &regions);
    if cancelled.load(Ordering::Relaxed) {
        return;
    }
    match search_res {
        Ok(recs) => {
            if !recs.is_empty() {
                if let Some(cache) = ensure_disk_cache(disk_cache, paths) {
                    cache.put_json(&search_key, &recs);
                }
            }
            let matches: Vec<GameMatch> = recs
                .into_iter()
                .map(|r| r.into_game_match(spec.kind, &regions))
                .collect();
            let _ = evt_tx.send(PrinterEvent::Candidates(matches));
        }
        Err(e) => {
            let _ = evt_tx.send(PrinterEvent::Error(e));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_search_title(
    system_id: u32,
    kind: ScrapeKind,
    query: &str,
    preferred_region: Option<GameRegion>,
    paths: &NextUiPaths,
    disk_cache: &mut Option<ScraperCache>,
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
    let regions = load_regions_preference_for_game(&paths.scraper_config_path(), preferred_region);
    *disk_cache = None;
    let search_res = client.search_records_by_title_for_regions(system_id, kind, query, &regions);
    if cancelled.load(Ordering::Relaxed) {
        return;
    }
    match search_res {
        Ok(recs) => {
            if !recs.is_empty() {
                if let Some(cache) = ensure_disk_cache(disk_cache, paths) {
                    let search_key = meta_search_key(system_id, &clean_rom_title(query));
                    cache.put_json(&search_key, &recs);
                }
            }
            let matches: Vec<GameMatch> = recs
                .into_iter()
                .map(|r| r.into_game_match(kind, &regions))
                .collect();
            let _ = evt_tx.send(PrinterEvent::Candidates(matches));
        }
        Err(e) => {
            let _ = evt_tx.send(PrinterEvent::Error(e));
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
    disk_cache: &mut Option<ScraperCache>,
    evt_tx: &Sender<PrinterEvent>,
    cancelled: &AtomicBool,
) {
    if cancelled.load(Ordering::Relaxed) {
        return;
    }

    let decoded = if let Some(cached) = download_cache.get(&req.url) {
        match image::load_from_memory(cached) {
            Ok(img) => img.to_rgba8(),
            Err(e) => {
                let _ = evt_tx.send(PrinterEvent::Error(ScrapeError::Network(format!(
                    "invalid cached artwork: {e}"
                ))));
                return;
            }
        }
    } else if let Some(disk_bytes) =
        ensure_disk_cache(disk_cache, paths).and_then(|c| c.get_art(&req.url))
    {
        download_cache.insert(req.url.clone(), disk_bytes.clone());
        match image::load_from_memory(&disk_bytes) {
            Ok(img) => img.to_rgba8(),
            Err(e) => {
                let _ = evt_tx.send(PrinterEvent::Error(ScrapeError::Network(format!(
                    "invalid disk cached artwork: {e}"
                ))));
                return;
            }
        }
    } else {
        let client = match load_client(paths) {
            Ok(c) => c,
            Err(e) => {
                let _ = evt_tx.send(PrinterEvent::Error(e));
                return;
            }
        };
        let _ = evt_tx.send(PrinterEvent::Status("Downloading artwork...".to_string()));
        *disk_cache = None;
        let download_res = client.download_image(&req.url);
        if cancelled.load(Ordering::Relaxed) {
            return;
        }
        let raw_bytes = match download_res {
            Ok(bytes) => bytes,
            Err(e) => {
                let _ = evt_tx.send(PrinterEvent::Error(e));
                return;
            }
        };
        let decoded = match image::load_from_memory(&raw_bytes) {
            Ok(img) => img.to_rgba8(),
            Err(e) => {
                let _ = evt_tx.send(PrinterEvent::Error(ScrapeError::Network(format!(
                    "invalid artwork image: {e}"
                ))));
                return;
            }
        };
        if let Ok(compact) = encode_cached_artwork(&decoded) {
            if let Some(cache) = ensure_disk_cache(disk_cache, paths) {
                cache.put_art(&req.url, &compact);
            }
            download_cache.insert(req.url.clone(), compact);
        } else {
            download_cache.insert(req.url.clone(), raw_bytes);
        }
        decoded
    };

    if cancelled.load(Ordering::Relaxed) {
        return;
    }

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
