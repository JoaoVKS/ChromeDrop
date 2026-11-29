//! What the page hands the app: a small motion grid (frame difference from the camera, already
//! mirrored like a selfie so its x matches the screen), a low-res colour frame the chrome
//! reflects, an optional background picture, the pointer, the tilt and the settings panel's
//! values. The browser is single-threaded, so a thread-local is all the sharing needed.

use std::cell::{Cell, RefCell};

pub const CAM_W: u32 = 256;
pub const CAM_H: u32 = 192;

#[derive(Default)]
pub struct Input {
    pub cols: usize,
    pub rows: usize,
    pub grid: Vec<f32>,
    /// Bumped on every new grid.
    pub grid_gen: u64,
    /// RGBA8, `CAM_W` × `CAM_H`, as the camera sees it (not mirrored).
    pub frame: Vec<u8>,
    pub frame_gen: u64,
    /// Whether `frame` is something to reflect (the camera, or the background picture).
    pub frame_on: bool,
    /// RGBA8 background, already cropped to the stage's aspect; empty when there is none.
    pub bg: Vec<u8>,
    pub bg_size: [u32; 2],
    pub bg_gen: u64,
    /// 0 waiting, 1 camera live, 2 no camera (mouse / touch instead).
    pub source: u8,
    /// Pointer over the page, 0..1 of the viewport (y down), or `None` when it left.
    pub pointer: Option<[f32; 2]>,
    /// Gravity's pull along the screen plane, in g (-1..1 each, y down), as the accelerometer
    /// reads it; `None` until a device reports one.
    pub tilt: Option<[f32; 2]>,
    /// Sound, 0..~1 each, already smoothed and auto-levelled by the page: overall level, bass,
    /// treble, then four bands across the mids (low to high).
    pub audio: [f32; 7],
    /// Bumped on every detected beat, with how hard it hit (0..1).
    pub beat_gen: u64,
    pub beat: f32,
}

pub const AUDIO_LEN: usize = 7;

/// The settings panel. The page sends these as a flat list in this order (see `web/ui.js`).
#[derive(Clone, Copy)]
pub struct Config {
    /// Bubble size, × the base radius.
    pub size: f32,
    /// × the drag: higher is thicker, slower, less sliding.
    pub viscosity: f32,
    /// × how hard sudden movement and impacts make the surface wobble.
    pub jelly: f32,
    /// × how much the forces pulling the drop stretch and bulge it.
    pub deform: f32,
    /// Fraction of speed kept bouncing off a wall (0 dead stop, 1 rubber ball).
    pub bounce: f32,
    /// Leave through one edge, come back through the opposite one.
    pub wrap: bool,
    pub pointer_on: bool,
    pub pointer_g: f32,
    /// Push away from the pointer instead of pulling toward it.
    pub repel: bool,
    pub tilt_on: bool,
    pub tilt_g: f32,
    /// Reach toward movement seen by the camera (or stirred by the pointer without one).
    pub motion_on: bool,
    pub motion_gain: f32,
    /// The slow demo dance before any input arrives.
    pub auto: bool,
    /// Chrome tint: hue 0..1 and how much of it (0 plain chrome).
    pub hue: f32,
    pub tint: f32,
    /// × the thin-film rainbow at the rim.
    pub iridescence: f32,
    /// Reflect the camera / background picture in the chrome.
    pub reflect: bool,
    /// Background picture brightness.
    pub bg_bright: f32,
    /// Sound reactions (0 = off): size pulses with the bass, beats ring the surface, the mids
    /// shape the rim, the treble lights up the rainbow and glow.
    pub audio_pulse: f32,
    pub audio_beat: f32,
    pub audio_shape: f32,
    pub audio_shine: f32,
}

pub const CONFIG_LEN: usize = 23;

impl Default for Config {
    fn default() -> Self {
        Config {
            size: 1.0,
            viscosity: 1.0,
            jelly: 1.0,
            deform: 1.0,
            bounce: 0.3,
            wrap: false,
            pointer_on: true,
            pointer_g: 1.0,
            repel: false,
            tilt_on: true,
            tilt_g: 1.0,
            motion_on: true,
            motion_gain: 1.0,
            auto: true,
            hue: 0.0,
            tint: 0.0,
            iridescence: 1.0,
            reflect: true,
            bg_bright: 0.8,
            audio_pulse: 0.0,
            audio_beat: 0.0,
            audio_shape: 0.0,
            audio_shine: 0.0,
        }
    }
}

