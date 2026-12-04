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

#[derive(Clone, Debug)]
pub struct ToastState {
    pub text: String,
    pub timer: f32,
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
        }
    }

    pub fn show(&mut self, msg: impl Into<String>) {
        self.text = msg.into();
        self.timer = 1.6;
    }

    pub fn step(&mut self, dt: f32) {
        if self.timer > 0.0 {
            self.timer = (self.timer - dt).max(0.0);
        }
    }

    pub fn alpha(&self) -> u8 {
        if self.timer <= 0.0 {
            0
        } else if self.timer < 0.35 {
            ((self.timer / 0.35) * 255.0).round() as u8
        } else {
            255
        }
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
pub const POWEROFF_BLACK_HOLD_SECS: f32 = 0.12;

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
    },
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
        Self::PowerOff {
            elapsed: 0.0,
            fade_duration: POWEROFF_FADE_OUT_SECS,
            hold_duration: POWEROFF_BLACK_HOLD_SECS,
        }
    }

    pub fn is_powering_off(self) -> bool {
        matches!(self, Self::PowerOff { .. })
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
                ..
            } => {
                if fade_duration <= 0.0 {
                    return 255;
                }
                let progress = ease_in_out_cubic(elapsed / fade_duration);
                (progress * 255.0).round().clamp(0.0, 255.0) as u8
            }
        }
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
        assert!(!fade.step(POWEROFF_FADE_OUT_SECS));
        assert_eq!(fade.overlay_alpha(), 255);
        assert!(!fade.step(POWEROFF_BLACK_HOLD_SECS * 0.5));
        assert_eq!(fade.overlay_alpha(), 255);
        assert!(fade.step(POWEROFF_BLACK_HOLD_SECS));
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
}
