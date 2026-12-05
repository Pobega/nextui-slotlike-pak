use std::f32::consts::TAU;

use crate::sdl::SdlAudioDevice;

const SAMPLE_RATE: i32 = 44_100;
const AUDIO_BUFFER_SAMPLES: u16 = 512;
const MAX_AMPLITUDE: f32 = 22_000.0;

const TICK_MS: u32 = 20;
const SHELF_SWITCH_MS: u32 = 72;
const INSERT_LIFT_MS: u32 = 55;
const INSERT_CHUNK_MS: u32 = 215;
const EJECT_MS: u32 = 95;
const TOGGLE_MS: u32 = 40;
const BACK_MS: u32 = 45;
const DISC_CASE_OPEN_MS: u32 = 85;
const DISC_POP_MS: u32 = 45;
const DISC_INSERT_MS: u32 = 265;
const DISC_EJECT_MS: u32 = 140;
const DISC_SNAP_IN_MS: u32 = 45;
const DISC_CASE_CLOSE_MS: u32 = 75;
const LABEL_PRINT_MS: u32 = 110;
const PRINTER_FEED_TICK_MS: u32 = 28;
const PRINTER_MOTOR_MS: u32 = 480;
const PRINTER_SNIP_MS: u32 = 135;

#[derive(Clone, Copy, Debug)]
pub enum SoundEffect {
    Tick,
    ShelfSwitch,
    InsertLift,
    InsertChunk,
    Eject,
    Toggle,
    Back,
    DiscCaseOpen,
    DiscPop,
    DiscInsert,
    DiscEject,
    DiscSnapIn,
    DiscCaseClose,
    LabelPrint,
    PrinterFeedTick,
    PrinterMotor,
    PrinterSnip,
}

pub struct SoundBank {
    device: Option<SdlAudioDevice>,
    enabled: bool,
    tick: Vec<i16>,
    shelf_switch: Vec<i16>,
    insert_lift: Vec<i16>,
    insert_chunk: Vec<i16>,
    eject: Vec<i16>,
    toggle: Vec<i16>,
    back: Vec<i16>,
    disc_case_open: Vec<i16>,
    disc_pop: Vec<i16>,
    disc_insert: Vec<i16>,
    disc_eject: Vec<i16>,
    disc_snap_in: Vec<i16>,
    disc_case_close: Vec<i16>,
    label_print: Vec<i16>,
    printer_feed_tick: Vec<i16>,
    printer_motor: Vec<i16>,
    printer_snip: Vec<i16>,
}

