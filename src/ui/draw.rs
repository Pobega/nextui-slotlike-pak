use std::fs;

use crate::art_cache::ArtCache;
use crate::cart_renderer::disc_well_layout;
use crate::library::GameEntry;
use crate::media_style::MediaStyle;
use crate::sdl::{Color, SdlFPoint, SdlFRect, SdlRect, SdlRenderer, SdlTexture};
use crate::text::TextEngine;
use crate::ui::anim::{ease_in_cubic, ease_out_cubic, InsertPhase, LaunchAnimKind};

const SHELF_WOOD_TOP: Color = Color::rgb(78, 63, 52);
const SHELF_WOOD_FACE: Color = Color::rgb(52, 41, 34);
const SHELF_WOOD_EDGE: Color = Color::rgb(31, 24, 20);
const UI_TEXT_PRIMARY: Color = Color::rgb(245, 244, 238);
const UI_TEXT_MUTED: Color = Color::rgb(176, 178, 184);

#[derive(Clone, Copy, Debug)]
pub struct UiMetrics {
    pub width: i32,
    pub height: i32,
    pub pad_x: i32,
    pub header_h: i32,
    pub shelf_y: i32,
    pub cart_h: i32,
    pub cart_spacing: f32,
    pub title_size: f32,
    pub sub_size: f32,
    pub hint_size: f32,
}

