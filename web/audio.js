// Listens to a sound source (microphone, the computer's audio via screen sharing, or the
// background video) and hands the app a few numbers each frame: level, bass, treble, four mid
// bands, and beats. Everything is auto-levelled, so quiet rooms and loud songs both move it.
import { bolha_audio, bolha_beat } from './app.js';

const mobile = /Android|iPhone|iPad|iPod/i.test(navigator.userAgent);
export const canMic = !!navigator.mediaDevices?.getUserMedia;
// Sharing the computer's sound only exists in desktop Chrome / Edge (and friends).
export const canSystem = !!navigator.mediaDevices?.getDisplayMedia && !mobile;

const opts = { gain: 1, sens: 0.5, mode: 'grid' };
export function setOptions(o) {
    Object.assign(opts, o);
    if (beatNode) beatNode.port.postMessage({ mode: opts.mode, sens: opts.sens });
}

let ctx = null;
let analyser = null;
let input = null;        // the AudioNode feeding the analyser
let stream = null;       // mic / display stream, to stop its tracks
let kind = 'off';
let media = null;        // the background <video> while it is the source
const mediaNodes = new WeakMap(); // a media element can only be wrapped once
// Beats come from an AudioWorklet (web/beat-worklet.js) on the audio clock; the old per-frame
// detector below is only a fallback for browsers without worklets.
let beatNode = null;
let workletReady = null;
const listeners = { state: [], frame: [], beat: [], tempo: [] };
export function on(ev, cb) { listeners[ev].push(cb); }
const emit = (ev, ...a) => listeners[ev].forEach((cb) => cb(...a));
export const current = () => kind;

function context() {
    if (!ctx) {
        ctx = new AudioContext();
        // Browsers start audio suspended until the person touches the page.
        const resume = () => ctx.state === 'suspended' && ctx.resume();
        addEventListener('pointerdown', resume, { passive: true });
        addEventListener('keydown', resume);
    }
    if (ctx.state === 'suspended') ctx.resume().catch(() => {});
    return ctx;
}

const RAW = { echoCancellation: false, noiseSuppression: false, autoGainControl: false };

let startSeq = 0;
export async function start(which, getMedia) {
    stop(false);
    const seq = ++startSeq;
    const c = context();
    if (which === 'mic') {
        if (!canMic) throw new Error('This browser does not give access to the microphone.');
        const s = await navigator.mediaDevices.getUserMedia({ audio: RAW, video: false });
        if (seq !== startSeq) { s.getTracks().forEach((t) => t.stop()); return; }
        stream = s;
        input = c.createMediaStreamSource(stream);
    } else if (which === 'system') {
        if (!canSystem) throw new Error('Capturing the computer\'s sound only works in desktop Chrome or Edge.');
        const s = await navigator.mediaDevices.getDisplayMedia({
            video: true, audio: RAW, systemAudio: 'include', selfBrowserSurface: 'exclude', surfaceSwitching: 'include',
        });
        if (seq !== startSeq) { s.getTracks().forEach((t) => t.stop()); return; }
        stream = s;
        if (!stream.getAudioTracks().length) {
            stream.getTracks().forEach((t) => t.stop());
            stream = null;
            throw new Error('No sound came with it. Pick a tab or the whole screen and tick "Share audio".');
        }
        // Only the sound matters; the picture is dropped right away.
        stream.getVideoTracks().forEach((t) => t.stop());
        stream.getAudioTracks()[0].addEventListener('ended', () => { stop(); });
        input = c.createMediaStreamSource(new MediaStream(stream.getAudioTracks()));
    } else if (which === 'video') {
        const m = getMedia && getMedia();
        if (!m || m.tagName !== 'VIDEO') throw new Error('Choose a background video first (in Visual → Background).');
        let node = mediaNodes.get(m);
        if (!node) {
            node = c.createMediaElementSource(m);
            node.connect(c.destination); // so it can still be heard
            mediaNodes.set(m, node);
        }
        m.muted = false;
        m.play().catch(() => {});
        media = m;
        input = node;
    } else {
        return;
    }
    analyser = c.createAnalyser();
    analyser.fftSize = 2048;
    analyser.smoothingTimeConstant = 0.55;
    analyser.minDecibels = -85;
    analyser.maxDecibels = -20;
    input.connect(analyser);
    await startBeats(c, input, seq);
    if (seq !== startSeq) return; // another source was picked meanwhile (and already cleaned this one up)
    kind = which;
    reset();
    emit('state', kind);
    if (!ticking) { ticking = true; requestAnimationFrame(tick); }
}

async function startBeats(c, src, seq) {
    if (!c.audioWorklet) return;
    try {
        workletReady ||= c.audioWorklet.addModule('./beat-worklet.js');
        await workletReady;
        if (seq !== startSeq) return;
        beatNode = new AudioWorkletNode(c, 'beat', { numberOfOutputs: 1 });
        // Keep it pulled by the graph without making a sound.
        const silent = c.createGain();
        silent.gain.value = 0;
        beatNode.connect(silent).connect(c.destination);
        beatNode.port.postMessage({ mode: opts.mode, sens: opts.sens });
        beatNode.port.onmessage = (e) => {
            const d = e.data;
            if (d.beat) {
                bolha_beat(d.beat);
                emit('beat', d.beat, d.predicted, d.t);
            }
            if (d.beat || d.tempo) emit('tempo', d.bpm, d.locked);
        };
        src.connect(beatNode);
    } catch (err) {
        console.warn('Bolha: worklet beat detector unavailable; using the simple one.', err);
        beatNode = null;
    }
}

