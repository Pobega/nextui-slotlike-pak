use std::ffi::CString;
use std::fs::{self, OpenOptions};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::io::RawFd;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use crate::audio::SoundBank;
use crate::config::NextUiPaths;
use crate::sdl::{self, Color, SdlRenderer};

const EVDEV_SCAN_MAX: usize = 8;
const EVDEV_RESCAN_INTERVAL_MS: u32 = 2000;
const EV_KEY: u16 = 0x01;
const KEY_POWER: u16 = 116;

const POWER_TAP_MAX_MS: u32 = 1200;
const POWER_HOLD_MIN_MS: u32 = 1500;

const HALLKEY_PATH: &str = "/sys/class/power_supply/axp2202-battery/hallkey";
const WORK_LED_PATH: &str = "/sys/class/power_supply/axp2202-battery/work_led";
const FB0_BLANK_PATH: &str = "/sys/class/graphics/fb0/blank";
const POWER_SUPPLY_DIR: &str = "/sys/class/power_supply";
const DISP_DEV_PATH: &str = "/dev/disp";

const DISP_LCD_SET_BRIGHTNESS: libc::Ioctl = 0x102 as libc::Ioctl;
const DISP_LCD_GET_BRIGHTNESS: libc::Ioctl = 0x103 as libc::Ioctl;
const DEFAULT_BRIGHTNESS_FALLBACK: usize = 128;
const TG5040_WAKE_KICKSTART_BRIGHTNESS: usize = 8;

const DEFAULT_SUSPEND_TIMEOUT_SECS: u64 = 30;
const WAKE_POLL_INTERVAL_MS: u64 = 100;
const MONITOR_PROCS: &[&str] = &["keymon.elf", "batmon.elf", "audiomon.elf"];

#[repr(C)]
#[derive(Clone, Copy)]
struct LinuxInputEvent {
    tv_sec: libc::time_t,
    tv_usec: libc::suseconds_t,
    type_: u16,
    code: u16,
    value: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerEvent {
    Sleep,
    PowerOff,
}

#[derive(Clone, Copy, Debug)]
pub struct PowerStateMachine {
    pressed_at_ms: Option<u32>,
    power_off_fired: bool,
    last_lid_open: Option<bool>,
}

impl PowerStateMachine {
    pub fn new(initial_lid_open: Option<bool>) -> Self {
        Self {
            pressed_at_ms: None,
            power_off_fired: false,
            last_lid_open: initial_lid_open,
        }
    }

    pub fn on_power_key(&mut self, value: i32, now_ms: u32) -> Option<PowerEvent> {
        if value != 0 {
            if self.pressed_at_ms.is_none() {
                self.pressed_at_ms = Some(now_ms);
                self.power_off_fired = false;
            }
            return self.poll_hold(now_ms);
        }

        let Some(pressed_at) = self.pressed_at_ms.take() else {
            self.power_off_fired = false;
            return None;
        };
        let was_power_off = self.power_off_fired;
        self.power_off_fired = false;

        if !was_power_off && now_ms.saturating_sub(pressed_at) < POWER_TAP_MAX_MS {
            Some(PowerEvent::Sleep)
        } else {
            None
        }
    }

    pub fn poll_hold(&mut self, now_ms: u32) -> Option<PowerEvent> {
        let pressed_at = self.pressed_at_ms?;
        if !self.power_off_fired && now_ms.saturating_sub(pressed_at) >= POWER_HOLD_MIN_MS {
            self.power_off_fired = true;
            return Some(PowerEvent::PowerOff);
        }
        None
    }

    pub fn on_lid_state(&mut self, lid_open: Option<bool>) -> Option<PowerEvent> {
        let closed_transition = matches!((self.last_lid_open, lid_open), (Some(true), Some(false)));
        if lid_open.is_some() {
            self.last_lid_open = lid_open;
        }
        closed_transition.then_some(PowerEvent::Sleep)
    }