impl SoundBank {
    pub fn new(enabled: bool) -> Self {
        let device = if enabled {
            SdlAudioDevice::open(SAMPLE_RATE, AUDIO_BUFFER_SAMPLES)
        } else {
            None
        };
        Self {
            device,
            enabled,
            tick: synth_tick(),
            shelf_switch: synth_shelf_switch(),
            insert_lift: synth_insert_lift(),
            insert_chunk: synth_insert_chunk(),
            eject: synth_eject(),
            toggle: synth_toggle(),
            back: synth_back(),
            disc_case_open: synth_disc_case_open(),
            disc_pop: synth_disc_pop(),
            disc_insert: synth_disc_insert(),
            disc_eject: synth_disc_eject(),
            disc_snap_in: synth_disc_snap_in(),
            disc_case_close: synth_disc_case_close(),
            label_print: synth_label_print(),
            printer_feed_tick: synth_printer_feed_tick(),
            printer_motor: synth_printer_motor(),
            printer_snip: synth_printer_snip(),
        }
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
        let buf = match sfx {
            SoundEffect::Tick => &self.tick,
            SoundEffect::ShelfSwitch => &self.shelf_switch,
            SoundEffect::InsertLift => &self.insert_lift,
            SoundEffect::InsertChunk => &self.insert_chunk,
            SoundEffect::Eject => &self.eject,
            SoundEffect::Toggle => &self.toggle,
            SoundEffect::Back => &self.back,
            SoundEffect::DiscCaseOpen => &self.disc_case_open,
            SoundEffect::DiscPop => &self.disc_pop,
            SoundEffect::DiscInsert => &self.disc_insert,
            SoundEffect::DiscEject => &self.disc_eject,
            SoundEffect::DiscSnapIn => &self.disc_snap_in,
            SoundEffect::DiscCaseClose => &self.disc_case_close,
            SoundEffect::LabelPrint => &self.label_print,
            SoundEffect::PrinterFeedTick => &self.printer_feed_tick,
            SoundEffect::PrinterMotor => &self.printer_motor,
            SoundEffect::PrinterSnip => &self.printer_snip,
        };
        dev.queue_i16(buf);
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

struct Xorshift32 {
    state: u32,
}

impl Xorshift32 {
    fn new(seed: u32) -> Self {
        Self {
            state: if seed == 0 { 0x6D2B_79F5 } else { seed },
        }
    }

    fn next_bipolar(&mut self) -> f32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        ((x >> 8) as f32 / ((1u32 << 23) as f32)) - 1.0
    }
}

struct OnePoleLp {
    alpha: f32,
    y: f32,
}

impl OnePoleLp {
    fn new(cutoff_hz: f32) -> Self {
        let dt = 1.0 / SAMPLE_RATE as f32;
        let rc = 1.0 / (TAU * cutoff_hz.max(1.0));
        Self {
            alpha: dt / (rc + dt),
            y: 0.0,
        }
    }

    fn process(&mut self, x: f32) -> f32 {
        self.y += self.alpha * (x - self.y);
        self.y
    }
}

struct OnePoleHp {
    alpha: f32,
    prev_x: f32,
    y: f32,
}

impl OnePoleHp {
    fn new(cutoff_hz: f32) -> Self {
        let dt = 1.0 / SAMPLE_RATE as f32;
        let rc = 1.0 / (TAU * cutoff_hz.max(1.0));
        Self {
            alpha: rc / (rc + dt),
            prev_x: 0.0,
            y: 0.0,
        }
    }

    fn process(&mut self, x: f32) -> f32 {
        let y = self.alpha * (self.y + x - self.prev_x);
        self.prev_x = x;
        self.y = y;
        y
    }
}

struct BandPassFilter {
    hp: OnePoleHp,
    lp: OnePoleLp,
}

impl BandPassFilter {
    fn new(low_hz: f32, high_hz: f32) -> Self {
        Self {
            hp: OnePoleHp::new(low_hz),
            lp: OnePoleLp::new(high_hz),
        }
    }

