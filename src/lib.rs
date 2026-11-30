//! Bolha: a big chrome bubble that reaches toward whatever moves in front of the camera.
//!
//! Rune lays out the stage and draws the HUD; `gfx` draws the bubble at the stage's effect slot
//! with its own WGSL shader; `sim` is the bubble's spring body; the page (web/camera.js) feeds
//! a motion grid and a small colour frame through the exported `bolha_*` functions.

pub mod gfx;
pub mod input;
pub mod post;
pub mod sim;

use rune::{AppSpec, Color, Cx, El, TextStyle, Tx, col, effect, el, oklch, oklcha, row, text};

#[derive(Default)]
pub struct State {
    /// Movement, 0..1, quantised so the HUD only rebuilds when it visibly changes.
    energy: f32,
    source: u8,
    /// The page's "hide interface" button.
    hidden: bool,
}

fn ink() -> Color {
    oklch(0.78, 0.12, 240.0)
}

fn status(s: &State) -> (&'static str, &'static str) {
    // The desktop window has no page around it: no camera, panel or sound, just the bubble.
    if cfg!(not(target_arch = "wasm32")) {
        return ("desktop preview", "move the mouse to pull it, click to split it");
    }
    match s.source {
        1 => ("camera on", ""),
        2 => ("no camera", "move the mouse or touch the screen"),
        _ => ("waiting for camera", "allow camera access in the browser"),
    }
}

fn hud(s: &State) -> El {
    let (head, hint) = status(s);
    let meter_w = 140.0;
    let dot = if s.source == 1 { oklch(0.78, 0.17, 150.0) } else { oklcha(1.0, 0.0, 0.0, 0.35) };
    let mut bottom = row().key("bottom").w_full().center_y().gap(14.0)
        .child(el().key("dot").size(8.0, 8.0).radius(4.0).fill(dot))
        .child({
            let label = col().gap(3.0)
                .child(text(head).font(TextStyle::new(13.0, 600.0)).color(oklcha(1.0, 0.0, 0.0, 0.9)));
            // With the camera on there's nothing to explain, so only the status shows.
            if hint.is_empty() { label } else {
                label.child(text(hint).font(TextStyle::new(12.0, 400.0)).color(oklcha(1.0, 0.0, 0.0, 0.5)))
            }
        })
        .child(el().grow(1.0))
        .child(col().gap(6.0)
            .child(text("motion").font(TextStyle::new(11.0, 500.0)).color(oklcha(1.0, 0.0, 0.0, 0.45)))
            .child(el().key("meter").size(meter_w, 4.0).radius(2.0).fill(oklcha(1.0, 0.0, 0.0, 0.12))
                .child(el().key("level").size(meter_w * s.energy.clamp(0.0, 1.0), 4.0).radius(2.0).fill(ink())
                    .motion(rune::Spring::new(0.25, 0.0)))));
    if s.source != 1 && cfg!(target_arch = "wasm32") {
        bottom = bottom.child(
            el().key("cam").role("button").label("Enable camera").focusable(true)
                .px(14.0).py(8.0).radius(999.0)
                .fill(oklcha(1.0, 0.0, 0.0, 0.1)).hover_fill(oklcha(1.0, 0.0, 0.0, 0.18))
                .border(1.0, oklcha(1.0, 0.0, 0.0, 0.14))
                .on_press(|_: &mut State| start_camera())
                .child(text("enable camera").font(TextStyle::new(13.0, 500.0)).color(oklcha(1.0, 0.0, 0.0, 0.9))),
        );
    }
    col().key("hud").w_full().h_full().padding(28.0)
        .child(col().gap(4.0)
            .child(text("c h r o m e").font(TextStyle::new(15.0, 600.0)).color(oklcha(1.0, 0.0, 0.0, 0.92)))
            .child(text("liquid chrome · rune + webgpu").font(TextStyle::new(12.0, 400.0)).color(oklcha(1.0, 0.0, 0.0, 0.45))))
        .child(el().grow(1.0))
        .child(bottom)
}

fn view(s: &State, _cx: &mut Cx<State>) -> El {
    let stage = el().key("stage").w_full().h_full().fill(Color::BLACK)
        .child(effect(gfx::BUBBLE).key("bubble").w_full().h_full().absolute(0.0, 0.0));
    #[cfg(not(target_arch = "wasm32"))]
    let stage = desktop_input(stage);
    if s.hidden { stage } else { stage.child(hud(s).absolute(0.0, 0.0)) }
}

/// On the web the page feeds the pointer and clicks (web/camera.js); the desktop window takes
/// them from Rune instead, in the same 0..1-of-the-window units.
#[cfg(not(target_arch = "wasm32"))]
fn desktop_input(stage: El) -> El {
    let frac = |p: rune::PointerEvent| (p.w > 0.0 && p.h > 0.0).then(|| [p.x / p.w, p.y / p.h]);
    stage
        .on_pointer_move_any(move |p, tx| {
            if let Some(q) = frac(p) {
                input::set_pointer(Some(q));
            }
            tx.live_only();
        })
        .on_hover_change_any(|inside, tx| {
            if !inside {
                input::set_pointer(None);
            }
            tx.live_only();
        })
        .on_press_tx(move |_: &mut State, tx: &mut Tx| {
            if let Some(q) = tx.press_point().and_then(frac) {
                input::tap(q[0], q[1]);
            }
            tx.live_only();
        })
}

