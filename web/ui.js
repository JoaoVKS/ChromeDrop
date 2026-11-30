// The page's own interface: full screen, hiding the interface, the settings panel (saved in
// localStorage) and a background photo or video (saved in IndexedDB, so it never leaves this
// browser and needs no hosting). Runs after camera.js has started the app.
import { bolha_config, bolha_config_len, bolha_ui, bolha_gather, bolha_bg, bolha_bg_clear, bolha_frame, bolha_frame_clear, bolha_cam_size } from './app.js';
import * as audio from './audio.js';
import * as shapes from './shape.js';
import { bolha_shape, bolha_shape_clear } from './app.js';

const $ = (s) => document.querySelector(s);

// ---- Settings --------------------------------------------------------------------------------

// Order matters: it is the order `input::Config` reads them in (src/input.rs).
const ORDER = ['size', 'viscosity', 'jelly', 'deform', 'bounce', 'wrap', 'pointer_on', 'pointer_g', 'repel',
    'tilt_on', 'tilt_g', 'motion_on', 'motion_gain', 'auto', 'hue', 'tint', 'iridescence', 'reflect', 'bg_bright',
    'audio_pulse', 'audio_beat', 'audio_shape', 'audio_shine',
    'split_on', 'child_size', 'child_var', 'max_drops', 'fuse', 'conserve', 'child_life', 'child_follow',
    'eject_on', 'eject_threshold', 'eject_count', 'eject_beat', 'eject_motion', 'eject_impact', 'child_attract',
    'grain', 'aberration', 'bloom', 'bloom_threshold', 'vignette', 'scanlines', 'pixelate', 'posterize', 'saturation',
    'shape_morph', 'shape_scale', 'shape_angle', 'shape_spin', 'hue_shift'];
const SHAPE_KEYS = ['shape_kind', 'shape_name', 'shape_text', 'shape_font', 'shape_bold', 'shape_on',
    'shape_morph', 'shape_scale', 'shape_angle', 'shape_spin'];
// With "Filters on" off, these go out as their neutral value.
const FILTER_NEUTRAL = { grain: 0, aberration: 0, bloom: 0, vignette: 0, scanlines: 0, pixelate: 0, posterize: 0, saturation: 1, hue_shift: 0 };
const FILTER_KEYS = ['grain', 'aberration', 'bloom', 'bloom_threshold', 'vignette', 'scanlines', 'pixelate', 'posterize', 'saturation', 'hue_shift'];
const DEFAULTS = {
    size: 1, viscosity: 1, jelly: 1, deform: 1, bounce: 0.3, wrap: false,
    pointer_on: true, pointer_g: 1, repel: false, tilt_on: true, tilt_g: 1,
    motion_on: true, motion_gain: 1, auto: true,
    hue: 0.9, tint: 0, iridescence: 1, reflect: true, bg_bright: 0.8,
    camera: true,
    audio_source: 'off', audio_gain: 1, audio_sens: 0.5, audio_beat_mode: 'grid',
    audio_pulse_on: true, audio_pulse: 1, audio_beat_on: true, audio_beat: 1,
    audio_shape_on: true, audio_shape: 1, audio_shine_on: true, audio_shine: 1,
    split_on: true, child_size: 0.45, child_var: 0.3, max_drops: 10, fuse: true, conserve: true,
    child_life: 0, child_follow: true,
    eject_on: false, eject_threshold: 0.5, eject_count: 2, eject_beat: true, eject_motion: true, eject_impact: true,
    child_attract_on: false, child_attract: 1,
    filters_on: true, grain: 0, aberration: 0, bloom: 0, bloom_threshold: 0.6, vignette: 0,
    scanlines: 0, pixelate: 0, posterize: 0, saturation: 1, hue_shift: 0,
    shape_kind: 'circle', shape_name: 'Heart', shape_text: 'HELLO', shape_font: 'Heavy', shape_bold: true,
    shape_on: false, shape_morph: 1, shape_scale: 1, shape_angle: 0, shape_spin: 0,
    scene_bar: true,
};
// Looks only touch the filters, so they combine with the behaviour presets above.
const LOOKS = {
    'No filter': {},
    'Cinema': { grain: 0.35, vignette: 0.55, bloom: 0.5, bloom_threshold: 0.55, aberration: 0.2, saturation: 0.85 },
    'Dream': { bloom: 1.4, bloom_threshold: 0.4, aberration: 0.3, saturation: 1.25, vignette: 0.3 },
    'Arcade': { scanlines: 0.7, pixelate: 0.22, posterize: 0.35, aberration: 0.45, bloom: 0.7, bloom_threshold: 0.5, saturation: 1.3 },
    'Old film': { grain: 0.7, vignette: 0.8, saturation: 0.15, bloom: 0.4, bloom_threshold: 0.6 },
};
// Presets and "restore" change the look and feel, never where the camera or sound come from.
const KEEP = ['camera', 'audio_source', 'audio_gain', 'audio_sens', 'audio_beat_mode', 'scene_bar'];
const kept = () => Object.fromEntries(KEEP.map((k) => [k, cfg[k]]));
const PRESETS = {
    'Mercury': {},
    'Gold': { tint: 0.85, hue: 0.9, iridescence: 0.6 },
    'Jelly': { jelly: 3, viscosity: 2.2, deform: 2.2, bounce: 0.6, tint: 0.55, hue: 0.42, iridescence: 2 },
    'Rubber ball': { viscosity: 0.35, bounce: 0.95, jelly: 1.6, deform: 0.6 },
    'Frictionless': { viscosity: 0.2, bounce: 0.85, wrap: true, deform: 1.4 },
    'Runaway': { repel: true, pointer_g: 1.6, bounce: 0.6 },
    'Strong magnet': { pointer_g: 3.5, deform: 2.6, viscosity: 0.8 },
    'Drop shower': { eject_on: true, eject_threshold: 0.25, eject_count: 3, child_life: 6, bounce: 0.6, max_drops: 16, child_var: 0.7 },
    // Beats spit drops that arc out and fall right back in.
    'Heartbeat': { eject_on: true, eject_beat: true, eject_motion: false, eject_impact: false, eject_threshold: 0.3,
        eject_count: 3, child_attract_on: true, child_attract: 1.2, child_var: 0.6, max_drops: 16 },
    'Marbles': { fuse: false, bounce: 0.85, child_size: 0.55, viscosity: 0.6, max_drops: 12 },
};

