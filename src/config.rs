use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const DEFAULT_SDCARD: &str = "/mnt/SDCARD";
const DEFAULT_PLATFORM: &str = "h700";
const DEFAULT_WIDTH: i32 = 640;
const DEFAULT_HEIGHT: i32 = 480;
const WIDE_HANDHELD_WIDTH: i32 = 720;
const SQUARE_HANDHELD_SIZE: i32 = 720;
const BRICK_WIDTH: i32 = 1024;
const BRICK_HEIGHT: i32 = 768;
const SMARTPRO_WIDTH: i32 = 1280;
const SMARTPRO_HEIGHT: i32 = 720;
const CONFIG_FILENAME: &str = "slotlike.cfg";
const NEXTUI_SETTINGS_FILENAME: &str = "minuisettings.txt";
const NEXTUI_CLOCK_24H_KEY: &str = "clock24h";
const DEFAULT_NEXTUI_CLOCK_24H: bool = true;

#[derive(Clone, Debug)]
pub struct NextUiPaths {
    pub sdcard: PathBuf,
    pub roms: PathBuf,
    pub system: PathBuf,
    pub userdata: PathBuf,
    pub shared_userdata: PathBuf,
    pub platform: String,
    pub device: String,
    pub pak_dir: PathBuf,
}

impl NextUiPaths {
    pub fn from_env(sdcard_override: Option<PathBuf>, pak_dir_override: Option<PathBuf>) -> Self {
        let sdcard = sdcard_override
            .or_else(|| env_path("SDCARD_PATH"))
            .unwrap_or_else(|| PathBuf::from(DEFAULT_SDCARD));
        let platform = env_nonempty("PLATFORM").unwrap_or_else(|| DEFAULT_PLATFORM.to_string());
        let device = env_nonempty("DEVICE").unwrap_or_default();

        let roms = env_path("ROMS_PATH").unwrap_or_else(|| sdcard.join("Roms"));
        let system =
            env_path("SYSTEM_PATH").unwrap_or_else(|| sdcard.join(".system").join(&platform));
        let userdata =
            env_path("USERDATA_PATH").unwrap_or_else(|| sdcard.join(".userdata").join(&platform));
        let shared_userdata = env_path("SHARED_USERDATA_PATH")
            .unwrap_or_else(|| sdcard.join(".userdata").join("shared"));
        let pak_dir = pak_dir_override.unwrap_or_else(|| {
            env::current_exe()
                .ok()
                .and_then(|exe| {
                    exe.parent()
                        .and_then(|p| p.parent())
                        .and_then(|p| p.parent())
                        .map(Path::to_path_buf)
                })
                .unwrap_or_else(|| sdcard.join("Tools").join(&platform).join("Slotlike.pak"))
        });

        Self {
            sdcard,
            roms,
            system,
            userdata,
            shared_userdata,
            platform,
            device,
            pak_dir,
        }
    }

    pub fn config_path(&self) -> PathBuf {
        self.userdata.join(CONFIG_FILENAME)
    }

    pub fn recent_path(&self) -> PathBuf {
        self.shared_userdata.join(".minui").join("recent.txt")
    }

    pub fn auto_resume_path(&self) -> PathBuf {
        self.shared_userdata.join(".minui").join("auto_resume.txt")
    }

    pub fn collection_path(&self, collection_name: &str) -> PathBuf {
        let trimmed = collection_name.trim();
        let name = if trimmed.is_empty() {
            "Slotlike"
        } else {
            trimmed
        };
        self.sdcard.join("Collections").join(format!("{name}.txt"))
    }

    pub fn system_font_path(&self) -> PathBuf {
        self.sdcard.join(".system").join("res").join("font1.ttf")
    }

    pub fn user_themes_dir(&self) -> PathBuf {
        self.userdata.join("slotlike-themes")
    }

    pub fn boot_hook_path(&self) -> PathBuf {
        self.userdata
            .join(".hooks")
            .join("boot.d")
            .join("99-slotlike.sync.sh")
    }

    pub fn scraper_config_path(&self) -> PathBuf {
        self.userdata.join("screenscraper.cfg")
    }

    pub fn hash_cache_path(&self) -> PathBuf {
        self.userdata.join("slotlike-cache").join("hashes.tsv")
    }

    pub fn scraper_cache_db_path(&self) -> PathBuf {
        self.userdata.join("slotlike-cache").join("ss_cache.redb")
    }

    pub fn nextui_settings_launch_path(&self) -> PathBuf {
        self.sdcard
            .join("Tools")
            .join(&self.platform)
            .join("Settings.pak")
            .join("launch.sh")
    }

