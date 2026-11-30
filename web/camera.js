// Feeds the Rune app: a motion grid from frame differences (mirrored like a selfie, so x matches
// the screen) and a small colour frame the chrome reflects. Without a camera, the mouse or a
// finger stirs the same grid.
import init, { bolha_motion, bolha_frame, bolha_frame_clear, bolha_source, bolha_cam_size, bolha_pointer, bolha_tilt, bolha_tap } from './app.js';

// Pointer events over the buttons and the settings panel are for them, not for the bubble.
const overUi = (e) => !!(e.target && e.target.closest && e.target.closest('.ui'));

const COLS = 16, ROWS = 12;          // motion grid the bubble reads
const MW = 64, MH = 48;              // analysis resolution (4×4 px per cell)
const GAIN = 5.0;                    // how strongly a cell's mean difference counts
const NOISE = 10;                    // per-pixel difference (0..255) ignored as sensor noise

await init();
const [CW, CH] = Array.from(bolha_cam_size());

const grid = new Float32Array(COLS * ROWS);
let prev = null;
let mode = 'waiting';                // 'waiting' | 'camera' | 'mouse'
let video = null;

const motionCanvas = new OffscreenCanvas(MW, MH);
const motionCtx = motionCanvas.getContext('2d', { willReadFrequently: true });
const frameCanvas = new OffscreenCanvas(CW, CH);
const frameCtx = frameCanvas.getContext('2d', { willReadFrequently: true });

function drawCover(ctx, w, h) {
    // Crop the video to the target aspect (centre), so pixels aren't stretched.
    const vw = video.videoWidth, vh = video.videoHeight;
    const s = Math.max(w / vw, h / vh);
    const sw = w / s, sh = h / s;
    ctx.drawImage(video, (vw - sw) / 2, (vh - sh) / 2, sw, sh, 0, 0, w, h);
}

function cameraTick() {
    if (mode !== 'camera' || video.readyState < 2) return;
    // Reflection frame.
    drawCover(frameCtx, CW, CH);
    const f = frameCtx.getImageData(0, 0, CW, CH).data;
    bolha_frame(new Uint8Array(f.buffer, f.byteOffset, f.byteLength));

    // Motion: grayscale difference against the previous frame, pooled into cells.
    drawCover(motionCtx, MW, MH);
    const d = motionCtx.getImageData(0, 0, MW, MH).data;
    const gray = new Uint8Array(MW * MH);
    for (let i = 0, p = 0; i < gray.length; i++, p += 4) {
        gray[i] = (d[p] * 77 + d[p + 1] * 150 + d[p + 2] * 29) >> 8;
    }
    const cell = new Float32Array(COLS * ROWS);
    if (prev) {
        const cw = MW / COLS, ch = MH / ROWS;
        for (let y = 0; y < MH; y++) {
            for (let x = 0; x < MW; x++) {
                const i = y * MW + x;
                const diff = Math.abs(gray[i] - prev[i]);
                if (diff > NOISE) {
                    // Mirror x so the grid matches what the person sees.
                    const cx = COLS - 1 - Math.floor(x / cw);
                    const cy = Math.floor(y / ch);
                    cell[cy * COLS + cx] += diff - NOISE;
                }
            }
        }
        const norm = 1 / (cw * ch * 255);
        for (let i = 0; i < cell.length; i++) {
            const v = Math.min(1, cell[i] * norm * GAIN);
            // Fast rise, short tail: the bubble keeps reaching for a moment after you stop.
            grid[i] = Math.max(v, grid[i] * 0.6);
        }
        bolha_motion(grid, COLS, ROWS);
    }
    prev = gray;
}

