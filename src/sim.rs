//! The bubble's body: a chrome sphere on springs, with lobes that reach toward where the camera
//! sees movement and wobble modes that ring when movement starts. Units are the stage's shorter
//! side (1.0), centred on the stage, y down.

use crate::input::INPUT;

pub const LOBES: usize = 6;
pub const MODES: usize = 4; // angular modes 2..=5

#[derive(Clone, Copy, Default)]
struct Spring2 {
    x: [f32; 2],
    v: [f32; 2],
}

impl Spring2 {
    fn step(&mut self, target: [f32; 2], k: f32, c: f32, dt: f32) {
        for a in 0..2 {
            let f = k * (target[a] - self.x[a]) - c * self.v[a];
            self.v[a] += f * dt;
            self.x[a] += self.v[a] * dt;
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Spring1 {
    x: f32,
    v: f32,
}

impl Spring1 {
    fn step(&mut self, target: f32, k: f32, c: f32, dt: f32) {
        let f = k * (target - self.x) - c * self.v;
        self.v += f * dt;
        self.x += self.v * dt;
    }
}

#[derive(Clone, Copy, Default)]
struct Lobe {
    pos: Spring2,
    radius: Spring1,
    /// Where the lobe is reaching (stage units) and how hard (0..1).
    target: [f32; 2],
    strength: f32,
    seen: f32,
}

pub struct Sim {
    center: Spring2,
    size: Spring1,
    lobes: [Lobe; LOBES],
    modes: [Spring1; MODES],
    phases: [f32; MODES],
    energy: f32,
    last_energy: f32,
    grid_gen: u64,
    t: f32,
    seed: u32,
    /// Seconds since the last real motion grid; drives the idle demo.
    quiet: f32,
    pub source: u8,
}

/// What the shader needs, in stage units.
#[derive(Clone, Copy, Default)]
pub struct Pose {
    pub center: [f32; 2],
    pub radius: f32,
    pub lobes: [[f32; 3]; LOBES],
    pub modes: [f32; MODES],
    pub phases: [f32; MODES],
    pub energy: f32,
}

pub const BASE_RADIUS: f32 = 0.26;

impl Default for Sim {
    fn default() -> Self {
        Sim {
            center: Spring2::default(),
            size: Spring1 { x: BASE_RADIUS, v: 0.0 },
            lobes: [Lobe::default(); LOBES],
            modes: [Spring1::default(); MODES],
            phases: [0.3, 1.7, 2.9, 4.1],
            energy: 0.0,
            last_energy: 0.0,
            grid_gen: 0,
            t: 0.0,
            seed: 0x9e37_79b9,
            quiet: 99.0,
            source: 0,
        }
    }
}

impl Sim {
    fn rand(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / 16_777_216.0
    }

    /// Reads the latest motion grid into peaks (stage units) and an energy, or makes up a slow
    /// orbit of two "hands" when no camera has spoken for a while.
    fn sense(&mut self, aspect: [f32; 2], dt: f32) -> (Vec<([f32; 2], f32)>, f32) {
        let mut peaks = Vec::new();
        let mut energy = 0.0;
        let mut fresh = false;
        INPUT.with_borrow(|i| {
            self.source = i.source;
            if i.grid_gen != self.grid_gen && i.cols > 0 {
                self.grid_gen = i.grid_gen;
                fresh = true;
                let (cols, rows) = (i.cols, i.rows);
                let g = &i.grid;
                let mut sum = 0.0;
                for v in g {
                    sum += v;
                }
                energy = (sum / g.len() as f32 * 6.0).min(1.0);
                // Local maxima above a floor, strongest first, kept apart.
                let mut cand: Vec<(usize, usize, f32)> = Vec::new();
                for y in 0..rows {
                    for x in 0..cols {
                        let v = g[y * cols + x];
                        if v < 0.12 {
                            continue;
                        }
                        let mut best = true;
                        for dy in -1i32..=1 {
                            for dx in -1i32..=1 {
                                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                                if (dx != 0 || dy != 0) && nx >= 0 && ny >= 0 && (nx as usize) < cols && (ny as usize) < rows {
                                    if g[ny as usize * cols + nx as usize] > v {
                                        best = false;
                                    }
                                }
                            }
                        }
                        if best {
                            cand.push((x, y, v));
                        }
                    }
                }
                cand.sort_by(|a, b| b.2.total_cmp(&a.2));
                let min_d = 2.5f32;
                let mut kept: Vec<(usize, usize, f32)> = Vec::new();
                for c in cand {
                    if kept.iter().all(|k| {
                        let (dx, dy) = (k.0 as f32 - c.0 as f32, k.1 as f32 - c.1 as f32);
                        dx * dx + dy * dy >= min_d * min_d
                    }) {
                        kept.push(c);
                    }
                    if kept.len() == LOBES {
                        break;
                    }
                }
                for (x, y, v) in kept {
                    let u = (x as f32 + 0.5) / cols as f32;
                    let w = (y as f32 + 0.5) / rows as f32;
                    peaks.push(([(u - 0.5) * aspect[0], (w - 0.5) * aspect[1]], v.min(1.0)));
                }
            }
        });
        if fresh {
            self.quiet = 0.0;
        } else {
            self.quiet += dt;
        }
        if self.quiet > 3.0 && self.grid_gen == 0 {
            // Nothing from a camera yet: two slow hands circling, so the bubble is never dead.
            let t = self.t;
            let a = t * 0.7;
            let r = 0.42 + 0.08 * (t * 1.3).sin();
            peaks.push(([a.cos() * r * aspect[0] * 0.8, a.sin() * r * 0.8], 0.55 + 0.35 * (t * 2.1).sin().abs()));
            let b = -t * 0.45 + 2.4;
            peaks.push(([b.cos() * 0.4 * aspect[0] * 0.8, b.sin() * 0.36], 0.4 + 0.3 * (t * 1.7 + 1.0).sin().abs()));
            energy = 0.25 + 0.15 * (t * 0.9).sin();
            return (peaks, energy);
        }
        if !fresh {
            return (Vec::new(), -1.0);
        }
        (peaks, energy)
    }

    pub fn step(&mut self, dt: f32, aspect: [f32; 2]) -> Pose {
        let dt = dt.clamp(0.0, 0.1);
        self.t += dt;
        let (peaks, e) = self.sense(aspect, dt);
        let have_new = e >= 0.0;
        if have_new {
            // Fast attack, slow release.
            let k = if e > self.energy { 0.55 } else { 0.08 };
            self.energy += (e - self.energy) * k;
            // Match peaks to lobes: each peak takes the nearest free lobe target.
            let mut taken = [false; LOBES];
            for (p, s) in &peaks {
                let mut best = None;
                let mut bd = f32::MAX;
                for (i, l) in self.lobes.iter().enumerate() {
                    if taken[i] {
                        continue;
                    }
                    let d = if l.strength > 0.05 {
                        (l.target[0] - p[0]).powi(2) + (l.target[1] - p[1]).powi(2)
                    } else {
                        10.0 + i as f32
                    };
                    if d < bd {
                        bd = d;
                        best = Some(i);
                    }
                }
                if let Some(i) = best {
                    taken[i] = true;
                    let l = &mut self.lobes[i];
                    l.target = *p;
                    l.strength += (s - l.strength) * 0.5;
                    l.seen = 0.0;
                }
            }
        } else {
            self.energy *= (-dt * 1.2).exp();
        }
        for l in &mut self.lobes {
            l.seen += dt;
            if l.seen > 0.12 {
                l.strength *= (-dt * 3.0).exp();
            }
        }

        // The body leans toward the movement as a whole.
        let (mut cx, mut cy, mut w) = (0.0, 0.0, 0.0);
        for l in &self.lobes {
            cx += l.target[0] * l.strength;
            cy += l.target[1] * l.strength;
            w += l.strength;
        }
        let lean = if w > 0.01 { [cx / w * 0.22 * w.min(1.0), cy / w * 0.22 * w.min(1.0)] } else { [0.0, 0.0] };

        // Sudden movement rings the wobble modes.
        let rise = (self.energy - self.last_energy).max(0.0);
        self.last_energy = self.energy;
        if rise > 0.01 {
            for m in 0..MODES {
                let kick = (self.rand() - 0.5) * rise * (2.2 - m as f32 * 0.35);
                self.modes[m].v += kick * 6.0;
                self.phases[m] = self.rand() * std::f32::consts::TAU;
            }
        }

        let n = ((dt / (1.0 / 240.0)).ceil() as usize).max(1);
        let h = dt / n as f32;
        let t = self.t;
        for _ in 0..n {
            self.center.step(lean, 40.0, 5.0, h);
            let breath = 0.006 * (t * 1.1).sin();
            self.size.step(BASE_RADIUS * (1.0 + 0.1 * self.energy) + breath, 90.0, 7.0, h);
            for (m, s) in self.modes.iter_mut().enumerate() {
                let k = 120.0 + 60.0 * m as f32;
                s.step(0.0, k, 2.4, h);
                s.x = s.x.clamp(-0.12, 0.12);
            }
            let c = self.center.x;
            let r = self.size.x;
            for l in &mut self.lobes {
                let d = [l.target[0] - c[0], l.target[1] - c[1]];
                let len = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-4);
                let dir = [d[0] / len, d[1] / len];
                let s = l.strength;
                // Reach out to at most just past the rim, further when the movement is far.
                let reach = r * (0.35 + 0.75 * s * (len / r).min(2.2) / 2.2 + 0.25 * s);
                let goal = [c[0] + dir[0] * reach * s.sqrt(), c[1] + dir[1] * reach * s.sqrt()];
                l.pos.step(goal, 70.0, 4.5, h);
                l.radius.step(r * (0.12 + 0.3 * s), 80.0, 6.0, h);
            }
        }
        // Slow drift of the wobble phases keeps the rim alive.
        for (m, p) in self.phases.iter_mut().enumerate() {
            *p += dt * (0.3 + 0.17 * m as f32);
        }

        let mut lobes = [[0.0; 3]; LOBES];
        for (i, l) in self.lobes.iter().enumerate() {
            lobes[i] = [l.pos.x[0], l.pos.x[1], l.radius.x.max(0.0)];
        }
        let mut modes = [0.0; MODES];
        for m in 0..MODES {
            // A permanent small ripple plus whatever the kicks left ringing.
            modes[m] = self.modes[m].x + 0.006 * (t * (0.8 + m as f32 * 0.37) + m as f32).sin();
        }
        Pose { center: self.center.x, radius: self.size.x, lobes, modes, phases: self.phases, energy: self.energy }
    }
}