    fn process(&mut self, x: f32) -> f32 {
        self.lp.process(self.hp.process(x))
    }
}

struct NoiseBurstSpec {
    start_ms: u32,
    dur_ms: u32,
    low_hz: f32,
    high_hz: f32,
    attack_ms: f32,
    decay_rate: f32,
    gain: f32,
}

struct SweptThumpSpec {
    start_ms: u32,
    dur_ms: u32,
    f_start_hz: f32,
    f_end_hz: f32,
    sweep_rate: f32,
    attack_ms: f32,
    decay_rate: f32,
    gain: f32,
}

fn samples_for_ms(ms: u32) -> usize {
    ((SAMPLE_RATE as u64 * ms as u64) / 1000) as usize
}

fn attack_envelope(t_sec: f32, attack_ms: f32) -> f32 {
    if attack_ms <= 0.0 {
        return 1.0;
    }
    let attack_sec = attack_ms / 1000.0;
    (t_sec / attack_sec).clamp(0.0, 1.0)
}

fn add_noise_burst(buf: &mut [f32], rng: &mut Xorshift32, spec: NoiseBurstSpec) {
    let start = samples_for_ms(spec.start_ms);
    let len = samples_for_ms(spec.dur_ms);
    let end = (start + len).min(buf.len());
    let mut filter = BandPassFilter::new(spec.low_hz, spec.high_hz);

    for (offset, dst) in buf[start..end].iter_mut().enumerate() {
        let t = offset as f32 / SAMPLE_RATE as f32;
        let env = attack_envelope(t, spec.attack_ms) * (-t * spec.decay_rate).exp();
        let filtered = filter.process(rng.next_bipolar());
        *dst += filtered * env * spec.gain;
    }
}

fn add_swept_thump(buf: &mut [f32], spec: SweptThumpSpec) {
    let start = samples_for_ms(spec.start_ms);
    let len = samples_for_ms(spec.dur_ms);
    let end = (start + len).min(buf.len());
    let mut phase = 0.0f32;

    for (offset, dst) in buf[start..end].iter_mut().enumerate() {
        let t = offset as f32 / SAMPLE_RATE as f32;
        let freq = spec.f_end_hz + (spec.f_start_hz - spec.f_end_hz) * (-t * spec.sweep_rate).exp();
        phase += TAU * freq / SAMPLE_RATE as f32;
        let env = attack_envelope(t, spec.attack_ms) * (-t * spec.decay_rate).exp();
        *dst += phase.sin() * env * spec.gain;
    }
}

struct FilteredHumSpec {
    start_ms: u32,
    dur_ms: u32,
    f_start_hz: f32,
    f_end_hz: f32,
    lp_hz: f32,
    attack_ms: f32,
    release_ms: f32,
    gain: f32,
}

fn add_filtered_hum(buf: &mut [f32], rng: &mut Xorshift32, spec: FilteredHumSpec) {
    let start = samples_for_ms(spec.start_ms);
    let len = samples_for_ms(spec.dur_ms);
    let end = (start + len).min(buf.len());
    let actual_len = end.saturating_sub(start).max(1);
    let dur_sec = actual_len as f32 / SAMPLE_RATE as f32;
    let release_sec = (spec.release_ms / 1000.0).max(0.001);
    let mut lp = OnePoleLp::new(spec.lp_hz);
    let mut phase = 0.0f32;

    for (offset, dst) in buf[start..end].iter_mut().enumerate() {
        let t = offset as f32 / SAMPLE_RATE as f32;
        let progress = offset as f32 / actual_len as f32;
        let freq = spec.f_start_hz + (spec.f_end_hz - spec.f_start_hz) * progress;
        phase += TAU * freq / SAMPLE_RATE as f32;
        let release_env = ((dur_sec - t) / release_sec).clamp(0.0, 1.0);
        let env = attack_envelope(t, spec.attack_ms) * release_env;
        let motor = phase.sin() * 0.55 + (phase * 2.0).sin() * 0.25 + rng.next_bipolar() * 0.14;
        *dst += lp.process(motor) * env * spec.gain;
    }
}

fn finalize_i16(buf: &[f32]) -> Vec<i16> {
    buf.iter()
        .map(|&s| (s.tanh() * MAX_AMPLITUDE).clamp(-32_767.0, 32_767.0) as i16)
        .collect()
}

fn synth_tick() -> Vec<i16> {
    let mut buf = vec![0.0f32; samples_for_ms(TICK_MS)];
    let mut rng = Xorshift32::new(0x1357_2468);
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 0,
            dur_ms: 14,
            low_hz: 1_200.0,
            high_hz: 4_800.0,
            attack_ms: 0.2,
            decay_rate: 310.0,
            gain: 0.55,
        },
    );
    add_swept_thump(
        &mut buf,
        SweptThumpSpec {
            start_ms: 0,
            dur_ms: 12,
            f_start_hz: 520.0,
            f_end_hz: 210.0,
            sweep_rate: 180.0,
            attack_ms: 0.2,
            decay_rate: 280.0,
            gain: 0.28,
        },
    );
    finalize_i16(&buf)
}