    pub fn reset_after_wake(&mut self, lid_open: Option<bool>) {
        self.pressed_at_ms = None;
        self.power_off_fired = false;
        if lid_open.is_some() {
            self.last_lid_open = lid_open;
        }
    }
}

pub struct PowerMonitor {
    enabled: bool,
    evdev_fds: [Option<RawFd>; EVDEV_SCAN_MAX],
    last_evdev_scan_ms: u32,
    state: PowerStateMachine,
}

impl PowerMonitor {
    pub fn new(enabled: bool) -> Self {
        let initial_lid = if enabled { read_hallkey_open() } else { None };
        let mut monitor = Self {
            enabled,
            evdev_fds: [None; EVDEV_SCAN_MAX],
            last_evdev_scan_ms: 0,
            state: PowerStateMachine::new(initial_lid),
        };
        if enabled {
            monitor.scan_evdev(0);
        }
        monitor
    }

    pub fn poll(&mut self, now_ms: u32) -> Option<PowerEvent> {
        if !self.enabled {
            return None;
        }
        self.scan_evdev(now_ms);
        if let Some(ev) = self.poll_evdev_power_key(now_ms) {
            return Some(ev);
        }
        if let Some(ev) = self.state.poll_hold(now_ms) {
            return Some(ev);
        }
        self.state.on_lid_state(read_hallkey_open())
    }

    pub fn drain_evdev(&mut self) {
        let mut buf = [LinuxInputEvent {
            tv_sec: 0,
            tv_usec: 0,
            type_: 0,
            code: 0,
            value: 0,
        }; 32];
        let event_size = std::mem::size_of::<LinuxInputEvent>();
        for idx in 0..EVDEV_SCAN_MAX {
            let Some(fd) = self.evdev_fds[idx] else {
                continue;
            };
            while unsafe {
                libc::read(
                    fd,
                    buf.as_mut_ptr() as *mut libc::c_void,
                    buf.len() * event_size,
                )
            } > 0
            {}
        }
    }

    fn scan_evdev(&mut self, now_ms: u32) {
        if self.last_evdev_scan_ms != 0
            && now_ms.saturating_sub(self.last_evdev_scan_ms) < EVDEV_RESCAN_INTERVAL_MS
        {
            return;
        }
        self.last_evdev_scan_ms = now_ms.max(1);

        for idx in 0..EVDEV_SCAN_MAX {
            let path = format!("/dev/input/event{idx}");
            let exists = fs::metadata(&path).is_ok();
            match (self.evdev_fds[idx], exists) {
                (None, true) => {
                    self.evdev_fds[idx] = open_evdev_nonblock(&path);
                }
                (Some(fd), false) => {
                    unsafe {
                        libc::close(fd);
                    }
                    self.evdev_fds[idx] = None;
                }
                _ => {}
            }
        }
    }

    fn poll_evdev_power_key(&mut self, now_ms: u32) -> Option<PowerEvent> {
        let mut buf = [LinuxInputEvent {
            tv_sec: 0,
            tv_usec: 0,
            type_: 0,
            code: 0,
            value: 0,
        }; 32];
        let event_size = std::mem::size_of::<LinuxInputEvent>();

        for idx in 0..EVDEV_SCAN_MAX {
            let Some(fd) = self.evdev_fds[idx] else {
                continue;
            };
            loop {
                let bytes = unsafe {
                    libc::read(
                        fd,
                        buf.as_mut_ptr() as *mut libc::c_void,
                        buf.len() * event_size,
                    )
                };
                if bytes <= 0 {
                    break;
                }
                let count = (bytes as usize) / event_size;
                for ev in &buf[..count] {
                    if ev.type_ == EV_KEY && ev.code == KEY_POWER {
                        if let Some(power_ev) = self.state.on_power_key(ev.value, now_ms) {
                            return Some(power_ev);
                        }
                    }
                }
            }
        }
        None
    }

