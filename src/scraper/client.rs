use std::collections::HashSet;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::thread;
use std::time::Duration;

use image::imageops::{resize, FilterType};
use image::{ImageFormat, RgbaImage};
use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::cart_renderer::trim_transparent_rgba;
use crate::media_style::GameRegion;
use crate::scraper::hasher::RomHashes;
use crate::scraper::systems::ScrapeKind;

include!(concat!(env!("OUT_DIR"), "/ss_creds.rs"));

const RFC3986_UNRESERVED: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

const SS_BASE_URL: &str = "https://api.screenscraper.fr/api2";
const SOFT_NAME: &str = "slotlike";
const HTTP_TIMEOUT_SECS: u64 = 20;
const BACKOFF_DELAYS_MS: [u64; 3] = [600, 1400, 3000];
pub(crate) const MAX_PRINTED_DIM: u32 = 500;
const DEFAULT_REGIONS: [&str; 4] = ["us", "wor", "eu", "jp"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScrapeError {
    MissingCredentials,
    AuthRejected,
    ClockSkew,
    RateLimited,
    Offline,
    Network(String),
}

impl fmt::Display for ScrapeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingCredentials => write!(f, "ScreenScraper credentials not configured"),
            Self::AuthRejected => write!(f, "ScreenScraper rejected credentials"),
            Self::ClockSkew => write!(f, "Device clock error prevented HTTPS connection"),
            Self::RateLimited => write!(f, "ScreenScraper rate limit reached; try again later"),
            Self::Offline => write!(f, "No internet connection"),
            Self::Network(msg) => write!(f, "Network error: {msg}"),
        }
    }
}

impl std::error::Error for ScrapeError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScraperCredentials {
    pub dev_id: String,
    pub dev_password: String,
    pub soft_name: String,
    pub ssid: String,
    pub sspassword: String,
    pub regions: Vec<String>,
}

fn parse_regions_csv(val: &str) -> Option<Vec<String>> {
    let parsed: Vec<String> = val
        .split(',')
        .map(|r| r.trim().to_ascii_lowercase())
        .filter(|r| !r.is_empty())
        .collect();
    (!parsed.is_empty()).then_some(parsed)
}

pub fn load_regions_preference(config_path: &Path) -> Vec<String> {
    let mut regions: Vec<String> = DEFAULT_REGIONS.iter().map(|s| (*s).to_string()).collect();
    if let Ok(raw) = fs::read_to_string(config_path) {
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let Some((key, val)) = trimmed.split_once('=') else {
                continue;
            };
            if key.trim().eq_ignore_ascii_case("regions") {
                if let Some(parsed) = parse_regions_csv(val.trim()) {
                    regions = parsed;
                }
            }
        }
    }
    regions
}

pub fn merge_preferred_regions(
    base: Vec<String>,
    preferred_region: Option<GameRegion>,
) -> Vec<String> {
    let Some(region) = preferred_region else {
        return base;
    };
    let code = region.code().to_string();
    let mut out = Vec::with_capacity(base.len() + 1);
    out.push(code.clone());
    for r in base {
        if !r.eq_ignore_ascii_case(&code) {
            out.push(r);
        }
    }
    out
}

pub fn load_regions_preference_for_game(
    config_path: &Path,
    preferred_region: Option<GameRegion>,
) -> Vec<String> {
    merge_preferred_regions(load_regions_preference(config_path), preferred_region)
}