    pub fn nextui_settings_path(&self) -> PathBuf {
        self.shared_userdata.join(NEXTUI_SETTINGS_FILENAME)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum AppearanceMode {
    #[default]
    Auto,
    Light,
    Dark,
}

impl AppearanceMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Theme Default",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }

    pub fn as_cfg_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn from_cfg_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::Auto,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::Light,
            Self::Light => Self::Dark,
            Self::Dark => Self::Auto,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Auto => Self::Dark,
            Self::Light => Self::Auto,
            Self::Dark => Self::Light,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ClockFormat {
    #[default]
    Auto,
    Hour12,
    Hour24,
}

impl ClockFormat {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "NextUI Default",
            Self::Hour12 => "12-Hour",
            Self::Hour24 => "24-Hour",
        }
    }

    pub fn as_cfg_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Hour12 => "12h",
            Self::Hour24 => "24h",
        }
    }

    pub fn from_cfg_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "12h" | "12" => Self::Hour12,
            "24h" | "24" => Self::Hour24,
            _ => Self::Auto,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::Hour12,
            Self::Hour12 => Self::Hour24,
            Self::Hour24 => Self::Auto,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Auto => Self::Hour24,
            Self::Hour12 => Self::Auto,
            Self::Hour24 => Self::Hour12,
        }
    }

    pub fn resolve_is_24h(self, nextui_clock_24h: Option<bool>) -> bool {
        match self {
            Self::Auto => nextui_clock_24h.unwrap_or(DEFAULT_NEXTUI_CLOCK_24H),
            Self::Hour12 => false,
            Self::Hour24 => true,
        }
    }
}

pub fn read_nextui_clock_24h(path: &Path) -> Option<bool> {
    let raw = fs::read_to_string(path).ok()?;
    parse_nextui_clock_24h(&raw)
}

pub fn parse_nextui_clock_24h(raw: &str) -> Option<bool> {
    let mut resolved = None;
    for line in raw.lines() {
        let trimmed = line.trim();
        if is_ignorable_setting_line(trimmed) {
            continue;
        }
        let Some((key, val)) = trimmed.split_once('=') else {
            continue;
        };
        if !key.trim().eq_ignore_ascii_case(NEXTUI_CLOCK_24H_KEY) {
            continue;
        }
        if let Some(flag) = parse_setting_bool(val.trim()) {
            resolved = Some(flag);
        }
    }
    resolved
}

fn is_ignorable_setting_line(trimmed: &str) -> bool {
    trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';')
}

const DEFAULT_RESUME_SLOT: i32 = 0;
const MAX_RESUME_SLOT: i32 = 9;

pub fn resolve_resume_slot(paths: &NextUiPaths, emu_tag: &str, rom_path: &Path) -> i32 {
    let Some(rom_name) = rom_path.file_name().and_then(|s| s.to_str()) else {
        return DEFAULT_RESUME_SLOT;
    };
    if emu_tag.is_empty() || rom_name.is_empty() {
        return DEFAULT_RESUME_SLOT;
    }
    let slot_path = paths
        .shared_userdata
        .join(".minui")
        .join(emu_tag)
        .join(format!("{rom_name}.txt"));
    let Ok(raw) = fs::read_to_string(slot_path) else {
        return DEFAULT_RESUME_SLOT;
    };
    match raw.trim().parse::<i32>() {
        Ok(slot) if (DEFAULT_RESUME_SLOT..=MAX_RESUME_SLOT).contains(&slot) => slot,
        _ => DEFAULT_RESUME_SLOT,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserConfig {
    pub collection: String,
    pub theme: String,
    pub appearance: AppearanceMode,
    pub clock_format: ClockFormat,
    pub last_game: String,
    pub sfx_enabled: bool,
    pub disable_emu_menus: bool,
    pub simple_mode: bool,
    pub auto_resume: bool,
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            collection: "Slotlike".to_string(),
            theme: "single-zen".to_string(),
            appearance: AppearanceMode::Auto,
            clock_format: ClockFormat::Auto,
            last_game: String::new(),
            sfx_enabled: true,
            disable_emu_menus: true,
            simple_mode: false,
            auto_resume: true,
        }
    }
}

pub(crate) fn parse_ini_str(raw: &str) -> Result<ini::Ini, ini::ParseError> {
    ini::Ini::load_from_str_opt(
        raw,
        ini::ParseOption {
            enabled_quote: false,
            enabled_escape: false,
            ..ini::ParseOption::default()
        },
    )
}

impl UserConfig {
    pub fn load(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        let Ok(parsed) = parse_ini_str(&raw) else {
            return Self::default();
        };
        Self::from_ini(&parsed)
    }

