// Beat tracking on the audio thread, sample-accurate and independent of the screen's frame rate.
//
// 1. Kick band: high-pass 30 Hz, then two low-passes at 150 Hz (4th order). Bass lines live here
//    too, which is why steps 3–4 exist.
// 2. Every hop (256 samples, ~5 ms): the band's energy in dB, and how much it just rose over the
//    hops before it. A kick rises 20–30 dB in a couple of hops; a held bass note barely moves.
// 3. Onsets: local peaks of that rise above an adaptive bar (the usual level of the rise, and a
//    share of how hard recent hits were, so ghost notes and bass wobbles stay under it).
// 4. Tempo: autocorrelation of the rise over the last 6 s finds the beat period (75–180 BPM, with
//    a gentle pull toward ~120). Once it is clear, beats are emitted on that grid ("No tempo"):
//    onsets only nudge its phase, off-grid sounds are ignored, and a missing kick is filled in.
//    "Em cada pancada" mode skips the grid and fires on every onset.

const HOP = 256;

function lowpass(fc, sr) {
    const w = 2 * Math.PI * fc / sr, c = Math.cos(w), al = Math.sin(w) / (2 * Math.SQRT1_2);
    const a0 = 1 + al;
    return { b0: (1 - c) / 2 / a0, b1: (1 - c) / a0, b2: (1 - c) / 2 / a0, a1: -2 * c / a0, a2: (1 - al) / a0, x1: 0, x2: 0, y1: 0, y2: 0 };
}
function highpass(fc, sr) {
    const w = 2 * Math.PI * fc / sr, c = Math.cos(w), al = Math.sin(w) / (2 * Math.SQRT1_2);
    const a0 = 1 + al;
    return { b0: (1 + c) / 2 / a0, b1: -(1 + c) / a0, b2: (1 + c) / 2 / a0, a1: -2 * c / a0, a2: (1 - al) / a0, x1: 0, x2: 0, y1: 0, y2: 0 };
}
function biquad(f, x) {
    const y = f.b0 * x + f.b1 * f.x1 + f.b2 * f.x2 - f.a1 * f.y1 - f.a2 * f.y2;
    f.x2 = f.x1; f.x1 = x; f.y2 = f.y1; f.y1 = y;
    return y;
}

class Beat extends AudioWorkletProcessor {
    constructor() {
        super();
        this.mode = 'grid';
        this.sens = 0.5;
        this.port.onmessage = (e) => {
            if (e.data.mode) this.mode = e.data.mode;
            if (typeof e.data.sens === 'number') this.sens = e.data.sens;
            if (e.data.reset) this.reset();
        };
        this.lp1 = lowpass(150, sampleRate);
        this.lp2 = lowpass(150, sampleRate);
        // Hats, claps and snares (only for finding the tempo: they mark the grid even when the
        // kick is syncopated).
        this.hp = highpass(2000, sampleRate);
        this.hpA = Math.exp(-2 * Math.PI * 30 / sampleRate);
        this.hpX = 0; this.hpY = 0;
        this.fps = sampleRate / HOP;
        this.reset();
    }

    reset() {
        this.acc = 0; this.cnt = 0; this.hops = 0; this.accHi = 0;
        this.db = new Float32Array(6).fill(-100);
        this.dbHi = new Float32Array(6).fill(-100);
        this.rise = new Float32Array(5);          // last 5 rises, for peak picking
        this.riseHist = new Float32Array(Math.round(this.fps * 1.5)); this.riseIdx = 0;
        this.peakAvg = 12;                         // typical hit size (dB of rise)
        this.lastOnset = -1;
        this.quiet = 0;
        // Tempo: rise at half the hop rate, 8 s long (room to compare a whole bar).
        this.tfps = this.fps / 2;
        this.oss = new Float32Array(Math.round(this.tfps * 8)); this.ossIdx = 0; this.ossFill = 0; this.ossAcc = 0;
        this.period = 0; this.locked = false; this.conf = 0; this.doubt = 0;
        this.pending = 0; this.pendingCount = 0;
        this.nextBeat = -1; this.missed = 0; this.lastEmit = -1;
        this.lastReport = 0;
    }

    now() { return this.hops * HOP / sampleRate; }

    emit(strength, predicted) {
        const t = this.now();
        if (t - this.lastEmit < 0.09) return;
        this.lastEmit = t;
        this.port.postMessage({ beat: Math.max(0.05, Math.min(1, strength)), t, predicted: !!predicted, bpm: this.locked ? 60 / this.period : 0, locked: this.locked });
    }

