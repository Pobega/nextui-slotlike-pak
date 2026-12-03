use std::ffi::CString;
use std::fs;
use std::os::unix::io::RawFd;

use crate::sdl::{
    self, SdlJoystick, SDL_HAT_DOWN, SDL_HAT_LEFT, SDL_HAT_RIGHT, SDL_HAT_UP, SDL_JOYAXISMOTION,
    SDL_JOYBUTTONDOWN, SDL_JOYBUTTONUP, SDL_JOYDEVICEADDED, SDL_JOYHATMOTION, SDL_KEYDOWN,
    SDL_KEYUP, SDL_PRESSED, SDL_QUIT, SDLK_A, SDLK_BACKSPACE, SDLK_C, SDLK_D, SDLK_DOWN, SDLK_E,
    SDLK_ESCAPE, SDLK_F, SDLK_LEFT, SDLK_LEFTBRACKET, SDLK_M, SDLK_Q, SDLK_RETURN, SDLK_RIGHT,
    SDLK_RIGHTBRACKET, SDLK_S, SDLK_SPACE, SDLK_TAB, SDLK_UP, SDLK_W, SDLK_X, SDLK_Z,
};

const EVDEV_SCAN_MAX: usize = 8;
const EVDEV_RESCAN_INTERVAL_MS: u32 = 2000;
const REPEAT_DELAY_MS: u32 = 280;
const REPEAT_INTERVAL_MS: u32 = 85;
const JOY_AXIS_DEADZONE: i16 = 16000;

const EV_KEY: u16 = 0x01;
const EV_ABS: u16 = 0x03;

const CODE_UP: u16 = 103;
const CODE_DOWN: u16 = 108;
const CODE_LEFT: u16 = 105;
const CODE_RIGHT: u16 = 106;
const CODE_VOL_DOWN: u16 = 114;
const CODE_VOL_UP: u16 = 115;
const H700_CODE_A: u16 = 304;
const H700_CODE_B: u16 = 305;
const H700_CODE_Y: u16 = 306;
const H700_CODE_X: u16 = 307;
const H700_CODE_L1: u16 = 308;
const H700_CODE_R1: u16 = 309;
const H700_CODE_SELECT: u16 = 310;
const H700_CODE_START: u16 = 311;
const H700_CODE_MENU: u16 = 312;
const CODE_MENU_ALT_IGNORED: u16 = 354;

const TRIMUI_CODE_B: u16 = 304;
const TRIMUI_CODE_SELECT: u16 = 314;
const TRIMUI_CODE_MENU: u16 = 316;

const MOD_HOLD_CONSUME_MS: u32 = 350;

const ABS_HAT0X: u16 = 16;
const ABS_HAT0Y: u16 = 17;

const JOY_BTN_0: u8 = 0;
const JOY_BTN_1: u8 = 1;
const JOY_BTN_2: u8 = 2;
const JOY_BTN_3: u8 = 3;
const JOY_BTN_4: u8 = 4;
const JOY_BTN_5: u8 = 5;
const JOY_BTN_6: u8 = 6;
const JOY_BTN_7: u8 = 7;
const JOY_BTN_8: u8 = 8;

const H700_BUILT_IN_JOY_NAME: &str = "ANBERNIC-keys";

const EVIOCGKEY_96: libc::Ioctl = 0x8060_4518u32 as libc::Ioctl;
const KEY_BITMASK_BYTES: usize = 96;

#[repr(C)]
#[derive(Clone, Copy)]
struct LinuxInputEvent {
    tv_sec: libc::time_t,
    tv_usec: libc::suseconds_t,
    type_: u16,
    code: u16,
    value: i32,
}

const _: () = assert!(std::mem::size_of::<LinuxInputEvent>() == 24);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputProfile {
    H700,
    Trimui,
}

