use std::borrow::Cow;
use std::fs;
use std::io::{self, Cursor};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use image::codecs::jpeg::JpegEncoder;
use image::imageops::{resize, FilterType};
use image::{DynamicImage, ImageFormat, RgbaImage};
use redb::{Builder, Database, ReadableTable, TableDefinition};
use serde::de::DeserializeOwned;
use serde::Serialize;
use sha1::{Digest as _, Sha1};

use crate::scraper::client::MAX_PRINTED_DIM;

pub const DEFAULT_MAX_DB_BYTES: u64 = 32 * 1024 * 1024;
pub const PRUNE_TARGET_BYTES: u64 = 24 * 1024 * 1024;
pub const REDB_PAGE_CACHE_BYTES: usize = 4 * 1024 * 1024;
pub const META_TTL_SECS: u64 = 30 * 24 * 3600;
pub const SEARCH_TTL_SECS: u64 = 7 * 24 * 3600;

const ART_JPEG_QUALITY: u8 = 88;
const META_TABLE: TableDefinition<&str, (u64, &[u8])> = TableDefinition::new("meta_v1");
const ART_TABLE: TableDefinition<&str, (u64, &[u8])> = TableDefinition::new("art_v1");

pub struct ScraperCache {
    db: Database,
    path: PathBuf,
    max_db_bytes: u64,
    prune_target_bytes: u64,
}

impl ScraperCache {
    pub fn open(db_path: &Path) -> Option<Self> {
        Self::open_with_limits(db_path, DEFAULT_MAX_DB_BYTES, PRUNE_TARGET_BYTES)
    }

    pub fn open_with_limits(
        db_path: &Path,
        max_db_bytes: u64,
        prune_target_bytes: u64,
    ) -> Option<Self> {
        if let Some(parent) = db_path.parent() {
            fs::create_dir_all(parent).ok()?;
        }

        let db = match create_redb(db_path) {
            Ok(db) => db,
            Err(redb::DatabaseError::DatabaseAlreadyOpen) => return None,
            Err(_) => {
                let _ = fs::remove_file(db_path);
                create_redb(db_path).ok()?
            }
        };

        Some(Self {
            db,
            path: db_path.to_path_buf(),
            max_db_bytes,
            prune_target_bytes: prune_target_bytes.min(max_db_bytes),
        })
    }

    pub fn get_json<T: DeserializeOwned>(&self, key: &str, max_age_secs: u64) -> Option<T> {
        let now = now_unix_secs();
        let read_txn = self.db.begin_read().ok()?;
        let table = read_txn.open_table(META_TABLE).ok()?;
        let guard = table.get(key).ok()??;
        let (ts, bytes) = guard.value();
        if now.saturating_sub(ts) > max_age_secs {
            return None;
        }
        serde_json::from_slice(bytes).ok()
    }

    pub fn has_meta_key(&self, key: &str, max_age_secs: u64) -> bool {
        let now = now_unix_secs();
        let Ok(read_txn) = self.db.begin_read() else {
            return false;
        };
        let Ok(table) = read_txn.open_table(META_TABLE) else {
            return false;
        };
        let Ok(Some(guard)) = table.get(key) else {
            return false;
        };
        let (ts, _) = guard.value();
        now.saturating_sub(ts) <= max_age_secs
    }

    pub fn put_json<T: Serialize>(&mut self, key: &str, value: &T) {
        self.put_json_at(key, value, now_unix_secs());
    }

    fn put_json_at<T: Serialize>(&mut self, key: &str, value: &T, ts_secs: u64) {
        let Ok(bytes) = serde_json::to_vec(value) else {
            return;
        };
        let Ok(write_txn) = self.db.begin_write() else {
            return;
        };
        {
            let Ok(mut table) = write_txn.open_table(META_TABLE) else {
                return;
            };
            if table.insert(key, (ts_secs, bytes.as_slice())).is_err() {
                return;
            }
        }
        let _ = write_txn.commit();
    }

    pub fn get_art(&self, url: &str) -> Option<Vec<u8>> {
        let key = art_key_for_url(url);
        let read_txn = self.db.begin_read().ok()?;
        let table = read_txn.open_table(ART_TABLE).ok()?;
        let guard = table.get(key.as_str()).ok()??;
        let (_, bytes) = guard.value();
        Some(bytes.to_vec())
    }

    pub fn put_art(&mut self, url: &str, encoded_bytes: &[u8]) {
        self.put_art_at(url, encoded_bytes, now_unix_secs());
    }

    fn put_art_at(&mut self, url: &str, encoded_bytes: &[u8], ts_secs: u64) {
        let key = art_key_for_url(url);
        let Ok(write_txn) = self.db.begin_write() else {
            return;
        };
        {
            let Ok(mut table) = write_txn.open_table(ART_TABLE) else {
                return;
            };
            if table
                .insert(key.as_str(), (ts_secs, encoded_bytes))
                .is_err()
            {
                return;
            }
        }
        if write_txn.commit().is_err() {
            return;
        }

        let file_len = Self::db_size_bytes(&self.path);
        if file_len > self.max_db_bytes {
            self.prune_oldest_art(file_len.saturating_sub(self.prune_target_bytes), &key);
        }
    }

