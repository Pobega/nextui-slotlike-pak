use std::fs;

use image::RgbaImage;

use crate::art_cache::ArtCache;
use crate::cart_renderer::{disc_well_layout, MediaRenderVariant, PixelCanvas};
use crate::console_shapes::seated_cart_bottom_y;
use crate::library::GameEntry;
use crate::media_style::{MediaShape, MediaStyle};
use crate::osd::{OsdKind, OsdView};
use crate::scraper::PreviewKey;
use crate::sdl::{Color, SdlFPoint, SdlFRect, SdlRect, SdlRenderer, SdlTexture};
use crate::text::TextEngine;
use crate::theme::{LayoutGeometry, LayoutMode, Theme};
use crate::ui::anim::{
    ease_in_cubic, ease_in_out_cubic, ease_out_cubic, BackdropBlend, InsertPhase, LaunchAnimKind,
};

#[derive(Clone, Copy, Debug)]
pub struct UiMetrics {
    pub width: i32,
    pub height: i32,
    pub pad_x: i32,
    pub title_size: f32,
    pub sub_size: f32,
    pub hint_size: f32,
}

impl UiMetrics {
    pub fn from_size(width: i32, height: i32) -> Self {
        let g = LayoutGeometry::new(width, height, LayoutMode::SingleHero);
        Self {
            width: g.width,
            height: g.height,
            pad_x: g.pad_x,
            title_size: g.title_size,
            sub_size: g.sub_size,
            hint_size: g.hint_size,
        }
    }

