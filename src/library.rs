use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use crate::config::NextUiPaths;
use crate::media_style::{parse_rom_region, GameRegion};

pub const MAX_RECENTS: usize = 24;
pub const DEFAULT_NEXT_PATH: &str = "/tmp/next";
pub const DEFAULT_RESUME_SLOT_PATH: &str = "/tmp/resume_slot.txt";
pub const AUTO_RESUME_SLOT: i32 = 9;

const MAX_SUBFOLDER_SCAN_DEPTH: usize = 4;

const IGNORED_ASSET_EXTENSIONS: &[&str] = &[
    "txt", "png", "jpg", "jpeg", "bmp", "webp", "xml", "db", "bak", "log", "cfg", "ini", "json",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameEntry {
    pub id: String,
    pub title: String,
    pub raw_name: String,
    pub system_tag: String,
    pub system_name: String,
    pub rom_path: PathBuf,
    pub emu_path: PathBuf,
    pub boxart_path: Option<PathBuf>,
    pub rel_path: String,
    pub alias: Option<String>,
    pub region_override: Option<GameRegion>,
}

impl GameEntry {
    pub fn effective_region(&self) -> GameRegion {
        self.region_override
            .or_else(|| parse_rom_region(&self.raw_name))
            .unwrap_or(GameRegion::Usa)
    }

    pub fn explicit_region(&self) -> Option<GameRegion> {
        self.region_override
            .or_else(|| parse_rom_region(&self.raw_name))
    }
}

#[derive(Clone, Debug, Default)]
pub struct ShelfCollection {
    pub name: String,
    pub games: Vec<GameEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemFolder {
    pub name: String,
    pub tag: String,
    pub dir: PathBuf,
    pub emu_path: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EntryKind {
    Dir,
    File,
    Other,
}

fn entry_kind(entry: &fs::DirEntry) -> EntryKind {
    match entry.file_type() {
        Ok(ft) if ft.is_dir() => EntryKind::Dir,
        Ok(ft) if ft.is_file() => EntryKind::File,
        Ok(ft) if ft.is_symlink() => {
            let path = entry.path();
            if path.is_dir() {
                EntryKind::Dir
            } else if path.is_file() {
                EntryKind::File
            } else {
                EntryKind::Other
            }
        }
        Ok(_) => EntryKind::Other,
        Err(_) => {
            let path = entry.path();
            if path.is_dir() {
                EntryKind::Dir
            } else if path.is_file() {
                EntryKind::File
            } else {
                EntryKind::Other
            }
        }
    }
}

#[derive(Debug, Default)]
struct MediaDirIndex {
    media_files: HashSet<String>,
    imgs_files: HashSet<String>,
}

impl MediaDirIndex {
    fn scan(base_dir: &Path) -> Self {
        Self {
            media_files: read_regular_filenames(&base_dir.join(".media")),
            imgs_files: read_regular_filenames(&base_dir.join("Imgs")),
        }
    }

    fn resolve(&self, base_dir: &Path, stem: &str, filename: &str) -> Option<PathBuf> {
        let dot_media = base_dir.join(".media");
        for cand in media_art_candidates(stem, filename) {
            if self.media_files.contains(&cand) {
                return Some(dot_media.join(cand));
            }
        }
        let img_name = format!("{stem}.png");
        if self.imgs_files.contains(&img_name) {
            return Some(base_dir.join("Imgs").join(img_name));
        }
        None
    }

    fn resolve_region(&self, base_dir: &Path, stem: &str) -> Option<GameRegion> {
        let reg_name = format!("{stem}.region");
        if !self.media_files.contains(&reg_name) {
            return None;
        }
        let raw = fs::read_to_string(base_dir.join(".media").join(reg_name)).ok()?;
        GameRegion::from_code(&raw)
    }
}

fn read_regular_filenames(dir: &Path) -> HashSet<String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return HashSet::new();
    };
    let mut names = HashSet::new();
    for entry in entries.flatten() {
        if entry_kind(&entry) == EntryKind::File {
            if let Ok(name) = entry.file_name().into_string() {
                names.insert(name);
            }
        }
    }
    names
}

enum BoxartMode<'a> {
    Skip,
    Indexed(&'a mut HashMap<PathBuf, MediaDirIndex>),
}

pub fn load_collection(
    paths: &NextUiPaths,
    collection_name: &str,
    mock_emus: bool,
) -> ShelfCollection {
    let trimmed_name = collection_name.trim();
    let name = if trimmed_name.is_empty() {
        "Slotlike".to_string()
    } else {
        trimmed_name.to_string()
    };

    let mut games = Vec::new();
    let Ok(raw) = fs::read_to_string(paths.collection_path(&name)) else {
        return ShelfCollection { name, games };
    };

    let mut seen: HashSet<String> = HashSet::new();
    let mut sys_map_cache: HashMap<PathBuf, HashMap<String, String>> = HashMap::new();
    let mut media_cache: HashMap<PathBuf, MediaDirIndex> = HashMap::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let (path_part, line_alias) = match trimmed.split_once('\t') {
            Some((p, a)) => {
                let a_trimmed = a.trim();
                let alias = if a_trimmed.is_empty() {
                    None
                } else {
                    Some(a_trimmed)
                };
                (p.trim(), alias)
            }
            None => (trimmed, None),
        };
        if path_part.is_empty() {
            continue;
        }

        let resolved = resolve_rel_path(&paths.sdcard, path_part);
        let rom_path = if resolved.is_dir() {
            let Some(m3u) = find_subfolder_m3u(&resolved) else {
                continue;
            };
            m3u
        } else if resolved.is_file() {
            resolved
        } else {
            continue;
        };

        let Some((sys_dir, system_name, tag, subfolder_name)) =
            find_system_parent(&paths.roms, &rom_path)
        else {
            continue;
        };
        let Some(emu_path) = resolve_emulator_path(paths, &tag, mock_emus) else {
            continue;
        };

        let dir_map = sys_map_cache
            .entry(sys_dir.clone())
            .or_insert_with(|| parse_map_txt(&sys_dir.join("map.txt")));

        let Some(entry) = build_game_entry(
            paths,
            &rom_path,
            &sys_dir,
            &system_name,
            &tag,
            &emu_path,
            dir_map,
            subfolder_name.as_deref(),
            line_alias,
            BoxartMode::Indexed(&mut media_cache),
        ) else {
            continue;
        };

        if seen.insert(entry.rel_path.clone()) {
            games.push(entry);
        }
    }

    ShelfCollection { name, games }
}