// Whole-look presets for the bottom bar: everything at once (body, drops, sound reactions, shape and
// filters), except where the camera and the sound come from.
const SCENE_KEEP = ['camera', 'audio_source', 'scene_bar'];
const SCENES = {
    'Mercury': {},
    // Made for music: no pointer, tilt or camera pull; it swells, flares and spits drops that fly
    // back to it, in cyan chrome with strong color fringes.
    'Club': { pointer_on: false, tilt_on: false, motion_on: false,
        hue: 0.545, tint: 0.4, iridescence: 0.72, bg_bright: 0.81, audio_shine: 3,
        split_on: false, child_life: 1, eject_on: true, eject_count: 4, child_attract_on: true,
        grain: 0.11, aberration: 1, bloom: 0.19, bloom_threshold: 0, saturation: 1.64 },
    'Gold dream': { tint: 0.85, hue: 0.9, iridescence: 0.6, bloom: 1.4, bloom_threshold: 0.4, aberration: 0.3,
        saturation: 1.25, vignette: 0.3 },
    'Heartbeat': { ...PRESETS['Heartbeat'], shape_kind: 'builtin', shape_name: 'Heart', shape_morph: 0.85,
        tint: 0.6, hue: 0.97, iridescence: 1.6, bloom: 0.7, bloom_threshold: 0.5 },
    'Arcade jelly': { ...PRESETS['Jelly'], ...LOOKS['Arcade'] },
    'Old film marbles': { ...PRESETS['Marbles'], ...LOOKS['Old film'], split_on: true },
};

if (bolha_config_len() !== ORDER.length) console.warn('Bolha: the settings list does not match the app.');

// Saved settings are only trusted key by key: a known name with the right type (and a real
// number). One bad value would otherwise turn into NaN and the app would refuse every update.
function clean(saved) {
    const out = {};
    if (!saved || typeof saved !== 'object') return out;
    for (const [k, v] of Object.entries(saved)) {
        if (!(k in DEFAULTS) || typeof v !== typeof DEFAULTS[k]) continue;
        if (typeof v === 'number' && !Number.isFinite(v)) continue;
        out[k] = v;
    }
    return out;
}
let cfg = { ...DEFAULTS };
try { Object.assign(cfg, clean(JSON.parse(localStorage.getItem('bolha.config') || '{}'))); } catch {}
// Settings saved before the English names: map the old shape and font names over.
const OLD_NAMES = {
    'Coração': 'Heart', 'Estrela': 'Star', 'Gota': 'Drop', 'Lua': 'Moon', 'Raio': 'Bolt', 'Flor': 'Flower',
    'Gato': 'Cat', 'Sorriso': 'Smile', 'Nota': 'Note', 'Losango': 'Diamond', 'Mais': 'Plus', 'Anel': 'Ring',
    'Sem serifa': 'Sans serif', 'Serifa': 'Serif', 'Pesada': 'Heavy', 'Máquina': 'Typewriter',
    'Manuscrita': 'Handwritten', 'Divertida': 'Playful',
};
if (!(cfg.shape_name in shapes.BUILTINS)) cfg.shape_name = OLD_NAMES[cfg.shape_name] || DEFAULTS.shape_name;
if (!(cfg.shape_font in shapes.FONTS)) cfg.shape_font = OLD_NAMES[cfg.shape_font] || DEFAULTS.shape_font;

function send() {
    // A reaction switched off is sent as strength 0; filters switched off as their neutral value.
    bolha_config(new Float32Array(ORDER.map((k) => {
        if (!cfg.filters_on && k in FILTER_NEUTRAL) return FILTER_NEUTRAL[k];
        if (k === 'shape_morph' && cfg.shape_kind === 'circle') return 0;
        return (k + '_on') in cfg && !cfg[k + '_on'] ? 0 : +cfg[k];
    })));
    audio.setOptions({ gain: cfg.audio_gain, sens: cfg.audio_sens, mode: cfg.audio_beat_mode });
}
let saveTimer = 0;
function save() {
    clearTimeout(saveTimer);
    saveTimer = setTimeout(() => localStorage.setItem('bolha.config', JSON.stringify(cfg)), 250);
}

