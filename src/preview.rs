use std::fs;
use std::path::{Path, PathBuf};

use image::{Rgba, RgbaImage};

use crate::library::{GameEntry, ShelfCollection};

const ART_SIZE: u32 = 256;

pub fn build_preview_library() -> ShelfCollection {
    let art_dir = std::env::temp_dir().join("slotlike-preview");
    let cart_art = art_dir.join("preview_cart_art.png");
    let disc_art = art_dir.join("preview_disc_art.png");

    let cart_art_path = ensure_preview_art(&cart_art, render_scifi_cart_art);
    let disc_art_path = ensure_preview_art(&disc_art, render_gothic_disc_art);

    let games = vec![
        preview_entry(
            "GBA",
            "Game Boy Advance",
            "Metroid Fusion",
            "Metroid Fusion (USA).gba",
            cart_art_path,
        ),
        preview_entry(
            "PS",
            "PlayStation",
            "Castlevania: Symphony of the Night",
            "Castlevania - Symphony of the Night (USA).chd",
            disc_art_path,
        ),
        preview_entry("GB", "Game Boy", "Tetris", "Tetris (World).gb", None),
        preview_entry(
            "DC",
            "Dreamcast",
            "Jet Set Radio",
            "Jet Set Radio (USA).cdi",
            None,
        ),
    ];

    ShelfCollection {
        name: "Slotlike".to_string(),
        games,
    }
}

fn preview_entry(
    tag: &str,
    system_name: &str,
    title: &str,
    raw_name: &str,
    boxart_path: Option<PathBuf>,
) -> GameEntry {
    let rel_path = format!("/Roms/{tag}/{raw_name}");
    GameEntry {
        id: format!("preview:{rel_path}"),
        title: title.to_string(),
        raw_name: raw_name.to_string(),
        system_tag: tag.to_string(),
        system_name: system_name.to_string(),
        rom_path: PathBuf::from(&rel_path),
        emu_path: PathBuf::from(format!("/Emus/{tag}.pak/launch.sh")),
        boxart_path,
        rel_path,
        alias: None,
        region_override: None,
    }
}

fn ensure_preview_art(path: &Path, generator: fn() -> RgbaImage) -> Option<PathBuf> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).ok()?;
    }
    let img = generator();
    img.save(path).ok()?;
    Some(path.to_path_buf())
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    let u = t.clamp(0.0, 1.0);
    ((a as f32) + ((b as f32) - (a as f32)) * u).round() as u8
}

fn blend_rgba(dst: Rgba<u8>, src: Rgba<u8>) -> Rgba<u8> {
    let sa = src[3] as f32 / 255.0;
    let inv = 1.0 - sa;
    Rgba([
        (src[0] as f32 * sa + dst[0] as f32 * inv).round() as u8,
        (src[1] as f32 * sa + dst[1] as f32 * inv).round() as u8,
        (src[2] as f32 * sa + dst[2] as f32 * inv).round() as u8,
        255,
    ])
}

fn render_scifi_cart_art() -> RgbaImage {
    let mut img = RgbaImage::new(ART_SIZE, ART_SIZE);
    let cx = ART_SIZE as f32 * 0.5;
    let cy = ART_SIZE as f32 * 0.44;

    for y in 0..ART_SIZE {
        let v = y as f32 / ART_SIZE as f32;
        for x in 0..ART_SIZE {
            let u = x as f32 / ART_SIZE as f32;

            let r = lerp_u8(16, 48, v) + ((u * 26.0) as u8);
            let g = lerp_u8(28, 128, (1.0 - v).powf(1.4));
            let b = lerp_u8(68, 152, 1.0 - (v - 0.45).abs() * 1.4);
            let mut px = Rgba([r, g, b, 255]);

            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let dist = (dx * dx + dy * dy).sqrt();

            if dist < 56.0 {
                let shade = ((56.0 - dist) / 56.0).sqrt();
                let glow = Rgba([
                    lerp_u8(34, 96, shade),
                    lerp_u8(170, 248, shade),
                    lerp_u8(210, 232, shade),
                    235,
                ]);
                px = blend_rgba(px, glow);
            }
            if (dist - 74.0).abs() < 4.5 && dy.abs() < 42.0 {
                px = blend_rgba(px, Rgba([255, 168, 72, 210]));
            }

            let ridge = 0.64 + 0.05 * (u * 14.0).sin() + 0.025 * (u * 31.0).cos();
            if v > ridge {
                let ground = if v > ridge + 0.02 {
                    let grid_x = ((u * 16.0).fract() - 0.5).abs() < 0.04;
                    let grid_y = (((v - 0.64) * 24.0).fract() - 0.5).abs() < 0.07;
                    if grid_x || grid_y {
                        Rgba([62, 232, 206, 200])
                    } else {
                        Rgba([14, 18, 36, 255])
                    }
                } else {
                    Rgba([255, 126, 56, 230])
                };
                px = blend_rgba(px, ground);
            }

            let star_hash = (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)) & 0x3FF;
            if v < 0.58 && star_hash == 7 {
                px = Rgba([244, 250, 255, 255]);
            }

            img.put_pixel(x, y, px);
        }
    }
    img
}

fn render_gothic_disc_art() -> RgbaImage {
    let mut img = RgbaImage::new(ART_SIZE, ART_SIZE);
    let cx = ART_SIZE as f32 * 0.5;
    let cy = ART_SIZE as f32 * 0.40;

    for y in 0..ART_SIZE {
        let v = y as f32 / ART_SIZE as f32;
        for x in 0..ART_SIZE {
            let u = x as f32 / ART_SIZE as f32;

            let r = lerp_u8(28, 134, v.powf(1.2));
            let g = lerp_u8(18, 32, 1.0 - (v - 0.5).abs());
            let b = lerp_u8(54, 96, 1.0 - v * 0.45);
            let mut px = Rgba([r, g, b, 255]);

            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let dist = (dx * dx + dy * dy).sqrt();

            if dist < 84.0 {
                let halo = ((84.0 - dist) / 84.0).powi(2);
                px = blend_rgba(px, Rgba([228, 178, 198, (halo * 95.0) as u8]));
            }
            if dist < 54.0 {
                let crater = ((u * 28.0).sin() * (v * 28.0).cos() * 14.0) as i16;
                let mr = (242 + crater).clamp(180, 255) as u8;
                let mg = (230 + crater).clamp(170, 250) as u8;
                let mb = (212 + crater).clamp(160, 240) as u8;
                px = blend_rgba(px, Rgba([mr, mg, mb, 248]));
            }

            if (dist - 66.0).abs() < 2.2 || (dist - 76.0).abs() < 1.4 {
                px = blend_rgba(px, Rgba([218, 168, 78, 195]));
            }

            let tower_l = (u - 0.24).abs() < 0.045 && v > 0.46;
            let tower_c = (u - 0.50).abs() < 0.065 && v > 0.34;
            let tower_r = (u - 0.76).abs() < 0.045 && v > 0.48;
            let base_wall = v > 0.68 + 0.02 * (u * 22.0).sin();
            if tower_l || tower_c || tower_r || base_wall {
                px = blend_rgba(px, Rgba([16, 14, 24, 250]));
            }

            if (u - 0.50).abs() < 0.022 && (v - 0.52).abs() < 0.032 {
                px = blend_rgba(px, Rgba([238, 92, 68, 225]));
            }

            img.put_pixel(x, y, px);
        }
    }
    img
}