impl UiMetrics {
    pub fn from_size(width: i32, height: i32) -> Self {
        let pad_x = (width as f32 * 0.038).round() as i32;
        let header_h = (height as f32 * 0.12).round() as i32;
        let shelf_y = (height as f32 * 0.67).round() as i32;
        let cart_h = (height as f32 * 0.42).round().clamp(160.0, 310.0) as i32;
        let cart_spacing = (width as f32 * 0.29).clamp(165.0, 290.0);
        let title_size = (height as f32 * 0.046).clamp(18.0, 30.0);
        let sub_size = (height as f32 * 0.031).clamp(13.0, 20.0);
        let hint_size = (height as f32 * 0.027).clamp(12.0, 17.0);
        Self {
            width,
            height,
            pad_x,
            header_h,
            shelf_y,
            cart_h,
            cart_spacing,
            title_size,
            sub_size,
            hint_size,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SystemStatus {
    pub time_str: String,
    pub battery_pct: Option<u8>,
    pub charging: bool,
}

impl SystemStatus {
    pub fn read_live() -> Self {
        let time_str = current_local_hhmm();
        let (battery_pct, charging) = read_battery_sysfs();
        Self {
            time_str,
            battery_pct,
            charging,
        }
    }
}

pub fn draw_backdrop(renderer: &SdlRenderer, m: &UiMetrics, bg: Color, accent: Color) {
    renderer.clear(bg);

    let band_count = 6;
    let band_h = m.shelf_y / band_count;
    for i in 0..band_count {
        let t = 1.0 - (i as f32 / band_count as f32);
        let glow = Color::rgba(accent.r, accent.g, accent.b, (t * 20.0) as u8);
        renderer.fill_rect(
            SdlRect {
                x: 0,
                y: i * band_h,
                w: m.width,
                h: band_h + 1,
            },
            glow,
        );
    }

    renderer.fill_rect(
        SdlRect {
            x: 0,
            y: m.shelf_y,
            w: m.width,
            h: m.height - m.shelf_y,
        },
        Color::rgba(8, 9, 12, 85),
    );
}

pub fn draw_header(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    m: &UiMetrics,
    collection_name: &str,
    game_idx: usize,
    game_count: usize,
    status: &SystemStatus,
) {
    let top_y = (m.header_h / 2) - 12;
    let label = if collection_name.trim().is_empty() {
        "Slotlike"
    } else {
        collection_name.trim()
    };

    let pill_w = text.measure_width(label, m.sub_size) + 24;
    let pill_h = (m.sub_size * 1.65).round() as i32;
    renderer.fill_rect(
        SdlRect {
            x: m.pad_x,
            y: top_y - 3,
            w: pill_w,
            h: pill_h,
        },
        Color::rgba(255, 255, 255, 22),
    );
    renderer.draw_rect(
        SdlRect {
            x: m.pad_x,
            y: top_y - 3,
            w: pill_w,
            h: pill_h,
        },
        Color::rgba(255, 255, 255, 44),
    );
    text.draw_ui(
        renderer,
        label,
        m.pad_x + 12,
        top_y + 1,
        m.sub_size,
        UI_TEXT_PRIMARY,
    );

    if game_count > 0 {
        let counter = format!("{} / {}", game_idx + 1, game_count);
        text.draw_ui(
            renderer,
            &counter,
            m.pad_x + pill_w + 14,
            top_y + 2,
            m.hint_size,
            UI_TEXT_MUTED,
        );
    }

    let bat_text = match (status.battery_pct, status.charging) {
        (Some(pct), true) => format!("{}  {}%+", status.time_str, pct),
        (Some(pct), false) => format!("{}  {}%", status.time_str, pct),
        (None, _) => status.time_str.clone(),
    };
    let bw = text.measure_width(&bat_text, m.hint_size);
    text.draw_ui(
        renderer,
        &bat_text,
        m.width - m.pad_x - bw,
        top_y + 2,
        m.hint_size,
        UI_TEXT_MUTED,
    );
}

pub fn draw_shelf_ledge(renderer: &SdlRenderer, m: &UiMetrics) {
    let ledge_h = 18;
    renderer.fill_rect(
        SdlRect {
            x: 0,
            y: m.shelf_y,
            w: m.width,
            h: 4,
        },
        SHELF_WOOD_TOP,
    );
    renderer.fill_rect(
        SdlRect {
            x: 0,
            y: m.shelf_y + 4,
            w: m.width,
            h: ledge_h - 4,
        },
        SHELF_WOOD_FACE,
    );
    renderer.fill_rect(
        SdlRect {
            x: 0,
            y: m.shelf_y + ledge_h,
            w: m.width,
            h: 5,
        },
        SHELF_WOOD_EDGE,
    );
    renderer.draw_line(
        0,
        m.shelf_y,
        m.width,
        m.shelf_y,
        Color::rgba(255, 240, 220, 48),
    );
}

#[allow(clippy::too_many_arguments)]
pub fn draw_carousel(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    cache: &mut ArtCache,
    m: &UiMetrics,
    games: &[GameEntry],
    focused_idx: usize,
    scroll_pos: f32,
    scroll_vel: f32,
    insert_phase: InsertPhase,
) {
    if games.is_empty() {
        return;
    }

    let center_x = m.width as f32 * 0.5;
    let mut indices: Vec<usize> = (0..games.len())
        .filter(|&i| (i as f32 - scroll_pos).abs() <= 3.6)
        .collect();
    indices.sort_by(|&a, &b| {
        let da = (a as f32 - scroll_pos).abs();
        let db = (b as f32 - scroll_pos).abs();
        db.partial_cmp(&da).unwrap_or(std::cmp::Ordering::Equal)
    });

    let disc_pose = compute_disc_anim_pose(insert_phase, m.height as f32 * 0.50);

    let (neighbor_alpha, focus_lift_extra, focus_drop_y, bezel_progress) = match insert_phase {
        InsertPhase::Idle => (1.0f32, 0.0f32, 0.0f32, 0.0f32),
        InsertPhase::Inserting {
            kind: LaunchAnimKind::Cartridge,
            elapsed,
            total,
            ..
        } => {
            let p = (elapsed / total).clamp(0.0, 1.0);
            let n_alpha = (1.0 - p * 3.0).clamp(0.0, 1.0);
            if p < 0.32 {
                let k = ease_out_cubic(p / 0.32);
                (n_alpha, -22.0 * k, 0.0, k)
            } else {
                let k = ease_in_cubic(((p - 0.32) / 0.40).clamp(0.0, 1.0));
                (n_alpha, -22.0, k * (m.height as f32 * 0.48), 1.0)
            }
        }
        InsertPhase::PreviewHold {
            kind: LaunchAnimKind::Cartridge,
            ..
        } => (0.0, -22.0, m.height as f32 * 0.48, 1.0),
        InsertPhase::Ejecting {
            kind: LaunchAnimKind::Cartridge,
            elapsed,
            total,
            ..
        } => {
            let p = (elapsed / total).clamp(0.0, 1.0);
            let k = ease_out_cubic(p);
            let n_alpha = p;
            let drop = (1.0 - k) * (m.height as f32 * 0.42);
            (n_alpha, 0.0, drop, 1.0 - k)
        }
        InsertPhase::Inserting {
            kind: LaunchAnimKind::Disc,
            ..
        }
        | InsertPhase::PreviewHold {
            kind: LaunchAnimKind::Disc,
            ..
        }
        | InsertPhase::Ejecting {
            kind: LaunchAnimKind::Disc,
            ..
        } => {
            let pose = disc_pose.as_ref().expect("disc pose present");
            (pose.neighbor_alpha, 0.0, 0.0, pose.bezel_progress)
        }
    };

    for idx in indices {
        let game = &games[idx];
        let dist = idx as f32 - scroll_pos;
        let abs_dist = dist.abs();
        let focus_t = (1.0 - abs_dist).clamp(0.0, 1.0);
        let is_focused = idx == focused_idx;

        if is_focused {
            if let Some(pose) = &disc_pose {
                let cx = center_x + dist * m.cart_spacing;
                draw_focused_disc_case(renderer, text, cache, m, game, cx, focus_t, pose);
                continue;
            }
        }

        let alpha_f = if is_focused {
            1.0
        } else {
            (1.0 - abs_dist * 0.24).clamp(0.25, 0.92) * neighbor_alpha
        };
        if alpha_f <= 0.02 {
            continue;
        }

        let scale = 0.78 + 0.32 * focus_t;
        let lift_y = -18.0 * focus_t + if is_focused { focus_lift_extra } else { 0.0 };
        let drop_y = if is_focused { focus_drop_y } else { 0.0 };

        let style = MediaStyle::for_system(&game.system_tag, &game.title);
        let draw_h = (m.cart_h as f32) * scale;
        let draw_w = draw_h * style.aspect_ratio;
        let cx = center_x + dist * m.cart_spacing;
        let resting_bottom = m.shelf_y as f32 - 2.0;
        let dst_y = resting_bottom - draw_h + lift_y + drop_y;
        let dst_x = cx - draw_w * 0.5;

        if drop_y <= 6.0 {
            draw_contact_shadow(
                renderer,
                cx as i32,
                m.shelf_y - 1,
                (draw_w * 0.84) as i32,
                focus_t,
                alpha_f,
            );
        }

        let angle_deg = if is_focused && !insert_phase.is_busy() {
            (scroll_vel * -0.55).clamp(-6.5, 6.5) as f64
        } else {
            (dist * 1.4).clamp(-4.0, 4.0) as f64
        };

        let priority = abs_dist < 1.5;
        if let Some(tex) = cache.get_or_render(renderer, text, game, priority) {
            let alpha_u8 = (alpha_f * 255.0).round() as u8;
            tex.set_alpha(alpha_u8);
            let tint = (195.0 + 60.0 * focus_t).round() as u8;
            tex.set_color_mod(tint, tint, tint);
            let dst = SdlFRect {
                x: dst_x,
                y: dst_y,
                w: draw_w,
                h: draw_h,
            };
            let center = SdlFPoint {
                x: draw_w * 0.5,
                y: draw_h * 0.5,
            };
            renderer.copy_ex_f(tex, dst, angle_deg, Some(center));
        } else {
            renderer.fill_rect(
                SdlRect {
                    x: dst_x as i32,
                    y: dst_y as i32,
                    w: draw_w as i32,
                    h: draw_h as i32,
                },
                style.shell_color.with_alpha((alpha_f * 160.0) as u8),
            );
        }
    }

    if bezel_progress > 0.01 {
        let active_style = MediaStyle::for_system(
            &games[focused_idx].system_tag,
            &games[focused_idx].title,
        );
        if let Some(pose) = &disc_pose {
            draw_disc_drive_bezel(renderer, m, &active_style, bezel_progress, pose.led_active);
        } else {
            draw_console_slot_bezel(renderer, m, &active_style, bezel_progress);
        }
    }
}

struct DiscAnimPose {
    neighbor_alpha: f32,
    case_lift_extra: f32,
    case_alpha: f32,
    cover_angle_deg: f32,
    disc_scale: f32,
    disc_lift_y: f32,
    disc_drop_y: f32,
    disc_rot_deg: f32,
    bezel_progress: f32,
    led_active: bool,
}

fn compute_disc_anim_pose(insert_phase: InsertPhase, drop_dist: f32) -> Option<DiscAnimPose> {
    match insert_phase {
        InsertPhase::Inserting {
            kind: LaunchAnimKind::Disc,
            elapsed,
            total,
            ..
        }
        | InsertPhase::PreviewHold {
            kind: LaunchAnimKind::Disc,
            elapsed,
            total,
        } => {
            let p = if matches!(insert_phase, InsertPhase::PreviewHold { .. }) {
                1.0
            } else {
                (elapsed / total).clamp(0.0, 1.0)
            };
            let neighbor_alpha = (1.0 - p * 3.4).clamp(0.0, 1.0);

            let open_k = ease_out_cubic((p / 0.34).clamp(0.0, 1.0));
            let case_lift_extra = -18.0 * open_k;
            let cover_angle_deg = 118.0 * open_k;
            let bezel_progress = open_k;

            let case_alpha = if p < 0.34 {
                1.0
            } else if p < 0.54 {
                1.0 - 0.85 * ease_out_cubic((p - 0.34) / 0.20)
            } else {
                0.15 * (1.0 - ((p - 0.54) / 0.16).clamp(0.0, 1.0))
            };

            let pop_k = if p < 0.34 {
                0.0
            } else {
                ease_out_cubic(((p - 0.34) / 0.20).clamp(0.0, 1.0))
            };
            let disc_scale = 1.0 + 0.08 * pop_k;
            let disc_lift_y = -10.0 * pop_k;

            let disc_drop_y = if p < 0.54 {
                0.0
            } else {
                ease_in_cubic(((p - 0.54) / 0.30).clamp(0.0, 1.0)) * drop_dist
            };

            let disc_rot_deg = if p < 0.34 {
                0.0
            } else if p < 0.54 {
                85.0 * ease_in_cubic((p - 0.34) / 0.20)
            } else if p < 0.84 {
                let t = (p - 0.54) / 0.30;
                85.0 + 335.0 * t.powf(1.2)
            } else {
                420.0 + 160.0 * ((p - 0.84) / 0.16)
            };

            Some(DiscAnimPose {
                neighbor_alpha,
                case_lift_extra,
                case_alpha,
                cover_angle_deg,
                disc_scale,
                disc_lift_y,
                disc_drop_y,
                disc_rot_deg,
                bezel_progress,
                led_active: p >= 0.54,
            })
        }
        InsertPhase::Ejecting {
            kind: LaunchAnimKind::Disc,
            elapsed,
            total,
            ..
        } => {
            let p = (elapsed / total).clamp(0.0, 1.0);
            let neighbor_alpha = ((p - 0.88) / 0.12).clamp(0.0, 1.0);

            if p < 0.36 {
                let k = ease_out_cubic(p / 0.36);
                Some(DiscAnimPose {
                    neighbor_alpha,
                    case_lift_extra: -18.0,
                    case_alpha: k,
                    cover_angle_deg: 118.0,
                    disc_scale: 1.08,
                    disc_lift_y: -10.0,
                    disc_drop_y: (1.0 - k) * drop_dist,
                    disc_rot_deg: 420.0 - 335.0 * k,
                    bezel_progress: 1.0 - ease_in_cubic(p / 0.36),
                    led_active: p < 0.30,
                })
            } else if p < 0.58 {
                let k = ease_out_cubic((p - 0.36) / 0.22);
                Some(DiscAnimPose {
                    neighbor_alpha,
                    case_lift_extra: -18.0,
                    case_alpha: 1.0,
                    cover_angle_deg: 118.0,
                    disc_scale: 1.08 - 0.08 * k,
                    disc_lift_y: -10.0 * (1.0 - k),
                    disc_drop_y: 0.0,
                    disc_rot_deg: 85.0 * (1.0 - k),
                    bezel_progress: 0.0,
                    led_active: false,
                })
            } else if p < 0.90 {
                let k = ease_out_cubic((p - 0.58) / 0.32);
                Some(DiscAnimPose {
                    neighbor_alpha,
                    case_lift_extra: -18.0,
                    case_alpha: 1.0,
                    cover_angle_deg: 118.0 * (1.0 - k),
                    disc_scale: 1.0,
                    disc_lift_y: 0.0,
                    disc_drop_y: 0.0,
                    disc_rot_deg: 0.0,
                    bezel_progress: 0.0,
                    led_active: false,
                })
            } else {
                let k = ease_out_cubic((p - 0.90) / 0.10);
                Some(DiscAnimPose {
                    neighbor_alpha,
                    case_lift_extra: -18.0 * (1.0 - k),
                    case_alpha: 1.0,
                    cover_angle_deg: 0.0,
                    disc_scale: 1.0,
                    disc_lift_y: 0.0,
                    disc_drop_y: 0.0,
                    disc_rot_deg: 0.0,
                    bezel_progress: 0.0,
                    led_active: false,
                })
            }
        }
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_focused_disc_case(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    cache: &mut ArtCache,
    m: &UiMetrics,
    game: &GameEntry,
    cx: f32,
    focus_t: f32,
    pose: &DiscAnimPose,
) {
    let style = MediaStyle::for_system(&game.system_tag, &game.title);
    let scale = 0.78 + 0.32 * focus_t;
    let draw_h = (m.cart_h as f32) * scale;
    let draw_w = draw_h * style.aspect_ratio;
    let resting_bottom = m.shelf_y as f32 - 2.0;
    let lift_y = -18.0 * focus_t + pose.case_lift_extra;
    let dst_y = resting_bottom - draw_h + lift_y;
    let dst_x = cx - draw_w * 0.5;

    if pose.case_alpha > 0.12 {
        draw_contact_shadow(
            renderer,
            cx as i32,
            m.shelf_y - 1,
            (draw_w * 0.84) as i32,
            focus_t,
            pose.case_alpha,
        );
    }

    let layout = disc_well_layout(&style);
    let disc_cx = dst_x + draw_w * layout.cx_norm;
    let disc_cy = dst_y + draw_h * layout.cy_norm + pose.disc_lift_y + pose.disc_drop_y;
    let disc_size = draw_h * layout.disc_size_norm * pose.disc_scale;
    let case_alpha_u8 = (pose.case_alpha * 255.0).round() as u8;

    if let Some((tray_tex, disc_tex)) = cache.get_or_render_disc_assets(renderer, text, game) {
        if pose.case_alpha > 0.02 {
            tray_tex.set_alpha(case_alpha_u8);
            tray_tex.set_color_mod(255, 255, 255);
            renderer.copy_ex_f(
                tray_tex,
                SdlFRect {
                    x: dst_x,
                    y: dst_y,
                    w: draw_w,
                    h: draw_h,
                },
                0.0,
                None,
            );
        }

        if pose.cover_angle_deg >= 90.0 && pose.case_alpha > 0.02 {
            draw_open_cover_panel(
                renderer,
                dst_x,
                dst_y,
                draw_w,
                draw_h,
                pose.cover_angle_deg,
                pose.case_alpha,
            );
        }

        draw_disc_sprite(
            renderer,
            disc_tex,
            disc_cx,
            disc_cy,
            disc_size,
            pose.disc_rot_deg,
            pose.disc_scale > 1.01 && pose.disc_drop_y < 24.0,
        );
    }

    if pose.cover_angle_deg < 90.0 && pose.case_alpha > 0.02 {
        if let Some(cover_tex) = cache.get_or_render(renderer, text, game, true) {
            draw_swinging_front_cover(
                renderer,
                cover_tex,
                dst_x,
                dst_y,
                draw_w,
                draw_h,
                pose.cover_angle_deg,
                case_alpha_u8,
            );
        }
    }
}

fn draw_disc_sprite(
    renderer: &SdlRenderer,
    disc_tex: &SdlTexture,
    cx: f32,
    cy: f32,
    size: f32,
    rot_deg: f32,
    draw_pop_shadow: bool,
) {
    if draw_pop_shadow {
        let shadow_w = (size * 0.78).round() as i32;
        let shadow_h = 10;
        renderer.fill_rect(
            SdlRect {
                x: cx as i32 - shadow_w / 2,
                y: (cy + size * 0.45) as i32,
                w: shadow_w,
                h: shadow_h,
            },
            Color::rgba(0, 0, 0, 56),
        );
    }

    disc_tex.set_alpha(255);
    disc_tex.set_color_mod(255, 255, 255);
    let dst = SdlFRect {
        x: cx - size * 0.5,
        y: cy - size * 0.5,
        w: size,
        h: size,
    };
    let center = SdlFPoint {
        x: size * 0.5,
        y: size * 0.5,
    };
    renderer.copy_ex_f(disc_tex, dst, rot_deg as f64, Some(center));
}

#[allow(clippy::too_many_arguments)]
fn draw_swinging_front_cover(
    renderer: &SdlRenderer,
    cover_tex: &SdlTexture,
    hinge_x: f32,
    dst_y: f32,
    draw_w: f32,
    draw_h: f32,
    angle_deg: f32,
    alpha: u8,
) {
    let cos_a = angle_deg.to_radians().cos().clamp(0.02, 1.0);
    let foreshortened_w = draw_w * cos_a;

    if angle_deg > 4.0 {
        let shadow_w = (10.0 * (1.0 - cos_a)).round().max(2.0) as i32;
        renderer.fill_rect(
            SdlRect {
                x: (hinge_x + foreshortened_w) as i32,
                y: dst_y as i32 + 4,
                w: shadow_w,
                h: draw_h as i32 - 8,
            },
            Color::rgba(0, 0, 0, ((alpha as f32) * 0.28).round() as u8),
        );
    }

    let tint = (255.0 - (1.0 - cos_a) * 72.0).round() as u8;
    cover_tex.set_alpha(alpha);
    cover_tex.set_color_mod(tint, tint, tint);
    renderer.copy_ex_f(
        cover_tex,
        SdlFRect {
            x: hinge_x,
            y: dst_y,
            w: foreshortened_w,
            h: draw_h,
        },
        0.0,
        None,
    );
}

fn draw_open_cover_panel(
    renderer: &SdlRenderer,
    hinge_x: f32,
    dst_y: f32,
    draw_w: f32,
    draw_h: f32,
    angle_deg: f32,
    alpha_f: f32,
) {
    let open_frac = (-angle_deg.to_radians().cos()).clamp(0.02, 1.0);
    let panel_w = (draw_w * open_frac).round() as i32;
    let panel_h = draw_h.round() as i32;
    let panel_x = hinge_x.round() as i32 - panel_w;
    let panel_y = dst_y.round() as i32;

    let body_alpha = (alpha_f * 218.0).round() as u8;
    let edge_alpha = (alpha_f * 135.0).round() as u8;
    let clip_alpha = (alpha_f * 165.0).round() as u8;

    renderer.fill_rect(
        SdlRect {
            x: panel_x,
            y: panel_y,
            w: panel_w,
            h: panel_h,
        },
        Color::rgba(22, 26, 34, body_alpha),
    );
    renderer.draw_rect(
        SdlRect {
            x: panel_x,
            y: panel_y,
            w: panel_w,
            h: panel_h,
        },
        Color::rgba(195, 206, 224, edge_alpha),
    );

    if panel_w >= 14 {
        let gloss_w = (panel_w / 3).max(4);
        renderer.fill_rect(
            SdlRect {
                x: panel_x + 4,
                y: panel_y + 6,
                w: gloss_w,
                h: panel_h - 12,
            },
            Color::rgba(255, 255, 255, (alpha_f * 16.0).round() as u8),
        );
        let clip_x = panel_x + (panel_w / 3).max(4);
        let clip_w = (panel_w / 5).clamp(4, 14);
        renderer.fill_rect(
            SdlRect {
                x: clip_x,
                y: panel_y + 8,
                w: clip_w,
                h: 6,
            },
            Color::rgba(165, 178, 198, clip_alpha),
        );
        renderer.fill_rect(
            SdlRect {
                x: clip_x,
                y: panel_y + panel_h - 14,
                w: clip_w,
                h: 6,
            },
            Color::rgba(165, 178, 198, clip_alpha),
        );
    }
}

fn draw_contact_shadow(
    renderer: &SdlRenderer,
    cx: i32,
    y: i32,
    w: i32,
    focus_t: f32,
    alpha_f: f32,
) {
    let base_alpha = (110.0 - 45.0 * focus_t) * alpha_f;
    let sw = (w as f32 * (1.0 - 0.14 * focus_t)) as i32;
    renderer.fill_rect(
        SdlRect {
            x: cx - sw / 2,
            y: y - 3,
            w: sw,
            h: 6,
        },
        Color::rgba(0, 0, 0, (base_alpha * 0.55) as u8),
    );
    renderer.fill_rect(
        SdlRect {
            x: cx - (sw * 3) / 8,
            y: y - 2,
            w: (sw * 3) / 4,
            h: 4,
        },
        Color::rgba(0, 0, 0, base_alpha as u8),
    );
}

fn draw_console_slot_bezel(
    renderer: &SdlRenderer,
    m: &UiMetrics,
    style: &MediaStyle,
    progress: f32,
) {
    let bezel_h = (m.height as f32 * 0.34).round() as i32;
    let bezel_y = m.height - (bezel_h as f32 * progress).round() as i32;
    let bezel_w = (m.width as f32 * 0.72).round() as i32;
    let bezel_x = (m.width - bezel_w) / 2;

    renderer.fill_rect(
        SdlRect {
            x: bezel_x,
            y: bezel_y,
            w: bezel_w,
            h: bezel_h + 10,
        },
        style.slot_bezel_color,
    );
    renderer.draw_rect(
        SdlRect {
            x: bezel_x,
            y: bezel_y,
            w: bezel_w,
            h: bezel_h + 10,
        },
        Color::rgba(255, 255, 255, 38),
    );

    let mouth_w = (bezel_w as f32 * 0.68).round() as i32;
    let mouth_x = (m.width - mouth_w) / 2;
    renderer.fill_rect(
        SdlRect {
            x: mouth_x,
            y: bezel_y + 10,
            w: mouth_w,
            h: 18,
        },
        Color::rgb(10, 11, 14),
    );
    renderer.fill_rect(
        SdlRect {
            x: bezel_x + 20,
            y: bezel_y + 15,
            w: 8,
            h: 8,
        },
        style.accent_color,
    );
}

fn draw_disc_drive_bezel(
    renderer: &SdlRenderer,
    m: &UiMetrics,
    style: &MediaStyle,
    progress: f32,
    led_active: bool,
) {
    let bezel_h = (m.height as f32 * 0.34).round() as i32;
    let bezel_y = m.height - (bezel_h as f32 * progress).round() as i32;
    let bezel_w = (m.width as f32 * 0.76).round() as i32;
    let bezel_x = (m.width - bezel_w) / 2;

    renderer.fill_rect(
        SdlRect {
            x: bezel_x,
            y: bezel_y,
            w: bezel_w,
            h: bezel_h + 10,
        },
        style.slot_bezel_color,
    );
    renderer.fill_rect(
        SdlRect {
            x: bezel_x,
            y: bezel_y,
            w: bezel_w,
            h: 3,
        },
        Color::rgba(255, 255, 255, 42),
    );
    renderer.draw_rect(
        SdlRect {
            x: bezel_x,
            y: bezel_y,
            w: bezel_w,
            h: bezel_h + 10,
        },
        Color::rgba(255, 255, 255, 32),
    );

    let mouth_w = (bezel_w as f32 * 0.74).round() as i32;
    let mouth_x = (m.width - mouth_w) / 2;
    let mouth_y = bezel_y + 14;
    renderer.fill_rect(
        SdlRect {
            x: mouth_x - 3,
            y: mouth_y - 2,
            w: mouth_w + 6,
            h: 13,
        },
        Color::rgba(200, 210, 224, 34),
    );
    renderer.fill_rect(
        SdlRect {
            x: mouth_x,
            y: mouth_y,
            w: mouth_w,
            h: 9,
        },
        Color::rgb(7, 8, 11),
    );
    renderer.draw_line(
        mouth_x,
        mouth_y + 9,
        mouth_x + mouth_w,
        mouth_y + 9,
        Color::rgba(255, 255, 255, 48),
    );

    let led_x = bezel_x + 20;
    let led_y = bezel_y + 15;
    if led_active {
        renderer.fill_rect(
            SdlRect {
                x: led_x - 3,
                y: led_y - 3,
                w: 14,
                h: 14,
            },
            style.accent_color.with_alpha(90),
        );
        renderer.fill_rect(
            SdlRect {
                x: led_x,
                y: led_y,
                w: 8,
                h: 8,
            },
            style.accent_color,
        );
    } else {
        renderer.fill_rect(
            SdlRect {
                x: led_x,
                y: led_y,
                w: 8,
                h: 8,
            },
            style.accent_color.with_alpha(70),
        );
    }
}

pub fn draw_focus_caption(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    m: &UiMetrics,
    game: &GameEntry,
    insert_phase: InsertPhase,
) {
    if insert_phase.is_busy() {
        return;
    }
    let max_title_w = m.width - m.pad_x * 2;
    let title = text.truncate_to_width(&game.title, m.title_size, max_title_w);
    let title_y = m.shelf_y + 30;
    text.draw_ui_centered(renderer, &title, m.width / 2, title_y, m.title_size, UI_TEXT_PRIMARY);

    let sub = format!("{}  |  {}", game.system_tag, game.system_name);
    text.draw_ui_centered(
        renderer,
        &sub,
        m.width / 2,
        title_y + text.line_height(m.title_size) + 4,
        m.sub_size,
        UI_TEXT_MUTED,
    );
}

pub fn draw_footer_hints(renderer: &SdlRenderer, text: &mut TextEngine, m: &UiMetrics, hints: &str) {
    let y = m.height - text.line_height(m.hint_size) - 12;
    renderer.fill_rect(
        SdlRect {
            x: 0,
            y: y - 8,
            w: m.width,
            h: m.height - (y - 8),
        },
        Color::rgba(10, 11, 14, 150),
    );
    let clipped = text.truncate_to_width(hints, m.hint_size, m.width - m.pad_x * 2);
    text.draw_ui_centered(renderer, &clipped, m.width / 2, y, m.hint_size, UI_TEXT_MUTED);
}

pub fn draw_toast(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    m: &UiMetrics,
    msg: &str,
    alpha: u8,
) {
    if alpha == 0 || msg.is_empty() {
        return;
    }
    let tw = text.measure_width(msg, m.hint_size) + 28;
    let th = text.line_height(m.hint_size) + 12;
    let x = (m.width - tw) / 2;
    let y = m.height - th - 46;
    renderer.fill_rect(
        SdlRect { x, y, w: tw, h: th },
        Color::rgba(18, 20, 26, ((alpha as u32 * 225) / 255) as u8),
    );
    renderer.draw_rect(
        SdlRect { x, y, w: tw, h: th },
        Color::rgba(255, 255, 255, ((alpha as u32 * 80) / 255) as u8),
    );
    text.draw_ui_centered(
        renderer,
        msg,
        m.width / 2,
        y + 6,
        m.hint_size,
        UI_TEXT_PRIMARY.with_alpha(alpha),
    );
}

pub fn draw_menu_overlay(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    m: &UiMetrics,
    title: &str,
    items: &[String],
    selected: usize,
    accent: Color,
) {
    renderer.fill_rect(
        SdlRect {
            x: 0,
            y: 0,
            w: m.width,
            h: m.height,
        },
        Color::rgba(8, 10, 14, 182),
    );

    let row_h = (text.line_height(m.sub_size) + 14).max(32);
    let card_w = (m.width as f32 * 0.66).clamp(320.0, 480.0) as i32;
    let card_h = 62 + (items.len() as i32) * row_h + 24;
    let card_x = (m.width - card_w) / 2;
    let card_y = (m.height - card_h) / 2;

    renderer.fill_rect(
        SdlRect {
            x: card_x,
            y: card_y,
            w: card_w,
            h: card_h,
        },
        Color::rgb(24, 27, 34),
    );
    renderer.draw_rect(
        SdlRect {
            x: card_x,
            y: card_y,
            w: card_w,
            h: card_h,
        },
        Color::rgba(255, 255, 255, 65),
    );

    text.draw_ui_centered(
        renderer,
        title,
        m.width / 2,
        card_y + 16,
        m.title_size,
        UI_TEXT_PRIMARY,
    );

    let list_y = card_y + 56;
    for (idx, item) in items.iter().enumerate() {
        let ry = list_y + (idx as i32) * row_h;
        let is_sel = idx == selected;
        if is_sel {
            renderer.fill_rect(
                SdlRect {
                    x: card_x + 14,
                    y: ry,
                    w: card_w - 28,
                    h: row_h - 4,
                },
                accent.with_alpha(210),
            );
        }
        let col = if is_sel {
            Color::rgb(255, 255, 255)
        } else {
            UI_TEXT_PRIMARY
        };
        text.draw_ui(
            renderer,
            item,
            card_x + 26,
            ry + (row_h - 4 - text.line_height(m.sub_size)) / 2,
            m.sub_size,
            col,
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_picker_overlay(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    m: &UiMetrics,
    title: &str,
    items: &[String],
    selected: usize,
    empty_msg: &str,
    accent: Color,
) {
    const VISIBLE_ROWS: usize = 9;

    renderer.fill_rect(
        SdlRect {
            x: 0,
            y: 0,
            w: m.width,
            h: m.height,
        },
        Color::rgba(8, 10, 14, 188),
    );

    let row_h = (text.line_height(m.sub_size) + 12).max(28);
    let card_w = (m.width as f32 * 0.80).clamp(360.0, 580.0) as i32;
    let rows_area_h = (VISIBLE_ROWS as i32) * row_h;
    let card_h = (60 + rows_area_h + 22).min(m.height - 64);
    let card_x = (m.width - card_w) / 2;
    let card_y = (m.height - card_h - 24) / 2;

    renderer.fill_rect(
        SdlRect {
            x: card_x,
            y: card_y,
            w: card_w,
            h: card_h,
        },
        Color::rgb(24, 27, 34),
    );
    renderer.draw_rect(
        SdlRect {
            x: card_x,
            y: card_y,
            w: card_w,
            h: card_h,
        },
        Color::rgba(255, 255, 255, 65),
    );

    let header_title = text.truncate_to_width(title, m.title_size, card_w - 110);
    text.draw_ui(
        renderer,
        &header_title,
        card_x + 20,
        card_y + 14,
        m.title_size,
        UI_TEXT_PRIMARY,
    );

    if !items.is_empty() {
        let pos_label = format!("{}/{}", selected + 1, items.len());
        let pw = text.measure_width(&pos_label, m.hint_size);
        text.draw_ui(
            renderer,
            &pos_label,
            card_x + card_w - pw - 20,
            card_y + 20,
            m.hint_size,
            UI_TEXT_MUTED,
        );
    }

    let list_y = card_y + 54;
    let list_h = card_h - 68;
    let visible = ((list_h / row_h).max(1) as usize).min(VISIBLE_ROWS);

    if items.is_empty() {
        let clipped = text.truncate_to_width(empty_msg, m.sub_size, card_w - 40);
        text.draw_ui_centered(
            renderer,
            &clipped,
            m.width / 2,
            list_y + list_h / 2 - text.line_height(m.sub_size) / 2,
            m.sub_size,
            UI_TEXT_MUTED,
        );
        return;
    }

    let max_top = items.len().saturating_sub(visible);
    let scroll_top = selected.saturating_sub(visible / 2).min(max_top);
    let end = (scroll_top + visible).min(items.len());
    let has_scrollbar = items.len() > visible;
    let row_w = card_w - if has_scrollbar { 36 } else { 28 };

    for (vis_i, idx) in (scroll_top..end).enumerate() {
        let ry = list_y + (vis_i as i32) * row_h;
        let is_sel = idx == selected;
        if is_sel {
            renderer.fill_rect(
                SdlRect {
                    x: card_x + 14,
                    y: ry,
                    w: row_w,
                    h: row_h - 4,
                },
                accent.with_alpha(210),
            );
        }
        let col = if is_sel {
            Color::rgb(255, 255, 255)
        } else {
            UI_TEXT_PRIMARY
        };
        let clipped = text.truncate_to_width(&items[idx], m.sub_size, row_w - 20);
        text.draw_ui(
            renderer,
            &clipped,
            card_x + 24,
            ry + (row_h - 4 - text.line_height(m.sub_size)) / 2,
            m.sub_size,
            col,
        );
    }

    if has_scrollbar {
        let track_x = card_x + card_w - 14;
        let track_h = (visible as i32) * row_h - 4;
        renderer.fill_rect(
            SdlRect {
                x: track_x,
                y: list_y,
                w: 4,
                h: track_h,
            },
            Color::rgba(255, 255, 255, 28),
        );
        let thumb_h = ((track_h * visible as i32) / items.len() as i32).max(16);
        let travel = (track_h - thumb_h).max(0);
        let thumb_y = list_y + if max_top > 0 {
            (travel * scroll_top as i32) / max_top as i32
        } else {
            0
        };
        renderer.fill_rect(
            SdlRect {
                x: track_x,
                y: thumb_y,
                w: 4,
                h: thumb_h,
            },
            accent.with_alpha(220),
        );
    }
}

pub fn draw_empty_state(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    m: &UiMetrics,
    collection_name: &str,
) {
    let col_file = if collection_name.trim().is_empty() {
        "Slotlike"
    } else {
        collection_name.trim()
    };
    text.draw_ui_centered(
        renderer,
        "Your shelf is empty",
        m.width / 2,
        m.height / 2 - 36,
        m.title_size,
        UI_TEXT_PRIMARY,
    );
    let hint = text.truncate_to_width(
        &format!("Press Menu -> Shelf Management -> Add Game (or edit Collections/{col_file}.txt)"),
        m.sub_size,
        m.width - m.pad_x * 2,
    );
    text.draw_ui_centered(renderer, &hint, m.width / 2, m.height / 2 + 8, m.sub_size, UI_TEXT_MUTED);
}

fn current_local_hhmm() -> String {
    unsafe {
        let mut now: libc::time_t = 0;
        libc::time(&mut now);
        let mut tm_buf: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut tm_buf).is_null() {
            return "--:--".to_string();
        }
        format!("{:02}:{:02}", tm_buf.tm_hour, tm_buf.tm_min)
    }
}

fn read_battery_sysfs() -> (Option<u8>, bool) {
    let Ok(entries) = fs::read_dir("/sys/class/power_supply") else {
        return (None, false);
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        let cap_path = dir.join("capacity");
        if let Ok(cap_raw) = fs::read_to_string(&cap_path) {
            if let Ok(pct) = cap_raw.trim().parse::<u8>() {
                let status_raw = fs::read_to_string(dir.join("status")).unwrap_or_default();
                let charging = status_raw.trim().eq_ignore_ascii_case("Charging");
                return (Some(pct.min(100)), charging);
            }
        }
    }
    (None, false)
}