fn poll(s: &mut State, _t: f64, _tx: &mut Tx) -> bool {
    let (energy, _) = input::HUD.get();
    let source = input::INPUT.with_borrow(|i| i.source);
    let hidden = input::UI_HIDDEN.get();
    let q = (energy * 40.0).round() / 40.0;
    let changed = q != s.energy || source != s.source || hidden != s.hidden;
    s.energy = q;
    s.source = source;
    s.hidden = hidden;
    changed
}

pub fn spec() -> AppSpec<State> {
    AppSpec { poll: Some(poll), ..AppSpec::new("c h r o m e", (960.0, 640.0), State::default, view) }
}

pub fn app() -> rune::App<State> {
    // The bubble is all GPU: skip Rune's CPU-first startup so it shows from the first frame,
    // and accept software adapters too.
    rune::App::new(spec()).compositor(gfx::Gfx::default()).cpu_first(rune::CpuFirst::Off)
}

#[cfg(target_arch = "wasm32")]
mod web {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = window, js_name = bolhaStartCamera)]
        pub fn start_camera_js();
        #[wasm_bindgen(js_namespace = console, js_name = error)]
        pub fn log_error(message: &str);
    }

    /// A motion grid (`cols` × `rows`, 0..1 per cell, mirrored so x matches the screen).
    #[wasm_bindgen]
    pub fn bolha_motion(grid: &[f32], cols: u32, rows: u32) {
        super::input::set_motion(grid, cols as usize, rows as usize);
    }

    /// One RGBA frame of `bolha_cam_size()` pixels for the chrome to reflect.
    #[wasm_bindgen]
    pub fn bolha_frame(rgba: &[u8]) {
        super::input::set_frame(rgba);
    }

    /// 0 waiting, 1 camera live, 2 no camera.
    #[wasm_bindgen]
    pub fn bolha_source(source: u8) {
        super::input::set_source(source);
    }

    /// Pointer position, 0..1 of the viewport (y down); `inside` false when it left the page.
    #[wasm_bindgen]
    pub fn bolha_pointer(x: f32, y: f32, inside: bool) {
        super::input::set_pointer(if inside { Some([x, y]) } else { None });
    }

    /// Gravity along the screen plane, in g (y down), from the accelerometer.
    #[wasm_bindgen]
    pub fn bolha_tilt(x: f32, y: f32) {
        super::input::set_tilt([x, y]);
    }

    /// Stop reflecting a frame (camera turned off and no background picture).
    #[wasm_bindgen]
    pub fn bolha_frame_clear() {
        super::input::clear_frame();
    }

    /// The settings panel's values, in the order of `input::Config`.
    #[wasm_bindgen]
    pub fn bolha_config(values: &[f32]) {
        super::input::set_config(values);
    }

    /// A background picture (RGBA8, `w` × `h`), cropped to the stage's aspect.
    #[wasm_bindgen]
    pub fn bolha_bg(rgba: &[u8], w: u32, h: u32) {
        super::input::set_background(rgba, w, h);
    }

    #[wasm_bindgen]
    pub fn bolha_bg_clear() {
        super::input::clear_background();
    }

    /// Show (true) or hide (false) the HUD.
    #[wasm_bindgen]
    pub fn bolha_ui(visible: bool) {
        super::input::UI_HIDDEN.set(!visible);
    }

    /// Sound analysis for this frame: level, bass, treble, four mid bands (0..~1 each).
    #[wasm_bindgen]
    pub fn bolha_audio(values: &[f32]) {
        super::input::set_audio(values);
    }

    /// A beat just hit, this hard (0..1).
    #[wasm_bindgen]
    pub fn bolha_beat(strength: f32) {
        super::input::beat(strength);
    }

    /// A quick click / tap at this point (0..1 of the viewport): splits the nearest bubble.
    #[wasm_bindgen]
    pub fn bolha_tap(x: f32, y: f32) {
        super::input::tap(x, y);
    }

    /// The main bubble's shape as a signed distance field (`w` × `h`, negative inside, in
    /// fractions of the longer side) and its deepest inside point.
    #[wasm_bindgen]
    pub fn bolha_shape(sdf: &[f32], w: u32, h: u32, depth: f32) {
        super::input::set_shape(sdf, w, h, depth);
    }

    /// Back to a plain round bubble.
    #[wasm_bindgen]
    pub fn bolha_shape_clear() {
        super::input::clear_shape();
    }

    /// Calls every drop back to the main bubble.
    #[wasm_bindgen]
    pub fn bolha_gather() {
        super::input::gather();
    }

    #[wasm_bindgen]
    pub fn bolha_config_len() -> u32 {
        super::input::CONFIG_LEN as u32
    }

    #[wasm_bindgen]
    pub fn bolha_cam_size() -> Vec<u32> {
        vec![super::input::CAM_W, super::input::CAM_H]
    }

    #[wasm_bindgen(start)]
    pub fn start() {
        if let Err(e) = super::app().canvas_id("bolha").full_viewport().try_run() {
            log_error(&e);
        }
    }
}

fn start_camera() {
    #[cfg(target_arch = "wasm32")]
    web::start_camera_js();
}
