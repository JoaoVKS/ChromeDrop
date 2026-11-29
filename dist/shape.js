// Turns a shape (a built-in drawing, a line of text, or a picture's outline) into a signed
// distance field the app melts the main bubble into: negative inside, in fractions of the
// field's longer side, plus how deep its deepest point is.

const LONG = 400;   // field texels along the longer side
const PAD = 0.1;    // empty margin around the shape, per side (fraction of the longer side)
const MAX_ASPECT = 4;

// ---- Built-in shapes, drawn in a 100 × 100 box ----------------------------------------------

function circle(ctx, x, y, r) { ctx.beginPath(); ctx.arc(x, y, r, 0, Math.PI * 2); ctx.fill(); }
function poly(ctx, pts) { ctx.beginPath(); pts.forEach(([x, y], i) => (i ? ctx.lineTo(x, y) : ctx.moveTo(x, y))); ctx.closePath(); ctx.fill(); }
function cut(ctx, fn) { ctx.save(); ctx.globalCompositeOperation = 'destination-out'; fn(); ctx.restore(); }

export const BUILTINS = {
    'Coração': (c) => c.fill(new Path2D('M50 90 C22 68 4 50 4 31 C4 15 16 5 30 5 C40 5 46 11 50 18 C54 11 60 5 70 5 C84 5 96 15 96 31 C96 50 78 68 50 90 Z')),
    'Estrela': (c) => poly(c, Array.from({ length: 10 }, (_, i) => {
        const a = -Math.PI / 2 + i * Math.PI / 5, r = i % 2 ? 21 : 50;
        return [50 + Math.cos(a) * r, 54 + Math.sin(a) * r];
    })),
    'Gota': (c) => c.fill(new Path2D('M50 3 C50 3 84 44 84 64 C84 84 68 96 50 96 C32 96 16 84 16 64 C16 44 50 3 50 3 Z')),
    'Lua': (c) => { circle(c, 46, 50, 45); cut(c, () => circle(c, 66, 38, 38)); },
    'Raio': (c) => poly(c, [[60, 2], [16, 56], [44, 56], [34, 98], [84, 38], [55, 38], [66, 2]]),
    'Flor': (c) => { for (let i = 0; i < 6; i++) { const a = i * Math.PI / 3; circle(c, 50 + Math.cos(a) * 27, 50 + Math.sin(a) * 27, 20); } circle(c, 50, 50, 22); },
    'Gato': (c) => { circle(c, 50, 58, 37); poly(c, [[17, 46], [22, 6], [47, 26]]); poly(c, [[83, 46], [78, 6], [53, 26]]); },
    'Sorriso': (c) => {
        circle(c, 50, 50, 47);
        cut(c, () => {
            circle(c, 34, 38, 7.5); circle(c, 66, 38, 7.5);
            c.lineWidth = 8.5; c.lineCap = 'round'; c.beginPath(); c.arc(50, 50, 26, 0.18 * Math.PI, 0.82 * Math.PI); c.stroke();
        });
    },
    'Nota': (c) => {
        c.save(); c.translate(36, 78); c.rotate(-0.4); c.beginPath(); c.ellipse(0, 0, 18, 13, 0, 0, Math.PI * 2); c.fill(); c.restore();
        c.fillRect(46, 10, 8, 68);
        c.fill(new Path2D('M46 6 C60 14 82 20 80 46 C76 34 66 30 54 30 L54 10 Z'));
    },
    'Losango': (c) => poly(c, [[50, 2], [92, 50], [50, 98], [8, 50]]),
    'Mais': (c) => { c.fill(new Path2D('M38 8 h24 v30 h30 v24 h-30 v30 h-24 v-30 h-30 v-24 h30 Z')); },
    'Anel': (c) => { circle(c, 50, 50, 46); cut(c, () => circle(c, 50, 50, 24)); },
};

export const FONTS = {
    'Sem serifa': 'system-ui, "Segoe UI", Roboto, sans-serif',
    'Serifa': 'Georgia, "Times New Roman", serif',
    'Pesada': 'Impact, "Arial Black", sans-serif',
    'Máquina': '"Courier New", monospace',
    'Manuscrita': '"Brush Script MT", "Segoe Script", cursive',
    'Divertida': '"Comic Sans MS", "Chalkboard SE", cursive',
};

// ---- Canvas → mask → field -----------------------------------------------------------------