const fmt = {
    x: (v) => `${(+v).toFixed(2)}×`,
    '%': (v) => `${Math.round(v * 100)}%`,
    n: (v) => `${Math.round(v)}`,
    s: (v) => (+v === 0 ? 'never' : `${(+v).toFixed(1)} s`),
    deg: (v) => `${Math.round(v)}°`,
    rps: (v) => (Math.abs(v) < 0.005 ? 'stopped' : `${(+v).toFixed(2)} rev/s`),
};

// Build the controls from the data-* placeholders in index.html.
const controls = {};
for (const el of document.querySelectorAll('[data-slider]')) {
    const key = el.dataset.slider;
    el.className = 'row' + (el.dataset.sub ? ' sub' : '');
    const id = 'c-' + key;
    el.innerHTML = `<label for="${id}"></label><output></output><input type="range" id="${id}">`;
    el.querySelector('label').textContent = el.dataset.label;
    const input = el.querySelector('input');
    Object.assign(input, { min: el.dataset.min, max: el.dataset.max, step: el.dataset.step });
    const out = el.querySelector('output');
    const show = () => { out.textContent = fmt[el.dataset.fmt](input.value); };
    input.addEventListener('input', () => { cfg[key] = +input.value; show(); changed(); });
    controls[key] = { row: el, set: (v) => { input.value = v; show(); } };
}
for (const el of document.querySelectorAll('[data-check]')) {
    const key = el.dataset.check;
    const row = document.createElement('label');
    row.className = 'switch' + (el.dataset.sub ? ' row sub' : '');
    if (el.dataset.sub) row.dataset.sub = el.dataset.sub;
    const span = document.createElement('span');
    span.textContent = el.dataset.label;
    const input = document.createElement('input');
    input.type = 'checkbox';
    row.append(span, input);
    el.replaceWith(row);
    input.addEventListener('change', () => {
        cfg[key] = input.checked;
        if (key === 'camera') cfg.camera ? window.bolhaStartCamera?.() : window.bolhaStopCamera?.();
        changed();
    });
    controls[key] = { row, set: (v) => { input.checked = !!v; } };
}
// The hue slider, with its rainbow track.
{
    const input = $('#hue'), out = input.parentElement.querySelector('output');
    input.addEventListener('input', () => { cfg.hue = +input.value; out.textContent = ''; changed(); });
    controls.hue = { row: input.parentElement, set: (v) => { input.value = v; } };
}

// Sub-options fade out when what they belong to is off.
function refreshSubs() {
    for (const el of document.querySelectorAll('[data-sub]')) {
        el.classList.toggle('off', !cfg[el.dataset.sub]);
    }
    const hueRow = $('[data-sub-of="tint"]');
    hueRow.classList.toggle('off', cfg.tint < 0.02);
}

function applyAll() {
    for (const [k, c] of Object.entries(controls)) c.set(cfg[k]);
    refreshSubs();
    send();
    refreshScenes();
}

function changed() {
    refreshSubs();
    send();
    save();
    if (cfg.reflect) pushReflection();
    refreshScenes();
}

for (const [name, values] of Object.entries(PRESETS)) {
    const b = document.createElement('button');
    b.className = 'pill';
    b.textContent = name;
    b.addEventListener('click', () => {
        const look = Object.fromEntries(['filters_on', ...FILTER_KEYS, ...SHAPE_KEYS].map((k) => [k, cfg[k]]));
        cfg = { ...DEFAULTS, ...values, ...kept(), ...look };
        applyAll();
        save();
    });
    $('#presets').append(b);
}
for (const [name, values] of Object.entries(LOOKS)) {
    const b = document.createElement('button');
    b.className = 'pill';
    b.textContent = name;
    b.addEventListener('click', () => {
        for (const k of FILTER_KEYS) cfg[k] = DEFAULTS[k];
        Object.assign(cfg, values, { filters_on: true });
        applyAll();
        save();
    });
    $('#looks').append(b);
}
$('#btn-gather').addEventListener('click', () => bolha_gather());
$('#btn-defaults').addEventListener('click', () => {
    cfg = { ...DEFAULTS, ...kept() };
    applyAll();
    save();
    buildShape();
});

// The HUD's "enable camera" button turns the switch on too; without a camera, reflect the background.
addEventListener('bolha-camera', (e) => {
    if (e.detail === 'camera' && !cfg.camera) {
        cfg.camera = true;
        controls.camera.set(true);
        save();
    }
    if (e.detail !== 'camera') pushReflection();
});

// ---- Preset bar -----------------------------------------------------------------------------

// Your own presets live next to the settings in localStorage.
let myScenes = [];
try {
    myScenes = JSON.parse(localStorage.getItem('bolha.scenes') || '[]')
        .filter((x) => x && typeof x.name === 'string' && x.name && x.cfg)
        .map((x) => ({ name: x.name.slice(0, 24), cfg: clean(x.cfg) }));
} catch {}
const saveMyScenes = () => { try { localStorage.setItem('bolha.scenes', JSON.stringify(myScenes)); } catch {} };

