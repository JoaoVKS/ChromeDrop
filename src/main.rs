//! Native window / headless preview. With no camera the bubble plays its idle demo;
//! `BOLHA_TEST_FRAME=1` feeds a made-up camera frame to check the reflection.
//! `cargo run -p bolha -- --snap target/bolha.png --at 4`

fn main() {
    if std::env::var_os("BOLHA_TEST_FRAME").is_some() {
        use bolha::input::{CAM_H, CAM_W, set_frame};
        let mut px = vec![0u8; (CAM_W * CAM_H * 4) as usize];
        for y in 0..CAM_H {
            for x in 0..CAM_W {
                let (u, v) = (x as f32 / CAM_W as f32, y as f32 / CAM_H as f32);
                // A warm wall, a window on the left, and a "person" in the middle.
                let mut c = [0.55 + 0.2 * v, 0.45 + 0.1 * v, 0.38];
                if u < 0.25 && v < 0.6 {
                    c = [0.9, 0.95, 1.0];
                }
                let (dx, dy) = (u - 0.5, v - 0.45);
                if dx * dx * 2.2 + dy * dy < 0.02 {
                    c = [0.85, 0.62, 0.5];
                }
                if (dx.abs() < 0.22) && v > 0.62 {
                    c = [0.1, 0.25, 0.6];
                }
                let i = ((y * CAM_W + x) * 4) as usize;
                for k in 0..3 {
                    px[i + k] = (c[k] * 255.0) as u8;
                }
                px[i + 3] = 255;
            }
        }
        set_frame(&px);
    }
    bolha::app().run();
}
