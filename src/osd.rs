use std::ffi::CString;
use std::ptr;

use crate::input::HardwareInput;

pub const VOLUME_MAX: i32 = 20;
pub const BRIGHTNESS_MAX: i32 = 10;
pub const COLORTEMP_MAX: i32 = 40;
pub const OSD_HOLD_SECS: f32 = 1.35;
pub const OSD_FADE_SECS: f32 = 0.25;
pub const OSD_SLIDE_IN_SECS: f32 = 0.16;
const OSD_VALUE_DAMP_RATE: f32 = 18.0;
pub const MOD_PREVIEW_DELAY_SECS: f32 = 0.25;
pub const MOD_RELEASE_HOLD_SECS: f32 = 0.55;
pub const SHM_RETRY_SECS: f32 = 1.0;

const SHARED_SETTINGS_PATH: &str = "/dev/shm/SharedSettings";
const MIN_SHARED_SETTINGS_WORDS: usize = 5;
const MAX_SHARED_SETTINGS_WORDS: usize = 64;
const AUDIO_SINK_BLUETOOTH: i32 = 1;
const AUDIO_SINK_USBDAC: i32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharedSettingsPlatform {
    H700,
    Tg5040,
    Tg5050,
}

impl SharedSettingsPlatform {
    pub fn from_platform(platform: &str) -> Self {
        match platform {
            "tg5040" => Self::Tg5040,
            "tg5050" => Self::Tg5050,
            _ => Self::H700,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AudioOutput {
    #[default]
    None,
    WiredHeadphones,
    BluetoothHeadphones,
}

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
    pub audio_output: AudioOutput,
}

impl Default for HardwareSettingsSnapshot {
    fn default() -> Self {
        Self {
            brightness: BRIGHTNESS_MAX / 2,
            colortemp: COLORTEMP_MAX / 2,
            volume: VOLUME_MAX / 2,
            muted: false,
            headphones: false,
            audio_output: AudioOutput::None,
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
    pub slide: f32,
    pub display_frac: f32,
}

pub fn parse_shared_settings_words(
    words: &[i32],
    platform: SharedSettingsPlatform,
) -> Option<HardwareSettingsSnapshot> {
    if words.len() < MIN_SHARED_SETTINGS_WORDS {
        return None;
    }

    let version = words[0];
    let brightness = words[1].clamp(0, BRIGHTNESS_MAX);
    let colortemp = words[2].clamp(0, COLORTEMP_MAX);
    let headphones_vol = words[3].clamp(0, VOLUME_MAX);
    let speaker_vol = words[4].clamp(0, VOLUME_MAX);

    let (muted, jack_idx, audiosink_idx) = match platform {
        SharedSettingsPlatform::H700 => (false, 10, Some(11)),
        SharedSettingsPlatform::Tg5040 => {
            let muted = words.get(5).copied().unwrap_or(0) != 0;
            let jack_idx = match version {
                4 | 5 => 8,
                6 => 11,
                7 => 16,
                8 => 17,
                _ => 27,
            };
            let audiosink_idx = (version >= 10).then_some(28);
            (muted, jack_idx, audiosink_idx)
        }
        SharedSettingsPlatform::Tg5050 => {
            let muted = words.get(5).copied().unwrap_or(0) != 0;
            (muted, 25, Some(26))
        }
    };

    let jack = words.get(jack_idx).copied().unwrap_or(0) != 0;
    let audiosink = audiosink_idx
        .and_then(|idx| words.get(idx).copied())
        .unwrap_or(0);
    let audio_output = if audiosink == AUDIO_SINK_BLUETOOTH {
        AudioOutput::BluetoothHeadphones
    } else if jack || audiosink == AUDIO_SINK_USBDAC {
        AudioOutput::WiredHeadphones
    } else {
        AudioOutput::None
    };

    let volume = if jack { headphones_vol } else { speaker_vol };

    Some(HardwareSettingsSnapshot {
        brightness,
        colortemp,
        volume,
        muted,
        headphones: jack,
        audio_output,
    })
}

struct ShmMapping {
    ptr: *const i32,
    byte_len: usize,
}

struct SharedSettingsReader {
    platform: SharedSettingsPlatform,
    mapping: Option<ShmMapping>,
    retry_cooldown_s: f32,
}

impl SharedSettingsReader {
    fn new(platform: SharedSettingsPlatform) -> Self {
        Self {
            platform,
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
        parse_shared_settings_words(&words[..word_count], self.platform)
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
    slide_in: f32,
    display_frac: f32,
    brightness_mod_held_s: f32,
    colortemp_mod_held_s: f32,
}

fn target_frac_for(kind: OsdKind, snap: HardwareSettingsSnapshot) -> f32 {
    match kind {
        OsdKind::Volume => {
            if snap.muted {
                0.0
            } else {
                (snap.volume as f32 / VOLUME_MAX as f32).clamp(0.0, 1.0)
            }
        }
        OsdKind::Brightness => (snap.brightness as f32 / BRIGHTNESS_MAX as f32).clamp(0.0, 1.0),
        OsdKind::ColorTemp => (snap.colortemp as f32 / COLORTEMP_MAX as f32).clamp(0.0, 1.0),
    }
}

fn ease_out_cubic_unit(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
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
        let was_active_kind = if self.remaining_s > 0.0 {
            self.active_kind
        } else {
            None
        };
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

        if let Some(kind) = self.active_kind.filter(|_| self.remaining_s > 0.0) {
            let target = target_frac_for(kind, self.last_snapshot.unwrap_or_default());
            if was_active_kind != Some(kind) {
                self.display_frac = target;
                self.slide_in = (dt.max(0.001) / OSD_SLIDE_IN_SECS).clamp(0.0, 1.0);
            } else {
                self.slide_in = (self.slide_in + dt.max(0.0) / OSD_SLIDE_IN_SECS).min(1.0);
                let damp = 1.0 - (-OSD_VALUE_DAMP_RATE * dt.max(0.0)).exp();
                self.display_frac += (target - self.display_frac) * damp;
                if (target - self.display_frac).abs() < 0.001 {
                    self.display_frac = target;
                }
            }
        } else {
            self.slide_in = 0.0;
        }
    }

    pub fn resync_silent(&mut self, snapshot: Option<HardwareSettingsSnapshot>) {
        if snapshot.is_some() {
            self.last_snapshot = snapshot;
        }
        self.active_kind = None;
        self.remaining_s = 0.0;
        self.slide_in = 0.0;
        self.display_frac = 0.0;
        self.brightness_mod_held_s = 0.0;
        self.colortemp_mod_held_s = 0.0;
    }

    pub fn audio_output(&self) -> AudioOutput {
        self.last_snapshot
            .map_or(AudioOutput::None, |s| s.audio_output)
    }

    pub fn active_view(&self) -> Option<OsdView> {
        if self.remaining_s <= 0.0 {
            return None;
        }
        let kind = self.active_kind?;
        let alpha = (self.remaining_s / OSD_FADE_SECS).clamp(0.0, 1.0);
        let slide = ease_out_cubic_unit(self.slide_in).min(ease_out_cubic_unit(alpha));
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
            slide,
            display_frac: self.display_frac,
        })
    }
}

pub struct HardwareOsd {
    reader: SharedSettingsReader,
    state: HardwareOsdState,
}

impl HardwareOsd {
    pub fn new(platform: &str) -> Self {
        let mut reader = SharedSettingsReader::new(SharedSettingsPlatform::from_platform(platform));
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

    pub fn audio_output(&self) -> AudioOutput {
        self.state.audio_output()
    }

    pub fn active_view(&self) -> Option<OsdView> {
        self.state.active_view()
    }

    #[cfg(test)]
    pub fn resync_snapshot(&mut self, snap: HardwareSettingsSnapshot) {
        self.state.resync_silent(Some(snap));
    }

    #[cfg(test)]
    pub fn drive_snapshot(&mut self, snap: HardwareSettingsSnapshot, hw: HardwareInput, dt: f32) {
        self.state.update(Some(snap), hw, dt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn osd_slides_smoothly_and_damps_value_changes() {
        let mut osd = HardwareOsdState::new();
        let snap = HardwareSettingsSnapshot {
            brightness: 5,
            colortemp: 20,
            volume: 10,
            muted: false,
            headphones: false,
            audio_output: AudioOutput::None,
        };
        osd.update(Some(snap), HardwareInput::default(), 0.016);
        assert_eq!(osd.active_view(), None);

        let mut louder = snap;
        louder.volume = 16;
        osd.update(Some(louder), HardwareInput::default(), 0.04);
        let v1 = osd.active_view().expect("volume active");
        assert!(v1.slide > 0.0 && v1.slide < 1.0);
        assert!((v1.display_frac - 0.8).abs() < 1e-4);

        osd.update(Some(louder), HardwareInput::default(), OSD_SLIDE_IN_SECS);
        let v2 = osd.active_view().expect("volume settled in");
        assert!((v2.slide - 1.0).abs() < 1e-4);

        let mut quieter = louder;
        quieter.volume = 4;
        osd.update(Some(quieter), HardwareInput::default(), 0.03);
        let v_mid = osd.active_view().expect("damping volume");
        assert!(v_mid.display_frac > 0.25 && v_mid.display_frac < 0.75);

        let mut muted = quieter;
        muted.muted = true;
        for _ in 0..20 {
            osd.update(Some(muted), HardwareInput::default(), 0.02);
        }
        let v_mute = osd.active_view().expect("muted settled");
        assert!(v_mute.muted);
        assert!(v_mute.display_frac < 0.02);

        // Switching to brightness snaps display_frac immediately and restarts slide-in
        let mut bright = muted;
        bright.brightness = 8;
        osd.update(Some(bright), HardwareInput::default(), 0.02);
        let v_brt = osd.active_view().expect("brightness switched");
        assert_eq!(v_brt.kind, OsdKind::Brightness);
        assert!((v_brt.display_frac - 0.8).abs() < 1e-4);
        assert!(v_brt.slide < 0.5);

        // Near end of hold, slide eases back down toward 0
        osd.update(
            Some(bright),
            HardwareInput::default(),
            OSD_HOLD_SECS - OSD_FADE_SECS * 0.5,
        );
        let v_exit = osd.active_view().expect("sliding out");
        assert!(v_exit.slide > 0.0 && v_exit.slide < 1.0);
    }
}