const sceneBar = $('#scene-bar'), sceneList = $('#scene-list'), sceneAdd = $('#scene-add'), sceneName = $('#scene-name');
const SCENE_FIELDS = Object.keys(DEFAULTS).filter((k) => !SCENE_KEEP.includes(k));
const snapshot = () => Object.fromEntries(SCENE_FIELDS.map((k) => [k, cfg[k]]));
const sceneConfig = (values) => ({ ...DEFAULTS, ...values, ...Object.fromEntries(SCENE_KEEP.map((k) => [k, cfg[k]])) });
function sameAsNow(values) {
    const want = sceneConfig(values);
    return SCENE_FIELDS.every((k) => {
        if (k === 'shape_on') return true; // follows shape_kind
        const a = want[k], b = cfg[k];
        return typeof a === 'number' && typeof b === 'number' ? Math.abs(a - b) < 1e-4 : a === b;
    });
}
function applyScene(values) {
    cfg = sceneConfig(values);
    applyAll();
    save();
    buildShape();
}

const sceneButtons = [];
function renderScenes() {
    sceneList.replaceChildren();
    sceneButtons.length = 0;
    const add = (name, values, mine) => {
        const b = document.createElement('button');
        b.className = 'scene' + (mine ? ' mine' : '');
        b.textContent = name;
        b.addEventListener('click', () => applyScene(values));
        if (mine) {
            b.title = 'Your preset';
            const x = document.createElement('span');
            x.className = 'x';
            x.textContent = '×';
            x.title = 'Delete this preset';
            x.addEventListener('click', (e) => {
                e.stopPropagation();
                if (!confirm(`Delete the preset "${name}"?`)) return;
                myScenes = myScenes.filter((s) => s.name !== name);
                saveMyScenes();
                renderScenes();
            });
            b.append(x);
        }
        sceneList.append(b);
        sceneButtons.push([b, values]);
    };
    for (const [name, values] of Object.entries(SCENES)) add(name, values, false);
    for (const s of myScenes) add(s.name, s.cfg, true);
    refreshScenes();
}
function refreshScenes() {
    if (!sceneBar) return;
    sceneBar.hidden = !cfg.scene_bar;
    for (const [b, values] of sceneButtons) b.setAttribute('aria-pressed', String(sameAsNow(values)));
}

// "+" asks for a name right in the bar; Enter saves (same name replaces), Esc or clicking away cancels.
function closeName() { sceneName.hidden = true; sceneName.value = ''; sceneAdd.hidden = false; }
sceneAdd.addEventListener('click', () => {
    sceneAdd.hidden = true;
    sceneName.hidden = false;
    sceneName.placeholder = `My preset ${myScenes.length + 1}`;
    sceneName.focus();
});
sceneName.addEventListener('keydown', (e) => {
    e.stopPropagation(); // H and F are letters here, not shortcuts
    if (e.key === 'Escape') return closeName();
    if (e.key !== 'Enter') return;
    const name = sceneName.value.trim() || sceneName.placeholder;
    myScenes = myScenes.filter((s) => s.name !== name);
    myScenes.push({ name, cfg: snapshot() });
    saveMyScenes();
    closeName();
    renderScenes();
    sceneList.scrollLeft = sceneList.scrollWidth;
});
sceneName.addEventListener('blur', closeName);
// A mouse wheel scrolls the bar sideways.
sceneList.addEventListener('wheel', (e) => {
    if (Math.abs(e.deltaY) > Math.abs(e.deltaX)) { sceneList.scrollLeft += e.deltaY; e.preventDefault(); }
}, { passive: false });
renderScenes();

// Say so when there's no accelerometer (hidden as soon as one reports).
const sensorNote = $('#sensor-note');
sensorNote.hidden = false;
addEventListener('devicemotion', (e) => {
    if (e.accelerationIncludingGravity && e.accelerationIncludingGravity.x != null) sensorNote.hidden = true;
}, { once: false, passive: true });
if (typeof DeviceMotionEvent !== 'undefined' && 'ontouchstart' in window) sensorNote.textContent = 'Tap the screen once to enable the sensor.';

applyAll();

// ---- Buttons ---------------------------------------------------------------------------------

const panel = $('#panel'), btnConfig = $('#btn-config');
function togglePanel(open = panel.hidden) {
    panel.hidden = !open;
    btnConfig.setAttribute('aria-pressed', String(open));
}
btnConfig.addEventListener('click', () => togglePanel());

// Tabs: one section at a time, and the panel reopens on the last one used.
const tabBtns = [...document.querySelectorAll('.tab-btn')];
const tabs = [...document.querySelectorAll('section.tab')];
function showTab(name) {
    if (!tabs.some((s) => s.dataset.tab === name)) name = 'general';
    for (const b of tabBtns) b.setAttribute('aria-selected', String(b.dataset.tab === name));
    for (const s of tabs) s.hidden = s.dataset.tab !== name;
    $('.content').scrollTop = 0;
    try { localStorage.setItem('bolha.tab', name); } catch {}
}
for (const b of tabBtns) b.addEventListener('click', () => showTab(b.dataset.tab));
// The last tab used to be saved under its Portuguese name.
const OLD_TABS = { geral: 'general', forma: 'shape', gotas: 'drops', forcas: 'forces', som: 'sound', visual: 'visual' };
showTab(localStorage.getItem('bolha.tab') || OLD_TABS[localStorage.getItem('bolha.aba')] || 'general');
try { localStorage.removeItem('bolha.aba'); } catch {}