    fn poll_power_key_released(&self) -> bool {
        let mut buf = [LinuxInputEvent {
            tv_sec: 0,
            tv_usec: 0,
            type_: 0,
            code: 0,
            value: 0,
        }; 32];
        let event_size = std::mem::size_of::<LinuxInputEvent>();

        for idx in 0..EVDEV_SCAN_MAX {
            let Some(fd) = self.evdev_fds[idx] else {
                continue;
            };
            loop {
                let bytes = unsafe {
                    libc::read(
                        fd,
                        buf.as_mut_ptr() as *mut libc::c_void,
                        buf.len() * event_size,
                    )
                };
                if bytes <= 0 {
                    break;
                }
                let count = (bytes as usize) / event_size;
                for ev in &buf[..count] {
                    if ev.type_ == EV_KEY && ev.code == KEY_POWER && ev.value == 0 {
                        return true;
                    }
                }
            }
        }
        false
    }
}

impl Drop for PowerMonitor {
    fn drop(&mut self) {
        for slot in &mut self.evdev_fds {
            if let Some(fd) = slot.take() {
                unsafe {
                    libc::close(fd);
                }
            }
        }
    }
}

pub fn enter_sleep_and_wait_for_wake(
    paths: &NextUiPaths,
    monitor: &mut PowerMonitor,
    sfx: &mut SoundBank,
    renderer: &SdlRenderer,
) {
    sfx.suspend();
    renderer.clear(Color::rgb(0, 0, 0));
    renderer.present();

    let saved_brightness = read_disp_brightness();
    write_sysfs_best_effort(WORK_LED_PATH, "0");
    set_disp_brightness(0);
    write_sysfs_best_effort(FB0_BLANK_PATH, "1");

    signal_monitors("-STOP");
    unsafe {
        libc::sync();
    }
    monitor.drain_evdev();

    wait_until_wake(paths, monitor);

    signal_monitors("-CONT");
    sfx.resume();
    monitor.drain_evdev();
    monitor.state.reset_after_wake(read_hallkey_open());
    while sdl::poll_event().is_some() {}

    write_sysfs_best_effort(FB0_BLANK_PATH, "0");
    write_sysfs_best_effort(WORK_LED_PATH, "1");
    restore_disp_brightness(&paths.platform, saved_brightness);

    let sync_bin = paths.system.join("bin").join("syncsettings.elf");
    if is_executable(&sync_bin) {
        thread::spawn(move || {
            let _ = Command::new(&sync_bin).status();
        });
    }
}

fn wait_until_wake(paths: &NextUiPaths, monitor: &PowerMonitor) {
    let suspend_timeout = read_suspend_timeout(paths);
    let suspend_bin = paths.system.join("bin").join("suspend");
    let sleep_start = Instant::now();
    let mut prev_lid_open = read_hallkey_open();
    let mut suspend_attempted = false;

    loop {
        thread::sleep(Duration::from_millis(WAKE_POLL_INTERVAL_MS));

        let cur_lid_open = read_hallkey_open();
        if matches!((prev_lid_open, cur_lid_open), (Some(false), Some(true))) {
            break;
        }
        if cur_lid_open.is_some() {
            prev_lid_open = cur_lid_open;
        }

        let key_released = monitor.poll_power_key_released();
        if key_released && cur_lid_open != Some(false) {
            break;
        }

        if !suspend_attempted {
            if let Some(timeout) = suspend_timeout {
                if sleep_start.elapsed() >= timeout && !is_charging_or_usb_powered() {
                    suspend_attempted = true;
                    if is_executable(&suspend_bin) {
                        if let Ok(status) = Command::new(&suspend_bin).status() {
                            if status.success() {
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn parse_hallkey_value(raw: &str) -> Option<bool> {
    match raw.trim() {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

fn read_hallkey_open() -> Option<bool> {
    let raw = fs::read_to_string(HALLKEY_PATH).ok()?;
    parse_hallkey_value(&raw)
}

pub fn read_suspend_timeout(paths: &NextUiPaths) -> Option<Duration> {
    let candidates = [
        paths
            .shared_userdata
            .join(".minui")
            .join("minuisettings.txt"),
        paths.userdata.join(".minui").join("minuisettings.txt"),
        paths.shared_userdata.join("minuisettings.txt"),
    ];
    for path in candidates {
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Some(parsed) = parse_suspend_timeout_cfg(&raw) {
                return parsed;
            }
        }
    }
    Some(Duration::from_secs(DEFAULT_SUSPEND_TIMEOUT_SECS))
}

pub fn parse_suspend_timeout_cfg(raw: &str) -> Option<Option<Duration>> {
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((key, val)) = trimmed.split_once('=') else {
            continue;
        };
        if key.trim() == "suspendTimeout" {
            if let Ok(secs) = val.trim().parse::<u64>() {
                return Some((secs > 0).then(|| Duration::from_secs(secs)));
            }
        }
    }
    None
}

fn is_charging_or_usb_powered() -> bool {
    let Ok(entries) = fs::read_dir(POWER_SUPPLY_DIR) else {
        return false;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        if let Ok(status) = fs::read_to_string(dir.join("status")) {
            if status.trim().eq_ignore_ascii_case("Charging") {
                return true;
            }
        }
        let online = fs::read_to_string(dir.join("online"))
            .map(|s| s.trim() == "1")
            .unwrap_or(false);
        if online {
            let supply_type = fs::read_to_string(dir.join("type")).unwrap_or_default();
            let dir_name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            let is_external = !supply_type.trim().eq_ignore_ascii_case("Battery")
                && (!supply_type.trim().is_empty()
                    || dir_name.contains("usb")
                    || dir_name.contains("ac"));
            if is_external {
                return true;
            }
        }
    }
    false
}

fn read_disp_brightness() -> usize {
    let Ok(file) = OpenOptions::new()
        .read(true)
        .write(true)
        .open(DISP_DEV_PATH)
    else {
        return DEFAULT_BRIGHTNESS_FALLBACK;
    };
    use std::os::unix::io::AsRawFd;
    let mut param = [0usize; 4];
    let rc = unsafe {
        libc::ioctl(
            file.as_raw_fd(),
            DISP_LCD_GET_BRIGHTNESS,
            param.as_mut_ptr(),
        )
    };
    if rc > 0 {
        rc as usize
    } else {
        DEFAULT_BRIGHTNESS_FALLBACK
    }
}

fn set_disp_brightness(brightness: usize) {
    let Ok(file) = OpenOptions::new()
        .read(true)
        .write(true)
        .open(DISP_DEV_PATH)
    else {
        return;
    };
    use std::os::unix::io::AsRawFd;
    let mut param = [0usize, brightness, 0, 0];
    unsafe {
        libc::ioctl(
            file.as_raw_fd(),
            DISP_LCD_SET_BRIGHTNESS,
            param.as_mut_ptr(),
        );
    }
}

fn restore_disp_brightness(platform: &str, saved_brightness: usize) {
    if platform == "tg5040" {
        set_disp_brightness(TG5040_WAKE_KICKSTART_BRIGHTNESS);
    }
    set_disp_brightness(saved_brightness);
}

fn write_sysfs_best_effort(path: &str, val: &str) {
    let _ = fs::write(path, val);
}

fn signal_monitors(signal: &str) {
    let _ = Command::new("killall")
        .arg(signal)
        .args(MONITOR_PROCS)
        .status();
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path)
        .map(|m| m.is_file() && (m.permissions().mode() & 0o111) != 0)
        .unwrap_or(false)
}

fn open_evdev_nonblock(path: &str) -> Option<RawFd> {
    let c_path = CString::new(path).ok()?;
    let fd = unsafe {
        libc::open(
            c_path.as_ptr(),
            libc::O_RDONLY | libc::O_NONBLOCK | libc::O_CLOEXEC,
        )
    };
    if fd < 0 {
        None
    } else {
        Some(fd)
    }
}
