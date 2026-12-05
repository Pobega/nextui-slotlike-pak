use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::Path;
use std::time::UNIX_EPOCH;

use crc32fast::Hasher as Crc32Hasher;
use md5::{Digest as _, Md5};
use sha1::Sha1;
use zip::ZipArchive;

const MAX_HASH_FILE_BYTES: u64 = 128 * 1024 * 1024;
const HASH_BUFFER_BYTES: usize = 64 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RomHashes {
    pub rom_nom: String,
    pub size: u64,
    pub crc32: Option<String>,
    pub md5: Option<String>,
    pub sha1: Option<String>,
}

#[derive(Clone, Debug)]
struct CachedHashRow {
    rel_path: String,
    size: u64,
    mtime_secs: u64,
    rom_nom: String,
    crc32: String,
    md5: String,
    sha1: String,
}

fn format_hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn compute_stream_hashes<R: Read>(mut reader: R) -> io::Result<(u64, String, String, String)> {
    let mut crc = Crc32Hasher::new();
    let mut md5 = Md5::new();
    let mut sha1 = Sha1::new();
    let mut buf = vec![0u8; HASH_BUFFER_BYTES];
    let mut total: u64 = 0;

    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        let slice = &buf[..n];
        crc.update(slice);
        md5.update(slice);
        sha1.update(slice);
        total += n as u64;
    }

    let crc_hex = format!("{:08x}", crc.finalize());
    let md5_hex = format_hex_lower(&md5.finalize());
    let sha1_hex = format_hex_lower(&sha1.finalize());
    Ok((total, crc_hex, md5_hex, sha1_hex))
}

fn sanitize_tsv_field(raw: &str) -> String {
    raw.replace(['\t', '\n', '\r'], " ")
}

fn load_hash_cache(cache_path: &Path) -> HashMap<String, CachedHashRow> {
    let mut map = HashMap::new();
    let Ok(raw) = fs::read_to_string(cache_path) else {
        return map;
    };
    for line in raw.lines() {
        let mut parts = line.split('\t');
        let (
            Some(rel_path),
            Some(size_s),
            Some(mtime_s),
            Some(rom_nom),
            Some(crc32),
            Some(md5),
            Some(sha1),
        ) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        )
        else {
            continue;
        };
        let (Ok(size), Ok(mtime_secs)) = (size_s.parse::<u64>(), mtime_s.parse::<u64>()) else {
            continue;
        };
        map.insert(
            rel_path.to_string(),
            CachedHashRow {
                rel_path: rel_path.to_string(),
                size,
                mtime_secs,
                rom_nom: rom_nom.to_string(),
                crc32: crc32.to_string(),
                md5: md5.to_string(),
                sha1: sha1.to_string(),
            },
        );
    }
    map
}

fn save_hash_cache(cache_path: &Path, entries: &HashMap<String, CachedHashRow>) -> io::Result<()> {
    if let Some(parent) = cache_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut rows: Vec<&CachedHashRow> = entries.values().collect();
    rows.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));

    let mut body = String::new();
    for row in rows {
        body.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            row.rel_path, row.size, row.mtime_secs, row.rom_nom, row.crc32, row.md5, row.sha1
        ));
    }

    let part_path = cache_path.with_extension("tsv.part");
    {
        let mut file = File::create(&part_path)?;
        file.write_all(body.as_bytes())?;
        file.sync_all()?;
    }
    fs::rename(part_path, cache_path)
}

fn extension_lower(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default()
}

