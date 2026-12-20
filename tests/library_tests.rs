use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use nextui_slotlike::boot_hook;
use nextui_slotlike::config::{CliOptions, NextUiPaths, UserConfig};
use nextui_slotlike::library::{
    add_to_collection, bump_recent, clean_display_title, list_rom_systems, load_collection,
    load_recents, parse_system_folder, remove_from_collection, reorder_collection, resolve_boxart,
    scan_system_games, try_consume_auto_resume, write_launch_cmd_to, MAX_RECENTS,
};
use nextui_slotlike::preview;

struct TempSd {
    root: PathBuf,
}

impl TempSd {
    fn new(name: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!(
            "slotlike_test_{name}_{}_{}",
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    fn paths(&self) -> NextUiPaths {
        let sdcard = self.root.clone();
        NextUiPaths {
            roms: sdcard.join("Roms"),
            system: sdcard.join(".system/h700"),
            userdata: sdcard.join(".userdata/h700"),
            shared_userdata: sdcard.join(".userdata/shared"),
            platform: "h700".to_string(),
            device: "rg35xxplus".to_string(),
            pak_dir: sdcard.join("Tools/h700/Slotlike.pak"),
            sdcard,
        }
    }

    fn touch(&self, rel: &str, contents: &[u8]) -> PathBuf {
        let p = self.root.join(rel);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&p, contents).unwrap();
        p
    }
}

impl Drop for TempSd {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn parses_tags_and_cleans_titles() {
    assert_eq!(
        parse_system_folder("01) Game Boy (GB)"),
        Some(("Game Boy".to_string(), "GB".to_string()))
    );
    assert_eq!(
        parse_system_folder("Sony PlayStation (PS)"),
        Some(("Sony PlayStation".to_string(), "PS".to_string()))
    );
    assert_eq!(parse_system_folder("NoTagFolder"), None);