function sheet(aspect) {
    const a = Math.min(MAX_ASPECT, Math.max(1 / MAX_ASPECT, aspect || 1));
    const w = Math.round(a >= 1 ? LONG : LONG * a);
    const h = Math.round(a >= 1 ? LONG / a : LONG);
    const cv = new OffscreenCanvas(w, h);
    const ctx = cv.getContext('2d', { willReadFrequently: true });
    const pad = PAD * LONG;
    return { ctx, w, h, box: { x: pad, y: pad, w: w - 2 * pad, h: h - 2 * pad } };
}

function maskFromAlpha(data, n) {
    const inside = new Uint8Array(n);
    for (let i = 0; i < n; i++) inside[i] = data[i * 4 + 3] >= 128 ? 1 : 0;
    return inside;
}

// Pictures without transparency: split by brightness (Otsu), and whichever side the border
// belongs to is the background.
function maskFromLuma(data, w, h, rect) {
    const n = w * h, lum = new Uint8Array(n), hist = new Float64Array(256);
    for (let i = 0; i < n; i++) {
        const a = data[i * 4 + 3] / 255;
        // Transparent padding counts as background-ish (white-ish or dark-ish doesn't matter: it's on the border).
        lum[i] = a < 0.5 ? 255 : (data[i * 4] * 77 + data[i * 4 + 1] * 150 + data[i * 4 + 2] * 29) >> 8;
        hist[lum[i]]++;
    }
    let sum = 0; for (let t = 0; t < 256; t++) sum += t * hist[t];
    let wB = 0, sumB = 0, best = 0, thr = 128;
    for (let t = 0; t < 256; t++) {
        wB += hist[t]; if (!wB) continue;
        const wF = n - wB; if (!wF) break;
        sumB += t * hist[t];
        const mB = sumB / wB, mF = (sum - sumB) / wF, between = wB * wF * (mB - mF) ** 2;
        if (between > best) { best = between; thr = t; }
    }
    // The picture's own border (where it was drawn, not the margin) decides which side is background.
    let border = 0, cnt = 0;
    const [rx, ry, rw, rh] = rect;
    const x0 = Math.ceil(rx) + 1, y0 = Math.ceil(ry) + 1;
    const x1 = Math.max(x0, Math.floor(rx + rw) - 2), y1 = Math.max(y0, Math.floor(ry + rh) - 2);
    for (let x = x0; x <= x1; x++) { border += lum[y0 * w + x] + lum[y1 * w + x]; cnt += 2; }
    for (let y = y0; y <= y1; y++) { border += lum[y * w + x0] + lum[y * w + x1]; cnt += 2; }
    const bgDark = border / Math.max(1, cnt) <= thr;
    const inside = new Uint8Array(n);
    for (let i = 0; i < n; i++) inside[i] = data[i * 4 + 3] < 128 ? 0 : ((lum[i] > thr) === bgDark ? 1 : 0);
    return inside;
}

// Felzenszwalb & Huttenlocher's exact squared distance transform, one line at a time.
function edt1d(f, d, v, z, n) {
    let k = 0;
    v[0] = 0; z[0] = -Infinity; z[1] = Infinity;
    for (let q = 1; q < n; q++) {
        let s = ((f[q] + q * q) - (f[v[k]] + v[k] * v[k])) / (2 * q - 2 * v[k]);
        while (s <= z[k]) { k--; s = ((f[q] + q * q) - (f[v[k]] + v[k] * v[k])) / (2 * q - 2 * v[k]); }
        k++; v[k] = q; z[k] = s; z[k + 1] = Infinity;
    }
    k = 0;
    for (let q = 0; q < n; q++) {
        while (z[k + 1] < q) k++;
        d[q] = (q - v[k]) * (q - v[k]) + f[v[k]];
    }
}
function edt(g, w, h) {
    const m = Math.max(w, h);
    const f = new Float64Array(m), d = new Float64Array(m), v = new Int32Array(m), z = new Float64Array(m + 1);
    for (let x = 0; x < w; x++) {
        for (let y = 0; y < h; y++) f[y] = g[y * w + x];
        edt1d(f, d, v, z, h);
        for (let y = 0; y < h; y++) g[y * w + x] = d[y];
    }
    for (let y = 0; y < h; y++) {
        for (let x = 0; x < w; x++) f[x] = g[y * w + x];
        edt1d(f, d, v, z, w);
        for (let x = 0; x < w; x++) g[y * w + x] = d[x];
    }
}