fn hash_single_zip_entry(rom_path: &Path) -> io::Result<Option<RomHashes>> {
    let file = File::open(rom_path)?;
    let Ok(mut archive) = ZipArchive::new(file) else {
        return Ok(None);
    };

    let mut target_idx: Option<usize> = None;
    for i in 0..archive.len() {
        let Ok(entry) = archive.by_index(i) else {
            return Ok(None);
        };
        if entry.is_dir() {
            continue;
        }
        if target_idx.is_some() {
            return Ok(None);
        }
        if entry.size() > MAX_HASH_FILE_BYTES {
            return Ok(None);
        }
        target_idx = Some(i);
    }

    let Some(idx) = target_idx else {
        return Ok(None);
    };
    let entry = archive.by_index(idx).map_err(io::Error::other)?;
    let inner_name = Path::new(entry.name())
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(entry.name())
        .to_string();
    let (total, crc, md5, sha1) = compute_stream_hashes(entry)?;
    Ok(Some(RomHashes {
        rom_nom: inner_name,
        size: total,
        crc32: Some(crc),
        md5: Some(md5),
        sha1: Some(sha1),
    }))
}

pub fn lookup_cached_hashes(
    rom_path: &Path,
    sdcard_root: &Path,
    cache_path: &Path,
) -> Option<RomHashes> {
    let rel_path = sanitize_tsv_field(
        &rom_path
            .strip_prefix(sdcard_root)
            .unwrap_or(rom_path)
            .to_string_lossy(),
    );
    let cache = load_hash_cache(cache_path);
    let hit = cache.get(&rel_path)?;
    Some(RomHashes {
        rom_nom: hit.rom_nom.clone(),
        size: hit.size,
        crc32: Some(hit.crc32.clone()),
        md5: Some(hit.md5.clone()),
        sha1: Some(hit.sha1.clone()),
    })
}