    process(inputs) {
        const ch = inputs[0] && inputs[0][0];
        if (!ch) return true;
        for (let i = 0; i < ch.length; i++) {
            // One-pole high-pass, then the 4th-order low-pass.
            const x = ch[i];
            this.hpY = this.hpA * (this.hpY + x - this.hpX);
            this.hpX = x;
            const y = biquad(this.lp2, biquad(this.lp1, this.hpY));
            this.acc += y * y;
            const z = biquad(this.hp, x);
            this.accHi += z * z;
            if (++this.cnt === HOP) {
                this.hop(this.acc / HOP, this.accHi / HOP);
                this.acc = 0; this.accHi = 0; this.cnt = 0;
            }
        }
        return true;
    }

    hop(energy, energyHi) {
        this.hops++;
        const t = this.now();
        // Rise over the lowest of the last few hops (so a two-hop attack counts in full).
        const riseOf = (hist, e) => {
            const db = 10 * Math.log10(e + 1e-12);
            let base = Infinity;
            for (let i = 0; i < 4; i++) base = Math.min(base, hist[i]);
            for (let i = hist.length - 1; i > 0; i--) hist[i] = hist[i - 1];
            hist[0] = db;
            return db > -70 ? Math.max(0, db - base) : 0;
        };
        const rise = riseOf(this.db, energy);
        const riseHi = riseOf(this.dbHi, energyHi);
        const db = this.db[0];
        this.quiet = db < -62 ? this.quiet + HOP / sampleRate : 0;
        if (this.quiet > 1.2 && (this.locked || this.period)) { this.locked = false; this.nextBeat = -1; }

        // Peak picking, two hops late: is rise[2] the top of rise[0..4]?
        for (let i = this.rise.length - 1; i > 0; i--) this.rise[i] = this.rise[i - 1];
        this.rise[0] = rise;
        this.riseHist[this.riseIdx] = rise; this.riseIdx = (this.riseIdx + 1) % this.riseHist.length;
        const c = this.rise[2];
        let onset = 0;
        if (c > 0 && c >= this.rise[0] && c >= this.rise[1] && c > this.rise[3] && c > this.rise[4]) {
            // The bar: well over the usual rise, a real jump, and a fair share of recent hits.
            let mean = 0;
            for (const v of this.riseHist) mean += v;
            mean /= this.riseHist.length;
            // Firing on every hit (by choice, or while the tempo is still unknown) takes a
            // stricter bar, so bass notes between the kicks stay out.
            const share = this.mode === 'hits' || !this.locked ? 0.75 - 0.5 * this.sens : 0.55 - 0.3 * this.sens;
            const bar = Math.max(9 - 6 * this.sens, mean * 2.5, this.peakAvg * share);
            if (c > bar && t - this.lastOnset > 0.08) {
                onset = c;
                this.lastOnset = t - 2 * HOP / sampleRate;
                this.peakAvg += (c - this.peakAvg) * 0.15;
            }
        }

        // Tempo signal: the kick's rise plus some of the highs'.
        this.ossAcc = Math.max(this.ossAcc, rise + 0.5 * riseHi);
        if (this.hops % 2 === 0) {
            this.oss[this.ossIdx] = this.ossAcc; this.ossIdx = (this.ossIdx + 1) % this.oss.length;
            this.ossFill = Math.min(this.oss.length, this.ossFill + 1);
            this.ossAcc = 0;
            if (this.ossFill > this.tfps * 3.5 && (this.hops / 2) % Math.round(this.tfps / 4) === 0) this.tempo();
        }

        const strength = onset ? onset / Math.max(1, this.peakAvg) * 0.8 : 0;
        if (this.mode === 'hits' || !this.locked) {
            if (onset) this.emit(strength, false);
            if (!this.locked) this.nextBeat = -1;
        } else {
            this.grid(t, onset, strength);
        }

        if (t - this.lastReport > 0.5) {
            this.lastReport = t;
            this.port.postMessage({ tempo: true, bpm: this.locked ? 60 / this.period : 0, locked: this.locked });
        }
    }