    pub fn layout(&self, theme: &Theme) -> LayoutGeometry {
        LayoutGeometry::new(self.width, self.height, theme.layout)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WifiStatus {
    Connected(u8),
    Disconnected,
}

#[derive(Clone, Debug)]
pub struct SystemStatus {
    pub time_str: String,
    pub battery_pct: Option<u8>,
    pub charging: bool,
    pub wifi: WifiStatus,
}

impl SystemStatus {
    pub fn read_live() -> Self {
        let time_str = current_local_hhmm();
        let (battery_pct, charging) = read_battery_sysfs();
        let wifi = read_wifi_status();
        Self {
            time_str,
            battery_pct,
            charging,
            wifi,
        }
    }

    pub fn format_label(&self) -> String {
        match (self.battery_pct, self.charging) {
            (Some(pct), true) => format!("{}  {}%+", self.time_str, pct),
            (Some(pct), false) => format!("{}  {}%", self.time_str, pct),
            (None, _) => self.time_str.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CarouselCardPose {
    pub idx: usize,
    pub is_focused: bool,
    pub abs_dist: f32,
    pub variant: MediaRenderVariant,
    pub cx: f32,
    pub bottom_y: f32,
    pub draw_w: f32,
    pub draw_h: f32,
    pub angle_deg: f32,
    pub alpha: f32,
    pub tint: f32,
    pub shadow_alpha: f32,
}

pub fn compute_idle_carousel_poses(
    g: &LayoutGeometry,
    games: &[GameEntry],
    focused_idx: usize,
    scroll_pos: f32,
    scroll_vel: f32,
    theme: &Theme,
) -> Vec<CarouselCardPose> {
    if games.is_empty() {
        return Vec::new();
    }

    let max_dist: f32 = match theme.layout {
        LayoutMode::SingleHero => 1.15,
        LayoutMode::EditorialInk | LayoutMode::HifiGeometric => 1.65,
        LayoutMode::CardFan => 2.35,
    };

    let (slot_min, slot_max) = if games.len() == 1 {
        (0isize, 0isize)
    } else {
        let base = scroll_pos.floor() as isize;
        let radius = max_dist.ceil() as isize + 1;
        (base - radius, base + radius)
    };
    let slot_count = (slot_max - slot_min + 1) as usize;

    let mut visible_slots: Vec<isize> = (slot_min..=slot_max)
        .filter(|&slot| (slot as f32 - scroll_pos).abs() <= max_dist)
        .collect();
    visible_slots.sort_by(|&a, &b| {
        let da = (a as f32 - scroll_pos).abs();
        let db = (b as f32 - scroll_pos).abs();
        db.partial_cmp(&da).unwrap_or(std::cmp::Ordering::Equal)
    });

    let center_x = g.width as f32 * 0.5;
    let gap_frac = theme.card_spacing.unwrap_or(match theme.layout {
        LayoutMode::SingleHero => 0.14,
        LayoutMode::EditorialInk => 0.21,
        LayoutMode::HifiGeometric => 0.205,
        LayoutMode::CardFan => 0.195,
    });
    let gap_px = g.width as f32 * gap_frac;
    let card_centers = compute_edge_spaced_centers(
        games, slot_min, slot_count, scroll_pos, g, theme, center_x, gap_px,
    );
    let len_isize = games.len() as isize;
    let focused_slot = visible_slots
        .iter()
        .copied()
        .filter(|&slot| slot.rem_euclid(len_isize) as usize == focused_idx)
        .min_by(|&a, &b| {
            let da = (a as f32 - scroll_pos).abs();
            let db = (b as f32 - scroll_pos).abs();
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        });
    let mut poses = Vec::with_capacity(visible_slots.len());

    for slot in visible_slots {
        let idx = slot.rem_euclid(len_isize) as usize;
        let game = &games[idx];
        let style = MediaStyle::for_game(game);
        let dist = slot as f32 - scroll_pos;
        let abs_dist = dist.abs();
        let focus_t = (1.0 - abs_dist).clamp(0.0, 1.0);
        let is_focused = Some(slot) == focused_slot;
        let cx = card_centers[(slot - slot_min) as usize];
        let scale = layout_card_scale(theme, abs_dist, focus_t);

        let (variant, bottom_y, angle_deg, alpha, tint, shadow_alpha) = match theme.layout {
            LayoutMode::SingleHero => {
                let a = (1.0 - abs_dist * 1.05).clamp(0.0, 1.0);
                let ang = if is_focused {
                    (scroll_vel * -0.45).clamp(-5.0, 5.0)
                } else {
                    0.0
                };
                (
                    MediaRenderVariant::Standard,
                    g.hero_resting_bottom,
                    ang,
                    a,
                    1.0,
                    a * 0.85 * theme.shadow_strength,
                )
            }
            LayoutMode::EditorialInk => {
                let variant = if abs_dist < 0.45 {
                    MediaRenderVariant::InkColor
                } else {
                    MediaRenderVariant::InkMono
                };
                let by = g.hero_resting_bottom - 10.0 * focus_t;
                let a = (1.0 - (abs_dist - 1.0).max(0.0) * 1.4).clamp(0.0, 1.0);
                (variant, by, 0.0, a, 1.0, 0.0)
            }
            LayoutMode::HifiGeometric => {
                let by = g.hero_resting_bottom - 8.0 * focus_t;
                let a = if abs_dist <= 1.0 {
                    0.18 + 0.82 * focus_t * focus_t
                } else {
                    (0.18 * (1.0 - (abs_dist - 1.0) / 0.65)).clamp(0.0, 0.18)
                };
                (
                    MediaRenderVariant::Standard,
                    by,
                    0.0,
                    a,
                    1.0,
                    focus_t * 0.70 * theme.shadow_strength,
                )
            }
            LayoutMode::CardFan => {
                let drop = theme.fan_arc_drop;
                let y_off = interp3(abs_dist, -12.0, drop, drop * 2.15);
                let base_ang = theme.fan_angle_deg;
                let ang = if dist < 0.0 {
                    -interp3(abs_dist, 0.0, base_ang, base_ang * 1.75)
                } else {
                    interp3(abs_dist, 0.0, base_ang, base_ang * 1.75)
                };
                let a = if abs_dist <= 2.0 {
                    1.0
                } else {
                    (1.0 - (abs_dist - 2.0) / 0.35).clamp(0.0, 1.0)
                };
                let t = if theme.is_light {
                    1.0
                } else {
                    0.78 + 0.22 * (1.0 - (abs_dist * 0.45).clamp(0.0, 1.0))
                };
                let sh = (0.72 + 0.28 * focus_t) * a * theme.shadow_strength;
                (
                    MediaRenderVariant::Standard,
                    g.hero_resting_bottom + y_off,
                    ang,
                    a,
                    t,
                    sh,
                )
            }
        };

        if alpha <= 0.02 {
            continue;
        }
        let draw_h = (g.hero_h as f32) * scale * style.shape.relative_scale();
        let draw_w = draw_h * style.aspect_ratio;
        poses.push(CarouselCardPose {
            idx,
            is_focused,
            abs_dist,
            variant,
            cx,
            bottom_y,
            draw_w,
            draw_h,
            angle_deg,
            alpha,
            tint,
            shadow_alpha,
        });
    }

    poses
}

fn layout_card_scale(theme: &Theme, abs_dist: f32, focus_t: f32) -> f32 {
    let base = match theme.layout {
        LayoutMode::SingleHero => 0.92 + 0.08 * focus_t,
        LayoutMode::EditorialInk => 0.68 + 0.32 * focus_t,
        LayoutMode::HifiGeometric => 0.76 + 0.24 * focus_t,
        LayoutMode::CardFan => interp3(abs_dist, 1.0, 0.78, 0.68),
    };
    base * theme.cart_scale_boost
}

#[allow(clippy::too_many_arguments)]
fn compute_edge_spaced_centers(
    games: &[GameEntry],
    slot_min: isize,
    slot_count: usize,
    scroll_pos: f32,
    g: &LayoutGeometry,
    theme: &Theme,
    center_x: f32,
    gap_px: f32,
) -> Vec<f32> {
    let len_isize = games.len() as isize;
    let widths: Vec<f32> = (0..slot_count)
        .map(|offset| {
            let slot = slot_min + offset as isize;
            let idx = slot.rem_euclid(len_isize) as usize;
            let game = &games[idx];
            let abs_dist = (slot as f32 - scroll_pos).abs();
            let focus_t = (1.0 - abs_dist).clamp(0.0, 1.0);
            let scale = layout_card_scale(theme, abs_dist, focus_t);
            let style = MediaStyle::for_game(game);
            (g.hero_h as f32) * scale * style.shape.relative_scale() * style.aspect_ratio
        })
        .collect();

    let mut ribbon = vec![0.0f32; slot_count];
    for i in 1..slot_count {
        ribbon[i] = ribbon[i - 1] + 0.5 * widths[i - 1] + gap_px + 0.5 * widths[i];
    }

    let max_offset = slot_count.saturating_sub(1);
    let local_scroll = (scroll_pos - slot_min as f32).clamp(0.0, max_offset as f32);
    let lo = local_scroll.floor() as usize;
    let hi = (lo + 1).min(max_offset);
    let frac = local_scroll - lo as f32;
    let scroll_x = ribbon[lo] + (ribbon[hi] - ribbon[lo]) * frac;

    ribbon
        .into_iter()
        .map(|rx| center_x + (rx - scroll_x))
        .collect()
}

fn interp3(t_abs: f32, v0: f32, v1: f32, v2: f32) -> f32 {
    if t_abs <= 1.0 {
        v0 + (v1 - v0) * t_abs
    } else {
        let k = (t_abs - 1.0).clamp(0.0, 1.0);
        v1 + (v2 - v1) * k
    }
}

pub fn draw_backdrop(
    renderer: &SdlRenderer,
    cache: &mut ArtCache,
    m: &UiMetrics,
    theme: &Theme,
    blend: &BackdropBlend,
) {
    let prev_alpha = blend.prev_overlay_alpha();
    let (prev_tex, target_tex) = cache.get_backdrop_pair(renderer, m.width, m.height, theme, blend);
    if let Some(tex) = target_tex {
        tex.set_alpha(255);
        renderer.copy(tex, None, None);
    } else {
        renderer.clear(theme.backdrop_top);
    }
    if prev_alpha > 0 {
        if let Some(tex) = prev_tex {
            tex.set_alpha(prev_alpha);
            renderer.copy(tex, None, None);
        }
    }
}

fn normalized_progress(elapsed: f32, total: f32) -> f32 {
    if total <= 0.0 {
        1.0
    } else {
        (elapsed / total).clamp(0.0, 1.0)
    }
}

pub fn console_rise_progress(phase: InsertPhase) -> f32 {
    match phase {
        InsertPhase::Idle => 0.0,
        InsertPhase::Inserting {
            kind: LaunchAnimKind::Cartridge,
            elapsed,
            total,
            ..
        } => {
            let p = normalized_progress(elapsed, total);
            if p < 0.34 {
                ease_out_cubic(p / 0.34)
            } else {
                1.0
            }
        }
        InsertPhase::Inserting {
            kind: LaunchAnimKind::Disc,
            elapsed,
            total,
            ..
        } => {
            let p = normalized_progress(elapsed, total);
            if p < 0.36 {
                ease_out_cubic(p / 0.36)
            } else {
                1.0
            }
        }
        InsertPhase::PreviewHold { .. } => 1.0,
        InsertPhase::Ejecting {
            kind: LaunchAnimKind::Cartridge,
            elapsed,
            total,
            ..
        } => {
            let p = normalized_progress(elapsed, total);
            if p < 0.65 {
                1.0
            } else {
                1.0 - ease_in_cubic((p - 0.65) / 0.35)
            }
        }
        InsertPhase::Ejecting {
            kind: LaunchAnimKind::Disc,
            elapsed,
            total,
            ..
        } => {
            let p = normalized_progress(elapsed, total);
            if p < 0.72 {
                1.0
            } else {
                1.0 - ease_in_cubic((p - 0.72) / 0.28)
            }
        }
    }
}

pub fn draw_console_back(
    renderer: &SdlRenderer,
    cache: &mut ArtCache,
    m: &UiMetrics,
    theme: &Theme,
    shape: MediaShape,
    rise: f32,
) {
    if rise <= 0.005 {
        return;
    }
    let g = m.layout(theme);
    let y_offset = ((1.0 - rise) * (g.console_h as f32 + 12.0)).round() as i32;
    if let Some(tex) = cache.get_or_render_console_back(renderer, m.width, m.height, theme, shape) {
        renderer.copy(
            tex,
            None,
            Some(SdlRect {
                x: 0,
                y: g.console_y + y_offset,
                w: g.width,
                h: g.console_h,
            }),
        );
    }
}

pub fn draw_console_front(
    renderer: &SdlRenderer,
    cache: &mut ArtCache,
    m: &UiMetrics,
    theme: &Theme,
    shape: MediaShape,
    led_active: bool,
    rise: f32,
) {
    if rise <= 0.005 {
        return;
    }
    let g = m.layout(theme);
    let y_offset = ((1.0 - rise) * (g.console_h as f32 + 12.0)).round() as i32;
    if let Some(tex) =
        cache.get_or_render_console_front(renderer, m.width, m.height, theme, shape, led_active)
    {
        renderer.copy(
            tex,
            None,
            Some(SdlRect {
                x: 0,
                y: g.console_y + y_offset,
                w: g.width,
                h: g.console_h,
            }),
        );
    }
}

pub fn draw_header(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    cache: &mut ArtCache,
    m: &UiMetrics,
    status: &SystemStatus,
    theme: &Theme,
) {
    let g = m.layout(theme);
    let line_h = text.line_height(g.status_size);
    let top_y = ((g.header_h - line_h) / 2).max(10);

    let icon_h = (g.status_size * 0.80).round().clamp(11.0, 20.0) as i32;
    let icon_w = ((icon_h as f32) * 1.32).round() as i32;
    let icon_y = top_y + (line_h - icon_h) / 2;
    if let Some(tex) =
        cache.get_or_render_wifi_icon(renderer, icon_w, icon_h, status.wifi, theme.text_muted)
    {
        renderer.copy(
            tex,
            None,
            Some(SdlRect {
                x: g.pad_x,
                y: icon_y,
                w: icon_w,
                h: icon_h,
            }),
        );
    }

    let status_text = status.format_label();
    let sw = text.measure_width(&status_text, g.status_size);
    text.draw_ui(
        renderer,
        &status_text,
        g.width - g.pad_x - sw,
        top_y,
        g.status_size,
        theme.text_muted,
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
    theme: &Theme,
) {
    if games.is_empty() {
        return;
    }

    let g = m.layout(theme);
    let poses = compute_idle_carousel_poses(&g, games, focused_idx, scroll_pos, scroll_vel, theme);
    let focused_pose = poses.iter().find(|p| p.is_focused).copied();
    let focused_shape = games
        .get(focused_idx)
        .map(|entry| MediaStyle::for_game(entry).shape);
    let flips_on_insert = focused_shape.is_some_and(MediaShape::flips_on_insert);
    let rise = console_rise_progress(insert_phase);
    let lift_offset = if flips_on_insert { 26.0 } else { 22.0 };
    let cart_drop_target = focused_pose.map_or(g.height as f32 * 0.42, |fp| {
        let shape = focused_shape.unwrap_or(MediaShape::GenericCart);
        let seated_bottom = seated_cart_bottom_y(&g, shape, fp.draw_h);
        (seated_bottom - fp.bottom_y + lift_offset).max(60.0)
    });

    let (neighbor_alpha, focus_lift_extra, focus_drop_y, focus_angle_extra, disc_pose) =
        match insert_phase {
            InsertPhase::Idle => (1.0f32, 0.0f32, 0.0f32, 0.0f32, None),
            InsertPhase::Inserting {
                kind: LaunchAnimKind::Cartridge,
                elapsed,
                total,
                ..
            } => {
                let p = normalized_progress(elapsed, total);
                let n_alpha = (1.0 - p * 3.2).clamp(0.0, 1.0);
                if flips_on_insert {
                    if p < 0.44 {
                        let t = p / 0.44;
                        let lift_k = ease_out_cubic(t);
                        let flip_k = ease_in_out_cubic(t);
                        (n_alpha, -26.0 * lift_k, 0.0, 180.0 * flip_k, None)
                    } else {
                        let k = ease_in_cubic(((p - 0.44) / 0.40).clamp(0.0, 1.0));
                        (n_alpha, -26.0, k * cart_drop_target, 180.0, None)
                    }
                } else if p < 0.34 {
                    let k = ease_out_cubic(p / 0.34);
                    (n_alpha, -22.0 * k, 0.0, 0.0, None)
                } else {
                    let k = ease_in_cubic(((p - 0.34) / 0.46).clamp(0.0, 1.0));
                    (n_alpha, -22.0, k * cart_drop_target, 0.0, None)
                }
            }
            InsertPhase::PreviewHold {
                kind: LaunchAnimKind::Cartridge,
                ..
            } => {
                let angle = if flips_on_insert { 180.0 } else { 0.0 };
                let lift = if flips_on_insert { -26.0 } else { -22.0 };
                (0.0, lift, cart_drop_target, angle, None)
            }
            InsertPhase::Ejecting {
                kind: LaunchAnimKind::Cartridge,
                elapsed,
                total,
                ..
            } => {
                let p = normalized_progress(elapsed, total);
                let lift_offset = if flips_on_insert { 26.0 } else { 22.0 };
                let eject_start_drop = (cart_drop_target - lift_offset).max(0.0);
                if flips_on_insert {
                    if p < 0.56 {
                        let k = ease_out_cubic(p / 0.56);
                        (0.0, 0.0, (1.0 - k) * eject_start_drop, 180.0, None)
                    } else {
                        let t = ((p - 0.56) / 0.44).clamp(0.0, 1.0);
                        let unflip = 180.0 * (1.0 - ease_in_out_cubic(t));
                        (t, 0.0, 0.0, unflip, None)
                    }
                } else if p < 0.65 {
                    let k = ease_out_cubic(p / 0.65);
                    (0.0, 0.0, (1.0 - k) * eject_start_drop, 0.0, None)
                } else {
                    let n_alpha = ((p - 0.65) / 0.35).clamp(0.0, 1.0);
                    (n_alpha, 0.0, 0.0, 0.0, None)
                }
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
                let drop_dist =
                    compute_focused_disc_drop_dist(&g, games, focused_idx, focused_pose);
                let pose = compute_disc_anim_pose(insert_phase, drop_dist);
                let n_alpha = pose.as_ref().map_or(1.0, |d| d.neighbor_alpha);
                (n_alpha, 0.0, 0.0, 0.0, pose)
            }
        };

    for pose in poses {
        let game = &games[pose.idx];
        let is_focused = pose.is_focused;

        if is_focused {
            if let Some(dpose) = &disc_pose {
                draw_focused_disc_case(renderer, text, cache, &g, game, &pose, dpose, theme);
                continue;
            }
        }

        let alpha_f = if is_focused {
            pose.alpha
        } else {
            pose.alpha * neighbor_alpha
        };
        if alpha_f <= 0.02 {
            continue;
        }

        let lift_y = if is_focused { focus_lift_extra } else { 0.0 };
        let drop_y = if is_focused { focus_drop_y } else { 0.0 };
        let dst_y = pose.bottom_y - pose.draw_h + lift_y + drop_y;
        let dst_x = pose.cx - pose.draw_w * 0.5;

        if drop_y <= 6.0
            && pose.shadow_alpha > 0.01
            && (theme.layout != LayoutMode::CardFan || is_focused)
        {
            draw_contact_shadow(
                renderer,
                pose.cx as i32,
                pose.bottom_y as i32 + 1,
                (pose.draw_w * 0.84) as i32,
                pose.shadow_alpha,
            );
        }

        let slot_clip = is_focused && drop_y > 4.0 && rise > 0.5;
        if slot_clip {
            renderer.set_clip_rect(Some(SdlRect {
                x: 0,
                y: 0,
                w: g.width,
                h: g.console_slot_y + 4,
            }));
        }

        let priority = pose.abs_dist < 1.5;
        if let Some(tex) = cache.get_or_render(text, game, theme, pose.variant, priority) {
            tex.set_alpha((alpha_f * 255.0).round() as u8);
            let tint = (pose.tint * 255.0).round().clamp(0.0, 255.0) as u8;
            tex.set_color_mod(tint, tint, tint);
            let dst = SdlFRect {
                x: dst_x,
                y: dst_y,
                w: pose.draw_w,
                h: pose.draw_h,
            };
            let center = SdlFPoint {
                x: pose.draw_w * 0.5,
                y: pose.draw_h * 0.5,
            };
            let render_angle = pose.angle_deg + if is_focused { focus_angle_extra } else { 0.0 };
            renderer.copy_ex_f(tex, dst, render_angle as f64, Some(center));
        } else {
            let style = MediaStyle::for_game(game);
            renderer.fill_rect(
                SdlRect {
                    x: dst_x as i32,
                    y: dst_y as i32,
                    w: pose.draw_w as i32,
                    h: pose.draw_h as i32,
                },
                style.shell_color.with_alpha((alpha_f * 160.0) as u8),
            );
        }

        if slot_clip {
            renderer.set_clip_rect(None);
        }
    }

    if theme.layout == LayoutMode::SingleHero && games.len() > 1 && !insert_phase.is_busy() {
        draw_single_hero_chevrons_sdl(renderer, &g, games.len(), theme);
    }
}

fn draw_single_hero_chevrons_sdl(
    renderer: &SdlRenderer,
    g: &LayoutGeometry,
    total: usize,
    theme: &Theme,
) {
    let cy = (g.hero_resting_bottom - g.hero_h as f32 * 0.5).round() as i32;
    let size = 9;
    let chevron_alpha = if total > 1 { 96 } else { 32 };
    let left_col = theme.text_muted.with_alpha(chevron_alpha);
    let right_col = theme.text_muted.with_alpha(chevron_alpha);

    let lx = g.pad_x + 4;
    renderer.draw_line(lx + size, cy - size, lx, cy, left_col);
    renderer.draw_line(lx, cy, lx + size, cy + size, left_col);

    let rx = g.width - g.pad_x - 4;
    renderer.draw_line(rx - size, cy - size, rx, cy, right_col);
    renderer.draw_line(rx, cy, rx - size, cy + size, right_col);
}

fn compute_focused_disc_drop_dist(
    g: &LayoutGeometry,
    games: &[GameEntry],
    focused_idx: usize,
    focused_pose: Option<CarouselCardPose>,
) -> f32 {
    let Some(game) = games.get(focused_idx) else {
        return g.height as f32 * 0.5;
    };
    let style = MediaStyle::for_game(game);
    let layout = disc_well_layout(&style);
    let (dst_y, draw_h) = match focused_pose {
        Some(fp) => (fp.bottom_y - fp.draw_h, fp.draw_h),
        None => (g.hero_resting_bottom - g.hero_h as f32, g.hero_h as f32),
    };
    let disc_size = draw_h * layout.disc_size_norm * 1.08;
    let base_disc_cy = dst_y - 18.0 + draw_h * layout.cy_norm - 10.0;
    let target_disc_cy = g.console_slot_y as f32 + disc_size * 0.5 + 10.0;
    (target_disc_cy - base_disc_cy).max(150.0)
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
    disc_flip_deg: f32,
    clip_to_slot: bool,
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
                normalized_progress(elapsed, total)
            };
            let neighbor_alpha = (1.0 - p * 3.4).clamp(0.0, 1.0);

            let open_k = ease_out_cubic((p / 0.34).clamp(0.0, 1.0));
            let case_lift_extra = -18.0 * open_k;
            let cover_angle_deg = 118.0 * open_k;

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
                ease_in_cubic(((p - 0.54) / 0.32).clamp(0.0, 1.0)) * drop_dist
            };

            let disc_rot_deg = if p < 0.34 {
                0.0
            } else if p < 0.54 {
                85.0 * ease_in_cubic((p - 0.34) / 0.20)
            } else if p < 0.86 {
                let t = (p - 0.54) / 0.32;
                85.0 + 335.0 * t.powf(1.2)
            } else {
                420.0 + 160.0 * ((p - 0.86) / 0.14)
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
                disc_flip_deg: 180.0 * pop_k,
                clip_to_slot: p >= 0.54,
            })
        }
        InsertPhase::Ejecting {
            kind: LaunchAnimKind::Disc,
            elapsed,
            total,
            ..
        } => {
            let p = normalized_progress(elapsed, total);
            let neighbor_alpha = if p < 0.72 {
                0.0
            } else {
                ((p - 0.72) / 0.28).clamp(0.0, 1.0)
            };

            if p < 0.34 {
                let k = ease_out_cubic(p / 0.34);
                Some(DiscAnimPose {
                    neighbor_alpha,
                    case_lift_extra: -18.0,
                    case_alpha: k,
                    cover_angle_deg: 118.0,
                    disc_scale: 1.08,
                    disc_lift_y: -10.0,
                    disc_drop_y: (1.0 - k) * drop_dist,
                    disc_rot_deg: 420.0 - 335.0 * k,
                    disc_flip_deg: 180.0,
                    clip_to_slot: true,
                })
            } else if p < 0.52 {
                let k = ease_out_cubic((p - 0.34) / 0.18);
                Some(DiscAnimPose {
                    neighbor_alpha,
                    case_lift_extra: -18.0,
                    case_alpha: 1.0,
                    cover_angle_deg: 118.0,
                    disc_scale: 1.08 - 0.08 * k,
                    disc_lift_y: -10.0 * (1.0 - k),
                    disc_drop_y: 0.0,
                    disc_rot_deg: 85.0 * (1.0 - k),
                    disc_flip_deg: 180.0 * (1.0 - k),
                    clip_to_slot: false,
                })
            } else if p < 0.72 {
                let k = ease_out_cubic((p - 0.52) / 0.20);
                Some(DiscAnimPose {
                    neighbor_alpha,
                    case_lift_extra: -18.0 * (1.0 - k),
                    case_alpha: 1.0,
                    cover_angle_deg: 118.0 * (1.0 - k),
                    disc_scale: 1.0,
                    disc_lift_y: 0.0,
                    disc_drop_y: 0.0,
                    disc_rot_deg: 0.0,
                    disc_flip_deg: 0.0,
                    clip_to_slot: false,
                })
            } else {
                Some(DiscAnimPose {
                    neighbor_alpha,
                    case_lift_extra: 0.0,
                    case_alpha: 1.0,
                    cover_angle_deg: 0.0,
                    disc_scale: 1.0,
                    disc_lift_y: 0.0,
                    disc_drop_y: 0.0,
                    disc_rot_deg: 0.0,
                    disc_flip_deg: 0.0,
                    clip_to_slot: false,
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
    g: &LayoutGeometry,
    game: &GameEntry,
    card: &CarouselCardPose,
    pose: &DiscAnimPose,
    theme: &Theme,
) {
    let style = MediaStyle::for_game(game);
    let draw_h = card.draw_h;
    let draw_w = card.draw_w;
    let dst_y = card.bottom_y - draw_h + pose.case_lift_extra;
    let dst_x = card.cx - draw_w * 0.5;

    if pose.case_alpha > 0.12 && card.shadow_alpha > 0.01 {
        draw_contact_shadow(
            renderer,
            card.cx as i32,
            card.bottom_y as i32 + 1,
            (draw_w * 0.84) as i32,
            pose.case_alpha * card.shadow_alpha,
        );
    }

    let layout = disc_well_layout(&style);
    let disc_cx = dst_x + draw_w * layout.cx_norm;
    let disc_cy = dst_y + draw_h * layout.cy_norm + pose.disc_lift_y + pose.disc_drop_y;
    let disc_size = draw_h * layout.disc_size_norm * pose.disc_scale;
    let case_alpha_u8 = (pose.case_alpha * 255.0).round() as u8;

    if let Some((tray_tex, disc_tex)) = cache.get_or_render_disc_assets(renderer, text, game, theme)
    {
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

        if pose.clip_to_slot {
            renderer.set_clip_rect(Some(SdlRect {
                x: 0,
                y: 0,
                w: g.width,
                h: g.console_slot_y + 4,
            }));
        }

        draw_disc_sprite(
            renderer,
            disc_tex,
            disc_cx,
            disc_cy,
            disc_size,
            if style.shape.spins_on_insert() {
                pose.disc_rot_deg
            } else if style.shape.flips_on_insert() {
                pose.disc_flip_deg
            } else {
                0.0
            },
            pose.disc_scale > 1.01 && pose.disc_drop_y < 24.0,
        );

        if pose.clip_to_slot {
            renderer.set_clip_rect(None);
        }
    }

    if pose.cover_angle_deg < 90.0 && pose.case_alpha > 0.02 {
        if let Some(cover_tex) = cache.get_or_render(text, game, theme, card.variant, true) {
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
        renderer.fill_rect(
            SdlRect {
                x: cx as i32 - shadow_w / 2,
                y: (cy + size * 0.45) as i32,
                w: shadow_w,
                h: 10,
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

fn draw_contact_shadow(renderer: &SdlRenderer, cx: i32, y: i32, w: i32, shadow_alpha: f32) {
    let base_alpha = (shadow_alpha * 64.0).clamp(0.0, 160.0);
    if base_alpha < 1.0 {
        return;
    }
    renderer.fill_rect(
        SdlRect {
            x: cx - w / 2,
            y: y - 2,
            w,
            h: 6,
        },
        Color::rgba(0, 0, 0, (base_alpha * 0.45) as u8),
    );
    renderer.fill_rect(
        SdlRect {
            x: cx - (w * 3) / 8,
            y: y - 1,
            w: (w * 3) / 4,
            h: 4,
        },
        Color::rgba(0, 0, 0, base_alpha as u8),
    );
}

#[allow(clippy::too_many_arguments)]
pub fn draw_focus_caption(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    m: &UiMetrics,
    game: &GameEntry,
    focused_idx: usize,
    total_games: usize,
    insert_phase: InsertPhase,
    theme: &Theme,
) {
    if insert_phase.is_busy() {
        return;
    }

    let g = m.layout(theme);
    let tag_size = (g.sub_size * 0.80).clamp(14.0, 20.0);
    let tag_text = game.system_tag.as_str();
    let tag_tw = text.measure_width(tag_text, tag_size);
    let pill_w = tag_tw + 16;
    let pill_h = (text.line_height(tag_size) + 6).max(20);
    let pill_y = g.caption_y + (text.line_height(g.title_size) - pill_h) / 2;

    match theme.layout {
        LayoutMode::SingleHero | LayoutMode::CardFan => {
            let max_title_w = g.width - g.pad_x * 2 - pill_w - 14;
            let title = text.truncate_to_width(&game.title, g.title_size, max_title_w);
            let title_w = text.measure_width(&title, g.title_size);
            let total_w = title_w + 12 + pill_w;
            let start_x = (g.width - total_w) / 2;

            text.draw_ui(
                renderer,
                &title,
                start_x,
                g.caption_y,
                g.title_size,
                theme.text_primary,
            );

            let pill_x = start_x + title_w + 12;
            fill_rounded_pill_sdl(renderer, pill_x, pill_y, pill_w, pill_h, 6, theme.pill_bg);
            text.draw_ui_centered(
                renderer,
                tag_text,
                pill_x + pill_w / 2,
                pill_y + (pill_h - text.line_height(tag_size)) / 2,
                tag_size,
                theme.pill_text,
            );

            if total_games > 1 {
                if theme.layout == LayoutMode::CardFan {
                    draw_pill_pagination_sdl(renderer, &g, focused_idx, total_games, theme);
                } else {
                    draw_dot_pagination_sdl(renderer, &g, focused_idx, total_games, theme);
                }
            }
        }
        LayoutMode::EditorialInk => {
            let counter = format!("{:02}/{:02}", focused_idx + 1, total_games.max(1));
            let cw = text.measure_width(&counter, g.sub_size);
            let max_title_w = g.width - g.pad_x * 2 - cw - pill_w - 28;
            let upper_title = game.title.to_ascii_uppercase();
            let title = text.truncate_to_width(&upper_title, g.title_size, max_title_w);
            let title_w = text.measure_width(&title, g.title_size);

            text.draw_ui(
                renderer,
                &title,
                g.pad_x,
                g.caption_y,
                g.title_size,
                theme.text_primary,
            );

            let pill_x = g.pad_x + title_w + 12;
            renderer.fill_rect(
                SdlRect {
                    x: pill_x,
                    y: pill_y,
                    w: pill_w,
                    h: pill_h,
                },
                theme.pill_bg,
            );
            renderer.draw_rect(
                SdlRect {
                    x: pill_x,
                    y: pill_y,
                    w: pill_w,
                    h: pill_h,
                },
                theme.rule_color,
            );
            text.draw_ui_centered(
                renderer,
                tag_text,
                pill_x + pill_w / 2,
                pill_y + (pill_h - text.line_height(tag_size)) / 2,
                tag_size,
                theme.pill_text,
            );

            let counter_y =
                g.caption_y + (text.line_height(g.title_size) - text.line_height(g.sub_size)) / 2;
            text.draw_ui(
                renderer,
                &counter,
                g.width - g.pad_x - cw,
                counter_y,
                g.sub_size,
                theme.text_primary,
            );
        }
        LayoutMode::HifiGeometric => {
            let counter = format!("{:02} / {:02}", focused_idx + 1, total_games.max(1));
            let cw = text.measure_width(&counter, g.sub_size);
            let max_title_w = g.width - g.pad_x * 2 - cw - pill_w - 28;
            let title = text.truncate_to_width(&game.title, g.title_size, max_title_w);
            let title_w = text.measure_width(&title, g.title_size);

            text.draw_ui(
                renderer,
                &title,
                g.pad_x,
                g.caption_y,
                g.title_size,
                theme.text_primary,
            );

            let pill_x = g.pad_x + title_w + 12;
            fill_rounded_pill_sdl(renderer, pill_x, pill_y, pill_w, pill_h, 6, theme.pill_bg);
            text.draw_ui_centered(
                renderer,
                tag_text,
                pill_x + pill_w / 2,
                pill_y + (pill_h - text.line_height(tag_size)) / 2,
                tag_size,
                theme.pill_text,
            );

            let counter_y =
                g.caption_y + (text.line_height(g.title_size) - text.line_height(g.sub_size)) / 2;
            text.draw_ui(
                renderer,
                &counter,
                g.width - g.pad_x - cw,
                counter_y,
                g.sub_size,
                theme.text_muted,
            );
        }
    }
}

fn draw_dot_pagination_sdl(
    renderer: &SdlRenderer,
    g: &LayoutGeometry,
    focused_idx: usize,
    total: usize,
    theme: &Theme,
) {
    let spacing = 16;
    let total_w = (total as i32 - 1) * spacing;
    let start_x = g.width / 2 - total_w / 2;
    for i in 0..total {
        let cx = start_x + i as i32 * spacing;
        if i == focused_idx {
            fill_circle_sdl(renderer, cx, g.dots_y, 4, theme.text_primary);
        } else {
            fill_circle_sdl(renderer, cx, g.dots_y, 3, theme.text_muted.with_alpha(110));
        }
    }
}

fn draw_pill_pagination_sdl(
    renderer: &SdlRenderer,
    g: &LayoutGeometry,
    focused_idx: usize,
    total: usize,
    theme: &Theme,
) {
    let active_w = 22;
    let dot_d = 6;
    let gap = 10;
    let total_w = active_w + (total as i32 - 1) * dot_d + (total as i32 - 1) * gap;
    let mut x = g.width / 2 - total_w / 2;
    let active_col = theme.accent_override.unwrap_or(theme.text_primary);

    for i in 0..total {
        if i == focused_idx {
            fill_rounded_pill_sdl(renderer, x, g.dots_y - 3, active_w, 6, 3, active_col);
            x += active_w + gap;
        } else {
            fill_circle_sdl(
                renderer,
                x + dot_d / 2,
                g.dots_y,
                dot_d / 2,
                theme.text_muted.with_alpha(115),
            );
            x += dot_d + gap;
        }
    }
}

fn fill_rounded_pill_sdl(
    renderer: &SdlRenderer,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    radius: i32,
    col: Color,
) {
    if w <= 0 || h <= 0 || col.a == 0 {
        return;
    }
    let r = radius.min(w / 2).min(h / 2).max(0);
    if r == 0 {
        renderer.fill_rect(SdlRect { x, y, w, h }, col);
        return;
    }
    renderer.fill_rect(
        SdlRect {
            x,
            y: y + r,
            w,
            h: (h - r * 2).max(0),
        },
        col,
    );
    let rf = r as f32;
    for dy in 0..r {
        let cy_off = rf - (dy as f32 + 0.5);
        let exact_inset = rf - (rf * rf - cy_off * cy_off).max(0.0).sqrt();
        let solid_inset = exact_inset.ceil() as i32;
        let frac = (solid_inset as f32 - exact_inset).clamp(0.0, 1.0);
        let span_w = (w - solid_inset * 2).max(0);
        let edge_alpha = ((col.a as f32) * frac).round() as u8;
        let edge_col = col.with_alpha(edge_alpha);

        for row_y in [y + dy, y + h - 1 - dy] {
            if span_w > 0 {
                renderer.fill_rect(
                    SdlRect {
                        x: x + solid_inset,
                        y: row_y,
                        w: span_w,
                        h: 1,
                    },
                    col,
                );
            }
            if edge_alpha > 0 && solid_inset > 0 {
                renderer.fill_rect(
                    SdlRect {
                        x: x + solid_inset - 1,
                        y: row_y,
                        w: 1,
                        h: 1,
                    },
                    edge_col,
                );
                renderer.fill_rect(
                    SdlRect {
                        x: x + w - solid_inset,
                        y: row_y,
                        w: 1,
                        h: 1,
                    },
                    edge_col,
                );
            }
        }
    }
}

fn fill_circle_sdl(renderer: &SdlRenderer, cx: i32, cy: i32, r: i32, col: Color) {
    if r <= 0 || col.a == 0 {
        return;
    }
    let rf = r as f32;
    for dy in -r..=r {
        let yf = dy as f32;
        let exact_dx = (rf * rf - yf * yf).max(0.0).sqrt();
        let solid_dx = exact_dx.floor() as i32;
        let frac = (exact_dx - solid_dx as f32).clamp(0.0, 1.0);
        if solid_dx > 0 {
            renderer.fill_rect(
                SdlRect {
                    x: cx - solid_dx,
                    y: cy + dy,
                    w: solid_dx * 2,
                    h: 1,
                },
                col,
            );
        }
        let edge_alpha = ((col.a as f32) * frac).round() as u8;
        if edge_alpha > 0 {
            let edge_col = col.with_alpha(edge_alpha);
            renderer.fill_rect(
                SdlRect {
                    x: cx - solid_dx - 1,
                    y: cy + dy,
                    w: 1,
                    h: 1,
                },
                edge_col,
            );
            renderer.fill_rect(
                SdlRect {
                    x: cx + solid_dx,
                    y: cy + dy,
                    w: 1,
                    h: 1,
                },
                edge_col,
            );
        }
    }
}

fn contrast_text_for(fill: Color) -> Color {
    if fill.luminance() > 0.56 {
        Color::rgb(22, 24, 28)
    } else {
        Color::rgb(255, 255, 255)
    }
}

pub fn draw_overlay_footer_hints(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    m: &UiMetrics,
    hints: &str,
    theme: &Theme,
) {
    let y = m.height - text.line_height(m.hint_size) - 12;
    let clipped = text.truncate_to_width(hints, m.hint_size, m.width - m.pad_x * 2);
    text.draw_ui_centered(
        renderer,
        &clipped,
        m.width / 2,
        y,
        m.hint_size,
        theme.text_muted,
    );
}

pub fn draw_toast(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    m: &UiMetrics,
    msg: &str,
    alpha: u8,
    theme: &Theme,
) {
    if alpha == 0 || msg.is_empty() {
        return;
    }
    let tw = text.measure_width(msg, m.hint_size) + 28;
    let th = text.line_height(m.hint_size) + 12;
    let x = (m.width - tw) / 2;
    let y = 16;
    let bg_a = ((alpha as u32 * 238) / 255) as u8;
    let border_a = ((alpha as u32 * theme.overlay_border.a as u32) / 255) as u8;
    renderer.fill_rect(
        SdlRect { x, y, w: tw, h: th },
        theme.overlay_bg.with_alpha(bg_a),
    );
    renderer.draw_rect(
        SdlRect { x, y, w: tw, h: th },
        theme.overlay_border.with_alpha(border_a),
    );
    text.draw_ui_centered(
        renderer,
        msg,
        m.width / 2,
        y + 6,
        m.hint_size,
        theme.text_primary.with_alpha(alpha),
    );
}

pub fn draw_hardware_osd(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    m: &UiMetrics,
    osd: &OsdView,
    accent: Color,
    theme: &Theme,
) {
    let alpha_f = osd.alpha.clamp(0.0, 1.0);
    let alpha_u8 = (alpha_f * 255.0).round() as u8;
    if alpha_u8 == 0 {
        return;
    }

    let g = m.layout(theme);
    let pill_w = ((g.width as f32) * 0.44).round().clamp(240.0, 360.0) as i32;
    let pill_h = ((g.height as f32) * 0.088).round().clamp(42.0, 50.0) as i32;
    let pill_x = (g.width - pill_w) / 2;
    let pill_y = g.header_h + 10;
    let radius = pill_h / 2;

    let shadow_a = ((alpha_u8 as u32 * 44) / 255) as u8;
    fill_rounded_pill_sdl(
        renderer,
        pill_x,
        pill_y + 2,
        pill_w,
        pill_h,
        radius,
        Color::rgba(0, 0, 0, shadow_a),
    );

    let border_a = ((alpha_u8 as u32 * theme.overlay_border.a as u32) / 255) as u8;
    let bg_a = ((alpha_u8 as u32 * 246) / 255) as u8;
    fill_rounded_pill_sdl(
        renderer,
        pill_x,
        pill_y,
        pill_w,
        pill_h,
        radius,
        theme.overlay_border.with_alpha(border_a),
    );
    fill_rounded_pill_sdl(
        renderer,
        pill_x + 1,
        pill_y + 1,
        pill_w - 2,
        pill_h - 2,
        (radius - 1).max(0),
        theme.overlay_bg.with_alpha(bg_a),
    );

    let fg = theme.text_primary.with_alpha(alpha_u8);
    let fill_col = theme.resolved_accent(accent).with_alpha(alpha_u8);
    let icon_cx = pill_x + 24;
    let icon_cy = pill_y + pill_h / 2;
    draw_osd_icon(renderer, osd, icon_cx, icon_cy, fg, fill_col);

    let label = if osd.muted {
        "Muted".to_string()
    } else {
        match osd.kind {
            OsdKind::Volume | OsdKind::Brightness => {
                let pct = if osd.max > 0 {
                    ((osd.value.clamp(0, osd.max) * 100) + osd.max / 2) / osd.max
                } else {
                    0
                };
                format!("{pct}%")
            }
            OsdKind::ColorTemp => format!("{}/{}", osd.value.clamp(0, osd.max), osd.max),
        }
    };

    let label_size = g.hint_size;
    let label_w = text.measure_width(&label, label_size);
    let label_slot_w = text
        .measure_width("100%", label_size)
        .max(text.measure_width("Muted", label_size))
        .max(label_w);
    let label_x = pill_x + pill_w - 16 - label_w;
    let label_y = pill_y + (pill_h - text.line_height(label_size)) / 2;
    text.draw_ui(renderer, &label, label_x, label_y, label_size, fg);

    let track_x = icon_cx + 18;
    let track_right = pill_x + pill_w - 16 - label_slot_w - 10;
    let track_w = (track_right - track_x).max(40);
    let track_h = 8;
    let track_y = pill_y + (pill_h - track_h) / 2;
    let track_r = track_h / 2;

    let track_col = theme
        .overlay_bg
        .lerp(theme.text_primary, 0.16)
        .with_alpha(alpha_u8);
    fill_rounded_pill_sdl(
        renderer, track_x, track_y, track_w, track_h, track_r, track_col,
    );

    if !osd.muted && osd.value > 0 && osd.max > 0 {
        let frac = (osd.value as f32 / osd.max as f32).clamp(0.0, 1.0);
        let raw_fill_w = ((track_w as f32) * frac).round() as i32;
        if raw_fill_w > 0 {
            let fill_w = raw_fill_w.max(track_h).min(track_w);
            fill_rounded_pill_sdl(
                renderer, track_x, track_y, fill_w, track_h, track_r, fill_col,
            );
        }
    }
}

fn draw_osd_icon(
    renderer: &SdlRenderer,
    osd: &OsdView,
    cx: i32,
    cy: i32,
    fg: Color,
    accent: Color,
) {
    match osd.kind {
        OsdKind::Volume => {
            renderer.fill_rect(
                SdlRect {
                    x: cx - 7,
                    y: cy - 3,
                    w: 4,
                    h: 6,
                },
                fg,
            );
            renderer.fill_rect(
                SdlRect {
                    x: cx - 3,
                    y: cy - 5,
                    w: 3,
                    h: 10,
                },
                fg,
            );
            renderer.fill_rect(
                SdlRect {
                    x: cx,
                    y: cy - 6,
                    w: 2,
                    h: 12,
                },
                fg,
            );
            if osd.muted || osd.value == 0 {
                renderer.draw_line(cx - 8, cy + 6, cx + 8, cy - 6, accent);
                renderer.draw_line(cx - 8, cy + 7, cx + 8, cy - 5, accent);
            } else {
                fill_circle_sdl(renderer, cx + 5, cy, 2, fg);
                if osd.value > osd.max / 2 {
                    fill_circle_sdl(renderer, cx + 9, cy - 2, 1, fg);
                    fill_circle_sdl(renderer, cx + 9, cy + 2, 1, fg);
                }
            }
        }
        OsdKind::Brightness => {
            fill_circle_sdl(renderer, cx, cy, 4, fg);
            for i in 0..8 {
                let ang = (i as f32) * std::f32::consts::FRAC_PI_4;
                let dx = (ang.cos() * 8.0).round() as i32;
                let dy = (ang.sin() * 8.0).round() as i32;
                fill_circle_sdl(renderer, cx + dx, cy + dy, 1, fg);
            }
        }
        OsdKind::ColorTemp => {
            fill_circle_sdl(renderer, cx, cy, 7, fg);
            fill_circle_sdl(renderer, cx, cy, 4, accent);
            fill_circle_sdl(renderer, cx, cy, 2, fg);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_menu_overlay(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    m: &UiMetrics,
    title: &str,
    items: &[String],
    selected: usize,
    theme: &Theme,
    system_accent: Color,
) {
    draw_fullscreen_list(
        renderer,
        text,
        m,
        title,
        items,
        selected,
        false,
        "",
        theme,
        system_accent,
    );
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
    theme: &Theme,
    system_accent: Color,
) {
    draw_fullscreen_list(
        renderer,
        text,
        m,
        title,
        items,
        selected,
        true,
        empty_msg,
        theme,
        system_accent,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_fullscreen_list(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    m: &UiMetrics,
    title: &str,
    items: &[String],
    selected: usize,
    show_counter: bool,
    empty_msg: &str,
    theme: &Theme,
    system_accent: Color,
) {
    const PILL_INSET_X: i32 = 10;
    const PILL_RADIUS: i32 = 10;
    const SCROLLBAR_W: i32 = 4;
    const SCROLLBAR_GAP: i32 = 10;

    let g = m.layout(theme);
    let section_y = g.header_h + 6;
    let title_h = text.line_height(g.title_size);

    let counter_w = if show_counter && !items.is_empty() {
        let pos_label = format!("{}/{}", selected + 1, items.len());
        let pw = text.measure_width(&pos_label, g.hint_size);
        let counter_y = section_y + (title_h - text.line_height(g.hint_size)) / 2;
        text.draw_ui(
            renderer,
            &pos_label,
            g.width - g.pad_x - pw,
            counter_y,
            g.hint_size,
            theme.text_muted,
        );
        pw + 16
    } else {
        0
    };

    let max_title_w = (g.width - g.pad_x * 2 - counter_w).max(60);
    let header_title = text.truncate_to_width(title, g.title_size, max_title_w);
    text.draw_ui(
        renderer,
        &header_title,
        g.pad_x,
        section_y,
        g.title_size,
        theme.text_primary,
    );

    let divider_y = section_y + title_h + 10;
    renderer.fill_rect(
        SdlRect {
            x: g.pad_x,
            y: divider_y,
            w: (g.width - g.pad_x * 2).max(0),
            h: 1,
        },
        theme.rule_color,
    );

    let menu_size = (g.height as f32 * 0.050).clamp(20.0, 32.0);
    let item_line_h = text.line_height(menu_size);
    let row_h = (item_line_h + 16).max(38);
    let list_y = divider_y + 12;
    let footer_top = g.height - text.line_height(g.hint_size) - 18;
    let list_h = (footer_top - list_y).max(row_h);
    let visible = (list_h / row_h).max(1) as usize;

    if items.is_empty() {
        if !empty_msg.is_empty() {
            let clipped = text.truncate_to_width(empty_msg, menu_size, g.width - g.pad_x * 2);
            text.draw_ui_centered(
                renderer,
                &clipped,
                g.width / 2,
                list_y + (list_h - item_line_h) / 2,
                menu_size,
                theme.text_muted,
            );
        }
        return;
    }

    let max_top = items.len().saturating_sub(visible);
    let scroll_top = selected.saturating_sub(visible / 2).min(max_top);
    let end = (scroll_top + visible).min(items.len());
    let has_scrollbar = items.len() > visible;

    let pill_x = (g.pad_x - PILL_INSET_X).max(4);
    let pill_right = (g.width - g.pad_x + PILL_INSET_X).min(g.width - 4);
    let scrollbar_reserve = if has_scrollbar {
        SCROLLBAR_W + SCROLLBAR_GAP
    } else {
        0
    };
    let pill_w = (pill_right - pill_x - scrollbar_reserve).max(40);
    let max_item_w = (pill_x + pill_w - PILL_INSET_X - g.pad_x).max(40);

    let sel_fill = theme.resolved_accent(system_accent);
    let sel_text = contrast_text_for(sel_fill);

    for (vis_i, idx) in (scroll_top..end).enumerate() {
        let ry = list_y + (vis_i as i32) * row_h;
        let is_sel = idx == selected;
        if is_sel {
            fill_rounded_pill_sdl(
                renderer,
                pill_x,
                ry + 2,
                pill_w,
                row_h - 4,
                PILL_RADIUS,
                sel_fill,
            );
        }
        let col = if is_sel { sel_text } else { theme.text_primary };
        let clipped = text.truncate_to_width(&items[idx], menu_size, max_item_w);
        text.draw_ui(
            renderer,
            &clipped,
            g.pad_x,
            ry + (row_h - item_line_h) / 2,
            menu_size,
            col,
        );
    }

    if has_scrollbar {
        let track_x = pill_x + pill_w + SCROLLBAR_GAP;
        let track_h = ((visible as i32) * row_h - 4).max(16);
        renderer.fill_rect(
            SdlRect {
                x: track_x,
                y: list_y + 2,
                w: SCROLLBAR_W,
                h: track_h,
            },
            theme.rule_color.with_alpha(120),
        );
        let thumb_h = ((track_h * visible as i32) / items.len() as i32).max(16);
        let travel = (track_h - thumb_h).max(0);
        let thumb_y = list_y
            + 2
            + if max_top > 0 {
                (travel * scroll_top as i32) / max_top as i32
            } else {
                0
            };
        renderer.fill_rect(
            SdlRect {
                x: track_x,
                y: thumb_y,
                w: SCROLLBAR_W,
                h: thumb_h,
            },
            sel_fill,
        );
    }
}

pub fn draw_empty_state(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    m: &UiMetrics,
    collection_name: &str,
    theme: &Theme,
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
        m.height / 2 - 48,
        m.title_size,
        theme.text_primary,
    );
    let hint = text.truncate_to_width(
        &format!("Press Menu -> Shelf Management -> Add Game (or edit Collections/{col_file}.txt)"),
        m.sub_size,
        m.width - m.pad_x * 2,
    );
    text.draw_ui_centered(
        renderer,
        &hint,
        m.width / 2,
        m.height / 2 - 4,
        m.sub_size,
        theme.text_muted,
    );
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

fn read_wifi_status() -> WifiStatus {
    let Ok(entries) = fs::read_dir("/sys/class/net") else {
        return WifiStatus::Disconnected;
    };
    let wireless_proc = fs::read_to_string("/proc/net/wireless").ok();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let iface = name.to_string_lossy();
        let dir = entry.path();
        let is_wireless = iface.starts_with("wl") || dir.join("wireless").is_dir();
        if !is_wireless {
            continue;
        }
        let operstate = fs::read_to_string(dir.join("operstate")).unwrap_or_default();
        let state = operstate.trim();
        let carrier_up = fs::read_to_string(dir.join("carrier"))
            .map(|c| c.trim() == "1")
            .unwrap_or(false);
        if state == "up" || (state == "unknown" && carrier_up) {
            let bars = wireless_proc
                .as_deref()
                .and_then(|raw| parse_proc_net_wireless_bars(raw, &iface))
                .unwrap_or(3);
            return WifiStatus::Connected(bars);
        }
    }
    WifiStatus::Disconnected
}

pub fn parse_proc_net_wireless_bars(content: &str, iface: &str) -> Option<u8> {
    for line in content.lines().skip(2) {
        let Some((dev, rest)) = line.split_once(':') else {
            continue;
        };
        if dev.trim() != iface {
            continue;
        }
        let mut fields = rest.split_whitespace();
        let _status = fields.next()?;
        let quality: f32 = fields.next()?.trim_end_matches('.').parse().ok()?;
        let level: f32 = fields.next()?.trim_end_matches('.').parse().ok()?;
        if level < 0.0 {
            let bars = if level >= -62.0 {
                3
            } else if level >= -76.0 {
                2
            } else {
                1
            };
            return Some(bars);
        }
        if quality > 0.0 {
            let bars = if quality >= 45.0 {
                3
            } else if quality >= 22.0 {
                2
            } else {
                1
            };
            return Some(bars);
        }
    }
    None
}

fn sdf_wifi_wedge(dx: f32, dy: f32, radius: f32) -> f32 {
    let s = std::f32::consts::FRAC_1_SQRT_2;
    let ax = dx.abs();
    let d_arc = dx.hypot(dy) - radius;
    let proj = (ax * s - dy * s).clamp(0.0, radius);
    let d_ray = (ax - proj * s).hypot(dy + proj * s);
    if ax + dy <= 0.0 {
        if d_arc <= 0.0 {
            d_arc.max(-d_ray)
        } else {
            d_arc
        }
    } else {
        d_ray
    }
}

fn sdf_wifi_arc(dx: f32, dy: f32, radius: f32) -> f32 {
    if dy <= 0.0 && dx.abs() <= -dy {
        (dx.hypot(dy) - radius).abs()
    } else {
        let end_x = radius * std::f32::consts::FRAC_1_SQRT_2;
        let end_y = -end_x;
        let d_left = (dx + end_x).hypot(dy - end_y);
        let d_right = (dx - end_x).hypot(dy - end_y);
        d_left.min(d_right)
    }
}

fn sdf_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let abx = bx - ax;
    let aby = by - ay;
    let len_sq = abx * abx + aby * aby;
    if len_sq <= 1e-6 {
        return (px - ax).hypot(py - ay);
    }
    let t = (((px - ax) * abx + (py - ay) * aby) / len_sq).clamp(0.0, 1.0);
    (px - (ax + abx * t)).hypot(py - (ay + aby * t))
}

pub fn render_wifi_icon_canvas(
    width: i32,
    height: i32,
    status: WifiStatus,
    color: Color,
) -> PixelCanvas {
    let w = width.max(12);
    let h = height.max(10);
    let mut canvas = PixelCanvas::new(w, h);
    let wf = w as f32;
    let hf = h as f32;
    let cx = wf * 0.5;
    let cy = hf * 0.90;

    let base_r = (hf * 0.26).max(2.6);
    let half_t = (hf * 0.09).max(0.9);
    let arc_radii = [hf * 0.48, hf * 0.79];

    let active_bars = match status {
        WifiStatus::Connected(bars) => bars.clamp(1, 3),
        WifiStatus::Disconnected => 0,
    };
    let dim_alpha = ((color.a as f32) * 0.28).round().clamp(18.0, 255.0) as u8;
    let offline_wave_alpha = ((color.a as f32) * 0.50).round().clamp(40.0, 255.0) as u8;
    let slash_alpha = color.a;

    let slash_ax = wf * 0.16;
    let slash_ay = hf * 0.12;
    let slash_bx = wf * 0.84;
    let slash_by = hf * 0.88;
    let is_disconnected = matches!(status, WifiStatus::Disconnected);

    for py in 0..h {
        let y = py as f32 + 0.5;
        let dy = y - cy;
        for px in 0..w {
            let x = px as f32 + 0.5;
            let dx = x - cx;

            let slash_dist = if is_disconnected {
                sdf_segment(x, y, slash_ax, slash_ay, slash_bx, slash_by)
            } else {
                f32::INFINITY
            };
            let slash_cutout = if is_disconnected {
                ((slash_dist - (half_t + 0.85)) / 1.0).clamp(0.0, 1.0)
            } else {
                1.0
            };

            let wave_dim = if is_disconnected {
                offline_wave_alpha
            } else {
                dim_alpha
            };

            let wedge_dist = sdf_wifi_wedge(dx, dy, base_r) - 0.35;
            let wedge_cov = ((0.65 - wedge_dist).clamp(0.0, 1.3) / 1.3) * slash_cutout;
            if wedge_cov > 0.0 {
                let base_a = if active_bars >= 1 { color.a } else { wave_dim };
                let a = (base_a as f32 * wedge_cov).round().clamp(0.0, 255.0) as u8;
                canvas.blend_px(px, py, color.with_alpha(a));
            }

            for (idx, &radius) in arc_radii.iter().enumerate() {
                let dist = sdf_wifi_arc(dx, dy, radius);
                let cov = ((half_t + 0.65 - dist).clamp(0.0, 1.3) / 1.3) * slash_cutout;
                if cov > 0.0 {
                    let is_lit = active_bars >= (idx as u8 + 2);
                    let base_a = if is_lit { color.a } else { wave_dim };
                    let a = (base_a as f32 * cov).round().clamp(0.0, 255.0) as u8;
                    canvas.blend_px(px, py, color.with_alpha(a));
                }
            }

            if is_disconnected {
                let slash_cov = (half_t + 0.65 - slash_dist).clamp(0.0, 1.3) / 1.3;
                if slash_cov > 0.0 {
                    let a = (slash_alpha as f32 * slash_cov).round().clamp(0.0, 255.0) as u8;
                    canvas.blend_px(px, py, color.with_alpha(a));
                }
            }
        }
    }

    canvas
}

pub struct LabelPrinterPreviewView<'a> {
    pub game: &'a GameEntry,
    pub match_meta: &'a str,
    pub option_label: &'a str,
    pub is_optical: bool,
    pub tab_is_disc: bool,
    pub cover_ready: bool,
    pub disc_ready: bool,
    pub has_options: bool,
    pub preview_key: &'a PreviewKey,
    pub art_override: Option<&'a RgbaImage>,
    pub is_loading_art: bool,
}

fn draw_printer_header(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    m: &UiMetrics,
    theme: &Theme,
    system_accent: Color,
    tabs: Option<(bool, bool, bool)>,
) -> i32 {
    let g = m.layout(theme);
    let section_y = g.header_h + 6;
    let title_h = text.line_height(g.title_size);
    let accent = theme.accent_override.unwrap_or(system_accent);

    let tabs_w = if let Some((tab_is_disc, cover_ready, disc_ready)) = tabs {
        let compact = g.width < 720;
        let cover_mark = if cover_ready { " *" } else { "" };
        let disc_mark = if disc_ready { " *" } else { "" };
        let cover_label = if compact {
            format!("[L1] Cover{cover_mark}")
        } else {
            format!("[L1] Case Cover{cover_mark}")
        };
        let disc_label = if compact {
            format!("Disc{disc_mark} [R1]")
        } else {
            format!("Disc Face{disc_mark} [R1]")
        };

        let pill_pad_x = 12;
        let pill_gap = 8;
        let tab_font_size = g.hint_size;
        let tab_line_h = text.line_height(tab_font_size);
        let pill_h = (tab_line_h + 8).max(24);
        let cover_w = text.measure_width(&cover_label, tab_font_size) + pill_pad_x * 2;
        let disc_w = text.measure_width(&disc_label, tab_font_size) + pill_pad_x * 2;
        let total_w = cover_w + pill_gap + disc_w;
        let pill_y = section_y + (title_h - pill_h) / 2;
        let cover_x = g.width - g.pad_x - total_w;
        let disc_x = cover_x + cover_w + pill_gap;

        for (label, px, pw, active) in [
            (&cover_label, cover_x, cover_w, !tab_is_disc),
            (&disc_label, disc_x, disc_w, tab_is_disc),
        ] {
            let bg = if active { accent } else { theme.pill_bg };
            let fg = if active {
                contrast_text_for(bg)
            } else {
                theme.pill_text
            };
            fill_rounded_pill_sdl(renderer, px, pill_y, pw, pill_h, 8, bg);
            text.draw_ui_centered(
                renderer,
                label,
                px + pw / 2,
                pill_y + (pill_h - tab_line_h) / 2,
                tab_font_size,
                fg,
            );
        }
        total_w + 16
    } else {
        0
    };

    let max_title_w = (g.width - g.pad_x * 2 - tabs_w).max(80);
    let header_title = text.truncate_to_width("Label Printer", g.title_size, max_title_w);
    text.draw_ui(
        renderer,
        &header_title,
        g.pad_x,
        section_y,
        g.title_size,
        theme.text_primary,
    );

    let divider_y = section_y + title_h + 10;
    renderer.fill_rect(
        SdlRect {
            x: g.pad_x,
            y: divider_y,
            w: (g.width - g.pad_x * 2).max(0),
            h: 1,
        },
        theme.rule_color,
    );
    divider_y
}

pub fn draw_label_printer_loading(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    m: &UiMetrics,
    theme: &Theme,
    system_accent: Color,
    game_title: &str,
    status: &str,
) {
    let divider_y = draw_printer_header(renderer, text, m, theme, system_accent, None);
    let g = m.layout(theme);
    let footer_top = g.height - text.line_height(g.hint_size) - 18;
    let body_h = (footer_top - divider_y).max(100);
    let max_w = (g.width - g.pad_x * 4).max(160);

    let title_h = text.line_height(g.title_size);
    let sub_h = text.line_height(g.sub_size);
    let center_y = divider_y + (body_h - (title_h + sub_h + 14)) / 2;

    let clipped_title = text.truncate_to_width(game_title, g.title_size, max_w);
    text.draw_ui_centered(
        renderer,
        &clipped_title,
        g.width / 2,
        center_y,
        g.title_size,
        theme.text_primary,
    );

    let clipped_status = text.truncate_to_width(status, g.sub_size, max_w);
    text.draw_ui_centered(
        renderer,
        &clipped_status,
        g.width / 2,
        center_y + title_h + 14,
        g.sub_size,
        theme.text_muted,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn draw_label_printer_preview(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    cache: &mut ArtCache,
    m: &UiMetrics,
    theme: &Theme,
    system_accent: Color,
    view: LabelPrinterPreviewView<'_>,
) {
    let tabs = view
        .is_optical
        .then_some((view.tab_is_disc, view.cover_ready, view.disc_ready));
    let divider_y = draw_printer_header(renderer, text, m, theme, system_accent, tabs);
    let g = m.layout(theme);
    let footer_top = g.height - text.line_height(g.hint_size) - 18;

    let meta_y = divider_y + 10;
    let meta_h = text.line_height(g.hint_size);
    let clipped_meta = text.truncate_to_width(view.match_meta, g.hint_size, g.width - g.pad_x * 2);
    text.draw_ui_centered(
        renderer,
        &clipped_meta,
        g.width / 2,
        meta_y,
        g.hint_size,
        theme.text_muted,
    );

    let pill_font_size = g.sub_size.min(20.0);
    let pill_text_h = text.line_height(pill_font_size);
    let pill_h = (pill_text_h + 10).max(28);
    let pill_y = footer_top - pill_h - 10;

    let stage_top = meta_y + meta_h + 12;
    let stage_bottom = pill_y - 12;
    let stage_h = (stage_bottom - stage_top).max(110);
    let stage_w = ((g.width - g.pad_x * 2) as f32 * 0.72).round().max(120.0) as i32;

    if !view.has_options {
        let empty = "No artwork options available for this side";
        let clipped = text.truncate_to_width(empty, g.sub_size, g.width - g.pad_x * 2);
        text.draw_ui_centered(
            renderer,
            &clipped,
            g.width / 2,
            stage_top + (stage_h - text.line_height(g.sub_size)) / 2,
            g.sub_size,
            theme.text_muted,
        );
    } else if let Some(tex) = cache.get_or_render_printer_preview(
        renderer,
        text,
        view.game,
        theme,
        view.preview_key,
        view.art_override,
        view.tab_is_disc,
    ) {
        let tw = tex.width.max(1) as f32;
        let th = tex.height.max(1) as f32;
        let scale = (stage_w as f32 / tw).min(stage_h as f32 / th);
        let draw_w = (tw * scale).round().max(1.0) as i32;
        let draw_h = (th * scale).round().max(1.0) as i32;
        let dst = SdlRect {
            x: (g.width - draw_w) / 2,
            y: stage_top + (stage_h - draw_h) / 2,
            w: draw_w,
            h: draw_h,
        };
        tex.set_alpha(if view.is_loading_art { 185 } else { 255 });
        tex.set_color_mod(255, 255, 255);
        renderer.copy(tex, None, Some(dst));
    }

    if view.has_options && view.is_loading_art {
        let msg = "Downloading preview...";
        let tw = text.measure_width(msg, g.hint_size) + 26;
        let th = text.line_height(g.hint_size) + 12;
        let bx = (g.width - tw) / 2;
        let by = stage_top + (stage_h - th) / 2;
        fill_rounded_pill_sdl(
            renderer,
            bx,
            by,
            tw,
            th,
            8,
            theme.overlay_bg.with_alpha(232),
        );
        text.draw_ui_centered(
            renderer,
            msg,
            g.width / 2,
            by + (th - text.line_height(g.hint_size)) / 2,
            g.hint_size,
            theme.text_primary,
        );
    }

    let clipped_opt = text.truncate_to_width(
        view.option_label,
        pill_font_size,
        g.width - g.pad_x * 2 - 28,
    );
    let pill_w = (text.measure_width(&clipped_opt, pill_font_size) + 28)
        .min(g.width - g.pad_x * 2)
        .max(60);
    let pill_x = (g.width - pill_w) / 2;
    fill_rounded_pill_sdl(renderer, pill_x, pill_y, pill_w, pill_h, 9, theme.pill_bg);
    text.draw_ui_centered(
        renderer,
        &clipped_opt,
        g.width / 2,
        pill_y + (pill_h - pill_text_h) / 2,
        pill_font_size,
        theme.pill_text,
    );
}

pub fn draw_label_printer_error(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    m: &UiMetrics,
    theme: &Theme,
    system_accent: Color,
    title: &str,
    detail: &str,
) {
    let divider_y = draw_printer_header(renderer, text, m, theme, system_accent, None);
    let g = m.layout(theme);
    let accent = theme.accent_override.unwrap_or(system_accent);
    let footer_top = g.height - text.line_height(g.hint_size) - 18;
    let max_w = (g.width - g.pad_x * 3).max(160);

    let title_h = text.line_height(g.title_size);
    let line_h = text.line_height(g.sub_size);
    let lines = text.wrap_lines(detail, g.sub_size, max_w, 4);
    let total_h = title_h + 14 + (lines.len() as i32 * (line_h + 4));
    let mut y = divider_y + ((footer_top - divider_y) - total_h).max(20) / 2;

    let clipped_title = text.truncate_to_width(title, g.title_size, max_w);
    text.draw_ui_centered(
        renderer,
        &clipped_title,
        g.width / 2,
        y,
        g.title_size,
        accent,
    );
    y += title_h + 14;

    for line in lines {
        text.draw_ui_centered(
            renderer,
            &line,
            g.width / 2,
            y,
            g.sub_size,
            theme.text_primary,
        );
        y += line_h + 4;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_proc_net_wireless_signal_bars() {
        let sample = "\
Inter-| sta-|   Quality        |   Discarded packets               | Missed | WE
 face | tus | link level noise |  nwid  crypt   frag  retry   misc | beacon | 22
 wlan0: 0000   58.  -52.  -256        0      0      0      0      0        0
 wlan1: 0000   28.  -74.  -256        0      0      0      0      0        0
 wlan2: 0000   10.  -84.  -256        0      0      0      0      0        0
";
        assert_eq!(parse_proc_net_wireless_bars(sample, "wlan0"), Some(3));
        assert_eq!(parse_proc_net_wireless_bars(sample, "wlan1"), Some(2));
        assert_eq!(parse_proc_net_wireless_bars(sample, "wlan2"), Some(1));
        assert_eq!(parse_proc_net_wireless_bars(sample, "eth0"), None);
    }

    #[test]
    fn renders_distinct_connected_and_disconnected_wifi_icons() {
        let fg = Color::rgb(220, 224, 232);
        let conn = render_wifi_icon_canvas(24, 20, WifiStatus::Connected(3), fg);
        let disc = render_wifi_icon_canvas(24, 20, WifiStatus::Disconnected, fg);
        assert!(conn.data.iter().skip(3).step_by(4).any(|&a| a > 200));
        assert_ne!(conn.data, disc.data);
    }
}