pub fn hash_rom_cached(
    rom_path: &Path,
    sdcard_root: &Path,
    cache_path: &Path,
    archive_as_rom: bool,
) -> io::Result<RomHashes> {
    let meta = fs::metadata(rom_path)?;
    let file_size = meta.len();
    let mtime_secs = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let default_nom = rom_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_string();
    let ext = extension_lower(rom_path);

    if ext == "m3u" || file_size > MAX_HASH_FILE_BYTES {
        return Ok(RomHashes {
            rom_nom: default_nom,
            size: file_size,
            crc32: None,
            md5: None,
            sha1: None,
        });
    }

    let rel_path = sanitize_tsv_field(
        &rom_path
            .strip_prefix(sdcard_root)
            .unwrap_or(rom_path)
            .to_string_lossy(),
    );

    let mut cache = load_hash_cache(cache_path);
    if let Some(hit) = cache.get(&rel_path) {
        let is_unpacked_zip = ext == "zip" && !archive_as_rom;
        if hit.mtime_secs == mtime_secs && (is_unpacked_zip || hit.size == file_size) {
            return Ok(RomHashes {
                rom_nom: hit.rom_nom.clone(),
                size: hit.size,
                crc32: Some(hit.crc32.clone()),
                md5: Some(hit.md5.clone()),
                sha1: Some(hit.sha1.clone()),
            });
        }
    }

    let hashes = if ext == "zip" && !archive_as_rom {
        match hash_single_zip_entry(rom_path)? {
            Some(inner) => inner,
            None => {
                return Ok(RomHashes {
                    rom_nom: default_nom,
                    size: file_size,
                    crc32: None,
                    md5: None,
                    sha1: None,
                });
            }
        }
    } else {
        let file = File::open(rom_path)?;
        let (size, crc, md5, sha1) = compute_stream_hashes(file)?;
        RomHashes {
            rom_nom: default_nom,
            size,
            crc32: Some(crc),
            md5: Some(md5),
            sha1: Some(sha1),
        }
    };

    if let (Some(crc32), Some(md5), Some(sha1)) = (&hashes.crc32, &hashes.md5, &hashes.sha1) {
        cache.insert(
            rel_path.clone(),
            CachedHashRow {
                rel_path,
                size: hashes.size,
                mtime_secs,
                rom_nom: sanitize_tsv_field(&hashes.rom_nom),
                crc32: crc32.clone(),
                md5: md5.clone(),
                sha1: sha1.clone(),
            },
        );
        let _ = save_hash_cache(cache_path, &cache);
    }

    Ok(hashes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "slotlike_hash_test_{name}_{}_{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn hashes_plain_rom_and_reuses_tsv_cache() {
        let root = temp_dir("plain");
        let rom = root.join("Roms/GBA/test.gba");
        let cache = root.join("cache/hashes.tsv");
        fs::create_dir_all(rom.parent().unwrap()).unwrap();
        fs::write(&rom, b"hello slotlike").unwrap();

        let first = hash_rom_cached(&rom, &root, &cache, false).unwrap();
        assert_eq!(first.rom_nom, "test.gba");
        assert_eq!(first.size, 14);
        assert!(first.crc32.is_some());
        assert!(first.md5.is_some());
        assert!(first.sha1.is_some());
        assert!(cache.is_file());

        let second = hash_rom_cached(&rom, &root, &cache, false).unwrap();
        assert_eq!(first, second);

        fs::write(&rom, b"hello slotlike updated").unwrap();
        let updated = hash_rom_cached(&rom, &root, &cache, false).unwrap();
        assert_eq!(updated.size, 22);
        assert_ne!(updated.crc32, first.crc32);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn hashes_single_zip_inner_rom_vs_arcade_zip() {
        let root = temp_dir("zip");
        let inner_payload = b"SMW_ROM_DATA_12345";
        let snes_zip = root.join("Roms/SNES/smw.zip");
        let mvs_zip = root.join("Roms/MVS/mslug.zip");
        let cache = root.join("cache/hashes.tsv");
        fs::create_dir_all(snes_zip.parent().unwrap()).unwrap();
        fs::create_dir_all(mvs_zip.parent().unwrap()).unwrap();

        for (zip_path, inner_name) in [(&snes_zip, "Super Mario World.sfc"), (&mvs_zip, "mslug.p1")]
        {
            let f = File::create(zip_path).unwrap();
            let mut zw = ZipWriter::new(f);
            zw.start_file(inner_name, SimpleFileOptions::default())
                .unwrap();
            zw.write_all(inner_payload).unwrap();
            zw.finish().unwrap();
        }

        let snes_hashes = hash_rom_cached(&snes_zip, &root, &cache, false).unwrap();
        assert_eq!(snes_hashes.rom_nom, "Super Mario World.sfc");
        assert_eq!(snes_hashes.size, inner_payload.len() as u64);
        assert!(snes_hashes.crc32.is_some());

        let arcade_hashes = hash_rom_cached(&mvs_zip, &root, &cache, true).unwrap();
        assert_eq!(arcade_hashes.rom_nom, "mslug.zip");
        assert_eq!(arcade_hashes.size, fs::metadata(&mvs_zip).unwrap().len());
        assert_ne!(arcade_hashes.crc32, snes_hashes.crc32);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn skips_hashing_for_m3u_and_oversized_files() {
        let root = temp_dir("skip");
        let m3u = root.join("Roms/PS/ff7.m3u");
        let big = root.join("Roms/PS/ff7.chd");
        let cache = root.join("cache/hashes.tsv");
        fs::create_dir_all(m3u.parent().unwrap()).unwrap();
        fs::write(&m3u, b"disc1.chd\ndisc2.chd\n").unwrap();

        let big_file = File::create(&big).unwrap();
        big_file.set_len(MAX_HASH_FILE_BYTES + 1).unwrap();

        let m3u_res = hash_rom_cached(&m3u, &root, &cache, false).unwrap();
        assert_eq!(m3u_res.rom_nom, "ff7.m3u");
        assert_eq!(m3u_res.crc32, None);

        let big_res = hash_rom_cached(&big, &root, &cache, false).unwrap();
        assert_eq!(big_res.rom_nom, "ff7.chd");
        assert_eq!(big_res.size, MAX_HASH_FILE_BYTES + 1);
        assert_eq!(big_res.crc32, None);

        let _ = fs::remove_dir_all(&root);
    }
}
