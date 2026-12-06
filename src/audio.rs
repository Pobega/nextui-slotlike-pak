use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use crate::sdl::SdlAudioDevice;

const SAMPLE_RATE: i32 = 44_100;
const AUDIO_BUFFER_SAMPLES: u16 = 512;
const TARGET_CHANNELS: u16 = 1;
const TARGET_BITS_PER_SAMPLE: u16 = 16;
const SFX_SUBDIR: &str = "sfx";
const SFX_COUNT: usize = 17;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundEffect {
    Tick = 0,
    ShelfSwitch = 1,
    InsertLift = 2,
    InsertChunk = 3,
    Eject = 4,
    Toggle = 5,
    Back = 6,
    DiscCaseOpen = 7,
    DiscPop = 8,
    DiscInsert = 9,
    DiscEject = 10,
    DiscSnapIn = 11,
    DiscCaseClose = 12,
    LabelPrint = 13,
    PrinterFeedTick = 14,
    PrinterMotor = 15,
    PrinterSnip = 16,
}

impl SoundEffect {
    pub const ALL: [SoundEffect; SFX_COUNT] = [
        Self::Tick,
        Self::ShelfSwitch,
        Self::InsertLift,
        Self::InsertChunk,
        Self::Eject,
        Self::Toggle,
        Self::Back,
        Self::DiscCaseOpen,
        Self::DiscPop,
        Self::DiscInsert,
        Self::DiscEject,
        Self::DiscSnapIn,
        Self::DiscCaseClose,
        Self::LabelPrint,
        Self::PrinterFeedTick,
        Self::PrinterMotor,
        Self::PrinterSnip,
    ];

    pub const fn filename(self) -> &'static str {
        match self {
            Self::Tick => "tick.wav",
            Self::ShelfSwitch => "shelf_switch.wav",
            Self::InsertLift => "insert_lift.wav",
            Self::InsertChunk => "insert_chunk.wav",
            Self::Eject => "eject.wav",
            Self::Toggle => "toggle.wav",
            Self::Back => "back.wav",
            Self::DiscCaseOpen => "disc_case_open.wav",
            Self::DiscPop => "disc_pop.wav",
            Self::DiscInsert => "disc_insert.wav",
            Self::DiscEject => "disc_eject.wav",
            Self::DiscSnapIn => "disc_snap_in.wav",
            Self::DiscCaseClose => "disc_case_close.wav",
            Self::LabelPrint => "label_print.wav",
            Self::PrinterFeedTick => "printer_feed_tick.wav",
            Self::PrinterMotor => "printer_motor.wav",
            Self::PrinterSnip => "printer_snip.wav",
        }
    }

    const fn embedded_wav(self) -> &'static [u8] {
        match self {
            Self::Tick => include_bytes!("../assets/sfx/tick.wav"),
            Self::ShelfSwitch => include_bytes!("../assets/sfx/shelf_switch.wav"),
            Self::InsertLift => include_bytes!("../assets/sfx/insert_lift.wav"),
            Self::InsertChunk => include_bytes!("../assets/sfx/insert_chunk.wav"),
            Self::Eject => include_bytes!("../assets/sfx/eject.wav"),
            Self::Toggle => include_bytes!("../assets/sfx/toggle.wav"),
            Self::Back => include_bytes!("../assets/sfx/back.wav"),
            Self::DiscCaseOpen => include_bytes!("../assets/sfx/disc_case_open.wav"),
            Self::DiscPop => include_bytes!("../assets/sfx/disc_pop.wav"),
            Self::DiscInsert => include_bytes!("../assets/sfx/disc_insert.wav"),
            Self::DiscEject => include_bytes!("../assets/sfx/disc_eject.wav"),
            Self::DiscSnapIn => include_bytes!("../assets/sfx/disc_snap_in.wav"),
            Self::DiscCaseClose => include_bytes!("../assets/sfx/disc_case_close.wav"),
            Self::LabelPrint => include_bytes!("../assets/sfx/label_print.wav"),
            Self::PrinterFeedTick => include_bytes!("../assets/sfx/printer_feed_tick.wav"),
            Self::PrinterMotor => include_bytes!("../assets/sfx/printer_motor.wav"),
            Self::PrinterSnip => include_bytes!("../assets/sfx/printer_snip.wav"),
        }
    }

    const fn index(self) -> usize {
        self as usize
    }
}

pub struct SoundBank {
    device: Option<SdlAudioDevice>,
    enabled: bool,
    active_theme_dir: Option<PathBuf>,
    clips: [Vec<i16>; SFX_COUNT],
}

impl SoundBank {
    pub fn new(enabled: bool) -> Self {
        Self::with_theme_dir(enabled, None)
    }

    pub fn with_theme_dir(enabled: bool, theme_dir: Option<&Path>) -> Self {
        let device = if enabled {
            SdlAudioDevice::open(SAMPLE_RATE, AUDIO_BUFFER_SAMPLES)
        } else {
            None
        };
        Self {
            device,
            enabled,
            active_theme_dir: theme_dir.map(Path::to_path_buf),
            clips: load_all_clips(theme_dir),
        }
    }

    pub fn reload_theme_overrides(&mut self, theme_dir: Option<&Path>) {
        if self.active_theme_dir.as_deref() == theme_dir {
            return;
        }
        self.active_theme_dir = theme_dir.map(Path::to_path_buf);
        self.clips = load_all_clips(theme_dir);
    }