    fn prune_oldest_art(&mut self, bytes_to_free: u64, exclude_key: &str) {
        if bytes_to_free == 0 {
            return;
        }
        let mut rows: Vec<(u64, String, u64)> = {
            let Ok(read_txn) = self.db.begin_read() else {
                return;
            };
            let Ok(table) = read_txn.open_table(ART_TABLE) else {
                return;
            };
            let Ok(iter) = table.iter() else {
                return;
            };
            iter.filter_map(|entry| {
                let (k, v) = entry.ok()?;
                let key_str = k.value();
                if key_str == exclude_key {
                    return None;
                }
                let (ts, payload) = v.value();
                Some((ts, key_str.to_string(), payload.len() as u64))
            })
            .collect()
        };

        rows.sort_by_key(|(ts, _, _)| *ts);

        let mut freed: u64 = 0;
        let mut to_delete = Vec::new();
        for (_, key, payload_len) in rows {
            to_delete.push(key);
            freed += payload_len;
            if freed >= bytes_to_free {
                break;
            }
        }
        if to_delete.is_empty() {
            return;
        }

        if let Ok(write_txn) = self.db.begin_write() {
            {
                let Ok(mut table) = write_txn.open_table(ART_TABLE) else {
                    return;
                };
                for key in &to_delete {
                    let _ = table.remove(key.as_str());
                }
            }
            if write_txn.commit().is_ok() {
                let _ = self.db.compact();
            }
        }
    }

    pub fn db_size_bytes(path: &Path) -> u64 {
        fs::metadata(path).map(|m| m.len()).unwrap_or(0)
    }

    pub fn clear(path: &Path) -> io::Result<()> {
        match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }
}