pub fn add_to_collection(path: &Path, rel_path: &str) -> io::Result<bool> {
    let target = rel_path.trim();
    if target.is_empty() {
        return Ok(false);
    }

    let mut lines: Vec<String> = match fs::read_to_string(path) {
        Ok(raw) => raw.lines().map(str::to_string).collect(),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(err) => return Err(err),
    };

    let already_present = lines
        .iter()
        .any(|line| collection_line_matches(line, target));
    if already_present {
        return Ok(false);
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    lines.push(target.to_string());
    write_lines(path, &lines)?;
    Ok(true)
}

pub fn remove_from_collection(path: &Path, rel_path: &str) -> io::Result<bool> {
    let target = rel_path.trim();
    if target.is_empty() {
        return Ok(false);
    }

    let raw = match fs::read_to_string(path) {
        Ok(raw) => raw,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(err) => return Err(err),
    };

    let mut kept = Vec::new();
    let mut removed = false;
    for line in raw.lines() {
        if collection_line_matches(line, target) {
            removed = true;
            continue;
        }
        kept.push(line.to_string());
    }

    if !removed {
        return Ok(false);
    }

    write_lines(path, &kept)?;
    Ok(true)
}

pub fn reorder_collection(path: &Path, ordered_rel_paths: &[&str]) -> io::Result<bool> {
    if ordered_rel_paths.is_empty() {
        return Ok(false);
    }
    let raw = match fs::read_to_string(path) {
        Ok(raw) => raw,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(err) => return Err(err),
    };

    let original_lines: Vec<String> = raw.lines().map(str::to_string).collect();
    let mut matched_lines: Vec<Option<String>> = vec![None; ordered_rel_paths.len()];
    let mut matched_indices: Vec<usize> = Vec::new();

    for (line_idx, line) in original_lines.iter().enumerate() {
        if let Some(order_pos) = ordered_rel_paths
            .iter()
            .position(|&rel| collection_line_matches_rel(line, rel))
        {
            if matched_lines[order_pos].is_none() {
                matched_lines[order_pos] = Some(line.clone());
                matched_indices.push(line_idx);
            }
        }
    }

    let ordered_present: Vec<String> = matched_lines.into_iter().flatten().collect();
    if ordered_present.len() != matched_indices.len() {
        return Ok(false);
    }

    let mut reordered = original_lines.clone();
    for (slot_idx, line_idx) in matched_indices.into_iter().enumerate() {
        reordered[line_idx] = ordered_present[slot_idx].clone();
    }

    if reordered == original_lines {
        return Ok(false);
    }

    write_lines(path, &reordered)?;
    Ok(true)
}

pub fn list_rom_systems(paths: &NextUiPaths, mock_emus: bool) -> Vec<SystemFolder> {
    let Ok(entries) = fs::read_dir(&paths.roms) else {
        return Vec::new();
    };

    let mut systems = Vec::new();
    for entry in entries.flatten() {
        if entry_kind(&entry) != EntryKind::Dir {
            continue;
        }
        let folder_name = entry.file_name().to_string_lossy().into_owned();
        if is_hidden_name(&folder_name) {
            continue;
        }
        let Some((name, tag)) = parse_system_folder(&folder_name) else {
            continue;
        };
        let Some(emu_path) = resolve_emulator_path(paths, &tag, mock_emus) else {
            continue;
        };
        let dir = entry.path();
        if !folder_has_playable_files(&dir) {
            continue;
        }
        systems.push(SystemFolder {
            name,
            tag,
            dir,
            emu_path,
        });
    }
    systems.sort_by(|a, b| natural_cmp(&a.name, &b.name));
    systems
}

fn folder_has_playable_files(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_hidden_name(&name) {
            continue;
        }
        match entry_kind(&entry) {
            EntryKind::File if !is_ignored_asset(&name) => return true,
            EntryKind::Dir => {
                let path = entry.path();
                if find_subfolder_m3u(&path).is_some() || dir_has_playable_files(&path, 1) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn dir_has_playable_files(dir: &Path, depth: usize) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_hidden_name(&name) {
            continue;
        }
        match entry_kind(&entry) {
            EntryKind::File if !is_ignored_asset(&name) => return true,
            EntryKind::Dir if depth < MAX_SUBFOLDER_SCAN_DEPTH => {
                let path = entry.path();
                if find_subfolder_m3u(&path).is_some() || dir_has_playable_files(&path, depth + 1) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

pub fn scan_system_games(paths: &NextUiPaths, system: &SystemFolder) -> Vec<GameEntry> {
    let dir_map = parse_map_txt(&system.dir.join("map.txt"));
    let mut candidate_paths = Vec::new();
    let mut hidden_disc_paths: HashSet<PathBuf> = HashSet::new();
    let mut cue_files: Vec<PathBuf> = Vec::new();

    let Ok(entries) = fs::read_dir(&system.dir) else {
        return Vec::new();
    };

    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_hidden_name(&name) {
            continue;
        }
        match entry_kind(&entry) {
            EntryKind::Dir => {
                let path = entry.path();
                if let Some(m3u_path) = find_subfolder_m3u(&path) {
                    collect_m3u_discs(&m3u_path, &mut hidden_disc_paths);
                    candidate_paths.push((m3u_path, Some(name)));
                } else {
                    scan_subfolder(
                        &path,
                        &name,
                        1,
                        &mut candidate_paths,
                        &mut hidden_disc_paths,
                        &mut cue_files,
                    );
                }
            }
            EntryKind::File => {
                if is_ignored_asset(&name) {
                    continue;
                }
                let path = entry.path();
                if has_extension_ci(&path, "m3u") {
                    collect_m3u_discs(&path, &mut hidden_disc_paths);
                } else if has_extension_ci(&path, "cue") {
                    cue_files.push(path.clone());
                }
                candidate_paths.push((path, None));
            }
            EntryKind::Other => {}
        }
    }

    for cue in &cue_files {
        collect_cue_discs(cue, &mut hidden_disc_paths);
    }

    let mut games = Vec::new();
    for (rom_path, subfolder_name) in candidate_paths {
        if hidden_disc_paths.contains(&rom_path) {
            continue;
        }
        if let Some(entry) = build_game_entry(
            paths,
            &rom_path,
            &system.dir,
            &system.name,
            &system.tag,
            &system.emu_path,
            &dir_map,
            subfolder_name.as_deref(),
            None,
            BoxartMode::Skip,
        ) {
            games.push(entry);
        }
    }

    games.sort_by(compare_games_for_picker);
    games
}

fn scan_subfolder(
    dir: &Path,
    folder_name: &str,
    depth: usize,
    candidate_paths: &mut Vec<(PathBuf, Option<String>)>,
    hidden_disc_paths: &mut HashSet<PathBuf>,
    cue_files: &mut Vec<PathBuf>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_hidden_name(&name) {
            continue;
        }
        match entry_kind(&entry) {
            EntryKind::Dir => {
                let path = entry.path();
                if let Some(m3u_path) = find_subfolder_m3u(&path) {
                    collect_m3u_discs(&m3u_path, hidden_disc_paths);
                    candidate_paths.push((m3u_path, Some(name)));
                } else if depth < MAX_SUBFOLDER_SCAN_DEPTH {
                    scan_subfolder(
                        &path,
                        &name,
                        depth + 1,
                        candidate_paths,
                        hidden_disc_paths,
                        cue_files,
                    );
                }
            }
            EntryKind::File => {
                if is_ignored_asset(&name) {
                    continue;
                }
                let path = entry.path();
                if has_extension_ci(&path, "m3u") {
                    collect_m3u_discs(&path, hidden_disc_paths);
                } else if has_extension_ci(&path, "cue") {
                    cue_files.push(path.clone());
                }
                candidate_paths.push((path, Some(folder_name.to_string())));
            }
            EntryKind::Other => {}
        }
    }
}

fn compare_games_for_picker(a: &GameEntry, b: &GameEntry) -> Ordering {
    let by_title = natural_cmp(&a.title, &b.title);
    if by_title != Ordering::Equal {
        return by_title;
    }
    natural_cmp(&a.raw_name, &b.raw_name)
}

fn collection_line_matches(line: &str, target_rel: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return false;
    }
    let path_part = trimmed.split('\t').next().unwrap_or(trimmed).trim();
    path_part == target_rel
}

fn collection_line_matches_rel(line: &str, target_rel: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return false;
    }
    let path_part = trimmed
        .split('\t')
        .next()
        .unwrap_or(trimmed)
        .trim()
        .trim_end_matches('/');
    if path_part == target_rel {
        return true;
    }
    target_rel.to_ascii_lowercase().ends_with(".m3u")
        && Path::new(target_rel).parent().and_then(|p| p.to_str()) == Some(path_part)
}

fn write_lines(path: &Path, lines: &[String]) -> io::Result<()> {
    let mut body = lines.join("\n");
    if !body.is_empty() {
        body.push('\n');
    }
    fs::write(path, body)
}

fn find_system_parent(
    roms_root: &Path,
    rom_path: &Path,
) -> Option<(PathBuf, String, String, Option<String>)> {
    if let Ok(rel) = rom_path.strip_prefix(roms_root) {
        let mut comps = rel.components();
        let first = match comps.next() {
            Some(Component::Normal(s)) => s,
            _ => return None,
        };
        // Require at least one component beneath the system folder.
        comps.next()?;
        let sys_folder = first.to_str()?;
        let (sys_name, tag) = parse_system_folder(sys_folder)?;
        let sys_dir = roms_root.join(first);
        let parent = rom_path.parent()?;
        let subfolder = if parent == sys_dir {
            None
        } else {
            parent
                .file_name()
                .and_then(|s| s.to_str())
                .map(str::to_string)
        };
        return Some((sys_dir, sys_name, tag, subfolder));
    }

    let parent = rom_path.parent()?;
    if let Some(grand) = parent.parent() {
        if let Some((sys_name, tag)) = grand
            .file_name()
            .and_then(|s| s.to_str())
            .and_then(parse_system_folder)
        {
            let subfolder = parent
                .file_name()
                .and_then(|s| s.to_str())
                .map(str::to_string);
            return Some((grand.to_path_buf(), sys_name, tag, subfolder));
        }
    }
    let (sys_name, tag) = parent
        .file_name()
        .and_then(|s| s.to_str())
        .and_then(parse_system_folder)?;
    Some((parent.to_path_buf(), sys_name, tag, None))
}

#[allow(clippy::too_many_arguments)]
fn build_game_entry(
    paths: &NextUiPaths,
    rom_path: &Path,
    sys_dir: &Path,
    system_name: &str,
    tag: &str,
    emu_path: &Path,
    dir_map: &HashMap<String, String>,
    subfolder_name: Option<&str>,
    fallback_alias: Option<&str>,
    boxart_mode: BoxartMode<'_>,
) -> Option<GameEntry> {
    let file_name = rom_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_string();

    let local_map = if subfolder_name.is_some() {
        rom_path.parent().map(|d| parse_map_txt(&d.join("map.txt")))
    } else {
        None
    };

    let mapped_alias = local_map
        .as_ref()
        .and_then(|m| m.get(&file_name))
        .or_else(|| dir_map.get(&file_name))
        .or_else(|| subfolder_name.and_then(|sf| dir_map.get(sf)))
        .cloned()
        .or_else(|| fallback_alias.map(str::to_string));

    if let Some(alias) = &mapped_alias {
        if alias.starts_with('.') {
            return None;
        }
    }

    let title = mapped_alias
        .clone()
        .unwrap_or_else(|| clean_display_title(&file_name));
    let rel_path = make_rel_path(&paths.sdcard, rom_path);
    let (boxart_path, region_override) = match boxart_mode {
        BoxartMode::Skip => (None, None),
        BoxartMode::Indexed(media_cache) => (
            resolve_boxart_indexed(rom_path, Some(sys_dir), media_cache),
            resolve_region_indexed(rom_path, Some(sys_dir), media_cache),
        ),
    };

    Some(GameEntry {
        id: rel_path.clone(),
        title,
        raw_name: file_name,
        system_tag: tag.to_string(),
        system_name: system_name.to_string(),
        rom_path: rom_path.to_path_buf(),
        emu_path: emu_path.to_path_buf(),
        boxart_path,
        rel_path,
        alias: mapped_alias,
        region_override,
    })
}

pub fn parse_system_folder(folder_name: &str) -> Option<(String, String)> {
    let open = folder_name.rfind('(')?;
    let close = folder_name[open + 1..].find(')')? + open + 1;
    let tag = folder_name[open + 1..close].trim();
    if tag.is_empty() {
        return None;
    }
    let raw_display = folder_name[..open].trim();
    let display = strip_sort_prefix(raw_display);
    let clean_name = if display.is_empty() {
        tag.to_string()
    } else {
        display
    };
    Some((clean_name, tag.to_ascii_uppercase()))
}

pub fn strip_sort_prefix(name: &str) -> String {
    let trimmed = name.trim();
    let bytes = trimmed.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i > 0 && i + 1 < bytes.len() && bytes[i] == b')' {
        return trimmed[i + 1..].trim().to_string();
    }
    trimmed.to_string()
}

pub fn split_display_title_and_tags(filename: &str) -> (String, String) {
    let stem = Path::new(filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(filename)
        .trim();
    let mut split_idx = stem.len();
    loop {
        let current = stem[..split_idx].trim_end();
        let open_delim = if current.ends_with(')') {
            Some('(')
        } else if current.ends_with(']') {
            Some('[')
        } else {
            None
        };
        let Some(open) = open_delim.and_then(|ch| current.rfind(ch)) else {
            break;
        };
        if current[..open].trim_end().is_empty() {
            break;
        }
        split_idx = open;
    }
    (
        stem[..split_idx].trim().to_string(),
        stem[split_idx..].trim().to_string(),
    )
}

pub fn clean_display_title(filename: &str) -> String {
    split_display_title_and_tags(filename).0
}

pub fn picker_disambiguation_tags(games: &[GameEntry]) -> Vec<Option<String>> {
    let mut title_counts: HashMap<String, usize> = HashMap::with_capacity(games.len());
    let lower_titles: Vec<String> = games
        .iter()
        .map(|game| {
            let lower = game.title.to_ascii_lowercase();
            *title_counts.entry(lower.clone()).or_default() += 1;
            lower
        })
        .collect();

    games
        .iter()
        .zip(lower_titles)
        .map(|(game, lower)| {
            if title_counts.get(&lower).copied().unwrap_or(0) < 2 {
                return None;
            }
            let tags = split_display_title_and_tags(&game.raw_name).1;
            Some(if tags.is_empty() {
                game.raw_name.clone()
            } else {
                tags
            })
        })
        .collect()
}

pub fn resolve_emulator_path(paths: &NextUiPaths, tag: &str, mock_emus: bool) -> Option<PathBuf> {
    let pak_name = format!("{tag}.pak");
    let sd_emu = paths
        .sdcard
        .join("Emus")
        .join(&paths.platform)
        .join(&pak_name)
        .join("launch.sh");
    if sd_emu.is_file() {
        return Some(sd_emu);
    }
    let sys_emu = paths
        .system
        .join("paks")
        .join("Emus")
        .join(&pak_name)
        .join("launch.sh");
    if sys_emu.is_file() {
        return Some(sys_emu);
    }
    if mock_emus {
        return Some(sd_emu);
    }
    None
}

pub fn resolve_boxart(rom_path: &Path, system_dir: Option<&Path>) -> Option<PathBuf> {
    let rom_dir = rom_path.parent()?;
    let filename = rom_path.file_name()?.to_string_lossy();
    let stem = rom_path.file_stem()?.to_string_lossy();

    if let Some(found) = probe_media_dir(rom_dir, &stem, &filename) {
        return Some(found);
    }
    if let Some(sys_dir) = system_dir {
        if sys_dir != rom_dir {
            return probe_media_dir(sys_dir, &stem, &filename);
        }
    }
    None
}

fn resolve_boxart_indexed(
    rom_path: &Path,
    system_dir: Option<&Path>,
    media_cache: &mut HashMap<PathBuf, MediaDirIndex>,
) -> Option<PathBuf> {
    let rom_dir = rom_path.parent()?;
    let filename = rom_path.file_name()?.to_string_lossy();
    let stem = rom_path.file_stem()?.to_string_lossy();

    let rom_index = media_cache
        .entry(rom_dir.to_path_buf())
        .or_insert_with(|| MediaDirIndex::scan(rom_dir));
    if let Some(found) = rom_index.resolve(rom_dir, &stem, &filename) {
        return Some(found);
    }

    if let Some(sys_dir) = system_dir {
        if sys_dir != rom_dir {
            let sys_index = media_cache
                .entry(sys_dir.to_path_buf())
                .or_insert_with(|| MediaDirIndex::scan(sys_dir));
            return sys_index.resolve(sys_dir, &stem, &filename);
        }
    }
    None
}

fn resolve_region_indexed(
    rom_path: &Path,
    system_dir: Option<&Path>,
    media_cache: &mut HashMap<PathBuf, MediaDirIndex>,
) -> Option<GameRegion> {
    let rom_dir = rom_path.parent()?;
    let stem = rom_path.file_stem()?.to_string_lossy();

    let rom_index = media_cache
        .entry(rom_dir.to_path_buf())
        .or_insert_with(|| MediaDirIndex::scan(rom_dir));
    if let Some(found) = rom_index.resolve_region(rom_dir, &stem) {
        return Some(found);
    }

    if let Some(sys_dir) = system_dir {
        if sys_dir != rom_dir {
            let sys_index = media_cache
                .entry(sys_dir.to_path_buf())
                .or_insert_with(|| MediaDirIndex::scan(sys_dir));
            return sys_index.resolve_region(sys_dir, &stem);
        }
    }
    None
}

pub fn resolve_region_override(rom_path: &Path, system_dir: Option<&Path>) -> Option<GameRegion> {
    let rom_dir = rom_path.parent()?;
    let stem = rom_path.file_stem()?.to_string_lossy();
    let probe = |dir: &Path| -> Option<GameRegion> {
        let raw = fs::read_to_string(dir.join(".media").join(format!("{stem}.region"))).ok()?;
        GameRegion::from_code(&raw)
    };
    if let Some(found) = probe(rom_dir) {
        return Some(found);
    }
    if let Some(sys_dir) = system_dir {
        if sys_dir != rom_dir {
            return probe(sys_dir);
        }
    }
    None
}

pub fn save_region_override(rom_path: &Path, region: GameRegion) -> io::Result<()> {
    let rom_dir = rom_path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "missing ROM directory"))?;
    let stem = rom_path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "missing ROM stem"))?;
    let media_dir = rom_dir.join(".media");
    fs::create_dir_all(&media_dir)?;
    fs::write(
        media_dir.join(format!("{stem}.region")),
        format!("{}\n", region.code()),
    )
}