fn synth_shelf_switch() -> Vec<i16> {
    let mut buf = vec![0.0f32; samples_for_ms(SHELF_SWITCH_MS)];
    let mut rng = Xorshift32::new(0x2468_ACE1);
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 0,
            dur_ms: 48,
            low_hz: 450.0,
            high_hz: 1_900.0,
            attack_ms: 8.0,
            decay_rate: 62.0,
            gain: 0.48,
        },
    );
    add_swept_thump(
        &mut buf,
        SweptThumpSpec {
            start_ms: 26,
            dur_ms: 34,
            f_start_hz: 210.0,
            f_end_hz: 95.0,
            sweep_rate: 105.0,
            attack_ms: 0.6,
            decay_rate: 135.0,
            gain: 0.34,
        },
    );
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 28,
            dur_ms: 16,
            low_hz: 950.0,
            high_hz: 3_200.0,
            attack_ms: 0.4,
            decay_rate: 220.0,
            gain: 0.26,
        },
    );
    finalize_i16(&buf)
}

fn synth_insert_lift() -> Vec<i16> {
    let mut buf = vec![0.0f32; samples_for_ms(INSERT_LIFT_MS)];
    let mut rng = Xorshift32::new(0x5A17_C0DE);
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 0,
            dur_ms: 14,
            low_hz: 1_400.0,
            high_hz: 4_600.0,
            attack_ms: 0.2,
            decay_rate: 270.0,
            gain: 0.52,
        },
    );
    add_swept_thump(
        &mut buf,
        SweptThumpSpec {
            start_ms: 0,
            dur_ms: 14,
            f_start_hz: 310.0,
            f_end_hz: 145.0,
            sweep_rate: 150.0,
            attack_ms: 0.3,
            decay_rate: 210.0,
            gain: 0.26,
        },
    );
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 6,
            dur_ms: 46,
            low_hz: 520.0,
            high_hz: 2_300.0,
            attack_ms: 6.0,
            decay_rate: 68.0,
            gain: 0.32,
        },
    );
    finalize_i16(&buf)
}

fn synth_insert_chunk() -> Vec<i16> {
    let mut buf = vec![0.0f32; samples_for_ms(INSERT_CHUNK_MS)];
    let mut rng = Xorshift32::new(0xC4A2_71D9);

    // Stage 1 (0ms): guide-rail plastic snap + short woody knock
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 0,
            dur_ms: 20,
            low_hz: 1_600.0,
            high_hz: 5_400.0,
            attack_ms: 0.2,
            decay_rate: 250.0,
            gain: 0.56,
        },
    );
    add_swept_thump(
        &mut buf,
        SweptThumpSpec {
            start_ms: 0,
            dur_ms: 20,
            f_start_hz: 350.0,
            f_end_hz: 145.0,
            sweep_rate: 145.0,
            attack_ms: 0.4,
            decay_rate: 195.0,
            gain: 0.42,
        },
    );

    // Stage 2 (~48ms): deep body thud + muted shell knock + pin-connector lock click
    add_swept_thump(
        &mut buf,
        SweptThumpSpec {
            start_ms: 48,
            dur_ms: 115,
            f_start_hz: 160.0,
            f_end_hz: 46.0,
            sweep_rate: 52.0,
            attack_ms: 1.2,
            decay_rate: 38.0,
            gain: 0.82,
        },
    );
    add_swept_thump(
        &mut buf,
        SweptThumpSpec {
            start_ms: 48,
            dur_ms: 26,
            f_start_hz: 280.0,
            f_end_hz: 110.0,
            sweep_rate: 120.0,
            attack_ms: 0.5,
            decay_rate: 160.0,
            gain: 0.36,
        },
    );
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 50,
            dur_ms: 16,
            low_hz: 2_000.0,
            high_hz: 6_000.0,
            attack_ms: 0.2,
            decay_rate: 265.0,
            gain: 0.62,
        },
    );

    // Subtle settle click (~95ms)
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 95,
            dur_ms: 16,
            low_hz: 1_100.0,
            high_hz: 3_400.0,
            attack_ms: 0.4,
            decay_rate: 235.0,
            gain: 0.24,
        },
    );
    add_swept_thump(
        &mut buf,
        SweptThumpSpec {
            start_ms: 95,
            dur_ms: 18,
            f_start_hz: 175.0,
            f_end_hz: 78.0,
            sweep_rate: 115.0,
            attack_ms: 0.4,
            decay_rate: 190.0,
            gain: 0.18,
        },
    );

    finalize_i16(&buf)
}