// "Inflates" the shape like a balloon: solves ∇²h = −1 inside, h = 0 outside (coarse to fine,
// over-relaxed Gauss–Seidel). For a disc this is exactly a sphere's profile; for any other shape
// it is a smooth pillow with no crease along its middle, which plain distance would leave.
function inflate(inside, w, h) {
    let prev = null, pw = 0, ph = 0, ps = 0;
    for (const [s, iters] of [[8, 220], [4, 120], [2, 70]]) {
        const mw = Math.ceil(w / s), mh = Math.ceil(h / s);
        const m = new Uint8Array(mw * mh), g = new Float32Array(mw * mh);
        for (let y = 0; y < mh; y++) {
            for (let x = 0; x < mw; x++) {
                let c = 0, t = 0;
                for (let yy = y * s; yy < Math.min(h, y * s + s); yy++)
                    for (let xx = x * s; xx < Math.min(w, x * s + s); xx++) { c += inside[yy * w + xx]; t++; }
                const i = y * mw + x;
                m[i] = c * 2 >= t ? 1 : 0;
                // Start from the coarser answer.
                if (prev && m[i]) g[i] = prev[Math.min(ph - 1, Math.floor(y * s / ps)) * pw + Math.min(pw - 1, Math.floor(x * s / ps))];
            }
        }
        const src = s * s, om = 1.85;
        for (let it = 0; it < iters; it++) {
            for (let y = 1; y < mh - 1; y++) {
                for (let x = 1; x < mw - 1; x++) {
                    const i = y * mw + x;
                    if (!m[i]) continue;
                    const v = (g[i - 1] + g[i + 1] + g[i - mw] + g[i + mw] + src) * 0.25;
                    g[i] += om * (v - g[i]);
                }
            }
        }
        prev = g; pw = mw; ph = mh; ps = s;
    }
    // Bilinear up to full size, normalised so the top is 1, as a dome height (sqrt).
    let max = 0;
    for (const v of prev) if (v > max) max = v;
    const out = new Float32Array(w * h);
    for (let y = 0; y < h; y++) {
        const fy = Math.min(ph - 1.001, Math.max(0, (y + 0.5) / ps - 0.5)), y0 = Math.floor(fy), ty = fy - y0;
        for (let x = 0; x < w; x++) {
            const fx = Math.min(pw - 1.001, Math.max(0, (x + 0.5) / ps - 0.5)), x0 = Math.floor(fx), tx = fx - x0;
            const a = prev[y0 * pw + x0], b = prev[y0 * pw + x0 + 1], c = prev[(y0 + 1) * pw + x0], d = prev[(y0 + 1) * pw + x0 + 1];
            const v = (a * (1 - tx) + b * tx) * (1 - ty) + (c * (1 - tx) + d * tx) * ty;
            out[y * w + x] = Math.sqrt(Math.max(0, v) / Math.max(max, 1e-9));
        }
    }
    return out;
}

// Separable box blur, `passes` times (≈ Gaussian), clamped at the edges.
function blur(a, w, h, r, passes) {
    const tmp = new Float32Array(a.length);
    for (let p = 0; p < passes; p++) {
        for (let y = 0; y < h; y++) {
            for (let x = 0; x < w; x++) {
                let s = 0;
                for (let k = -r; k <= r; k++) s += a[y * w + Math.min(w - 1, Math.max(0, x + k))];
                tmp[y * w + x] = s / (2 * r + 1);
            }
        }
        for (let y = 0; y < h; y++) {
            for (let x = 0; x < w; x++) {
                let s = 0;
                for (let k = -r; k <= r; k++) s += tmp[Math.min(h - 1, Math.max(0, y + k)) * w + x];
                a[y * w + x] = s / (2 * r + 1);
            }
        }
    }
}