impl ScraperCredentials {
    pub fn load(config_path: &Path) -> Result<Self, ScrapeError> {
        let (mut dev_id, mut dev_password) = baked_dev_credentials().unwrap_or_default();
        let mut ssid = String::new();
        let mut sspassword = String::new();
        let mut regions: Vec<String> = DEFAULT_REGIONS.iter().map(|s| (*s).to_string()).collect();

        if let Ok(raw) = fs::read_to_string(config_path) {
            if let Ok(parsed) = crate::config::parse_ini_str(&raw) {
                for (_, section) in parsed.iter() {
                    for (raw_key, raw_val) in section.iter() {
                        let k = raw_key.trim().to_ascii_lowercase();
                        let v = raw_val.trim();
                        match k.as_str() {
                            "devid" | "dev_id" if !v.is_empty() => dev_id = v.to_string(),
                            "devpassword" | "dev_password" if !v.is_empty() => {
                                dev_password = v.to_string();
                            }
                            "ssid" => ssid = v.to_string(),
                            "sspassword" => sspassword = v.to_string(),
                            "regions" => {
                                if let Some(parsed_regions) = parse_regions_csv(v) {
                                    regions = parsed_regions;
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        if dev_id.trim().is_empty() || dev_password.trim().is_empty() {
            return Err(ScrapeError::MissingCredentials);
        }

        Ok(Self {
            dev_id,
            dev_password,
            soft_name: SOFT_NAME.to_string(),
            ssid,
            sspassword,
            regions,
        })
    }
}

pub fn ensure_config_template(path: &Path) -> io::Result<()> {
    if path.exists() {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let template = "\
# Optional personal ScreenScraper account (raises daily quota & avoids guest queue limits)\n\
# ssid=\n\
# sspassword=\n\
\n\
# Region preference order (comma-separated)\n\
regions=us,wor,eu,jp\n\
\n\
# Optional developer key override (only needed for custom local builds without baked keys)\n\
# devid=\n\
# devpassword=\n";
    fs::write(path, template)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArtOptionKind {
    Sticker,
    BoxArt,
    LogoLabel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtOption {
    pub kind: ArtOptionKind,
    pub label: String,
    pub region: String,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameMatch {
    pub id: String,
    pub title: String,
    pub region: String,
    pub year: String,
    pub cover_options: Vec<ArtOption>,
    pub disc_options: Vec<ArtOption>,
}

pub fn clean_rom_title(raw: &str) -> String {
    let base = Path::new(raw)
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|_| raw.contains('.'))
        .unwrap_or(raw);

    let mut stripped = String::with_capacity(base.len());
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    for ch in base.chars() {
        match ch {
            '(' => paren_depth += 1,
            ')' => paren_depth = paren_depth.saturating_sub(1),
            '[' => bracket_depth += 1,
            ']' => bracket_depth = bracket_depth.saturating_sub(1),
            _ if paren_depth == 0 && bracket_depth == 0 => {
                stripped.push(if ch == '_' { ' ' } else { ch });
            }
            _ => {}
        }
    }

    let collapsed = stripped
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_matches(|c: char| c == '-' || c.is_whitespace())
        .to_string();

    if collapsed.is_empty() {
        base.replace('_', " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        collapsed
    }
}

fn value_as_string(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn region_rank(region: &str, preferred: &[String]) -> usize {
    if region.is_empty() {
        return preferred.len();
    }
    preferred
        .iter()
        .position(|r| r.eq_ignore_ascii_case(region))
        .unwrap_or(preferred.len())
}

fn pick_regional_text(entries: Option<&Value>, preferred: &[String]) -> (String, String) {
    let Some(list) = entries.and_then(Value::as_array) else {
        return (String::new(), String::new());
    };
    let mut best: Option<(usize, String, String)> = None;
    for item in list {
        let Some(text) = item.get("text").and_then(Value::as_str) else {
            continue;
        };
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        let region = item
            .get("region")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let rank = if region == "ss" || region == "en" {
            preferred.len()
        } else {
            region_rank(&region, preferred)
        };
        match &best {
            Some((best_rank, _, _)) if rank >= *best_rank => {}
            _ => best = Some((rank, text.to_string(), region)),
        }
    }
    best.map_or((String::new(), String::new()), |(_, text, region)| {
        (text, region)
    })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CachedMedia {
    pub media_type: String,
    pub region: String,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CachedGameRecord {
    pub id: String,
    pub title: String,
    pub region: String,
    pub year: String,
    pub medias: Vec<CachedMedia>,
}

impl CachedGameRecord {
    pub fn into_game_match(&self, kind: ScrapeKind, regions: &[String]) -> GameMatch {
        GameMatch {
            id: self.id.clone(),
            title: self.title.clone(),
            region: self.region.clone(),
            year: self.year.clone(),
            cover_options: build_cover_options(&self.medias, kind, regions),
            disc_options: build_disc_options(&self.medias, kind, regions),
        }
    }

    pub fn has_art_for(&self, kind: ScrapeKind, regions: &[String]) -> bool {
        let gm = self.into_game_match(kind, regions);
        !gm.cover_options.is_empty() || !gm.disc_options.is_empty()
    }
}

fn extract_medias(jeu: &Value) -> Vec<CachedMedia> {
    let Some(list) = jeu.get("medias").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(list.len());
    for item in list {
        let Some(media_type) = item.get("type").and_then(Value::as_str) else {
            continue;
        };
        let Some(url) = item.get("url").and_then(Value::as_str) else {
            continue;
        };
        let url = url.trim();
        if url.is_empty() {
            continue;
        }
        let region = item
            .get("region")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        out.push(CachedMedia {
            media_type: media_type.trim().to_string(),
            region,
            url: url.to_string(),
        });
    }
    out
}

fn collect_sorted_options(
    medias: &[CachedMedia],
    media_type: &str,
    kind: ArtOptionKind,
    label: &str,
    regions: &[String],
    seen_urls: &mut HashSet<String>,
    out: &mut Vec<ArtOption>,
) {
    let mut matching: Vec<(usize, usize, &CachedMedia)> = medias
        .iter()
        .enumerate()
        .filter(|(_, m)| m.media_type.eq_ignore_ascii_case(media_type))
        .map(|(orig_idx, m)| (region_rank(&m.region, regions), orig_idx, m))
        .collect();
    matching.sort_by_key(|&(rank, orig_idx, _)| (rank, orig_idx));

    for (_, _, m) in matching {
        if !seen_urls.insert(m.url.clone()) {
            continue;
        }
        let region_display = if m.region.is_empty() {
            "WOR".to_string()
        } else {
            m.region.to_ascii_uppercase()
        };
        out.push(ArtOption {
            kind,
            label: label.to_string(),
            region: region_display,
            url: m.url.clone(),
        });
    }
}

fn build_cover_options(
    medias: &[CachedMedia],
    kind: ScrapeKind,
    regions: &[String],
) -> Vec<ArtOption> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    match kind {
        ScrapeKind::Cartridge => {
            collect_sorted_options(
                medias,
                "support-texture",
                ArtOptionKind::Sticker,
                "Sticker",
                regions,
                &mut seen,
                &mut out,
            );
            collect_sorted_options(
                medias,
                "wheel",
                ArtOptionKind::LogoLabel,
                "Logo Label",
                regions,
                &mut seen,
                &mut out,
            );
        }
        ScrapeKind::OpticalDisc | ScrapeKind::FloppyCase => {
            collect_sorted_options(
                medias,
                "box-2D",
                ArtOptionKind::BoxArt,
                "Box Art",
                regions,
                &mut seen,
                &mut out,
            );
            collect_sorted_options(
                medias,
                "wheel",
                ArtOptionKind::LogoLabel,
                "Logo Label",
                regions,
                &mut seen,
                &mut out,
            );
        }
    }
    out
}

fn build_disc_options(
    medias: &[CachedMedia],
    kind: ScrapeKind,
    regions: &[String],
) -> Vec<ArtOption> {
    if kind != ScrapeKind::OpticalDisc {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    collect_sorted_options(
        medias,
        "support-texture",
        ArtOptionKind::Sticker,
        "Disc Art",
        regions,
        &mut seen,
        &mut out,
    );
    collect_sorted_options(
        medias,
        "wheel",
        ArtOptionKind::LogoLabel,
        "Logo Label",
        regions,
        &mut seen,
        &mut out,
    );
    out
}

fn parse_jeu_record(jeu: &Value, regions: &[String]) -> Option<CachedGameRecord> {
    let id = jeu.get("id").and_then(value_as_string)?;
    let (title, title_region) = pick_regional_text(jeu.get("noms"), regions);
    if title.is_empty() {
        return None;
    }
    let (raw_date, _) = pick_regional_text(jeu.get("dates"), regions);
    let year = raw_date
        .trim()
        .get(..4)
        .filter(|y| y.chars().all(|c| c.is_ascii_digit()))
        .unwrap_or("")
        .to_string();

    Some(CachedGameRecord {
        id,
        title,
        region: if title_region.is_empty() {
            "WOR".to_string()
        } else {
            title_region.to_ascii_uppercase()
        },
        year,
        medias: extract_medias(jeu),
    })
}

pub fn parse_game_info_record(json: &str, regions: &[String]) -> Option<CachedGameRecord> {
    let root: Value = serde_json::from_str(json).ok()?;
    let jeu = root.get("response")?.get("jeu")?;
    parse_jeu_record(jeu, regions)
}

pub fn parse_game_info_json(json: &str, kind: ScrapeKind, regions: &[String]) -> Option<GameMatch> {
    parse_game_info_record(json, regions).map(|rec| rec.into_game_match(kind, regions))
}

fn title_similarity_score(query: &str, candidate: &str) -> u32 {
    let q_clean = clean_rom_title(query).to_ascii_lowercase();
    let c_clean = clean_rom_title(candidate).to_ascii_lowercase();
    if q_clean.is_empty() || c_clean.is_empty() {
        return 0;
    }
    if q_clean == c_clean {
        return 10_000;
    }

    let mut score = (strsim::jaro_winkler(&q_clean, &c_clean) * 1000.0).round() as u32;
    if c_clean.starts_with(&q_clean) || q_clean.starts_with(&c_clean) {
        score += 500;
    } else if c_clean.contains(&q_clean) || q_clean.contains(&c_clean) {
        score += 250;
    }
    score
}

pub fn parse_search_records(
    json: &str,
    query: &str,
    kind: ScrapeKind,
    regions: &[String],
) -> Vec<CachedGameRecord> {
    let Ok(root) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let Some(jeux) = root
        .get("response")
        .and_then(|r| r.get("jeux"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };

    let mut ranked: Vec<(bool, u32, usize, CachedGameRecord)> = jeux
        .iter()
        .enumerate()
        .filter_map(|(idx, jeu)| {
            let rec = parse_jeu_record(jeu, regions)?;
            let has_art = rec.has_art_for(kind, regions);
            let sim = title_similarity_score(query, &rec.title);
            Some((has_art, sim, idx, rec))
        })
        .collect();

    ranked.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.cmp(&a.1))
            .then(a.2.cmp(&b.2))
    });
    ranked.into_iter().map(|(_, _, _, rec)| rec).collect()
}

pub fn parse_search_results_json(
    json: &str,
    query: &str,
    kind: ScrapeKind,
    regions: &[String],
) -> Vec<GameMatch> {
    parse_search_records(json, query, kind, regions)
        .into_iter()
        .map(|rec| rec.into_game_match(kind, regions))
        .collect()
}

fn url_encode(raw: &str) -> String {
    utf8_percent_encode(raw, RFC3986_UNRESERVED).to_string()
}

pub struct ScreenScraperClient {
    agent: ureq::Agent,
    creds: ScraperCredentials,
}

impl ScreenScraperClient {
    pub fn new(creds: ScraperCredentials) -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(HTTP_TIMEOUT_SECS)))
            .build();
        Self {
            agent: ureq::Agent::new_with_config(config),
            creds,
        }
    }

    pub fn creds(&self) -> &ScraperCredentials {
        &self.creds
    }

    fn base_query_params(&self) -> String {
        let mut q = format!(
            "devid={}&devpassword={}&softname={}&output=json",
            url_encode(&self.creds.dev_id),
            url_encode(&self.creds.dev_password),
            url_encode(&self.creds.soft_name),
        );
        if !self.creds.ssid.is_empty() {
            q.push_str(&format!("&ssid={}", url_encode(&self.creds.ssid)));
        }
        if !self.creds.sspassword.is_empty() {
            q.push_str(&format!(
                "&sspassword={}",
                url_encode(&self.creds.sspassword)
            ));
        }
        q
    }

    fn get_bytes_with_retry(
        &self,
        url: &str,
        allow_not_found: bool,
    ) -> Result<Option<Vec<u8>>, ScrapeError> {
        let total_attempts = BACKOFF_DELAYS_MS.len() + 1;
        for attempt in 0..total_attempts {
            match self.agent.get(url).call() {
                Ok(resp) => {
                    let bytes = resp
                        .into_body()
                        .read_to_vec()
                        .map_err(|e| ScrapeError::Network(e.to_string()))?;
                    return Ok(Some(bytes));
                }
                Err(ureq::Error::StatusCode(404)) if allow_not_found => return Ok(None),
                Err(ureq::Error::StatusCode(401 | 403)) => return Err(ScrapeError::AuthRejected),
                Err(ureq::Error::StatusCode(429 | 430 | 431 | 503)) => {
                    if let Some(&delay_ms) = BACKOFF_DELAYS_MS.get(attempt) {
                        thread::sleep(Duration::from_millis(delay_ms));
                        continue;
                    }
                    return Err(ScrapeError::RateLimited);
                }
                Err(ureq::Error::StatusCode(code)) => {
                    return Err(ScrapeError::Network(format!("HTTP {code}")));
                }
                Err(err) => {
                    let msg = err.to_string();
                    let lower = msg.to_ascii_lowercase();
                    if lower.contains("not yet valid")
                        || lower.contains("expired")
                        || lower.contains("certificate")
                    {
                        return Err(ScrapeError::ClockSkew);
                    }
                    if lower.contains("dns")
                        || lower.contains("network is unreachable")
                        || lower.contains("failed to lookup")
                        || lower.contains("connection refused")
                    {
                        return Err(ScrapeError::Offline);
                    }
                    return Err(ScrapeError::Network(msg));
                }
            }
        }
        Err(ScrapeError::RateLimited)
    }

    pub fn lookup_record_by_hash(
        &self,
        system_id: u32,
        hashes: &RomHashes,
    ) -> Result<Option<CachedGameRecord>, ScrapeError> {
        self.lookup_record_by_hash_for_regions(system_id, hashes, &self.creds.regions)
    }

    pub fn lookup_record_by_hash_for_regions(
        &self,
        system_id: u32,
        hashes: &RomHashes,
        regions: &[String],
    ) -> Result<Option<CachedGameRecord>, ScrapeError> {
        let mut url = format!(
            "{SS_BASE_URL}/jeuInfos.php?{}&systemeid={system_id}&romnom={}&romtaille={}",
            self.base_query_params(),
            url_encode(&hashes.rom_nom),
            hashes.size,
        );
        if let Some(crc) = &hashes.crc32 {
            url.push_str(&format!("&crc={}", url_encode(crc)));
        }
        if let Some(md5) = &hashes.md5 {
            url.push_str(&format!("&md5={}", url_encode(md5)));
        }
        if let Some(sha1) = &hashes.sha1 {
            url.push_str(&format!("&sha1={}", url_encode(sha1)));
        }

        let Some(bytes) = self.get_bytes_with_retry(&url, true)? else {
            return Ok(None);
        };
        let text = String::from_utf8_lossy(&bytes);
        Ok(parse_game_info_record(&text, regions))
    }

    pub fn lookup_by_hash(
        &self,
        system_id: u32,
        kind: ScrapeKind,
        hashes: &RomHashes,
    ) -> Result<Option<GameMatch>, ScrapeError> {
        Ok(self
            .lookup_record_by_hash(system_id, hashes)?
            .map(|rec| rec.into_game_match(kind, &self.creds.regions)))
    }

    pub fn search_records_by_title(
        &self,
        system_id: u32,
        kind: ScrapeKind,
        query: &str,
    ) -> Result<Vec<CachedGameRecord>, ScrapeError> {
        self.search_records_by_title_for_regions(system_id, kind, query, &self.creds.regions)
    }

    pub fn search_records_by_title_for_regions(
        &self,
        system_id: u32,
        kind: ScrapeKind,
        query: &str,
        regions: &[String],
    ) -> Result<Vec<CachedGameRecord>, ScrapeError> {
        let url = format!(
            "{SS_BASE_URL}/jeuRecherche.php?{}&systemeid={system_id}&recherche={}",
            self.base_query_params(),
            url_encode(query),
        );
        let Some(bytes) = self.get_bytes_with_retry(&url, true)? else {
            return Ok(Vec::new());
        };
        let text = String::from_utf8_lossy(&bytes);
        Ok(parse_search_records(&text, query, kind, regions))
    }

    pub fn search_by_title(
        &self,
        system_id: u32,
        kind: ScrapeKind,
        query: &str,
    ) -> Result<Vec<GameMatch>, ScrapeError> {
        Ok(self
            .search_records_by_title(system_id, kind, query)?
            .into_iter()
            .map(|rec| rec.into_game_match(kind, &self.creds.regions))
            .collect())
    }

    pub fn download_image(&self, url: &str) -> Result<Vec<u8>, ScrapeError> {
        self.get_bytes_with_retry(url, false)?
            .ok_or_else(|| ScrapeError::Network("image not found".to_string()))
    }
}

pub fn save_printed_png(img: &RgbaImage, dest: &Path, trim_transparent: bool) -> io::Result<()> {
    let working = if trim_transparent {
        let (raw, tw, th) = trim_transparent_rgba(img.as_raw().clone(), img.width(), img.height());
        RgbaImage::from_raw(tw.max(1), th.max(1), raw).unwrap_or_else(|| img.clone())
    } else {
        img.clone()
    };

    let (w, h) = working.dimensions();
    let max_dim = w.max(h);
    let final_img = if max_dim > MAX_PRINTED_DIM {
        let scale = MAX_PRINTED_DIM as f32 / max_dim as f32;
        let new_w = (w as f32 * scale).round().max(1.0) as u32;
        let new_h = (h as f32 * scale).round().max(1.0) as u32;
        resize(&working, new_w, new_h, FilterType::Lanczos3)
    } else {
        working
    };

    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }

    let part_path = dest.with_extension("png.part");
    {
        let file = File::create(&part_path)?;
        let mut writer = BufWriter::new(&file);
        final_img
            .write_to(&mut writer, ImageFormat::Png)
            .map_err(io::Error::other)?;
        writer.flush()?;
        file.sync_all()?;
    }
    fs::rename(part_path, dest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "slotlike_client_test_{name}_{}_{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn cleans_rom_titles_for_fuzzy_search() {
        assert_eq!(
            clean_rom_title("Pokemon - Emerald Version (USA, Europe) [!].gba"),
            "Pokemon - Emerald Version"
        );
        assert_eq!(
            clean_rom_title("Final_Fantasy_VII_(Disc_1)_[SCUS-94163].chd"),
            "Final Fantasy VII"
        );
        assert_eq!(clean_rom_title("Astal (USA)"), "Astal");
    }

    #[test]
    fn parses_jeu_infos_and_orders_regional_media_correctly() {
        let fixture = r#"{
          "response": {
            "jeu": {
              "id": 9123,
              "noms": [
                {"region": "jp", "text": "Akumajou Dracula"},
                {"region": "us", "text": "Castlevania: Aria of Sorrow"}
              ],
              "dates": [
                {"region": "us", "text": "2003-05-06"}
              ],
              "medias": [
                {"type": "sstitle", "region": "us", "url": "https://cdn/ss.png"},
                {"type": "box-2D", "region": "jp", "url": "https://cdn/box_jp.png"},
                {"type": "box-2D", "region": "us", "url": "https://cdn/box_us.png"},
                {"type": "wheel", "region": "us", "url": "https://cdn/wheel_us.png"},
                {"type": "support-texture", "region": "eu", "url": "https://cdn/stick_eu.png"},
                {"type": "support-texture", "region": "us", "url": "https://cdn/stick_us.png"},
                {"type": "box-3D", "region": "us", "url": "https://cdn/box3d_us.png"}
              ]
            }
          }
        }"#;

        let regions = vec![
            "us".to_string(),
            "wor".to_string(),
            "eu".to_string(),
            "jp".to_string(),
        ];
        let cart = parse_game_info_json(fixture, ScrapeKind::Cartridge, &regions).unwrap();
        assert_eq!(cart.id, "9123");
        assert_eq!(cart.title, "Castlevania: Aria of Sorrow");
        assert_eq!(cart.year, "2003");
        assert!(cart.disc_options.is_empty());
        let cart_urls: Vec<&str> = cart.cover_options.iter().map(|o| o.url.as_str()).collect();
        assert_eq!(
            cart_urls,
            vec![
                "https://cdn/stick_us.png",
                "https://cdn/stick_eu.png",
                "https://cdn/wheel_us.png",
            ]
        );

        let optical = parse_game_info_json(fixture, ScrapeKind::OpticalDisc, &regions).unwrap();
        let cover_urls: Vec<&str> = optical
            .cover_options
            .iter()
            .map(|o| o.url.as_str())
            .collect();
        let disc_urls: Vec<&str> = optical
            .disc_options
            .iter()
            .map(|o| o.url.as_str())
            .collect();
        assert_eq!(
            cover_urls,
            vec![
                "https://cdn/box_us.png",
                "https://cdn/box_jp.png",
                "https://cdn/wheel_us.png",
            ]
        );
        assert_eq!(
            disc_urls,
            vec![
                "https://cdn/stick_us.png",
                "https://cdn/stick_eu.png",
                "https://cdn/wheel_us.png",
            ]
        );

        let floppy = parse_game_info_json(fixture, ScrapeKind::FloppyCase, &regions).unwrap();
        assert!(floppy.disc_options.is_empty());
    }

    #[test]
    fn parses_search_results_and_ranks_best_title_first() {
        let fixture = r#"{
          "response": {
            "jeux": [
              {
                "id": "10",
                "noms": [{"region": "us", "text": "Metroid Zero Mission Demo"}],
                "medias": [{"type": "support-texture", "region": "us", "url": "https://cdn/demo.png"}]
              },
              {
                "id": "20",
                "noms": [{"region": "us", "text": "Metroid: Zero Mission"}],
                "medias": [{"type": "support-texture", "region": "us", "url": "https://cdn/exact.png"}]
              }
            ]
          }
        }"#;

        let regions = vec!["us".to_string()];
        let results = parse_search_results_json(
            fixture,
            "Metroid - Zero Mission",
            ScrapeKind::Cartridge,
            &regions,
        );
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].id, "20");
    }

    #[test]
    fn credentials_load_config_and_create_template() {
        let root = temp_dir("creds");
        let cfg = root.join("screenscraper.cfg");
        ensure_config_template(&cfg).unwrap();
        assert!(cfg.is_file());

        let result = ScraperCredentials::load(&cfg);
        if baked_dev_credentials().is_none() {
            assert_eq!(result, Err(ScrapeError::MissingCredentials));
        }

        fs::write(
            &cfg,
            "# ScreenScraper account\n; ignored comment\ndevid=local_dev\ndevpassword=local_pw\nssid=myuser\nsspassword=my#p'w\\!\nunknown_key=123\nregions=jp,us\n",
        )
        .unwrap();
        let loaded = ScraperCredentials::load(&cfg).unwrap();
        assert_eq!(loaded.dev_id, "local_dev");
        assert_eq!(loaded.dev_password, "local_pw");
        assert_eq!(loaded.ssid, "myuser");
        assert_eq!(loaded.sspassword, "my#p'w\\!");
        assert_eq!(loaded.regions, vec!["jp", "us"]);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn save_printed_png_trims_downscales_and_writes_atomically() {
        let root = temp_dir("png");
        let dest = root.join(".media/Test Game.png");

        let mut img = RgbaImage::new(800, 800);
        for y in 100..700 {
            for x in 100..700 {
                img.put_pixel(x, y, Rgba([220, 40, 60, 255]));
            }
        }

        save_printed_png(&img, &dest, true).unwrap();
        assert!(dest.is_file());
        assert!(!dest.with_extension("png.part").exists());

        let decoded = image::open(&dest).unwrap();
        assert_eq!(decoded.width(), 500);
        assert_eq!(decoded.height(), 500);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn cached_game_record_roundtrips_json_and_reranks_regions() {
        let rec = CachedGameRecord {
            id: "42".to_string(),
            title: "Chrono Trigger".to_string(),
            region: "US".to_string(),
            year: "1995".to_string(),
            medias: vec![
                CachedMedia {
                    media_type: "support-texture".to_string(),
                    region: "jp".to_string(),
                    url: "https://example.test/jp.png".to_string(),
                },
                CachedMedia {
                    media_type: "support-texture".to_string(),
                    region: "us".to_string(),
                    url: "https://example.test/us.png".to_string(),
                },
                CachedMedia {
                    media_type: "wheel".to_string(),
                    region: "eu".to_string(),
                    url: "https://example.test/eu_wheel.png".to_string(),
                },
            ],
        };

        let json = serde_json::to_string(&rec).unwrap();
        let restored: CachedGameRecord = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, rec);

        let jp_first =
            restored.into_game_match(ScrapeKind::Cartridge, &["jp".to_string(), "us".to_string()]);
        assert_eq!(jp_first.cover_options[0].url, "https://example.test/jp.png");
        assert_eq!(jp_first.cover_options[1].url, "https://example.test/us.png");

        let us_first =
            restored.into_game_match(ScrapeKind::Cartridge, &["us".to_string(), "jp".to_string()]);
        assert_eq!(us_first.cover_options[0].url, "https://example.test/us.png");
        assert_eq!(us_first.cover_options[1].url, "https://example.test/jp.png");
    }
}