pub fn clear_region_override(rom_path: &Path) {
    let Some(rom_dir) = rom_path.parent() else {
        return;
    };
    let Some(stem) = rom_path.file_stem().and_then(|s| s.to_str()) else {
        return;
    };
    let _ = fs::remove_file(rom_dir.join(".media").join(format!("{stem}.region")));
}

fn media_art_candidates(stem: &str, filename: &str) -> [String; 8] {
    [
        format!("{stem}.cover.png"),
        format!("{stem}.cover.jpg"),
        format!("{stem}.cover.jpeg"),
        format!("{filename}.cover.png"),
        format!("{stem}.png"),
        format!("{stem}.jpg"),
        format!("{stem}.jpeg"),
        format!("{filename}.png"),
    ]
}

fn probe_media_dir(base_dir: &Path, stem: &str, filename: &str) -> Option<PathBuf> {
    let media_dir = base_dir.join(".media");
    for cand in media_art_candidates(stem, filename) {
        let path = media_dir.join(cand);
        if path.is_file() {
            return Some(path);
        }
    }
    let imgs = base_dir.join("Imgs").join(format!("{stem}.png"));
    if imgs.is_file() {
        return Some(imgs);
    }
    None
}

pub fn make_rel_path(sdcard: &Path, full_path: &Path) -> String {
    if let Ok(rel) = full_path.strip_prefix(sdcard) {
        let s = rel.to_string_lossy();
        if s.starts_with('/') {
            s.into_owned()
        } else {
            format!("/{s}")
        }
    } else {
        full_path.to_string_lossy().into_owned()
    }
}