impl InputProfile {
    pub fn from_platform(platform: &str) -> Self {
        match platform {
            "tg5040" | "tg5050" => Self::Trimui,
            _ => Self::H700,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum Action {
    Up = 0,
    Down = 1,
    Left = 2,
    Right = 3,
    Confirm = 4,
    Back = 5,
    Favorite = 6,
    Info = 7,
    ShelfPrev = 8,
    ShelfNext = 9,
    Menu = 10,
    Quit = 11,
}

const ACTION_COUNT: usize = 12;

const REPEATABLE_ACTIONS: &[Action] = &[
    Action::Up,
    Action::Down,
    Action::Left,
    Action::Right,
    Action::ShelfPrev,
    Action::ShelfNext,
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HardwareInput {
    pub vol_pressed: bool,
    pub brightness_mod_held: bool,
    pub colortemp_mod_held: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChordButtonState {
    pub down: bool,
    pub pressed_at_ms: u32,
    pub consumed_as_mod: bool,
}

impl ChordButtonState {
    pub fn update(&mut self, down: bool, vol_pressed: bool, now_ms: u32) -> bool {
        let mut trigger_tap = false;
        if down && !self.down {
            self.down = true;
            self.pressed_at_ms = now_ms;
            self.consumed_as_mod = vol_pressed;
        } else if down && self.down {
            if vol_pressed || now_ms.saturating_sub(self.pressed_at_ms) >= MOD_HOLD_CONSUME_MS {
                self.consumed_as_mod = true;
            }
        } else if !down && self.down {
            if !self.consumed_as_mod && !vol_pressed {
                trigger_tap = true;
            }
            self.down = false;
            self.pressed_at_ms = 0;
            self.consumed_as_mod = false;
        }
        trigger_tap
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct InputFrame {
    pub pressed: [bool; ACTION_COUNT],
    pub just_pressed: [bool; ACTION_COUNT],
    pub repeated: [bool; ACTION_COUNT],
    pub hardware: HardwareInput,
}

impl InputFrame {
    pub fn triggered(&self, action: Action) -> bool {
        self.just_pressed[action as usize] || self.repeated[action as usize]
    }

    pub fn just(&self, action: Action) -> bool {
        self.just_pressed[action as usize]
    }
}

pub struct InputManager {
    profile: InputProfile,
    evdev_fds: [Option<RawFd>; EVDEV_SCAN_MAX],
    last_evdev_scan_ms: u32,
    joysticks: Vec<SdlJoystick>,
    kb_state: [bool; ACTION_COUNT],
    evdev_state: [bool; ACTION_COUNT],
    joy_state: [bool; ACTION_COUNT],
    joy_hat_state: [bool; 4],
    joy_axis_state: [bool; 4],
    prev_combined: [bool; ACTION_COUNT],
    repeat_at_ms: [u32; ACTION_COUNT],
    evdev_menu_down: bool,
    evdev_select_down: bool,
    joy_menu_down: bool,
    joy_select_down: bool,
    vol_pressed_this_frame: bool,
    menu_chord: ChordButtonState,
    select_chord: ChordButtonState,
}

impl InputManager {
    pub fn new(platform: &str) -> Self {
        let profile = InputProfile::from_platform(platform);
        let mut mgr = Self {
            profile,
            evdev_fds: [None; EVDEV_SCAN_MAX],
            last_evdev_scan_ms: 0,
            joysticks: Vec::new(),
            kb_state: [false; ACTION_COUNT],
            evdev_state: [false; ACTION_COUNT],
            joy_state: [false; ACTION_COUNT],
            joy_hat_state: [false; 4],
            joy_axis_state: [false; 4],
            prev_combined: [false; ACTION_COUNT],
            repeat_at_ms: [0; ACTION_COUNT],
            evdev_menu_down: false,
            evdev_select_down: false,
            joy_menu_down: false,
            joy_select_down: false,
            vol_pressed_this_frame: false,
            menu_chord: ChordButtonState::default(),
            select_chord: ChordButtonState::default(),
        };
        mgr.scan_evdev(0);
        mgr.open_joysticks();
        mgr
    }

    pub fn poll(&mut self, now_ms: u32) -> InputFrame {
        self.vol_pressed_this_frame = false;
        self.scan_evdev(now_ms);
        self.poll_sdl_events();
        self.poll_evdev_events();

        let menu_down = self.evdev_menu_down || self.joy_menu_down;
        let select_down = self.evdev_select_down || self.joy_select_down;
        let menu_tap = self
            .menu_chord
            .update(menu_down, self.vol_pressed_this_frame, now_ms);
        let select_tap = self
            .select_chord
            .update(select_down, self.vol_pressed_this_frame, now_ms);

        let mut frame = InputFrame::default();
        for idx in 0..ACTION_COUNT {
            let down = self.kb_state[idx] || self.evdev_state[idx] || self.joy_state[idx];
            frame.pressed[idx] = down;
            if down && !self.prev_combined[idx] {
                frame.just_pressed[idx] = true;
                self.repeat_at_ms[idx] = now_ms.saturating_add(REPEAT_DELAY_MS);
            } else if down && is_repeatable_index(idx) && now_ms >= self.repeat_at_ms[idx] {
                frame.repeated[idx] = true;
                self.repeat_at_ms[idx] = now_ms.saturating_add(REPEAT_INTERVAL_MS);
            } else if !down {
                self.repeat_at_ms[idx] = 0;
            }
            self.prev_combined[idx] = down;
        }
        if menu_tap {
            frame.just_pressed[Action::Menu as usize] = true;
        }
        if select_tap {
            frame.just_pressed[Action::Info as usize] = true;
        }
        frame.hardware = HardwareInput {
            vol_pressed: self.vol_pressed_this_frame,
            brightness_mod_held: self.menu_chord.down,
            colortemp_mod_held: self.select_chord.down,
        };
        frame
    }

    pub fn drain(&mut self) {
        while sdl::poll_event().is_some() {}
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
        self.kb_state = [false; ACTION_COUNT];
        self.evdev_state = [false; ACTION_COUNT];
        self.joy_state = [false; ACTION_COUNT];
        self.joy_hat_state = [false; 4];
        self.joy_axis_state = [false; 4];
        self.prev_combined = [false; ACTION_COUNT];
        self.repeat_at_ms = [0; ACTION_COUNT];
        self.evdev_menu_down = false;
        self.evdev_select_down = false;
        self.joy_menu_down = false;
        self.joy_select_down = false;
        self.vol_pressed_this_frame = false;
        self.menu_chord.reset();
        self.select_chord.reset();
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

    fn open_joysticks(&mut self) {
        let all = sdl::SdlJoystick::open_all();
        self.joysticks = match self.profile {
            InputProfile::H700 => all
                .into_iter()
                .filter(|j| j.name != H700_BUILT_IN_JOY_NAME)
                .collect(),
            InputProfile::Trimui => all,
        };
    }

    fn poll_sdl_events(&mut self) {
        while let Some(ev) = sdl::poll_event() {
            let ev_type = unsafe { ev.type_ };
            match ev_type {
                SDL_QUIT => {
                    self.kb_state[Action::Quit as usize] = true;
                }
                SDL_KEYDOWN | SDL_KEYUP => {
                    let key = unsafe { ev.key };
                    if key.repeat != 0 {
                        continue;
                    }
                    let pressed = key.state == SDL_PRESSED;
                    if let Some(action) = map_sdl_keycode(key.keysym.sym) {
                        self.kb_state[action as usize] = pressed;
                    }
                }
                SDL_JOYDEVICEADDED => {
                    self.open_joysticks();
                }
                SDL_JOYBUTTONDOWN | SDL_JOYBUTTONUP => {
                    let jb = unsafe { ev.jbutton };
                    let pressed = jb.state == SDL_PRESSED;
                    if self.profile == InputProfile::Trimui {
                        if jb.button == JOY_BTN_8 {
                            self.joy_menu_down = pressed;
                            continue;
                        }
                        if jb.button == JOY_BTN_6 {
                            self.joy_select_down = pressed;
                            continue;
                        }
                    }
                    if let Some(action) = map_joy_button_for_profile(self.profile, jb.button) {
                        self.joy_state[action as usize] = pressed;
                    }
                }
                SDL_JOYHATMOTION => {
                    let jh = unsafe { ev.jhat };
                    self.joy_hat_state[0] = (jh.value & SDL_HAT_UP) != 0;
                    self.joy_hat_state[1] = (jh.value & SDL_HAT_DOWN) != 0;
                    self.joy_hat_state[2] = (jh.value & SDL_HAT_LEFT) != 0;
                    self.joy_hat_state[3] = (jh.value & SDL_HAT_RIGHT) != 0;
                    self.sync_joy_dpad();
                }
                SDL_JOYAXISMOTION => {
                    let ja = unsafe { ev.jaxis };
                    if ja.axis == 0 {
                        self.joy_axis_state[2] = ja.value < -JOY_AXIS_DEADZONE;
                        self.joy_axis_state[3] = ja.value > JOY_AXIS_DEADZONE;
                    } else if ja.axis == 1 {
                        self.joy_axis_state[0] = ja.value < -JOY_AXIS_DEADZONE;
                        self.joy_axis_state[1] = ja.value > JOY_AXIS_DEADZONE;
                    }
                    self.sync_joy_dpad();
                }
                _ => {}
            }
        }
    }

    fn sync_joy_dpad(&mut self) {
        self.joy_state[Action::Up as usize] = self.joy_hat_state[0] || self.joy_axis_state[0];
        self.joy_state[Action::Down as usize] = self.joy_hat_state[1] || self.joy_axis_state[1];
        self.joy_state[Action::Left as usize] = self.joy_hat_state[2] || self.joy_axis_state[2];
        self.joy_state[Action::Right as usize] = self.joy_hat_state[3] || self.joy_axis_state[3];
    }

    fn poll_evdev_events(&mut self) {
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
                    self.apply_evdev_event(ev);
                }
            }
        }
    }

    fn apply_evdev_event(&mut self, ev: &LinuxInputEvent) {
        match ev.type_ {
            EV_KEY => {
                if ev.code == CODE_MENU_ALT_IGNORED {
                    return;
                }
                let pressed = ev.value != 0;
                if ev.code == CODE_VOL_UP || ev.code == CODE_VOL_DOWN {
                    if pressed {
                        self.vol_pressed_this_frame = true;
                    }
                    return;
                }
                match self.profile {
                    InputProfile::H700 => match ev.code {
                        H700_CODE_MENU => self.evdev_menu_down = pressed,
                        H700_CODE_SELECT => self.evdev_select_down = pressed,
                        _ => {
                            if let Some(action) = map_evdev_key(ev.code) {
                                self.evdev_state[action as usize] = pressed;
                            }
                        }
                    },
                    InputProfile::Trimui => match ev.code {
                        TRIMUI_CODE_MENU => self.evdev_menu_down = pressed,
                        TRIMUI_CODE_SELECT => self.evdev_select_down = pressed,
                        _ => {}
                    },
                }
            }
            EV_ABS if self.profile == InputProfile::H700 => {
                if ev.code == ABS_HAT0X {
                    self.evdev_state[Action::Left as usize] = ev.value < 0;
                    self.evdev_state[Action::Right as usize] = ev.value > 0;
                } else if ev.code == ABS_HAT0Y {
                    self.evdev_state[Action::Up as usize] = ev.value < 0;
                    self.evdev_state[Action::Down as usize] = ev.value > 0;
                }
            }
            _ => {}
        }
    }
}

impl Drop for InputManager {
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

pub fn failsafe_codes_for_profile(profile: InputProfile) -> (u16, u16) {
    match profile {
        InputProfile::H700 => (H700_CODE_B, H700_CODE_MENU),
        InputProfile::Trimui => (TRIMUI_CODE_B, TRIMUI_CODE_MENU),
    }
}

pub fn check_boot_failsafe(platform: &str) -> bool {
    let profile = InputProfile::from_platform(platform);
    let (code_b, code_menu) = failsafe_codes_for_profile(profile);

    for idx in 0..EVDEV_SCAN_MAX {
        let path = format!("/dev/input/event{idx}");
        let Some(fd) = open_evdev_nonblock(&path) else {
            continue;
        };

        let mut key_bits = [0u8; KEY_BITMASK_BYTES];
        let rc = unsafe { libc::ioctl(fd, EVIOCGKEY_96, key_bits.as_mut_ptr()) };
        let held_by_ioctl = if rc >= 0 {
            bit_is_set(&key_bits, code_b) || bit_is_set(&key_bits, code_menu)
        } else {
            false
        };

        let mut pending_pressed = false;
        let mut ev = LinuxInputEvent {
            tv_sec: 0,
            tv_usec: 0,
            type_: 0,
            code: 0,
            value: 0,
        };
        let ev_size = std::mem::size_of::<LinuxInputEvent>();
        while unsafe { libc::read(fd, &mut ev as *mut _ as *mut libc::c_void, ev_size) }
            == ev_size as isize
        {
            if ev.type_ == EV_KEY && ev.value != 0 && (ev.code == code_b || ev.code == code_menu) {
                pending_pressed = true;
            }
        }

        unsafe {
            libc::close(fd);
        }

        if held_by_ioctl || pending_pressed {
            return true;
        }
    }
    false
}

fn bit_is_set(bytes: &[u8], code: u16) -> bool {
    let idx = (code / 8) as usize;
    let bit = code % 8;
    bytes.get(idx).is_some_and(|b| (b & (1 << bit)) != 0)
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

fn is_repeatable_index(idx: usize) -> bool {
    REPEATABLE_ACTIONS.iter().any(|a| *a as usize == idx)
}

fn map_evdev_key(code: u16) -> Option<Action> {
    match code {
        CODE_UP => Some(Action::Up),
        CODE_DOWN => Some(Action::Down),
        CODE_LEFT => Some(Action::Left),
        CODE_RIGHT => Some(Action::Right),
        H700_CODE_A => Some(Action::Confirm),
        H700_CODE_B => Some(Action::Back),
        H700_CODE_Y => Some(Action::Favorite),
        H700_CODE_X => Some(Action::Info),
        H700_CODE_L1 => Some(Action::ShelfPrev),
        H700_CODE_R1 => Some(Action::ShelfNext),
        H700_CODE_START => Some(Action::Menu),
        _ => None,
    }
}

pub fn map_joy_button_for_profile(profile: InputProfile, btn: u8) -> Option<Action> {
    match (profile, btn) {
        (InputProfile::H700, JOY_BTN_0) => Some(Action::Confirm),
        (InputProfile::H700, JOY_BTN_1) => Some(Action::Back),
        (InputProfile::Trimui, JOY_BTN_0) => Some(Action::Back),
        (InputProfile::Trimui, JOY_BTN_1) => Some(Action::Confirm),
        (_, JOY_BTN_2) => Some(Action::Favorite),
        (_, JOY_BTN_3 | JOY_BTN_6) => Some(Action::Info),
        (_, JOY_BTN_4) => Some(Action::ShelfPrev),
        (_, JOY_BTN_5) => Some(Action::ShelfNext),
        (_, JOY_BTN_7 | JOY_BTN_8) => Some(Action::Menu),
        _ => None,
    }
}

fn map_sdl_keycode(sym: i32) -> Option<Action> {
    match sym {
        SDLK_UP | SDLK_W => Some(Action::Up),
        SDLK_DOWN | SDLK_S => Some(Action::Down),
        SDLK_LEFT | SDLK_A => Some(Action::Left),
        SDLK_RIGHT | SDLK_D => Some(Action::Right),
        SDLK_RETURN | SDLK_Z => Some(Action::Confirm),
        SDLK_ESCAPE | SDLK_X | SDLK_BACKSPACE => Some(Action::Back),
        SDLK_F | SDLK_C => Some(Action::Favorite),
        SDLK_SPACE => Some(Action::Info),
        SDLK_Q | SDLK_LEFTBRACKET => Some(Action::ShelfPrev),
        SDLK_E | SDLK_RIGHTBRACKET => Some(Action::ShelfNext),
        SDLK_M | SDLK_TAB => Some(Action::Menu),
        _ => None,
    }
}