fn synth_eject() -> Vec<i16> {
    let mut buf = vec![0.0f32; samples_for_ms(EJECT_MS)];
    let mut rng = Xorshift32::new(0xE1EC_7001);
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 0,
            dur_ms: 16,
            low_hz: 1_700.0,
            high_hz: 5_200.0,
            attack_ms: 0.2,
            decay_rate: 250.0,
            gain: 0.50,
        },
    );
    add_swept_thump(
        &mut buf,
        SweptThumpSpec {
            start_ms: 4,
            dur_ms: 36,
            f_start_hz: 135.0,
            f_end_hz: 230.0,
            sweep_rate: 85.0,
            attack_ms: 0.6,
            decay_rate: 115.0,
            gain: 0.44,
        },
    );
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 12,
            dur_ms: 68,
            low_hz: 620.0,
            high_hz: 2_600.0,
            attack_ms: 5.0,
            decay_rate: 52.0,
            gain: 0.34,
        },
    );
    finalize_i16(&buf)
}

fn synth_toggle() -> Vec<i16> {
    let mut buf = vec![0.0f32; samples_for_ms(TOGGLE_MS)];
    let mut rng = Xorshift32::new(0x7066_1E55);
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 0,
            dur_ms: 10,
            low_hz: 1_300.0,
            high_hz: 3_900.0,
            attack_ms: 0.2,
            decay_rate: 320.0,
            gain: 0.34,
        },
    );
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 9,
            dur_ms: 16,
            low_hz: 1_700.0,
            high_hz: 5_100.0,
            attack_ms: 0.2,
            decay_rate: 245.0,
            gain: 0.56,
        },
    );
    add_swept_thump(
        &mut buf,
        SweptThumpSpec {
            start_ms: 9,
            dur_ms: 18,
            f_start_hz: 440.0,
            f_end_hz: 185.0,
            sweep_rate: 160.0,
            attack_ms: 0.3,
            decay_rate: 210.0,
            gain: 0.30,
        },
    );
    finalize_i16(&buf)
}

fn synth_back() -> Vec<i16> {
    let mut buf = vec![0.0f32; samples_for_ms(BACK_MS)];
    let mut rng = Xorshift32::new(0xBAC4_0042);
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 0,
            dur_ms: 22,
            low_hz: 520.0,
            high_hz: 1_850.0,
            attack_ms: 0.4,
            decay_rate: 180.0,
            gain: 0.40,
        },
    );
    add_swept_thump(
        &mut buf,
        SweptThumpSpec {
            start_ms: 0,
            dur_ms: 28,
            f_start_hz: 245.0,
            f_end_hz: 92.0,
            sweep_rate: 120.0,
            attack_ms: 0.4,
            decay_rate: 145.0,
            gain: 0.42,
        },
    );
    finalize_i16(&buf)
}

fn synth_disc_case_open() -> Vec<i16> {
    let mut buf = vec![0.0f32; samples_for_ms(DISC_CASE_OPEN_MS)];
    let mut rng = Xorshift32::new(0xD15C_09E1);

    // Clear-plastic clasp click-pop
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 0,
            dur_ms: 14,
            low_hz: 2_100.0,
            high_hz: 6_200.0,
            attack_ms: 0.2,
            decay_rate: 290.0,
            gain: 0.60,
        },
    );
    add_swept_thump(
        &mut buf,
        SweptThumpSpec {
            start_ms: 0,
            dur_ms: 16,
            f_start_hz: 620.0,
            f_end_hz: 240.0,
            sweep_rate: 190.0,
            attack_ms: 0.2,
            decay_rate: 240.0,
            gain: 0.34,
        },
    );

    // Subtle plastic hinge creak
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 18,
            dur_ms: 48,
            low_hz: 900.0,
            high_hz: 2_600.0,
            attack_ms: 6.0,
            decay_rate: 62.0,
            gain: 0.22,
        },
    );
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 42,
            dur_ms: 22,
            low_hz: 1_500.0,
            high_hz: 3_600.0,
            attack_ms: 2.0,
            decay_rate: 140.0,
            gain: 0.16,
        },
    );
    finalize_i16(&buf)
}