const btnFullscreen = $('#btn-fullscreen');
const fsEl = document.documentElement;
const canFs = document.fullscreenEnabled || document.webkitFullscreenEnabled;
if (!canFs) btnFullscreen.hidden = true;
function toggleFullscreen() {
    if (document.fullscreenElement || document.webkitFullscreenElement) {
        (document.exitFullscreen || document.webkitExitFullscreen).call(document);
    } else {
        (fsEl.requestFullscreen || fsEl.webkitRequestFullscreen).call(fsEl, { navigationUI: 'hide' })?.catch?.(() => {});
    }
}
btnFullscreen.addEventListener('click', toggleFullscreen);
function fsIcon() {
    const on = !!(document.fullscreenElement || document.webkitFullscreenElement);
    btnFullscreen.querySelector('path').setAttribute('d', on
        ? 'M9 4v5H4M15 4v5h5M9 20v-5H4M15 20v-5h5'
        : 'M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5');
    btnFullscreen.title = on ? 'Exit full screen (F)' : 'Full screen (F)';
}
document.addEventListener('fullscreenchange', fsIcon);
document.addEventListener('webkitfullscreenchange', fsIcon);

// Hiding the interface hides Rune's HUD too; a faint eye wakes up when you move or tap.
let wakeTimer = 0;
function setHidden(hidden) {
    document.body.classList.toggle('ui-hidden', hidden);
    bolha_ui(!hidden);
    if (hidden) wake();
}
function wake() {
    document.body.classList.add('awake');
    clearTimeout(wakeTimer);
    wakeTimer = setTimeout(() => document.body.classList.remove('awake'), 2200);
}
$('#btn-hide').addEventListener('click', () => setHidden(true));
$('#btn-show').addEventListener('click', () => setHidden(false));
addEventListener('pointermove', () => { if (document.body.classList.contains('ui-hidden')) wake(); }, { passive: true });
addEventListener('pointerdown', () => { if (document.body.classList.contains('ui-hidden')) wake(); }, { passive: true });

addEventListener('keydown', (e) => {
    if (e.target.matches?.('input, textarea')) return;
    if (e.key === 'h' || e.key === 'H') setHidden(!document.body.classList.contains('ui-hidden'));
    else if ((e.key === 'f' || e.key === 'F') && canFs) toggleFullscreen();
    else if (e.key === 'Escape' && !panel.hidden) togglePanel(false);
});

// ---- Background photo / video (IndexedDB) ----------------------------------------------------

function db() {
    return new Promise((resolve, reject) => {
        const r = indexedDB.open('bolha', 2);
        r.onupgradeneeded = () => {
            const d = r.result;
            const store = d.createObjectStore('media');
            // Version 1 kept the files in 'midia' under Portuguese keys: move them over.
            if (!d.objectStoreNames.contains('midia')) return;
            const KEYS = { fundo: 'background', forma: 'shape' };
            r.transaction.objectStore('midia').openCursor().onsuccess = (e) => {
                const c = e.target.result;
                if (c) { store.put(c.value, KEYS[c.key] || c.key); c.continue(); }
                else d.deleteObjectStore('midia');
            };
        };
        r.onsuccess = () => resolve(r.result);
        r.onerror = () => reject(r.error);
    });
}
async function dbDo(mode, fn) {
    const d = await db();
    return new Promise((resolve, reject) => {
        const tx = d.transaction('media', mode);
        const req = fn(tx.objectStore('media'));
        tx.oncomplete = () => resolve(req && req.result);
        tx.onerror = () => reject(tx.error);
    });
}
const dbGet = (k) => dbDo('readonly', (s) => s.get(k));
const dbPut = (k, v) => dbDo('readwrite', (s) => s.put(v, k));
const dbDel = (k) => dbDo('readwrite', (s) => s.delete(k));

const [CW, CH] = Array.from(bolha_cam_size());
const bgCanvas = document.createElement('canvas');
const bgCtx = bgCanvas.getContext('2d', { willReadFrequently: true });
const reflCanvas = document.createElement('canvas');
reflCanvas.width = CW; reflCanvas.height = CH;
const reflCtx = reflCanvas.getContext('2d', { willReadFrequently: true });

let media = null;        // <img> or <video>
let mediaUrl = null;
let isVideo = false;

function mediaSize() {
    return isVideo ? [media.videoWidth, media.videoHeight] : [media.naturalWidth, media.naturalHeight];
}
function drawCover(ctx, w, h) {
    const [mw, mh] = mediaSize();
    if (!mw || !mh) return false;
    const s = Math.max(w / mw, h / mh);
    const sw = w / s, sh = h / s;
    ctx.drawImage(media, (mw - sw) / 2, (mh - sh) / 2, sw, sh, 0, 0, w, h);
    return true;
}
function pushBg() {
    if (!media) return;
    // Cropped to the screen's shape, at a size that's sharp for stills and cheap for video.
    const a = innerWidth / Math.max(1, innerHeight);
    const long = isVideo ? 720 : Math.min(2048, Math.round(Math.max(innerWidth, innerHeight) * Math.min(devicePixelRatio || 1, 2)));
    const w = Math.max(1, Math.round(a >= 1 ? long : long * a));
    const h = Math.max(1, Math.round(a >= 1 ? long / a : long));
    if (bgCanvas.width !== w || bgCanvas.height !== h) { bgCanvas.width = w; bgCanvas.height = h; }
    if (!drawCover(bgCtx, w, h)) return;
    const d = bgCtx.getImageData(0, 0, w, h).data;
    bolha_bg(new Uint8Array(d.buffer, d.byteOffset, d.byteLength), w, h);
    pushReflection();
}
// Without a live camera, the chrome reflects the background instead.
function pushReflection() {
    if (!media || window.bolhaCameraMode?.() === 'camera') return;
    if (!drawCover(reflCtx, CW, CH)) return;
    const d = reflCtx.getImageData(0, 0, CW, CH).data;
    bolha_frame(new Uint8Array(d.buffer, d.byteOffset, d.byteLength));
}

