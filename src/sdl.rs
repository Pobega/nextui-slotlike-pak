use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_double, c_int, c_void};
use std::ptr;

pub const SDL_INIT_AUDIO: u32 = 0x0000_0010;
pub const SDL_INIT_VIDEO: u32 = 0x0000_0020;
pub const SDL_INIT_JOYSTICK: u32 = 0x0000_0200;

pub const SDL_WINDOWPOS_UNDEFINED: c_int = 0x1FFF_0000;
pub const SDL_WINDOW_SHOWN: u32 = 0x0000_0004;

pub const SDL_RENDERER_SOFTWARE: u32 = 0x0000_0001;
pub const SDL_RENDERER_ACCELERATED: u32 = 0x0000_0002;
pub const SDL_RENDERER_PRESENTVSYNC: u32 = 0x0000_0004;

pub const SDL_BLENDMODE_BLEND: c_int = 1;
pub const SDL_PIXELFORMAT_ABGR8888: u32 = 0x1676_2004;
pub const SDL_TEXTUREACCESS_STATIC: c_int = 0;
pub const SDL_TEXTUREACCESS_STREAMING: c_int = 1;

pub const SDL_FLIP_NONE: c_int = 0;

pub const AUDIO_S16LSB: u16 = 0x8010;

pub const SDL_QUIT: u32 = 0x100;
pub const SDL_KEYDOWN: u32 = 0x300;
pub const SDL_KEYUP: u32 = 0x301;
pub const SDL_JOYAXISMOTION: u32 = 0x600;
pub const SDL_JOYHATMOTION: u32 = 0x602;
pub const SDL_JOYBUTTONDOWN: u32 = 0x603;
pub const SDL_JOYBUTTONUP: u32 = 0x604;
pub const SDL_JOYDEVICEADDED: u32 = 0x605;

pub const SDL_HAT_UP: u8 = 0x01;
pub const SDL_HAT_RIGHT: u8 = 0x02;
pub const SDL_HAT_DOWN: u8 = 0x04;
pub const SDL_HAT_LEFT: u8 = 0x08;

pub const SDL_PRESSED: u8 = 1;

pub const SDLK_RETURN: i32 = 13;
pub const SDLK_ESCAPE: i32 = 27;
pub const SDLK_BACKSPACE: i32 = 8;
pub const SDLK_TAB: i32 = 9;
pub const SDLK_SPACE: i32 = 32;
pub const SDLK_LEFTBRACKET: i32 = b'[' as i32;
pub const SDLK_RIGHTBRACKET: i32 = b']' as i32;
pub const SDLK_A: i32 = b'a' as i32;
pub const SDLK_C: i32 = b'c' as i32;
pub const SDLK_D: i32 = b'd' as i32;
pub const SDLK_E: i32 = b'e' as i32;
pub const SDLK_F: i32 = b'f' as i32;
pub const SDLK_M: i32 = b'm' as i32;
pub const SDLK_Q: i32 = b'q' as i32;
pub const SDLK_S: i32 = b's' as i32;
pub const SDLK_W: i32 = b'w' as i32;
pub const SDLK_X: i32 = b'x' as i32;
pub const SDLK_Z: i32 = b'z' as i32;