function field(inside, w, h) {
    const n = w * h, INF = 1e20;
    let any = false;
    for (let i = 0; i < n; i++) if (inside[i]) { any = true; break; }
    if (!any) throw new Error('Não encontrei nenhuma forma nessa imagem.');
    const toIn = new Float64Array(n), toOut = new Float64Array(n);
    for (let i = 0; i < n; i++) { toIn[i] = inside[i] ? 0 : INF; toOut[i] = inside[i] ? INF : 0; }
    edt(toIn, w, h);
    edt(toOut, w, h);
    let depth = 0;
    for (let i = 0; i < n; i++) if (inside[i]) depth = Math.max(depth, Math.sqrt(toOut[i]) - 0.5);
    // Inside, a pseudo-distance whose dome (as the shader builds it: q = r(1 − √(1 − h²)))
    // is the inflated pillow; right at the rim, the true distance, so the outline stays exact.
    const hn = inflate(inside, w, h);
    const sdf = new Float32Array(n);
    for (let i = 0; i < n; i++) {
        if (inside[i]) {
            const d = Math.max(0, Math.sqrt(toOut[i]) - 0.5);
            const q = depth * (1 - Math.sqrt(Math.max(0, 1 - hn[i] * hn[i])));
            const t = Math.min(1, d / 6);
            const k = t * t * (3 - 2 * t);
            sdf[i] = -(d + (q - d) * k);
        } else {
            sdf[i] = Math.sqrt(toIn[i]) - 0.5;
        }
    }
    // Smooth away the pixel staircase (it shows as streaks in the reflections).
    blur(sdf, w, h, 2, 2);
    const long = Math.max(w, h);
    for (let i = 0; i < n; i++) sdf[i] /= long;
    return { sdf, w, h, depth: depth / long };
}

function finish(ctx, w, h, luma = false, rect = null) {
    const data = ctx.getImageData(0, 0, w, h).data;
    return field(luma ? maskFromLuma(data, w, h, rect || [0, 0, w, h]) : maskFromAlpha(data, w * h), w, h);
}

// ---- Public makers ---------------------------------------------------------------------------

export function fromBuiltin(name) {
    const draw = BUILTINS[name];
    if (!draw) throw new Error('Forma desconhecida.');
    const { ctx, w, h, box } = sheet(1);
    ctx.fillStyle = ctx.strokeStyle = '#fff';
    ctx.translate(box.x, box.y);
    ctx.scale(box.w / 100, box.h / 100);
    draw(ctx);
    return finish(ctx, w, h);
}

export async function fromText(text, fontName, bold) {
    const family = FONTS[fontName] || FONTS['Sem serifa'];
    const font = `${bold ? '700' : '400'} 200px ${family}`;
    if (document.fonts && document.fonts.load) { try { await document.fonts.load(font, text); } catch {} }
    const probe = new OffscreenCanvas(8, 8).getContext('2d');
    probe.font = font;
    const m = probe.measureText(text);
    const left = m.actualBoundingBoxLeft || 0, right = m.actualBoundingBoxRight || m.width;
    const asc = m.actualBoundingBoxAscent || 150, desc = m.actualBoundingBoxDescent || 40;
    const tw = Math.max(1, left + right), th = Math.max(1, asc + desc);
    const { ctx, w, h, box } = sheet(tw / th);
    const s = Math.min(box.w / tw, box.h / th);
    ctx.fillStyle = '#fff';
    ctx.font = font;
    ctx.translate(box.x + (box.w - tw * s) / 2 + left * s, box.y + (box.h - th * s) / 2 + asc * s);
    ctx.scale(s, s);
    ctx.fillText(text, 0, 0);
    return finish(ctx, w, h);
}

export async function fromImage(blob) {
    const url = URL.createObjectURL(blob);
    try {
        const img = new Image();
        img.src = url;
        await img.decode();
        // SVGs without a size report 0 (or a default); give them a square to fill.
        let iw = img.naturalWidth, ih = img.naturalHeight;
        if (!iw || !ih) { iw = ih = 512; }
        const { ctx, w, h, box } = sheet(iw / ih);
        const s = Math.min(box.w / iw, box.h / ih);
        const dx = box.x + (box.w - iw * s) / 2, dy = box.y + (box.h - ih * s) / 2, dw = iw * s, dh = ih * s;
        ctx.drawImage(img, dx, dy, dw, dh);
        // Does the picture itself use transparency (not the margin around it)? If not, split it
        // by brightness instead.
        const data = ctx.getImageData(Math.ceil(dx) + 1, Math.ceil(dy) + 1, Math.max(1, Math.floor(dw) - 3), Math.max(1, Math.floor(dh) - 3)).data;
        let clear = 0;
        for (let i = 3; i < data.length; i += 4) if (data[i] < 250) clear++;
        const usesAlpha = clear > data.length / 4 * 0.02;
        return finish(ctx, w, h, !usesAlpha, [dx, dy, dw, dh]);
    } finally {
        URL.revokeObjectURL(url);
    }
}
