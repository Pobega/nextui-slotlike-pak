use std::ffi::CString;
use std::ptr;

use crate::input::HardwareInput;

pub const VOLUME_MAX: i32 = 20;
pub const BRIGHTNESS_MAX: i32 = 10;
pub const COLORTEMP_MAX: i32 = 40;
pub const OSD_HOLD_SECS: f32 = 1.35;
pub const OSD_FADE_SECS: f32 = 0.25;
pub const MOD_PREVIEW_DELAY_SECS: f32 = 0.25;
pub const MOD_RELEASE_HOLD_SECS: f32 = 0.55;
pub const SHM_RETRY_SECS: f32 = 1.0;

const SHARED_SETTINGS_PATH: &str = "/dev/shm/SharedSettings";
const MIN_SHARED_SETTINGS_WORDS: usize = 5;
const MAX_SHARED_SETTINGS_WORDS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OsdKind {
    Volume,
    Brightness,
    ColorTemp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HardwareSettingsSnapshot {
    pub brightness: i32,
    pub colortemp: i32,
    pub volume: i32,
    pub muted: bool,
    pub headphones: bool,
}

impl Default for HardwareSettingsSnapshot {
    fn default() -> Self {
        Self {
            brightness: BRIGHTNESS_MAX / 2,
            colortemp: COLORTEMP_MAX / 2,
            volume: VOLUME_MAX / 2,
            muted: false,
            headphones: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OsdView {
    pub kind: OsdKind,
    pub value: i32,
    pub max: i32,
    pub muted: bool,
    pub headphones: bool,
    pub alpha: f32,
}

pub fn parse_shared_settings_words(
    words: &[i32],
    is_trimui: bool,
) -> Option<HardwareSettingsSnapshot> {
    if words.len() < MIN_SHARED_SETTINGS_WORDS {
        return None;
    }

    let version = words[0];
    let brightness = words[1].clamp(0, BRIGHTNESS_MAX);
    let colortemp = words[2].clamp(0, COLORTEMP_MAX);
    let headphones_vol = words[3].clamp(0, VOLUME_MAX);
    let speaker_vol = words[4].clamp(0, VOLUME_MAX);

    let (muted, headphones) = if is_trimui {
        let muted = words.get(5).copied().unwrap_or(0) != 0;
        let jack_idx = match version {
            4 | 5 => 8,
            6 => 11,
            7 => 16,
            8 => 17,
            _ => 27,
        };
        let jack = words.get(jack_idx).copied().unwrap_or(0) != 0;
        (muted, jack)
    } else {
        let jack = words.get(10).copied().unwrap_or(0) != 0;
        (false, jack)
    };

    let volume = if headphones {
        headphones_vol
    } else {
        speaker_vol
    };

    Some(HardwareSettingsSnapshot {
        brightness,
        colortemp,
        volume,
        muted,
        headphones,
    })
}

struct ShmMapping {
    ptr: *const i32,
    byte_len: usize,
}

struct SharedSettingsReader {
    is_trimui: bool,
    mapping: Option<ShmMapping>,
    retry_cooldown_s: f32,
}

impl SharedSettingsReader {
    fn new(is_trimui: bool) -> Self {
        Self {
            is_trimui,
            mapping: None,
            retry_cooldown_s: 0.0,
        }
    }

    fn read(&mut self, dt: f32) -> Option<HardwareSettingsSnapshot> {
        if !self.ensure_mapped(dt) {
            return None;
        }
        let map = self.mapping.as_ref()?;
        let word_count = (map.byte_len / std::mem::size_of::<i32>()).min(MAX_SHARED_SETTINGS_WORDS);
        let mut words = [0i32; MAX_SHARED_SETTINGS_WORDS];
        for (i, slot) in words[..word_count].iter_mut().enumerate() {
            *slot = unsafe { ptr::read_volatile(map.ptr.add(i)) };
        }
        parse_shared_settings_words(&words[..word_count], self.is_trimui)
    }

    fn ensure_mapped(&mut self, dt: f32) -> bool {
        if self.mapping.is_some() {
            return true;
        }
        if self.retry_cooldown_s > 0.0 {
            self.retry_cooldown_s = (self.retry_cooldown_s - dt).max(0.0);
            if self.retry_cooldown_s > 0.0 {
                return false;
            }
        }
        self.retry_cooldown_s = SHM_RETRY_SECS;

        let Ok(c_path) = CString::new(SHARED_SETTINGS_PATH) else {
            return false;
        };
        let fd = unsafe { libc::open(c_path.as_ptr(), libc::O_RDONLY | libc::O_CLOEXEC) };
        if fd < 0 {
            return false;
        }

        let mut st: libc::stat = unsafe { std::mem::zeroed() };
        let fstat_ok = unsafe { libc::fstat(fd, &mut st) } == 0;
        let min_bytes = (MIN_SHARED_SETTINGS_WORDS * std::mem::size_of::<i32>()) as libc::off_t;
        if !fstat_ok || st.st_size < min_bytes {
            unsafe {
                libc::close(fd);
            }
            return false;
        }

        let byte_len = st.st_size as usize;
        let ptr = unsafe {
            libc::mmap(
                ptr::null_mut(),
                byte_len,
                libc::PROT_READ,
                libc::MAP_SHARED,
                fd,
                0,
            )
        };
        unsafe {
            libc::close(fd);
        }

        if ptr == libc::MAP_FAILED {
            return false;
        }

        self.mapping = Some(ShmMapping {
            ptr: ptr as *const i32,
            byte_len,
        });
        true
    }
}

impl Drop for SharedSettingsReader {
    fn drop(&mut self) {
        if let Some(map) = self.mapping.take() {
            unsafe {
                libc::munmap(map.ptr as *mut libc::c_void, map.byte_len);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct HardwareOsdState {
    last_snapshot: Option<HardwareSettingsSnapshot>,
    active_kind: Option<OsdKind>,
    remaining_s: f32,
    brightness_mod_held_s: f32,
    colortemp_mod_held_s: f32,
}

impl HardwareOsdState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(
        &mut self,
        snapshot: Option<HardwareSettingsSnapshot>,
        hw: HardwareInput,
        dt: f32,
    ) {
        let mut triggered_kind: Option<OsdKind> = None;
        if let Some(snap) = snapshot {
            if let Some(prev) = self.last_snapshot {
                if snap.brightness != prev.brightness {
                    triggered_kind = Some(OsdKind::Brightness);
                } else if snap.volume != prev.volume || snap.muted != prev.muted {
                    triggered_kind = Some(OsdKind::Volume);
                } else if snap.colortemp != prev.colortemp {
                    triggered_kind = Some(OsdKind::ColorTemp);
                }
            }
            self.last_snapshot = Some(snap);
        }

        if hw.vol_pressed {
            triggered_kind = Some(if hw.brightness_mod_held {
                OsdKind::Brightness
            } else if hw.colortemp_mod_held {
                OsdKind::ColorTemp
            } else {
                OsdKind::Volume
            });
        }

        if let Some(kind) = triggered_kind {
            self.active_kind = Some(kind);
            self.remaining_s = OSD_HOLD_SECS;
        }

        if hw.brightness_mod_held {
            self.brightness_mod_held_s += dt;
        } else {
            self.brightness_mod_held_s = 0.0;
        }
        if hw.colortemp_mod_held {
            self.colortemp_mod_held_s += dt;
        } else {
            self.colortemp_mod_held_s = 0.0;
        }

        let preview_kind = if self.brightness_mod_held_s >= MOD_PREVIEW_DELAY_SECS {
            Some(OsdKind::Brightness)
        } else if self.colortemp_mod_held_s >= MOD_PREVIEW_DELAY_SECS {
            Some(OsdKind::ColorTemp)
        } else {
            None
        };

        if let Some(kind) = preview_kind {
            self.active_kind = Some(kind);
            if self.remaining_s < MOD_RELEASE_HOLD_SECS {
                self.remaining_s = MOD_RELEASE_HOLD_SECS;
            }
        } else if triggered_kind.is_none() && self.remaining_s > 0.0 {
            self.remaining_s = (self.remaining_s - dt).max(0.0);
            if self.remaining_s == 0.0 {
                self.active_kind = None;
            }
        }
    }

    pub fn resync_silent(&mut self, snapshot: Option<HardwareSettingsSnapshot>) {
        if snapshot.is_some() {
            self.last_snapshot = snapshot;
        }
        self.active_kind = None;
        self.remaining_s = 0.0;
        self.brightness_mod_held_s = 0.0;
        self.colortemp_mod_held_s = 0.0;
    }

    pub fn active_view(&self) -> Option<OsdView> {
        if self.remaining_s <= 0.0 {
            return None;
        }
        let kind = self.active_kind?;
        let alpha = (self.remaining_s / OSD_FADE_SECS).clamp(0.0, 1.0);
        let snap = self.last_snapshot.unwrap_or_default();
        let (value, max, muted) = match kind {
            OsdKind::Volume => (snap.volume, VOLUME_MAX, snap.muted),
            OsdKind::Brightness => (snap.brightness, BRIGHTNESS_MAX, false),
            OsdKind::ColorTemp => (snap.colortemp, COLORTEMP_MAX, false),
        };
        Some(OsdView {
            kind,
            value,
            max,
            muted,
            headphones: snap.headphones,
            alpha,
        })
    }
}

pub struct HardwareOsd {
    reader: SharedSettingsReader,
    state: HardwareOsdState,
}

impl HardwareOsd {
    pub fn new(is_trimui: bool) -> Self {
        let mut reader = SharedSettingsReader::new(is_trimui);
        let mut state = HardwareOsdState::new();
        state.resync_silent(reader.read(0.0));
        Self { reader, state }
    }

    pub fn poll(&mut self, hw: HardwareInput, dt: f32) {
        let snap = self.reader.read(dt);
        self.state.update(snap, hw, dt);
    }

    pub fn resync_silent(&mut self) {
        let snap = self.reader.read(0.0);
        self.state.resync_silent(snap);
    }

    pub fn active_view(&self) -> Option<OsdView> {
        self.state.active_view()
    }
}