// One loop, always on the screen's frames. Where the browser says when a new video frame
// arrives, only new frames are analysed (the same frame twice would read as "no motion").
let freshFrame = false;
let frameWatch = false;
function watchFrames(v) {
    if (!('requestVideoFrameCallback' in v)) return false;
    const onFrame = () => {
        if (video !== v) return; // camera stopped or replaced: let this watcher end
        freshFrame = true;
        v.requestVideoFrameCallback(onFrame);
    };
    v.requestVideoFrameCallback(onFrame);
    return true;
}

function loop() {
    if (mode === 'camera') {
        if (!frameWatch || freshFrame) {
            freshFrame = false;
            cameraTick();
        }
    } else if (mode === 'mouse') {
        for (let i = 0; i < grid.length; i++) grid[i] *= 0.82;
        bolha_motion(grid, COLS, ROWS);
    }
    requestAnimationFrame(loop);
}

// Mouse / touch fallback: speed splats into the grid where the pointer is.
let last = null;
addEventListener('pointermove', (e) => {
    if (mode === 'camera' || overUi(e)) return;
    if (mode === 'waiting') return setMode('mouse');
    const x = e.clientX / innerWidth, y = e.clientY / innerHeight;
    if (last) {
        const speed = Math.hypot(x - last.x, y - last.y) * 40;
        const gx = x * COLS - 0.5, gy = y * ROWS - 0.5;
        for (let cy = 0; cy < ROWS; cy++) {
            for (let cx = 0; cx < COLS; cx++) {
                const dd = (cx - gx) ** 2 + (cy - gy) ** 2;
                const i = cy * COLS + cx;
                grid[i] = Math.min(1, grid[i] + speed * Math.exp(-dd / 1.5));
            }
        }
    }
    last = { x, y };
}, { capture: true, passive: true });

// The pointer attracts the drop (always, camera or not). A finger only pulls while it touches.
function sendPointer(e, inside) {
    bolha_pointer(e.clientX / innerWidth, e.clientY / innerHeight, inside && !overUi(e));
}
addEventListener('pointermove', (e) => {
    if (e.pointerType !== 'touch' || e.buttons) sendPointer(e, true);
}, { passive: true });
addEventListener('pointerdown', (e) => sendPointer(e, true), { passive: true });
addEventListener('pointerup', (e) => { if (e.pointerType === 'touch') sendPointer(e, false); }, { passive: true });
addEventListener('pointercancel', (e) => sendPointer(e, false), { passive: true });
document.documentElement.addEventListener('pointerleave', (e) => sendPointer(e, false));

// A quick click or tap (short, barely moving) splits the nearest bubble.
const presses = new Map();
addEventListener('pointerdown', (e) => {
    if (!overUi(e)) presses.set(e.pointerId, { x: e.clientX, y: e.clientY, t: performance.now() });
}, { passive: true });
addEventListener('pointerup', (e) => {
    const p = presses.get(e.pointerId);
    presses.delete(e.pointerId);
    if (!p || overUi(e) || (e.pointerType === 'mouse' && e.button !== 0)) return;
    if (performance.now() - p.t < 300 && Math.hypot(e.clientX - p.x, e.clientY - p.y) < 12) {
        bolha_tap(e.clientX / innerWidth, e.clientY / innerHeight);
    }
}, { passive: true });
addEventListener('pointercancel', (e) => presses.delete(e.pointerId), { passive: true });
addEventListener('blur', () => bolha_pointer(0.5, 0.5, false));