let lastVideoPush = 0;
function videoLoop(now) {
    if (!media || !isVideo) return;
    if (now - lastVideoPush > 1000 / 30 && media.readyState >= 2) {
        lastVideoPush = now;
        pushBg();
    }
    requestAnimationFrame(videoLoop);
}

async function showMedia(blob) {
    if (audio.current() === 'video') audio.stop();
    clearMedia(false);
    mediaUrl = URL.createObjectURL(blob);
    isVideo = blob.type.startsWith('video/');
    if (isVideo) {
        const v = document.createElement('video');
        Object.assign(v, { muted: true, loop: true, playsInline: true, autoplay: true, src: mediaUrl });
        v.setAttribute('playsinline', '');
        media = v;
        await new Promise((res, rej) => { v.onloadeddata = res; v.onerror = () => rej(v.error); });
        await v.play().catch(() => {});
        requestAnimationFrame(videoLoop);
    } else {
        const img = new Image();
        img.src = mediaUrl;
        await img.decode();
        media = img;
    }
    pushBg();
    $('#btn-remove-bg').hidden = false;
    $('#bg-note').textContent = isVideo ? 'Video stored only in this browser.' : 'Photo stored only in this browser.';
}
function clearMedia(forget = true) {
    if (audio.current() === 'video') audio.stop();
    if (media && isVideo) media.pause();
    media = null;
    if (mediaUrl) URL.revokeObjectURL(mediaUrl);
    mediaUrl = null;
    bolha_bg_clear();
    if (window.bolhaCameraMode?.() !== 'camera') bolha_frame_clear();
    if (forget) {
        dbDel('background').catch(() => {});
        $('#btn-remove-bg').hidden = true;
        $('#bg-note').textContent = 'A photo or video of yours, stored only in this browser.';
    }
}

// Set by the start screen when the video's sound should start once the picked file is up.
let afterBgPicked = null;
$('#btn-bg-file').addEventListener('click', () => { afterBgPicked = null; $('#bg-file').click(); });
$('#bg-file').addEventListener('change', async (e) => {
    const file = e.target.files && e.target.files[0];
    e.target.value = '';
    if (!file) return;
    try {
        await showMedia(file);
        afterBgPicked?.();
        // Ask the browser not to evict it under storage pressure, then keep it.
        navigator.storage?.persist?.().catch(() => {});
        await dbPut('background', file);
    } catch (err) {
        console.warn('Bolha: could not use that file.', err);
        $('#bg-note').textContent = 'Could not open that file (or it is too large to store).';
    }
});
$('#btn-remove-bg').addEventListener('click', () => clearMedia(true));

let resizeTimer = 0;
addEventListener('resize', () => {
    clearTimeout(resizeTimer);
    resizeTimer = setTimeout(() => { if (media && !isVideo) pushBg(); }, 150);
});

// Bring back the saved background, if any.
dbGet('background').then((blob) => { if (blob) return showMedia(blob); }).catch((err) => console.warn('Bolha: saved background unavailable.', err));

// ---- Sound -----------------------------------------------------------------------------------

const sourceBtns = [...document.querySelectorAll('#sound-source .option')];
const soundNote = $('#sound-note');
const SOURCE_NOTE = {
    off: 'Choose where the sound comes from.',
    mic: 'Listening to the microphone.',
    system: 'Listening to the shared sound. To stop, choose Off.',
    video: 'Listening to the background video (with sound).',
};
if (!audio.canSystem) sourceBtns.find((b) => b.dataset.value === 'system').hidden = true;
if (!audio.canMic) sourceBtns.find((b) => b.dataset.value === 'mic').hidden = true;

function showSource(kind, note) {
    for (const b of sourceBtns) {
        b.setAttribute('role', 'radio');
        b.setAttribute('aria-checked', String(b.dataset.value === kind));
    }
    soundNote.textContent = note || SOURCE_NOTE[kind];
}
async function chooseSource(kind) {
    if (kind === 'off') {
        audio.stop();
        cfg.audio_source = 'off';
        save();
        return showSource('off');
    }
    soundNote.textContent = kind === 'system' ? 'Pick a tab or the screen and tick "Share audio"…' : 'Asking for access…';
    try {
        await audio.start(kind, () => media);
        cfg.audio_source = kind;
        save();
    } catch (err) {
        const denied = err && (err.name === 'NotAllowedError' || err.name === 'SecurityError');
        cfg.audio_source = 'off';
        save();
        showSource('off', denied ? 'Access denied by the browser.' : (err && err.message) || 'Could not use that source.');
    }
}
for (const b of sourceBtns) b.addEventListener('click', () => chooseSource(b.dataset.value));
audio.on('state', (kind) => {
    showSource(kind, kind === 'off' && cfg.audio_source !== 'off' ? 'The sound stopped.' : undefined);
    if (kind === 'off' && cfg.audio_source !== 'off') { cfg.audio_source = 'off'; save(); }
});