pub fn resolve_rel_path(sdcard: &Path, rel_path: &str) -> PathBuf {
    let trimmed = rel_path.trim_start_matches('/');
    sdcard.join(trimmed)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecentRecord {
    pub rel_path: String,
    pub alias: Option<String>,
}

pub fn load_recents(recent_path: &Path) -> Vec<RecentRecord> {
    let Ok(raw) = fs::read_to_string(recent_path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim_end_matches(&['\r', '\n'][..]);
        if trimmed.is_empty() {
            continue;
        }
        let (path_part, alias) = match trimmed.split_once('\t') {
            Some((p, a)) if !a.is_empty() => (p, Some(a.to_string())),
            Some((p, _)) => (p, None),
            None => (trimmed, None),
        };
        if !path_part.is_empty() {
            out.push(RecentRecord {
                rel_path: path_part.to_string(),
                alias,
            });
        }
        if out.len() >= MAX_RECENTS {
            break;
        }
    }
    out
}

pub fn save_recents(recent_path: &Path, records: &[RecentRecord]) -> io::Result<()> {
    if let Some(parent) = recent_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut body = String::new();
    for rec in records.iter().take(MAX_RECENTS) {
        body.push_str(&rec.rel_path);
        if let Some(alias) = &rec.alias {
            body.push('\t');
            body.push_str(alias);
        }
        body.push('\n');
    }
    fs::write(recent_path, body)
}

pub fn bump_recent(recent_path: &Path, rel_path: &str, alias: Option<&str>) -> io::Result<()> {
    let mut records = load_recents(recent_path);
    records.retain(|r| r.rel_path != rel_path);
    records.insert(
        0,
        RecentRecord {
            rel_path: rel_path.to_string(),
            alias: alias.map(str::to_string),
        },
    );
    records.truncate(MAX_RECENTS);
    save_recents(recent_path, &records)
}

pub fn is_minarch_emu(emu_path: &Path) -> bool {
    fs::read_to_string(emu_path)
        .map(|body| body.contains("minarch.elf"))
        .unwrap_or(false)
}

pub fn resolve_launch_rom_path(rom_path: &Path) -> PathBuf {
    if !has_extension_ci(rom_path, "m3u") {
        return rom_path.to_path_buf();
    }
    let Ok(raw) = fs::read_to_string(rom_path) else {
        return rom_path.to_path_buf();
    };
    let parent = rom_path.parent();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let entry_path = Path::new(trimmed);
        let candidate = if entry_path.is_relative() {
            match parent {
                Some(dir) => dir.join(entry_path),
                None => entry_path.to_path_buf(),
            }
        } else {
            entry_path.to_path_buf()
        };
        if candidate.exists() {
            return candidate;
        }
    }
    rom_path.to_path_buf()
}