    fn from_ini(parsed: &ini::Ini) -> Self {
        let mut cfg = Self::default();
        let mut saw_disable_emu_menus = false;
        let mut legacy_pure_slot: Option<bool> = None;
        for (_, section) in parsed.iter() {
            for (raw_key, raw_val) in section.iter() {
                let k = raw_key.trim();
                let v = raw_val.trim();
                match k {
                    "collection" if !v.is_empty() => cfg.collection = v.to_string(),
                    "theme" if !v.is_empty() => cfg.theme = v.to_string(),
                    "appearance" => cfg.appearance = AppearanceMode::from_cfg_str(v),
                    "clock_format" => cfg.clock_format = ClockFormat::from_cfg_str(v),
                    "last_game" => cfg.last_game = v.to_string(),
                    "sfx_enabled" => cfg.sfx_enabled = parse_bool(v, true),
                    "disable_emu_menus" => {
                        cfg.disable_emu_menus = parse_bool(v, true);
                        saw_disable_emu_menus = true;
                    }
                    "pure_slot_mode" => {
                        legacy_pure_slot = Some(parse_bool(v, true));
                    }
                    "simple_mode" => cfg.simple_mode = parse_bool(v, false),
                    "auto_resume" => cfg.auto_resume = parse_bool(v, true),
                    _ => {}
                }
            }
        }
        if !saw_disable_emu_menus {
            if let Some(legacy) = legacy_pure_slot {
                cfg.disable_emu_menus = legacy;
            }
        }
        cfg
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut doc = ini::Ini::new();
        doc.with_section(None::<String>)
            .set("collection", sanitize_cfg_value(&self.collection))
            .set("theme", sanitize_cfg_value(&self.theme))
            .set("appearance", self.appearance.as_cfg_str())
            .set("clock_format", self.clock_format.as_cfg_str())
            .set("last_game", sanitize_cfg_value(&self.last_game))
            .set("sfx_enabled", bool_flag(self.sfx_enabled))
            .set("disable_emu_menus", bool_flag(self.disable_emu_menus))
            .set("simple_mode", bool_flag(self.simple_mode))
            .set("auto_resume", bool_flag(self.auto_resume));

        let mut buf = Vec::new();
        doc.write_to_opt(
            &mut buf,
            ini::WriteOption {
                escape_policy: ini::EscapePolicy::Nothing,
                ..ini::WriteOption::default()
            },
        )?;
        fs::write(path, buf)
    }
}

fn bool_flag(v: bool) -> &'static str {
    if v {
        "1"
    } else {
        "0"
    }
}

#[derive(Clone, Debug)]
pub struct CliOptions {
    pub sdcard_override: Option<PathBuf>,
    pub pak_dir_override: Option<PathBuf>,
    pub size_override: Option<(i32, i32)>,
    pub returned: bool,
    pub check_failsafe: bool,
    pub mock_emus: bool,
    pub preview: bool,
    pub render_samples: Option<PathBuf>,
    pub render_themes: Option<PathBuf>,
    pub render_consoles: Option<PathBuf>,
}

impl CliOptions {
    pub fn parse_env() -> Result<Self, String> {
        Self::parse_with_parser(lexopt::Parser::from_env())
    }

