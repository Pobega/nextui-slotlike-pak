use std::fs;

use image::RgbaImage;

use crate::art_cache::{focused_cart_back_variant, ArtCache};
use crate::cart_renderer::{
    disc_well_layout, normalized_label_target, MediaRenderVariant, PixelCanvas,
};
use crate::console_shapes::{
    cart_slot_clip_y, clamshell_layout, console_height_for_shape, console_top_y_for_shape,
    project_clamshell_lid, psp_umd_door_rect, seated_cart_bottom_y, ClamshellLayout,
    CLAMSHELL_OPEN_ANGLE_DEG,
};
use crate::hardware_controls::HardwareControlGeometry;
use crate::library::GameEntry;
use crate::media_style::{MediaShape, MediaStyle};
use crate::osd::{AudioOutput, OsdKind, OsdView};
use crate::printer_shapes::PrinterDeckLayout;
use crate::scraper::logo_label::{preset_swatch_rgb, LOGO_PRESET_COUNT};
use crate::scraper::PreviewKey;
use crate::sdl::{Color, SdlFPoint, SdlFRect, SdlRect, SdlRenderer, SdlTexture};
use crate::svg_assets::{apply_tokens, color_alpha_str, color_hex, render_svg_to_rgba};
use crate::text::TextEngine;
use crate::theme::{LayoutGeometry, LayoutMode, Theme};
use crate::ui::anim::{
    ease_in_cubic, ease_in_out_cubic, ease_out_cubic, stepped_thermal_feed, BackdropBlend,
    InsertPhase, LaunchAnimKind, PrinterBenchPhase, CASE_OPEN_HINGE_FRAC, PRINTER_FEED_PRINT_SECS,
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
    pub audio_output: AudioOutput,
}

impl SystemStatus {
    pub fn read_live(is_24h: bool) -> Self {
        let time_str = current_local_time(is_24h);
        let (battery_pct, charging) = read_battery_sysfs();
        let wifi = read_wifi_status();
        let audio_output = if read_evdev_headphone_jack() {
            AudioOutput::WiredHeadphones
        } else {
            AudioOutput::None
        };
        Self {
            time_str,
            battery_pct,
            charging,
            wifi,
            audio_output,
        }
    }