pub fn write_next_launch_cmd(paths: &NextUiPaths, game: &GameEntry) -> io::Result<()> {
    write_launch_cmd_to(Path::new(DEFAULT_NEXT_PATH), paths, game)
}

pub fn write_launch_cmd_to(
    next_path: &Path,
    paths: &NextUiPaths,
    game: &GameEntry,
) -> io::Result<()> {
    let launch_rom = resolve_launch_rom_path(&game.rom_path);
    let emu = single_quote_escape(&game.emu_path.to_string_lossy());
    let rom = single_quote_escape(&launch_rom.to_string_lossy());
    let cmd = format!("'{emu}' '{rom}'\n");
    fs::write(next_path, cmd)?;
    bump_recent(&paths.recent_path(), &game.rel_path, game.alias.as_deref())?;
    Ok(())
}

pub fn write_pak_launch_cmd(next_path: &Path, pak_launch_path: &Path) -> io::Result<()> {
    let escaped = single_quote_escape(&pak_launch_path.to_string_lossy());
    fs::write(next_path, format!("'{escaped}'\n"))
}

pub fn try_consume_auto_resume(
    paths: &NextUiPaths,
    next_path: &Path,
    resume_slot_path: &Path,
    mock_emus: bool,
) -> bool {
    let ar_path = paths.auto_resume_path();
    if !ar_path.is_file() {
        return false;
    }
    let raw = fs::read_to_string(&ar_path).ok();
    let _ = fs::remove_file(&ar_path);
    let Some(raw) = raw else {
        return false;
    };
    let rel = raw.trim();
    if rel.is_empty() {
        return false;
    }

    let full_rom = paths.sdcard.join(rel.trim_start_matches('/'));
    if !full_rom.exists() {
        return false;
    }
    let Some((_, _, tag, _)) = find_system_parent(&paths.roms, &full_rom) else {
        return false;
    };
    let Some(emu_path) = resolve_emulator_path(paths, &tag, mock_emus) else {
        return false;
    };

    let emu = single_quote_escape(&emu_path.to_string_lossy());
    let rom = single_quote_escape(&full_rom.to_string_lossy());
    let cmd = format!("'{emu}' '{rom}'\n");
    fs::write(resume_slot_path, format!("{AUTO_RESUME_SLOT}\n")).is_ok()
        && fs::write(next_path, cmd).is_ok()
}

