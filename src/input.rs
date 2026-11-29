//! What the page hands the app: a small motion grid (frame difference from the camera, already
//! mirrored like a selfie so its x matches the screen) and a low-res colour frame the chrome
//! reflects. The browser is single-threaded, so a thread-local is all the sharing needed.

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
    /// 0 waiting, 1 camera live, 2 no camera (mouse / touch instead).
    pub source: u8,
}

thread_local! {
    pub static INPUT: RefCell<Input> = RefCell::new(Input::default());
    /// What the compositor last measured, for the HUD: (energy 0..1, source).
    pub static HUD: Cell<(f32, u8)> = const { Cell::new((0.0, 0)) };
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
    });
}

pub fn set_source(source: u8) {
    INPUT.with_borrow_mut(|i| i.source = source);
}