fn synth_disc_pop() -> Vec<i16> {
    let mut buf = vec![0.0f32; samples_for_ms(DISC_POP_MS)];
    let mut rng = Xorshift32::new(0xD15C_9090);

    // Light spindle-rosette release pop
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 0,
            dur_ms: 15,
            low_hz: 1_650.0,
            high_hz: 5_200.0,
            attack_ms: 0.2,
            decay_rate: 260.0,
            gain: 0.50,
        },
    );
    add_swept_thump(
        &mut buf,
        SweptThumpSpec {
            start_ms: 2,
            dur_ms: 24,
            f_start_hz: 240.0,
            f_end_hz: 380.0,
            sweep_rate: 140.0,
            attack_ms: 0.4,
            decay_rate: 175.0,
            gain: 0.34,
        },
    );
    finalize_i16(&buf)
}

fn synth_disc_insert() -> Vec<i16> {
    let mut buf = vec![0.0f32; samples_for_ms(DISC_INSERT_MS)];
    let mut rng = Xorshift32::new(0xD15C_1157);

    // Soft motorized slot-load whir
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 0,
            dur_ms: 110,
            low_hz: 320.0,
            high_hz: 1_450.0,
            attack_ms: 12.0,
            decay_rate: 22.0,
            gain: 0.38,
        },
    );

    // Muted intake latch click (~75ms)
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 75,
            dur_ms: 18,
            low_hz: 1_200.0,
            high_hz: 3_900.0,
            attack_ms: 0.4,
            decay_rate: 220.0,
            gain: 0.44,
        },
    );
    add_swept_thump(
        &mut buf,
        SweptThumpSpec {
            start_ms: 75,
            dur_ms: 34,
            f_start_hz: 190.0,
            f_end_hz: 72.0,
            sweep_rate: 105.0,
            attack_ms: 0.6,
            decay_rate: 125.0,
            gain: 0.42,
        },
    );

    // Gentle rising optical spin-up hum (95 -> 210 Hz, very soft & filtered)
    add_filtered_hum(
        &mut buf,
        &mut rng,
        FilteredHumSpec {
            start_ms: 82,
            dur_ms: 175,
            f_start_hz: 95.0,
            f_end_hz: 210.0,
            lp_hz: 340.0,
            attack_ms: 28.0,
            release_ms: 48.0,
            gain: 0.24,
        },
    );

    // Subtle optical-pickup double-tick (~195ms & ~225ms)
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 195,
            dur_ms: 10,
            low_hz: 2_200.0,
            high_hz: 5_800.0,
            attack_ms: 0.2,
            decay_rate: 340.0,
            gain: 0.24,
        },
    );
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 225,
            dur_ms: 10,
            low_hz: 2_400.0,
            high_hz: 6_000.0,
            attack_ms: 0.2,
            decay_rate: 350.0,
            gain: 0.20,
        },
    );

    finalize_i16(&buf)
}