// Accelerometer: gravity along the screen plane, in g, as if the drop sat on the glass and the
// phone were the tilting table. Smoothing and the dead zone live in the sim.
let tiltSign = 0;                    // +1/-1 once we know the platform's sign convention
let signVotes = 0;
let beta = null;
addEventListener('deviceorientation', (e) => { beta = e.beta; });
function onMotion(e) {
    const g = e.accelerationIncludingGravity;
    if (!g || g.x == null || g.y == null) return;
    // Per spec this is the reaction to gravity (upright phone → y ≈ +9.8). Some browsers report it
    // inverted; check against the orientation angle when we have it and flip if they disagree.
    if (beta != null && Math.abs(Math.sin(beta * Math.PI / 180)) > 0.3 && tiltSign === 0) {
        signVotes += Math.sign(g.y * Math.sin(beta * Math.PI / 180));
        if (Math.abs(signVotes) >= 10) tiltSign = Math.sign(signVotes);
    }
    const s = tiltSign || 1;
    // Where things fall, in the device frame with y down the screen.
    const fx = -g.x * s / 9.81, fy = g.y * s / 9.81;
    // Turn the device frame into the screen frame when the page is rotated.
    const ang = ((screen.orientation && screen.orientation.angle) ?? window.orientation ?? 0) * Math.PI / 180;
    const c = Math.cos(ang), n = Math.sin(ang);
    bolha_tilt(fx * c + fy * n, -fx * n + fy * c);
}
function startMotion() {
    if (typeof DeviceMotionEvent === 'undefined') return;
    // Listen right away: where no permission is needed, events just start arriving.
    addEventListener('devicemotion', onMotion);
    if (typeof DeviceMotionEvent.requestPermission === 'function') {
        // iOS (and some others) only deliver after asking, and only from a tap.
        addEventListener('pointerup', () => {
            DeviceMotionEvent.requestPermission().catch(() => {});
            if (typeof DeviceOrientationEvent !== 'undefined' && DeviceOrientationEvent.requestPermission) {
                DeviceOrientationEvent.requestPermission().catch(() => {});
            }
        }, { once: true });
    }
}
startMotion();

function setMode(m) {
    mode = m;
    bolha_source(m === 'camera' ? 1 : m === 'mouse' ? 2 : 0);
    dispatchEvent(new CustomEvent('bolha-camera', { detail: m }));
}

// A second click while the permission prompt is still open must not open a second stream.
let starting = null;
let camGen = 0;                      // bumped by stopCamera, so a start still in flight gives up
function stopCamera() {
    camGen++;
    starting = null;
    if (video && video.srcObject) video.srcObject.getTracks().forEach((t) => t.stop());
    video = null;
    prev = null;
    grid.fill(0);
    bolha_frame_clear();
    setMode('mouse');
}

function startCamera() {
    if (mode === 'camera') return Promise.resolve();
    if (!starting) {
        const p = openCamera().finally(() => { if (starting === p) starting = null; });
        starting = p;
    }
    return starting;
}
async function openCamera() {
    const gen = camGen;
    try {
        const stream = await navigator.mediaDevices.getUserMedia({
            video: { facingMode: 'user', width: { ideal: 640 }, height: { ideal: 480 } },
            audio: false,
        });
        const v = document.createElement('video');
        v.muted = true;
        v.playsInline = true;
        v.srcObject = stream;
        try {
            await v.play();
        } catch (err) {
            stream.getTracks().forEach((t) => t.stop());
            throw err;
        }
        if (gen !== camGen) {
            // Turned off while the browser was still asking.
            stream.getTracks().forEach((t) => t.stop());
            return;
        }
        video = v;
        prev = null;
        freshFrame = false;
        frameWatch = watchFrames(v);
        setMode('camera');
    } catch (err) {
        console.warn('Bolha: no camera, using the mouse.', err);
        if (gen === camGen) setMode('mouse');
    }
}

window.bolhaStartCamera = startCamera;
window.bolhaStopCamera = stopCamera;
window.bolhaCameraMode = () => mode;
requestAnimationFrame(loop);
// The start screen (web/ui.js) asks first, so the camera only opens once someone picks it. With
// the start screen turned off, the last choice is restored straight away.
let wantCamera = true;
try { wantCamera = JSON.parse(localStorage.getItem('bolha.config') || '{}').camera !== false; } catch {}
let asking = true;
try { asking = localStorage.getItem('bolha.welcome') !== 'off'; } catch {}
if (wantCamera && !asking) startCamera(); else setMode('mouse');