const SDLK_SCANCODE_MASK: i32 = 1 << 30;
pub const SDLK_RIGHT: i32 = 79 | SDLK_SCANCODE_MASK;
pub const SDLK_LEFT: i32 = 80 | SDLK_SCANCODE_MASK;
pub const SDLK_DOWN: i32 = 81 | SDLK_SCANCODE_MASK;
pub const SDLK_UP: i32 = 82 | SDLK_SCANCODE_MASK;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SdlRect {
    pub x: c_int,
    pub y: c_int,
    pub w: c_int,
    pub h: c_int,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct SdlFRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct SdlFPoint {
    pub x: f32,
    pub y: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SdlKeysym {
    pub scancode: i32,
    pub sym: i32,
    pub mod_: u16,
    pub _pad: u16,
    pub unused: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SdlKeyboardEvent {
    pub type_: u32,
    pub timestamp: u32,
    pub window_id: u32,
    pub state: u8,
    pub repeat: u8,
    pub padding2: u8,
    pub padding3: u8,
    pub keysym: SdlKeysym,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SdlJoyAxisEvent {
    pub type_: u32,
    pub timestamp: u32,
    pub which: i32,
    pub axis: u8,
    pub padding1: u8,
    pub padding2: u8,
    pub padding3: u8,
    pub value: i16,
    pub padding4: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SdlJoyHatEvent {
    pub type_: u32,
    pub timestamp: u32,
    pub which: i32,
    pub hat: u8,
    pub value: u8,
    pub padding1: u8,
    pub padding2: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SdlJoyButtonEvent {
    pub type_: u32,
    pub timestamp: u32,
    pub which: i32,
    pub button: u8,
    pub state: u8,
    pub padding1: u8,
    pub padding2: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SdlJoyDeviceEvent {
    pub type_: u32,
    pub timestamp: u32,
    pub which: i32,
}

#[repr(C)]
pub union SdlEvent {
    pub type_: u32,
    pub key: SdlKeyboardEvent,
    pub jaxis: SdlJoyAxisEvent,
    pub jhat: SdlJoyHatEvent,
    pub jbutton: SdlJoyButtonEvent,
    pub jdevice: SdlJoyDeviceEvent,
    pub padding: [u8; 56],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SdlAudioSpec {
    pub freq: c_int,
    pub format: u16,
    pub channels: u8,
    pub silence: u8,
    pub samples: u16,
    pub padding: u16,
    pub size: u32,
    pub callback: Option<extern "C" fn(*mut c_void, *mut u8, c_int)>,
    pub userdata: *mut c_void,
}

impl Default for SdlAudioSpec {
    fn default() -> Self {
        Self {
            freq: 0,
            format: 0,
            channels: 0,
            silence: 0,
            samples: 0,
            padding: 0,
            size: 0,
            callback: None,
            userdata: ptr::null_mut(),
        }
    }
}

pub enum SdlWindowPtr {}
pub enum SdlRendererPtr {}
pub enum SdlTexturePtr {}
pub enum SdlJoystickPtr {}

pub type SdlAudioDeviceId = u32;

extern "C" {
    fn SDL_Init(flags: u32) -> c_int;
    fn SDL_InitSubSystem(flags: u32) -> c_int;
    fn SDL_Quit();
    fn SDL_GetError() -> *const c_char;
    fn SDL_ShowCursor(toggle: c_int) -> c_int;
    fn SDL_SetHint(name: *const c_char, value: *const c_char) -> c_int;

    fn SDL_CreateWindow(
        title: *const c_char,
        x: c_int,
        y: c_int,
        w: c_int,
        h: c_int,
        flags: u32,
    ) -> *mut SdlWindowPtr;
    fn SDL_DestroyWindow(window: *mut SdlWindowPtr);

    fn SDL_CreateRenderer(
        window: *mut SdlWindowPtr,
        index: c_int,
        flags: u32,
    ) -> *mut SdlRendererPtr;
    fn SDL_DestroyRenderer(renderer: *mut SdlRendererPtr);
    fn SDL_GetRendererOutputSize(
        renderer: *mut SdlRendererPtr,
        w: *mut c_int,
        h: *mut c_int,
    ) -> c_int;
    fn SDL_SetRenderDrawBlendMode(renderer: *mut SdlRendererPtr, blend_mode: c_int) -> c_int;
    fn SDL_SetRenderDrawColor(renderer: *mut SdlRendererPtr, r: u8, g: u8, b: u8, a: u8) -> c_int;
    fn SDL_RenderClear(renderer: *mut SdlRendererPtr) -> c_int;
    fn SDL_RenderFillRect(renderer: *mut SdlRendererPtr, rect: *const SdlRect) -> c_int;
    fn SDL_RenderDrawRect(renderer: *mut SdlRendererPtr, rect: *const SdlRect) -> c_int;
    fn SDL_RenderDrawLine(
        renderer: *mut SdlRendererPtr,
        x1: c_int,
        y1: c_int,
        x2: c_int,
        y2: c_int,
    ) -> c_int;
    fn SDL_RenderSetClipRect(renderer: *mut SdlRendererPtr, rect: *const SdlRect) -> c_int;
    fn SDL_RenderSetScale(renderer: *mut SdlRendererPtr, scale_x: f32, scale_y: f32) -> c_int;
    fn SDL_RenderSetViewport(renderer: *mut SdlRendererPtr, rect: *const SdlRect) -> c_int;
    fn SDL_RenderCopy(
        renderer: *mut SdlRendererPtr,
        texture: *mut SdlTexturePtr,
        srcrect: *const SdlRect,
        dstrect: *const SdlRect,
    ) -> c_int;
    fn SDL_RenderCopyExF(
        renderer: *mut SdlRendererPtr,
        texture: *mut SdlTexturePtr,
        srcrect: *const SdlRect,
        dstrect: *const SdlFRect,
        angle: c_double,
        center: *const SdlFPoint,
        flip: c_int,
    ) -> c_int;
    fn SDL_RenderPresent(renderer: *mut SdlRendererPtr);
    fn SDL_RenderReadPixels(
        renderer: *mut SdlRendererPtr,
        rect: *const SdlRect,
        format: u32,
        pixels: *mut c_void,
        pitch: c_int,
    ) -> c_int;

    fn SDL_CreateTexture(
        renderer: *mut SdlRendererPtr,
        format: u32,
        access: c_int,
        w: c_int,
        h: c_int,
    ) -> *mut SdlTexturePtr;
    fn SDL_UpdateTexture(
        texture: *mut SdlTexturePtr,
        rect: *const SdlRect,
        pixels: *const c_void,
        pitch: c_int,
    ) -> c_int;
    fn SDL_SetTextureBlendMode(texture: *mut SdlTexturePtr, blend_mode: c_int) -> c_int;
    fn SDL_SetTextureAlphaMod(texture: *mut SdlTexturePtr, alpha: u8) -> c_int;
    fn SDL_SetTextureColorMod(texture: *mut SdlTexturePtr, r: u8, g: u8, b: u8) -> c_int;
    fn SDL_DestroyTexture(texture: *mut SdlTexturePtr);

    fn SDL_PollEvent(event: *mut SdlEvent) -> c_int;
    fn SDL_NumJoysticks() -> c_int;
    fn SDL_JoystickOpen(device_index: c_int) -> *mut SdlJoystickPtr;
    fn SDL_JoystickClose(joystick: *mut SdlJoystickPtr);
    fn SDL_JoystickNameForIndex(device_index: c_int) -> *const c_char;

    fn SDL_GetTicks() -> u32;
    fn SDL_Delay(ms: u32);

    fn SDL_OpenAudioDevice(
        device: *const c_char,
        iscapture: c_int,
        desired: *const SdlAudioSpec,
        obtained: *mut SdlAudioSpec,
        allowed_changes: c_int,
    ) -> SdlAudioDeviceId;
    fn SDL_QueueAudio(dev: SdlAudioDeviceId, data: *const c_void, len: u32) -> c_int;
    fn SDL_ClearQueuedAudio(dev: SdlAudioDeviceId);
    fn SDL_PauseAudioDevice(dev: SdlAudioDeviceId, pause_on: c_int);
    fn SDL_CloseAudioDevice(dev: SdlAudioDeviceId);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        let k = t.clamp(0.0, 1.0);
        let blend = |a: u8, b: u8| -> u8 {
            (a as f32 + (b as f32 - a as f32) * k)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        Self {
            r: blend(self.r, other.r),
            g: blend(self.g, other.g),
            b: blend(self.b, other.b),
            a: blend(self.a, other.a),
        }
    }

    pub fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    pub fn luminance(self) -> f32 {
        (0.299 * self.r as f32 + 0.587 * self.g as f32 + 0.114 * self.b as f32) / 255.0
    }
}

pub fn last_error() -> String {
    unsafe {
        let ptr = SDL_GetError();
        if ptr.is_null() {
            return "unknown SDL error".to_string();
        }
        CStr::from_ptr(ptr).to_string_lossy().into_owned()
    }
}

pub fn ticks() -> u32 {
    unsafe { SDL_GetTicks() }
}

pub fn delay(ms: u32) {
    unsafe { SDL_Delay(ms) }
}

const HINT_RENDER_SCALE_QUALITY: &[u8] = b"SDL_RENDER_SCALE_QUALITY\0";
const HINT_SCALE_LINEAR: &[u8] = b"1\0";

fn enable_linear_texture_filtering() {
    unsafe {
        SDL_SetHint(
            HINT_RENDER_SCALE_QUALITY.as_ptr() as *const c_char,
            HINT_SCALE_LINEAR.as_ptr() as *const c_char,
        );
    }
}

pub struct SdlContext {
    _private: (),
}

impl SdlContext {
    pub fn init(flags: u32) -> Result<Self, String> {
        enable_linear_texture_filtering();
        let rc = unsafe { SDL_Init(flags) };
        if rc != 0 {
            return Err(format!("SDL_Init failed: {}", last_error()));
        }
        unsafe {
            SDL_ShowCursor(0);
        }
        Ok(Self { _private: () })
    }

    pub fn try_init_subsystem(&self, flags: u32) -> bool {
        unsafe { SDL_InitSubSystem(flags) == 0 }
    }
}

impl Drop for SdlContext {
    fn drop(&mut self) {
        unsafe {
            SDL_Quit();
        }
    }
}

pub struct SdlWindow {
    ptr: *mut SdlWindowPtr,
}

impl SdlWindow {
    pub fn create(title: &str, width: i32, height: i32) -> Result<Self, String> {
        let c_title = CString::new(title).unwrap_or_else(|_| CString::new("Slotlike").unwrap());
        let ptr = unsafe {
            SDL_CreateWindow(
                c_title.as_ptr(),
                SDL_WINDOWPOS_UNDEFINED,
                SDL_WINDOWPOS_UNDEFINED,
                width,
                height,
                SDL_WINDOW_SHOWN,
            )
        };
        if ptr.is_null() {
            return Err(format!("SDL_CreateWindow failed: {}", last_error()));
        }
        Ok(Self { ptr })
    }
}

impl Drop for SdlWindow {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe {
                SDL_DestroyWindow(self.ptr);
            }
        }
    }
}

pub struct SdlRenderer {
    ptr: *mut SdlRendererPtr,
}

impl SdlRenderer {
    pub fn create(window: &SdlWindow) -> Result<Self, String> {
        enable_linear_texture_filtering();
        let mut ptr = unsafe {
            SDL_CreateRenderer(
                window.ptr,
                -1,
                SDL_RENDERER_ACCELERATED | SDL_RENDERER_PRESENTVSYNC,
            )
        };
        if ptr.is_null() {
            ptr = unsafe { SDL_CreateRenderer(window.ptr, -1, SDL_RENDERER_SOFTWARE) };
        }
        if ptr.is_null() {
            return Err(format!("SDL_CreateRenderer failed: {}", last_error()));
        }
        unsafe {
            SDL_SetRenderDrawBlendMode(ptr, SDL_BLENDMODE_BLEND);
        }
        Ok(Self { ptr })
    }

    pub fn output_size(&self) -> (i32, i32) {
        let mut w = 0;
        let mut h = 0;
        unsafe {
            SDL_GetRendererOutputSize(self.ptr, &mut w, &mut h);
        }
        (w.max(1), h.max(1))
    }

    pub fn set_draw_color(&self, c: Color) {
        unsafe {
            SDL_SetRenderDrawColor(self.ptr, c.r, c.g, c.b, c.a);
        }
    }

    pub fn clear(&self, c: Color) {
        self.set_draw_color(c);
        unsafe {
            SDL_RenderClear(self.ptr);
        }
    }

    pub fn fill_rect(&self, rect: SdlRect, c: Color) {
        self.set_draw_color(c);
        unsafe {
            SDL_RenderFillRect(self.ptr, &rect);
        }
    }

    pub fn draw_rect(&self, rect: SdlRect, c: Color) {
        self.set_draw_color(c);
        unsafe {
            SDL_RenderDrawRect(self.ptr, &rect);
        }
    }

    pub fn draw_line(&self, x1: i32, y1: i32, x2: i32, y2: i32, c: Color) {
        self.set_draw_color(c);
        unsafe {
            SDL_RenderDrawLine(self.ptr, x1, y1, x2, y2);
        }
    }

    pub fn set_clip_rect(&self, rect: Option<SdlRect>) {
        let ptr = rect.as_ref().map_or(ptr::null(), |r| r as *const SdlRect);
        unsafe {
            SDL_RenderSetClipRect(self.ptr, ptr);
        }
    }

    pub fn set_scale(&self, scale_x: f32, scale_y: f32) {
        unsafe {
            SDL_RenderSetScale(self.ptr, scale_x, scale_y);
        }
    }

    pub fn set_viewport(&self, rect: Option<SdlRect>) {
        let ptr = rect.as_ref().map_or(ptr::null(), |r| r as *const SdlRect);
        unsafe {
            SDL_RenderSetViewport(self.ptr, ptr);
        }
    }

    pub fn copy(&self, tex: &SdlTexture, src: Option<SdlRect>, dst: Option<SdlRect>) {
        let src_ptr = src.as_ref().map_or(ptr::null(), |r| r as *const SdlRect);
        let dst_ptr = dst.as_ref().map_or(ptr::null(), |r| r as *const SdlRect);
        unsafe {
            SDL_RenderCopy(self.ptr, tex.ptr, src_ptr, dst_ptr);
        }
    }

    pub fn copy_ex_f(
        &self,
        tex: &SdlTexture,
        dst: SdlFRect,
        angle_deg: f64,
        center: Option<SdlFPoint>,
    ) {
        let center_ptr = center
            .as_ref()
            .map_or(ptr::null(), |p| p as *const SdlFPoint);
        unsafe {
            SDL_RenderCopyExF(
                self.ptr,
                tex.ptr,
                ptr::null(),
                &dst,
                angle_deg,
                center_ptr,
                SDL_FLIP_NONE,
            );
        }
    }

    pub fn present(&self) {
        unsafe {
            SDL_RenderPresent(self.ptr);
        }
    }

    pub fn read_pixels_rgba(&self) -> Result<(i32, i32, Vec<u8>), String> {
        let (w, h) = self.output_size();
        let pitch = w * 4;
        let mut pixels = vec![0u8; (pitch * h) as usize];
        let rc = unsafe {
            SDL_RenderReadPixels(
                self.ptr,
                ptr::null(),
                SDL_PIXELFORMAT_ABGR8888,
                pixels.as_mut_ptr().cast(),
                pitch,
            )
        };
        if rc != 0 {
            return Err(format!("SDL_RenderReadPixels failed: {}", last_error()));
        }
        Ok((w, h, pixels))
    }

    pub fn create_rgba_texture(
        &self,
        width: i32,
        height: i32,
        streaming: bool,
    ) -> Result<SdlTexture, String> {
        let access = if streaming {
            SDL_TEXTUREACCESS_STREAMING
        } else {
            SDL_TEXTUREACCESS_STATIC
        };
        let ptr = unsafe {
            SDL_CreateTexture(
                self.ptr,
                SDL_PIXELFORMAT_ABGR8888,
                access,
                width.max(1),
                height.max(1),
            )
        };
        if ptr.is_null() {
            return Err(format!("SDL_CreateTexture failed: {}", last_error()));
        }
        unsafe {
            SDL_SetTextureBlendMode(ptr, SDL_BLENDMODE_BLEND);
        }
        Ok(SdlTexture {
            ptr,
            width: width.max(1),
            height: height.max(1),
        })
    }

    pub fn create_texture_from_rgba(
        &self,
        width: i32,
        height: i32,
        rgba: &[u8],
    ) -> Result<SdlTexture, String> {
        let tex = self.create_rgba_texture(width, height, false)?;
        tex.update_rgba(rgba, width * 4)?;
        Ok(tex)
    }
}

impl Drop for SdlRenderer {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe {
                SDL_DestroyRenderer(self.ptr);
            }
        }
    }
}

pub struct SdlTexture {
    ptr: *mut SdlTexturePtr,
    pub width: i32,
    pub height: i32,
}

impl SdlTexture {
    pub fn update_rgba(&self, rgba: &[u8], pitch: i32) -> Result<(), String> {
        let rc = unsafe {
            SDL_UpdateTexture(self.ptr, ptr::null(), rgba.as_ptr() as *const c_void, pitch)
        };
        if rc != 0 {
            return Err(format!("SDL_UpdateTexture failed: {}", last_error()));
        }
        Ok(())
    }

    pub fn set_alpha(&self, alpha: u8) {
        unsafe {
            SDL_SetTextureAlphaMod(self.ptr, alpha);
        }
    }

    pub fn set_color_mod(&self, r: u8, g: u8, b: u8) {
        unsafe {
            SDL_SetTextureColorMod(self.ptr, r, g, b);
        }
    }
}

impl Drop for SdlTexture {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe {
                SDL_DestroyTexture(self.ptr);
            }
        }
    }
}

pub struct SdlJoystick {
    ptr: *mut SdlJoystickPtr,
    pub name: String,
}

impl SdlJoystick {
    pub fn open_all_matching(mut keep: impl FnMut(&str) -> bool) -> Vec<Self> {
        let count = unsafe { SDL_NumJoysticks() }.max(0);
        let mut out = Vec::new();
        for idx in 0..count {
            let name = Self::name_for_index(idx);
            if !keep(&name) {
                continue;
            }
            if let Some(joy) = Self::open_index(idx, name) {
                out.push(joy);
            }
        }
        out
    }

    fn name_for_index(idx: i32) -> String {
        unsafe {
            let n = SDL_JoystickNameForIndex(idx);
            if n.is_null() {
                String::new()
            } else {
                CStr::from_ptr(n).to_string_lossy().into_owned()
            }
        }
    }

    fn open_index(idx: i32, name: String) -> Option<Self> {
        let ptr = unsafe { SDL_JoystickOpen(idx) };
        if ptr.is_null() {
            return None;
        }
        Some(Self { ptr, name })
    }
}

impl Drop for SdlJoystick {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe {
                SDL_JoystickClose(self.ptr);
            }
        }
    }
}