fn synth_disc_eject() -> Vec<i16> {
    let mut buf = vec![0.0f32; samples_for_ms(DISC_EJECT_MS)];
    let mut rng = Xorshift32::new(0xD15C_E1EC);

    // Brief falling optical spin-down
    add_filtered_hum(
        &mut buf,
        &mut rng,
        FilteredHumSpec {
            start_ms: 0,
            dur_ms: 72,
            f_start_hz: 195.0,
            f_end_hz: 82.0,
            lp_hz: 320.0,
            attack_ms: 6.0,
            release_ms: 24.0,
            gain: 0.24,
        },
    );

    // Motorized slide-out whir
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 16,
            dur_ms: 95,
            low_hz: 380.0,
            high_hz: 1_750.0,
            attack_ms: 10.0,
            decay_rate: 28.0,
            gain: 0.36,
        },
    );

    // Soft stop click
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 104,
            dur_ms: 16,
            low_hz: 1_100.0,
            high_hz: 3_400.0,
            attack_ms: 0.3,
            decay_rate: 230.0,
            gain: 0.32,
        },
    );
    add_swept_thump(
        &mut buf,
        SweptThumpSpec {
            start_ms: 104,
            dur_ms: 22,
            f_start_hz: 210.0,
            f_end_hz: 96.0,
            sweep_rate: 125.0,
            attack_ms: 0.4,
            decay_rate: 165.0,
            gain: 0.26,
        },
    );

    finalize_i16(&buf)
}

fn synth_disc_snap_in() -> Vec<i16> {
    let mut buf = vec![0.0f32; samples_for_ms(DISC_SNAP_IN_MS)];
    let mut rng = Xorshift32::new(0xD15C_5A91);

    // Crisp spindle-hub snap-back click
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 0,
            dur_ms: 14,
            low_hz: 1_850.0,
            high_hz: 5_600.0,
            attack_ms: 0.2,
            decay_rate: 270.0,
            gain: 0.56,
        },
    );
    add_swept_thump(
        &mut buf,
        SweptThumpSpec {
            start_ms: 0,
            dur_ms: 22,
            f_start_hz: 390.0,
            f_end_hz: 165.0,
            sweep_rate: 160.0,
            attack_ms: 0.3,
            decay_rate: 195.0,
            gain: 0.38,
        },
    );
    finalize_i16(&buf)
}

fn synth_disc_case_close() -> Vec<i16> {
    let mut buf = vec![0.0f32; samples_for_ms(DISC_CASE_CLOSE_MS)];
    let mut rng = Xorshift32::new(0xD15C_C105);

    // Hollow clear-plastic jewel-case clack-snap shut
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 0,
            dur_ms: 18,
            low_hz: 1_800.0,
            high_hz: 5_800.0,
            attack_ms: 0.2,
            decay_rate: 250.0,
            gain: 0.58,
        },
    );
    add_swept_thump(
        &mut buf,
        SweptThumpSpec {
            start_ms: 0,
            dur_ms: 28,
            f_start_hz: 480.0,
            f_end_hz: 190.0,
            sweep_rate: 145.0,
            attack_ms: 0.3,
            decay_rate: 155.0,
            gain: 0.44,
        },
    );
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 18,
            dur_ms: 14,
            low_hz: 2_300.0,
            high_hz: 6_200.0,
            attack_ms: 0.2,
            decay_rate: 290.0,
            gain: 0.34,
        },
    );
    finalize_i16(&buf)
}

fn synth_label_print() -> Vec<i16> {
    let mut buf = vec![0.0f32; samples_for_ms(LABEL_PRINT_MS)];
    let mut rng = Xorshift32::new(0x57A0_9107);

    // Tactile pad press + warm low thump + crisp adhesive lock-in
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 0,
            dur_ms: 12,
            low_hz: 900.0,
            high_hz: 3_200.0,
            attack_ms: 0.3,
            decay_rate: 220.0,
            gain: 0.42,
        },
    );
    add_swept_thump(
        &mut buf,
        SweptThumpSpec {
            start_ms: 0,
            dur_ms: 52,
            f_start_hz: 240.0,
            f_end_hz: 82.0,
            sweep_rate: 120.0,
            attack_ms: 0.4,
            decay_rate: 95.0,
            gain: 0.62,
        },
    );
    add_swept_thump(
        &mut buf,
        SweptThumpSpec {
            start_ms: 28,
            dur_ms: 68,
            f_start_hz: 784.0,
            f_end_hz: 1_046.5,
            sweep_rate: 95.0,
            attack_ms: 1.5,
            decay_rate: 52.0,
            gain: 0.24,
        },
    );
    finalize_i16(&buf)
}

