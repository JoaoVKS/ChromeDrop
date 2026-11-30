# c h r o m e

A big bubble of liquid chrome that reacts to the motion your camera sees. Built with
[Rune](https://github.com/anomalyco/rune) (Rust → WebAssembly, rendered with WebGPU).

- Wherever you move, the bubble stretches lobes toward it and the whole body leans that way.
- Sudden moves make the surface wobble like jelly.
- The chrome reflects the camera image, mirrored like a real mirror.
- Without a camera, the mouse or touch moves the bubble. Before any input, it moves on its own.
- The mouse (or your finger, while touching) pulls the bubble with a gentle gravity: it speeds up,
  overshoots a little and settles under it, stretching in the direction it slides.
- On phones, the accelerometer turns the screen into a tilting table: the drop runs downhill and
  bounces softly off the edges.
- The forces that pull the drop also deform it: it stretches and bulges toward the pull.
- When the page opens, a start screen asks what the bubble should see (camera, your photo or
  video, or nothing) and hear (microphone, computer audio, the video's sound, or nothing). Nothing
  is requested before that choice. It can be turned off, and reopened from General → Interface.
- Top-right corner: full screen (`F`), hide the interface (`H`) and settings.
- The settings panel is split into tabs (General, Shape, Drops, Forces, Sound, Visual). It adjusts
  size, viscosity, jelly, deformation, bounce, each force (each one can be switched off), camera,
  reflection, metal color and rainbow, and has presets. Everything is saved in `localStorage`.
- A bar at the bottom holds whole-look presets (body, drops, sound reactions, shape and filters
  at once). "+" saves the current look as your own preset (stored in `localStorage`); hover one of
  yours to delete it. The bar can be turned off in General → Interface.
- Reacts to sound from the microphone, the computer (desktop Chrome/Edge: share a tab or the
  screen and tick "Share audio") or the background video: it swells with the bass, shakes on the
  beats, its rim dances with the mids and it shines with the highs. Each reaction has its own
  switch and strength.
- Beats follow the song's tempo ("On tempo": finds the BPM, ignores off-beat sounds and fills in
  missing beats) or every bass hit ("Every hit").
- Many bubbles: a click or quick tap splits the nearest bubble. Drops merge on contact (or collide
  like marbles), can conserve volume, return to the mother after a while, and sharp reactions
  (beats, strong motion, hitting the edges) can release drops on their own. "Gather all" calls
  them all back.
- Shapes for the main bubble: built-in shapes (heart, star, drop, moon, bolt, flower, cat, smile,
  note, diamond, plus, ring), text in a font of your choice, or your own image (PNG/SVG by its
  transparent outline; photos without transparency are split by brightness). The shape is
  "inflated" like a chrome balloon and can be blended with the circle, scaled, rotated and spun.
- Filters: bloom, chromatic aberration, grain, vignette, saturation, hue (shifts every color),
  scanlines, pixelate and posterize, with ready-made looks (Cinema, Dream, Arcade, Old film). With
  all of them at zero the bubble is drawn directly, at no extra cost.
- Background photo or video of your own: stored only in the browser (IndexedDB), no hosting.
  Without a camera, the chrome reflects that background.

## Run it now

The `dist/` folder comes prebuilt. Double-click `serve.bat` (needs Python) or run:

```
python serve.py
```

`http://localhost:8000` opens by itself. Allow the camera when the browser asks.
Use an up-to-date Chrome or Edge (WebGPU, or WebGL2 where it is missing).

Another port, without opening the browser: `python serve.py 8001 --no-browser`.

### GitHub Pages

`.github/workflows/pages.yml` publishes `dist/` on every push to `main`. Once, on GitHub:
Settings → Pages → Source: **GitHub Actions**. The site comes up at
`https://<user>.github.io/<repo>/`, over HTTPS, so camera, microphone and tilt work there.

> Opening `index.html` straight from the file does not work: the browser only loads the wasm and
> allows the camera when the page comes from a server (localhost counts).

## How it works

| File | What it does |
| --- | --- |
| `src/lib.rs` | The Rune app: the stage, the HUD (status, motion meter, camera button) and the `bolha_*` functions JavaScript calls |
| `src/gfx.rs` | Rune `Compositor`: in the `effect(BUBBLE)` slot it draws the bubble with its own WGSL pipeline and uploads the camera frame to a texture |
| `src/bolha.wgsl` | The shader: a 2D distance field (sphere + vibration modes + lobes with smooth union) lifted into a dome, reflecting a studio and the camera, with Fresnel and an iridescent film |
| `src/post.rs`, `src/post.wgsl` | Filters: the bubble goes to an offscreen texture, through the bloom chain and is composited with the other filters |
| `src/sim.rs` | The spring body: finds the motion peaks, ties each peak to a lobe, leans the center and makes the modes ring on sudden moves |
| `src/input.rs` | Bridge between the page and the app (motion grid and camera frame) |
| `web/camera.js` | `getUserMedia`, frame differencing on a 16×12 grid, sends the 256×192 frame for the reflection, mouse/touch fallback, pointer and accelerometer |
| `web/shape.js` | Shapes: draws the shape, text or image on a canvas, takes its distance field (Felzenszwalb) and "inflates" the inside (Poisson) for the chrome dome |
| `web/audio.js` | Sound sources and analysis (bass, mids, highs with automatic levelling) |
| `web/beat-worklet.js` | Beats on the audio clock: kick onsets, BPM by autocorrelation, and the tempo grid ("On tempo") or every onset ("Every hit") |
| `web/ui.js` | Buttons, the settings panel (sends the list to `input::Config`) and the background saved in IndexedDB |

Quick tweaks:

- **Camera sensitivity**: `GAIN` and `NOISE` in `web/camera.js`.
- **Bubble size**: `BASE_RADIUS` in `src/sim.rs`.
- **Springs (softer/firmer)**: the `k, c` pairs in the `step(...)` calls in `Sim::step`.
- **Mouse pull**: `POINTER_G` (strength) and `POINTER_SOFT` in `src/sim.rs`.
- **Tilt**: `TILT_G` (strength), `TILT_DEAD` (dead zone) and `TILT_TAU` (smoothing) in
  `src/sim.rs`; `DRAG` controls how much it slides.
- **Chrome and studio color**: `f0` and `studio()` in `src/bolha.wgsl`.

The accelerometer only works in a secure context (HTTPS or `localhost`). To test on a phone over
the local network, serve over HTTPS (for example, with a tunnel). On iOS, tap the screen once to
enable the sensor.

## Rebuild

Requirements: [rustup](https://rustup.rs), Python 3.11+ and wasm-bindgen at the lockfile's version:

```
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129 --locked
```

`rust-toolchain.toml` pins Rust 1.99.1, the same as Rune. Then, in PowerShell:

```
./build.ps1
```

It compiles the wasm, runs wasm-bindgen and copies the page, scripts, icons and notices into
`dist/`. It also remaps your home folder to `~` in the build, so the published wasm doesn't carry
local paths (Rust keeps source paths for panic messages), and stops if one slips through.

The `Inter-*.ttf` fonts in `dist/` come from `crates/rune/assets/web/` in the Rune repository.
They only need copying again if you update Rune.

To preview it on the desktop: a native window with just the bubble. The mouse pulls it and a
click splits it; the camera, sound and settings panel live in the web page, so they aren't here.

```
cargo run --bin bolha
```

Or render an image without opening a window: `cargo run --bin bolha -- --snap bolha.png --at 4`.

## License

MIT: see [LICENSE](LICENSE). You're free to use, change and share it.

## Credits and licenses

- **[Rune](https://github.com/anomalyco/rune)** by Anomaly: the Rust UI framework and renderer this
  app is built on (MIT License).
- **[Inter](https://github.com/rsms/inter)** by The Inter Project Authors: the interface font
  (SIL Open Font License 1.1).

Full license texts and the other bundled crates are listed in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