    pub fn clip_samples(&self, sfx: SoundEffect) -> &[i16] {
        &self.clips[sfx.index()]
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if enabled && self.device.is_none() {
            self.device = SdlAudioDevice::open(SAMPLE_RATE, AUDIO_BUFFER_SAMPLES);
        } else if !enabled {
            self.device = None;
        }
    }

    pub fn play(&self, sfx: SoundEffect) {
        if !self.enabled {
            return;
        }
        let Some(dev) = &self.device else {
            return;
        };
        dev.queue_i16(self.clip_samples(sfx));
    }

    pub fn suspend(&mut self) {
        self.device = None;
    }

    pub fn resume(&mut self) {
        if self.enabled && self.device.is_none() {
            self.device = SdlAudioDevice::open(SAMPLE_RATE, AUDIO_BUFFER_SAMPLES);
        }
    }

    pub fn shutdown(&mut self) {
        self.device = None;
    }
}

fn load_all_clips(theme_dir: Option<&Path>) -> [Vec<i16>; SFX_COUNT] {
    std::array::from_fn(|idx| load_clip(SoundEffect::ALL[idx], theme_dir))
}

fn load_clip(sfx: SoundEffect, theme_dir: Option<&Path>) -> Vec<i16> {
    if let Some(dir) = theme_dir {
        let override_path = dir.join(SFX_SUBDIR).join(sfx.filename());
        if let Some(samples) = hound::WavReader::open(&override_path)
            .ok()
            .and_then(decode_wav_reader)
        {
            return samples;
        }
    }
    decode_embedded_wav(sfx.embedded_wav())
}

fn decode_embedded_wav(bytes: &[u8]) -> Vec<i16> {
    hound::WavReader::new(Cursor::new(bytes))
        .ok()
        .and_then(decode_wav_reader)
        .unwrap_or_default()
}

fn decode_wav_reader<R: Read>(reader: hound::WavReader<R>) -> Option<Vec<i16>> {
    let spec = reader.spec();
    if spec.channels != TARGET_CHANNELS
        || spec.sample_rate != SAMPLE_RATE as u32
        || spec.bits_per_sample != TARGET_BITS_PER_SAMPLE
        || spec.sample_format != hound::SampleFormat::Int
    {
        return None;
    }
    let samples: Vec<i16> = reader
        .into_samples::<i16>()
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    (!samples.is_empty()).then_some(samples)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn temp_sfx_dir(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("slotlike-sfx-{label}-{nanos}"))
    }

    #[test]
    fn all_17_embedded_wav_assets_decode_with_audible_pcm() {
        let bank = SoundBank::new(false);
        for sfx in SoundEffect::ALL {
            let samples = bank.clip_samples(sfx);
            assert!(
                !samples.is_empty(),
                "embedded WAV {} decoded empty",
                sfx.filename()
            );
            assert!(
                samples.iter().any(|&s| s.abs() > 100),
                "embedded WAV {} appears silent",
                sfx.filename()
            );
        }
    }

    #[test]
    fn theme_wav_override_loads_valid_clip_and_falls_back_on_invalid_files() {
        let root = temp_sfx_dir("override");
        let sfx_dir = root.join(SFX_SUBDIR);
        fs::create_dir_all(&sfx_dir).unwrap();

        let custom_samples = [1200i16, -2400, 3600, -1800];
        let valid_spec = hound::WavSpec {
            channels: 1,
            sample_rate: SAMPLE_RATE as u32,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        {
            let mut writer =
                hound::WavWriter::create(sfx_dir.join(SoundEffect::Tick.filename()), valid_spec)
                    .unwrap();
            for s in custom_samples {
                writer.write_sample(s).unwrap();
            }
            writer.finalize().unwrap();
        }

        // Corrupt WAV should fall back to embedded Back clip
        fs::write(sfx_dir.join(SoundEffect::Back.filename()), b"not a wav").unwrap();

        // Wrong sample rate / stereo WAV should fall back to embedded Toggle clip
        let mismatched_spec = hound::WavSpec {
            channels: 2,
            sample_rate: 22_050,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        {
            let mut writer = hound::WavWriter::create(
                sfx_dir.join(SoundEffect::Toggle.filename()),
                mismatched_spec,
            )
            .unwrap();
            writer.write_sample(500i16).unwrap();
            writer.write_sample(-500i16).unwrap();
            writer.finalize().unwrap();
        }

        let defaults = SoundBank::new(false);
        let mut bank = SoundBank::with_theme_dir(false, Some(&root));
        assert_eq!(bank.clip_samples(SoundEffect::Tick), &custom_samples);
        assert_eq!(
            bank.clip_samples(SoundEffect::Back),
            defaults.clip_samples(SoundEffect::Back)
        );
        assert_eq!(
            bank.clip_samples(SoundEffect::Toggle),
            defaults.clip_samples(SoundEffect::Toggle)
        );
        assert_eq!(
            bank.clip_samples(SoundEffect::Eject),
            defaults.clip_samples(SoundEffect::Eject)
        );

        // Switching back to None restores embedded Tick clip
        bank.reload_theme_overrides(None);
        assert_eq!(
            bank.clip_samples(SoundEffect::Tick),
            defaults.clip_samples(SoundEffect::Tick)
        );

        let _ = fs::remove_dir_all(&root);
    }
}
