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

#[derive(Clone, Debug)]
pub struct BackdropBlend {
    pub current: Color,
    pub target: Color,
}

impl BackdropBlend {
    pub fn new(initial: Color) -> Self {
        Self {
            current: initial,
            target: initial,
        }
    }

    pub fn step(&mut self, dt: f32) {
        let t = (dt * 6.5).clamp(0.0, 1.0);
        self.current = self.current.lerp(self.target, t);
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