const levelBar = $('#sound-level'), beatDot = $('#beat-dot');
let beatTimer = 0;
audio.on('frame', (level) => {
    if (!panel.hidden) levelBar.style.width = `${Math.round(level * 100)}%`;
});
audio.on('beat', () => {
    if (panel.hidden) return;
    beatDot.classList.add('on');
    clearTimeout(beatTimer);
    beatTimer = setTimeout(() => beatDot.classList.remove('on'), 90);
});
audio.on('state', (kind) => { if (kind === 'off') levelBar.style.width = '0%'; });

// How to follow the beat: on the tempo grid, or on every hit.
const modeBtns = [...document.querySelectorAll('#beat-mode .option')];
const tempoNote = $('#sound-tempo');
function showBeatMode() {
    for (const b of modeBtns) {
        b.setAttribute('role', 'radio');
        b.setAttribute('aria-checked', String(b.dataset.value === cfg.audio_beat_mode));
    }
}
let lastTempo = '';
function tempoText(bpm = 0, locked = false) {
    let t;
    if (audio.current() === 'off') t = cfg.audio_beat_mode === 'grid'
        ? 'Follows the song\'s tempo: ignores off-beat sounds and fills in missing beats.'
        : 'Pulses on every strong bass hit, even off the tempo.';
    else if (locked && bpm) t = `${Math.round(bpm)} BPM${cfg.audio_beat_mode === 'grid' ? ', following the tempo' : ''}`;
    else t = cfg.audio_beat_mode === 'grid' ? 'Finding the tempo… (following every hit meanwhile)' : 'Listening…';
    if (t !== lastTempo) { tempoNote.textContent = t; lastTempo = t; }
}
for (const b of modeBtns) b.addEventListener('click', () => { cfg.audio_beat_mode = b.dataset.value; showBeatMode(); send(); save(); tempoText(); });
showBeatMode();
tempoText();
audio.on('tempo', tempoText);
audio.on('state', () => tempoText());

// ---- Shape -----------------------------------------------------------------------------------

const kindBtns = [...document.querySelectorAll('#shape-kind .option')];
const shapeNote = $('#shape-note');
const shapeText = $('#shape-text'), shapeFont = $('#shape-font'), shapeBold = $('#shape-bold');
for (const name of Object.keys(shapes.FONTS)) {
    const o = document.createElement('option');
    o.value = o.textContent = name;
    shapeFont.append(o);
}
const builtinBtns = Object.keys(shapes.BUILTINS).map((name) => {
    const b = document.createElement('button');
    b.className = 'pill';
    b.textContent = name;
    b.addEventListener('click', () => { cfg.shape_name = name; shapeChanged(); });
    $('#shape-builtin').append(b);
    return b;
});

function note(text) {
    shapeNote.hidden = !text;
    shapeNote.textContent = text || '';
}
function showShapeUi() {
    for (const b of kindBtns) {
        b.setAttribute('role', 'radio');
        b.setAttribute('aria-checked', String(b.dataset.value === cfg.shape_kind));
    }
    $('#shape-builtin').hidden = cfg.shape_kind !== 'builtin';
    $('#shape-text-box').hidden = cfg.shape_kind !== 'text';
    $('#shape-image').hidden = cfg.shape_kind !== 'image';
    for (const b of builtinBtns) b.setAttribute('aria-pressed', String(b.textContent === cfg.shape_name));
    if (document.activeElement !== shapeText) shapeText.value = cfg.shape_text;
    shapeFont.value = cfg.shape_font;
    shapeBold.checked = !!cfg.shape_bold;
}

// Builds the field for the current choice and hands it to the app. Slow steps (fonts, images)
// can overlap, so only the latest request gets to land.
let shapeTicket = 0;
async function buildShape() {
    const ticket = ++shapeTicket;
    cfg.shape_on = cfg.shape_kind !== 'circle';
    showShapeUi();
    refreshSubs();
    send();
    try {
        let f = null;
        if (cfg.shape_kind === 'builtin') {
            f = shapes.fromBuiltin(cfg.shape_name);
        } else if (cfg.shape_kind === 'text') {
            if (!cfg.shape_text.trim()) { note('Type some text.'); bolha_shape_clear(); return; }
            f = await shapes.fromText(cfg.shape_text.trim(), cfg.shape_font, cfg.shape_bold);
        } else if (cfg.shape_kind === 'image') {
            const blob = await dbGet('shape').catch(() => null);
            if (!blob) { note('Choose an image. A PNG with transparency or an SVG gives the best outline.'); bolha_shape_clear(); return; }
            f = await shapes.fromImage(blob);
        }
        if (ticket !== shapeTicket) return;
        if (f) bolha_shape(f.sdf, f.w, f.h, f.depth); else bolha_shape_clear();
        note('');
    } catch (err) {
        if (ticket !== shapeTicket) return;
        note((err && err.message) || 'Could not use that shape.');
    }
}
let shapeTimer = 0;
function shapeChanged(delay = 0) {
    save();
    clearTimeout(shapeTimer);
    showShapeUi();
    shapeTimer = setTimeout(buildShape, delay);
}

