use crate::sdl::Color;

#[derive(Clone, Debug)]
pub struct Spring {
    pub pos: f32,
    pub vel: f32,
    pub target: f32,
    pub stiffness: f32,
    pub damping: f32,
}

impl Spring {
    pub fn new(initial: f32, stiffness: f32, damping: f32) -> Self {
        Self {
            pos: initial,
            vel: 0.0,
            target: initial,
            stiffness,
            damping,
        }
    }

    pub fn snap(&mut self, value: f32) {
        self.pos = value;
        self.target = value;
        self.vel = 0.0;
    }

    pub fn step(&mut self, dt: f32) {
        let clamped_dt = dt.clamp(0.001, 0.05);
        let force = (self.target - self.pos) * self.stiffness;
        let accel = force - self.vel * self.damping;
        self.vel += accel * clamped_dt;
        self.pos += self.vel * clamped_dt;
        if (self.target - self.pos).abs() < 0.0005 && self.vel.abs() < 0.001 {
            self.pos = self.target;
            self.vel = 0.0;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchAnimKind {
    Cartridge,
    Disc,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InsertPhase {
    Idle,
    Inserting {
        kind: LaunchAnimKind,
        elapsed: f32,
        total: f32,
        audio_stage: u8,
    },
    PreviewHold {
        kind: LaunchAnimKind,
        elapsed: f32,
        total: f32,
    },
    Ejecting {
        kind: LaunchAnimKind,
        elapsed: f32,
        total: f32,
        audio_stage: u8,
    },
}

impl InsertPhase {
    pub fn is_busy(self) -> bool {
        !matches!(self, Self::Idle)
    }
}

const TOAST_DURATION_SECS: f32 = 2.0;
const TOAST_SLIDE_IN_SECS: f32 = 0.14;
const TOAST_FADE_OUT_SECS: f32 = 0.32;

#[derive(Clone, Debug)]
pub struct ToastState {
    pub text: String,
    pub timer: f32,
    elapsed: f32,
}

impl Default for ToastState {
    fn default() -> Self {
        Self::new()
    }
}

impl ToastState {
    pub fn new() -> Self {
        Self {
            text: String::new(),
            timer: 0.0,
            elapsed: 0.0,
        }
    }

    pub fn show(&mut self, msg: impl Into<String>) {
        self.text = msg.into();
        self.timer = TOAST_DURATION_SECS;
        self.elapsed = 0.0;
    }

    pub fn step(&mut self, dt: f32) {
        if self.timer > 0.0 {
            self.timer = (self.timer - dt).max(0.0);
            self.elapsed += dt;
        }
    }

    fn envelope(&self) -> f32 {
        if self.timer <= 0.0 {
            return 0.0;
        }
        let fade_in = if TOAST_SLIDE_IN_SECS <= 0.0 {
            1.0
        } else {
            ease_out_cubic((self.elapsed / TOAST_SLIDE_IN_SECS).clamp(0.0, 1.0))
        };
        let fade_out = (self.timer / TOAST_FADE_OUT_SECS).clamp(0.0, 1.0);
        fade_in.min(fade_out)
    }

    pub fn alpha(&self) -> u8 {
        (self.envelope() * 255.0).round().clamp(0.0, 255.0) as u8
    }

    pub fn slide(&self) -> f32 {
        self.envelope()
    }
}

pub const BACKDROP_CROSSFADE_DURATION_S: f32 = 0.28;

#[derive(Clone, Debug)]
pub struct BackdropBlend {
    pub prev_bg: Color,
    pub prev_accent: Color,
    pub target_bg: Color,
    pub target_accent: Color,
    pub progress: f32,
}

impl BackdropBlend {
    pub fn new(initial_bg: Color, initial_accent: Color) -> Self {
        Self {
            prev_bg: initial_bg,
            prev_accent: initial_accent,
            target_bg: initial_bg,
            target_accent: initial_accent,
            progress: 1.0,
        }
    }

    pub fn set_target(&mut self, bg: Color, accent: Color) {
        if bg == self.target_bg && accent == self.target_accent {
            return;
        }
        if self.progress >= 0.5 {
            self.prev_bg = self.target_bg;
            self.prev_accent = self.target_accent;
        }
        self.target_bg = bg;
        self.target_accent = accent;
        self.progress = 0.0;
    }

    pub fn step(&mut self, dt: f32) {
        if self.progress < 1.0 {
            self.progress = (self.progress + dt / BACKDROP_CROSSFADE_DURATION_S).clamp(0.0, 1.0);
        }
    }

    pub fn prev_overlay_alpha(&self) -> u8 {
        ((1.0 - ease_out_cubic(self.progress)) * 255.0)
            .round()
            .clamp(0.0, 255.0) as u8
    }
}

pub const BOOT_FADE_IN_SECS: f32 = 0.35;
pub const WAKE_FADE_IN_SECS: f32 = 0.22;
pub const POWEROFF_FADE_OUT_SECS: f32 = 0.55;
pub const POWEROFF_HOLD_CONTINUE_SECS: f32 = 0.42;
pub const POWEROFF_BLACK_HOLD_SECS: f32 = 0.12;
pub const POWER_HOLD_COMMIT_PROGRESS: f32 = 0.68;
const POWER_HOLD_DRAIN_RATE: f32 = 3.5;

pub fn step_power_hold_visual(current: f32, raw_hold_progress: f32, dt: f32) -> f32 {
    let target = raw_hold_progress.clamp(0.0, 1.0) * POWER_HOLD_COMMIT_PROGRESS;
    if target > current {
        target
    } else {
        (current - dt * POWER_HOLD_DRAIN_RATE).max(target)
    }
}

pub const EXIT_HOLD_SECS: f32 = 0.75;
pub const EXIT_TAP_PULSE_SECS: f32 = 0.24;
const EXIT_TAP_PEAK_PROGRESS: f32 = 0.16;
const EXIT_HOLD_DRAIN_RATE: f32 = 3.5;

pub const REMOVE_HOLD_SECS: f32 = 0.78;
pub const REMOVE_TAP_PULSE_SECS: f32 = 0.24;
const REMOVE_TAP_PEAK_PROGRESS: f32 = 0.18;
const REMOVE_HOLD_DRAIN_RATE: f32 = 3.5;
pub const REMOVE_SETTLE_SECS: f32 = 0.44;
pub const REMOVE_CAPTION_FADE_DELAY_FRAC: f32 = 0.22;

pub const REORDER_HOLD_SECS: f32 = 0.38;
pub const REORDER_PRE_LIFT_DELAY_SECS: f32 = 0.08;
pub const REORDER_LIFT_IN_SECS: f32 = 0.16;
pub const REORDER_LIFT_OUT_SECS: f32 = 0.14;
pub const REORDER_SWAP_SLIDE_SECS: f32 = 0.18;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExitHoldState {
    armed: bool,
    hold_elapsed: f32,
    tap_pulse_elapsed: f32,
    tap_pulse_active: bool,
}

impl ExitHoldState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.armed = false;
        self.hold_elapsed = 0.0;
        self.tap_pulse_elapsed = 0.0;
        self.tap_pulse_active = false;
    }

    pub fn cancel_hold(&mut self) {
        self.armed = false;
        self.hold_elapsed = 0.0;
    }

    pub fn on_press(&mut self) {
        self.armed = true;
        self.hold_elapsed = 0.0;
        self.tap_pulse_elapsed = 0.0;
        self.tap_pulse_active = true;
    }

    pub fn step(&mut self, back_held: bool, dt: f32) -> bool {
        if self.tap_pulse_active {
            self.tap_pulse_elapsed += dt;
            if self.tap_pulse_elapsed >= EXIT_TAP_PULSE_SECS {
                self.tap_pulse_active = false;
            }
        }

        if self.armed && back_held {
            self.hold_elapsed = (self.hold_elapsed + dt).min(EXIT_HOLD_SECS);
            self.hold_elapsed >= EXIT_HOLD_SECS
        } else {
            self.armed = false;
            self.hold_elapsed = (self.hold_elapsed - dt * EXIT_HOLD_DRAIN_RATE).max(0.0);
            false
        }
    }

    pub fn progress(&self) -> f32 {
        (self.hold_elapsed / EXIT_HOLD_SECS).clamp(0.0, 1.0)
    }

    fn tap_recoil(&self) -> f32 {
        if !self.tap_pulse_active || EXIT_TAP_PULSE_SECS <= 0.0 {
            return 0.0;
        }
        let frac = (self.tap_pulse_elapsed / EXIT_TAP_PULSE_SECS).clamp(0.0, 1.0);
        (frac * std::f32::consts::PI).sin() * EXIT_TAP_PEAK_PROGRESS
    }

    pub fn visual_progress(&self) -> f32 {
        self.progress().max(self.tap_recoil())
    }

    pub fn is_visible(&self) -> bool {
        self.visual_progress() > 0.005
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RemoveHoldState {
    armed: bool,
    hold_elapsed: f32,
    tap_pulse_elapsed: f32,
    tap_pulse_active: bool,
}

impl RemoveHoldState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.armed = false;
        self.hold_elapsed = 0.0;
        self.tap_pulse_elapsed = 0.0;
        self.tap_pulse_active = false;
    }

    pub fn cancel_hold(&mut self) {
        self.armed = false;
        self.hold_elapsed = 0.0;
    }

    pub fn on_press(&mut self) {
        self.armed = true;
        self.hold_elapsed = 0.0;
        self.tap_pulse_elapsed = 0.0;
        self.tap_pulse_active = true;
    }

    pub fn step(&mut self, remove_held: bool, dt: f32) -> bool {
        if self.tap_pulse_active {
            self.tap_pulse_elapsed += dt;
            if self.tap_pulse_elapsed >= REMOVE_TAP_PULSE_SECS {
                self.tap_pulse_active = false;
            }
        }

        if self.armed && remove_held {
            self.hold_elapsed = (self.hold_elapsed + dt).min(REMOVE_HOLD_SECS);
            self.hold_elapsed >= REMOVE_HOLD_SECS
        } else {
            self.armed = false;
            self.hold_elapsed = (self.hold_elapsed - dt * REMOVE_HOLD_DRAIN_RATE).max(0.0);
            false
        }
    }

    pub fn progress(&self) -> f32 {
        (self.hold_elapsed / REMOVE_HOLD_SECS).clamp(0.0, 1.0)
    }

    fn tap_recoil(&self) -> f32 {
        if !self.tap_pulse_active || REMOVE_TAP_PULSE_SECS <= 0.0 {
            return 0.0;
        }
        let frac = (self.tap_pulse_elapsed / REMOVE_TAP_PULSE_SECS).clamp(0.0, 1.0);
        (frac * std::f32::consts::PI).sin() * REMOVE_TAP_PEAK_PROGRESS
    }

    pub fn visual_progress(&self) -> f32 {
        self.progress().max(self.tap_recoil())
    }

    pub fn is_active(&self) -> bool {
        self.visual_progress() > 0.005
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RemoveSettleAnim {
    active: bool,
    elapsed: f32,
    direction: f32,
    removed_width_factor: f32,
}

impl RemoveSettleAnim {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn start(&mut self, old_idx: usize, new_len: usize, removed_width_factor: f32) {
        if new_len == 0 {
            self.clear();
            return;
        }
        self.active = true;
        self.elapsed = 0.0;
        self.direction = if old_idx < new_len { 1.0 } else { -1.0 };
        self.removed_width_factor = removed_width_factor.max(0.1);
    }

    pub fn clear(&mut self) {
        self.active = false;
        self.elapsed = 0.0;
        self.direction = 0.0;
        self.removed_width_factor = 0.0;
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn step(&mut self, dt: f32) {
        if !self.active {
            return;
        }
        self.elapsed += dt;
        if self.elapsed >= REMOVE_SETTLE_SECS {
            self.clear();
        }
    }

    pub fn remaining(&self) -> f32 {
        if !self.active {
            return 0.0;
        }
        let t = (self.elapsed / REMOVE_SETTLE_SECS).clamp(0.0, 1.0);
        (1.0 - ease_in_out_cubic(t)).clamp(0.0, 1.0)
    }

    pub fn direction(&self) -> f32 {
        self.direction
    }

    pub fn removed_width_factor(&self) -> f32 {
        self.removed_width_factor
    }

    pub fn caption_alpha(&self) -> f32 {
        if !self.active {
            return 1.0;
        }
        let t = (self.elapsed / REMOVE_SETTLE_SECS).clamp(0.0, 1.0);
        let span = (1.0 - REMOVE_CAPTION_FADE_DELAY_FRAC).max(0.001);
        ease_out_cubic(((t - REMOVE_CAPTION_FADE_DELAY_FRAC) / span).clamp(0.0, 1.0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfirmHoldOutcome {
    None,
    Launch,
    EnterReorder,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShelfConfirmState {
    armed: bool,
    held_elapsed: f32,
}

impl ShelfConfirmState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.armed = false;
        self.held_elapsed = 0.0;
    }

    pub fn is_armed(&self) -> bool {
        self.armed
    }

    pub fn on_press(&mut self) {
        self.armed = true;
        self.held_elapsed = 0.0;
    }

    pub fn step(&mut self, confirm_held: bool, dt: f32) -> ConfirmHoldOutcome {
        if !self.armed {
            return ConfirmHoldOutcome::None;
        }
        if !confirm_held {
            self.reset();
            return ConfirmHoldOutcome::Launch;
        }
        self.held_elapsed += dt;
        if self.held_elapsed >= REORDER_HOLD_SECS {
            self.reset();
            return ConfirmHoldOutcome::EnterReorder;
        }
        ConfirmHoldOutcome::None
    }

    pub fn pre_lift_progress(&self) -> f32 {
        if !self.armed || self.held_elapsed <= REORDER_PRE_LIFT_DELAY_SECS {
            return 0.0;
        }
        let span = (REORDER_HOLD_SECS - REORDER_PRE_LIFT_DELAY_SECS).max(0.001);
        ease_out_cubic(((self.held_elapsed - REORDER_PRE_LIFT_DELAY_SECS) / span).clamp(0.0, 1.0))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShelfReorderAnim {
    lift: f32,
    displaced_slot: Option<isize>,
    displaced_dir: f32,
    swap_elapsed: f32,
}

impl ShelfReorderAnim {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn trigger_swap(&mut self, displaced_slot: isize, move_delta: isize) {
        self.displaced_slot = Some(displaced_slot);
        self.displaced_dir = move_delta.signum() as f32;
        self.swap_elapsed = 0.0;
    }

    pub fn clear_swap(&mut self) {
        self.displaced_slot = None;
        self.swap_elapsed = REORDER_SWAP_SLIDE_SECS;
    }

    pub fn step(&mut self, active: bool, dt: f32) {
        if active {
            self.lift = (self.lift + dt / REORDER_LIFT_IN_SECS).min(1.0);
        } else {
            self.lift = (self.lift - dt / REORDER_LIFT_OUT_SECS).max(0.0);
        }
        if self.displaced_slot.is_some() {
            self.swap_elapsed += dt;
            if self.swap_elapsed >= REORDER_SWAP_SLIDE_SECS {
                self.displaced_slot = None;
            }
        }
    }

    pub fn lift_progress(&self) -> f32 {
        ease_out_cubic(self.lift)
    }

    pub fn displaced_slot_offset(&self) -> (Option<isize>, f32) {
        let Some(slot) = self.displaced_slot else {
            return (None, 0.0);
        };
        let t = (self.swap_elapsed / REORDER_SWAP_SLIDE_SECS).clamp(0.0, 1.0);
        (Some(slot), self.displaced_dir * (1.0 - ease_out_cubic(t)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScreenFade {
    None,
    FadeIn {
        elapsed: f32,
        total: f32,
    },
    PowerOff {
        elapsed: f32,
        fade_duration: f32,
        hold_duration: f32,
        start_progress: f32,
    },
}

fn power_off_frac(elapsed: f32, fade_duration: f32, start_progress: f32) -> f32 {
    if fade_duration <= 0.0 {
        return 1.0;
    }
    let start = start_progress.clamp(0.0, 0.95);
    let t = (elapsed / fade_duration).clamp(0.0, 1.0);
    let eased = if start > 0.01 {
        ease_out_cubic(t)
    } else {
        ease_in_out_cubic(t)
    };
    (start + (1.0 - start) * eased).clamp(0.0, 1.0)
}

impl ScreenFade {
    pub fn boot_fade_in() -> Self {
        Self::FadeIn {
            elapsed: 0.0,
            total: BOOT_FADE_IN_SECS,
        }
    }

    pub fn wake_fade_in() -> Self {
        Self::FadeIn {
            elapsed: 0.0,
            total: WAKE_FADE_IN_SECS,
        }
    }

    pub fn power_off() -> Self {
        Self::power_off_from(0.0)
    }

    pub fn power_off_from(start_progress: f32) -> Self {
        let start = start_progress.clamp(0.0, 0.95);
        Self::PowerOff {
            elapsed: 0.0,
            fade_duration: if start > 0.01 {
                POWEROFF_HOLD_CONTINUE_SECS
            } else {
                POWEROFF_FADE_OUT_SECS
            },
            hold_duration: POWEROFF_BLACK_HOLD_SECS,
            start_progress: start,
        }
    }

    pub fn is_powering_off(self) -> bool {
        matches!(self, Self::PowerOff { .. })
    }

    pub fn power_off_progress(self) -> Option<f32> {
        match self {
            Self::PowerOff {
                elapsed,
                fade_duration,
                start_progress,
                ..
            } => Some(power_off_frac(elapsed, fade_duration, start_progress)),
            Self::None | Self::FadeIn { .. } => None,
        }
    }

    pub fn step(&mut self, dt: f32) -> bool {
        match self {
            Self::None => false,
            Self::FadeIn { elapsed, total } => {
                *elapsed += dt;
                if *elapsed >= *total {
                    *self = Self::None;
                }
                false
            }
            Self::PowerOff {
                elapsed,
                fade_duration,
                hold_duration,
                ..
            } => {
                *elapsed += dt;
                *elapsed >= *fade_duration + *hold_duration
            }
        }
    }

    pub fn overlay_alpha(self) -> u8 {
        match self {
            Self::None => 0,
            Self::FadeIn { elapsed, total } => {
                if total <= 0.0 {
                    return 0;
                }
                let progress = ease_out_cubic(elapsed / total);
                ((1.0 - progress) * 255.0).round().clamp(0.0, 255.0) as u8
            }
            Self::PowerOff {
                elapsed,
                fade_duration,
                start_progress,
                ..
            } => {
                let progress = power_off_frac(elapsed, fade_duration, start_progress);
                (progress * 255.0).round().clamp(0.0, 255.0) as u8
            }
        }
    }
}

pub const PRINTER_ENTER_SECS: f32 = 0.42;
pub const PRINTER_EXIT_SECS: f32 = 0.38;
pub const PRINTER_FEED_PRINT_SECS: f32 = 0.48;
pub const PRINT_PEEL_END_S: f32 = 0.14;
pub const PRINT_APPLY_END_S: f32 = 0.56;
pub const PRINT_STAMP_BOUNCE_S: f32 = 0.26;
pub const PRINT_ADMIRE_END_S: f32 = 0.98;
pub const CASE_TRANSITION_SECS: f32 = 0.46;
pub const CASE_OPEN_HINGE_FRAC: f32 = 0.56;

const FEED_PRINT_STEP_COUNT: f32 = 6.0;

pub fn stepped_thermal_feed(elapsed: f32) -> f32 {
    let t = (elapsed / PRINTER_FEED_PRINT_SECS).clamp(0.0, 1.0);
    let step_t = t * FEED_PRINT_STEP_COUNT;
    let step_idx = step_t.floor();
    let step_frac = ease_out_cubic(step_t - step_idx);
    ((step_idx + step_frac) / FEED_PRINT_STEP_COUNT).clamp(0.0, 1.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostPrintAction {
    StayActive,
    OpenCaseForDisc,
    CloseCaseAndExit,
    ExitToShelf,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PrinterBenchPhase {
    Entering {
        elapsed: f32,
        total: f32,
    },
    Active,
    CaseTransition {
        opening: bool,
        elapsed: f32,
        total: f32,
        audio_stage: u8,
        exit_after: bool,
    },
    Printing {
        elapsed: f32,
        audio_stage: u8,
        stamped: bool,
        post_action: PostPrintAction,
    },
    Exiting {
        elapsed: f32,
        total: f32,
    },
}

impl PrinterBenchPhase {
    pub fn entering() -> Self {
        Self::Entering {
            elapsed: 0.0,
            total: PRINTER_ENTER_SECS,
        }
    }

    pub fn case_transition(opening: bool, exit_after: bool) -> Self {
        Self::CaseTransition {
            opening,
            elapsed: 0.0,
            total: CASE_TRANSITION_SECS,
            audio_stage: 0,
            exit_after,
        }
    }

    pub fn printing(post_action: PostPrintAction) -> Self {
        Self::Printing {
            elapsed: 0.0,
            audio_stage: 0,
            stamped: false,
            post_action,
        }
    }

    pub fn exiting() -> Self {
        Self::Exiting {
            elapsed: 0.0,
            total: PRINTER_EXIT_SECS,
        }
    }

    pub fn workbench_progress(self) -> f32 {
        match self {
            Self::Entering { elapsed, total } => {
                if total <= 0.0 {
                    1.0
                } else {
                    ease_in_out_cubic(elapsed / total)
                }
            }
            Self::Active | Self::CaseTransition { .. } | Self::Printing { .. } => 1.0,
            Self::Exiting { elapsed, total } => {
                if total <= 0.0 {
                    0.0
                } else {
                    1.0 - ease_in_out_cubic(elapsed / total)
                }
            }
        }
    }

    pub fn is_case_transition(self) -> bool {
        matches!(self, Self::CaseTransition { .. })
    }

    pub fn case_open_progress(self, tab_is_disc: bool) -> f32 {
        match self {
            Self::CaseTransition {
                opening,
                elapsed,
                total,
                ..
            } => {
                let u = if total <= 0.0 {
                    1.0
                } else {
                    (elapsed / total).clamp(0.0, 1.0)
                };
                if opening {
                    u
                } else {
                    1.0 - u
                }
            }
            Self::Entering { .. } | Self::Exiting { .. } => 0.0,
            Self::Active | Self::Printing { .. } => {
                if tab_is_disc {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }

    pub fn peel_progress(self) -> Option<f32> {
        let Self::Printing { elapsed, .. } = self else {
            return None;
        };
        if elapsed > PRINT_PEEL_END_S {
            return None;
        }
        Some((elapsed / PRINT_PEEL_END_S).clamp(0.0, 1.0))
    }

    pub fn snip_flash(self) -> f32 {
        let Self::Printing { elapsed, .. } = self else {
            return 0.0;
        };
        if elapsed > PRINT_PEEL_END_S {
            return 0.0;
        }
        let u = (elapsed / PRINT_PEEL_END_S).clamp(0.0, 1.0);
        (u * std::f32::consts::PI).sin().clamp(0.0, 1.0)
    }

    pub fn apply_progress(self) -> Option<f32> {
        let Self::Printing { elapsed, .. } = self else {
            return None;
        };
        if elapsed <= PRINT_PEEL_END_S || elapsed > PRINT_APPLY_END_S {
            return None;
        }
        Some(
            ((elapsed - PRINT_PEEL_END_S) / (PRINT_APPLY_END_S - PRINT_PEEL_END_S)).clamp(0.0, 1.0),
        )
    }

    pub fn stamp_thump_scale(self) -> f32 {
        let Self::Printing {
            elapsed, stamped, ..
        } = self
        else {
            return 1.0;
        };
        if !stamped || elapsed < PRINT_APPLY_END_S {
            return 1.0;
        }
        let since = elapsed - PRINT_APPLY_END_S;
        if since >= PRINT_STAMP_BOUNCE_S {
            return 1.0;
        }
        let u = since / PRINT_STAMP_BOUNCE_S;
        1.0 + 0.055 * (u * std::f32::consts::PI).sin() * (1.0 - u * 0.4)
    }

    pub fn is_printing(self) -> bool {
        matches!(self, Self::Printing { .. })
    }

    pub fn fast_skip_admire(self) -> Option<PostPrintAction> {
        let Self::Printing {
            stamped,
            post_action,
            ..
        } = self
        else {
            return None;
        };
        stamped.then_some(post_action)
    }
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

pub fn ease_in_cubic(t: f32) -> f32 {
    let u = t.clamp(0.0, 1.0);
    u * u * u
}

pub fn ease_in_out_cubic(t: f32) -> f32 {
    let u = t.clamp(0.0, 1.0);
    if u < 0.5 {
        4.0 * u * u * u
    } else {
        1.0 - (-2.0 * u + 2.0).powi(3) * 0.5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toast_state_slides_in_holds_and_fades_out() {
        let mut toast = ToastState::new();
        assert_eq!(toast.alpha(), 0);
        assert_eq!(toast.slide(), 0.0);

        toast.show("Connect to WiFi to open Label Printer");
        assert_eq!(toast.alpha(), 0);
        toast.step(TOAST_SLIDE_IN_SECS * 0.5);
        assert!(toast.alpha() > 0 && toast.alpha() < 255);
        assert!(toast.slide() > 0.0 && toast.slide() < 1.0);

        toast.step(TOAST_SLIDE_IN_SECS);
        assert_eq!(toast.alpha(), 255);
        assert_eq!(toast.slide(), 1.0);

        toast.step(TOAST_DURATION_SECS - TOAST_SLIDE_IN_SECS - TOAST_FADE_OUT_SECS * 0.5);
        assert!(toast.alpha() > 0 && toast.alpha() < 255);

        toast.step(TOAST_FADE_OUT_SECS);
        assert_eq!(toast.alpha(), 0);
        assert_eq!(toast.slide(), 0.0);
    }

    #[test]
    fn boot_fade_in_clears_from_black() {
        let mut fade = ScreenFade::boot_fade_in();
        assert_eq!(fade.overlay_alpha(), 255);
        assert!(!fade.step(BOOT_FADE_IN_SECS * 0.5));
        let mid = fade.overlay_alpha();
        assert!(mid > 0 && mid < 255);
        assert!(!fade.step(BOOT_FADE_IN_SECS));
        assert_eq!(fade, ScreenFade::None);
        assert_eq!(fade.overlay_alpha(), 0);
    }

    #[test]
    fn power_off_fades_to_black_then_holds_before_finishing() {
        let mut fade = ScreenFade::power_off();
        assert!(fade.is_powering_off());
        assert_eq!(fade.overlay_alpha(), 0);
        assert_eq!(fade.power_off_progress(), Some(0.0));
        assert!(!fade.step(POWEROFF_FADE_OUT_SECS * 0.5));
        let mid = fade.power_off_progress().unwrap();
        assert!(mid > 0.0 && mid < 1.0);
        assert!(!fade.step(POWEROFF_FADE_OUT_SECS * 0.5));
        assert_eq!(fade.overlay_alpha(), 255);
        assert_eq!(fade.power_off_progress(), Some(1.0));
        assert!(!fade.step(POWEROFF_BLACK_HOLD_SECS * 0.5));
        assert_eq!(fade.overlay_alpha(), 255);
        assert!(fade.step(POWEROFF_BLACK_HOLD_SECS));
    }

    #[test]
    fn power_off_from_continues_smoothly_without_jumping_back() {
        let mut fade = ScreenFade::power_off_from(POWER_HOLD_COMMIT_PROGRESS);
        assert!((fade.power_off_progress().unwrap() - POWER_HOLD_COMMIT_PROGRESS).abs() < 0.001);
        assert!(!fade.step(POWEROFF_HOLD_CONTINUE_SECS * 0.5));
        let mid = fade.power_off_progress().unwrap();
        assert!(mid > POWER_HOLD_COMMIT_PROGRESS && mid < 1.0);
        assert!(!fade.step(POWEROFF_HOLD_CONTINUE_SECS * 0.5));
        assert_eq!(fade.power_off_progress(), Some(1.0));
        assert!(fade.step(POWEROFF_BLACK_HOLD_SECS));
    }

    #[test]
    fn step_power_hold_visual_tracks_hold_and_drains_on_release() {
        let mut vis = step_power_hold_visual(0.0, 0.5, 0.016);
        assert!((vis - 0.5 * POWER_HOLD_COMMIT_PROGRESS).abs() < 0.001);
        vis = step_power_hold_visual(vis, 1.0, 0.016);
        assert!((vis - POWER_HOLD_COMMIT_PROGRESS).abs() < 0.001);

        vis = step_power_hold_visual(vis, 0.0, 0.05);
        assert!(vis > 0.0 && vis < POWER_HOLD_COMMIT_PROGRESS);
        vis = step_power_hold_visual(vis, 0.0, 0.5);
        assert_eq!(vis, 0.0);
    }

    #[test]
    fn backdrop_blend_crossfades_from_prev_to_target_over_duration() {
        let a_bg = Color::rgb(10, 20, 30);
        let a_acc = Color::rgb(100, 110, 120);
        let b_bg = Color::rgb(40, 50, 60);
        let b_acc = Color::rgb(200, 210, 220);

        let mut blend = BackdropBlend::new(a_bg, a_acc);
        assert_eq!(blend.progress, 1.0);
        assert_eq!(blend.prev_overlay_alpha(), 0);

        blend.set_target(b_bg, b_acc);
        assert_eq!(blend.prev_bg, a_bg);
        assert_eq!(blend.prev_accent, a_acc);
        assert_eq!(blend.target_bg, b_bg);
        assert_eq!(blend.target_accent, b_acc);
        assert_eq!(blend.progress, 0.0);
        assert_eq!(blend.prev_overlay_alpha(), 255);

        blend.step(BACKDROP_CROSSFADE_DURATION_S * 0.5);
        let mid_alpha = blend.prev_overlay_alpha();
        assert!(mid_alpha > 0 && mid_alpha < 255);
        assert!((blend.progress - 0.5).abs() < 1e-5);

        blend.step(BACKDROP_CROSSFADE_DURATION_S);
        assert_eq!(blend.progress, 1.0);
        assert_eq!(blend.prev_overlay_alpha(), 0);
    }

    #[test]
    fn printer_bench_phase_tracks_peel_apply_and_skip() {
        let enter = PrinterBenchPhase::Entering {
            elapsed: PRINTER_ENTER_SECS * 0.5,
            total: PRINTER_ENTER_SECS,
        };
        assert!((enter.workbench_progress() - 0.5).abs() < 0.01);
        assert!(stepped_thermal_feed(0.0) <= 0.001);
        assert!(stepped_thermal_feed(PRINTER_FEED_PRINT_SECS * 0.5) > 0.35);
        assert!((stepped_thermal_feed(PRINTER_FEED_PRINT_SECS) - 1.0).abs() < 0.001);

        let mid_peel = PrinterBenchPhase::Printing {
            elapsed: PRINT_PEEL_END_S * 0.5,
            audio_stage: 1,
            stamped: false,
            post_action: PostPrintAction::ExitToShelf,
        };
        let peel = mid_peel.peel_progress().unwrap();
        assert!((peel - 0.5).abs() < 0.05);
        assert!(mid_peel.snip_flash() > 0.9);
        assert_eq!(mid_peel.apply_progress(), None);

        let applying = PrinterBenchPhase::Printing {
            elapsed: (PRINT_PEEL_END_S + PRINT_APPLY_END_S) * 0.5,
            audio_stage: 1,
            stamped: false,
            post_action: PostPrintAction::ExitToShelf,
        };
        let ap = applying.apply_progress().unwrap();
        assert!((ap - 0.5).abs() < 0.05);
        assert_eq!(applying.peel_progress(), None);
        assert_eq!(applying.fast_skip_admire(), None);

        let admire_open = PrinterBenchPhase::Printing {
            elapsed: PRINT_APPLY_END_S + 0.1,
            audio_stage: 2,
            stamped: true,
            post_action: PostPrintAction::OpenCaseForDisc,
        };
        assert!(admire_open.stamp_thump_scale() > 1.0);
        assert_eq!(
            admire_open.fast_skip_admire(),
            Some(PostPrintAction::OpenCaseForDisc)
        );

        let admire_exit = PrinterBenchPhase::Printing {
            elapsed: PRINT_APPLY_END_S + 0.1,
            audio_stage: 2,
            stamped: true,
            post_action: PostPrintAction::ExitToShelf,
        };
        assert_eq!(
            admire_exit.fast_skip_admire(),
            Some(PostPrintAction::ExitToShelf)
        );
    }

    #[test]
    fn case_transition_progress_tracks_open_and_close() {
        let open_start = PrinterBenchPhase::CaseTransition {
            opening: true,
            elapsed: 0.0,
            total: CASE_TRANSITION_SECS,
            audio_stage: 0,
            exit_after: false,
        };
        assert!(open_start.is_case_transition());
        assert_eq!(open_start.workbench_progress(), 1.0);
        assert!((open_start.case_open_progress(true) - 0.0).abs() < 0.001);

        let open_mid = PrinterBenchPhase::CaseTransition {
            opening: true,
            elapsed: CASE_TRANSITION_SECS * 0.5,
            total: CASE_TRANSITION_SECS,
            audio_stage: 0,
            exit_after: false,
        };
        assert!((open_mid.case_open_progress(true) - 0.5).abs() < 0.01);

        let close_quarter = PrinterBenchPhase::CaseTransition {
            opening: false,
            elapsed: CASE_TRANSITION_SECS * 0.25,
            total: CASE_TRANSITION_SECS,
            audio_stage: 0,
            exit_after: true,
        };
        assert!((close_quarter.case_open_progress(false) - 0.75).abs() < 0.01);

        let close_end = PrinterBenchPhase::CaseTransition {
            opening: false,
            elapsed: CASE_TRANSITION_SECS,
            total: CASE_TRANSITION_SECS,
            audio_stage: 1,
            exit_after: true,
        };
        assert!((close_end.case_open_progress(false) - 0.0).abs() < 0.001);
    }

    #[test]
    fn exit_hold_requires_arming_and_pulses_recoil_on_quick_tap() {
        let mut hold = ExitHoldState::new();
        assert!(!hold.step(true, 1.0));
        assert!(!hold.is_visible());
        assert_eq!(hold.progress(), 0.0);

        hold.on_press();
        assert!(!hold.step(false, EXIT_TAP_PULSE_SECS * 0.5));
        assert!(hold.is_visible());
        assert!(hold.visual_progress() > 0.08);
        assert_eq!(hold.progress(), 0.0);

        assert!(!hold.step(false, EXIT_TAP_PULSE_SECS));
        assert!(!hold.is_visible());
        assert_eq!(hold.visual_progress(), 0.0);

        hold.on_press();
        assert!(!hold.step(true, EXIT_HOLD_SECS * 0.4));
        assert!(hold.progress() > 0.35 && hold.progress() < 0.45);
        assert!(hold.is_visible());

        assert!(!hold.step(false, 0.05));
        assert!(hold.progress() < 0.4);
        assert!(!hold.step(false, 0.5));
        assert_eq!(hold.progress(), 0.0);
        assert!(!hold.is_visible());

        hold.on_press();
        assert!(hold.step(true, EXIT_HOLD_SECS));
        assert_eq!(hold.progress(), 1.0);
    }

    #[test]
    fn shelf_confirm_distinguishes_tap_launch_and_hold_reorder() {
        let mut confirm = ShelfConfirmState::new();
        assert_eq!(confirm.step(true, 0.5), ConfirmHoldOutcome::None);

        confirm.on_press();
        assert_eq!(confirm.step(true, 0.05), ConfirmHoldOutcome::None);
        assert_eq!(confirm.pre_lift_progress(), 0.0);
        assert_eq!(confirm.step(false, 0.016), ConfirmHoldOutcome::Launch);
        assert!(!confirm.is_armed());

        confirm.on_press();
        assert_eq!(
            confirm.step(true, REORDER_PRE_LIFT_DELAY_SECS + 0.10),
            ConfirmHoldOutcome::None
        );
        let pre = confirm.pre_lift_progress();
        assert!(pre > 0.0 && pre < 1.0);
        assert_eq!(
            confirm.step(true, REORDER_HOLD_SECS),
            ConfirmHoldOutcome::EnterReorder
        );
        assert!(!confirm.is_armed());

        confirm.on_press();
        confirm.reset();
        assert_eq!(confirm.step(false, 0.016), ConfirmHoldOutcome::None);
    }

    #[test]
    fn shelf_reorder_anim_ramps_lift_and_decays_swap_slide() {
        let mut anim = ShelfReorderAnim::new();
        anim.step(true, REORDER_LIFT_IN_SECS * 0.5);
        let mid_lift = anim.lift_progress();
        assert!(mid_lift > 0.5 && mid_lift < 1.0);

        anim.step(true, REORDER_LIFT_IN_SECS);
        assert!((anim.lift_progress() - 1.0).abs() < 1e-5);

        anim.trigger_swap(2, 1);
        let (slot, off0) = anim.displaced_slot_offset();
        assert_eq!(slot, Some(2));
        assert!((off0 - 1.0).abs() < 1e-5);

        anim.step(true, REORDER_SWAP_SLIDE_SECS * 0.5);
        let (slot_mid, off_mid) = anim.displaced_slot_offset();
        assert_eq!(slot_mid, Some(2));
        assert!(off_mid > 0.0 && off_mid < 0.5);

        anim.step(true, REORDER_SWAP_SLIDE_SECS);
        assert_eq!(anim.displaced_slot_offset(), (None, 0.0));

        anim.trigger_swap(-1, -1);
        let (wrap_slot, wrap_off0) = anim.displaced_slot_offset();
        assert_eq!(wrap_slot, Some(-1));
        assert!((wrap_off0 - (-1.0)).abs() < 1e-5);
        anim.step(true, REORDER_SWAP_SLIDE_SECS * 0.5);
        let (wrap_slot_mid, wrap_off_mid) = anim.displaced_slot_offset();
        assert_eq!(wrap_slot_mid, Some(-1));
        assert!(wrap_off_mid < 0.0 && wrap_off_mid > -0.5);

        anim.step(false, REORDER_LIFT_OUT_SECS);
        assert_eq!(anim.lift_progress(), 0.0);
    }

    #[test]
    fn remove_hold_requires_arming_and_pulses_recoil_on_quick_tap() {
        let mut hold = RemoveHoldState::new();
        assert!(!hold.step(true, REMOVE_HOLD_SECS * 2.0));
        assert_eq!(hold.progress(), 0.0);
        assert!(!hold.is_active());

        hold.on_press();
        assert!(!hold.step(false, REMOVE_TAP_PULSE_SECS * 0.5));
        assert_eq!(hold.progress(), 0.0);
        assert!(hold.visual_progress() > 0.10);
        assert!(hold.is_active());

        assert!(!hold.step(false, REMOVE_TAP_PULSE_SECS));
        assert_eq!(hold.visual_progress(), 0.0);
        assert!(!hold.is_active());

        hold.on_press();
        assert!(!hold.step(true, REMOVE_HOLD_SECS * 0.4));
        assert!(hold.progress() > 0.35 && hold.progress() < 0.45);
        assert!(hold.is_active());

        assert!(!hold.step(false, 0.05));
        assert!(hold.progress() < 0.4);
        assert!(!hold.step(false, 0.5));
        assert_eq!(hold.progress(), 0.0);
        assert!(!hold.is_active());

        hold.on_press();
        assert!(hold.step(true, REMOVE_HOLD_SECS));
        assert_eq!(hold.progress(), 1.0);
    }

    #[test]
    fn remove_settle_anim_glides_and_fades_caption_smoothly() {
        let mut settle = RemoveSettleAnim::new();
        assert!(!settle.is_active());
        assert_eq!(settle.remaining(), 0.0);
        assert_eq!(settle.caption_alpha(), 1.0);

        settle.start(0, 0, 1.0);
        assert!(!settle.is_active());
        assert_eq!(settle.remaining(), 0.0);

        settle.start(1, 3, 1.15);
        assert!(settle.is_active());
        assert_eq!(settle.direction(), 1.0);
        assert!((settle.removed_width_factor() - 1.15).abs() < 1e-5);
        assert!((settle.remaining() - 1.0).abs() < 1e-5);
        assert_eq!(settle.caption_alpha(), 0.0);

        settle.step(REMOVE_SETTLE_SECS * 0.5);
        assert!(settle.is_active());
        assert!((settle.remaining() - 0.5).abs() < 1e-4);
        let mid_cap = settle.caption_alpha();
        assert!(mid_cap > 0.0 && mid_cap < 1.0, "mid_cap={mid_cap}");

        settle.step(REMOVE_SETTLE_SECS * 0.5);
        assert!(!settle.is_active());
        assert_eq!(settle.remaining(), 0.0);
        assert_eq!(settle.caption_alpha(), 1.0);

        settle.start(3, 3, 0.9);
        assert!(settle.is_active());
        assert_eq!(settle.direction(), -1.0);
    }
}