    pub fn parse<I>(args: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = String>,
    {
        Self::parse_with_parser(lexopt::Parser::from_iter(args))
    }

    fn parse_with_parser(mut parser: lexopt::Parser) -> Result<Self, String> {
        use lexopt::prelude::*;

        let mut opts = Self {
            sdcard_override: None,
            pak_dir_override: None,
            size_override: None,
            returned: false,
            check_failsafe: false,
            mock_emus: false,
            preview: false,
            render_samples: None,
            render_themes: None,
            render_consoles: None,
        };
        while let Some(arg) = parser.next().map_err(|e| e.to_string())? {
            match arg {
                Long("sdcard") => {
                    let val = parser
                        .value()
                        .map_err(|_| "--sdcard requires a path".to_string())?;
                    opts.sdcard_override = Some(PathBuf::from(val));
                }
                Long("pak-dir") => {
                    let val = parser
                        .value()
                        .map_err(|_| "--pak-dir requires a path".to_string())?;
                    opts.pak_dir_override = Some(PathBuf::from(val));
                }
                Long("size") => {
                    let val = parser
                        .value()
                        .map_err(|_| "--size requires WxH".to_string())?
                        .string()
                        .map_err(|e| e.to_string())?;
                    opts.size_override = Some(parse_size(&val)?);
                }
                Long("returned") => opts.returned = true,
                Long("check-failsafe") => opts.check_failsafe = true,
                Long("mock-emus") => opts.mock_emus = true,
                Long("preview") => opts.preview = true,
                Long("render-samples") => {
                    let val = parser
                        .value()
                        .map_err(|_| "--render-samples requires a directory".to_string())?;
                    opts.render_samples = Some(PathBuf::from(val));
                }
                Long("render-themes") => {
                    let val = parser
                        .value()
                        .map_err(|_| "--render-themes requires a directory".to_string())?;
                    opts.render_themes = Some(PathBuf::from(val));
                }
                Long("render-consoles") => {
                    let val = parser
                        .value()
                        .map_err(|_| "--render-consoles requires a directory".to_string())?;
                    opts.render_consoles = Some(PathBuf::from(val));
                }
                other => return Err(format!("unknown argument: {}", other.unexpected())),
            }
        }
        Ok(opts)
    }
}

pub fn detect_resolution(
    platform: &str,
    device: &str,
    override_size: Option<(i32, i32)>,
) -> (i32, i32) {
    if let Some((w, h)) = override_size {
        return (w.max(320), h.max(240));
    }
    match device {
        "rg34xx" | "rg34xxsp" | "rgsp" => (WIDE_HANDHELD_WIDTH, DEFAULT_HEIGHT),
        "rgcubexx" => (SQUARE_HANDHELD_SIZE, SQUARE_HANDHELD_SIZE),
        "brick" | "brickpro" => (BRICK_WIDTH, BRICK_HEIGHT),
        "smartpro" => (SMARTPRO_WIDTH, SMARTPRO_HEIGHT),
        _ if matches!(platform, "tg5040" | "tg5050") => (SMARTPRO_WIDTH, SMARTPRO_HEIGHT),
        _ => (DEFAULT_WIDTH, DEFAULT_HEIGHT),
    }
}

fn env_nonempty(name: &str) -> Option<String> {
    env::var(name)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn env_path(name: &str) -> Option<PathBuf> {
    env_nonempty(name).map(PathBuf::from)
}

fn parse_bool(raw: &str, default: bool) -> bool {
    match raw.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => true,
        "0" | "false" | "no" | "off" => false,
        _ => default,
    }
}

// NextUI parses minuisettings.txt flags with sscanf("%i"), so any non-zero integer is true.
fn parse_setting_bool(raw: &str) -> Option<bool> {
    match raw.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => raw.parse::<i32>().ok().map(|n| n != 0),
    }
}

fn sanitize_cfg_value(val: &str) -> String {
    val.replace(['\r', '\n'], " ")
}

fn parse_size(raw: &str) -> Result<(i32, i32), String> {
    let lower = raw.to_ascii_lowercase();
    let (w_str, h_str) = lower
        .split_once('x')
        .ok_or_else(|| format!("invalid --size '{raw}', expected WxH"))?;
    let w: i32 = w_str
        .parse()
        .map_err(|_| format!("invalid width in --size '{raw}'"))?;
    let h: i32 = h_str
        .parse()
        .map_err(|_| format!("invalid height in --size '{raw}'"))?;
    if w <= 0 || h <= 0 {
        return Err(format!("--size dimensions must be positive: '{raw}'"));
    }
    Ok((w, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_cfg_path(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("slotlike-cfg-{label}-{nanos}.cfg"))
    }

    #[test]
    fn user_config_handles_comments_unknown_keys_quotes_and_legacy_migration() {
        let path = temp_cfg_path("parse");
        let raw = "\
# Leading comment\n\
; Semicolon comment\n\
collection=Favorites\n\
theme=editorial-ink\n\
appearance=dark\n\
clock_format=12h\n\
last_game=GB/Legend of Zelda, The - Link's Awakening (USA).gb\n\
sfx_enabled=0\n\
pure_slot_mode=0\n\
unknown_future_key=ignored_value\n\
simple_mode=true\n\
auto_resume=off\n";
        fs::write(&path, raw).unwrap();

        let loaded = UserConfig::load(&path);
        assert_eq!(loaded.collection, "Favorites");
        assert_eq!(loaded.theme, "editorial-ink");
        assert_eq!(loaded.appearance, AppearanceMode::Dark);
        assert_eq!(loaded.clock_format, ClockFormat::Hour12);
        assert_eq!(
            loaded.last_game,
            "GB/Legend of Zelda, The - Link's Awakening (USA).gb"
        );
        assert!(!loaded.sfx_enabled);
        assert!(!loaded.disable_emu_menus);
        assert!(loaded.simple_mode);
        assert!(!loaded.auto_resume);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn user_config_roundtrips_save_and_load_with_special_chars() {
        let path = temp_cfg_path("roundtrip");
        let original = UserConfig {
            collection: "My #1 Picks".to_string(),
            theme: "hifi-geometric".to_string(),
            appearance: AppearanceMode::Light,
            clock_format: ClockFormat::Hour12,
            last_game: "GBA/Mario & Luigi - Superstar Saga\\Rev 'A'.gba".to_string(),
            sfx_enabled: false,
            disable_emu_menus: false,
            simple_mode: true,
            auto_resume: false,
        };
        original.save(&path).unwrap();
        let reloaded = UserConfig::load(&path);
        assert_eq!(reloaded, original);

        let _ = fs::remove_file(&path);
    }
}