fn synth_printer_feed_tick() -> Vec<i16> {
    let mut buf = vec![0.0f32; samples_for_ms(PRINTER_FEED_TICK_MS)];
    let mut rng = Xorshift32::new(0xFEED_71C5);

    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 0,
            dur_ms: 10,
            low_hz: 2_600.0,
            high_hz: 6_200.0,
            attack_ms: 0.2,
            decay_rate: 310.0,
            gain: 0.32,
        },
    );
    add_swept_thump(
        &mut buf,
        SweptThumpSpec {
            start_ms: 2,
            dur_ms: 18,
            f_start_hz: 460.0,
            f_end_hz: 210.0,
            sweep_rate: 220.0,
            attack_ms: 0.2,
            decay_rate: 230.0,
            gain: 0.28,
        },
    );
    finalize_i16(&buf)
}

fn synth_printer_motor() -> Vec<i16> {
    const STEP_COUNT: u32 = 6;
    const STEP_MS: u32 = PRINTER_MOTOR_MS / STEP_COUNT;

    let mut buf = vec![0.0f32; samples_for_ms(PRINTER_MOTOR_MS)];
    let mut rng = Xorshift32::new(0x0E10_7088);

    for step in 0..STEP_COUNT {
        let start_ms = step * STEP_MS;
        let step_f = step as f32;
        add_swept_thump(
            &mut buf,
            SweptThumpSpec {
                start_ms,
                dur_ms: STEP_MS.saturating_sub(6),
                f_start_hz: 170.0 + step_f * 10.0,
                f_end_hz: 145.0 + step_f * 8.0,
                sweep_rate: 48.0,
                attack_ms: 2.0,
                decay_rate: 30.0,
                gain: 0.24,
            },
        );
        add_noise_burst(
            &mut buf,
            &mut rng,
            NoiseBurstSpec {
                start_ms,
                dur_ms: 22,
                low_hz: 1_900.0,
                high_hz: 4_800.0,
                attack_ms: 0.5,
                decay_rate: 150.0,
                gain: 0.14,
            },
        );
    }
    finalize_i16(&buf)
}

fn synth_printer_snip() -> Vec<i16> {
    let mut buf = vec![0.0f32; samples_for_ms(PRINTER_SNIP_MS)];
    let mut rng = Xorshift32::new(0x5C15_5089);

    // Crisp perforated tear transient followed by a papery peel/slide whisper
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 0,
            dur_ms: 22,
            low_hz: 2_600.0,
            high_hz: 7_200.0,
            attack_ms: 0.4,
            decay_rate: 175.0,
            gain: 0.40,
        },
    );
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 14,
            dur_ms: 112,
            low_hz: 1_150.0,
            high_hz: 4_200.0,
            attack_ms: 14.0,
            decay_rate: 28.0,
            gain: 0.36,
        },
    );
    add_noise_burst(
        &mut buf,
        &mut rng,
        NoiseBurstSpec {
            start_ms: 48,
            dur_ms: 72,
            low_hz: 2_200.0,
            high_hz: 5_800.0,
            attack_ms: 10.0,
            decay_rate: 44.0,
            gain: 0.22,
        },
    );
    finalize_i16(&buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn printer_sfx_synthesize_nonempty_waveforms() {
        let cases = [
            (synth_label_print(), LABEL_PRINT_MS),
            (synth_printer_feed_tick(), PRINTER_FEED_TICK_MS),
            (synth_printer_motor(), PRINTER_MOTOR_MS),
            (synth_printer_snip(), PRINTER_SNIP_MS),
        ];
        for (wave, ms) in cases {
            assert_eq!(wave.len(), samples_for_ms(ms));
            assert!(wave.iter().any(|&s| s != 0));
        }
    }
}