export function stop(notify = true) {
    if (beatNode) {
        try { if (input) input.disconnect(beatNode); } catch {}
        beatNode.port.onmessage = null;
        beatNode.disconnect();
        beatNode = null;
    }
    emit('tempo', 0, false);
    if (input && analyser) { try { input.disconnect(analyser); } catch {} }
    if (stream) stream.getTracks().forEach((t) => t.stop());
    if (media) media.muted = true;
    stream = null; input = null; analyser = null; media = null;
    const was = kind;
    kind = 'off';
    bolha_audio(new Float32Array(7));
    if (notify && was !== 'off') emit('state', kind);
}

// ---- Analysis --------------------------------------------------------------------------------

// Bands in Hz: bass, four mids (low → high), treble.
const BANDS = [[25, 150], [150, 400], [400, 1000], [1000, 2500], [2500, 5000], [5000, 14000]];
let freq, time, prevLow = 0;
let floor, peak, env;
let fluxHist = [];
let lastBeat = 0, lastT = 0, levelEnv = 0;

function reset() {
    const n = analyser.frequencyBinCount;
    freq = new Uint8Array(n);
    prevLow = 0;
    time = new Float32Array(analyser.fftSize);
    floor = BANDS.map(() => 0.3);
    peak = BANDS.map(() => 0.6);
    env = BANDS.map(() => 0);
    fluxHist = [];
    lastBeat = -1e9;
    levelEnv = 0;
    lastT = performance.now();
}

function bandAvg(lo, hi) {
    const hz = ctx.sampleRate / analyser.fftSize;
    const a = Math.max(1, Math.floor(lo / hz)), b = Math.min(freq.length - 1, Math.ceil(hi / hz));
    let s = 0;
    for (let i = a; i <= b; i++) s += freq[i];
    return s / ((b - a + 1) * 255);
}

// For offline tests: drive the analysis from an OfflineAudioContext, one frame per call.
let manual = false;
export function _attach(c, a) { ctx = c; analyser = a; manual = true; reset(); }
export function _frame(now) { analyze(now); }

// One analysis loop at a time, however often the source changes.
let ticking = false;
function tick(now) {
    if (!analyser || manual) { ticking = false; return; }
    analyze(now);
    requestAnimationFrame(tick);
}

function analyze(now) {
    const dt = Math.min(0.1, Math.max(0.001, (now - lastT) / 1000));
    lastT = now;
    analyser.getByteFrequencyData(freq);
    analyser.getFloatTimeDomainData(time);

    const out = new Float32Array(7);
    const vals = BANDS.map(([lo, hi], i) => {
        const raw = bandAvg(lo, hi);
        // Track the band's own quiet floor and loud peak, so the reaction uses its range.
        floor[i] = raw < floor[i] ? floor[i] + (raw - floor[i]) * Math.min(1, dt * 4) : floor[i] + (raw - floor[i]) * dt * 0.05;
        peak[i] = Math.max(raw, peak[i] * Math.exp(-dt * 0.2), floor[i] + 0.12);
        const v = Math.min(1.5, Math.max(0, (raw - floor[i]) / (peak[i] - floor[i])) * opts.gain);
        // Snappy rise, softer fall.
        env[i] += (v - env[i]) * (v > env[i] ? Math.min(1, dt * 30) : Math.min(1, dt * 7));
        return env[i];
    });

    let rms = 0;
    for (let i = 0; i < time.length; i++) rms += time[i] * time[i];
    rms = Math.sqrt(rms / time.length);
    const level = Math.min(1, rms * 4 * opts.gain);
    levelEnv += (level - levelEnv) * (level > levelEnv ? 0.5 : 0.08);

    out[0] = levelEnv;
    out[1] = vals[0];          // bass
    out[2] = vals[5];          // treble
    out[3] = vals[1]; out[4] = vals[2]; out[5] = vals[3]; out[6] = vals[4];
    bolha_audio(out);

    emit('frame', levelEnv, vals);
    if (beatNode) return;

    // Fallback beats (no AudioWorklet): a jump in the low end's energy well above how much it
    // usually moves. The band's average (not bin by bin) keeps noise and hiss from looking like hits.
    const low = bandAvg(30, 160);
    const flux = Math.max(0, low - prevLow);
    prevLow = low;
    fluxHist.push(flux);
    if (fluxHist.length > 60) fluxHist.shift();
    const mean = fluxHist.reduce((a, b) => a + b, 0) / fluxHist.length;
    const sd = Math.sqrt(fluxHist.reduce((a, b) => a + (b - mean) ** 2, 0) / fluxHist.length);
    // Above its usual wobble AND a real jump: hiss and room noise never clear the second bar.
    const thr = Math.max(mean + (3.0 - 2.0 * opts.sens) * sd, 0.12 - 0.09 * opts.sens);
    let beat = 0;
    if (fluxHist.length > 20 && flux > thr && now - lastBeat > 170 && levelEnv > 0.01) {
        lastBeat = now;
        beat = Math.min(1, (flux - thr) / (thr + 1e-3) + 0.2);
        bolha_beat(beat);
        emit('beat', beat, false);
    }
}

export const isMobile = mobile;