fn create_redb(db_path: &Path) -> Result<Database, redb::DatabaseError> {
    Builder::new()
        .set_cache_size(REDB_PAGE_CACHE_BYTES)
        .create(db_path)
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn meta_hash_key(system_id: u32, crc32: &str, md5: Option<&str>) -> String {
    format!(
        "hash:{system_id}:{}:{}",
        crc32.trim().to_ascii_lowercase(),
        md5.unwrap_or("").trim().to_ascii_lowercase()
    )
}

pub fn meta_search_key(system_id: u32, clean_query: &str) -> String {
    format!(
        "search:{system_id}:{}",
        clean_query.trim().to_ascii_lowercase()
    )
}

fn art_key_for_url(url: &str) -> String {
    let digest = Sha1::digest(url.as_bytes());
    let mut out = String::with_capacity(digest.len() * 2);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

pub fn encode_cached_artwork(img: &RgbaImage) -> io::Result<Vec<u8>> {
    let (w, h) = (img.width().max(1), img.height().max(1));
    let working: Cow<'_, RgbaImage> = if w > MAX_PRINTED_DIM || h > MAX_PRINTED_DIM {
        let scale = (MAX_PRINTED_DIM as f32 / w as f32).min(MAX_PRINTED_DIM as f32 / h as f32);
        let nw = (w as f32 * scale).round().max(1.0) as u32;
        let nh = (h as f32 * scale).round().max(1.0) as u32;
        Cow::Owned(resize(img, nw, nh, FilterType::Lanczos3))
    } else {
        Cow::Borrowed(img)
    };

    let has_alpha = working
        .as_raw()
        .as_chunks::<4>()
        .0
        .iter()
        .any(|px| px[3] < 255);

    let mut buf = Vec::new();
    if has_alpha {
        DynamicImage::ImageRgba8(working.into_owned())
            .write_to(&mut Cursor::new(&mut buf), ImageFormat::Png)
            .map_err(io::Error::other)?;
    } else {
        let rgb = DynamicImage::ImageRgba8(working.into_owned()).to_rgb8();
        let mut encoder = JpegEncoder::new_with_quality(&mut buf, ART_JPEG_QUALITY);
        encoder.encode_image(&rgb).map_err(io::Error::other)?;
    }
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scraper::client::{CachedGameRecord, CachedMedia};
    use image::Rgba;

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "slotlike_redb_test_{name}_{}_{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn roundtrips_json_and_art_across_reopen_in_single_file() {
        let root = temp_dir("roundtrip");
        let db_path = root.join("slotlike-cache").join("ss_cache.redb");

        let rec = CachedGameRecord {
            id: "101".to_string(),
            title: "Metroid Zero Mission".to_string(),
            region: "US".to_string(),
            year: "2004".to_string(),
            medias: vec![CachedMedia {
                media_type: "support-texture".to_string(),
                region: "us".to_string(),
                url: "https://cdn.example/metroid.png".to_string(),
            }],
        };
        let key = meta_hash_key(12, "deadbeef", Some("0123456789abcdef"));
        let art_url = "https://cdn.example/metroid.png";
        let art_bytes = b"fake-encoded-art-blob".to_vec();

        {
            let mut cache = ScraperCache::open(&db_path).expect("cache opens");
            cache.put_json(&key, &rec);
            cache.put_art(art_url, &art_bytes);
        }

        // Verify exFAT-safe single-file footprint (no -wal/-shm sidecars)
        let entries: Vec<String> = fs::read_dir(db_path.parent().unwrap())
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, vec!["ss_cache.redb".to_string()]);
        assert!(ScraperCache::db_size_bytes(&db_path) > 0);

        let cache = ScraperCache::open(&db_path).expect("reopens cleanly");
        assert!(cache.has_meta_key(&key, META_TTL_SECS));
        assert_eq!(
            cache.get_json::<CachedGameRecord>(&key, META_TTL_SECS),
            Some(rec)
        );
        assert_eq!(cache.get_art(art_url), Some(art_bytes));

        ScraperCache::clear(&db_path).unwrap();
        assert_eq!(ScraperCache::db_size_bytes(&db_path), 0);
        assert!(!db_path.exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn expires_stale_meta_entries_and_recovers_corrupt_db() {
        let root = temp_dir("ttl");
        let db_path = root.join("ss_cache.redb");

        fs::write(&db_path, b"corrupt-not-a-redb-file").unwrap();
        let mut cache = ScraperCache::open(&db_path).expect("recovers corrupt file");

        let now = now_unix_secs();
        let fresh_key = meta_search_key(4, "Super Metroid");
        let stale_key = meta_search_key(4, "Old Query");
        cache.put_json_at(&fresh_key, &"fresh".to_string(), now.saturating_sub(60));
        cache.put_json_at(
            &stale_key,
            &"stale".to_string(),
            now.saturating_sub(SEARCH_TTL_SECS + 120),
        );

        assert!(cache.has_meta_key(&fresh_key, SEARCH_TTL_SECS));
        assert_eq!(
            cache.get_json::<String>(&fresh_key, SEARCH_TTL_SECS),
            Some("fresh".to_string())
        );
        assert!(!cache.has_meta_key(&stale_key, SEARCH_TTL_SECS));
        assert_eq!(cache.get_json::<String>(&stale_key, SEARCH_TTL_SECS), None);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn prunes_oldest_art_and_compacts_when_exceeding_cap() {
        let root = temp_dir("prune");
        let db_path = root.join("ss_cache.redb");

        let base_ts = now_unix_secs().saturating_sub(100);
        let payload = vec![0xABu8; 64 * 1024];
        let mut cache = ScraperCache::open_with_limits(&db_path, 512 * 1024, 256 * 1024)
            .expect("cache opens with small limits");

        for i in 0..24u64 {
            let url = format!("https://cdn.example/art_{i}.png");
            cache.put_art_at(&url, &payload, base_ts + i);
        }

        // Oldest entries must have been pruned while newest entry survived
        assert!(
            cache.get_art("https://cdn.example/art_0.png").is_none(),
            "oldest art entry should be evicted"
        );
        assert!(
            cache.get_art("https://cdn.example/art_23.png").is_some(),
            "newest art entry should remain"
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn encode_cached_artwork_uses_png_for_alpha_and_jpeg_for_opaque() {
        let mut opaque = RgbaImage::from_pixel(800, 600, Rgba([180, 90, 40, 255]));
        opaque.put_pixel(10, 10, Rgba([40, 200, 120, 255]));
        let jpeg_bytes = encode_cached_artwork(&opaque).unwrap();
        assert_eq!(&jpeg_bytes[..2], &[0xFF, 0xD8]);
        let decoded_opaque = image::load_from_memory(&jpeg_bytes).unwrap();
        assert!(decoded_opaque.width() <= MAX_PRINTED_DIM);
        assert!(decoded_opaque.height() <= MAX_PRINTED_DIM);
        assert_eq!(decoded_opaque.width(), 500);
        assert_eq!(decoded_opaque.height(), 375);

        let mut alpha_img = RgbaImage::from_pixel(600, 600, Rgba([20, 40, 220, 255]));
        alpha_img.put_pixel(0, 0, Rgba([0, 0, 0, 0]));
        let png_bytes = encode_cached_artwork(&alpha_img).unwrap();
        assert_eq!(&png_bytes[..4], &[0x89, b'P', b'N', b'G']);
        let decoded_alpha = image::load_from_memory(&png_bytes).unwrap().to_rgba8();
        assert_eq!(decoded_alpha.width(), 500);
        assert_eq!(decoded_alpha.height(), 500);
        assert!(decoded_alpha.get_pixel(0, 0)[3] < 255);
    }

    #[test]
    fn already_open_database_returns_none_without_deleting_cache_file() {
        let root = temp_dir("already_open");
        let db_path = root.join("slotlike-cache").join("ss_cache.redb");
        let mut first = ScraperCache::open(&db_path).expect("first open");
        first.put_art("https://cdn.example/keep.png", b"keep-me");

        assert!(
            ScraperCache::open(&db_path).is_none(),
            "second concurrent open should return None instead of removing the locked db"
        );
        drop(first);

        let reopened = ScraperCache::open(&db_path).expect("reopen after lock release");
        assert_eq!(
            reopened.get_art("https://cdn.example/keep.png").as_deref(),
            Some(b"keep-me".as_slice())
        );

        let _ = fs::remove_dir_all(&root);
    }
}