impl Config {
    fn from_slice(v: &[f32]) -> Option<Config> {
        if v.len() != CONFIG_LEN || v.iter().any(|x| !x.is_finite()) {
            return None;
        }
        let on = |x: f32| x > 0.5;
        Some(Config {
            size: v[0].clamp(0.3, 2.0),
            viscosity: v[1].clamp(0.05, 5.0),
            jelly: v[2].clamp(0.0, 3.0),
            deform: v[3].clamp(0.0, 3.0),
            bounce: v[4].clamp(0.0, 1.0),
            wrap: on(v[5]),
            pointer_on: on(v[6]),
            pointer_g: v[7].clamp(0.0, 5.0),
            repel: on(v[8]),
            tilt_on: on(v[9]),
            tilt_g: v[10].clamp(0.0, 5.0),
            motion_on: on(v[11]),
            motion_gain: v[12].clamp(0.0, 3.0),
            auto: on(v[13]),
            hue: v[14].rem_euclid(1.0),
            tint: v[15].clamp(0.0, 1.0),
            iridescence: v[16].clamp(0.0, 4.0),
            reflect: on(v[17]),
            bg_bright: v[18].clamp(0.0, 2.0),
            audio_pulse: v[19].clamp(0.0, 4.0),
            audio_beat: v[20].clamp(0.0, 4.0),
            audio_shape: v[21].clamp(0.0, 4.0),
            audio_shine: v[22].clamp(0.0, 4.0),
        })
    }
}

thread_local! {
    pub static INPUT: RefCell<Input> = RefCell::new(Input::default());
    pub static CONFIG: Cell<Config> = Cell::new(Config::default());
    /// The page asked to hide Rune's HUD.
    pub static UI_HIDDEN: Cell<bool> = const { Cell::new(false) };
    /// What the compositor last measured, for the HUD: (energy 0..1, source).
    pub static HUD: Cell<(f32, u8)> = const { Cell::new((0.0, 0)) };
}

pub fn config() -> Config {
    CONFIG.get()
}

pub fn set_config(values: &[f32]) {
    if let Some(c) = Config::from_slice(values) {
        CONFIG.set(c);
    }
}

pub fn set_motion(grid: &[f32], cols: usize, rows: usize) {
    INPUT.with_borrow_mut(|i| {
        if cols * rows != grid.len() {
            return;
        }
        i.cols = cols;
        i.rows = rows;
        i.grid.clear();
        i.grid.extend_from_slice(grid);
        i.grid_gen += 1;
    });
}

pub fn set_frame(rgba: &[u8]) {
    INPUT.with_borrow_mut(|i| {
        if rgba.len() != (CAM_W * CAM_H * 4) as usize {
            return;
        }
        i.frame.clear();
        i.frame.extend_from_slice(rgba);
        i.frame_gen += 1;
        i.frame_on = true;
    });
}

pub fn clear_frame() {
    INPUT.with_borrow_mut(|i| i.frame_on = false);
}

pub fn set_background(rgba: &[u8], w: u32, h: u32) {
    INPUT.with_borrow_mut(|i| {
        if w == 0 || h == 0 || w > 4096 || h > 4096 || rgba.len() != (w * h * 4) as usize {
            return;
        }
        i.bg.clear();
        i.bg.extend_from_slice(rgba);
        i.bg_size = [w, h];
        i.bg_gen += 1;
    });
}

pub fn clear_background() {
    INPUT.with_borrow_mut(|i| {
        i.bg.clear();
        i.bg_size = [0, 0];
        i.bg_gen += 1;
    });
}

pub fn set_source(source: u8) {
    INPUT.with_borrow_mut(|i| i.source = source);
}

pub fn set_pointer(pointer: Option<[f32; 2]>) {
    INPUT.with_borrow_mut(|i| i.pointer = pointer);
}

pub fn set_audio(values: &[f32]) {
    if values.len() != AUDIO_LEN || values.iter().any(|x| !x.is_finite()) {
        return;
    }
    INPUT.with_borrow_mut(|i| {
        for (d, s) in i.audio.iter_mut().zip(values) {
            *d = s.clamp(0.0, 2.0);
        }
    });
}

pub fn beat(strength: f32) {
    if !strength.is_finite() {
        return;
    }
    INPUT.with_borrow_mut(|i| {
        i.beat_gen += 1;
        i.beat = strength.clamp(0.0, 1.0);
    });
}

pub fn set_tilt(tilt: [f32; 2]) {
    INPUT.with_borrow_mut(|i| i.tilt = Some(tilt));
}