    assert_eq!(
        clean_display_title("Super Metroid (Japan, USA) [!].sfc"),
        "Super Metroid"
    );
    assert_eq!(clean_display_title("Tetris (World).gb"), "Tetris");
}

#[test]
fn loads_curated_collection_with_m3u_map_and_boxart() {
    let sd = TempSd::new("collection");
    let paths = sd.paths();

    let sd_gb_emu = sd.touch("Emus/h700/GB.pak/launch.sh", b"#!/bin/sh\n");
    let sys_ps_emu = sd.touch(".system/h700/paks/Emus/PS.pak/launch.sh", b"#!/bin/sh\n");

    sd.touch("Roms/01) Game Boy (GB)/Links Awakening.gb", b"rom");
    let gb_art = sd.touch("Roms/01) Game Boy (GB)/.media/Links Awakening.png", b"png");
    sd.touch(
        "Roms/01) Game Boy (GB)/map.txt",
        b"Links Awakening.gb\tLink's Awakening DX\n",
    );

    let m3u_direct = sd.touch("Roms/02) PlayStation (PS)/Tekken 3.m3u", b"Tekken 3.chd\n");
    sd.touch("Roms/02) PlayStation (PS)/Tekken 3.chd", b"chd");

    let m3u_sub = sd.touch(
        "Roms/02) PlayStation (PS)/Final Fantasy VII/Final Fantasy VII.m3u",
        b"Disc 1.chd\nDisc 2.chd\n",
    );
    sd.touch(
        "Roms/02) PlayStation (PS)/Final Fantasy VII/Disc 1.chd",
        b"chd",
    );
    let ff7_art = sd.touch(
        "Roms/02) PlayStation (PS)/.media/Final Fantasy VII.png",
        b"png",
    );

    // Missing ROM and missing emulator entries should be skipped cleanly
    sd.touch("Roms/03) Atari Lynx (LYNX)/Chips.lnx", b"rom");
    sd.touch(
        "Collections/Slotlike.txt",
        b"# Curated shelf\n\
          /Roms/02) PlayStation (PS)/Final Fantasy VII\n\
          /Roms/01) Game Boy (GB)/Links Awakening.gb\n\
          /Roms/02) PlayStation (PS)/Tekken 3.m3u\n\
          /Roms/01) Game Boy (GB)/Links Awakening.gb\n\
          /Roms/01) Game Boy (GB)/DoesNotExist.gb\n\
          /Roms/03) Atari Lynx (LYNX)/Chips.lnx\n",
    );

    let shelf = load_collection(&paths, "Slotlike", false);
    assert_eq!(shelf.name, "Slotlike");
    assert_eq!(shelf.games.len(), 3);

    assert_eq!(shelf.games[0].title, "Final Fantasy VII");
    assert_eq!(shelf.games[0].rom_path, m3u_sub);
    assert_eq!(shelf.games[0].emu_path, sys_ps_emu);
    assert_eq!(shelf.games[0].boxart_path, Some(ff7_art));

    assert_eq!(shelf.games[1].title, "Link's Awakening DX");
    assert_eq!(shelf.games[1].emu_path, sd_gb_emu);
    assert_eq!(shelf.games[1].boxart_path, Some(gb_art));

    assert_eq!(shelf.games[2].title, "Tekken 3");
    assert_eq!(shelf.games[2].rom_path, m3u_direct);
}

#[test]
fn add_and_remove_collection_entries_preserve_order() {
    let sd = TempSd::new("col_edit");
    let paths = sd.paths();
    let col_path = paths.collection_path("Slotlike");

    assert!(add_to_collection(&col_path, "/Roms/GB/Tetris.gb").unwrap());
    assert!(!add_to_collection(&col_path, "/Roms/GB/Tetris.gb").unwrap());
    assert!(add_to_collection(&col_path, "/Roms/GBA/Metroid.gba").unwrap());

    let raw = fs::read_to_string(&col_path).unwrap();
    assert_eq!(raw, "/Roms/GB/Tetris.gb\n/Roms/GBA/Metroid.gba\n");

    assert!(remove_from_collection(&col_path, "/Roms/GB/Tetris.gb").unwrap());
    assert!(!remove_from_collection(&col_path, "/Roms/GB/Tetris.gb").unwrap());

    let raw_after = fs::read_to_string(&col_path).unwrap();
    assert_eq!(raw_after, "/Roms/GBA/Metroid.gba\n");
}

#[test]
fn reorder_collection_preserves_comments_aliases_unmatched_and_subfolders() {
    let sd = TempSd::new("col_reorder");
    let paths = sd.paths();

    sd.touch("Emus/h700/GB.pak/launch.sh", b"#!/bin/sh\n");
    sd.touch("Emus/h700/PS.pak/launch.sh", b"#!/bin/sh\n");

    sd.touch("Roms/01) Game Boy (GB)/Tetris.gb", b"rom");
    sd.touch("Roms/01) Game Boy (GB)/Links Awakening.gb", b"rom");
    sd.touch(
        "Roms/02) PlayStation (PS)/Final Fantasy VII/Final Fantasy VII.m3u",
        b"Disc 1.chd\n",
    );
    sd.touch(
        "Roms/02) PlayStation (PS)/Final Fantasy VII/Disc 1.chd",
        b"chd",
    );

    let col_path = sd.touch(
        "Collections/Slotlike.txt",
        b"# Curated shelf\n\
          \n\
          /Roms/02) PlayStation (PS)/Final Fantasy VII\n\
          /Roms/01) Game Boy (GB)/Tetris.gb\tTetris DX Custom\n\
          /Roms/01) Game Boy (GB)/DoesNotExist.gb\n\
          /Roms/01) Game Boy (GB)/Links Awakening.gb\n",
    );

    let new_order = [
        "/Roms/01) Game Boy (GB)/Links Awakening.gb",
        "/Roms/02) PlayStation (PS)/Final Fantasy VII/Final Fantasy VII.m3u",
        "/Roms/01) Game Boy (GB)/Tetris.gb",
    ];
    assert!(reorder_collection(&col_path, &new_order).unwrap());

    let raw_after = fs::read_to_string(&col_path).unwrap();
    assert_eq!(
        raw_after,
        "# Curated shelf\n\
         \n\
         /Roms/01) Game Boy (GB)/Links Awakening.gb\n\
         /Roms/02) PlayStation (PS)/Final Fantasy VII\n\
         /Roms/01) Game Boy (GB)/DoesNotExist.gb\n\
         /Roms/01) Game Boy (GB)/Tetris.gb\tTetris DX Custom\n"
    );

    let shelf = load_collection(&paths, "Slotlike", false);
    let titles: Vec<&str> = shelf.games.iter().map(|g| g.title.as_str()).collect();
    assert_eq!(
        titles,
        vec!["Links Awakening", "Final Fantasy VII", "Tetris DX Custom"]
    );

    assert!(!reorder_collection(&col_path, &new_order).unwrap());
}

#[test]
fn lists_rom_systems_and_scans_single_system_on_demand() {
    let sd = TempSd::new("picker");
    let paths = sd.paths();

    let sd_gb_emu = sd.touch("Emus/h700/GB.pak/launch.sh", b"#!/bin/sh\n");
    let sys_ps_emu = sd.touch(".system/h700/paks/Emus/PS.pak/launch.sh", b"#!/bin/sh\n");

    sd.touch("Roms/01) Game Boy (GB)/Tetris (World).gb", b"rom");
    sd.touch("Roms/01) Game Boy (GB)/Secret Debug.gb", b"rom");
    sd.touch("Roms/01) Game Boy (GB)/Links Awakening.gb", b"rom");
    sd.touch("Roms/01) Game Boy (GB)/.hidden.gb", b"rom");
    sd.touch(
        "Roms/01) Game Boy (GB)/map.txt",
        b"Links Awakening.gb\tLink's Awakening DX\nSecret Debug.gb\t.hidden_entry\n",
    );

    sd.touch(
        "Roms/02) PlayStation (PS)/Final Fantasy VII/Final Fantasy VII.m3u",
        b"Disc 1.chd\nDisc 2.chd\n",
    );
    sd.touch(
        "Roms/02) PlayStation (PS)/Final Fantasy VII/Disc 1.chd",
        b"chd",
    );
    sd.touch(
        "Roms/02) PlayStation (PS)/Final Fantasy VII/Disc 2.chd",
        b"chd",
    );
    sd.touch(
        "Roms/02) PlayStation (PS)/Ridge Racer.cue",
        b"FILE \"Ridge Racer.bin\" BINARY\n",
    );
    sd.touch("Roms/02) PlayStation (PS)/Ridge Racer.bin", b"bin");

    // No emulator for LYNX -> should be excluded from picker systems
    sd.touch("Roms/03) Atari Lynx (LYNX)/Chips Challenge.lnx", b"rom");

    // Empty and metadata-only folders with valid emulators should also be excluded
    sd.touch("Emus/h700/SNES.pak/launch.sh", b"#!/bin/sh\n");
    fs::create_dir_all(sd.root.join("Roms/04) Super Nintendo (SNES)")).unwrap();

    sd.touch("Emus/h700/GBA.pak/launch.sh", b"#!/bin/sh\n");
    sd.touch("Roms/05) Game Boy Advance (GBA)/.media/art.png", b"png");
    sd.touch("Roms/05) Game Boy Advance (GBA)/.hidden.gba", b"rom");
    sd.touch("Roms/05) Game Boy Advance (GBA)/readme.txt", b"info");
    sd.touch("Roms/05) Game Boy Advance (GBA)/map.txt", b"a\tb\n");
    sd.touch(
        "Roms/05) Game Boy Advance (GBA)/miyoogamelist.xml",
        b"<gameList/>",
    );

    let systems = list_rom_systems(&paths, false);
    assert_eq!(systems.len(), 2);
    assert_eq!(systems[0].name, "Game Boy");
    assert_eq!(systems[0].tag, "GB");
    assert_eq!(systems[0].emu_path, sd_gb_emu);
    assert_eq!(systems[1].name, "PlayStation");
    assert_eq!(systems[1].tag, "PS");
    assert_eq!(systems[1].emu_path, sys_ps_emu);

    let gb_games = scan_system_games(&paths, &systems[0]);
    assert_eq!(gb_games.len(), 2);
    assert_eq!(gb_games[0].title, "Link's Awakening DX");
    assert_eq!(gb_games[1].title, "Tetris");

    let ps_games = scan_system_games(&paths, &systems[1]);
    assert_eq!(ps_games.len(), 2);
    assert_eq!(ps_games[0].title, "Final Fantasy VII");
    assert_eq!(ps_games[1].title, "Ridge Racer");
}

#[test]
fn large_library_scan_skips_boxart_probes_and_sorts_cleanly() {
    let sd = TempSd::new("large_lib");
    let paths = sd.paths();
    sd.touch("Emus/h700/GBA.pak/launch.sh", b"#!/bin/sh\n");

    let mut collection_body = String::new();
    for idx in 1..=3500usize {
        let name = if idx == 42 {
            "Advance Wars (EU).gba".to_string()
        } else if idx == 43 {
            "Advance Wars (USA).gba".to_string()
        } else {
            format!("Game {idx:04} (USA).gba")
        };
        sd.touch(&format!("Roms/Game Boy Advance (GBA)/{name}"), b"rom");
        if idx == 1 || idx == 3500 {
            collection_body.push_str(&format!("/Roms/Game Boy Advance (GBA)/{name}\n"));
        }
    }
    let expected_first_art = sd.touch(
        "Roms/Game Boy Advance (GBA)/.media/Game 0001 (USA).png",
        b"art1",
    );
    let expected_last_art = sd.touch(
        "Roms/Game Boy Advance (GBA)/.media/Game 3500 (USA).png",
        b"art2",
    );
    sd.touch("Collections/Slotlike.txt", collection_body.as_bytes());

    let started = std::time::Instant::now();
    let systems = list_rom_systems(&paths, false);
    assert_eq!(systems.len(), 1);
    let games = scan_system_games(&paths, &systems[0]);
    let tags = nextui_slotlike::library::picker_disambiguation_tags(&games);
    let elapsed = started.elapsed();
    eprintln!("large_library_scan (3500 ROMs): {elapsed:?}");

    assert_eq!(games.len(), 3500);
    assert_eq!(tags.len(), 3500);
    assert!(games.iter().all(|g| g.boxart_path.is_none()));
    assert_eq!(games[0].title, "Advance Wars");
    assert_eq!(games[1].title, "Advance Wars");
    assert_eq!(tags[0].as_deref(), Some("(EU)"));
    assert_eq!(tags[1].as_deref(), Some("(USA)"));
    assert_eq!(games[3499].title, "Game 3500");
    assert!(
        elapsed.as_secs_f32() < 3.0,
        "3500-game scan took {:?}",
        elapsed
    );

    let shelf = load_collection(&paths, "Slotlike", false);
    assert_eq!(shelf.games.len(), 2);
    assert_eq!(shelf.games[0].boxart_path, Some(expected_first_art));
    assert_eq!(shelf.games[1].boxart_path, Some(expected_last_art));
}

#[test]
fn resolves_boxart_in_priority_order() {
    let sd = TempSd::new("boxart");
    let rom = sd.touch("Roms/Game Boy (GB)/Mario.gb", b"rom");
    let imgs = sd.touch("Roms/Game Boy (GB)/Imgs/Mario.png", b"png");
    assert_eq!(resolve_boxart(&rom, None), Some(imgs));

    let full_png = sd.touch("Roms/Game Boy (GB)/.media/Mario.gb.png", b"png");
    assert_eq!(resolve_boxart(&rom, None), Some(full_png));

    let jpg = sd.touch("Roms/Game Boy (GB)/.media/Mario.jpg", b"jpg");
    assert_eq!(resolve_boxart(&rom, None), Some(jpg));

    let png = sd.touch("Roms/Game Boy (GB)/.media/Mario.png", b"png");
    assert_eq!(resolve_boxart(&rom, None), Some(png));

    let full_cover_png = sd.touch("Roms/Game Boy (GB)/.media/Mario.gb.cover.png", b"png");
    assert_eq!(resolve_boxart(&rom, None), Some(full_cover_png));

    let cover_jpg = sd.touch("Roms/Game Boy (GB)/.media/Mario.cover.jpg", b"jpg");
    assert_eq!(resolve_boxart(&rom, None), Some(cover_jpg));

    let cover_png = sd.touch("Roms/Game Boy (GB)/.media/Mario.cover.png", b"png");
    assert_eq!(resolve_boxart(&rom, None), Some(cover_png));
}

#[test]
fn recents_launch_quoting_and_config_roundtrip_work() {
    let sd = TempSd::new("state");
    let paths = sd.paths();

    sd.touch("Emus/h700/GBA.pak/launch.sh", b"#!/bin/sh\n");
    let rom = sd.touch("Roms/Game Boy Advance (GBA)/Kirby's Dream.gba", b"rom");
    add_to_collection(
        &paths.collection_path("Slotlike"),
        "/Roms/Game Boy Advance (GBA)/Kirby's Dream.gba",
    )
    .unwrap();

    for i in 0..30 {
        bump_recent(
            &paths.recent_path(),
            &format!("/Roms/GBA/Game{i}.gba"),
            None,
        )
        .unwrap();
    }
    let recents = load_recents(&paths.recent_path());
    assert_eq!(recents.len(), MAX_RECENTS);
    assert_eq!(recents[0].rel_path, "/Roms/GBA/Game29.gba");

    fs::remove_file(paths.recent_path()).unwrap();
    let shelf = load_collection(&paths, "Slotlike", false);
    assert_eq!(shelf.games.len(), 1);
    let game = &shelf.games[0];
    assert_eq!(game.rom_path, rom);

    let next_file = sd.root.join("tmp_next");
    write_launch_cmd_to(&next_file, &paths, game).unwrap();
    let cmd = fs::read_to_string(&next_file).unwrap();
    assert!(cmd.contains("Kirby'\\''s Dream.gba"));

    let recent_after = load_recents(&paths.recent_path());
    assert_eq!(recent_after.len(), 1);
    assert_eq!(recent_after[0].rel_path, game.rel_path);

    use nextui_slotlike::config::AppearanceMode;
    let cfg = UserConfig {
        collection: "Favorites".to_string(),
        theme: "editorial-ink".to_string(),
        appearance: AppearanceMode::Dark,
        last_game: game.rel_path.clone(),
        sfx_enabled: false,
        disable_emu_menus: false,
        simple_mode: true,
        auto_resume: false,
    };
    cfg.save(&paths.config_path()).unwrap();
    let loaded = UserConfig::load(&paths.config_path());
    assert_eq!(loaded, cfg);
    assert_eq!(UserConfig::default().theme, "single-zen");
    assert_eq!(UserConfig::default().appearance, AppearanceMode::Auto);
    assert!(UserConfig::default().disable_emu_menus);
    assert!(!UserConfig::default().simple_mode);
    assert!(UserConfig::default().auto_resume);
}

#[test]
fn disable_emu_menus_and_simple_mode_roundtrip_and_migrate_legacy_key() {
    let sd = TempSd::new("split_menu_simple");
    let cfg_path = sd.paths().config_path();

    let defaults = UserConfig::load(&cfg_path);
    assert!(defaults.disable_emu_menus);
    assert!(!defaults.simple_mode);

    let mut cfg = UserConfig {
        disable_emu_menus: false,
        simple_mode: true,
        ..Default::default()
    };
    cfg.save(&cfg_path).unwrap();
    let raw = fs::read_to_string(&cfg_path).unwrap();
    assert!(raw.contains("disable_emu_menus=0\n"));
    assert!(raw.contains("simple_mode=1\n"));
    let reloaded = UserConfig::load(&cfg_path);
    assert!(!reloaded.disable_emu_menus);
    assert!(reloaded.simple_mode);

    cfg.disable_emu_menus = true;
    cfg.simple_mode = false;
    cfg.save(&cfg_path).unwrap();
    let reloaded2 = UserConfig::load(&cfg_path);
    assert!(reloaded2.disable_emu_menus);
    assert!(!reloaded2.simple_mode);

    fs::write(&cfg_path, "pure_slot_mode=0\n").unwrap();
    let migrated = UserConfig::load(&cfg_path);
    assert!(!migrated.disable_emu_menus);
    assert!(!migrated.simple_mode);

    fs::write(&cfg_path, "pure_slot_mode=0\ndisable_emu_menus=1\n").unwrap();
    assert!(UserConfig::load(&cfg_path).disable_emu_menus);
}

#[test]
fn resolve_resume_slot_reads_minui_slot_and_falls_back_to_zero() {
    use nextui_slotlike::config::resolve_resume_slot;

    let sd = TempSd::new("resume_slot");
    let paths = sd.paths();
    let rom_path = paths.sdcard.join("Roms/GBA/Minish Cap.gba");
    let slot_dir = paths.shared_userdata.join(".minui").join("GBA");
    fs::create_dir_all(&slot_dir).unwrap();
    let slot_file = slot_dir.join("Minish Cap.gba.txt");

    assert_eq!(resolve_resume_slot(&paths, "GBA", &rom_path), 0);

    fs::write(&slot_file, "4\n").unwrap();
    assert_eq!(resolve_resume_slot(&paths, "GBA", &rom_path), 4);

    fs::write(&slot_file, "9\n").unwrap();
    assert_eq!(resolve_resume_slot(&paths, "GBA", &rom_path), 9);

    fs::write(&slot_file, "invalid\n").unwrap();
    assert_eq!(resolve_resume_slot(&paths, "GBA", &rom_path), 0);

    fs::write(&slot_file, "12\n").unwrap();
    assert_eq!(resolve_resume_slot(&paths, "GBA", &rom_path), 0);

    fs::write(&slot_file, "-1\n").unwrap();
    assert_eq!(resolve_resume_slot(&paths, "GBA", &rom_path), 0);
}

#[test]
fn auto_resume_consumes_slot9_and_handles_missing_and_stale_files() {
    use nextui_slotlike::library::{try_consume_auto_resume, AUTO_RESUME_SLOT};

    let sd = TempSd::new("auto_resume");
    let paths = sd.paths();
    let next_path = sd.root.join("next");
    let resume_slot_path = sd.root.join("resume_slot.txt");
    let ar_path = paths.auto_resume_path();

    assert!(!try_consume_auto_resume(
        &paths,
        &next_path,
        &resume_slot_path,
        true
    ));

    let direct_rom = paths.roms.join("Game Boy Advance (GBA)/Minish Cap.gba");
    fs::create_dir_all(direct_rom.parent().unwrap()).unwrap();
    fs::write(&direct_rom, b"rom").unwrap();
    fs::create_dir_all(ar_path.parent().unwrap()).unwrap();
    fs::write(&ar_path, "/Roms/Game Boy Advance (GBA)/Minish Cap.gba\n").unwrap();

    assert!(try_consume_auto_resume(
        &paths,
        &next_path,
        &resume_slot_path,
        true
    ));
    assert!(!ar_path.exists());
    assert_eq!(
        fs::read_to_string(&resume_slot_path).unwrap(),
        format!("{AUTO_RESUME_SLOT}\n")
    );
    let expected_emu = paths
        .sdcard
        .join("Emus")
        .join(&paths.platform)
        .join("GBA.pak/launch.sh");
    assert_eq!(
        fs::read_to_string(&next_path).unwrap(),
        format!("'{}' '{}'\n", expected_emu.display(), direct_rom.display())
    );

    let disc_rom = paths.roms.join("PlayStation (PS)/FF7/FF7 (Disc 2).chd");
    fs::create_dir_all(disc_rom.parent().unwrap()).unwrap();
    fs::write(&disc_rom, b"chd").unwrap();
    fs::write(&ar_path, "Roms/PlayStation (PS)/FF7/FF7 (Disc 2).chd\n").unwrap();

    assert!(try_consume_auto_resume(
        &paths,
        &next_path,
        &resume_slot_path,
        true
    ));
    assert!(!ar_path.exists());
    assert_eq!(
        fs::read_to_string(&resume_slot_path).unwrap(),
        format!("{AUTO_RESUME_SLOT}\n")
    );
    let expected_ps_emu = paths
        .sdcard
        .join("Emus")
        .join(&paths.platform)
        .join("PS.pak/launch.sh");
    assert_eq!(
        fs::read_to_string(&next_path).unwrap(),
        format!("'{}' '{}'\n", expected_ps_emu.display(), disc_rom.display())
    );

    fs::remove_file(&next_path).unwrap();
    fs::remove_file(&resume_slot_path).unwrap();
    fs::write(&ar_path, "/Roms/Game Boy Advance (GBA)/Missing.gba\n").unwrap();
    assert!(!try_consume_auto_resume(
        &paths,
        &next_path,
        &resume_slot_path,
        true
    ));
    assert!(!ar_path.exists());
    assert!(!next_path.exists());
    assert!(!resume_slot_path.exists());
}

#[test]
fn detect_resolution_covers_h700_and_tg5040_devices() {
    use nextui_slotlike::config::detect_resolution;

    assert_eq!(detect_resolution("tg5040", "brick", None), (1024, 768));
    assert_eq!(detect_resolution("tg5050", "brickpro", None), (1024, 768));
    assert_eq!(detect_resolution("tg5040", "smartpro", None), (1280, 720));
    assert_eq!(detect_resolution("tg5040", "", None), (1280, 720));
    assert_eq!(detect_resolution("h700", "rgsp", None), (720, 480));
    assert_eq!(detect_resolution("h700", "rgcubexx", None), (720, 720));
    assert_eq!(detect_resolution("h700", "", None), (640, 480));
    assert_eq!(
        detect_resolution("tg5040", "brick", Some((800, 600))),
        (800, 600)
    );
}

#[test]
fn input_profile_mappings_and_failsafe_codes_match_platform() {
    use nextui_slotlike::input::{
        failsafe_codes_for_profile, map_joy_button_for_profile, Action, InputProfile,
    };

    assert_eq!(InputProfile::from_platform("h700"), InputProfile::H700);
    assert_eq!(InputProfile::from_platform("tg5040"), InputProfile::Trimui);
    assert_eq!(InputProfile::from_platform("tg5050"), InputProfile::Trimui);

    assert_eq!(
        map_joy_button_for_profile(InputProfile::H700, 0),
        Some(Action::Confirm)
    );
    assert_eq!(
        map_joy_button_for_profile(InputProfile::H700, 1),
        Some(Action::Back)
    );
    assert_eq!(
        map_joy_button_for_profile(InputProfile::Trimui, 0),
        Some(Action::Back)
    );
    assert_eq!(
        map_joy_button_for_profile(InputProfile::Trimui, 1),
        Some(Action::Confirm)
    );
    assert_eq!(
        map_joy_button_for_profile(InputProfile::Trimui, 2),
        Some(Action::Favorite)
    );
    assert_eq!(
        map_joy_button_for_profile(InputProfile::Trimui, 3),
        Some(Action::Info)
    );
    assert_eq!(
        map_joy_button_for_profile(InputProfile::Trimui, 4),
        Some(Action::ShelfPrev)
    );
    assert_eq!(
        map_joy_button_for_profile(InputProfile::Trimui, 5),
        Some(Action::ShelfNext)
    );
    assert_eq!(
        map_joy_button_for_profile(InputProfile::Trimui, 6),
        Some(Action::Info)
    );
    assert_eq!(
        map_joy_button_for_profile(InputProfile::Trimui, 7),
        Some(Action::Menu)
    );
    assert_eq!(
        map_joy_button_for_profile(InputProfile::Trimui, 8),
        Some(Action::Menu)
    );

    assert_eq!(failsafe_codes_for_profile(InputProfile::H700), (305, 312));
    assert_eq!(failsafe_codes_for_profile(InputProfile::Trimui), (304, 316));
}

#[test]
fn boot_hook_enable_and_disable() {
    let sd = TempSd::new("hook");
    let paths = sd.paths();
    let pak_dir = Path::new("/mnt/SDCARD/Tools/h700/Slotlike.pak");

    assert!(!boot_hook::is_enabled(&paths));
    boot_hook::set_enabled(&paths, pak_dir, true).unwrap();
    assert!(boot_hook::is_enabled(&paths));

    let hook_path = paths.boot_hook_path();
    let content = fs::read_to_string(&hook_path).unwrap();
    assert_eq!(
        content,
        "#!/bin/sh\nexec '/mnt/SDCARD/Tools/h700/Slotlike.pak/launch.sh' --boot\n"
    );
    let mode = fs::metadata(&hook_path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o755);

    boot_hook::set_enabled(&paths, pak_dir, false).unwrap();
    assert!(!boot_hook::is_enabled(&paths));
    assert!(!paths.system.exists());
}

#[test]
fn m3u_launch_resolves_first_disc_and_keeps_m3u_recent() {
    let sd = TempSd::new("m3u_launch");
    let paths = sd.paths();

    let ps_emu = sd.touch(".system/h700/paks/Emus/PS.pak/launch.sh", b"#!/bin/sh\n");
    let m3u = sd.touch(
        "Roms/02) PlayStation (PS)/Final Fantasy VII/Final Fantasy VII.M3U",
        b"\r\n  #EXTM3U\r\n  Missing Disc.chd\r\n  Disc 1.chd  \r\nDisc 2.chd\r\n",
    );
    let disc1 = sd.touch(
        "Roms/02) PlayStation (PS)/Final Fantasy VII/Disc 1.chd",
        b"chd1",
    );
    sd.touch(
        "Roms/02) PlayStation (PS)/Final Fantasy VII/Disc 2.chd",
        b"chd2",
    );
    add_to_collection(
        &paths.collection_path("Slotlike"),
        "/Roms/02) PlayStation (PS)/Final Fantasy VII/Final Fantasy VII.M3U",
    )
    .unwrap();

    let shelf = load_collection(&paths, "Slotlike", false);
    assert_eq!(shelf.games.len(), 1);
    let game = &shelf.games[0];
    assert_eq!(game.rom_path, m3u);
    assert_eq!(
        game.rel_path,
        "/Roms/02) PlayStation (PS)/Final Fantasy VII/Final Fantasy VII.M3U"
    );

    let next_file = sd.root.join("tmp_next");
    write_launch_cmd_to(&next_file, &paths, game).unwrap();

    let cmd = fs::read_to_string(&next_file).unwrap();
    let expected_cmd = format!("'{}' '{}'\n", ps_emu.display(), disc1.display());
    assert_eq!(cmd, expected_cmd);

    let recents = load_recents(&paths.recent_path());
    assert_eq!(recents.len(), 1);
    assert_eq!(recents[0].rel_path, game.rel_path);
}

#[test]
fn loads_and_resumes_subfolder_m3u_with_parentheses_in_folder_name() {
    let sd = TempSd::new("m3u_parens_subfolder");
    let paths = sd.paths();

    let sys_ps_emu = sd.touch(".system/h700/paks/Emus/PS.pak/launch.sh", b"#!/bin/sh\n");

    let pe_m3u = sd.touch(
        "Roms/Sony PlayStation (PS)/Parasite Eve (USA)/Parasite Eve (USA).m3u",
        b"Parasite Eve (USA) (Disc 1).chd\nParasite Eve (USA) (Disc 2).chd\n",
    );
    sd.touch(
        "Roms/Sony PlayStation (PS)/Parasite Eve (USA)/Parasite Eve (USA) (Disc 1).chd",
        b"chd1",
    );
    sd.touch(
        "Roms/Sony PlayStation (PS)/Parasite Eve (USA)/Parasite Eve (USA) (Disc 2).chd",
        b"chd2",
    );
    let pe_art = sd.touch(
        "Roms/Sony PlayStation (PS)/.media/Parasite Eve (USA).png",
        b"png",
    );

    let pe2_m3u = sd.touch(
        "Roms/Sony PlayStation (PS)/Parasite Eve II (USA)/Parasite Eve II (USA).m3u",
        b"Parasite Eve II (USA) (Disc 1).chd\n",
    );
    sd.touch(
        "Roms/Sony PlayStation (PS)/Parasite Eve II (USA)/Parasite Eve II (USA) (Disc 1).chd",
        b"chd1",
    );

    sd.touch(
        "Collections/Slotlike.txt",
        b"/Roms/Sony PlayStation (PS)/Parasite Eve (USA)/Parasite Eve (USA).m3u\n\
          /Roms/Sony PlayStation (PS)/Parasite Eve II (USA)\n",
    );

    let shelf = load_collection(&paths, "Slotlike", false);
    assert_eq!(shelf.games.len(), 2);

    assert_eq!(shelf.games[0].system_tag, "PS");
    assert_eq!(shelf.games[0].emu_path, sys_ps_emu);
    assert_eq!(shelf.games[0].title, "Parasite Eve");
    assert_eq!(shelf.games[0].rom_path, pe_m3u);
    assert_eq!(shelf.games[0].boxart_path, Some(pe_art));

    assert_eq!(shelf.games[1].system_tag, "PS");
    assert_eq!(shelf.games[1].emu_path, sys_ps_emu);
    assert_eq!(shelf.games[1].title, "Parasite Eve II");
    assert_eq!(shelf.games[1].rom_path, pe2_m3u);

    fs::create_dir_all(paths.auto_resume_path().parent().unwrap()).unwrap();
    fs::write(
        paths.auto_resume_path(),
        "/Roms/Sony PlayStation (PS)/Parasite Eve (USA)/Parasite Eve (USA).m3u\n",
    )
    .unwrap();
    let next_file = sd.root.join("tmp_next");
    let resume_slot_file = sd.root.join("tmp_resume_slot");
    assert!(try_consume_auto_resume(
        &paths,
        &next_file,
        &resume_slot_file,
        false
    ));
    let cmd = fs::read_to_string(&next_file).unwrap();
    assert_eq!(
        cmd,
        format!("'{}' '{}'\n", sys_ps_emu.display(), pe_m3u.display())
    );
}

#[test]
fn preview_cli_and_library_provide_four_showcase_items() {
    let opts = CliOptions::parse(["slotlike", "--preview"].into_iter().map(String::from)).unwrap();
    assert!(opts.preview);

    let shelf = preview::build_preview_library();
    assert_eq!(shelf.name, "Slotlike");
    assert_eq!(shelf.games.len(), 4);

    assert_eq!(shelf.games[0].system_tag, "GBA");
    assert_eq!(shelf.games[0].title, "Metroid Fusion");
    let cart_art = shelf.games[0].boxart_path.as_ref().expect("cart art");
    assert!(cart_art.is_file());

    assert_eq!(shelf.games[1].system_tag, "PS");
    assert_eq!(shelf.games[1].title, "Castlevania: Symphony of the Night");
    let disc_art = shelf.games[1].boxart_path.as_ref().expect("disc art");
    assert!(disc_art.is_file());

    assert_eq!(shelf.games[2].system_tag, "GB");
    assert_eq!(shelf.games[2].title, "Tetris");
    assert!(shelf.games[2].boxart_path.is_none());

    assert_eq!(shelf.games[3].system_tag, "DC");
    assert_eq!(shelf.games[3].title, "Jet Set Radio");
    assert!(shelf.games[3].boxart_path.is_none());
}

#[test]
fn loads_four_builtin_folder_themes_and_user_asset_packs() {
    use nextui_slotlike::media_style::MediaShape;
    use nextui_slotlike::theme::{LayoutMode, ThemeRegistry};

    let sd = TempSd::new("themes");
    let paths = sd.paths();

    let builtin = ThemeRegistry::load(&paths);
    assert_eq!(builtin.len(), 4);
    assert_eq!(builtin.get(0).id, "single-zen");
    assert_eq!(builtin.get(0).layout, LayoutMode::SingleHero);
    assert_eq!(builtin.get(1).id, "editorial-ink");
    assert_eq!(builtin.get(1).layout, LayoutMode::EditorialInk);
    assert_eq!(builtin.get(2).id, "hifi-geometric");
    assert_eq!(builtin.get(2).layout, LayoutMode::HifiGeometric);
    assert_eq!(builtin.get(3).id, "card-fan");
    assert_eq!(builtin.get(3).layout, LayoutMode::CardFan);

    let pack_backdrop = sd.touch(
        ".userdata/h700/slotlike-themes/my-pack/backdrop.png",
        b"png",
    );
    let pack_back = sd.touch(
        ".userdata/h700/slotlike-themes/my-pack/console_back.png",
        b"png",
    );
    let pack_gba = sd.touch(
        ".userdata/h700/slotlike-themes/my-pack/media/gba.png",
        b"png",
    );
    sd.touch(
        ".userdata/h700/slotlike-themes/my-pack/theme.cfg",
        b"name=My Pack\nlayout=card_fan\nmedia.gba.label=0.12,0.18,0.76,0.62\n",
    );
    sd.touch(
        ".userdata/h700/slotlike-themes/editorial-ink.cfg",
        b"name=Editorial Ink Remix\nlayout=editorial_ink\n",
    );

    let loaded = ThemeRegistry::load(&paths);
    assert_eq!(loaded.len(), 5);

    let ink_idx = loaded.find_index("editorial-ink");
    assert_eq!(loaded.get(ink_idx).name, "Editorial Ink Remix");

    let pack_idx = loaded.find_index("my-pack");
    let pack = loaded.get(pack_idx);
    assert_eq!(pack.name, "My Pack");
    assert_eq!(pack.layout, LayoutMode::CardFan);
    assert_eq!(pack.backdrop_image_path(), Some(pack_backdrop));
    assert_eq!(pack.console_back_path(), Some(pack_back));
    assert_eq!(pack.console_front_path(), None);
    assert_eq!(
        pack.media_override_path("GBA", MediaShape::GameBoyAdvance),
        Some(pack_gba)
    );
    let rect = pack
        .media_label_rect("GBA", MediaShape::GameBoyAdvance)
        .expect("gba label rect");
    assert!((rect.x - 0.12).abs() < 0.001);
    assert!((rect.y - 0.18).abs() < 0.001);
    assert!((rect.w - 0.76).abs() < 0.001);
    assert!((rect.h - 0.62).abs() < 0.001);
}

#[test]
fn carousel_wraps_neighbors_infinitely() {
    use nextui_slotlike::theme::{LayoutGeometry, ThemeRegistry};
    use nextui_slotlike::ui::draw::compute_idle_carousel_poses;

    let collection = preview::build_preview_library();
    let themes = ThemeRegistry::builtin_only();
    let ink = themes.get(themes.find_index("editorial-ink"));
    let g = LayoutGeometry::new(720, 480, ink.layout);

    let poses_start = compute_idle_carousel_poses(&g, &collection.games, 0, 0.0, 0.0, ink);
    let focused_start = poses_start
        .iter()
        .find(|p| p.is_focused)
        .expect("focused at 0");
    assert_eq!(focused_start.idx, 0);
    let left_wrap = poses_start
        .iter()
        .find(|p| p.cx < focused_start.cx)
        .expect("last game peeks left of index 0");
    assert_eq!(left_wrap.idx, collection.games.len() - 1);

    let last = collection.games.len() - 1;
    let poses_end = compute_idle_carousel_poses(&g, &collection.games, last, last as f32, 0.0, ink);
    let focused_end = poses_end
        .iter()
        .find(|p| p.is_focused)
        .expect("focused at last");
    assert_eq!(focused_end.idx, last);
    let right_wrap = poses_end
        .iter()
        .find(|p| p.cx > focused_end.cx)
        .expect("first game peeks right of last index");
    assert_eq!(right_wrap.idx, 0);

    let single = &collection.games[..1];
    let poses_single = compute_idle_carousel_poses(&g, single, 0, 0.0, 0.0, ink);
    assert_eq!(poses_single.len(), 1);
    assert!(poses_single[0].is_focused);
}

#[test]
fn console_deck_kind_and_insert_depth_match_media_shape() {
    use nextui_slotlike::media_style::{shape_from_tag, ConsoleDeckKind, MediaShape};

    assert_eq!(
        shape_from_tag("GBA").console_deck_kind(),
        ConsoleDeckKind::HandheldFlush
    );
    assert_eq!(
        shape_from_tag("GB").console_deck_kind(),
        ConsoleDeckKind::HandheldTall
    );
    assert_eq!(
        shape_from_tag("SNES").console_deck_kind(),
        ConsoleDeckKind::HomeTopLoader
    );
    assert_eq!(
        shape_from_tag("NES").console_deck_kind(),
        ConsoleDeckKind::HomeTopLoader
    );
    assert_eq!(
        shape_from_tag("SMS").console_deck_kind(),
        ConsoleDeckKind::HomeFrontLoader
    );
    assert_eq!(
        shape_from_tag("PS").console_deck_kind(),
        ConsoleDeckKind::OpticalDrive
    );

    let top = ConsoleDeckKind::HomeTopLoader.cart_insert_depth_ratio();
    let front = ConsoleDeckKind::HomeFrontLoader.cart_insert_depth_ratio();
    let tall = ConsoleDeckKind::HandheldTall.cart_insert_depth_ratio();
    let flush = ConsoleDeckKind::HandheldFlush.cart_insert_depth_ratio();
    let disc = ConsoleDeckKind::OpticalDrive.cart_insert_depth_ratio();

    assert!((top - 0.50).abs() < 0.001);
    assert!((front - 0.72).abs() < 0.001);
    assert!((tall - 0.78).abs() < 0.001);
    assert!((flush - 0.94).abs() < 0.001);
    assert!((disc - 1.0).abs() < 0.001);
    assert!(top < tall && tall < flush && flush < disc);

    let snes_depth = shape_from_tag("SNES").cart_insert_depth_ratio();
    let n64_depth = shape_from_tag("N64").cart_insert_depth_ratio();
    let md_depth = shape_from_tag("MD").cart_insert_depth_ratio();
    let atari_depth = shape_from_tag("A2600").cart_insert_depth_ratio();
    assert!((snes_depth - 0.50).abs() < 0.001);
    assert!((n64_depth - 0.50).abs() < 0.001);
    assert!((md_depth - 0.46).abs() < 0.001);
    assert!(atari_depth < 0.30);
    assert!((shape_from_tag("GBA").cart_insert_depth_ratio() - flush).abs() < 0.001);

    assert_eq!(
        MediaShape::Famicom.console_deck_kind(),
        ConsoleDeckKind::HomeTopLoader
    );
    assert_eq!(
        MediaShape::SuperFamicom.console_deck_kind(),
        ConsoleDeckKind::HomeTopLoader
    );
    assert_eq!(
        MediaShape::MegaDriveJp.console_deck_kind(),
        ConsoleDeckKind::HomeTopLoader
    );
    assert_eq!(
        MediaShape::SegaMark3.console_deck_kind(),
        ConsoleDeckKind::HomeFrontLoader
    );
    assert_eq!(
        MediaShape::PcEngineHuCard.console_deck_kind(),
        ConsoleDeckKind::HandheldFlush
    );
    assert_eq!(
        MediaShape::SaturnJewelCase.console_deck_kind(),
        ConsoleDeckKind::OpticalDrive
    );
    assert_eq!(
        MediaShape::MegaCdCase.console_deck_kind(),
        ConsoleDeckKind::OpticalDrive
    );
    assert_eq!(
        MediaShape::DreamcastPalCase.console_deck_kind(),
        ConsoleDeckKind::OpticalDrive
    );
    assert!((MediaShape::Famicom.cart_insert_depth_ratio() - 0.36).abs() < 0.001);
    assert!((MediaShape::SuperFamicom.cart_insert_depth_ratio() - 0.44).abs() < 0.001);
    assert!((MediaShape::MegaDriveJp.cart_insert_depth_ratio() - 0.46).abs() < 0.001);
    assert!((MediaShape::SegaMark3.cart_insert_depth_ratio() - 0.40).abs() < 0.001);
}

#[test]
fn console_rise_progress_is_hidden_idle_and_smooth_during_insert_eject() {
    use nextui_slotlike::ui::anim::{InsertPhase, LaunchAnimKind};
    use nextui_slotlike::ui::draw::console_rise_progress;

    assert_eq!(console_rise_progress(InsertPhase::Idle), 0.0);
    assert_eq!(
        console_rise_progress(InsertPhase::PreviewHold {
            kind: LaunchAnimKind::Cartridge,
            elapsed: 0.2,
            total: 0.45,
        }),
        1.0
    );

    let mid_rise = console_rise_progress(InsertPhase::Inserting {
        kind: LaunchAnimKind::Cartridge,
        elapsed: 0.17,
        total: 1.0,
        audio_stage: 0,
    });
    assert!(mid_rise > 0.0 && mid_rise < 1.0);

    let settled_insert = console_rise_progress(InsertPhase::Inserting {
        kind: LaunchAnimKind::Cartridge,
        elapsed: 0.50,
        total: 1.0,
        audio_stage: 0,
    });
    assert_eq!(settled_insert, 1.0);

    let eject_holding = console_rise_progress(InsertPhase::Ejecting {
        kind: LaunchAnimKind::Cartridge,
        elapsed: 0.40,
        total: 1.0,
        audio_stage: 0,
    });
    assert_eq!(eject_holding, 1.0);

    let eject_sliding_down = console_rise_progress(InsertPhase::Ejecting {
        kind: LaunchAnimKind::Cartridge,
        elapsed: 0.85,
        total: 1.0,
        audio_stage: 0,
    });
    assert!(eject_sliding_down > 0.0 && eject_sliding_down < 1.0);

    let disc_mid_rise = console_rise_progress(InsertPhase::Inserting {
        kind: LaunchAnimKind::Disc,
        elapsed: 0.18,
        total: 1.0,
        audio_stage: 0,
    });
    assert!(disc_mid_rise > 0.0 && disc_mid_rise < 1.0);

    let disc_eject_down = console_rise_progress(InsertPhase::Ejecting {
        kind: LaunchAnimKind::Disc,
        elapsed: 0.90,
        total: 1.0,
        audio_stage: 2,
    });
    assert!(disc_eject_down > 0.0 && disc_eject_down < 1.0);
}

#[test]
fn shape_from_tag_covers_nextui_cores_and_substring_fallbacks() {
    use nextui_slotlike::media_style::{shape_from_tag, ConsoleDeckKind, MediaShape};

    assert_eq!(shape_from_tag("ARMGBA"), MediaShape::GameBoyAdvance);
    assert_eq!(shape_from_tag("ARQGBA"), MediaShape::GameBoyAdvance);
    assert_eq!(shape_from_tag("GPSP"), MediaShape::GameBoyAdvance);
    assert_eq!(shape_from_tag("MGBA"), MediaShape::GameBoyAdvance);
    assert_eq!(shape_from_tag("ARMSNES"), MediaShape::Snes);
    assert_eq!(shape_from_tag("SFC"), MediaShape::Snes);
    assert_eq!(shape_from_tag("FC"), MediaShape::Nes);
    assert_eq!(shape_from_tag("FDS"), MediaShape::FamicomDisk);
    assert_eq!(shape_from_tag("FAMICOM DISK"), MediaShape::FamicomDisk);
    assert_eq!(shape_from_tag("ARMN64"), MediaShape::N64);
    assert_eq!(shape_from_tag("SMS"), MediaShape::MasterSystem);
    assert_eq!(shape_from_tag("32X"), MediaShape::Sega32X);
    assert_eq!(shape_from_tag("SEGA32X"), MediaShape::Sega32X);
    assert_eq!(shape_from_tag("MY32X"), MediaShape::Sega32X);
    assert_eq!(shape_from_tag("NGPC"), MediaShape::NeoGeoPocket);
    assert_eq!(shape_from_tag("WSC"), MediaShape::WonderSwan);
    assert_eq!(shape_from_tag("A2600"), MediaShape::AtariCart);
    assert_eq!(shape_from_tag("MSX"), MediaShape::MsxCart);
    assert_eq!(shape_from_tag("MSX2"), MediaShape::MsxCart);
    assert_eq!(shape_from_tag("OPENMSX"), MediaShape::MsxCart);
    assert_eq!(shape_from_tag("MYMSX"), MediaShape::MsxCart);
    assert_eq!(shape_from_tag("VB"), MediaShape::VirtualBoy);
    assert_eq!(shape_from_tag("VBOY"), MediaShape::VirtualBoy);
    assert_eq!(shape_from_tag("VIRTUALBOY"), MediaShape::VirtualBoy);
    assert_eq!(shape_from_tag("PCSX"), MediaShape::JewelCase);
    assert_eq!(shape_from_tag("SEGACD"), MediaShape::SegaCdCase);
    assert_eq!(shape_from_tag("MEGACD"), MediaShape::SegaCdCase);
    assert_eq!(shape_from_tag("MCD"), MediaShape::SegaCdCase);
    assert_eq!(shape_from_tag("SCD"), MediaShape::SegaCdCase);
    assert_eq!(shape_from_tag("MY_SEGACD"), MediaShape::SegaCdCase);
    assert_eq!(shape_from_tag("SAT"), MediaShape::SaturnLongbox);
    assert_eq!(shape_from_tag("SATURN"), MediaShape::SaturnLongbox);
    assert_eq!(shape_from_tag("PPSSPP"), MediaShape::UmdCase);
    assert_eq!(shape_from_tag("DRASTIC"), MediaShape::DsCard);
    assert_eq!(shape_from_tag("MYGBA"), MediaShape::GameBoyAdvance);
    assert_eq!(shape_from_tag("SNES2005"), MediaShape::Snes);
    assert_eq!(shape_from_tag("armgba"), MediaShape::GameBoyAdvance);
    assert_eq!(shape_from_tag("arqgba"), MediaShape::GameBoyAdvance);

    assert_eq!(
        MediaShape::Snes.console_deck_kind(),
        ConsoleDeckKind::HomeTopLoader
    );
    assert_eq!(
        MediaShape::Sega32X.console_deck_kind(),
        ConsoleDeckKind::HomeTopLoader
    );
    assert_eq!(
        MediaShape::AtariCart.console_deck_kind(),
        ConsoleDeckKind::HomeTopLoader
    );
    assert_eq!(
        MediaShape::MsxCart.console_deck_kind(),
        ConsoleDeckKind::HomeTopLoader
    );
    assert_eq!(
        MediaShape::VirtualBoy.console_deck_kind(),
        ConsoleDeckKind::HandheldFlush
    );
    assert_eq!(
        MediaShape::MasterSystem.console_deck_kind(),
        ConsoleDeckKind::HomeFrontLoader
    );
    assert_eq!(
        MediaShape::NeoGeoPocket.console_deck_kind(),
        ConsoleDeckKind::HandheldFlush
    );
    assert_eq!(
        MediaShape::WonderSwan.console_deck_kind(),
        ConsoleDeckKind::HandheldFlush
    );
    assert_eq!(
        MediaShape::FamicomDisk.console_deck_kind(),
        ConsoleDeckKind::OpticalDrive
    );
    assert!(MediaShape::FamicomDisk.is_disc_based());
    assert!(!MediaShape::FamicomDisk.spins_on_insert());
    assert!(MediaShape::JewelCase.spins_on_insert());
    assert!(MediaShape::SegaCdCase.is_disc_based());
    assert!(MediaShape::SegaCdCase.spins_on_insert());
    assert_eq!(
        MediaShape::UmdCase.console_deck_kind(),
        ConsoleDeckKind::OpticalDrive
    );
    assert!(MediaShape::UmdCase.is_disc_based());
    assert!(!MediaShape::UmdCase.spins_on_insert());
}

#[test]
fn renders_all_media_shapes_across_shaded_and_ink_themes() {
    use nextui_slotlike::cart_renderer::{render_cartridge_for_theme, MediaRenderVariant};
    use nextui_slotlike::library::GameEntry;
    use nextui_slotlike::media_style::MediaStyle;
    use nextui_slotlike::text::TextEngine;
    use nextui_slotlike::theme::ThemeRegistry;

    let text_engine = TextEngine::load(None).expect("text engine");
    let themes = ThemeRegistry::builtin_only();
    let shaded_themes = ["single-zen", "hifi-geometric", "card-fan"];
    let ink_theme = themes.get(themes.find_index("editorial-ink"));

    let tags = [
        ("GB", "Sample.gb"),
        ("GBC", "Sample.gbc"),
        ("GBA", "Sample.gba"),
        ("NES", "Sample (USA).nes"),
        ("NES", "Sample (Japan).nes"),
        ("FDS", "Sample.fds"),
        ("SNES", "Sample (USA).sfc"),
        ("SNES", "Sample (Japan).sfc"),
        ("N64", "Sample.z64"),
        ("MD", "Sample (USA).md"),
        ("MD", "Sample (Japan).md"),
        ("32X", "Sample.32x"),
        ("SMS", "Sample (USA).sms"),
        ("SMS", "Sample (Japan).sms"),
        ("GG", "Sample.gg"),
        ("PCE", "Sample (USA).pce"),
        ("PCE", "Sample (Japan).pce"),
        ("NGP", "Sample.ngp"),
        ("WS", "Sample.ws"),
        ("A2600", "Sample.a26"),
        ("MSX", "Sample.rom"),
        ("VB", "Sample.vb"),
        ("NDS", "Sample.nds"),
        ("PS", "Sample.chd"),
        ("SAT", "Sample (USA).chd"),
        ("SAT", "Sample (Japan).chd"),
        ("SEGACD", "Sample (USA).chd"),
        ("SEGACD", "Sample (Japan).chd"),
        ("DC", "Sample (USA).cdi"),
        ("DC", "Sample (Europe).cdi"),
        ("PSP", "Sample.iso"),
        ("MVS", "Sample.zip"),
        ("PICO", "Sample.p8.png"),
        ("UNKNOWN_CORE", "Sample.bin"),
    ];

    let mut seen_shapes = std::collections::HashSet::new();
    for (tag, raw_name) in tags {
        let entry = GameEntry {
            id: format!("test:{tag}:{raw_name}"),
            title: format!("Sample {tag}"),
            raw_name: raw_name.to_string(),
            system_tag: tag.to_string(),
            system_name: tag.to_string(),
            rom_path: PathBuf::from(format!("/tmp/{raw_name}")),
            emu_path: PathBuf::from("/tmp/emu.sh"),
            boxart_path: None,
            rel_path: format!("/Roms/{tag}/{raw_name}"),
            alias: None,
            region_override: None,
        };
        seen_shapes.insert(MediaStyle::for_game(&entry).shape);

        for theme_id in shaded_themes {
            let theme = themes.get(themes.find_index(theme_id));
            let rendered = render_cartridge_for_theme(
                &entry,
                &text_engine,
                theme,
                MediaRenderVariant::Standard,
            );
            assert!(rendered.width > 0 && rendered.height > 0);
            assert_eq!(
                rendered.rgba.len(),
                (rendered.width * rendered.height * 4) as usize
            );
            assert!(
                rendered.rgba.as_chunks::<4>().0.iter().any(|px| px[3] > 0),
                "empty standard render for {tag} on {theme_id}"
            );
        }

        for variant in [MediaRenderVariant::InkColor, MediaRenderVariant::InkMono] {
            let rendered = render_cartridge_for_theme(&entry, &text_engine, ink_theme, variant);
            assert!(rendered.width > 0 && rendered.height > 0);
            assert_eq!(
                rendered.rgba.len(),
                (rendered.width * rendered.height * 4) as usize
            );
            assert!(
                rendered.rgba.as_chunks::<4>().0.iter().any(|px| px[3] > 0),
                "empty ink render for {tag} ({variant:?})"
            );
        }
    }

    assert_eq!(seen_shapes.len(), 34);
}

#[test]
fn layout_geometry_uses_readable_handheld_typography_without_clipping() {
    use nextui_slotlike::theme::{LayoutGeometry, LayoutMode};

    let resolutions = [(640, 480), (720, 480), (720, 720), (1024, 768), (1280, 720)];
    let layouts = [
        LayoutMode::SingleHero,
        LayoutMode::EditorialInk,
        LayoutMode::HifiGeometric,
        LayoutMode::CardFan,
    ];

    for (w, h) in resolutions {
        let hf = h as f32;
        let expected_title = (hf * 0.060).clamp(24.0, 38.0);
        let expected_sub = (hf * 0.042).clamp(18.0, 26.0);
        let expected_hint = (hf * 0.035).clamp(15.0, 22.0);
        let expected_tag = (expected_sub * 0.80).clamp(14.0, 20.0);

        for layout in layouts {
            let g = LayoutGeometry::new(w, h, layout);
            assert!((g.title_size - expected_title).abs() < 0.01);
            assert!((g.sub_size - expected_sub).abs() < 0.01);
            assert!((g.hint_size - expected_hint).abs() < 0.01);
            assert!(g.title_size >= 24.0 && g.title_size <= 38.0);
            assert!(g.sub_size >= 18.0 && g.sub_size <= 26.0);
            assert!(g.hint_size >= 15.0 && g.hint_size <= 22.0);
            assert!((14.0..=20.0).contains(&expected_tag));

            assert!(g.header_h >= (hf * 0.11).round() as i32);
            let hero_top = g.hero_resting_bottom - g.hero_h as f32;
            assert!(hero_top > g.header_h as f32);
            assert!(g.caption_y as f32 > g.hero_resting_bottom);
            assert!(g.caption_y + g.title_size.ceil() as i32 <= h - 16);

            if let Some(ry) = g.rule_bottom_y {
                assert!(ry as f32 > g.hero_resting_bottom && ry < g.caption_y);
            }
            if g.dots_y > 0 {
                assert!(g.dots_y > g.caption_y + g.title_size.ceil() as i32);
                assert!(g.dots_y + 8 < h);
            }
        }
    }
}

#[test]
fn power_key_tap_sleeps_and_long_hold_powers_off() {
    use nextui_slotlike::power::{PowerEvent, PowerStateMachine};

    let mut sm = PowerStateMachine::new(None);

    // Short tap (< 500ms) -> zero shutter motion and Sleep on release
    assert_eq!(sm.on_power_key(1, 1_000), None);
    assert_eq!(sm.hold_progress(1_499), 0.0);
    assert_eq!(sm.poll_hold(1_499), None);
    assert_eq!(sm.on_power_key(0, 1_499), Some(PowerEvent::Sleep));

    // Mid-range hold (500ms..1500ms) released early -> cancels cleanly without Sleep or PowerOff
    assert_eq!(sm.on_power_key(1, 3_000), None);
    assert_eq!(sm.poll_hold(3_500), None);
    assert_eq!(sm.on_power_key(0, 3_500), None);

    assert_eq!(sm.on_power_key(1, 3_800), None);
    assert_eq!(sm.poll_hold(4_900), None);
    assert_eq!(sm.on_power_key(0, 4_900), None);

    // Long hold (>= 1500ms) with evdev auto-repeat (value == 2) -> PowerOff once
    assert_eq!(sm.on_power_key(1, 5_000), None);
    assert_eq!(sm.on_power_key(2, 5_600), None);
    assert_eq!(sm.poll_hold(6_499), None);
    assert_eq!(sm.poll_hold(6_500), Some(PowerEvent::PowerOff));
    assert_eq!(sm.poll_hold(7_000), None);
    assert_eq!(sm.on_power_key(0, 7_100), None);
}

#[test]
fn power_hold_progress_waits_past_tap_delay_and_ramps_to_poweroff() {
    use nextui_slotlike::power::{PowerEvent, PowerStateMachine};

    let mut sm = PowerStateMachine::new(None);
    assert_eq!(sm.hold_progress(1_000), 0.0);

    // Never moves during the 500ms sleep-tap window
    assert_eq!(sm.on_power_key(1, 1_000), None);
    assert_eq!(sm.hold_progress(1_499), 0.0);
    assert_eq!(sm.hold_progress(1_500), 0.0);

    let mid = sm.hold_progress(2_000);
    assert!(mid > 0.45 && mid < 0.55, "mid={mid}");
    let later = sm.hold_progress(2_300);
    assert!(later > mid && later < 1.0, "later={later}");

    // Releasing in the preview window cancels without sleeping
    assert_eq!(sm.on_power_key(0, 2_350), None);
    assert_eq!(sm.hold_progress(2_350), 0.0);

    assert_eq!(sm.on_power_key(1, 3_000), None);
    assert_eq!(sm.poll_hold(4_500), Some(PowerEvent::PowerOff));
    assert_eq!(sm.hold_progress(4_600), 1.0);
}

#[test]
fn lid_hall_sensor_triggers_sleep_only_on_open_to_close_transition() {
    use nextui_slotlike::power::{
        parse_hallkey_value, parse_suspend_timeout_cfg, read_suspend_timeout, PowerEvent,
        PowerStateMachine,
    };
    use std::time::Duration;

    assert_eq!(parse_hallkey_value("1\n"), Some(true));
    assert_eq!(parse_hallkey_value("0\n"), Some(false));
    assert_eq!(parse_hallkey_value("invalid"), None);

    let mut sm = PowerStateMachine::new(Some(true));
    assert_eq!(sm.on_lid_state(Some(true)), None);
    assert_eq!(sm.on_lid_state(None), None);
    assert_eq!(sm.on_lid_state(Some(false)), Some(PowerEvent::Sleep));
    assert_eq!(sm.on_lid_state(Some(false)), None);

    // Opening lid does not sleep, and re-arms next close transition
    assert_eq!(sm.on_lid_state(Some(true)), None);
    assert_eq!(sm.on_lid_state(Some(false)), Some(PowerEvent::Sleep));

    // Reset after wake with lid open prevents duplicate sleep trigger
    sm.reset_after_wake(Some(true));
    assert_eq!(sm.on_lid_state(Some(true)), None);

    // Suspend timeout parsing from NextUI settings
    assert_eq!(
        parse_suspend_timeout_cfg("screenTimeout=60\nsuspendTimeout=45\n"),
        Some(Some(Duration::from_secs(45)))
    );
    assert_eq!(parse_suspend_timeout_cfg("suspendTimeout=0\n"), Some(None));
    let sd = TempSd::new("suspend_cfg");
    let paths = sd.paths();
    assert_eq!(read_suspend_timeout(&paths), Some(Duration::from_secs(30)));
    sd.touch(
        ".userdata/shared/.minui/minuisettings.txt",
        b"suspendTimeout=15\n",
    );
    assert_eq!(read_suspend_timeout(&paths), Some(Duration::from_secs(15)));
}

#[test]
fn iconic_special_cartridge_shells_apply_across_consoles() {
    use nextui_slotlike::media_style::MediaStyle;

    let default_nes = MediaStyle::for_system("NES", "Super Mario Bros. 3").shell_color;
    let gold_zelda_nes = MediaStyle::for_system("NES", "The Legend of Zelda").shell_color;
    assert_ne!(gold_zelda_nes, default_nes);
    assert!(gold_zelda_nes.r > 190 && gold_zelda_nes.g > 150 && gold_zelda_nes.b < 80);

    let default_snes = MediaStyle::for_system("SNES", "Chrono Trigger").shell_color;
    let red_doom_snes = MediaStyle::for_system("SNES", "Doom").shell_color;
    let black_ki_snes = MediaStyle::for_system("SNES", "Killer Instinct").shell_color;
    assert_ne!(red_doom_snes, default_snes);
    assert!(red_doom_snes.r > 170 && red_doom_snes.g < 60);
    assert!(black_ki_snes.r < 60 && black_ki_snes.g < 60 && black_ki_snes.b < 60);

    let default_n64 = MediaStyle::for_system("N64", "Super Mario 64").shell_color;
    let yellow_dk64 = MediaStyle::for_system("N64", "Donkey Kong 64").shell_color;
    let gold_oot =
        MediaStyle::for_system("N64", "The Legend of Zelda: Ocarina of Time").shell_color;
    let blue_thps1 = MediaStyle::for_system("N64", "Tony Hawk's Pro Skater").shell_color;
    let yellow_thps2 = MediaStyle::for_system("N64", "Tony Hawk's Pro Skater 2").shell_color;
    let green_army = MediaStyle::for_system("N64", "Army Men: Sarge's Heroes").shell_color;
    assert_ne!(yellow_dk64, default_n64);
    assert_eq!(gold_oot, gold_zelda_nes);
    assert!(blue_thps1.b > blue_thps1.r + 80);
    assert_eq!(yellow_thps2, yellow_dk64);
    assert!(green_army.g > green_army.r && green_army.g > green_army.b);

    let pink_kirby = MediaStyle::for_system("GBC", "Kirby Tilt 'n' Tumble").shell_color;
    assert!(pink_kirby.r > 200 && pink_kirby.b > 140);
    let emerald = MediaStyle::for_system("GBA", "Pokemon Emerald Rogue").shell_color;
    assert!(emerald.g > emerald.r + 80);
}

#[test]
fn appearance_mode_config_roundtrips_and_cycles() {
    use nextui_slotlike::config::AppearanceMode;

    assert_eq!(AppearanceMode::Auto.label(), "Theme Default");
    assert_eq!(AppearanceMode::Light.label(), "Light");
    assert_eq!(AppearanceMode::Dark.label(), "Dark");

    assert_eq!(AppearanceMode::Auto.next(), AppearanceMode::Light);
    assert_eq!(AppearanceMode::Light.next(), AppearanceMode::Dark);
    assert_eq!(AppearanceMode::Dark.next(), AppearanceMode::Auto);

    assert_eq!(AppearanceMode::Auto.prev(), AppearanceMode::Dark);
    assert_eq!(AppearanceMode::Dark.prev(), AppearanceMode::Light);
    assert_eq!(AppearanceMode::Light.prev(), AppearanceMode::Auto);

    assert_eq!(AppearanceMode::from_cfg_str("LIGHT"), AppearanceMode::Light);
    assert_eq!(AppearanceMode::from_cfg_str("dark"), AppearanceMode::Dark);
    assert_eq!(AppearanceMode::from_cfg_str("auto"), AppearanceMode::Auto);
    assert_eq!(
        AppearanceMode::from_cfg_str("invalid"),
        AppearanceMode::Auto
    );

    let sd = TempSd::new("appearance_cfg");
    let cfg_path = sd.paths().config_path();
    for mode in [
        AppearanceMode::Auto,
        AppearanceMode::Light,
        AppearanceMode::Dark,
    ] {
        let cfg = UserConfig {
            appearance: mode,
            ..Default::default()
        };
        cfg.save(&cfg_path).unwrap();
        assert_eq!(UserConfig::load(&cfg_path).appearance, mode);
    }
}

#[test]
fn builtin_and_custom_themes_resolve_light_and_dark_counterparts() {
    use nextui_slotlike::config::AppearanceMode;
    use nextui_slotlike::sdl::Color;
    use nextui_slotlike::theme::{render_backdrop, Theme, ThemeRegistry};

    let registry = ThemeRegistry::builtin_only();
    let sys_bg = Color::rgb(70, 90, 120);
    let sys_accent = Color::rgb(200, 80, 60);

    for base in registry.themes() {
        let light = base.resolved_for_appearance(AppearanceMode::Light);
        let dark = base.resolved_for_appearance(AppearanceMode::Dark);
        let auto = base.resolved_for_appearance(AppearanceMode::Auto);

        assert_eq!(auto.is_light, base.is_light);
        assert!(light.is_light);
        assert!(!dark.is_light);
        assert_ne!(light.cache_key(), dark.cache_key());
        assert_eq!(light.cache_key(), format!("{}:light", base.id));
        assert_eq!(dark.cache_key(), format!("{}:dark", base.id));

        assert!(light.backdrop_top.luminance() > dark.backdrop_top.luminance());
        assert!(light.text_primary.luminance() < dark.text_primary.luminance());

        let light_canvas = render_backdrop(64, 64, &light, sys_bg, sys_accent);
        let dark_canvas = render_backdrop(64, 64, &dark, sys_bg, sys_accent);
        assert_ne!(light_canvas.data, dark_canvas.data);
    }

    // Custom theme without [dark]/[light] sections gets sensible auto counterparts
    let custom_light = Theme::parse_cfg(
        "custom-bright",
        "name=Custom Bright\nis_light=true\nbackdrop_top=#FAF8F2\nbackdrop_bottom=#F0ECE0\ntext_primary=#202024\n",
    );
    let auto_dark = custom_light.resolved_for_appearance(AppearanceMode::Dark);
    assert!(!auto_dark.is_light);
    assert_eq!(auto_dark.cache_key(), "custom-bright:dark");
    assert!(auto_dark.backdrop_top.luminance() < 0.25);
    assert!(auto_dark.text_primary.luminance() > 0.75);

    let custom_dark = Theme::parse_cfg(
        "custom-night",
        "name=Custom Night\nis_light=false\nbackdrop_top=#12141A\nbackdrop_bottom=#0C0E12\ntext_primary=#ECEEF2\n",
    );
    let auto_light = custom_dark.resolved_for_appearance(AppearanceMode::Light);
    assert!(auto_light.is_light);
    assert_eq!(auto_light.cache_key(), "custom-night:light");
    assert!(auto_light.backdrop_top.luminance() > 0.75);
    assert!(auto_light.text_primary.luminance() < 0.25);
}

#[test]
fn shared_settings_parser_handles_h700_v1_and_trimui_v11() {
    use nextui_slotlike::osd::{
        parse_shared_settings_words, AudioOutput, HardwareSettingsSnapshot, SharedSettingsPlatform,
        BRIGHTNESS_MAX, COLORTEMP_MAX, VOLUME_MAX,
    };

    assert_eq!(
        parse_shared_settings_words(&[1, 5, 20, 12], SharedSettingsPlatform::H700),
        None
    );

    // H700 SettingsV1: jack at word 10, audiosink at word 11
    let mut h700_words = [0i32; 12];
    h700_words[0] = 1;
    h700_words[1] = 7;
    h700_words[2] = 18;
    h700_words[3] = 9;
    h700_words[4] = 14;
    h700_words[10] = 0;
    h700_words[11] = 0;
    assert_eq!(
        parse_shared_settings_words(&h700_words, SharedSettingsPlatform::H700),
        Some(HardwareSettingsSnapshot {
            brightness: 7,
            colortemp: 18,
            volume: 14,
            muted: false,
            headphones: false,
            audio_output: AudioOutput::None,
        })
    );

    h700_words[10] = 1;
    assert_eq!(
        parse_shared_settings_words(&h700_words, SharedSettingsPlatform::H700),
        Some(HardwareSettingsSnapshot {
            brightness: 7,
            colortemp: 18,
            volume: 9,
            muted: false,
            headphones: true,
            audio_output: AudioOutput::WiredHeadphones,
        })
    );

    h700_words[10] = 0;
    h700_words[11] = 2; // AUDIO_SINK_USBDAC
    assert_eq!(
        parse_shared_settings_words(&h700_words, SharedSettingsPlatform::H700)
            .map(|s| s.audio_output),
        Some(AudioOutput::WiredHeadphones)
    );

    h700_words[10] = 1;
    h700_words[11] = 1; // AUDIO_SINK_BLUETOOTH takes priority over jack
    assert_eq!(
        parse_shared_settings_words(&h700_words, SharedSettingsPlatform::H700)
            .map(|s| s.audio_output),
        Some(AudioOutput::BluetoothHeadphones)
    );

    // tg5040 SettingsV11: muted at word 5, jack at word 27, audiosink at word 28
    let mut tg5040_words = [0i32; 30];
    tg5040_words[0] = 11;
    tg5040_words[1] = 99; // clamps to BRIGHTNESS_MAX
    tg5040_words[2] = 99; // clamps to COLORTEMP_MAX
    tg5040_words[3] = 6;
    tg5040_words[4] = 99; // clamps to VOLUME_MAX
    tg5040_words[5] = 0;
    tg5040_words[27] = 0;
    tg5040_words[28] = 0;
    assert_eq!(
        parse_shared_settings_words(&tg5040_words, SharedSettingsPlatform::Tg5040),
        Some(HardwareSettingsSnapshot {
            brightness: BRIGHTNESS_MAX,
            colortemp: COLORTEMP_MAX,
            volume: VOLUME_MAX,
            muted: false,
            headphones: false,
            audio_output: AudioOutput::None,
        })
    );

    tg5040_words[5] = 1;
    tg5040_words[27] = 1;
    assert_eq!(
        parse_shared_settings_words(&tg5040_words, SharedSettingsPlatform::Tg5040),
        Some(HardwareSettingsSnapshot {
            brightness: BRIGHTNESS_MAX,
            colortemp: COLORTEMP_MAX,
            volume: 6,
            muted: true,
            headphones: true,
            audio_output: AudioOutput::WiredHeadphones,
        })
    );

    tg5040_words[28] = 1; // Bluetooth takes priority over jack
    assert_eq!(
        parse_shared_settings_words(&tg5040_words, SharedSettingsPlatform::Tg5040)
            .map(|s| s.audio_output),
        Some(AudioOutput::BluetoothHeadphones)
    );

    // tg5050 SettingsV2: muted at word 5, jack at word 25, audiosink at word 26
    let mut tg5050_words = [0i32; 28];
    tg5050_words[0] = 2;
    tg5050_words[1] = 4;
    tg5050_words[2] = 12;
    tg5050_words[3] = 8;
    tg5050_words[4] = 15;
    tg5050_words[5] = 0;
    tg5050_words[25] = 0;
    tg5050_words[26] = 0;
    assert_eq!(
        parse_shared_settings_words(&tg5050_words, SharedSettingsPlatform::Tg5050)
            .map(|s| s.audio_output),
        Some(AudioOutput::None)
    );

    tg5050_words[25] = 1;
    assert_eq!(
        parse_shared_settings_words(&tg5050_words, SharedSettingsPlatform::Tg5050).map(|s| (
            s.headphones,
            s.volume,
            s.audio_output
        )),
        Some((true, 8, AudioOutput::WiredHeadphones))
    );

    tg5050_words[25] = 0;
    tg5050_words[26] = 2; // AUDIO_SINK_USBDAC
    assert_eq!(
        parse_shared_settings_words(&tg5050_words, SharedSettingsPlatform::Tg5050)
            .map(|s| s.audio_output),
        Some(AudioOutput::WiredHeadphones)
    );

    tg5050_words[25] = 1;
    tg5050_words[26] = 1; // AUDIO_SINK_BLUETOOTH
    assert_eq!(
        parse_shared_settings_words(&tg5050_words, SharedSettingsPlatform::Tg5050)
            .map(|s| s.audio_output),
        Some(AudioOutput::BluetoothHeadphones)
    );
}

#[test]
fn hardware_osd_state_tracks_changes_hotkeys_and_modifier_previews() {
    use nextui_slotlike::input::HardwareInput;
    use nextui_slotlike::osd::{
        AudioOutput, HardwareOsdState, HardwareSettingsSnapshot, OsdKind, BRIGHTNESS_MAX,
        COLORTEMP_MAX, MOD_PREVIEW_DELAY_SECS, MOD_RELEASE_HOLD_SECS, OSD_FADE_SECS, OSD_HOLD_SECS,
        VOLUME_MAX,
    };

    let mut osd = HardwareOsdState::new();
    let base = HardwareSettingsSnapshot {
        brightness: 5,
        colortemp: 20,
        volume: 10,
        muted: false,
        headphones: false,
        audio_output: AudioOutput::None,
    };

    // Silent on initial snapshot
    osd.update(Some(base), HardwareInput::default(), 0.016);
    assert_eq!(osd.active_view(), None);

    // Volume / mute changes pop Volume OSD
    let mut s_vol = base;
    s_vol.volume = 12;
    osd.update(Some(s_vol), HardwareInput::default(), 0.016);
    let view = osd.active_view().expect("volume osd");
    assert_eq!(view.kind, OsdKind::Volume);
    assert_eq!(view.value, 12);
    assert_eq!(view.max, VOLUME_MAX);
    assert!(!view.muted);
    assert!((view.alpha - 1.0).abs() < 0.001);

    let mut s_mute = s_vol;
    s_mute.muted = true;
    osd.update(Some(s_mute), HardwareInput::default(), 0.016);
    let view_mute = osd.active_view().expect("mute osd");
    assert_eq!(view_mute.kind, OsdKind::Volume);
    assert!(view_mute.muted);

    // Brightness change pops Brightness OSD
    let mut s_bright = s_mute;
    s_bright.brightness = BRIGHTNESS_MAX;
    osd.update(Some(s_bright), HardwareInput::default(), 0.016);
    let view_bright = osd.active_view().expect("brightness osd");
    assert_eq!(view_bright.kind, OsdKind::Brightness);
    assert_eq!(view_bright.value, BRIGHTNESS_MAX);
    assert_eq!(view_bright.max, BRIGHTNESS_MAX);

    // ColorTemp change pops ColorTemp OSD
    let mut s_temp = s_bright;
    s_temp.colortemp = 28;
    osd.update(Some(s_temp), HardwareInput::default(), 0.016);
    let view_temp = osd.active_view().expect("colortemp osd");
    assert_eq!(view_temp.kind, OsdKind::ColorTemp);
    assert_eq!(view_temp.value, 28);
    assert_eq!(view_temp.max, COLORTEMP_MAX);

    // Let OSD expire completely
    osd.update(Some(s_temp), HardwareInput::default(), OSD_HOLD_SECS + 0.05);
    assert_eq!(osd.active_view(), None);

    // Pressing Vol+ while value is unchanged (already at max/min) still activates OSD
    osd.update(
        Some(s_temp),
        HardwareInput {
            vol_pressed: true,
            brightness_mod_held: true,
            colortemp_mod_held: false,
        },
        0.016,
    );
    assert_eq!(osd.active_view().map(|v| v.kind), Some(OsdKind::Brightness));

    osd.update(
        Some(s_temp),
        HardwareInput {
            vol_pressed: true,
            brightness_mod_held: false,
            colortemp_mod_held: false,
        },
        0.016,
    );
    assert_eq!(osd.active_view().map(|v| v.kind), Some(OsdKind::Volume));

    osd.resync_silent(Some(s_temp));
    assert_eq!(osd.active_view(), None);

    // Holding brightness_mod_held >= 0.25s shows Brightness preview and fades cleanly on release
    osd.update(
        Some(s_temp),
        HardwareInput {
            vol_pressed: false,
            brightness_mod_held: true,
            colortemp_mod_held: false,
        },
        MOD_PREVIEW_DELAY_SECS - 0.05,
    );
    assert_eq!(osd.active_view(), None);

    osd.update(
        Some(s_temp),
        HardwareInput {
            vol_pressed: false,
            brightness_mod_held: true,
            colortemp_mod_held: false,
        },
        0.06,
    );
    let preview = osd.active_view().expect("preview osd");
    assert_eq!(preview.kind, OsdKind::Brightness);
    assert!((preview.alpha - 1.0).abs() < 0.001);

    // Release modifier and step into final fade window
    osd.update(
        Some(s_temp),
        HardwareInput::default(),
        MOD_RELEASE_HOLD_SECS - OSD_FADE_SECS * 0.5,
    );
    let fading = osd.active_view().expect("fading osd");
    assert!(fading.alpha > 0.0 && fading.alpha < 1.0);

    osd.update(Some(s_temp), HardwareInput::default(), OSD_FADE_SECS);
    assert_eq!(osd.active_view(), None);
}

#[test]
fn chord_button_distinguishes_tap_from_vol_chord_and_long_hold() {
    use nextui_slotlike::input::ChordButtonState;

    let mut chord = ChordButtonState::default();

    // Quick tap (< 350ms, no Vol+/-) fires on release
    assert!(!chord.update(true, false, 1_000));
    assert!(chord.down);
    assert!(!chord.update(true, false, 1_150));
    assert!(chord.update(false, false, 1_200));
    assert!(!chord.down);

    // Holding + pressing Vol+ consumes chord and suppresses tap on release
    assert!(!chord.update(true, false, 2_000));
    assert!(!chord.update(true, true, 2_080));
    assert!(chord.consumed_as_mod);
    assert!(!chord.update(false, false, 2_120));

    // Long hold (>= 350ms) consumes chord and suppresses tap on release
    assert!(!chord.update(true, false, 3_000));
    assert!(!chord.update(true, false, 3_350));
    assert!(chord.consumed_as_mod);
    assert!(!chord.update(false, false, 3_500));
}

#[test]
fn renders_distinct_console_decks_for_all_media_shapes() {
    use nextui_slotlike::config::AppearanceMode;
    use nextui_slotlike::console_shapes::{
        render_console_back_for_shape, render_console_front_for_shape,
    };
    use nextui_slotlike::media_style::MediaShape;
    use nextui_slotlike::theme::ThemeRegistry;
    use std::collections::HashSet;

    let registry = ThemeRegistry::builtin_only();
    let zen_light = registry
        .get(registry.find_index("single-zen"))
        .resolved_for_appearance(AppearanceMode::Light);
    let ink_light = registry
        .get(registry.find_index("editorial-ink"))
        .resolved_for_appearance(AppearanceMode::Light);
    let ink_dark = registry
        .get(registry.find_index("editorial-ink"))
        .resolved_for_appearance(AppearanceMode::Dark);

    let shapes = [
        MediaShape::GameBoy,
        MediaShape::GameBoyColor,
        MediaShape::GameBoyAdvance,
        MediaShape::Nes,
        MediaShape::Famicom,
        MediaShape::FamicomDisk,
        MediaShape::Snes,
        MediaShape::SuperFamicom,
        MediaShape::N64,
        MediaShape::Genesis,
        MediaShape::MegaDriveJp,
        MediaShape::Sega32X,
        MediaShape::MasterSystem,
        MediaShape::SegaMark3,
        MediaShape::GameGear,
        MediaShape::HuCard,
        MediaShape::PcEngineHuCard,
        MediaShape::NeoGeoPocket,
        MediaShape::WonderSwan,
        MediaShape::AtariCart,
        MediaShape::MsxCart,
        MediaShape::VirtualBoy,
        MediaShape::DsCard,
        MediaShape::JewelCase,
        MediaShape::SaturnLongbox,
        MediaShape::SaturnJewelCase,
        MediaShape::SegaCdCase,
        MediaShape::MegaCdCase,
        MediaShape::DreamcastCase,
        MediaShape::DreamcastPalCase,
        MediaShape::UmdCase,
        MediaShape::ArcadeMvs,
        MediaShape::Pico8,
        MediaShape::GenericCart,
    ];

    let mut seen_shapes = HashSet::new();
    let mut shaded_fronts = HashSet::new();
    let mut ink_fronts = HashSet::new();

    for shape in shapes {
        assert!(seen_shapes.insert(shape), "duplicate shape {shape:?}");

        for theme in [&zen_light, &ink_light, &ink_dark] {
            let back = render_console_back_for_shape(720, 480, theme, shape);
            let front = render_console_front_for_shape(720, 480, theme, shape, true);
            assert!(back.width == 720 && back.height > 0);
            assert!(front.width == 720 && front.height > 0);
            assert!(back.data.as_chunks::<4>().0.iter().any(|px| px[3] > 0));
            if shape != MediaShape::WonderSwan {
                assert!(front.data.as_chunks::<4>().0.iter().any(|px| px[3] > 0));
            }
        }

        let front_std = render_console_front_for_shape(720, 480, &zen_light, shape, true);
        let front_ink = render_console_front_for_shape(720, 480, &ink_dark, shape, true);
        shaded_fronts.insert(front_std.data);
        ink_fronts.insert(front_ink.data);
    }

    assert_eq!(seen_shapes.len(), 34);
    // DreamcastCase and DreamcastPalCase share the same front fascia (their swirl color lives on the clamshell lid).
    assert_eq!(shaded_fronts.len(), 33);
    assert_eq!(ink_fronts.len(), 33);

    use nextui_slotlike::console_shapes::render_clamshell_lid_top;
    let dc_us_lid = render_clamshell_lid_top(720, 480, &zen_light, MediaShape::DreamcastCase);
    let dc_pal_lid = render_clamshell_lid_top(720, 480, &zen_light, MediaShape::DreamcastPalCase);
    assert_ne!(dc_us_lid.data, dc_pal_lid.data);
}

#[test]
fn seated_cart_bottom_y_aligns_handheld_top_flush_with_console() {
    use nextui_slotlike::console_shapes::seated_cart_bottom_y;
    use nextui_slotlike::media_style::MediaShape;
    use nextui_slotlike::theme::{LayoutGeometry, LayoutMode};

    let pad_ratio = 4.0 / 220.0;
    for (w, h) in [(640, 480), (720, 480), (720, 720)] {
        for layout in [
            LayoutMode::SingleHero,
            LayoutMode::EditorialInk,
            LayoutMode::HifiGeometric,
            LayoutMode::CardFan,
        ] {
            let g = LayoutGeometry::new(w, h, layout);
            for (shape, deck_top) in [
                (MediaShape::GameBoy, 4),
                (MediaShape::GameBoyColor, 4),
                (MediaShape::GameGear, 8),
                (MediaShape::NeoGeoPocket, 7),
                (MediaShape::WonderSwan, 7),
                (MediaShape::GameBoyAdvance, 7),
            ] {
                let draw_h = (g.hero_h as f32) * shape.relative_scale();
                let bottom_y = seated_cart_bottom_y(&g, shape, draw_h);
                let visible_top_y = (bottom_y - draw_h) + draw_h * pad_ratio;
                assert!(
                    (visible_top_y - (g.console_y + deck_top) as f32).abs() < 0.01,
                    "shape {shape:?} at {w}x{h} ({layout:?}): visible_top={visible_top_y}, expected={}",
                    g.console_y + deck_top
                );
            }

            let vb_h = (g.hero_h as f32) * MediaShape::VirtualBoy.relative_scale();
            let vb_bottom = seated_cart_bottom_y(&g, MediaShape::VirtualBoy, vb_h);
            let vb_visible_top = (vb_bottom - vb_h) + vb_h * pad_ratio;
            let vb_expected_top = g.console_y as f32 + (g.console_h as f32) * (43.0 / 120.0);
            assert!(
                (vb_visible_top - vb_expected_top).abs() < 0.01,
                "VirtualBoy at {w}x{h} ({layout:?}): visible_top={vb_visible_top}, expected={vb_expected_top}"
            );
            assert!(
                vb_visible_top > g.console_slot_y as f32,
                "VirtualBoy seated cart ({vb_visible_top}) must tuck behind visor lip (> {})",
                g.console_slot_y
            );

            let snes_h = (g.hero_h as f32) * MediaShape::Snes.relative_scale();
            let snes_bottom = seated_cart_bottom_y(&g, MediaShape::Snes, snes_h);
            assert!(
                (snes_bottom
                    - (g.console_slot_y as f32
                        + MediaShape::Snes.cart_insert_depth_ratio() * snes_h))
                    .abs()
                    < 0.01
            );
        }
    }
}

#[test]
fn trims_transparent_padding_and_fits_synced_cartridge_labels() {
    use nextui_slotlike::cart_renderer::trim_transparent_rgba;
    use nextui_slotlike::cart_shapes::default_label_bounds;
    use nextui_slotlike::media_style::{MediaShape, MediaStyle};

    let mut padded = vec![0u8; 500 * 500 * 4];
    for y in 0..206u32 {
        for x in 0..233u32 {
            let idx = ((y * 500 + x) * 4) as usize;
            padded[idx] = (x % 251) as u8;
            padded[idx + 1] = (y % 251) as u8;
            padded[idx + 2] = 180;
            padded[idx + 3] = 255;
        }
    }
    let (trimmed, tw, th) = trim_transparent_rgba(padded, 500, 500);
    assert_eq!((tw, th), (233, 206));
    assert_eq!(trimmed.len(), 233 * 206 * 4);

    let full_bleed = vec![255u8; 64 * 48 * 4];
    let (same, sw, sh) = trim_transparent_rgba(full_bleed, 64, 48);
    assert_eq!((sw, sh), (64, 48));
    assert_eq!(same.len(), 64 * 48 * 4);

    let bh = 212;
    for (tag, min_ar, max_ar) in [
        ("GB", 1.10, 1.20),
        ("GBC", 1.10, 1.20),
        ("GBA", 1.90, 2.02),
        ("GG", 1.33, 1.43),
        ("MD", 1.18, 1.30),
        ("N64", 0.84, 0.92),
        ("FC", 0.58, 0.64),
        ("SFC", 2.30, 2.40),
        ("NGPC", 1.83, 1.95),
        ("SMS", 5.7, 6.2),
        ("SATURN", 0.64, 0.72),
        ("SEGACD", 0.64, 0.72),
        ("VB", 1.24, 1.34),
        ("FDS", 0.94, 1.04),
        ("32X", 1.66, 1.76),
        ("MSX", 1.44, 1.56),
        ("NDS", 0.88, 0.92),
        ("PSP", 0.55, 0.63),
    ] {
        let style = MediaStyle::for_system(tag, "");
        let bw = (220.0_f32 * style.aspect_ratio).round() as i32 - 8;
        let bounds = default_label_bounds(style.shape, 4, 4, bw, bh);
        let ar = bounds.w as f32 / bounds.h as f32;
        assert!(
            (min_ar..=max_ar).contains(&ar),
            "{tag} ({:?}): label bounds {}x{} have AR {ar:.3}, expected {min_ar}..={max_ar}",
            style.shape,
            bounds.w,
            bounds.h
        );
    }

    for (shape, min_ar, max_ar) in [
        (MediaShape::SuperFamicom, 2.80, 2.98),
        (MediaShape::Famicom, 1.98, 2.12),
        (MediaShape::MegaDriveJp, 1.25, 1.38),
        (MediaShape::SegaMark3, 1.50, 1.62),
        (MediaShape::PcEngineHuCard, 1.15, 1.35),
    ] {
        let style = MediaStyle::for_shape(shape);
        let bw = (220.0_f32 * style.aspect_ratio).round() as i32 - 8;
        let bounds = default_label_bounds(style.shape, 4, 4, bw, bh);
        let ar = bounds.w as f32 / bounds.h as f32;
        assert!(
            (min_ar..=max_ar).contains(&ar),
            "{shape:?}: label bounds {}x{} have AR {ar:.3}, expected {min_ar}..={max_ar}",
            bounds.w,
            bounds.h
        );
    }
}

#[test]
fn for_game_detects_pc_engine_cd_and_psp_umd_media() {
    use nextui_slotlike::cart_renderer::{render_disc_media, render_disc_tray};
    use nextui_slotlike::library::GameEntry;
    use nextui_slotlike::media_style::{MediaShape, MediaStyle};
    use nextui_slotlike::text::TextEngine;

    let make_game = |system_tag: &str, system_name: &str, rom_name: &str| GameEntry {
        id: format!("{system_tag}:{rom_name}"),
        title: "Sample".to_string(),
        raw_name: rom_name.to_string(),
        system_tag: system_tag.to_string(),
        system_name: system_name.to_string(),
        rom_path: PathBuf::from(format!("/tmp/{rom_name}")),
        emu_path: PathBuf::from("/tmp/emu.sh"),
        boxart_path: None,
        rel_path: format!("/Roms/{system_name}/{rom_name}"),
        alias: None,
        region_override: None,
    };

    let pce_cd = make_game("PCE", "PC Engine CD (PCE)", "Rondo of Blood.chd");
    let pce_cue = make_game("PCE", "PC Engine (PCE)", "Ys Book I & II.cue");
    let pce_hucard = make_game("PCE", "PC Engine (PCE)", "Bonk's Adventure.pce");
    assert_eq!(MediaStyle::for_game(&pce_cd).shape, MediaShape::JewelCase);
    assert_eq!(MediaStyle::for_game(&pce_cue).shape, MediaShape::JewelCase);
    assert_eq!(MediaStyle::for_game(&pce_hucard).shape, MediaShape::HuCard);

    let psp = make_game("PSP", "PlayStation Portable (PSP)", "Lumines.iso");
    let psp_style = MediaStyle::for_game(&psp);
    assert_eq!(psp_style.shape, MediaShape::UmdCase);
    assert!((psp_style.aspect_ratio - 0.62).abs() < 0.001);

    let text_engine = TextEngine::load(None).expect("text engine");
    let tray = render_disc_tray(&psp);
    let media = render_disc_media(&psp, &text_engine);
    assert_eq!(tray.height, 220);
    assert_eq!(tray.width, 136);
    assert!(tray.rgba.as_chunks::<4>().0.iter().any(|px| px[3] > 0));
    assert!(media.width == 196 && media.height == 196);
    assert!(media.rgba.as_chunks::<4>().0.iter().any(|px| px[3] > 0));
}

#[test]
fn split_display_title_and_tags_extracts_trailing_tags() {
    use nextui_slotlike::library::split_display_title_and_tags;

    assert_eq!(
        split_display_title_and_tags("Super Metroid (Japan, USA) [!].sfc"),
        ("Super Metroid".to_string(), "(Japan, USA) [!]".to_string())
    );
    assert_eq!(
        split_display_title_and_tags("Fan Game (USA) (Hack) (v1.2.3).zip"),
        ("Fan Game".to_string(), "(USA) (Hack) (v1.2.3)".to_string())
    );
    assert_eq!(
        split_display_title_and_tags("Tetris.gb"),
        ("Tetris".to_string(), String::new())
    );
    assert_eq!(
        split_display_title_and_tags("(Prototype) Mystery [Rev 1].nes"),
        ("(Prototype) Mystery".to_string(), "[Rev 1]".to_string())
    );
}

#[test]
fn picker_disambiguation_tags_and_scan_order_handle_duplicates() {
    use nextui_slotlike::library::picker_disambiguation_tags;

    let sd = TempSd::new("picker_disambig");
    let paths = sd.paths();

    sd.touch("Emus/h700/VB.pak/launch.sh", b"#!/bin/sh\n");
    sd.touch("Roms/Virtual Boy (VB)/Waterworld (USA).zip", b"usa");
    sd.touch("Roms/Virtual Boy (VB)/Waterworld (JP).zip", b"jp");
    sd.touch("Roms/Virtual Boy (VB)/Mario Tennis (World).zip", b"unique");
    sd.touch("Roms/Virtual Boy (VB)/AliasA.zip", b"a");
    sd.touch("Roms/Virtual Boy (VB)/AliasB.zip", b"b");
    sd.touch(
        "Roms/Virtual Boy (VB)/map.txt",
        b"AliasA.zip\tSame Alias\nAliasB.zip\tSame Alias\n",
    );

    let systems = list_rom_systems(&paths, false);
    let games = scan_system_games(&paths, &systems[0]);
    let raw_names: Vec<&str> = games.iter().map(|g| g.raw_name.as_str()).collect();
    assert_eq!(
        raw_names,
        vec![
            "Mario Tennis (World).zip",
            "AliasA.zip",
            "AliasB.zip",
            "Waterworld (JP).zip",
            "Waterworld (USA).zip",
        ]
    );
    assert_eq!(
        picker_disambiguation_tags(&games),
        vec![
            None,
            Some("AliasA.zip".to_string()),
            Some("AliasB.zip".to_string()),
            Some("(JP)".to_string()),
            Some("(USA)".to_string()),
        ]
    );
}

#[test]
fn umd_case_and_inserted_umd_scale_fit_psp_bay() {
    use nextui_slotlike::console_shapes::{deck_and_slot_bounds, inserted_media_width};
    use nextui_slotlike::media_style::MediaShape;
    use nextui_slotlike::theme::{LayoutGeometry, LayoutMode, ThemeRegistry};

    let themes = ThemeRegistry::builtin_only();
    let theme = themes.get(themes.find_index("single-zen"));
    let g = LayoutGeometry::new(640, 480, LayoutMode::SingleHero);

    assert!(
        (MediaShape::UmdCase.relative_scale() - MediaShape::SaturnLongbox.relative_scale()).abs()
            < f32::EPSILON
    );

    let (_, deck_w, _, _) = deck_and_slot_bounds(&g, theme, MediaShape::UmdCase);
    let umd_w = inserted_media_width(&g, theme, MediaShape::UmdCase);
    let inner_rail_w = deck_w as f32 * (119.0 / 400.0);
    let fill = umd_w / inner_rail_w;
    assert!(
        (0.80..1.00).contains(&fill),
        "expected UMD width ({umd_w:.1}px) to fill 80%-100% of PSP inner rails ({inner_rail_w:.1}px), got {:.3}",
        fill
    );
}

#[test]
fn scans_and_loads_roms_inside_nested_subfolders() {
    let sd = TempSd::new("subfolder_roms");
    let paths = sd.paths();

    sd.touch("Emus/h700/GB.pak/launch.sh", b"#!/bin/sh\n");
    sd.touch("Emus/h700/PS.pak/launch.sh", b"#!/bin/sh\n");

    sd.touch(
        "Roms/Game Boy (GB)/Link's Awakening/Link's Awakening.gb",
        b"gb",
    );
    sd.touch("Roms/Game Boy (GB)/Link's Awakening/readme.txt", b"notes");
    sd.touch("Roms/Game Boy (GB)/RPG/Pokemon Red/Pokemon Red.gb", b"gb");

    sd.touch(
        "Roms/PlayStation (PS)/Castlevania/Castlevania.cue",
        b"FILE \"Castlevania.bin\" BINARY\n  TRACK 01 MODE2/2352\n",
    );
    sd.touch("Roms/PlayStation (PS)/Castlevania/Castlevania.bin", b"bin");

    let systems = list_rom_systems(&paths, false);
    assert_eq!(systems.len(), 2);

    let gb = systems.iter().find(|s| s.tag == "GB").unwrap();
    let gb_games = scan_system_games(&paths, gb);
    let gb_titles: Vec<&str> = gb_games.iter().map(|g| g.title.as_str()).collect();
    assert_eq!(gb_titles, vec!["Link's Awakening", "Pokemon Red"]);

    let ps = systems.iter().find(|s| s.tag == "PS").unwrap();
    let ps_games = scan_system_games(&paths, ps);
    assert_eq!(ps_games.len(), 1);
    assert_eq!(ps_games[0].raw_name, "Castlevania.cue");

    let col_path = paths.collection_path("Slotlike");
    assert!(add_to_collection(&col_path, &gb_games[0].rel_path).unwrap());
    assert!(add_to_collection(&col_path, &gb_games[1].rel_path).unwrap());
    let loaded = load_collection(&paths, "Slotlike", false);
    assert_eq!(loaded.games.len(), 2);
    assert_eq!(loaded.games[0].title, "Link's Awakening");
    assert_eq!(loaded.games[1].title, "Pokemon Red");
}

#[test]
fn scans_megadrive_md_and_pico8_p8_png_while_ignoring_readme_md() {
    let sd = TempSd::new("md_and_p8_png");
    let paths = sd.paths();

    sd.touch("Emus/h700/MD.pak/launch.sh", b"#!/bin/sh\n");
    sd.touch("Emus/h700/PICO.pak/launch.sh", b"#!/bin/sh\n");

    sd.touch("Roms/Sega Mega Drive (MD)/Sonic the Hedgehog.md", b"md");
    sd.touch("Roms/Sega Mega Drive (MD)/README.md", b"# readme");
    sd.touch("Roms/PICO-8 (PICO)/Celeste.p8.png", b"png");
    sd.touch("Roms/PICO-8 (PICO)/preview.png", b"png");

    let systems = list_rom_systems(&paths, false);
    assert_eq!(systems.len(), 2);

    let md = systems.iter().find(|s| s.tag == "MD").unwrap();
    let md_games = scan_system_games(&paths, md);
    assert_eq!(md_games.len(), 1);
    assert_eq!(md_games[0].raw_name, "Sonic the Hedgehog.md");

    let pico = systems.iter().find(|s| s.tag == "PICO").unwrap();
    let pico_games = scan_system_games(&paths, pico);
    assert_eq!(pico_games.len(), 1);
    assert_eq!(pico_games[0].raw_name, "Celeste.p8.png");
}

#[test]
fn detects_minarch_vs_standalone_emulator_launch_scripts() {
    use nextui_slotlike::library::is_minarch_emu;

    let sd = TempSd::new("minarch_detect");
    let paths = sd.paths();

    sd.touch(
        "Emus/h700/GB.pak/launch.sh",
        b"#!/bin/sh\nminarch.elf \"$CORES_PATH/gambatte_libretro.so\" \"$1\"\n",
    );
    sd.touch(
        "Emus/h700/NDS.pak/launch.sh",
        b"#!/bin/sh\n./dsperate \"$1\"\n",
    );

    assert!(is_minarch_emu(
        &paths.sdcard.join("Emus/h700/GB.pak/launch.sh")
    ));
    assert!(!is_minarch_emu(
        &paths.sdcard.join("Emus/h700/NDS.pak/launch.sh")
    ));
    assert!(!is_minarch_emu(
        &paths.sdcard.join("Emus/h700/MISSING.pak/launch.sh")
    ));
}

#[test]
fn write_pak_launch_cmd_escapes_quotes_without_touching_recent() {
    use nextui_slotlike::library::write_pak_launch_cmd;

    let sd = TempSd::new("pak_launch_cmd");
    let paths = sd.paths();
    let next_path = sd.root.join("next");
    let recent_path = paths.recent_path();
    fs::create_dir_all(recent_path.parent().unwrap()).unwrap();
    fs::write(&recent_path, "/Roms/GB/Original.gb\tOriginal\n").unwrap();

    let pak_launch = sd.root.join("Tools/h700/Bob's Settings.pak/launch.sh");
    write_pak_launch_cmd(&next_path, &pak_launch).unwrap();

    let written = fs::read_to_string(&next_path).unwrap();
    assert_eq!(
        written,
        format!(
            "'{}'\n",
            pak_launch.to_string_lossy().replace('\'', "'\\''")
        )
    );
    assert_eq!(
        fs::read_to_string(&recent_path).unwrap(),
        "/Roms/GB/Original.gb\tOriginal\n"
    );
}

#[test]
fn parse_rom_region_extracts_no_intro_and_goodtools_tags() {
    use nextui_slotlike::media_style::{parse_rom_region, GameRegion};

    assert_eq!(
        parse_rom_region("Chrono Trigger (Japan).sfc"),
        Some(GameRegion::Japan)
    );
    assert_eq!(
        parse_rom_region("Akumajou Densetsu (J) [!].nes"),
        Some(GameRegion::Japan)
    );
    assert_eq!(
        parse_rom_region("Terranigma (Europe) (En,Fr,De).sfc"),
        Some(GameRegion::Europe)
    );
    assert_eq!(
        parse_rom_region("Sonic the Hedgehog (E) [!].md"),
        Some(GameRegion::Europe)
    );
    assert_eq!(
        parse_rom_region("Shenmue (PAL).cdi"),
        Some(GameRegion::Europe)
    );
    assert_eq!(
        parse_rom_region("Soleil (France).md"),
        Some(GameRegion::Europe)
    );
    assert_eq!(
        parse_rom_region("Super Metroid (USA).sfc"),
        Some(GameRegion::Usa)
    );
    assert_eq!(
        parse_rom_region("Sonic (USA, Europe).md"),
        Some(GameRegion::Usa)
    );
    assert_eq!(
        parse_rom_region("Super Metroid (Japan, USA).sfc"),
        Some(GameRegion::Japan)
    );
    assert_eq!(parse_rom_region("Tetris (World) (Rev 1) [!].gb"), None);
    assert_eq!(parse_rom_region("Chrono Trigger.sfc"), None);
}

#[test]
fn media_style_resolves_all_regional_variants_and_sidecar_override() {
    use nextui_slotlike::library::GameEntry;
    use nextui_slotlike::media_style::{GameRegion, MediaShape, MediaStyle};

    let make_game = |tag: &str, raw_name: &str, region_override: Option<GameRegion>| GameEntry {
        id: format!("{tag}:{raw_name}"),
        title: "Sample".to_string(),
        raw_name: raw_name.to_string(),
        system_tag: tag.to_string(),
        system_name: tag.to_string(),
        rom_path: PathBuf::from(format!("/tmp/{raw_name}")),
        emu_path: PathBuf::from("/tmp/emu.sh"),
        boxart_path: None,
        rel_path: format!("/Roms/{tag}/{raw_name}"),
        alias: None,
        region_override,
    };

    assert_eq!(
        MediaStyle::for_game(&make_game("NES", "Mario (Japan).nes", None)).shape,
        MediaShape::Famicom
    );
    assert_eq!(
        MediaStyle::for_game(&make_game("SNES", "Mario (Japan).sfc", None)).shape,
        MediaShape::SuperFamicom
    );
    assert_eq!(
        MediaStyle::for_game(&make_game("SNES", "Terranigma (Europe).sfc", None)).shape,
        MediaShape::SuperFamicom
    );
    assert_eq!(
        MediaStyle::for_game(&make_game("MD", "Pulseman (Japan).md", None)).shape,
        MediaShape::MegaDriveJp
    );
    assert_eq!(
        MediaStyle::for_game(&make_game("SMS", "Phantasy Star (Japan).sms", None)).shape,
        MediaShape::SegaMark3
    );
    assert_eq!(
        MediaStyle::for_game(&make_game("PCE", "PC Genjin (Japan).pce", None)).shape,
        MediaShape::PcEngineHuCard
    );
    assert_eq!(
        MediaStyle::for_game(&make_game("SAT", "NiGHTS (Japan).chd", None)).shape,
        MediaShape::SaturnJewelCase
    );
    assert_eq!(
        MediaStyle::for_game(&make_game("SEGACD", "Sonic CD (Japan).chd", None)).shape,
        MediaShape::MegaCdCase
    );
    assert_eq!(
        MediaStyle::for_game(&make_game("SEGACD", "Sonic CD (Europe).chd", None)).shape,
        MediaShape::MegaCdCase
    );
    assert_eq!(
        MediaStyle::for_game(&make_game("DC", "Shenmue (Europe).cdi", None)).shape,
        MediaShape::DreamcastPalCase
    );

    // Sidecar override takes precedence over ROM filename tag
    assert_eq!(
        MediaStyle::for_game(&make_game(
            "SNES",
            "Chrono Trigger (USA).sfc",
            Some(GameRegion::Japan)
        ))
        .shape,
        MediaShape::SuperFamicom
    );
    assert_eq!(
        MediaStyle::for_game(&make_game(
            "SNES",
            "Chrono Trigger (Japan).sfc",
            Some(GameRegion::Usa)
        ))
        .shape,
        MediaShape::Snes
    );
}

#[test]
fn famicom_uses_iconic_per_game_and_deterministic_rainbow_colors() {
    use nextui_slotlike::library::GameEntry;
    use nextui_slotlike::media_style::{MediaShape, MediaStyle};
    use nextui_slotlike::sdl::Color;

    let make_fc = |title: &str| GameEntry {
        id: title.to_string(),
        title: title.to_string(),
        raw_name: format!("{title} (Japan).nes"),
        system_tag: "NES".to_string(),
        system_name: "Famicom".to_string(),
        rom_path: PathBuf::from(format!("/tmp/{title}.nes")),
        emu_path: PathBuf::from("/tmp/emu.sh"),
        boxart_path: None,
        rel_path: format!("/Roms/NES/{title}.nes"),
        alias: None,
        region_override: None,
    };

    let kirby = MediaStyle::for_game(&make_fc("Hoshi no Kirby"));
    assert_eq!(kirby.shape, MediaShape::Famicom);
    assert_eq!(kirby.shell_color, Color::rgb(232, 138, 170));

    let dq = MediaStyle::for_game(&make_fc("Dragon Quest III"));
    assert_eq!(dq.shell_color, Color::rgb(44, 48, 56));

    let smb3 = MediaStyle::for_game(&make_fc("Super Mario Bros. 3"));
    assert_eq!(smb3.shell_color, Color::rgb(226, 174, 36));

    let custom_a = MediaStyle::for_game(&make_fc("Obscure Famicom Gem"));
    let custom_b = MediaStyle::for_game(&make_fc("Obscure Famicom Gem"));
    assert_eq!(custom_a.shape, MediaShape::Famicom);
    assert_eq!(custom_a.shell_color, custom_b.shell_color);
}

#[test]
fn save_region_override_and_collection_load_apply_sidecar() {
    use nextui_slotlike::library::{
        clear_region_override, resolve_region_override, save_region_override,
    };
    use nextui_slotlike::media_style::{GameRegion, MediaShape, MediaStyle};

    let sd = TempSd::new("region_sidecar");
    let paths = sd.paths();

    sd.touch("Emus/h700/SNES.pak/launch.sh", b"#!/bin/sh\n");
    let rom = sd.touch(
        "Roms/Super Nintendo (SNES)/Chrono Trigger (USA).sfc",
        b"rom",
    );
    sd.touch(
        "Collections/Slotlike.txt",
        b"/Roms/Super Nintendo (SNES)/Chrono Trigger (USA).sfc\n",
    );

    save_region_override(&rom, GameRegion::Japan).unwrap();
    assert_eq!(resolve_region_override(&rom, None), Some(GameRegion::Japan));

    let col = load_collection(&paths, "Slotlike", false);
    assert_eq!(col.games.len(), 1);
    assert_eq!(col.games[0].region_override, Some(GameRegion::Japan));
    assert_eq!(
        MediaStyle::for_game(&col.games[0]).shape,
        MediaShape::SuperFamicom
    );

    clear_region_override(&rom);
    assert_eq!(resolve_region_override(&rom, None), None);
    let col_cleared = load_collection(&paths, "Slotlike", false);
    assert_eq!(col_cleared.games[0].region_override, None);
    assert_eq!(
        MediaStyle::for_game(&col_cleared.games[0]).shape,
        MediaShape::Snes
    );
}

#[test]
fn screenscraper_regional_ranking_promotes_detected_region() {
    use nextui_slotlike::media_style::GameRegion;
    use nextui_slotlike::scraper::client::{
        load_regions_preference_for_game, parse_game_info_json,
    };
    use nextui_slotlike::scraper::systems::ScrapeKind;

    let sd = TempSd::new("ss_region_rank");
    let cfg = sd.root.join("scraper.cfg");
    fs::write(&cfg, "regions=us,wor,eu,jp\n").unwrap();

    let jp_regions = load_regions_preference_for_game(&cfg, Some(GameRegion::Japan));
    assert_eq!(jp_regions.first().map(String::as_str), Some("jp"));
    assert_eq!(jp_regions, vec!["jp", "us", "wor", "eu"]);

    let eu_regions = load_regions_preference_for_game(&cfg, Some(GameRegion::Europe));
    assert_eq!(eu_regions, vec!["eu", "us", "wor", "jp"]);

    let sample_json = r#"{
      "response": {
        "jeu": {
          "id": "42",
          "noms": [
            {"region": "us", "text": "EarthBound"},
            {"region": "jp", "text": "Mother 2"}
          ],
          "dates": [{"region": "jp", "text": "1994-08-27"}],
          "medias": [
            {"type": "support-texture", "region": "us", "url": "https://cdn.example/us.png"},
            {"type": "support-texture", "region": "jp", "url": "https://cdn.example/jp.png"}
          ]
        }
      }
    }"#;

    let jp_match = parse_game_info_json(sample_json, ScrapeKind::Cartridge, &jp_regions).unwrap();
    assert_eq!(jp_match.title, "Mother 2");
    assert_eq!(jp_match.cover_options[0].region, "JP");
    assert_eq!(jp_match.cover_options[1].region, "US");
}