    // Beats on the tempo grid, kept in phase by the onsets near it.
    grid(t, onset, strength) {
        const P = this.period;
        const onsetT = this.lastOnset;
        if (this.nextBeat < 0) {
            // Start the grid on the next real hit.
            if (onset) { this.emit(strength, false); this.nextBeat = onsetT + P; this.missed = 0; }
            return;
        }
        if (onset) {
            const err = onsetT - this.nextBeat;          // negative: early for the upcoming beat
            const errPrev = onsetT - (this.nextBeat - P); // positive: late for the one just played
            if (err < 0 && -err < 0.2 * P) {
                // A hit just ahead of the grid: play it now, as the beat.
                this.emit(strength, false);
                this.nextBeat += P + 0.5 * err;
                this.missed = 0;
            } else if (errPrev >= 0 && errPrev < 0.2 * P) {
                // Slightly after the beat we already played: just pull the grid toward it.
                this.nextBeat += 0.5 * errPrev;
                this.missed = 0;
            }
            // Anything else is off the beat: ignored.
        }
        if (t >= this.nextBeat) {
            this.emit(0.6, true);
            this.nextBeat += P;
            // Too many beats with no hit near them: the grid has lost the song.
            if (++this.missed > 8) { this.locked = false; this.nextBeat = -1; }
        }
    }

    // Autocorrelation of the onset signal → beat period.
    tempo() {
        const n = this.ossFill, N = this.oss.length, fps = this.tfps;
        const raw = new Float32Array(n);
        for (let i = 0; i < n; i++) raw[i] = this.oss[(this.ossIdx - n + i + N) % N];
        // Onsets are one- or two-frame spikes: widen them a little, or a beat's multiples (which
        // land on fractional lags) would just miss each other.
        const o = new Float32Array(n);
        const K = [1, 2, 3, 2, 1];
        let mean = 0;
        for (let i = 0; i < n; i++) {
            let s = 0, w = 0;
            for (let k = -2; k <= 2; k++) if (i + k >= 0 && i + k < n) { s += raw[i + k] * K[k + 2]; w += K[k + 2]; }
            o[i] = s / w;
            mean += o[i];
        }
        mean /= n;
        for (let i = 0; i < n; i++) o[i] -= mean;
        const lo = Math.floor(fps * 60 / 180), hi = Math.ceil(fps * 60 / 75);
        const ac = (L) => { let s = 0; for (let i = L; i < n; i++) s += o[i] * o[i - L]; return s / (n - L); };
        const ref = fps * 0.5; // 120 BPM
        const scores = [];
        let best = -Infinity, bestL = 0, sum = 0, sum2 = 0;
        for (let L = lo; L <= hi; L++) {
            // The beat, two beats and a bar all line up for the true beat (a syncopated kick
            // alone can make a dotted beat look stronger); a mild prior favours common tempos.
            let s = ac(L);
            if (2 * L < n * 0.6) s += 0.5 * ac(2 * L);
            if (4 * L < n * 0.6) s += 0.5 * ac(4 * L);
            s *= Math.exp(-0.5 * (Math.log2(L / ref) / 0.9) ** 2);
            scores.push(s); sum += s; sum2 += s * s;
            if (s > best) { best = s; bestL = L; }
        }
        const m = sum / scores.length, sd = Math.sqrt(Math.max(0, sum2 / scores.length - m * m));
        this.conf = sd > 0 ? (best - m) / sd : 0;
        // Sub-lag precision from the neighbours.
        const i = bestL - lo;
        let L = bestL;
        if (i > 0 && i < scores.length - 1) {
            const a = scores[i - 1], b = scores[i], c = scores[i + 1], d = a - 2 * b + c;
            if (d < 0) L += 0.5 * (a - c) / d;
        }
        const P = L / fps;
        if (this.conf < 2.2) {
            // Let go only after about a second of doubt, not on one shaky estimate.
            if (this.conf < 1.6 && ++this.doubt >= 4) this.locked = false;
            return;
        }
        this.doubt = 0;
        if (!this.period || !this.locked) {
            this.period = P;
            this.locked = true;
            this.missed = 0;
            return;
        }
        if (Math.abs(P - this.period) / this.period < 0.06) {
            this.period += (P - this.period) * 0.25;
            this.pendingCount = 0;
        } else if (Math.abs(P - this.pending) / P < 0.04 && ++this.pendingCount >= 3) {
            // A different tempo, three times in a row: the song changed.
            this.period = P; this.pendingCount = 0; this.nextBeat = -1;
        } else if (Math.abs(P - this.pending) / P >= 0.04) {
            this.pending = P; this.pendingCount = 1;
        }
    }
}

registerProcessor('beat', Beat);