fn single_quote_escape(raw: &str) -> String {
    raw.replace('\'', "'\\''")
}

fn parse_map_txt(path: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Ok(raw) = fs::read_to_string(path) else {
        return map;
    };
    for line in raw.lines() {
        let trimmed = line.trim_end_matches(&['\r', '\n'][..]);
        if trimmed.is_empty() {
            continue;
        }
        if let Some((file, alias)) = trimmed.split_once('\t') {
            if !file.is_empty() {
                map.insert(file.to_string(), alias.to_string());
            }
        }
    }
    map
}

fn find_subfolder_m3u(dir: &Path) -> Option<PathBuf> {
    let dir_name = dir.file_name()?.to_string_lossy();
    let preferred = dir.join(format!("{dir_name}.m3u"));
    if preferred.is_file() {
        return Some(preferred);
    }
    let entries = fs::read_dir(dir).ok()?;
    let mut m3us: Vec<PathBuf> = entries
        .flatten()
        .filter_map(|e| {
            if entry_kind(&e) != EntryKind::File {
                return None;
            }
            let p = e.path();
            has_extension_ci(&p, "m3u").then_some(p)
        })
        .collect();
    m3us.sort();
    m3us.into_iter().next()
}

fn collect_m3u_discs(m3u_path: &Path, hidden: &mut HashSet<PathBuf>) {
    let Some(base_dir) = m3u_path.parent() else {
        return;
    };
    let Ok(raw) = fs::read_to_string(m3u_path) else {
        return;
    };
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        hidden.insert(base_dir.join(trimmed));
    }
}