for (const b of kindBtns) b.addEventListener('click', () => { cfg.shape_kind = b.dataset.value; shapeChanged(); });
shapeText.addEventListener('input', () => { cfg.shape_text = shapeText.value; shapeChanged(350); });
shapeFont.addEventListener('change', () => { cfg.shape_font = shapeFont.value; shapeChanged(); });
shapeBold.addEventListener('change', () => { cfg.shape_bold = shapeBold.checked; shapeChanged(); });
$('#btn-shape-file').addEventListener('click', () => $('#shape-file').click());
$('#shape-file').addEventListener('change', async (e) => {
    const file = e.target.files && e.target.files[0];
    e.target.value = '';
    if (!file) return;
    try {
        await dbPut('shape', file);
        navigator.storage?.persist?.().catch(() => {});
    } catch {
        note('Could not store that image.');
        return;
    }
    cfg.shape_kind = 'image';
    shapeChanged();
});

buildShape();

// ---- Start screen ----------------------------------------------------------------------------

// Asks what the bubble should see and hear as soon as the page opens, so the camera and sound
// aren't hidden away in the settings. "Start" is the click browsers need before they'll open a
// camera, microphone, screen share or file picker.
const welcome = $('#welcome');
const pictureBtns = [...document.querySelectorAll('#welcome-picture .option')];
const soundBtns = [...document.querySelectorAll('#welcome-sound .option')];
const welcomeNote = $('#welcome-note');
let pick = { picture: 'camera', sound: 'off' };
try { Object.assign(pick, JSON.parse(localStorage.getItem('bolha.welcome.pick') || '{}')); } catch {}

const soundBtn = (v) => soundBtns.find((b) => b.dataset.value === v);
if (!audio.canSystem) soundBtn('system').hidden = true;
if (!audio.canMic) soundBtn('mic').hidden = true;
if (!navigator.mediaDevices?.getUserMedia) pictureBtns.find((b) => b.dataset.value === 'camera').hidden = true;

const WELCOME_NOTE = 'Nothing leaves this browser. You can change all of this later in settings.';
function showPick() {
    // The video's sound only makes sense with a video picture.
    soundBtn('video').hidden = pick.picture !== 'media';
    if (soundBtn(pick.sound)?.hidden) pick.sound = 'off';
    for (const b of pictureBtns) { b.setAttribute('role', 'radio'); b.setAttribute('aria-checked', String(b.dataset.value === pick.picture)); }
    for (const b of soundBtns) { b.setAttribute('role', 'radio'); b.setAttribute('aria-checked', String(b.dataset.value === pick.sound)); }
    const n = soundBtns.filter((b) => !b.hidden).length;
    $('#welcome-sound').style.gridTemplateColumns = `repeat(${n === 4 ? 2 : n}, 1fr)`;
    let note = WELCOME_NOTE;
    if (pick.sound === 'system') note = 'Next, pick a tab or the screen and tick "Share audio".';
    else if (pick.picture === 'media' && !media) note = 'Next, pick a photo or video. It stays in this browser.';
    welcomeNote.textContent = note;
}
for (const b of pictureBtns) b.addEventListener('click', () => { pick.picture = b.dataset.value; showPick(); });
for (const b of soundBtns) b.addEventListener('click', () => { pick.sound = b.dataset.value; showPick(); });

function openWelcome() {
    togglePanel(false);
    $('#welcome-again').checked = false;
    showPick();
    welcome.hidden = false;
    $('#welcome-start').focus();
}
function closeWelcome() {
    welcome.hidden = true;
}
function startWelcome() {
    try { localStorage.setItem('bolha.welcome.pick', JSON.stringify(pick)); } catch {}
    if ($('#welcome-again').checked) { try { localStorage.setItem('bolha.welcome', 'off'); } catch {} }
    closeWelcome();
    // Order matters: the screen-share picker wants the click's "fresh" permission, so it goes first.
    if (pick.sound === 'mic' || pick.sound === 'system') chooseSource(pick.sound);
    else if (pick.sound === 'off' && audio.current() !== 'off') chooseSource('off');
    // Picture.
    const useCamera = pick.picture === 'camera';
    if (cfg.camera !== useCamera) { cfg.camera = useCamera; controls.camera.set(useCamera); save(); }
    if (useCamera) window.bolhaStartCamera?.();
    else if (window.bolhaCameraMode?.() === 'camera') window.bolhaStopCamera?.();
    if (pick.picture === 'media') {
        if (media) {
            pushReflection();
            if (pick.sound === 'video') chooseSource('video');
        } else {
            afterBgPicked = pick.sound === 'video' ? () => { afterBgPicked = null; chooseSource('video'); } : null;
            $('#bg-file').click();
        }
    }
}
$('#welcome-start').addEventListener('click', startWelcome);
$('#welcome-skip').addEventListener('click', closeWelcome);
$('#btn-welcome').addEventListener('click', openWelcome);
addEventListener('keydown', (e) => {
    if (welcome.hidden) return;
    if (e.key === 'Escape') { e.stopImmediatePropagation(); closeWelcome(); }
}, true);

showSource('off');
let asking = true;
try { asking = localStorage.getItem('bolha.welcome') !== 'off'; } catch {}
if (asking) {
    if (cfg.audio_source !== 'off') { cfg.audio_source = 'off'; save(); }
    openWelcome();
} else if (cfg.audio_source === 'mic') {
    // Only the microphone comes back by itself after a reload; sharing the computer's sound or
    // unmuting the video needs a fresh click.
    chooseSource('mic');
} else if (cfg.audio_source !== 'off') {
    cfg.audio_source = 'off';
    save();
}