    pub fn refresh_time(&mut self, is_24h: bool) {
        self.time_str = current_local_time(is_24h);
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
    pub slot: isize,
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

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RemoveSettleView {
    pub remaining: f32,
    pub direction: f32,
    pub removed_width_factor: f32,
}

impl RemoveSettleView {
    pub fn is_active(self) -> bool {
        self.remaining > REMOVE_VISUAL_EPSILON && self.direction != 0.0
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ShelfReorderView {
    pub active: bool,
    pub lift_progress: f32,
    pub pre_lift_progress: f32,
    pub clock_secs: f32,
    pub displaced_slot: Option<isize>,
    pub displaced_slot_offset: f32,
    pub can_move_left: bool,
    pub can_move_right: bool,
}

fn theme_card_gap_px(theme: &Theme, g: &LayoutGeometry) -> f32 {
    let gap_frac = theme.card_spacing.unwrap_or(match theme.layout {
        LayoutMode::SingleHero => 0.14,
        LayoutMode::EditorialInk => 0.21,
        LayoutMode::HifiGeometric => 0.205,
        LayoutMode::CardFan => 0.195,
    });
    g.width as f32 * gap_frac
}

fn focused_resting_bottom(theme: &Theme, g: &LayoutGeometry) -> f32 {
    match theme.layout {
        LayoutMode::SingleHero => g.hero_resting_bottom,
        LayoutMode::EditorialInk => g.hero_resting_bottom - 10.0,
        LayoutMode::HifiGeometric => g.hero_resting_bottom - 8.0,
        LayoutMode::CardFan => g.hero_resting_bottom - 12.0,
    }
}

fn slot_shifts_in_on_remove(slot: isize, focused_slot: isize, direction: f32) -> bool {
    if direction > 0.0 {
        slot >= focused_slot
    } else {
        slot <= focused_slot
    }
}

fn effective_settle_dist(
    slot: isize,
    scroll_pos: f32,
    focused_slot: isize,
    settle: RemoveSettleView,
) -> f32 {
    let base = slot as f32 - scroll_pos;
    if settle.is_active() && slot_shifts_in_on_remove(slot, focused_slot, settle.direction) {
        base + settle.direction * settle.remaining
    } else {
        base
    }
}

fn slot_card_width(game: &GameEntry, abs_dist: f32, g: &LayoutGeometry, theme: &Theme) -> f32 {
    let focus_t = (1.0 - abs_dist).clamp(0.0, 1.0);
    let scale = layout_card_scale(theme, abs_dist, focus_t);
    let style = MediaStyle::for_game(game);
    (g.hero_h as f32) * scale * style.shape.relative_scale() * style.aspect_ratio
}

pub fn compute_idle_carousel_poses(
    g: &LayoutGeometry,
    games: &[GameEntry],
    focused_idx: usize,
    scroll_pos: f32,
    scroll_vel: f32,
    theme: &Theme,
) -> Vec<CarouselCardPose> {
    compute_carousel_poses_with_settle(
        g,
        games,
        focused_idx,
        scroll_pos,
        scroll_vel,
        theme,
        RemoveSettleView::default(),
    )
}

pub fn compute_carousel_poses_with_settle(
    g: &LayoutGeometry,
    games: &[GameEntry],
    focused_idx: usize,
    scroll_pos: f32,
    scroll_vel: f32,
    theme: &Theme,
    settle: RemoveSettleView,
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
    let len_isize = games.len() as isize;
    let settle_focused_slot = focused_idx.min(games.len() - 1) as isize;

    let mut visible_slots: Vec<isize> = (slot_min..=slot_max)
        .filter(|&slot| {
            effective_settle_dist(slot, scroll_pos, settle_focused_slot, settle).abs() <= max_dist
        })
        .collect();

    let focused_slot = if settle.is_active() {
        Some(settle_focused_slot)
    } else {
        visible_slots
            .iter()
            .copied()
            .filter(|&slot| slot.rem_euclid(len_isize) as usize == focused_idx)
            .min_by(|&a, &b| {
                let da = (a as f32 - scroll_pos).abs();
                let db = (b as f32 - scroll_pos).abs();
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            })
    };

    visible_slots.sort_by(|&a, &b| {
        let da = effective_settle_dist(a, scroll_pos, settle_focused_slot, settle).abs();
        let db = effective_settle_dist(b, scroll_pos, settle_focused_slot, settle).abs();
        db.partial_cmp(&da)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| (Some(a) == focused_slot).cmp(&(Some(b) == focused_slot)))
    });

    let center_x = g.width as f32 * 0.5;
    let gap_px = theme_card_gap_px(theme, g);
    let card_centers = if settle.is_active() {
        compute_settle_card_centers(
            games,
            slot_min,
            slot_count,
            settle_focused_slot,
            scroll_pos,
            g,
            theme,
            center_x,
            gap_px,
            settle,
        )
    } else {
        compute_edge_spaced_centers(
            games, slot_min, slot_count, scroll_pos, g, theme, center_x, gap_px,
        )
    };
    let mut poses = Vec::with_capacity(visible_slots.len());

    for slot in visible_slots {
        let idx = slot.rem_euclid(len_isize) as usize;
        let game = &games[idx];
        let style = MediaStyle::for_game(game);
        let dist = effective_settle_dist(slot, scroll_pos, settle_focused_slot, settle);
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
            slot,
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
            let abs_dist = (slot as f32 - scroll_pos).abs();
            slot_card_width(&games[idx], abs_dist, g, theme)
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

#[allow(clippy::too_many_arguments)]
fn compute_settle_card_centers(
    games: &[GameEntry],
    slot_min: isize,
    slot_count: usize,
    focused_slot: isize,
    scroll_pos: f32,
    g: &LayoutGeometry,
    theme: &Theme,
    center_x: f32,
    gap_px: f32,
    settle: RemoveSettleView,
) -> Vec<f32> {
    let len_isize = games.len() as isize;
    let widths: Vec<f32> = (0..slot_count)
        .map(|offset| {
            let slot = slot_min + offset as isize;
            let idx = slot.rem_euclid(len_isize) as usize;
            let abs_dist = effective_settle_dist(slot, scroll_pos, focused_slot, settle).abs();
            slot_card_width(&games[idx], abs_dist, g, theme)
        })
        .collect();

    let mut centers = vec![center_x; slot_count];
    let focus_off =
        (focused_slot - slot_min).clamp(0, slot_count.saturating_sub(1) as isize) as usize;
    let hero_scale = layout_card_scale(theme, 0.0, 1.0);
    let hero_w_removed = (g.hero_h as f32) * hero_scale * settle.removed_width_factor;
    let focused_idx = focused_slot.rem_euclid(len_isize) as usize;
    let focused_style = MediaStyle::for_game(&games[focused_idx]);
    let hero_w_new = (g.hero_h as f32)
        * hero_scale
        * focused_style.shape.relative_scale()
        * focused_style.aspect_ratio;
    let rem = settle.remaining.clamp(0.0, 1.0);

    let start_offset = (0.5 * hero_w_removed + gap_px + 0.5 * widths[focus_off]
        - REMOVE_NEIGHBOR_NUDGE_PX)
        .max(0.0);
    centers[focus_off] = center_x + settle.direction * start_offset * rem;

    let anchor_half_w = 0.5 * (hero_w_new * (1.0 - rem) + hero_w_removed * rem);
    if settle.direction > 0.0 {
        for i in (focus_off + 1)..slot_count {
            centers[i] = centers[i - 1] + 0.5 * widths[i - 1] + gap_px + 0.5 * widths[i];
        }
        if focus_off > 0 {
            centers[focus_off - 1] = center_x
                - (anchor_half_w + gap_px + 0.5 * widths[focus_off - 1])
                + REMOVE_NEIGHBOR_NUDGE_PX * rem;
            for i in (0..(focus_off - 1)).rev() {
                centers[i] = centers[i + 1] - 0.5 * widths[i + 1] - gap_px - 0.5 * widths[i];
            }
        }
    } else {
        for i in (0..focus_off).rev() {
            centers[i] = centers[i + 1] - 0.5 * widths[i + 1] - gap_px - 0.5 * widths[i];
        }
        if focus_off + 1 < slot_count {
            centers[focus_off + 1] = center_x
                + (anchor_half_w + gap_px + 0.5 * widths[focus_off + 1])
                - REMOVE_NEIGHBOR_NUDGE_PX * rem;
            for i in (focus_off + 2)..slot_count {
                centers[i] = centers[i - 1] + 0.5 * widths[i - 1] + gap_px + 0.5 * widths[i];
            }
        }
    }

    centers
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

pub fn draw_shelf_bottom_rule(renderer: &SdlRenderer, m: &UiMetrics, theme: &Theme) {
    let g = m.layout(theme);
    if let Some((x, y, w, h)) = crate::theme::shelf_bottom_rule_rect(&g, theme) {
        renderer.fill_rect(SdlRect { x, y, w, h }, theme.rule_color);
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
            if p < 0.24 {
                ease_out_cubic(p / 0.24)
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
            if p < 0.68 {
                1.0
            } else {
                1.0 - ease_in_cubic(((p - 0.68) / 0.26).clamp(0.0, 1.0))
            }
        }
    }
}

pub fn console_rise_y_offset(g: &LayoutGeometry, shape: MediaShape, rise: f32) -> i32 {
    let console_h = console_height_for_shape(g, shape);
    let travel = console_h as f32 + 12.0;
    ((1.0 - rise) * travel).round() as i32
}

pub fn console_led_active(phase: InsertPhase, shape: MediaShape) -> bool {
    if shape.has_clamshell_lid() {
        match phase {
            InsertPhase::Idle => false,
            InsertPhase::Inserting { elapsed, total, .. } => {
                normalized_progress(elapsed, total) >= 0.90
            }
            InsertPhase::PreviewHold { .. } => true,
            InsertPhase::Ejecting { elapsed, total, .. } => {
                normalized_progress(elapsed, total) < 0.08
            }
        }
    } else {
        matches!(phase, InsertPhase::PreviewHold { .. })
            || matches!(
                phase,
                InsertPhase::Inserting { elapsed, total, .. }
                    if normalized_progress(elapsed, total) >= 0.72
            )
            || matches!(
                phase,
                InsertPhase::Ejecting { elapsed, total, .. }
                    if normalized_progress(elapsed, total) < 0.35
            )
    }
}

pub fn clamshell_lid_angle_deg(phase: InsertPhase) -> f32 {
    match phase {
        InsertPhase::Idle => 0.0,
        InsertPhase::Inserting {
            kind: LaunchAnimKind::Disc,
            elapsed,
            total,
            ..
        } => {
            let p = normalized_progress(elapsed, total);
            if p < 0.16 {
                0.0
            } else if p < 0.34 {
                CLAMSHELL_OPEN_ANGLE_DEG * ease_out_cubic(((p - 0.16) / 0.18).clamp(0.0, 1.0))
            } else if p < 0.72 {
                CLAMSHELL_OPEN_ANGLE_DEG
            } else if p >= 0.92 {
                0.0
            } else {
                let k = ease_in_cubic(((p - 0.72) / 0.20).clamp(0.0, 1.0));
                CLAMSHELL_OPEN_ANGLE_DEG * (1.0 - k)
            }
        }
        InsertPhase::PreviewHold {
            kind: LaunchAnimKind::Disc,
            ..
        } => 0.0,
        InsertPhase::Ejecting {
            kind: LaunchAnimKind::Disc,
            elapsed,
            total,
            ..
        } => {
            let p = normalized_progress(elapsed, total);
            if p < 0.16 {
                CLAMSHELL_OPEN_ANGLE_DEG * ease_out_cubic((p / 0.16).clamp(0.0, 1.0))
            } else if p < 0.50 {
                CLAMSHELL_OPEN_ANGLE_DEG
            } else if p >= 0.68 {
                0.0
            } else {
                let k = ease_in_cubic(((p - 0.50) / 0.18).clamp(0.0, 1.0));
                CLAMSHELL_OPEN_ANGLE_DEG * (1.0 - k)
            }
        }
        _ => 0.0,
    }
}

pub fn clamshell_disc_on_spindle(phase: InsertPhase) -> bool {
    match phase {
        InsertPhase::Inserting {
            kind: LaunchAnimKind::Disc,
            elapsed,
            total,
            ..
        } => normalized_progress(elapsed, total) >= 0.70,
        InsertPhase::PreviewHold {
            kind: LaunchAnimKind::Disc,
            ..
        } => true,
        InsertPhase::Ejecting {
            kind: LaunchAnimKind::Disc,
            elapsed,
            total,
            ..
        } => normalized_progress(elapsed, total) < 0.16,
        _ => false,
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
    let console_y = console_top_y_for_shape(&g, shape);
    let console_h = console_height_for_shape(&g, shape);
    let y_offset = console_rise_y_offset(&g, shape, rise);
    if let Some(tex) = cache.get_or_render_console_back(renderer, m.width, m.height, theme, shape) {
        renderer.copy(
            tex,
            None,
            Some(SdlRect {
                x: 0,
                y: console_y + y_offset,
                w: g.width,
                h: console_h,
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
    let console_y = console_top_y_for_shape(&g, shape);
    let console_h = console_height_for_shape(&g, shape);
    let y_offset = console_rise_y_offset(&g, shape, rise);
    if let Some(tex) =
        cache.get_or_render_console_front(renderer, m.width, m.height, theme, shape, led_active)
    {
        renderer.copy(
            tex,
            None,
            Some(SdlRect {
                x: 0,
                y: console_y + y_offset,
                w: g.width,
                h: console_h,
            }),
        );
    }
}

pub fn draw_clamshell_lid_back(
    renderer: &SdlRenderer,
    cache: &mut ArtCache,
    m: &UiMetrics,
    theme: &Theme,
    shape: MediaShape,
    rise: f32,
    lid_angle_deg: f32,
) {
    draw_clamshell_lid_layer(renderer, cache, m, theme, shape, rise, lid_angle_deg, true);
}

pub fn draw_clamshell_lid_front(
    renderer: &SdlRenderer,
    cache: &mut ArtCache,
    m: &UiMetrics,
    theme: &Theme,
    shape: MediaShape,
    rise: f32,
    lid_angle_deg: f32,
) {
    draw_clamshell_lid_layer(renderer, cache, m, theme, shape, rise, lid_angle_deg, false);
}

#[allow(clippy::too_many_arguments)]
fn draw_clamshell_lid_layer(
    renderer: &SdlRenderer,
    cache: &mut ArtCache,
    m: &UiMetrics,
    theme: &Theme,
    shape: MediaShape,
    rise: f32,
    lid_angle_deg: f32,
    draw_back_underside: bool,
) {
    if rise <= 0.005 || theme.console_front_path().is_some() {
        return;
    }
    let g = m.layout(theme);
    let Some(layout) = clamshell_layout(&g, theme, shape) else {
        return;
    };
    let y_offset = console_rise_y_offset(&g, shape, rise) as f32;
    let proj = project_clamshell_lid(&layout, lid_angle_deg, y_offset);
    if proj.is_underside != draw_back_underside {
        return;
    }
    if let Some(assets) =
        cache.get_or_render_clamshell_assets(renderer, m.width, m.height, theme, shape)
    {
        if !proj.is_underside && proj.rim_slab_h >= 0.5 {
            assets.lid_rim.set_alpha(255);
            assets.lid_rim.set_color_mod(255, 255, 255);
            renderer.copy_ex_f(
                &assets.lid_rim,
                SdlFRect {
                    x: proj.x,
                    y: proj.y,
                    w: proj.w,
                    h: proj.h + proj.rim_slab_h,
                },
                0.0,
                None,
            );
        }
        let tex = if proj.is_underside {
            &assets.lid_under
        } else {
            &assets.lid_top
        };
        tex.set_alpha(255);
        tex.set_color_mod(255, 255, 255);
        renderer.copy_ex_f(
            tex,
            SdlFRect {
                x: proj.x,
                y: proj.y,
                w: proj.w,
                h: proj.h,
            },
            0.0,
            None,
        );
    }
}

pub fn draw_clamshell_spindle_cap(
    renderer: &SdlRenderer,
    cache: &mut ArtCache,
    m: &UiMetrics,
    theme: &Theme,
    shape: MediaShape,
    rise: f32,
) {
    if rise <= 0.005 || theme.console_front_path().is_some() {
        return;
    }
    let g = m.layout(theme);
    let Some(layout) = clamshell_layout(&g, theme, shape) else {
        return;
    };
    let y_offset = console_rise_y_offset(&g, shape, rise);
    if let Some(assets) =
        cache.get_or_render_clamshell_assets(renderer, m.width, m.height, theme, shape)
    {
        assets.spindle_cap.set_alpha(255);
        assets.spindle_cap.set_color_mod(255, 255, 255);
        renderer.copy(
            &assets.spindle_cap,
            None,
            Some(SdlRect {
                x: (layout.well_cx - layout.spindle_w as f32 * 0.5).round() as i32,
                y: (layout.well_cy - layout.spindle_h as f32 * 0.5).round() as i32 + y_offset,
                w: layout.spindle_w,
                h: layout.spindle_h,
            }),
        );
    }
}

pub fn umd_door_close_progress(phase: InsertPhase) -> f32 {
    match phase {
        InsertPhase::Inserting {
            kind: LaunchAnimKind::Disc,
            elapsed,
            total,
            ..
        } => {
            let p = normalized_progress(elapsed, total);
            if p < 0.84 {
                0.0
            } else {
                ease_out_cubic(((p - 0.84) / 0.14).clamp(0.0, 1.0))
            }
        }
        InsertPhase::PreviewHold {
            kind: LaunchAnimKind::Disc,
            ..
        } => 1.0,
        InsertPhase::Ejecting {
            kind: LaunchAnimKind::Disc,
            elapsed,
            total,
            ..
        } => {
            let p = normalized_progress(elapsed, total);
            if p < 0.09 {
                1.0 - ease_out_cubic((p / 0.09).clamp(0.0, 1.0))
            } else {
                0.0
            }
        }
        _ => 0.0,
    }
}

pub fn draw_psp_umd_door(
    renderer: &SdlRenderer,
    cache: &mut ArtCache,
    m: &UiMetrics,
    theme: &Theme,
    rise: f32,
    close_progress: f32,
) {
    if rise <= 0.005 || close_progress <= 0.005 || theme.console_front_path().is_some() {
        return;
    }
    let g = m.layout(theme);
    let y_offset = ((1.0 - rise) * (g.console_h as f32 + 12.0)).round() as i32;
    let (x, y, w, h) = psp_umd_door_rect(&g, theme, close_progress);
    if let Some(tex) = cache.get_or_render_psp_umd_door(renderer, m.width, m.height, theme) {
        renderer.copy(
            tex,
            None,
            Some(SdlRect {
                x,
                y: y + y_offset,
                w,
                h,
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

    if status.audio_output != AudioOutput::None {
        let aspect = match status.audio_output {
            AudioOutput::None => 0.0,
            AudioOutput::WiredHeadphones => 1.20,
            AudioOutput::BluetoothHeadphones => 1.40,
        };
        let audio_w = ((icon_h as f32) * aspect).round() as i32;
        let gap = (icon_h as f32 * 0.55).round() as i32;
        if let Some(tex) = cache.get_or_render_audio_icon(
            renderer,
            audio_w,
            icon_h,
            status.audio_output,
            theme.text_muted,
        ) {
            renderer.copy(
                tex,
                None,
                Some(SdlRect {
                    x: g.pad_x + icon_w + gap,
                    y: icon_y,
                    w: audio_w,
                    h: icon_h,
                }),
            );
        }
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

const CART_PAD_RATIO: f32 = 4.0 / 220.0;
const CART_SLAB_THICKNESS_RATIO: f32 = 0.095;

struct FlipSlabProjection {
    face_dst_x: f32,
    face_dst_w: f32,
    draw_face: bool,
    face_shade: f32,
    edge_x: i32,
    edge_w: i32,
    footprint_w: f32,
    highlight_on_left: bool,
}

fn project_flip_slab(cx: f32, full_w: f32, full_h: f32, yaw_deg: f32) -> FlipSlabProjection {
    let rad = yaw_deg.to_radians();
    let face_cos = rad.cos().abs();
    let sin_a = rad.sin().abs();
    let pad = full_h * CART_PAD_RATIO;
    let shell_w = (full_w - 2.0 * pad).max(4.0);
    let thickness = (shell_w * CART_SLAB_THICKNESS_RATIO).clamp(8.0, 18.0);
    let half_face = 0.5 * shell_w * face_cos;
    let half_t = 0.5 * thickness * sin_a;
    let draw_face = face_cos >= 0.02;
    let tuck = if draw_face { 2.0 } else { 0.0 };

    let is_front = yaw_deg < 90.0;
    let face_cx = if is_front { cx + half_t } else { cx - half_t };
    let face_dst_w = full_w * face_cos;
    let face_dst_x = face_cx - face_dst_w * 0.5;

    let (edge_left, edge_right) = if is_front {
        (cx - half_face - half_t, cx - half_face + half_t + tuck)
    } else {
        (cx + half_face - half_t - tuck, cx + half_face + half_t)
    };
    let edge_x = edge_left.round() as i32;
    let edge_w = (edge_right.round() as i32 - edge_x).max(1);

    FlipSlabProjection {
        face_dst_x,
        face_dst_w,
        draw_face,
        face_shade: 1.0 - (1.0 - face_cos) * 0.30,
        edge_x,
        edge_w,
        footprint_w: shell_w * face_cos + thickness * sin_a,
        highlight_on_left: !is_front,
    }
}

fn draw_flip_slab_edge(
    renderer: &SdlRenderer,
    proj: &FlipSlabProjection,
    dst_y: f32,
    full_h: f32,
    alpha_u8: u8,
    theme: &Theme,
) {
    let pad = full_h * CART_PAD_RATIO;
    let edge_y = (dst_y + pad + 1.5).round() as i32;
    let edge_h = (full_h - 2.0 * pad - 3.0).max(2.0).round() as i32;

    if theme.layout == LayoutMode::EditorialInk {
        renderer.fill_rect(
            SdlRect {
                x: proj.edge_x,
                y: edge_y,
                w: proj.edge_w,
                h: edge_h,
            },
            theme.console_outline.with_alpha(alpha_u8),
        );
        if proj.edge_w >= 4 && edge_h >= 4 {
            renderer.fill_rect(
                SdlRect {
                    x: proj.edge_x + 1,
                    y: edge_y + 1,
                    w: proj.edge_w - 2,
                    h: edge_h - 2,
                },
                theme.console_body.with_alpha(alpha_u8),
            );
        }
        return;
    }

    renderer.fill_rect(
        SdlRect {
            x: proj.edge_x,
            y: edge_y,
            w: proj.edge_w,
            h: edge_h,
        },
        Color::rgba(18, 20, 24, alpha_u8),
    );
    if proj.edge_w >= 3 && edge_h >= 3 {
        renderer.fill_rect(
            SdlRect {
                x: proj.edge_x + 1,
                y: edge_y + 1,
                w: proj.edge_w - 2,
                h: edge_h - 2,
            },
            Color::rgba(46, 49, 56, alpha_u8),
        );
        let hx = if proj.highlight_on_left {
            proj.edge_x + 1
        } else {
            proj.edge_x + proj.edge_w - 2
        };
        renderer.fill_rect(
            SdlRect {
                x: hx,
                y: edge_y + 2,
                w: 1,
                h: (edge_h - 4).max(1),
            },
            Color::rgba(74, 78, 88, alpha_u8),
        );
    }
}

const REORDER_PRE_LIFT_PX: f32 = 6.0;
const REORDER_LIFT_PX: f32 = 26.0;
const REORDER_LIFT_SCALE_BOOST: f32 = 0.05;
const REORDER_BOB_AMP_PX: f32 = 2.5;
const REORDER_BOB_SPEED: f32 = 3.8;
const REORDER_NEIGHBOR_DIM_ALPHA: f32 = 0.68;
const REORDER_WELL_WIDTH_RATIO: f32 = 0.94;
const REORDER_WELL_MIN_SPAN_SCALE: f32 = 0.86;
const REORDER_WELL_HEIGHT_480P: f32 = 10.0;
const REORDER_WELL_RADIUS_480P: f32 = 3.0;
const REORDER_WELL_HATCH_STEP_480P: f32 = 5.0;
const REORDER_WELL_TICK_W_480P: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ReorderLandingWellLayout {
    cx: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    radius: i32,
    hatch_step: i32,
    tick_w: i32,
    shadow_w: i32,
    shadow_y: i32,
}

fn compute_reorder_landing_well(
    g: &LayoutGeometry,
    theme: &Theme,
    base_w: f32,
    lift_progress: f32,
) -> Option<ReorderLandingWellLayout> {
    let lp = lift_progress.clamp(0.0, 1.0);
    if lp <= 0.005 {
        return None;
    }

    let scale_unit = (g.height as f32 / 480.0).clamp(0.85, 2.0);
    let span_scale = REORDER_WELL_MIN_SPAN_SCALE + (1.0 - REORDER_WELL_MIN_SPAN_SCALE) * lp;
    let w = (base_w * REORDER_WELL_WIDTH_RATIO * span_scale)
        .round()
        .max(24.0) as i32;
    let h = (REORDER_WELL_HEIGHT_480P * scale_unit).round().max(8.0) as i32;
    let slot_y = focused_resting_bottom(theme, g).round() as i32 + 2;
    let cx = g.width / 2;
    let x = cx - w / 2;
    let y = slot_y - h / 2 + 1;

    Some(ReorderLandingWellLayout {
        cx,
        x,
        y,
        w,
        h,
        radius: (REORDER_WELL_RADIUS_480P * scale_unit).round().max(2.0) as i32,
        hatch_step: (REORDER_WELL_HATCH_STEP_480P * scale_unit).round().max(4.0) as i32,
        tick_w: (REORDER_WELL_TICK_W_480P * scale_unit).round().max(5.0) as i32,
        shadow_w: (base_w * (0.90 + 0.08 * lp)).round() as i32,
        shadow_y: slot_y + 2,
    })
}

fn draw_reorder_landing_well(
    renderer: &SdlRenderer,
    g: &LayoutGeometry,
    theme: &Theme,
    style: &MediaStyle,
    base_w: f32,
    lift_progress: f32,
) {
    let lp = lift_progress.clamp(0.0, 1.0);
    let Some(well) = compute_reorder_landing_well(g, theme, base_w, lp) else {
        return;
    };

    if theme.layout == LayoutMode::EditorialInk {
        let hatch_col = theme.console_outline.with_alpha((75.0 * lp).round() as u8);
        let ix0 = well.x + 2;
        let iy0 = well.y + 2;
        let ix1 = well.x + well.w - 3;
        let iy1 = well.y + well.h - 3;
        if ix0 < ix1 && iy0 < iy1 {
            let mut k = ix0 + iy0;
            let k_max = ix1 + iy1;
            while k <= k_max {
                let xs = ix0.max(k - iy1);
                let xe = ix1.min(k - iy0);
                if xs < xe {
                    renderer.draw_line(xs, k - xs, xe, k - xe, hatch_col);
                }
                k += well.hatch_step;
            }
        }

        let border_col = theme.console_outline.with_alpha((190.0 * lp).round() as u8);
        let stroke = 2;
        renderer.fill_rect(
            SdlRect {
                x: well.x,
                y: well.y,
                w: well.w,
                h: stroke,
            },
            border_col,
        );
        renderer.fill_rect(
            SdlRect {
                x: well.x,
                y: well.y + well.h - stroke,
                w: well.w,
                h: stroke,
            },
            border_col,
        );
        renderer.fill_rect(
            SdlRect {
                x: well.x,
                y: well.y,
                w: stroke,
                h: well.h,
            },
            border_col,
        );
        renderer.fill_rect(
            SdlRect {
                x: well.x + well.w - stroke,
                y: well.y,
                w: stroke,
                h: well.h,
            },
            border_col,
        );

        let tick_col = theme
            .resolved_accent(style.accent_color)
            .with_alpha((235.0 * lp).round() as u8);
        let tick_w = well.tick_w.min(well.w / 2);
        renderer.fill_rect(
            SdlRect {
                x: well.x,
                y: well.y,
                w: tick_w,
                h: stroke,
            },
            tick_col,
        );
        renderer.fill_rect(
            SdlRect {
                x: well.x + well.w - tick_w,
                y: well.y,
                w: tick_w,
                h: stroke,
            },
            tick_col,
        );
        return;
    }

    let hover_shadow_alpha = (0.45 - 0.15 * lp) * theme.shadow_strength * lp;
    draw_contact_shadow(
        renderer,
        well.cx,
        well.shadow_y,
        well.shadow_w,
        hover_shadow_alpha,
    );

    let (well_bg, top_lip, bot_rim) = if theme.is_light {
        (
            Color::rgba(40, 42, 46, (44.0 * lp).round() as u8),
            Color::rgba(28, 30, 34, (92.0 * lp).round() as u8),
            Color::rgba(255, 255, 255, (195.0 * lp).round() as u8),
        )
    } else {
        (
            Color::rgba(8, 11, 10, (175.0 * lp).round() as u8),
            Color::rgba(4, 5, 5, (220.0 * lp).round() as u8),
            theme
                .console_outline
                .lerp(theme.text_muted, 0.35)
                .with_alpha((105.0 * lp).round() as u8),
        )
    };

    fill_rounded_pill_sdl(
        renderer,
        well.x,
        well.y,
        well.w,
        well.h,
        well.radius,
        well_bg,
    );

    let inner_w = (well.w - well.radius * 2).max(0);
    if inner_w > 0 {
        renderer.fill_rect(
            SdlRect {
                x: well.x + well.radius,
                y: well.y + 1,
                w: inner_w,
                h: 2,
            },
            top_lip,
        );
        renderer.fill_rect(
            SdlRect {
                x: well.x + well.radius,
                y: well.y + well.h,
                w: inner_w,
                h: 1,
            },
            bot_rim,
        );
    }
}

const REMOVE_MIN_SCALE: f32 = 0.44;
const REMOVE_UPWARD_DRIFT_PX: f32 = 10.0;
const REMOVE_CARD_FADE_RATE: f32 = 1.08;
const REMOVE_SHADOW_FADE_RATE: f32 = 1.15;
const REMOVE_CAPTION_FADE_RATE: f32 = 1.35;
const REMOVE_NEIGHBOR_NUDGE_PX: f32 = 18.0;
const REMOVE_VISUAL_EPSILON: f32 = 0.005;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RemoveCardTransform {
    pub scale: f32,
    pub y_offset: f32,
    pub alpha: f32,
    pub shadow_alpha: f32,
    pub caption_alpha: f32,
    pub neighbor_nudge_px: f32,
}

pub fn compute_remove_card_transform(progress: f32) -> RemoveCardTransform {
    let p = progress.clamp(0.0, 1.0);
    RemoveCardTransform {
        scale: 1.0 - (1.0 - REMOVE_MIN_SCALE) * p,
        y_offset: -REMOVE_UPWARD_DRIFT_PX * p,
        alpha: (1.0 - REMOVE_CARD_FADE_RATE * p).clamp(0.0, 1.0),
        shadow_alpha: (1.0 - REMOVE_SHADOW_FADE_RATE * p).clamp(0.0, 1.0),
        caption_alpha: (1.0 - REMOVE_CAPTION_FADE_RATE * p).clamp(0.0, 1.0),
        neighbor_nudge_px: REMOVE_NEIGHBOR_NUDGE_PX * p * p,
    }
}

fn scale_color_alpha(col: Color, factor: f32) -> Color {
    let a = ((col.a as f32) * factor.clamp(0.0, 1.0)).round() as u8;
    col.with_alpha(a)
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
    neighbor_reveal: f32,
    now_ms: u32,
    theme: &Theme,
    reorder: &ShelfReorderView,
    remove_progress: f32,
    remove_settle: RemoveSettleView,
) {
    if games.is_empty() {
        return;
    }

    let g = m.layout(theme);
    let poses = compute_carousel_poses_with_settle(
        &g,
        games,
        focused_idx,
        scroll_pos,
        scroll_vel,
        theme,
        remove_settle,
    );
    let focused_pose = poses.iter().find(|p| p.is_focused).copied();
    let focused_style = games.get(focused_idx).map(MediaStyle::for_game);
    let focused_shape = focused_style.as_ref().map(|s| s.shape);
    let flips_on_insert = focused_shape.is_some_and(MediaShape::flips_on_insert);
    let flips_to_back = focused_shape.is_some_and(MediaShape::flips_to_back_on_insert);
    let is_lifting = matches!(insert_phase, InsertPhase::Idle) && reorder.lift_progress > 0.005;
    let apply_remove = matches!(insert_phase, InsertPhase::Idle)
        && !is_lifting
        && remove_progress > REMOVE_VISUAL_EPSILON;
    let remove_xform =
        compute_remove_card_transform(if apply_remove { remove_progress } else { 0.0 });
    let center_x = g.width as f32 * 0.5;
    let gap_px = theme_card_gap_px(theme, &g);
    let focused_hero_w = focused_style.as_ref().map_or(g.hero_h as f32, |style| {
        let scale = layout_card_scale(theme, 0.0, 1.0);
        g.hero_h as f32 * scale * style.shape.relative_scale() * style.aspect_ratio
    });
    let rise = console_rise_progress(insert_phase);
    let lift_offset = if flips_on_insert || flips_to_back {
        26.0
    } else {
        22.0
    };
    let cart_drop_target = focused_pose.map_or(g.height as f32 * 0.42, |fp| {
        let shape = focused_shape.unwrap_or(MediaShape::GenericCart);
        let seated_bottom = seated_cart_bottom_y(&g, shape, fp.draw_h);
        (seated_bottom - fp.bottom_y + lift_offset).max(60.0)
    });

    let (
        neighbor_alpha,
        focus_lift_extra,
        focus_drop_y,
        focus_angle_extra,
        focus_yaw_deg,
        disc_pose,
    ) = match insert_phase {
        InsertPhase::Idle => (1.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, None),
        InsertPhase::Inserting {
            kind: LaunchAnimKind::Cartridge,
            elapsed,
            total,
            ..
        } => {
            let p = normalized_progress(elapsed, total);
            let n_alpha = (1.0 - p * 3.2).clamp(0.0, 1.0);
            if flips_on_insert || flips_to_back {
                if p < 0.44 {
                    let t = p / 0.44;
                    let lift_k = ease_out_cubic(t);
                    let flip_k = ease_in_out_cubic(t);
                    let rot = if flips_on_insert { 180.0 * flip_k } else { 0.0 };
                    let yaw = if flips_to_back { 180.0 * flip_k } else { 0.0 };
                    (n_alpha, -26.0 * lift_k, 0.0, rot, yaw, None)
                } else {
                    let k = ease_in_cubic(((p - 0.44) / 0.40).clamp(0.0, 1.0));
                    let rot = if flips_on_insert { 180.0 } else { 0.0 };
                    let yaw = if flips_to_back { 180.0 } else { 0.0 };
                    (n_alpha, -26.0, k * cart_drop_target, rot, yaw, None)
                }
            } else if p < 0.34 {
                let k = ease_out_cubic(p / 0.34);
                (n_alpha, -22.0 * k, 0.0, 0.0, 0.0, None)
            } else {
                let k = ease_in_cubic(((p - 0.34) / 0.46).clamp(0.0, 1.0));
                (n_alpha, -22.0, k * cart_drop_target, 0.0, 0.0, None)
            }
        }
        InsertPhase::PreviewHold {
            kind: LaunchAnimKind::Cartridge,
            ..
        } => {
            let angle = if flips_on_insert { 180.0 } else { 0.0 };
            let yaw = if flips_to_back { 180.0 } else { 0.0 };
            let lift = if flips_on_insert || flips_to_back {
                -26.0
            } else {
                -22.0
            };
            (0.0, lift, cart_drop_target, angle, yaw, None)
        }
        InsertPhase::Ejecting {
            kind: LaunchAnimKind::Cartridge,
            elapsed,
            total,
            ..
        } => {
            let p = normalized_progress(elapsed, total);
            let eject_start_drop = (cart_drop_target - lift_offset).max(0.0);
            if flips_on_insert || flips_to_back {
                if p < 0.56 {
                    let k = ease_out_cubic(p / 0.56);
                    let rot = if flips_on_insert { 180.0 } else { 0.0 };
                    let yaw = if flips_to_back { 180.0 } else { 0.0 };
                    (0.0, 0.0, (1.0 - k) * eject_start_drop, rot, yaw, None)
                } else {
                    let t = ((p - 0.56) / 0.44).clamp(0.0, 1.0);
                    let unflip = 180.0 * (1.0 - ease_in_out_cubic(t));
                    let rot = if flips_on_insert { unflip } else { 0.0 };
                    let yaw = if flips_to_back { unflip } else { 0.0 };
                    (t, 0.0, 0.0, rot, yaw, None)
                }
            } else if p < 0.65 {
                let k = ease_out_cubic(p / 0.65);
                (0.0, 0.0, (1.0 - k) * eject_start_drop, 0.0, 0.0, None)
            } else {
                let n_alpha = ((p - 0.65) / 0.35).clamp(0.0, 1.0);
                (n_alpha, 0.0, 0.0, 0.0, 0.0, None)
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
            let pose = focused_clamshell_disc_pose(
                &g,
                theme,
                games,
                focused_idx,
                focused_pose,
                insert_phase,
            )
            .unwrap_or_else(|| {
                let drop_dist =
                    compute_focused_disc_drop_dist(&g, games, focused_idx, focused_pose);
                compute_disc_anim_pose(insert_phase, drop_dist).expect("disc phase produces pose")
            });
            (pose.neighbor_alpha, 0.0, 0.0, 0.0, 0.0, Some(pose))
        }
    };

    if is_lifting {
        if let Some(style) = focused_style.as_ref() {
            draw_reorder_landing_well(
                renderer,
                &g,
                theme,
                style,
                focused_hero_w,
                reorder.lift_progress,
            );
        }
    }

    for pose in poses {
        let game = &games[pose.idx];
        let is_focused = pose.is_focused;

        if is_lifting && is_focused {
            continue;
        }

        if is_focused {
            if let Some(dpose) = &disc_pose {
                draw_focused_disc_case(renderer, text, cache, &g, game, &pose, dpose, theme);
                continue;
            }
        }

        let mut alpha_f = if is_focused {
            pose.alpha
        } else {
            pose.alpha * neighbor_alpha
        };
        if is_lifting {
            let duplicate_fade = if !is_focused && pose.idx == focused_idx {
                (1.0 - reorder.lift_progress).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let dim_factor = 1.0 - (1.0 - REORDER_NEIGHBOR_DIM_ALPHA) * reorder.lift_progress;
            alpha_f *= duplicate_fade * dim_factor;
        }
        if apply_remove && is_focused {
            alpha_f *= remove_xform.alpha;
        }
        if alpha_f <= 0.02 {
            continue;
        }

        let priority = pose.abs_dist < 1.5;
        let show_back = is_focused && focus_yaw_deg >= 90.0;
        let active_variant = if show_back {
            focused_cart_back_variant(theme)
        } else {
            pose.variant
        };
        let Some((tex, card_fade)) =
            cache.get_or_render_with_fade(text, game, theme, active_variant, priority, now_ms)
        else {
            continue;
        };

        let reveal = if is_focused {
            card_fade
        } else if neighbor_reveal < 1.0 {
            ease_out_cubic(neighbor_reveal)
        } else {
            card_fade
        };
        let alpha_f = alpha_f * reveal;
        if alpha_f <= 0.02 {
            continue;
        }

        let pre_lift = if !is_lifting
            && is_focused
            && matches!(insert_phase, InsertPhase::Idle)
            && reorder.pre_lift_progress > 0.001
        {
            -REORDER_PRE_LIFT_PX * reorder.pre_lift_progress
        } else {
            0.0
        };
        let displaced_shift_x = if is_lifting && reorder.displaced_slot == Some(pose.slot) {
            let shift_step_px = 0.5 * focused_hero_w + gap_px + 0.5 * pose.draw_w;
            reorder.displaced_slot_offset * shift_step_px
        } else {
            0.0
        };

        let remove_neighbor_shift_x = if apply_remove && !is_focused {
            let to_center = center_x - pose.cx;
            let nudge = remove_xform.neighbor_nudge_px.min(to_center.abs());
            if to_center.abs() < 0.01 {
                0.0
            } else {
                to_center.signum() * nudge
            }
        } else {
            0.0
        };

        let draw_cx = pose.cx + displaced_shift_x + remove_neighbor_shift_x;
        let lift_y = if is_focused {
            focus_lift_extra + pre_lift
        } else {
            0.0
        };
        let drop_y = if is_focused { focus_drop_y } else { 0.0 };
        let (effective_w, effective_h) = if apply_remove && is_focused {
            (
                pose.draw_w * remove_xform.scale,
                pose.draw_h * remove_xform.scale,
            )
        } else {
            (pose.draw_w, pose.draw_h)
        };
        let dst_y = if apply_remove && is_focused {
            pose.bottom_y - pose.draw_h * 0.5 - effective_h * 0.5
                + remove_xform.y_offset
                + lift_y
                + drop_y
        } else {
            pose.bottom_y - pose.draw_h + lift_y + drop_y
        };
        let is_turning_midflip = is_focused && focus_yaw_deg > 0.5 && focus_yaw_deg < 179.5;
        let slab = is_turning_midflip
            .then(|| project_flip_slab(draw_cx, effective_w, effective_h, focus_yaw_deg));
        let dst_x = slab
            .as_ref()
            .map_or(draw_cx - effective_w * 0.5, |p| p.face_dst_x);
        let draw_w = slab.as_ref().map_or(effective_w, |p| p.face_dst_w);
        let shadow_w = slab.as_ref().map_or(effective_w, |p| p.footprint_w) * 0.84;
        let remove_shadow_scale = if apply_remove && is_focused {
            remove_xform.shadow_alpha
        } else {
            1.0
        };

        if drop_y <= 6.0
            && pose.shadow_alpha * remove_shadow_scale > 0.01
            && (theme.layout != LayoutMode::CardFan || is_focused)
        {
            draw_contact_shadow(
                renderer,
                draw_cx as i32,
                pose.bottom_y as i32 + 1,
                shadow_w as i32,
                pose.shadow_alpha
                    * reveal
                    * remove_shadow_scale
                    * if is_lifting { 0.8 } else { 1.0 },
            );
        }

        let slot_clip = is_focused && drop_y > 4.0 && rise > 0.5;
        if slot_clip {
            let clip_h = cart_slot_clip_y(&g, MediaStyle::for_game(game).shape);
            renderer.set_clip_rect(Some(SdlRect {
                x: 0,
                y: 0,
                w: g.width,
                h: clip_h,
            }));
        }

        let alpha_u8 = (alpha_f * 255.0).round() as u8;
        if let Some(proj) = &slab {
            draw_flip_slab_edge(renderer, proj, dst_y, effective_h, alpha_u8, theme);
        }

        if slab.as_ref().is_none_or(|p| p.draw_face) {
            tex.set_alpha(alpha_u8);
            let flip_shade = slab.as_ref().map_or(1.0, |p| p.face_shade);
            let tint = (pose.tint * flip_shade * 255.0).round().clamp(0.0, 255.0) as u8;
            tex.set_color_mod(tint, tint, tint);
            let dst = SdlFRect {
                x: dst_x,
                y: dst_y,
                w: draw_w,
                h: effective_h,
            };
            let center = SdlFPoint {
                x: draw_w * 0.5,
                y: effective_h * 0.5,
            };
            let render_angle = pose.angle_deg + if is_focused { focus_angle_extra } else { 0.0 };
            renderer.copy_ex_f(tex, dst, render_angle as f64, Some(center));
        }

        if slot_clip {
            renderer.set_clip_rect(None);
        }
    }

    if is_lifting {
        if let Some(game) = games.get(focused_idx) {
            draw_lifted_reorder_card(
                renderer,
                text,
                cache,
                &g,
                game,
                focused_pose.as_ref(),
                reorder,
                now_ms,
                theme,
            );
        }
    }

    if theme.layout == LayoutMode::SingleHero
        && games.len() > 1
        && !insert_phase.is_busy()
        && !is_lifting
    {
        draw_single_hero_chevrons_sdl(renderer, &g, games.len(), theme);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_lifted_reorder_card(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    cache: &mut ArtCache,
    g: &LayoutGeometry,
    game: &GameEntry,
    focused_pose: Option<&CarouselCardPose>,
    reorder: &ShelfReorderView,
    now_ms: u32,
    theme: &Theme,
) {
    let style = MediaStyle::for_game(game);
    let lp = reorder.lift_progress.clamp(0.0, 1.0);
    let scale = layout_card_scale(theme, 0.0, 1.0) * (1.0 + REORDER_LIFT_SCALE_BOOST * lp);
    let draw_h = (g.hero_h as f32) * scale * style.shape.relative_scale();
    let draw_w = draw_h * style.aspect_ratio;

    let center_x = g.width as f32 * 0.5;
    let cx = match focused_pose {
        Some(fp) => fp.cx + (center_x - fp.cx) * lp,
        None => center_x,
    };
    let base_bottom = focused_resting_bottom(theme, g);
    let max_lift = (base_bottom - draw_h - (g.header_h as f32 + 4.0)).clamp(12.0, REORDER_LIFT_PX);
    let bob = (reorder.clock_secs * REORDER_BOB_SPEED).sin() * REORDER_BOB_AMP_PX * lp;
    let dst_y = base_bottom - draw_h - max_lift * lp + bob;
    let dst_x = cx - draw_w * 0.5;

    let variant = if theme.layout == LayoutMode::EditorialInk {
        MediaRenderVariant::InkColor
    } else {
        MediaRenderVariant::Standard
    };
    let Some((tex, card_fade)) =
        cache.get_or_render_with_fade(text, game, theme, variant, true, now_ms)
    else {
        return;
    };

    let chev_cy = (dst_y + draw_h * 0.5).round() as i32;
    let chev_offset = (draw_w * 0.5 + 18.0).round() as i32;
    let accent = theme.resolved_accent(style.accent_color);
    let active_a = (225.0 * lp).round() as u8;
    let edge_a = (46.0 * lp).round() as u8;
    let left_col = if reorder.can_move_left {
        accent.with_alpha(active_a)
    } else {
        theme.text_muted.with_alpha(edge_a)
    };
    let right_col = if reorder.can_move_right {
        accent.with_alpha(active_a)
    } else {
        theme.text_muted.with_alpha(edge_a)
    };
    let chev_size = 8;
    let lx = cx.round() as i32 - chev_offset;
    renderer.draw_line(lx, chev_cy - chev_size, lx - chev_size, chev_cy, left_col);
    renderer.draw_line(lx - chev_size, chev_cy, lx, chev_cy + chev_size, left_col);

    let rx = cx.round() as i32 + chev_offset;
    renderer.draw_line(rx, chev_cy - chev_size, rx + chev_size, chev_cy, right_col);
    renderer.draw_line(rx + chev_size, chev_cy, rx, chev_cy + chev_size, right_col);

    let alpha_u8 = (card_fade * 255.0).round().clamp(0.0, 255.0) as u8;
    tex.set_alpha(alpha_u8);
    tex.set_color_mod(255, 255, 255);
    renderer.copy_ex_f(
        tex,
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

fn focused_clamshell_disc_pose(
    g: &LayoutGeometry,
    theme: &Theme,
    games: &[GameEntry],
    focused_idx: usize,
    focused_pose: Option<CarouselCardPose>,
    insert_phase: InsertPhase,
) -> Option<DiscAnimPose> {
    let game = games.get(focused_idx)?;
    let style = MediaStyle::for_game(game);
    if !style.shape.has_clamshell_lid() || theme.console_front_path().is_some() {
        return None;
    }
    let clam = clamshell_layout(g, theme, style.shape)?;
    let layout = disc_well_layout(&style);
    let (dst_y, draw_h) = match focused_pose {
        Some(fp) => (fp.bottom_y - fp.draw_h, fp.draw_h),
        None => (g.hero_resting_bottom - g.hero_h as f32, g.hero_h as f32),
    };
    let pop_size = draw_h * layout.disc_size_norm * 1.08;
    let base_disc_cy = dst_y - 18.0 + draw_h * layout.cy_norm - 10.0;
    compute_clamshell_disc_anim_pose(insert_phase, &clam, base_disc_cy, pop_size)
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
    disc_squash: f32,
    disc_x_lerp: f32,
    disc_target_size: Option<f32>,
    disc_on_spindle: bool,
    clip_to_slot: bool,
}

fn compute_clamshell_disc_anim_pose(
    insert_phase: InsertPhase,
    layout: &ClamshellLayout,
    base_disc_cy: f32,
    _pop_size: f32,
) -> Option<DiscAnimPose> {
    let drop_dist = layout.well_cy - base_disc_cy;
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
            let open_k = ease_out_cubic((p / 0.28).clamp(0.0, 1.0));
            let case_alpha = if p < 0.30 {
                1.0
            } else if p < 0.44 {
                1.0 - ease_out_cubic((p - 0.30) / 0.14)
            } else {
                0.0
            };

            let pop_k = if p < 0.28 {
                0.0
            } else {
                ease_out_cubic(((p - 0.28) / 0.14).clamp(0.0, 1.0))
            };
            let drop_k = if p < 0.42 {
                0.0
            } else {
                ease_in_out_cubic(((p - 0.42) / 0.28).clamp(0.0, 1.0))
            };

            Some(DiscAnimPose {
                neighbor_alpha,
                case_lift_extra: -18.0 * open_k,
                case_alpha,
                cover_angle_deg: 118.0 * open_k,
                disc_scale: 1.0 + 0.08 * pop_k,
                disc_lift_y: -10.0 * pop_k,
                disc_drop_y: drop_k * drop_dist,
                disc_rot_deg: 0.0,
                disc_flip_deg: 0.0,
                disc_squash: 1.0 + (layout.flat_sy - 1.0) * drop_k,
                disc_x_lerp: drop_k,
                disc_target_size: Some(layout.seated_disc_size),
                disc_on_spindle: p >= 0.70,
                clip_to_slot: false,
            })
        }
        InsertPhase::Ejecting {
            kind: LaunchAnimKind::Disc,
            elapsed,
            total,
            ..
        } => {
            let p = normalized_progress(elapsed, total);
            let neighbor_alpha = if p < 0.78 {
                0.0
            } else {
                ((p - 0.78) / 0.22).clamp(0.0, 1.0)
            };
            let lift_k = if p < 0.16 {
                0.0
            } else if p >= 0.44 {
                1.0
            } else {
                ease_in_out_cubic(((p - 0.16) / 0.28).clamp(0.0, 1.0))
            };
            let settle_k = if p < 0.44 {
                0.0
            } else if p >= 0.58 {
                1.0
            } else {
                ease_out_cubic(((p - 0.44) / 0.14).clamp(0.0, 1.0))
            };
            let case_alpha = if p < 0.34 {
                0.0
            } else if p < 0.48 {
                ease_out_cubic((p - 0.34) / 0.14)
            } else {
                1.0
            };
            let (case_lift_extra, cover_angle_deg) = if p < 0.62 {
                (-18.0, 118.0)
            } else if p < 0.84 {
                let ck = ease_in_out_cubic(((p - 0.62) / 0.22).clamp(0.0, 1.0));
                (-18.0 * (1.0 - ck), 118.0 * (1.0 - ck))
            } else {
                (0.0, 0.0)
            };

            Some(DiscAnimPose {
                neighbor_alpha,
                case_lift_extra,
                case_alpha,
                cover_angle_deg,
                disc_scale: 1.08 - 0.08 * settle_k,
                disc_lift_y: -10.0 * (1.0 - settle_k),
                disc_drop_y: (1.0 - lift_k) * drop_dist,
                disc_rot_deg: 0.0,
                disc_flip_deg: 0.0,
                disc_squash: layout.flat_sy + (1.0 - layout.flat_sy) * lift_k,
                disc_x_lerp: 1.0 - lift_k,
                disc_target_size: Some(layout.seated_disc_size),
                disc_on_spindle: p < 0.16,
                clip_to_slot: false,
            })
        }
        _ => None,
    }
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
                disc_squash: 1.0,
                disc_x_lerp: 0.0,
                disc_target_size: None,
                disc_on_spindle: false,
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
                    disc_squash: 1.0,
                    disc_x_lerp: 0.0,
                    disc_target_size: None,
                    disc_on_spindle: false,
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
                    disc_squash: 1.0,
                    disc_x_lerp: 0.0,
                    disc_target_size: None,
                    disc_on_spindle: false,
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
                    disc_squash: 1.0,
                    disc_x_lerp: 0.0,
                    disc_target_size: None,
                    disc_on_spindle: false,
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
                    disc_squash: 1.0,
                    disc_x_lerp: 0.0,
                    disc_target_size: None,
                    disc_on_spindle: false,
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
    let base_disc_cx = dst_x + draw_w * layout.cx_norm;
    let base_disc_cy = dst_y + draw_h * layout.cy_norm + pose.disc_lift_y;
    let base_disc_size = draw_h * layout.disc_size_norm * pose.disc_scale;
    let clamshell = clamshell_layout(g, theme, style.shape);
    let disc_cx = clamshell.as_ref().map_or(base_disc_cx, |c| {
        base_disc_cx + (c.well_cx - base_disc_cx) * pose.disc_x_lerp
    });
    let disc_cy = if pose.disc_on_spindle {
        clamshell
            .as_ref()
            .map_or(base_disc_cy + pose.disc_drop_y, |c| c.well_cy)
    } else {
        base_disc_cy + pose.disc_drop_y
    };
    let disc_w = pose.disc_target_size.map_or(base_disc_size, |target| {
        base_disc_size + (target - base_disc_size) * pose.disc_x_lerp
    });
    let disc_h = (disc_w * pose.disc_squash).max(2.0);
    let case_alpha_u8 = (pose.case_alpha * 255.0).round() as u8;

    let disc_assets = if pose.cover_angle_deg > 0.01 {
        cache.get_or_render_disc_assets(renderer, text, game, theme)
    } else {
        None
    };
    if let Some((tray_tex, disc_tex)) = disc_assets {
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
            disc_w,
            disc_h,
            if style.shape.spins_on_insert() {
                pose.disc_rot_deg
            } else if style.shape.flips_on_insert() {
                pose.disc_flip_deg
            } else {
                0.0
            },
            pose.disc_drop_y < 6.0 && pose.disc_lift_y < -2.0 && pose.disc_squash > 0.98,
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

#[allow(clippy::too_many_arguments)]
fn draw_disc_sprite(
    renderer: &SdlRenderer,
    disc_tex: &SdlTexture,
    cx: f32,
    cy: f32,
    draw_w: f32,
    draw_h: f32,
    rot_deg: f32,
    draw_pop_shadow: bool,
) {
    if draw_pop_shadow {
        let shadow_w = (draw_w * 0.78).round() as i32;
        renderer.fill_rect(
            SdlRect {
                x: cx as i32 - shadow_w / 2,
                y: (cy + draw_h * 0.45) as i32,
                w: shadow_w,
                h: 10,
            },
            Color::rgba(0, 0, 0, 56),
        );
    }

    disc_tex.set_alpha(255);
    disc_tex.set_color_mod(255, 255, 255);
    let dst = SdlFRect {
        x: cx - draw_w * 0.5,
        y: cy - draw_h * 0.5,
        w: draw_w,
        h: draw_h,
    };
    let center = SdlFPoint {
        x: draw_w * 0.5,
        y: draw_h * 0.5,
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
    remove_progress: f32,
    settle_caption_alpha: f32,
) {
    if insert_phase.is_busy() {
        return;
    }

    let caption_alpha = compute_remove_card_transform(remove_progress).caption_alpha
        * settle_caption_alpha.clamp(0.0, 1.0);
    let draw_title_and_pill = caption_alpha > 0.01;
    let g = m.layout(theme);
    let tag_size = (g.sub_size * 0.80).clamp(14.0, 20.0);
    let tag_text = game.system_tag.as_str();
    let tag_tw = text.measure_width(tag_text, tag_size);
    let pill_w = tag_tw + 16;
    let pill_h = (text.line_height(tag_size) + 6).max(20);
    let pill_y = g.caption_y + (text.line_height(g.title_size) - pill_h) / 2;

    match theme.layout {
        LayoutMode::SingleHero | LayoutMode::CardFan => {
            if draw_title_and_pill {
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
                    scale_color_alpha(theme.text_primary, caption_alpha),
                );

                let pill_x = start_x + title_w + 12;
                fill_rounded_pill_sdl(
                    renderer,
                    pill_x,
                    pill_y,
                    pill_w,
                    pill_h,
                    6,
                    scale_color_alpha(theme.pill_bg, caption_alpha),
                );
                text.draw_ui_centered(
                    renderer,
                    tag_text,
                    pill_x + pill_w / 2,
                    pill_y + (pill_h - text.line_height(tag_size)) / 2,
                    tag_size,
                    scale_color_alpha(theme.pill_text, caption_alpha),
                );
            }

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
            if draw_title_and_pill {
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
                    scale_color_alpha(theme.text_primary, caption_alpha),
                );

                let pill_x = g.pad_x + title_w + 12;
                renderer.fill_rect(
                    SdlRect {
                        x: pill_x,
                        y: pill_y,
                        w: pill_w,
                        h: pill_h,
                    },
                    scale_color_alpha(theme.pill_bg, caption_alpha),
                );
                renderer.draw_rect(
                    SdlRect {
                        x: pill_x,
                        y: pill_y,
                        w: pill_w,
                        h: pill_h,
                    },
                    scale_color_alpha(theme.rule_color, caption_alpha),
                );
                text.draw_ui_centered(
                    renderer,
                    tag_text,
                    pill_x + pill_w / 2,
                    pill_y + (pill_h - text.line_height(tag_size)) / 2,
                    tag_size,
                    scale_color_alpha(theme.pill_text, caption_alpha),
                );
            }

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
            if draw_title_and_pill {
                let max_title_w = g.width - g.pad_x * 2 - cw - pill_w - 28;
                let title = text.truncate_to_width(&game.title, g.title_size, max_title_w);
                let title_w = text.measure_width(&title, g.title_size);

                text.draw_ui(
                    renderer,
                    &title,
                    g.pad_x,
                    g.caption_y,
                    g.title_size,
                    scale_color_alpha(theme.text_primary, caption_alpha),
                );

                let pill_x = g.pad_x + title_w + 12;
                fill_rounded_pill_sdl(
                    renderer,
                    pill_x,
                    pill_y,
                    pill_w,
                    pill_h,
                    6,
                    scale_color_alpha(theme.pill_bg, caption_alpha),
                );
                text.draw_ui_centered(
                    renderer,
                    tag_text,
                    pill_x + pill_w / 2,
                    pill_y + (pill_h - text.line_height(tag_size)) / 2,
                    tag_size,
                    scale_color_alpha(theme.pill_text, caption_alpha),
                );
            }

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

/// Draws Label Printer control hints centered on the lower front printer apron.
pub fn draw_printer_footer_hints(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    m: &UiMetrics,
    hints: &str,
    theme: &Theme,
) {
    if hints.is_empty() {
        return;
    }
    let y = m.height - text.line_height(m.hint_size) - 10;
    let clipped = text.truncate_to_width(hints, m.hint_size, m.width - m.pad_x * 4);
    let col = if theme.layout == LayoutMode::EditorialInk {
        theme.console_outline
    } else {
        Color::rgb(52, 56, 64)
    };
    text.draw_ui_centered(renderer, &clipped, m.width / 2, y, m.hint_size, col);
}

const TOAST_BOTTOM_MARGIN_PX: i32 = 14;
const TOAST_SLIDE_TRAVEL_PX: f32 = 10.0;
const TOAST_PAD_X_PX: i32 = 18;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ToastLayout {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    text_y: i32,
}

fn compute_toast_layout(m: &UiMetrics, text_w: i32, line_h: i32, slide: f32) -> ToastLayout {
    let max_w = (m.width - m.pad_x * 2).max(120);
    let w = (text_w + TOAST_PAD_X_PX * 2).min(max_w);
    let h = (line_h + 14).clamp(30, 42);
    let x = (m.width - w) / 2;
    let offset_y = ((1.0 - slide.clamp(0.0, 1.0)) * TOAST_SLIDE_TRAVEL_PX).round() as i32;
    let y = m.height - h - TOAST_BOTTOM_MARGIN_PX + offset_y;
    ToastLayout {
        x,
        y,
        w,
        h,
        text_y: y + (h - line_h) / 2,
    }
}

pub fn draw_toast(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    m: &UiMetrics,
    msg: &str,
    alpha: u8,
    slide: f32,
    theme: &Theme,
) {
    if alpha == 0 || msg.is_empty() {
        return;
    }

    let max_w = (m.width - m.pad_x * 2).max(120);
    let max_text_w = (max_w - TOAST_PAD_X_PX * 2).max(40);
    let label = text.truncate_to_width(msg, m.hint_size, max_text_w);
    let text_w = text.measure_width(&label, m.hint_size);
    let line_h = text.line_height(m.hint_size);
    let layout = compute_toast_layout(m, text_w, line_h, slide);

    if theme.layout == LayoutMode::EditorialInk {
        let outline_col = theme.console_outline.with_alpha(alpha);
        renderer.fill_rect(
            SdlRect {
                x: layout.x + 3,
                y: layout.y + 3,
                w: layout.w,
                h: layout.h,
            },
            outline_col,
        );
        renderer.fill_rect(
            SdlRect {
                x: layout.x,
                y: layout.y,
                w: layout.w,
                h: layout.h,
            },
            theme.console_body.with_alpha(alpha),
        );
        let stroke = 2;
        renderer.fill_rect(
            SdlRect {
                x: layout.x,
                y: layout.y,
                w: layout.w,
                h: stroke,
            },
            outline_col,
        );
        renderer.fill_rect(
            SdlRect {
                x: layout.x,
                y: layout.y + layout.h - stroke,
                w: layout.w,
                h: stroke,
            },
            outline_col,
        );
        renderer.fill_rect(
            SdlRect {
                x: layout.x,
                y: layout.y,
                w: stroke,
                h: layout.h,
            },
            outline_col,
        );
        renderer.fill_rect(
            SdlRect {
                x: layout.x + layout.w - stroke,
                y: layout.y,
                w: stroke,
                h: layout.h,
            },
            outline_col,
        );
    } else {
        let scale_a = |base: u8| -> u8 { ((alpha as u32 * base as u32) / 255) as u8 };
        let radius = layout.h / 2;
        fill_rounded_pill_sdl(
            renderer,
            layout.x,
            layout.y + 2,
            layout.w,
            layout.h,
            radius,
            Color::rgba(0, 0, 0, scale_a(48)),
        );
        fill_rounded_pill_sdl(
            renderer,
            layout.x,
            layout.y,
            layout.w,
            layout.h,
            radius,
            theme
                .overlay_border
                .with_alpha(scale_a(theme.overlay_border.a)),
        );
        fill_rounded_pill_sdl(
            renderer,
            layout.x + 1,
            layout.y + 1,
            (layout.w - 2).max(1),
            (layout.h - 2).max(1),
            (radius - 1).max(0),
            theme.overlay_bg.with_alpha(scale_a(244)),
        );
    }

    text.draw_ui_centered(
        renderer,
        &label,
        m.width / 2,
        layout.text_y,
        m.hint_size,
        theme.text_primary.with_alpha(alpha),
    );
}

const WIFI_ICON_SVG: &str = include_str!("../../assets/svg/icons/wifi.svg");
const HEADPHONES_ICON_SVG: &str = include_str!("../../assets/svg/icons/headphones.svg");
const HEADPHONES_BT_ICON_SVG: &str = include_str!("../../assets/svg/icons/headphones_bt.svg");

const EXIT_SHUTTER_MAX_SCALE_DROP: f32 = 0.065;
const POWEROFF_SHUTTER_MAX_SCALE_DROP: f32 = 0.075;
const EXIT_SHUTTER_MAX_BAR_FRAC: f32 = 0.11;
const EXIT_SHUTTER_BASE_DIM: f32 = 0.78;
const EXIT_SHUTTER_END_DIM_BOOST: f32 = 0.14;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PowerDownShutter {
    pub scale: f32,
    pub viewport: SdlRect,
    pub dim_alpha: u8,
    pub shutter_px: i32,
    pub scrim_color: Color,
    pub bar_color: Color,
}

pub fn compute_power_down_shutter(
    progress: f32,
    width: i32,
    height: i32,
    theme: &Theme,
    full_close: bool,
) -> Option<PowerDownShutter> {
    let p = progress.clamp(0.0, 1.0);
    if p <= 0.005 {
        return None;
    }

    let max_scale_drop = if full_close {
        POWEROFF_SHUTTER_MAX_SCALE_DROP
    } else {
        EXIT_SHUTTER_MAX_SCALE_DROP
    };
    let scale = (1.0 - max_scale_drop * p).max(0.5);
    let vx = ((width as f32 * (1.0 - scale)) / (2.0 * scale)).round() as i32;
    let vy = ((height as f32 * (1.0 - scale)) / (2.0 * scale)).round() as i32;
    let viewport = SdlRect {
        x: vx,
        y: vy,
        w: width,
        h: height,
    };

    let dim_alpha = if full_close {
        (p * 255.0).round().clamp(0.0, 255.0) as u8
    } else {
        ((EXIT_SHUTTER_BASE_DIM * p + EXIT_SHUTTER_END_DIM_BOOST * p * p) * 255.0)
            .round()
            .clamp(0.0, 255.0) as u8
    };

    let shutter_px = if full_close {
        let half_h = (height + 1) / 2;
        let close_frac = (0.16 * p + 0.84 * p * p * p).clamp(0.0, 1.0);
        (half_h as f32 * close_frac).round() as i32
    } else {
        ((height as f32) * EXIT_SHUTTER_MAX_BAR_FRAC * p).round() as i32
    };

    let base_col = if theme.layout == LayoutMode::EditorialInk && theme.is_light {
        theme.console_outline
    } else {
        Color::rgb(6, 7, 8)
    };
    let final_col = if full_close && p > 0.80 {
        base_col.lerp(Color::rgb(0, 0, 0), ((p - 0.80) / 0.20).clamp(0.0, 1.0))
    } else {
        base_col
    };

    Some(PowerDownShutter {
        scale,
        viewport,
        dim_alpha,
        shutter_px,
        scrim_color: final_col,
        bar_color: final_col,
    })
}

pub fn draw_power_down_shutter(
    renderer: &SdlRenderer,
    width: i32,
    height: i32,
    shutter: PowerDownShutter,
) {
    if shutter.dim_alpha > 0 {
        renderer.fill_rect(
            SdlRect {
                x: 0,
                y: 0,
                w: width,
                h: height,
            },
            shutter.scrim_color.with_alpha(shutter.dim_alpha),
        );
    }

    if shutter.shutter_px > 0 {
        let top_h = shutter.shutter_px.min(height);
        renderer.fill_rect(
            SdlRect {
                x: 0,
                y: 0,
                w: width,
                h: top_h,
            },
            shutter.bar_color,
        );
        let bot_y = (height - top_h).max(0);
        renderer.fill_rect(
            SdlRect {
                x: 0,
                y: bot_y,
                w: width,
                h: height - bot_y,
            },
            shutter.bar_color,
        );
    }
}

pub fn draw_hardware_osd(
    renderer: &SdlRenderer,
    art_cache: &mut ArtCache,
    m: &UiMetrics,
    osd: &OsdView,
    theme: &Theme,
) {
    let slide = osd.slide.clamp(0.0, 1.0);
    if slide <= 0.005 {
        return;
    }

    let Some(ctrl) = art_cache.get_or_render_hardware_controls(renderer, m.height, theme) else {
        return;
    };
    let geom = ctrl.geom;

    renderer.set_clip_rect(Some(SdlRect {
        x: 0,
        y: 0,
        w: m.width,
        h: m.height,
    }));

    match osd.kind {
        OsdKind::Volume | OsdKind::ColorTemp => {
            let slide_x = -((geom.wheel_peek as f32 + 6.0 * geom.ui_scale) * (1.0 - slide));
            let cx = (geom.wheel_peek - geom.wheel_radius) as f32 + slide_x;
            let size = geom.wheel_tex_size as f32;
            let half = size * 0.5;
            let dst = SdlFRect {
                x: cx - half,
                y: geom.center_y - half,
                w: size,
                h: size,
            };
            let pivot = SdlFPoint { x: half, y: half };
            let rot_deg = HardwareControlGeometry::wheel_rotation_deg(osd.display_frac);

            ctrl.vol_shadow.set_alpha(255);
            renderer.copy_ex_f(&ctrl.vol_shadow, dst, 0.0, Some(pivot));

            if osd.kind == OsdKind::ColorTemp {
                ctrl.colortemp_backing.set_alpha(255);
                renderer.copy_ex_f(&ctrl.colortemp_backing, dst, 0.0, Some(pivot));
                ctrl.colortemp_ring.set_alpha(255);
                renderer.copy_ex_f(&ctrl.colortemp_ring, dst, rot_deg, Some(pivot));
            } else {
                let disc_tex = if osd.muted {
                    &ctrl.vol_disc_muted
                } else {
                    &ctrl.vol_disc
                };
                disc_tex.set_alpha(255);
                renderer.copy_ex_f(disc_tex, dst, rot_deg, Some(pivot));
            }
        }
        OsdKind::Brightness => {
            let slide_x = -((geom.nub_w as f32 + 8.0 * geom.ui_scale) * (1.0 - slide));
            let rail_w_tex = (geom.rail_w + geom.switch_pad) as f32;
            let rail_h_tex = (geom.rail_h + geom.switch_pad * 2) as f32;
            let rail_top = geom.rail_top_y();

            ctrl.brightness_rail.set_alpha(255);
            renderer.copy_ex_f(
                &ctrl.brightness_rail,
                SdlFRect {
                    x: slide_x,
                    y: rail_top - geom.switch_pad as f32,
                    w: rail_w_tex,
                    h: rail_h_tex,
                },
                0.0,
                None,
            );

            let frac = osd.display_frac.clamp(0.0, 1.0);
            let nub_cy = geom.brightness_nub_center_y(frac);
            if frac > 0.03 {
                let gx = (slide_x + 1.0 * geom.ui_scale).round() as i32;
                let gw = (geom.rail_w as f32 - 3.0 * geom.ui_scale).round().max(1.0) as i32;
                let gy0 = nub_cy.round() as i32;
                let gy1 = (rail_top + geom.rail_h as f32 - 3.0 * geom.ui_scale).round() as i32;
                if gy1 > gy0 {
                    let glint_alpha = if theme.layout == LayoutMode::EditorialInk {
                        255
                    } else {
                        (75.0 + 150.0 * frac).round() as u8
                    };
                    let glint_col = HardwareControlGeometry::backlight_glint_color(theme)
                        .with_alpha(glint_alpha);
                    renderer.fill_rect(
                        SdlRect {
                            x: gx,
                            y: gy0,
                            w: gw,
                            h: gy1 - gy0,
                        },
                        glint_col,
                    );
                }
            }

            let nub_w_tex = (geom.nub_w + geom.switch_pad) as f32;
            let nub_h_tex = (geom.nub_h + geom.switch_pad * 2) as f32;
            ctrl.brightness_nub.set_alpha(255);
            renderer.copy_ex_f(
                &ctrl.brightness_nub,
                SdlFRect {
                    x: slide_x,
                    y: nub_cy - geom.nub_h as f32 * 0.5 - geom.switch_pad as f32,
                    w: nub_w_tex,
                    h: nub_h_tex,
                },
                0.0,
                None,
            );
        }
    }

    renderer.set_clip_rect(None);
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
        items.len(),
        |idx| std::borrow::Cow::Borrowed(items[idx].as_str()),
        None,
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
    tags: Option<&[Option<String>]>,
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
        items.len(),
        |idx| std::borrow::Cow::Borrowed(items[idx].as_str()),
        tags,
        selected,
        true,
        empty_msg,
        theme,
        system_accent,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn draw_game_picker_overlay(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    m: &UiMetrics,
    title: &str,
    games: &[GameEntry],
    tags: &[Option<String>],
    on_shelf: &std::collections::HashSet<String>,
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
        games.len(),
        |idx| {
            let game = &games[idx];
            if on_shelf.contains(&game.rel_path) {
                std::borrow::Cow::Owned(format!("[+] {}", game.title))
            } else {
                std::borrow::Cow::Owned(format!("    {}", game.title))
            }
        },
        Some(tags),
        selected,
        true,
        empty_msg,
        theme,
        system_accent,
    );
}

pub fn compute_list_window(
    total: usize,
    selected: usize,
    visible: usize,
) -> std::ops::Range<usize> {
    if total == 0 || visible == 0 {
        return 0..0;
    }
    let max_top = total.saturating_sub(visible);
    let scroll_top = selected
        .min(total - 1)
        .saturating_sub(visible / 2)
        .min(max_top);
    let end = (scroll_top + visible).min(total);
    scroll_top..end
}

#[allow(clippy::too_many_arguments)]
fn draw_fullscreen_list<'a>(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    m: &UiMetrics,
    title: &str,
    item_count: usize,
    mut row_label: impl FnMut(usize) -> std::borrow::Cow<'a, str>,
    tags: Option<&[Option<String>]>,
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
    const TAG_GAP_PX: i32 = 14;
    const TAG_FONT_SCALE: f32 = 0.80;
    const TAG_MIN_FONT_SIZE: f32 = 14.0;
    const TAG_MAX_WIDTH_FRAC: f32 = 0.42;
    const TAG_MIN_MAX_WIDTH: i32 = 80;
    const SELECTED_TAG_ALPHA: u8 = 200;

    let g = m.layout(theme);
    let section_y = g.header_h + 6;
    let title_h = text.line_height(g.title_size);

    let counter_w = if show_counter && item_count > 0 {
        let pos_label = format!("{}/{}", selected + 1, item_count);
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

    if item_count == 0 {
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

    let max_top = item_count.saturating_sub(visible);
    let window = compute_list_window(item_count, selected, visible);
    let scroll_top = window.start;
    let has_scrollbar = item_count > visible;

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

    for (vis_i, idx) in window.enumerate() {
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
        let row_tag = tags
            .and_then(|list| list.get(idx))
            .and_then(|t| t.as_deref())
            .filter(|t| !t.is_empty());
        let label_max_w = if let Some(tag) = row_tag {
            let tag_size = (menu_size * TAG_FONT_SCALE).max(TAG_MIN_FONT_SIZE);
            let tag_line_h = text.line_height(tag_size);
            let max_tag_w =
                ((max_item_w as f32 * TAG_MAX_WIDTH_FRAC) as i32).max(TAG_MIN_MAX_WIDTH);
            let clipped_tag = text.truncate_to_width(tag, tag_size, max_tag_w);
            let tag_w = text.measure_width(&clipped_tag, tag_size);
            let tag_col = if is_sel {
                Color::rgba(sel_text.r, sel_text.g, sel_text.b, SELECTED_TAG_ALPHA)
            } else {
                theme.text_muted
            };
            text.draw_ui(
                renderer,
                &clipped_tag,
                g.pad_x + max_item_w - tag_w,
                ry + (row_h - tag_line_h) / 2,
                tag_size,
                tag_col,
            );
            (max_item_w - tag_w - TAG_GAP_PX).max(40)
        } else {
            max_item_w
        };
        let label = row_label(idx);
        let clipped = text.truncate_to_width(&label, menu_size, label_max_w);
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
        let thumb_h = ((track_h * visible as i32) / item_count as i32).max(16);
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

const MAX_HOUR_24: i8 = 23;
const MAX_MINUTE: i8 = 59;
const NOON_HOUR: i8 = 12;

fn to_12_hour_parts(hour_24: i8) -> (i8, &'static str) {
    if hour_24 == 0 {
        (NOON_HOUR, "AM")
    } else if hour_24 < NOON_HOUR {
        (hour_24, "AM")
    } else if hour_24 == NOON_HOUR {
        (NOON_HOUR, "PM")
    } else {
        (hour_24 - NOON_HOUR, "PM")
    }
}

pub fn format_clock_time(hour: i8, minute: i8, is_24h: bool) -> String {
    let clamped_hour = hour.clamp(0, MAX_HOUR_24);
    let clamped_minute = minute.clamp(0, MAX_MINUTE);
    if is_24h {
        format!("{clamped_hour:02}:{clamped_minute:02}")
    } else {
        let (hour_12, meridiem) = to_12_hour_parts(clamped_hour);
        format!("{hour_12}:{clamped_minute:02} {meridiem}")
    }
}

fn current_local_time(is_24h: bool) -> String {
    let now = jiff::Zoned::now();
    format_clock_time(now.hour(), now.minute(), is_24h)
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

pub fn render_wifi_icon_canvas(
    width: i32,
    height: i32,
    status: WifiStatus,
    color: Color,
) -> PixelCanvas {
    let w = width.max(12);
    let h = height.max(10);

    let active_bars = match status {
        WifiStatus::Connected(bars) => bars.clamp(1, 3),
        WifiStatus::Disconnected => 0,
    };
    let is_disconnected = matches!(status, WifiStatus::Disconnected);
    let dim_alpha = if is_disconnected {
        color_alpha_str(
            color.with_alpha(((color.a as f32) * 0.50).round().clamp(40.0, 255.0) as u8),
        )
    } else {
        color_alpha_str(
            color.with_alpha(((color.a as f32) * 0.28).round().clamp(18.0, 255.0) as u8),
        )
    };
    let lit_alpha = color_alpha_str(color);
    let bar1 = if active_bars >= 1 {
        &lit_alpha
    } else {
        &dim_alpha
    };
    let bar2 = if active_bars >= 2 {
        &lit_alpha
    } else {
        &dim_alpha
    };
    let bar3 = if active_bars >= 3 {
        &lit_alpha
    } else {
        &dim_alpha
    };
    let (cut_w, slash_alpha) = if is_disconnected {
        ("4.2", lit_alpha.as_str())
    } else {
        ("0", "0.000")
    };
    let color_hex_str = color_hex(color);

    let svg = apply_tokens(
        WIFI_ICON_SVG,
        &[
            ("COLOR", &color_hex_str),
            ("BAR1_ALPHA", bar1),
            ("BAR2_ALPHA", bar2),
            ("BAR3_ALPHA", bar3),
            ("CUT_W", cut_w),
            ("SLASH_ALPHA", slash_alpha),
        ],
    );
    let data = render_svg_to_rgba(&svg, w as u32, h as u32, true)
        .unwrap_or_else(|| vec![0u8; (w * h * 4) as usize]);

    PixelCanvas {
        width: w,
        height: h,
        data,
    }
}

fn read_evdev_headphone_jack() -> bool {
    for idx in 0..=12 {
        let path = format!("/dev/input/event{idx}");
        let Ok(dev) = evdev::Device::open(&path) else {
            continue;
        };
        if let Ok(switches) = dev.get_switch_state() {
            if switches.contains(evdev::SwitchCode::SW_HEADPHONE_INSERT) {
                return true;
            }
        }
    }
    false
}

pub fn render_audio_icon_rgba(
    width: i32,
    height: i32,
    output: AudioOutput,
    color: Color,
) -> Option<Vec<u8>> {
    let template = match output {
        AudioOutput::None => return None,
        AudioOutput::WiredHeadphones => HEADPHONES_ICON_SVG,
        AudioOutput::BluetoothHeadphones => HEADPHONES_BT_ICON_SVG,
    };
    let w = width.max(12) as u32;
    let h = height.max(10) as u32;
    let hex = color_hex(color);
    let svg = apply_tokens(template, &[("COLOR", &hex)]);
    let mut rgba = render_svg_to_rgba(&svg, w, h, true)?;
    if color.a < 255 {
        let a_scale = color.a as u32;
        for px in rgba.as_chunks_mut::<4>().0 {
            px[3] = ((px[3] as u32 * a_scale + 127) / 255) as u8;
        }
    }
    Some(rgba)
}

const STICKER_PEEL_THRESHOLD: f32 = 0.72;
const FLY_ARC_LIFT_PX: f32 = 16.0;
const DECK_LED_BLINK_HZ: f32 = 3.2;

pub struct FlyingStickerView<'a> {
    pub preview_key: &'a PreviewKey,
    pub image: &'a RgbaImage,
    pub circular: bool,
    pub tab_is_disc: bool,
}

pub struct TitlePickerSheet<'a> {
    pub candidates: &'a [String],
    pub selected: usize,
}

pub struct ErrorSheet<'a> {
    pub title: &'a str,
    pub detail: &'a str,
}

pub struct WorkbenchView<'a> {
    pub games: &'a [GameEntry],
    pub game_idx: usize,
    pub scroll_pos: f32,
    pub scroll_vel: f32,
    pub game: &'a GameEntry,
    pub is_optical: bool,
    pub tab_is_disc: bool,
    pub slot_empty: bool,
    pub bench_phase: PrinterBenchPhase,
    pub feed_bounce_elapsed: f32,
    pub option_label: &'a str,
    pub is_logo_option: bool,
    pub logo_preset_idx: usize,
    pub has_options: bool,
    pub candidate_preview_key: Option<&'a PreviewKey>,
    pub candidate_art: Option<&'a RgbaImage>,
    pub is_loading_art: bool,
    pub flying_art: Option<FlyingStickerView<'a>>,
    pub on_disk_key: &'a PreviewKey,
    pub loading_status: Option<&'a str>,
    pub title_picker: Option<TitlePickerSheet<'a>>,
    pub error_card: Option<ErrorSheet<'a>>,
}

#[allow(clippy::too_many_arguments)]
pub fn draw_label_printer_workbench(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    cache: &mut ArtCache,
    m: &UiMetrics,
    theme: &Theme,
    system_accent: Color,
    clock_secs: f32,
    view: WorkbenchView<'_>,
) {
    let g = m.layout(theme);
    let style = MediaStyle::for_game(view.game);
    let bench_p = view.bench_phase.workbench_progress();
    let move_t = ease_in_out_cubic(bench_p);

    let shelf_poses = compute_idle_carousel_poses(
        &g,
        view.games,
        view.game_idx,
        view.scroll_pos,
        view.scroll_vel,
        theme,
    );

    draw_workbench_shelf_backdrop(
        renderer,
        text,
        cache,
        &g,
        theme,
        &shelf_poses,
        view.games,
        bench_p,
    );

    let case_open_t = if view.is_optical {
        view.bench_phase.case_open_progress(view.tab_is_disc)
    } else {
        0.0
    };
    let active_disc_mode = view.is_optical
        && view.tab_is_disc
        && !matches!(
            view.bench_phase,
            PrinterBenchPhase::Exiting { .. }
                | PrinterBenchPhase::CaseTransition {
                    exit_after: true,
                    ..
                }
        );
    let cart_aspect = if active_disc_mode {
        1.0
    } else {
        style.aspect_ratio
    };
    let (_, _, nw, nh) = normalized_label_target(style.shape, active_disc_mode);
    let footer_h = text.line_height(m.hint_size) + 12;
    let layout = PrinterDeckLayout::compute(
        m.width,
        m.height,
        g.header_h,
        footer_h,
        cart_aspect,
        style.shape.relative_scale(),
        nw,
        nh,
    );

    let (cart_x, cart_y, cart_w, cart_h) = draw_workbench_upper_game(
        renderer,
        text,
        cache,
        &g,
        theme,
        &shelf_poses,
        &style,
        &layout,
        &view,
        move_t,
        case_open_t,
    );

    let deck_rise = ease_out_cubic(bench_p);
    let deck_offset_y = ((1.0 - deck_rise) * (layout.deck_h as f32 + 24.0)).round() as i32;
    let slot_draw_y = layout.slot_y + deck_offset_y;

    draw_workbench_printer_back(renderer, cache, theme, &layout, deck_offset_y);

    draw_workbench_emerging_sticker(
        renderer,
        cache,
        theme,
        &layout,
        &view,
        slot_draw_y,
        deck_rise,
    );

    draw_workbench_printer_front(
        renderer,
        text,
        cache,
        theme,
        system_accent,
        clock_secs,
        &layout,
        &view,
        deck_offset_y,
    );

    if view.bench_phase.snip_flash() > 0.01 {
        let flash_a = (view.bench_phase.snip_flash() * 235.0).round() as u8;
        renderer.fill_rect(
            SdlRect {
                x: layout.slot_x + 4,
                y: slot_draw_y - 1,
                w: (layout.slot_w - 8).max(0),
                h: 3,
            },
            Color::rgba(255, 248, 220, flash_a),
        );
    }

    draw_workbench_flying_sticker(
        renderer,
        cache,
        theme,
        style.shape,
        &layout,
        &view,
        slot_draw_y,
        (cart_x, cart_y, cart_w, cart_h),
    );

    if let Some(status) = view.loading_status {
        draw_workbench_status_pill(renderer, text, &g, theme, &layout, status);
    }
    if let Some(picker) = &view.title_picker {
        draw_workbench_title_picker_sheet(renderer, text, m, &g, theme, system_accent, picker);
    }
    if let Some(err) = &view.error_card {
        draw_workbench_error_card(renderer, text, &g, theme, system_accent, err);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_workbench_shelf_backdrop(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    cache: &mut ArtCache,
    g: &LayoutGeometry,
    theme: &Theme,
    poses: &[CarouselCardPose],
    games: &[GameEntry],
    bench_p: f32,
) {
    if bench_p >= 0.995 || games.is_empty() {
        return;
    }

    let neighbor_fade = (1.0 - bench_p * 1.4).clamp(0.0, 1.0);
    if neighbor_fade > 0.02 {
        let slide_out = ease_in_cubic(bench_p) * 46.0;
        for pose in poses {
            if pose.is_focused {
                continue;
            }
            let alpha_f = pose.alpha * neighbor_fade;
            if alpha_f <= 0.02 {
                continue;
            }
            let game = &games[pose.idx];
            let dir = if pose.cx < g.width as f32 * 0.5 {
                -1.0
            } else {
                1.0
            };
            let dst_x = pose.cx + dir * slide_out - pose.draw_w * 0.5;
            let dst_y = pose.bottom_y - pose.draw_h;
            if let Some(tex) = cache.get_or_render(text, game, theme, pose.variant, false) {
                tex.set_alpha((alpha_f * 255.0).round() as u8);
                let tint = (pose.tint * 255.0).round().clamp(0.0, 255.0) as u8;
                tex.set_color_mod(tint, tint, tint);
                renderer.copy_ex_f(
                    tex,
                    SdlFRect {
                        x: dst_x,
                        y: dst_y,
                        w: pose.draw_w,
                        h: pose.draw_h,
                    },
                    pose.angle_deg as f64,
                    Some(SdlFPoint {
                        x: pose.draw_w * 0.5,
                        y: pose.draw_h * 0.5,
                    }),
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_workbench_upper_game(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    cache: &mut ArtCache,
    g: &LayoutGeometry,
    theme: &Theme,
    poses: &[CarouselCardPose],
    style: &MediaStyle,
    layout: &PrinterDeckLayout,
    view: &WorkbenchView<'_>,
    move_t: f32,
    case_open_t: f32,
) -> (f32, f32, f32, f32) {
    let focused_pose = poses.iter().find(|p| p.is_focused);
    let (shelf_cx, shelf_cy, shelf_w, shelf_h, shelf_ang) = match focused_pose {
        Some(fp) => (
            fp.cx,
            fp.bottom_y - fp.draw_h * 0.5,
            fp.draw_w,
            fp.draw_h,
            fp.angle_deg,
        ),
        None => {
            let h = g.hero_h as f32;
            let w = h * style.aspect_ratio;
            (
                g.width as f32 * 0.5,
                g.hero_resting_bottom - h * 0.5,
                w,
                h,
                0.0,
            )
        }
    };

    let thump = view.bench_phase.stamp_thump_scale();
    let target_w = layout.cart_w as f32 * thump;
    let target_h = layout.cart_h as f32 * thump;

    let cur_cx = shelf_cx + (layout.cart_cx as f32 - shelf_cx) * move_t;
    let cur_cy = shelf_cy + (layout.cart_cy as f32 - shelf_cy) * move_t;
    let cur_w = shelf_w + (target_w - shelf_w) * move_t;
    let cur_h = shelf_h + (target_h - shelf_h) * move_t;
    let cur_ang = shelf_ang * (1.0 - move_t);

    if view.is_optical && case_open_t > 0.001 {
        return draw_workbench_open_case(
            renderer,
            text,
            cache,
            g,
            theme,
            style,
            layout,
            view,
            cur_cx,
            cur_cy,
            case_open_t,
            thump,
        );
    }

    let dst_x = cur_cx - cur_w * 0.5;
    let dst_y = cur_cy - cur_h * 0.5;

    let shadow_alpha = (0.55 * theme.shadow_strength) * (0.6 + 0.4 * move_t);
    draw_contact_shadow(
        renderer,
        cur_cx.round() as i32,
        (cur_cy + cur_h * 0.5 + 3.0).round() as i32,
        (cur_w * 0.78).round() as i32,
        shadow_alpha,
    );

    if let Some(tex) = cache.get_or_render_printer_preview(
        renderer,
        text,
        view.game,
        theme,
        view.on_disk_key,
        None,
        false,
    ) {
        tex.set_alpha(255);
        tex.set_color_mod(255, 255, 255);
        renderer.copy_ex_f(
            tex,
            SdlFRect {
                x: dst_x,
                y: dst_y,
                w: cur_w,
                h: cur_h,
            },
            cur_ang as f64,
            Some(SdlFPoint {
                x: cur_w * 0.5,
                y: cur_h * 0.5,
            }),
        );
    }

    (dst_x, dst_y, cur_w, cur_h)
}

#[allow(clippy::too_many_arguments)]
fn draw_workbench_open_case(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    cache: &mut ArtCache,
    g: &LayoutGeometry,
    theme: &Theme,
    style: &MediaStyle,
    layout: &PrinterDeckLayout,
    view: &WorkbenchView<'_>,
    cur_cx: f32,
    cur_cy: f32,
    case_open_t: f32,
    thump: f32,
) -> (f32, f32, f32, f32) {
    let hinge_p = (case_open_t / CASE_OPEN_HINGE_FRAC).clamp(0.0, 1.0);
    let pop_p =
        ((case_open_t - CASE_OPEN_HINGE_FRAC) / (1.0 - CASE_OPEN_HINGE_FRAC)).clamp(0.0, 1.0);
    let cover_angle_deg = 118.0 * ease_out_cubic(hinge_p);
    let pop_k = ease_in_out_cubic(pop_p);

    let case_h = layout.cart_h as f32;
    let case_w = (case_h * style.aspect_ratio).min((g.width - 36) as f32);
    let case_x = cur_cx - case_w * 0.5;
    let case_y = cur_cy - case_h * 0.5;

    let well = disc_well_layout(style);
    let well_cx = case_x + case_w * well.cx_norm;
    let well_cy = case_y + case_h * well.cy_norm;
    let well_size = case_h * well.disc_size_norm;

    let disc_cx = well_cx + (cur_cx - well_cx) * pop_k;
    let disc_cy = well_cy + (cur_cy - well_cy) * pop_k;
    let disc_size = well_size + (layout.cart_h as f32 * thump - well_size) * pop_k;

    let case_alpha = 1.0 - 0.18 * pop_k;
    let case_alpha_u8 = (case_alpha * 255.0).round() as u8;
    draw_contact_shadow(
        renderer,
        cur_cx.round() as i32,
        (cur_cy + case_h * 0.5 + 3.0).round() as i32,
        (case_w * 0.78).round() as i32,
        0.55 * theme.shadow_strength * case_alpha,
    );

    if let Some((tray_tex, disc_tex)) =
        cache.get_or_render_disc_assets(renderer, text, view.game, theme)
    {
        tray_tex.set_alpha(case_alpha_u8);
        tray_tex.set_color_mod(255, 255, 255);
        renderer.copy_ex_f(
            tray_tex,
            SdlFRect {
                x: case_x,
                y: case_y,
                w: case_w,
                h: case_h,
            },
            0.0,
            None,
        );
        if cover_angle_deg >= 90.0 {
            draw_open_cover_panel(
                renderer,
                case_x,
                case_y,
                case_w,
                case_h,
                cover_angle_deg,
                case_alpha,
            );
        }
        draw_disc_sprite(
            renderer,
            disc_tex,
            disc_cx,
            disc_cy,
            disc_size,
            disc_size,
            0.0,
            pop_k > 0.15,
        );
    }

    if cover_angle_deg < 90.0 {
        if let Some(cover_tex) = cache.get_or_render_printer_preview(
            renderer,
            text,
            view.game,
            theme,
            view.on_disk_key,
            None,
            false,
        ) {
            draw_swinging_front_cover(
                renderer,
                cover_tex,
                case_x,
                case_y,
                case_w,
                case_h,
                cover_angle_deg,
                case_alpha_u8,
            );
        }
    }

    (
        disc_cx - disc_size * 0.5,
        disc_cy - disc_size * 0.5,
        disc_size,
        disc_size,
    )
}

fn draw_workbench_emerging_sticker(
    renderer: &SdlRenderer,
    cache: &mut ArtCache,
    theme: &Theme,
    layout: &PrinterDeckLayout,
    view: &WorkbenchView<'_>,
    slot_draw_y: i32,
    deck_rise: f32,
) {
    if deck_rise < 0.02 {
        return;
    }

    let full_extrude_h = (layout.sticker_h as f32 * 1.04).round() as i32;
    let (art_img, key_ref, circular, visible_h) =
        if let Some(peel_p) = view.bench_phase.peel_progress() {
            let Some(fly) = &view.flying_art else {
                return;
            };
            let start_h = layout.browse_visible_h as f32;
            let end_h = full_extrude_h as f32;
            let vh = (start_h + (end_h - start_h) * ease_out_cubic(peel_p)).round() as i32;
            (fly.image, fly.preview_key, fly.circular, vh)
        } else if !view.slot_empty
            && !view.bench_phase.is_printing()
            && !view.bench_phase.is_case_transition()
            && view.title_picker.is_none()
            && view.error_card.is_none()
        {
            let (Some(art), Some(key)) = (view.candidate_art, view.candidate_preview_key) else {
                return;
            };
            let feed_t = stepped_thermal_feed(view.feed_bounce_elapsed);
            let vh = (layout.browse_visible_h as f32 * feed_t).round() as i32;
            if vh <= 1 {
                return;
            }
            (art, key, view.tab_is_disc, vh.min(layout.browse_visible_h))
        } else {
            return;
        };

    let is_ink = theme.layout == LayoutMode::EditorialInk;
    let Some(tex) = cache.get_or_render_printer_sticker(
        renderer,
        &view.game.id,
        key_ref,
        art_img,
        layout.sticker_w,
        layout.sticker_h,
        circular,
        true,
        is_ink,
    ) else {
        return;
    };

    let sx = layout.slot_x + (layout.slot_w - layout.sticker_w) / 2;
    let sy = slot_draw_y + 2 - visible_h;

    renderer.set_clip_rect(Some(SdlRect {
        x: layout.slot_x,
        y: 0,
        w: layout.slot_w,
        h: (slot_draw_y + 3).max(0),
    }));
    tex.set_alpha(255);
    tex.set_color_mod(255, 255, 255);
    renderer.copy(
        tex,
        None,
        Some(SdlRect {
            x: sx,
            y: sy,
            w: layout.sticker_w,
            h: layout.sticker_h,
        }),
    );
    renderer.set_clip_rect(None);
}

#[allow(clippy::too_many_arguments)]
fn draw_workbench_flying_sticker(
    renderer: &SdlRenderer,
    cache: &mut ArtCache,
    theme: &Theme,
    shape: MediaShape,
    layout: &PrinterDeckLayout,
    view: &WorkbenchView<'_>,
    slot_draw_y: i32,
    cart_rect: (f32, f32, f32, f32),
) {
    let Some(u) = view.bench_phase.apply_progress() else {
        return;
    };
    let Some(fly) = &view.flying_art else {
        return;
    };

    let start_w = layout.sticker_w as f32;
    let start_h = layout.sticker_h as f32;
    let start_cx = layout.slot_x as f32 + layout.slot_w as f32 * 0.5;
    let start_cy = slot_draw_y as f32 + 2.0 - start_h * 1.04 + start_h * 0.5;

    let (nx, ny, nw, nh) = normalized_label_target(shape, fly.tab_is_disc);
    let (cart_x, cart_y, cart_w, cart_h) = cart_rect;
    let end_w = cart_w * nw;
    let end_h = cart_h * nh;
    let end_cx = cart_x + cart_w * (nx + nw * 0.5);
    let end_cy = cart_y + cart_h * (ny + nh * 0.5);

    let k = ease_in_out_cubic(u);
    let arc_lift = (u * std::f32::consts::PI).sin() * FLY_ARC_LIFT_PX;
    let cur_cx = start_cx + (end_cx - start_cx) * k;
    let cur_cy = start_cy + (end_cy - start_cy) * k - arc_lift;
    let cur_w = start_w + (end_w - start_w) * k;
    let cur_h = start_h + (end_h - start_h) * k;
    let peel_tilt = (u * std::f32::consts::PI).sin() * -5.0;

    let with_carrier = u < STICKER_PEEL_THRESHOLD;
    let is_ink = theme.layout == LayoutMode::EditorialInk;
    let Some(tex) = cache.get_or_render_printer_sticker(
        renderer,
        &view.game.id,
        fly.preview_key,
        fly.image,
        layout.sticker_w,
        layout.sticker_h,
        fly.circular,
        with_carrier,
        is_ink,
    ) else {
        return;
    };

    tex.set_alpha(255);
    tex.set_color_mod(255, 255, 255);
    renderer.copy_ex_f(
        tex,
        SdlFRect {
            x: cur_cx - cur_w * 0.5,
            y: cur_cy - cur_h * 0.5,
            w: cur_w,
            h: cur_h,
        },
        peel_tilt as f64,
        Some(SdlFPoint {
            x: cur_w * 0.5,
            y: cur_h * 0.5,
        }),
    );
}

fn draw_workbench_printer_back(
    renderer: &SdlRenderer,
    cache: &mut ArtCache,
    theme: &Theme,
    layout: &PrinterDeckLayout,
    deck_offset_y: i32,
) {
    if let Some((back_tex, _)) = cache.get_or_render_printer_deck(renderer, layout, theme) {
        back_tex.set_alpha(255);
        back_tex.set_color_mod(255, 255, 255);
        renderer.copy(
            back_tex,
            None,
            Some(SdlRect {
                x: layout.deck_x,
                y: layout.deck_y + deck_offset_y,
                w: layout.deck_w,
                h: layout.deck_h,
            }),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_workbench_printer_front(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    cache: &mut ArtCache,
    theme: &Theme,
    system_accent: Color,
    clock_secs: f32,
    layout: &PrinterDeckLayout,
    view: &WorkbenchView<'_>,
    deck_offset_y: i32,
) {
    let accent = theme.accent_override.unwrap_or(system_accent);
    if let Some((_, front_tex)) = cache.get_or_render_printer_deck(renderer, layout, theme) {
        front_tex.set_alpha(255);
        front_tex.set_color_mod(255, 255, 255);
        renderer.copy(
            front_tex,
            None,
            Some(SdlRect {
                x: layout.deck_x,
                y: layout.deck_y + deck_offset_y,
                w: layout.deck_w,
                h: layout.deck_h,
            }),
        );
    }

    let is_ink = theme.layout == LayoutMode::EditorialInk;
    let (led_color, status_str) = printer_status_telemetry(view, clock_secs);
    let lcd_y = layout.lcd_y + deck_offset_y;
    let header_sz = if layout.lcd_h >= 40 { 10.5 } else { 9.5 };
    let lcd_sz = if layout.lcd_h >= 40 { 12.5 } else { 11.0 };

    let lcd_header_col = if is_ink {
        theme.console_body
    } else {
        Color::rgb(138, 166, 152)
    };
    let lcd_pad_x = (layout.lcd_w / 22).clamp(8, 14);
    text.draw_ui(
        renderer,
        "SL-80 PLATEN",
        layout.lcd_x + lcd_pad_x,
        lcd_y + (layout.lcd_h / 9).clamp(3, 6),
        header_sz,
        lcd_header_col,
    );

    if view.is_logo_option && view.title_picker.is_none() && view.error_card.is_none() {
        let swatch_ring_col = if is_ink {
            theme.console_body
        } else {
            Color::rgb(214, 208, 194)
        };
        let swatch_accent = if is_ink {
            theme.resolved_accent(Color::rgb(217, 56, 41))
        } else {
            accent
        };
        draw_logo_swatch_dots(
            renderer,
            layout,
            deck_offset_y,
            view.logo_preset_idx,
            swatch_ring_col,
            swatch_accent,
        );
    } else {
        let lcd_line = if view.has_options
            && !view.option_label.is_empty()
            && view.title_picker.is_none()
            && view.error_card.is_none()
            && view.loading_status.is_none()
        {
            format!("{status_str}: {}", view.option_label)
        } else {
            status_str.to_string()
        };
        let clipped =
            text.truncate_to_width(&lcd_line, lcd_sz, (layout.lcd_w - lcd_pad_x * 2).max(60));
        let lcd_val_col = if is_ink {
            theme.resolved_accent(Color::rgb(217, 56, 41))
        } else if status_str == "ERROR" {
            Color::rgb(240, 96, 96)
        } else if status_str == "LOOKUP" || status_str == "FETCH" {
            Color::rgb(246, 186, 72)
        } else {
            Color::rgb(154, 242, 174)
        };
        let line_y = lcd_y + (layout.lcd_h * 56) / 100;
        text.draw_ui(
            renderer,
            &clipped,
            layout.lcd_x + lcd_pad_x,
            line_y,
            lcd_sz,
            lcd_val_col,
        );
    }

    let key_y = layout.key_y + deck_offset_y;
    let key_sz = if layout.key_h >= 34 { 10.0 } else { 9.0 };
    let online_lit = !matches!(status_str, "ERROR" | "IDLE");
    let feed_pressed =
        view.candidate_art.is_some() && view.feed_bounce_elapsed < PRINTER_FEED_PRINT_SECS;
    let cut_pressed = view.bench_phase.is_printing();

    draw_printer_keycap(
        renderer,
        text,
        layout.key_online_x,
        key_y,
        layout.key_w,
        layout.key_h,
        "ONLINE",
        key_sz,
        Some(led_color),
        online_lit,
        false,
        is_ink,
        theme,
    );
    draw_printer_keycap(
        renderer,
        text,
        layout.key_feed_x,
        key_y,
        layout.key_w,
        layout.key_h,
        "FEED",
        key_sz,
        None,
        feed_pressed,
        feed_pressed,
        is_ink,
        theme,
    );
    draw_printer_keycap(
        renderer,
        text,
        layout.key_cut_x,
        key_y,
        layout.key_w,
        layout.key_h,
        "CUT",
        key_sz,
        None,
        cut_pressed,
        cut_pressed,
        is_ink,
        theme,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_printer_keycap(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    label: &str,
    font_sz: f32,
    led: Option<Color>,
    highlighted: bool,
    depressed: bool,
    is_ink: bool,
    theme: &Theme,
) {
    let draw_y = y + if depressed { 0 } else { -2 };
    let accent = theme.resolved_accent(Color::rgb(217, 56, 41));

    if is_ink {
        let (fill, fg) = if highlighted {
            (accent, theme.console_body)
        } else {
            (theme.console_body, theme.console_outline)
        };
        renderer.fill_rect(SdlRect { x, y: draw_y, w, h }, fill);
        renderer.draw_rect(SdlRect { x, y: draw_y, w, h }, theme.console_outline);
        text.draw_ui_centered(
            renderer,
            label,
            x + w / 2,
            draw_y + h / 2 - text.visual_center_offset_y(label, font_sz),
            font_sz,
            fg,
        );
    } else {
        let cap_col = if depressed {
            Color::rgb(228, 224, 212)
        } else {
            Color::rgb(214, 208, 194)
        };
        let border_col = Color::rgb(88, 92, 98);
        fill_rounded_pill_sdl(renderer, x, draw_y, w, h, 4, border_col);
        fill_rounded_pill_sdl(
            renderer,
            x + 1,
            draw_y + 1,
            (w - 2).max(1),
            (h - 2).max(1),
            3,
            cap_col,
        );
        if let Some(led_col) = led {
            let pip_w = (w / 5).clamp(8, 12);
            let pip_h = 4;
            let pip_x = x + (w - pip_w) / 2;
            let pip_y = draw_y + (h / 6).clamp(4, 7);
            fill_rounded_pill_sdl(renderer, pip_x, pip_y, pip_w, pip_h, 2, led_col);
            let text_cy = draw_y + (h * 64) / 100;
            text.draw_ui_centered(
                renderer,
                label,
                x + w / 2,
                text_cy - text.visual_center_offset_y(label, font_sz),
                font_sz,
                Color::rgb(44, 48, 54),
            );
        } else {
            text.draw_ui_centered(
                renderer,
                label,
                x + w / 2,
                draw_y + h / 2 - text.visual_center_offset_y(label, font_sz),
                font_sz,
                Color::rgb(44, 48, 54),
            );
        }
    }
}

fn printer_status_telemetry(view: &WorkbenchView<'_>, clock_secs: f32) -> (Color, &'static str) {
    if view.error_card.is_some() {
        return (Color::rgb(236, 74, 82), "ERROR");
    }
    if view.loading_status.is_some() {
        let blink = ((clock_secs * DECK_LED_BLINK_HZ * std::f32::consts::TAU).sin() * 0.5 + 0.5)
            .clamp(0.35, 1.0);
        let a = (blink * 255.0).round() as u8;
        return (Color::rgba(246, 178, 56, a), "LOOKUP");
    }
    if view.title_picker.is_some() {
        return (Color::rgb(88, 196, 245), "SELECT");
    }
    match view.bench_phase {
        PrinterBenchPhase::CaseTransition {
            opening,
            exit_after,
            ..
        } => {
            if opening {
                (Color::rgb(88, 196, 245), "DISC")
            } else if exit_after {
                (Color::rgb(82, 236, 126), "DONE!")
            } else {
                (Color::rgb(88, 196, 245), "CASE")
            }
        }
        PrinterBenchPhase::Printing { stamped: true, .. } => (Color::rgb(82, 236, 126), "DONE!"),
        PrinterBenchPhase::Printing { stamped: false, .. } => {
            let pulse =
                ((clock_secs * 6.0 * std::f32::consts::TAU).sin() * 0.5 + 0.5).clamp(0.45, 1.0);
            (
                Color::rgba(72, 232, 184, (pulse * 255.0).round() as u8),
                "APPLYING",
            )
        }
        _ if view.is_loading_art => (Color::rgb(240, 184, 68), "FETCH"),
        _ if view.candidate_art.is_some() && view.feed_bounce_elapsed < PRINTER_FEED_PRINT_SECS => {
            let pulse =
                ((clock_secs * 6.0 * std::f32::consts::TAU).sin() * 0.5 + 0.5).clamp(0.45, 1.0);
            (
                Color::rgba(72, 232, 184, (pulse * 255.0).round() as u8),
                "PRINTING",
            )
        }
        _ if view.has_options => (Color::rgb(82, 224, 118), "READY"),
        _ => (Color::rgb(138, 144, 158), "IDLE"),
    }
}

fn draw_logo_swatch_dots(
    renderer: &SdlRenderer,
    layout: &PrinterDeckLayout,
    deck_offset_y: i32,
    selected: usize,
    ring_col: Color,
    accent: Color,
) {
    let total = LOGO_PRESET_COUNT as i32;
    let span = (total - 1) * layout.swatch_step;
    let start_x = layout.swatch_cx - span / 2;
    let y = layout.swatch_y + deck_offset_y;
    let active = selected % LOGO_PRESET_COUNT;

    for i in 0..LOGO_PRESET_COUNT {
        let cx = start_x + (i as i32) * layout.swatch_step;
        let [r, g, b] = preset_swatch_rgb(i);
        let col = Color::rgb(r, g, b);
        if i == active {
            fill_circle_sdl(renderer, cx, y, layout.swatch_r + 3, accent);
            fill_circle_sdl(renderer, cx, y, layout.swatch_r + 1, ring_col);
            fill_circle_sdl(renderer, cx, y, layout.swatch_r - 1, col);
        } else {
            fill_circle_sdl(renderer, cx, y, layout.swatch_r, ring_col.with_alpha(95));
            fill_circle_sdl(renderer, cx, y, layout.swatch_r - 1, col);
        }
    }
}

fn draw_workbench_status_pill(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    g: &LayoutGeometry,
    theme: &Theme,
    layout: &PrinterDeckLayout,
    status: &str,
) {
    let clipped = text.truncate_to_width(status, g.hint_size, (g.width - g.pad_x * 4).max(140));
    let pill_w = text.measure_width(&clipped, g.hint_size) + 28;
    let line_h = text.line_height(g.hint_size);
    let pill_h = line_h + 12;
    let px = (g.width - pill_w) / 2;
    let py = (layout.slot_y - pill_h - 14).max(g.header_h + 40);
    fill_rounded_pill_sdl(
        renderer,
        px,
        py,
        pill_w,
        pill_h,
        9,
        theme.overlay_bg.with_alpha(230),
    );
    text.draw_ui_centered(
        renderer,
        &clipped,
        g.width / 2,
        py + (pill_h - line_h) / 2,
        g.hint_size,
        theme.text_primary,
    );
}

fn draw_workbench_title_picker_sheet(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    m: &UiMetrics,
    g: &LayoutGeometry,
    theme: &Theme,
    system_accent: Color,
    picker: &TitlePickerSheet<'_>,
) {
    renderer.fill_rect(
        SdlRect {
            x: 0,
            y: 0,
            w: m.width,
            h: m.height,
        },
        Color::rgba(0, 0, 0, 148),
    );

    let sheet_w = (m.width - m.pad_x * 2).clamp(280, 560);
    let sheet_h = (m.height - g.header_h - 80).clamp(200, 340);
    let sheet_x = (m.width - sheet_w) / 2;
    let sheet_y = g.header_h + (m.height - g.header_h - sheet_h) / 2 - 10;

    fill_rounded_pill_sdl(
        renderer,
        sheet_x,
        sheet_y,
        sheet_w,
        sheet_h,
        12,
        theme.overlay_bg.with_alpha(244),
    );

    let pad = 18;
    let title_h = text.line_height(g.sub_size);
    let header_title =
        text.truncate_to_width("Select ScreenScraper Title", g.sub_size, sheet_w - pad * 2);
    text.draw_ui(
        renderer,
        &header_title,
        sheet_x + pad,
        sheet_y + 14,
        g.sub_size,
        theme.text_primary,
    );

    let list_top = sheet_y + 14 + title_h + 12;
    let list_bottom = sheet_y + sheet_h - 14;
    let row_h = (text.line_height(g.sub_size) + 14).max(30);
    let max_rows = ((list_bottom - list_top) / row_h).max(1) as usize;

    let accent = theme.accent_override.unwrap_or(system_accent);
    let total = picker.candidates.len();
    let sel = picker.selected.min(total.saturating_sub(1));
    let start = sel
        .saturating_sub(max_rows / 2)
        .min(total.saturating_sub(max_rows));
    let end = (start + max_rows).min(total);

    for (row_offset, idx) in (start..end).enumerate() {
        let ry = list_top + (row_offset as i32) * row_h;
        let is_sel = idx == sel;
        if is_sel {
            fill_rounded_pill_sdl(
                renderer,
                sheet_x + pad - 6,
                ry,
                sheet_w - (pad - 6) * 2,
                row_h - 4,
                8,
                accent,
            );
        }
        let fg = if is_sel {
            contrast_text_for(accent)
        } else {
            theme.text_primary
        };
        let label = text.truncate_to_width(&picker.candidates[idx], g.sub_size, sheet_w - pad * 2);
        let text_h = text.line_height(g.sub_size);
        text.draw_ui(
            renderer,
            &label,
            sheet_x + pad,
            ry + ((row_h - 4) - text_h) / 2,
            g.sub_size,
            fg,
        );
    }
}

fn draw_workbench_error_card(
    renderer: &SdlRenderer,
    text: &mut TextEngine,
    g: &LayoutGeometry,
    theme: &Theme,
    system_accent: Color,
    err: &ErrorSheet<'_>,
) {
    let accent = theme.accent_override.unwrap_or(system_accent);
    let card_w = (g.width - g.pad_x * 2).clamp(260, 480);
    let max_text_w = card_w - 36;
    let lines = text.wrap_lines(err.detail, g.sub_size, max_text_w, 4);
    let title_h = text.line_height(g.title_size);
    let line_h = text.line_height(g.sub_size);
    let card_h = 24 + title_h + 10 + (lines.len() as i32) * (line_h + 4) + 18;
    let card_x = (g.width - card_w) / 2;
    let card_y = g.header_h + 62;

    fill_rounded_pill_sdl(
        renderer,
        card_x,
        card_y,
        card_w,
        card_h,
        12,
        theme.overlay_bg.with_alpha(238),
    );
    let clipped_title = text.truncate_to_width(err.title, g.title_size, max_text_w);
    text.draw_ui_centered(
        renderer,
        &clipped_title,
        g.width / 2,
        card_y + 18,
        g.title_size,
        accent,
    );
    let mut y = card_y + 18 + title_h + 10;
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

    #[test]
    fn renders_audio_output_icons_and_skips_none() {
        let fg = Color::rgb(220, 224, 232);
        assert_eq!(render_audio_icon_rgba(17, 14, AudioOutput::None, fg), None);

        let wired = render_audio_icon_rgba(17, 14, AudioOutput::WiredHeadphones, fg)
            .expect("wired headphones rasterize");
        assert_eq!(wired.len(), 17 * 14 * 4);
        assert!(wired.iter().skip(3).step_by(4).any(|&a| a > 200));

        let bt = render_audio_icon_rgba(20, 14, AudioOutput::BluetoothHeadphones, fg)
            .expect("bluetooth headphones rasterize");
        assert_eq!(bt.len(), 20 * 14 * 4);
        assert!(bt.iter().skip(3).step_by(4).any(|&a| a > 200));
    }

    #[test]
    fn clamshell_lid_and_disc_tilts_without_rotation_wobble() {
        use crate::config::AppearanceMode;
        use crate::theme::ThemeRegistry;

        let registry = ThemeRegistry::builtin_only();
        let theme = registry
            .get(registry.find_index("single-zen"))
            .resolved_for_appearance(AppearanceMode::Light);
        let g = LayoutGeometry::new(640, 480, theme.layout);
        let layout = clamshell_layout(&g, &theme, MediaShape::JewelCase).unwrap();

        assert_eq!(clamshell_lid_angle_deg(InsertPhase::Idle), 0.0);
        assert!(!console_led_active(
            InsertPhase::Idle,
            MediaShape::JewelCase
        ));
        assert!(console_led_active(
            InsertPhase::PreviewHold {
                kind: LaunchAnimKind::Disc,
                elapsed: 0.2,
                total: 0.45,
            },
            MediaShape::JewelCase
        ));

        for step in 0..=50 {
            let t = step as f32 / 50.0;
            let insert = InsertPhase::Inserting {
                kind: LaunchAnimKind::Disc,
                elapsed: t,
                total: 1.0,
                audio_stage: 0,
            };
            let pose = compute_clamshell_disc_anim_pose(insert, &layout, 240.0, 140.0).unwrap();
            assert_eq!(pose.disc_on_spindle, clamshell_disc_on_spindle(insert));
            if pose.disc_on_spindle {
                assert!((pose.disc_x_lerp - 1.0).abs() < 0.001);
            }
            if pose.disc_squash < 0.999 {
                assert_eq!(
                    pose.disc_rot_deg, 0.0,
                    "insert t={t} rotated while squashed"
                );
            }
            if t <= 0.16 {
                assert_eq!(clamshell_lid_angle_deg(insert), 0.0);
            }
            if (0.34..=0.72).contains(&t) {
                assert_eq!(clamshell_lid_angle_deg(insert), CLAMSHELL_OPEN_ANGLE_DEG);
            }
            if t >= 0.92 {
                assert_eq!(clamshell_lid_angle_deg(insert), 0.0);
                assert!(console_led_active(insert, MediaShape::JewelCase));
            }

            let eject = InsertPhase::Ejecting {
                kind: LaunchAnimKind::Disc,
                elapsed: t,
                total: 1.0,
                audio_stage: 0,
            };
            let ep = compute_clamshell_disc_anim_pose(eject, &layout, 240.0, 140.0).unwrap();
            assert_eq!(ep.disc_on_spindle, clamshell_disc_on_spindle(eject));
            if ep.disc_on_spindle {
                assert!((ep.disc_x_lerp - 1.0).abs() < 0.001);
            }
            if ep.cover_angle_deg < 118.0 {
                assert_eq!(ep.disc_lift_y, 0.0);
                assert_eq!(ep.disc_drop_y, 0.0);
                assert!((ep.disc_scale - 1.0).abs() < 0.001);
                assert_eq!(ep.disc_x_lerp, 0.0);
                assert!((ep.disc_squash - 1.0).abs() < 0.001);
            }
            if ep.disc_squash < 0.999 {
                assert_eq!(ep.disc_rot_deg, 0.0, "eject t={t} rotated while squashed");
            }
            if (0.16..=0.50).contains(&t) {
                assert_eq!(clamshell_lid_angle_deg(eject), CLAMSHELL_OPEN_ANGLE_DEG);
            }
            if t >= 0.68 {
                assert_eq!(clamshell_lid_angle_deg(eject), 0.0);
            }
        }
    }

    #[test]
    fn reorder_landing_well_expands_and_stays_above_editorial_rule() {
        use crate::config::AppearanceMode;
        use crate::theme::ThemeRegistry;

        let registry = ThemeRegistry::builtin_only();
        let std_dark = registry
            .get(registry.find_index("card-fan"))
            .resolved_for_appearance(AppearanceMode::Dark);
        let g_480 = LayoutGeometry::new(720, 480, std_dark.layout);
        let g_720 = LayoutGeometry::new(1280, 720, std_dark.layout);

        assert!(compute_reorder_landing_well(&g_480, &std_dark, 220.0, 0.0).is_none());

        let partial = compute_reorder_landing_well(&g_480, &std_dark, 220.0, 0.2).unwrap();
        let full = compute_reorder_landing_well(&g_480, &std_dark, 220.0, 1.0).unwrap();
        assert!(full.w > partial.w);
        assert_eq!(full.cx, g_480.width / 2);

        let full_720 = compute_reorder_landing_well(&g_720, &std_dark, 330.0, 1.0).unwrap();
        assert!(full_720.h > full.h);
        assert_eq!(full_720.cx, g_720.width / 2);

        let ink = registry
            .get(registry.find_index("editorial-ink"))
            .resolved_for_appearance(AppearanceMode::Light);
        let g_ink = LayoutGeometry::new(720, 480, ink.layout);
        let well_ink = compute_reorder_landing_well(&g_ink, &ink, 220.0, 1.0).unwrap();
        let rule_y = g_ink
            .rule_bottom_y
            .expect("editorial ink defines bottom rule");
        assert!(well_ink.y + well_ink.h < rule_y);
    }

    #[test]
    fn power_down_shutter_scales_and_closes_cleanly_for_exit_and_poweroff() {
        use crate::config::AppearanceMode;
        use crate::theme::ThemeRegistry;

        let registry = ThemeRegistry::builtin_only();
        let std_dark = registry
            .get(registry.find_index("card-fan"))
            .resolved_for_appearance(AppearanceMode::Dark);
        let ink_light = registry
            .get(registry.find_index("editorial-ink"))
            .resolved_for_appearance(AppearanceMode::Light);

        assert!(compute_power_down_shutter(0.0, 720, 480, &std_dark, false).is_none());

        let exit_mid = compute_power_down_shutter(0.5, 720, 480, &std_dark, false).unwrap();
        assert!(exit_mid.scale < 1.0);
        assert!(exit_mid.shutter_px > 0 && exit_mid.shutter_px < 120);
        assert!(exit_mid.dim_alpha > 0 && exit_mid.dim_alpha < 255);

        let ink_mid = compute_power_down_shutter(0.5, 720, 480, &ink_light, false).unwrap();
        assert_eq!(ink_mid.bar_color, ink_light.console_outline);

        let po_end = compute_power_down_shutter(1.0, 720, 480, &ink_light, true).unwrap();
        assert_eq!(po_end.dim_alpha, 255);
        assert!(po_end.shutter_px * 2 >= 480);
        assert_eq!(po_end.bar_color, Color::rgb(0, 0, 0));
    }

    #[test]
    fn toast_layout_stays_within_bottom_bounds_and_slides_up() {
        let metrics = UiMetrics::from_size(720, 480);

        let entry = compute_toast_layout(&metrics, 180, 18, 0.0);
        let settled = compute_toast_layout(&metrics, 180, 18, 1.0);
        assert!(entry.y > settled.y);
        assert_eq!(settled.y + settled.h, 480 - TOAST_BOTTOM_MARGIN_PX);
        assert!(settled.x >= metrics.pad_x);
        assert!(settled.x + settled.w <= metrics.width - metrics.pad_x);
    }

    #[test]
    fn compute_list_window_only_covers_visible_slice_for_large_lists() {
        assert_eq!(compute_list_window(0, 0, 10), 0..0);
        let mid = compute_list_window(3500, 1750, 9);
        assert_eq!(mid.len(), 9);
        assert!(mid.contains(&1750));
        let end = compute_list_window(3500, 3499, 9);
        assert_eq!(end, 3491..3500);
    }

    #[test]
    fn remove_card_transform_shrinks_and_fades_cleanly() {
        let start = compute_remove_card_transform(0.0);
        assert_eq!(start.scale, 1.0);
        assert_eq!(start.y_offset, 0.0);
        assert_eq!(start.alpha, 1.0);
        assert_eq!(start.shadow_alpha, 1.0);
        assert_eq!(start.caption_alpha, 1.0);
        assert_eq!(start.neighbor_nudge_px, 0.0);

        let mid = compute_remove_card_transform(0.5);
        assert!(mid.scale > REMOVE_MIN_SCALE && mid.scale < 1.0);
        assert!(mid.y_offset < 0.0 && mid.y_offset > -REMOVE_UPWARD_DRIFT_PX);
        assert!(mid.alpha > 0.0 && mid.alpha < 1.0);
        assert!(mid.shadow_alpha > 0.0 && mid.shadow_alpha < 1.0);
        assert!(mid.caption_alpha > 0.0 && mid.caption_alpha < 1.0);
        assert!(mid.neighbor_nudge_px > 0.0 && mid.neighbor_nudge_px < REMOVE_NEIGHBOR_NUDGE_PX);

        let end = compute_remove_card_transform(1.0);
        assert!((end.scale - 0.44).abs() < 1e-5);
        assert!((end.y_offset - (-10.0)).abs() < 1e-5);
        assert_eq!(end.alpha, 0.0);
        assert_eq!(end.shadow_alpha, 0.0);
        assert_eq!(end.caption_alpha, 0.0);
        assert!((end.neighbor_nudge_px - 18.0).abs() < 1e-5);
    }

    #[test]
    fn remove_settle_poses_are_continuous_with_hold_and_idle() {
        use crate::config::AppearanceMode;
        use crate::preview::build_preview_library;
        use crate::theme::ThemeRegistry;

        let registry = ThemeRegistry::builtin_only();
        let theme = registry
            .get(registry.find_index("card-fan"))
            .resolved_for_appearance(AppearanceMode::Dark);
        let g = LayoutGeometry::new(720, 480, theme.layout);
        let center_x = g.width as f32 * 0.5;

        let full_games: Vec<GameEntry> =
            build_preview_library().games.into_iter().take(4).collect();
        let removed = &full_games[1];
        let removed_style = MediaStyle::for_game(removed);
        let removed_width_factor =
            removed_style.shape.relative_scale() * removed_style.aspect_ratio;

        // Pre-removal end frame (remove_progress == 1.0) on index 1 of [A, B, C, D]
        let pre_poses = compute_idle_carousel_poses(&g, &full_games, 1, 1.0, 0.0, &theme);
        let nudge = compute_remove_card_transform(1.0).neighbor_nudge_px;
        let pre_a = pre_poses.iter().find(|p| p.slot == 0).unwrap();
        let pre_c = pre_poses.iter().find(|p| p.slot == 2).unwrap();
        let pre_a_nudged_cx = pre_a.cx + (center_x - pre_a.cx).signum() * nudge;
        let pre_c_nudged_cx = pre_c.cx + (center_x - pre_c.cx).signum() * nudge;

        let mut remaining_games = full_games.clone();
        remaining_games.remove(1); // [A, C, D], focused_idx = 1 (C)

        let settle_start = RemoveSettleView {
            remaining: 1.0,
            direction: 1.0,
            removed_width_factor,
        };
        let post_start = compute_carousel_poses_with_settle(
            &g,
            &remaining_games,
            1,
            1.0,
            0.0,
            &theme,
            settle_start,
        );
        let post_a = post_start.iter().find(|p| p.slot == 0).unwrap();
        let post_c = post_start.iter().find(|p| p.slot == 1).unwrap();

        assert!((post_a.cx - pre_a_nudged_cx).abs() < 0.5);
        assert!((post_a.draw_w - pre_a.draw_w).abs() < 0.5);
        assert!((post_a.draw_h - pre_a.draw_h).abs() < 0.5);
        assert!((post_a.angle_deg - pre_a.angle_deg).abs() < 0.1);
        assert!((post_a.bottom_y - pre_a.bottom_y).abs() < 0.5);

        assert!((post_c.cx - pre_c_nudged_cx).abs() < 0.5);
        assert!((post_c.draw_w - pre_c.draw_w).abs() < 0.5);
        assert!((post_c.draw_h - pre_c.draw_h).abs() < 0.5);
        assert!((post_c.angle_deg - pre_c.angle_deg).abs() < 0.1);
        assert!((post_c.bottom_y - pre_c.bottom_y).abs() < 0.5);

        let settle_end = RemoveSettleView {
            remaining: 0.0,
            direction: 1.0,
            removed_width_factor,
        };
        let post_end = compute_carousel_poses_with_settle(
            &g,
            &remaining_games,
            1,
            1.0,
            0.0,
            &theme,
            settle_end,
        );
        let idle_after = compute_idle_carousel_poses(&g, &remaining_games, 1, 1.0, 0.0, &theme);
        assert_eq!(post_end.len(), idle_after.len());
        for (a, b) in post_end.iter().zip(idle_after.iter()) {
            assert_eq!(a.slot, b.slot);
            assert!((a.cx - b.cx).abs() < 0.01);
            assert!((a.draw_w - b.draw_w).abs() < 0.01);
        }

        // Removing the last game (direction = -1.0) glides previous neighbor smoothly from left
        let settle_last = RemoveSettleView {
            remaining: 1.0,
            direction: -1.0,
            removed_width_factor,
        };
        let post_last = compute_carousel_poses_with_settle(
            &g,
            &remaining_games,
            2,
            2.0,
            0.0,
            &theme,
            settle_last,
        );
        let last_focus = post_last.iter().find(|p| p.is_focused).unwrap();
        assert!(last_focus.cx < center_x);

        // Reducing 2 games down to 1 game (new_len == 1) glides single card to center_x
        let single_game = vec![full_games[1].clone()];
        let settle_single = RemoveSettleView {
            remaining: 1.0,
            direction: 1.0,
            removed_width_factor,
        };
        let post_single = compute_carousel_poses_with_settle(
            &g,
            &single_game,
            0,
            0.0,
            0.0,
            &theme,
            settle_single,
        );
        assert_eq!(post_single.len(), 1);
        assert!(post_single[0].cx > center_x);
        let post_single_done = compute_carousel_poses_with_settle(
            &g,
            &single_game,
            0,
            0.0,
            0.0,
            &theme,
            RemoveSettleView::default(),
        );
        assert!((post_single_done[0].cx - center_x).abs() < 0.01);
    }

    #[test]
    fn format_clock_time_handles_12h_and_24h_boundaries() {
        assert_eq!(format_clock_time(0, 0, true), "00:00");
        assert_eq!(format_clock_time(0, 0, false), "12:00 AM");
        assert_eq!(format_clock_time(0, 5, false), "12:05 AM");
        assert_eq!(format_clock_time(9, 30, true), "09:30");
        assert_eq!(format_clock_time(9, 30, false), "9:30 AM");
        assert_eq!(format_clock_time(11, 59, false), "11:59 AM");
        assert_eq!(format_clock_time(12, 0, true), "12:00");
        assert_eq!(format_clock_time(12, 0, false), "12:00 PM");
        assert_eq!(format_clock_time(13, 5, true), "13:05");
        assert_eq!(format_clock_time(13, 5, false), "1:05 PM");
        assert_eq!(format_clock_time(23, 59, true), "23:59");
        assert_eq!(format_clock_time(23, 59, false), "11:59 PM");

        let status = SystemStatus {
            time_str: format_clock_time(14, 5, false),
            battery_pct: Some(84),
            charging: false,
            wifi: WifiStatus::Disconnected,
            audio_output: AudioOutput::None,
        };
        assert_eq!(status.format_label(), "2:05 PM  84%");
    }
}