fn collect_cue_discs(cue_path: &Path, hidden: &mut HashSet<PathBuf>) {
    let Some(base_dir) = cue_path.parent() else {
        return;
    };
    let stem = cue_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    if !stem.is_empty() {
        hidden.insert(base_dir.join(format!("{stem}.bin")));
        hidden.insert(base_dir.join(format!("{stem}.img")));
    }
    if let Ok(raw) = fs::read_to_string(cue_path) {
        for line in raw.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("FILE ") {
                if let Some(start) = rest.find('"') {
                    if let Some(end) = rest[start + 1..].find('"') {
                        let disc_file = &rest[start + 1..start + 1 + end];
                        hidden.insert(base_dir.join(disc_file));
                    }
                }
            }
        }
    }
}

fn is_hidden_name(name: &str) -> bool {
    name.starts_with('.') || name.eq_ignore_ascii_case("Imgs")
}

fn is_ignored_asset(name: &str) -> bool {
    if name.eq_ignore_ascii_case("readme.md") {
        return true;
    }
    if name.to_ascii_lowercase().ends_with(".p8.png") {
        return false;
    }
    let Some(ext) = Path::new(name).extension().and_then(|e| e.to_str()) else {
        return false;
    };
    IGNORED_ASSET_EXTENSIONS
        .iter()
        .any(|&ignored| ext.eq_ignore_ascii_case(ignored))
}