pub fn poll_event() -> Option<SdlEvent> {
    let mut ev = SdlEvent { padding: [0; 56] };
    let has = unsafe { SDL_PollEvent(&mut ev) };
    if has != 0 {
        Some(ev)
    } else {
        None
    }
}

pub struct SdlAudioDevice {
    id: SdlAudioDeviceId,
}

impl SdlAudioDevice {
    pub fn open(sample_rate: i32, buffer_samples: u16) -> Option<Self> {
        let desired = SdlAudioSpec {
            freq: sample_rate,
            format: AUDIO_S16LSB,
            channels: 1,
            samples: buffer_samples,
            ..Default::default()
        };
        let mut obtained = SdlAudioSpec::default();
        let id = unsafe { SDL_OpenAudioDevice(ptr::null(), 0, &desired, &mut obtained, 0) };
        if id == 0 {
            return None;
        }
        unsafe {
            SDL_PauseAudioDevice(id, 0);
        }
        Some(Self { id })
    }

    pub fn queue_i16(&self, samples: &[i16]) {
        if samples.is_empty() {
            return;
        }
        let byte_len = std::mem::size_of_val(samples) as u32;
        unsafe {
            SDL_ClearQueuedAudio(self.id);
            SDL_QueueAudio(self.id, samples.as_ptr() as *const c_void, byte_len);
        }
    }
}

impl Drop for SdlAudioDevice {
    fn drop(&mut self) {
        unsafe {
            SDL_ClearQueuedAudio(self.id);
            SDL_CloseAudioDevice(self.id);
        }
    }
}