fn has_extension_ci(path: &Path, target: &str) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case(target))
}

pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut ai = a.chars().peekable();
    let mut bi = b.chars().peekable();

    loop {
        match (ai.peek().copied(), bi.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(ac), Some(bc)) if ac.is_ascii_digit() && bc.is_ascii_digit() => {
                let mut an = 0u64;
                while let Some(&c) = ai.peek() {
                    if let Some(d) = c.to_digit(10) {
                        an = an.saturating_mul(10).saturating_add(d as u64);
                        ai.next();
                    } else {
                        break;
                    }
                }
                let mut bn = 0u64;
                while let Some(&c) = bi.peek() {
                    if let Some(d) = c.to_digit(10) {
                        bn = bn.saturating_mul(10).saturating_add(d as u64);
                        bi.next();
                    } else {
                        break;
                    }
                }
                match an.cmp(&bn) {
                    Ordering::Equal => {}
                    ord => return ord,
                }
            }
            (Some(ac), Some(bc)) => {
                let al = ac.to_ascii_lowercase();
                let bl = bc.to_ascii_lowercase();
                match al.cmp(&bl) {
                    Ordering::Equal => {
                        ai.next();
                        bi.next();
                    }
                    ord => return ord,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn media_dir_index_matches_resolve_boxart_priority() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!("slotlike-media-idx-{nanos}"));
        let sys_dir = root.join("Roms/Game Boy (GB)");
        fs::create_dir_all(sys_dir.join(".media")).unwrap();
        fs::create_dir_all(sys_dir.join("Imgs")).unwrap();
        let rom = sys_dir.join("Mario.gb");
        fs::write(&rom, b"rom").unwrap();
        let imgs = sys_dir.join("Imgs/Mario.png");
        fs::write(&imgs, b"img").unwrap();

        let mut cache = HashMap::new();
        assert_eq!(
            resolve_boxart_indexed(&rom, Some(&sys_dir), &mut cache),
            Some(imgs)
        );

        let full_png = sys_dir.join(".media/Mario.gb.png");
        fs::write(&full_png, b"full").unwrap();
        cache.clear();
        assert_eq!(
            resolve_boxart_indexed(&rom, Some(&sys_dir), &mut cache),
            Some(full_png)
        );

        let stem_png = sys_dir.join(".media/Mario.png");
        fs::write(&stem_png, b"stem").unwrap();
        cache.clear();
        assert_eq!(
            resolve_boxart_indexed(&rom, Some(&sys_dir), &mut cache),
            Some(stem_png)
        );

        let cover_jpg = sys_dir.join(".media/Mario.cover.jpg");
        fs::write(&cover_jpg, b"cover-jpg").unwrap();
        cache.clear();
        assert_eq!(
            resolve_boxart_indexed(&rom, Some(&sys_dir), &mut cache),
            Some(cover_jpg)
        );

        let cover_png = sys_dir.join(".media/Mario.cover.png");
        fs::write(&cover_png, b"cover-png").unwrap();
        cache.clear();
        assert_eq!(
            resolve_boxart_indexed(&rom, Some(&sys_dir), &mut cache),
            Some(cover_png)
        );

        let _ = fs::remove_dir_all(&root);
    }
}
