//! The bubble's body: a chrome drop that slides around the stage, pulled by the pointer as if by
//! gravity and downhill when the device tilts, with lobes that reach toward where the camera sees
//! movement and wobble modes that ring when movement starts. The forces pulling it also stretch
//! it and draw a bulge toward them. Units are the stage's shorter side (1.0), centred on the
//! stage, y down. Everything the settings panel can change comes from `input::config()`.

use crate::input::{Config, INPUT, config};

/// Lobes that reach toward movement.
pub const LOBES: usize = 6;
/// Lobes the shader draws: the movement ones, then the bulge toward the pull, then a spare.
pub const GPU_LOBES: usize = 8;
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

/// Most child drops alive at once (the shader's array; the main bubble is extra).
pub const MAX_DROPS: usize = 15;
/// Drops smaller than this (area, in base bubbles) aren't made.
const MIN_M: f32 = 0.005;
/// Seconds after being born before a drop may merge again (so a split can pinch off).
const COOLDOWN: f32 = 1.0;
/// How fast a split flings the halves apart (stage units/s).
const SPLIT_SPEED: f32 = 1.3;

#[derive(Clone, Copy, PartialEq)]
enum DropState {
    Free,
    /// Heading back to the main bubble (lifetime over, or "juntar todas").
    Return,
    /// Flowing into the drop with this id (0 is the main bubble), shrinking away.
    Absorb(u32),
}

/// A child drop: a plain round blob with its own momentum.
#[derive(Clone, Copy)]
struct Drop {
    id: u32,
    pos: [f32; 2],
    vel: [f32; 2],
    /// Area, in base bubbles (the main bubble starts at 1).
    m: f32,
    r: Spring1,
    age: f32,
    state: DropState,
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
    /// Where the drop sits on the stage, and how fast it slides.
    body: [f32; 2],
    vel: [f32; 2],
    /// Smoothed tilt (g along the screen plane) and how much of the pointer's pull is felt, so
    /// neither snaps in.
    tilt: [f32; 2],
    pull: f32,
    /// How far the pulling forces have stretched the drop (a vector along the pull, springy so
    /// it lags and jiggles like jelly).
    strain: Spring2,
    /// Offset of the drawn centre from `body`: the lean toward movement.
    center: Spring2,
    size: Spring1,
    lobes: [Lobe; LOBES],
    modes: [Spring1; MODES],
    phases: [f32; MODES],
    energy: f32,
    last_energy: f32,
    grid_gen: u64,
    beat_gen: u64,
    t: f32,
    seed: u32,
    /// Seconds since the last real motion grid; drives the idle demo.
    quiet: f32,
    pub source: u8,
    /// The child drops, and the main bubble's own area (1 until it splits).
    drops: Vec<Drop>,
    main_m: f32,
    next_id: u32,
    gather_gen: u64,
    /// Seconds until drops may be flung out again.
    eject_cool: f32,
}

/// What the shader needs, in stage units.
#[derive(Clone, Copy, Default)]
pub struct Pose {
    pub center: [f32; 2],
    pub radius: f32,
    pub lobes: [[f32; 3]; GPU_LOBES],
    pub modes: [f32; MODES],
    pub phases: [f32; MODES],
    pub energy: f32,
    /// What lights the glow and the rainbow: movement, plus the treble when it is asked to.
    pub glow: f32,
    /// Child drops: x, y, radius, and how softly each blends into the rest (all stage units).
    pub drops: [[f32; 4]; MAX_DROPS],
}

pub const BASE_RADIUS: f32 = 0.26;

/// The pointer's pull: strength and softening (stage units). Softened inverse-square, so far away
/// it is a steady tug and up close it never blows up; the drop overshoots and swings back in.
const POINTER_G: f32 = 1.0;
const POINTER_SOFT: f32 = 0.2;
/// Acceleration (stage units/s²) with the device held upright (1 g along the screen).
const TILT_G: f32 = 3.0;
/// Tilt below this (in g) is treated as flat, so a phone resting on a table stays still.
const TILT_DEAD: f32 = 0.04;
/// Seconds the tilt takes to settle, smoothing out hand tremor and sensor jitter.
const TILT_TAU: f32 = 0.25;
/// Viscous drag (1/s) at viscosity 1: how quickly the drop stops sliding.
const DRAG: f32 = 1.3;
/// Spring back to the middle when nothing is pulling it (no pointer, no tilt sensor).
const HOME_K: f32 = 1.2;

impl Default for Sim {
    fn default() -> Self {
        Sim {
            body: [0.0; 2],
            vel: [0.0; 2],
            tilt: [0.0; 2],
            pull: 0.0,
            strain: Spring2::default(),
            center: Spring2::default(),
            size: Spring1 { x: BASE_RADIUS, v: 0.0 },
            lobes: [Lobe::default(); LOBES],
            modes: [Spring1::default(); MODES],
            phases: [0.3, 1.7, 2.9, 4.1],
            energy: 0.0,
            last_energy: 0.0,
            grid_gen: 0,
            beat_gen: 0,
            t: 0.0,
            seed: 0x9e37_79b9,
            quiet: 99.0,
            source: 0,
            drops: Vec::new(),
            main_m: 1.0,
            next_id: 1,
            gather_gen: 0,
            eject_cool: 0.0,
        }
    }
}

fn radius_of(cfg: &Config, m: f32) -> f32 {
    BASE_RADIUS * cfg.size * m.max(0.0).sqrt()
}

fn rotate(v: [f32; 2], a: f32) -> [f32; 2] {
    let (s, c) = a.sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}

fn norm(v: [f32; 2]) -> Option<[f32; 2]> {
    let l = (v[0] * v[0] + v[1] * v[1]).sqrt();
    (l > 1e-5).then(|| [v[0] / l, v[1] / l])
}

impl Sim {
    fn rand(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / 16_777_216.0
    }

    /// Kicks the wobble modes by `amount` (0..~1).
    fn ring(&mut self, amount: f32, reshuffle: bool) {
        for m in 0..MODES {
            let kick = (self.rand() - 0.5) * amount * (2.2 - m as f32 * 0.35);
            self.modes[m].v += kick * 6.0;
            if reshuffle {
                self.phases[m] = self.rand() * std::f32::consts::TAU;
            }
        }
    }

    fn random_dir(&mut self) -> [f32; 2] {
        let a = self.rand() * std::f32::consts::TAU;
        [a.cos(), a.sin()]
    }

    /// Room for another drop under the "máximo de bolhas" setting?
    fn room(&self, cfg: &Config) -> bool {
        let alive = self.drops.iter().filter(|d| !matches!(d.state, DropState::Absorb(_))).count();
        alive + 1 < cfg.max_drops && self.drops.len() < MAX_DROPS
    }

    fn spawn(&mut self, cfg: &Config, pos: [f32; 2], vel: [f32; 2], m: f32) {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let r = radius_of(cfg, m);
        self.drops.push(Drop { id, pos, vel, m, r: Spring1 { x: r * 0.55, v: 0.0 }, age: 0.0, state: DropState::Free });
    }

    /// A tap at `p`: the bubble nearest to it (by its edge) splits in two, the new half
    /// flying off toward the tap.
    fn split_nearest(&mut self, cfg: &Config, p: [f32; 2]) {
        let main_r = self.size.x;
        let edge = |c: [f32; 2], r: f32| ((p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2)).sqrt() - r;
        let mut best: Option<usize> = None;
        let mut bd = edge(self.body, main_r);
        for (i, d) in self.drops.iter().enumerate() {
            if d.state == DropState::Free && edge(d.pos, d.r.x) < bd {
                bd = edge(d.pos, d.r.x);
                best = Some(i);
            }
        }
        let var = 1.0 + cfg.child_var * (self.rand() - 0.5) * 1.2;
        let frac = (cfg.child_size * var).clamp(0.08, 0.95);
        if !self.room(cfg) {
            self.ring(0.3 * cfg.jelly, false);
            return;
        }
        let fallback = self.random_dir();
        let (pos, vel, m, r) = match best {
            None => (self.body, self.vel, self.main_m, main_r),
            Some(i) => {
                let d = &self.drops[i];
                (d.pos, d.vel, d.m, d.r.x)
            }
        };
        let mc = m * frac * frac;
        // Too small to split, or (with volume kept) the parent would all but vanish.
        let floor = if best.is_none() { 0.2 } else { MIN_M };
        if mc < MIN_M || (cfg.conserve && m - mc < floor) {
            self.ring(0.3 * cfg.jelly, false);
            return;
        }
        let dir = norm([p[0] - pos[0], p[1] - pos[1]]).filter(|_| bd > -r * 0.6).unwrap_or(fallback);
        let left = if cfg.conserve { m - mc } else { m };
        let child_pos = [pos[0] + dir[0] * r * 0.45, pos[1] + dir[1] * r * 0.45];
        let child_vel = [vel[0] + dir[0] * SPLIT_SPEED, vel[1] + dir[1] * SPLIT_SPEED];
        let recoil = SPLIT_SPEED * mc / left.max(0.05);
        match best {
            None => {
                self.main_m = left;
                self.vel[0] -= dir[0] * recoil;
                self.vel[1] -= dir[1] * recoil;
                self.ring(0.35 * cfg.jelly, false);
            }
            Some(i) => {
                let d = &mut self.drops[i];
                d.m = left;
                d.vel[0] -= dir[0] * recoil;
                d.vel[1] -= dir[1] * recoil;
                d.age = 0.0;
            }
        }
        self.spawn(cfg, child_pos, child_vel, mc);
    }

    /// Flings `count` drops out of the main bubble around `dir`, from its rim.
    fn eject(&mut self, cfg: &Config, dir: [f32; 2], spread: f32, speed: f32, count: usize) {
        let r = self.size.x;
        for _ in 0..count {
            if !self.room(cfg) {
                break;
            }
            let var = 1.0 + cfg.child_var * (self.rand() - 0.5) * 1.2;
            let frac = (cfg.child_size * 0.7 * var).clamp(0.06, 0.9);
            let mc = self.main_m * frac * frac;
            if mc < MIN_M || (cfg.conserve && self.main_m - mc < 0.25) {
                break;
            }
            if cfg.conserve {
                self.main_m -= mc;
            }
            let d = rotate(dir, (self.rand() - 0.5) * spread);
            let s = speed * (0.75 + 0.5 * self.rand());
            let pos = [self.body[0] + d[0] * r * 0.75, self.body[1] + d[1] * r * 0.75];
            let vel = [self.vel[0] * 0.5 + d[0] * s, self.vel[1] * 0.5 + d[1] * s];
            self.spawn(cfg, pos, vel, mc);
        }
    }

    /// One physics substep for the child drops.
    fn drops_substep(&mut self, cfg: &Config, aspect: [f32; 2], h: f32, pointer: Option<[f32; 2]>, pointer_g: f32, tilt: [f32; 2]) {
        let main = (self.body, self.size.x);
        let targets: Vec<(u32, [f32; 2])> = self.drops.iter().map(|d| (d.id, d.pos)).collect();
        let pull = self.pull;
        for d in &mut self.drops {
            d.age += h;
            if let DropState::Absorb(into) = d.state {
                // Flow into the other blob's middle while shrinking away.
                let to = if into == 0 { main.0 } else { targets.iter().find(|t| t.0 == into).map(|t| t.1).unwrap_or(main.0) };
                let k = (h * 14.0).min(1.0);
                for a in 0..2 {
                    d.vel[a] = (to[a] - d.pos[a]) * 14.0;
                    d.pos[a] += (to[a] - d.pos[a]) * k;
                }
                continue;
            }
            let mut acc = [0.0f32; 2];
            let mut drag = DRAG * cfg.viscosity;
            let to_main = [main.0[0] - d.pos[0], main.0[1] - d.pos[1]];
            let dist = (to_main[0] * to_main[0] + to_main[1] * to_main[1]).sqrt().max(1e-4);
            if d.state == DropState::Return {
                // Home, firmly.
                acc = [to_main[0] / dist * 5.0, to_main[1] / dist * 5.0];
                drag += 1.5;
            } else {
                if cfg.child_follow {
                    acc = tilt;
                    if let Some(p) = pointer {
                        let v = [p[0] - d.pos[0], p[1] - d.pos[1]];
                        let r2 = v[0] * v[0] + v[1] * v[1] + POINTER_SOFT * POINTER_SOFT;
                        let g = pointer_g * pull / (r2 * r2.sqrt());
                        acc[0] += g * v[0];
                        acc[1] += g * v[1];
                        if !cfg.repel {
                            drag += 3.0 * pull * (-(v[0] * v[0] + v[1] * v[1]) / 0.04).exp();
                        }
                    }
                }
                // The main bubble's own gravity (as if the pointer sat in its middle): flung
                // drops arc out and fall right back in.
                if cfg.child_attract > 0.0 {
                    let r2 = dist * dist + POINTER_SOFT * POINTER_SOFT;
                    let g = POINTER_G * cfg.child_attract / (r2 * r2.sqrt());
                    acc[0] += g * to_main[0];
                    acc[1] += g * to_main[1];
                    drag += 3.0 * (-(dist * dist) / 0.04).exp();
                }
                // Mercury-like cohesion: once nearby, drops creep back to the big one.
                if cfg.fuse && d.age > COOLDOWN && dist < 1.8 * (main.1 + d.r.x) {
                    acc[0] += to_main[0] / dist * 1.2;
                    acc[1] += to_main[1] / dist * 1.2;
                }
            }
            let r = d.r.x;
            for a in 0..2 {
                d.vel[a] += (acc[a] - drag * d.vel[a]) * h;
                d.pos[a] += d.vel[a] * h;
                let half = aspect[a] * 0.5;
                if cfg.wrap {
                    let out = half + r * 1.3;
                    if d.pos[a] > out {
                        d.pos[a] -= 2.0 * out;
                    } else if d.pos[a] < -out {
                        d.pos[a] += 2.0 * out;
                    }
                } else {
                    let lim = (half - r * 0.85).max(0.0);
                    if d.pos[a].abs() > lim {
                        d.pos[a] = d.pos[a].clamp(-lim, lim);
                        if d.vel[a] * d.pos[a] > 0.0 {
                            d.vel[a] *= -cfg.bounce;
                        }
                    }
                }
            }
        }
    }

    /// Once a frame: drops that touch merge (or bump, with fusing off), lifetimes run out,
    /// sizes ease toward their area, and the swallowed ones are cleared away.
    fn drops_settle(&mut self, cfg: &Config, dt: f32) {
        let (main_c, main_r, main_v) = (self.body, self.size.x, self.vel);
        let mut merged_into_main = 0.0;
        for d in &mut self.drops {
            if cfg.child_life > 0.0 && d.state == DropState::Free && d.age > cfg.child_life {
                d.state = DropState::Return;
            }
            if matches!(d.state, DropState::Absorb(_)) {
                continue;
            }
            let v = [d.pos[0] - main_c[0], d.pos[1] - main_c[1]];
            let dist = (v[0] * v[0] + v[1] * v[1]).sqrt().max(1e-5);
            let touch = main_r + d.r.x;
            let may_merge = (cfg.fuse && d.age > COOLDOWN) || d.state == DropState::Return;
            if may_merge && dist < touch * 0.75 {
                if cfg.conserve {
                    merged_into_main += d.m;
                }
                d.m = 0.0;
                d.state = DropState::Absorb(0);
            } else if !cfg.fuse && d.state == DropState::Free && dist < touch {
                // Marbles: push out, bounce off.
                let n = [v[0] / dist, v[1] / dist];
                d.pos = [main_c[0] + n[0] * touch, main_c[1] + n[1] * touch];
                let vn = (d.vel[0] - main_v[0]) * n[0] + (d.vel[1] - main_v[1]) * n[1];
                if vn < 0.0 {
                    d.vel[0] -= n[0] * vn * (1.0 + cfg.bounce);
                    d.vel[1] -= n[1] * vn * (1.0 + cfg.bounce);
                }
            }
        }
        if merged_into_main > 0.0 {
            self.main_m += merged_into_main;
            self.ring(0.25 * cfg.jelly, false);
        }
        // Drop against drop.
        let n = self.drops.len();
        for i in 0..n {
            for j in (i + 1)..n {
                let (a, b) = (self.drops[i], self.drops[j]);
                if a.state != DropState::Free || b.state != DropState::Free {
                    continue;
                }
                let v = [b.pos[0] - a.pos[0], b.pos[1] - a.pos[1]];
                let dist = (v[0] * v[0] + v[1] * v[1]).sqrt().max(1e-5);
                let touch = a.r.x + b.r.x;
                if cfg.fuse && a.age > COOLDOWN && b.age > COOLDOWN && dist < touch * 0.7 {
                    // The smaller flows into the bigger.
                    let (big, small) = if a.m >= b.m { (i, j) } else { (j, i) };
                    let sm = self.drops[small].m;
                    if cfg.conserve {
                        self.drops[big].m += sm;
                    }
                    let into = self.drops[big].id;
                    self.drops[small].m = 0.0;
                    self.drops[small].state = DropState::Absorb(into);
                } else if !cfg.fuse && dist < touch {
                    let nrm = [v[0] / dist, v[1] / dist];
                    let push = (touch - dist) * 0.5;
                    for k in 0..2 {
                        self.drops[i].pos[k] -= nrm[k] * push;
                        self.drops[j].pos[k] += nrm[k] * push;
                    }
                    let vn = (b.vel[0] - a.vel[0]) * nrm[0] + (b.vel[1] - a.vel[1]) * nrm[1];
                    if vn < 0.0 {
                        let imp = -vn * (1.0 + cfg.bounce) * 0.5;
                        for k in 0..2 {
                            self.drops[i].vel[k] -= nrm[k] * imp;
                            self.drops[j].vel[k] += nrm[k] * imp;
                        }
                    }
                }
            }
        }
        for d in &mut self.drops {
            let goal = radius_of(cfg, d.m);
            d.r.step(goal, 160.0, 12.0, dt.min(1.0 / 30.0));
            d.r.x = d.r.x.max(0.0);
        }
        self.drops.retain(|d| !(matches!(d.state, DropState::Absorb(_)) && d.r.x < 0.004));
        // Without volume bookkeeping (or once every drop is home) the main bubble finds its
        // own size again.
        if !cfg.conserve || self.drops.is_empty() {
            self.main_m += (1.0 - self.main_m) * (dt * 0.8).min(1.0);
        }
    }

    /// Reads the latest motion grid into peaks (stage units) and an energy, or makes up a slow
    /// orbit of two "hands" when no camera has spoken for a while. Energy -1 means "nothing new".
    fn sense(&mut self, cfg: &Config, aspect: [f32; 2], dt: f32) -> (Vec<([f32; 2], f32)>, f32) {
        let mut peaks = Vec::new();
        let mut energy = 0.0;
        let mut fresh = false;
        INPUT.with_borrow(|i| {
            self.source = i.source;
            if i.grid_gen != self.grid_gen && i.cols > 0 {
                self.grid_gen = i.grid_gen;
                fresh = true;
                if !cfg.motion_on {
                    return;
                }
                let (cols, rows) = (i.cols, i.rows);
                let g = &i.grid;
                let mut sum = 0.0;
                for v in g {
                    sum += v;
                }
                energy = (sum / g.len() as f32 * 6.0 * cfg.motion_gain).min(1.0);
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
                    peaks.push(([(u - 0.5) * aspect[0], (w - 0.5) * aspect[1]], (v * cfg.motion_gain).min(1.0)));
                }
            }
        });
        if fresh {
            self.quiet = 0.0;
        } else {
            self.quiet += dt;
        }
        if cfg.auto && self.quiet > 3.0 && self.grid_gen == 0 {
            // Nothing from a camera yet: two slow hands circling, so the bubble is never dead.
            // They circle the drop wherever it is.
            let (t, o) = (self.t, self.body);
            let a = t * 0.7;
            let r = 0.42 + 0.08 * (t * 1.3).sin();
            peaks.push(([o[0] + a.cos() * r * 0.8, o[1] + a.sin() * r * 0.8], 0.55 + 0.35 * (t * 2.1).sin().abs()));
            let b = -t * 0.45 + 2.4;
            peaks.push(([o[0] + b.cos() * 0.4 * 0.8, o[1] + b.sin() * 0.36], 0.4 + 0.3 * (t * 1.7 + 1.0).sin().abs()));
            energy = 0.25 + 0.15 * (t * 0.9).sin();
            return (peaks, energy);
        }
        if !fresh || !cfg.motion_on {
            return (Vec::new(), -1.0);
        }
        (peaks, energy)
    }

    pub fn step(&mut self, dt: f32, aspect: [f32; 2]) -> Pose {
        let cfg = config();
        let dt = dt.clamp(0.0, 0.1);
        self.t += dt;
        let (peaks, e) = self.sense(&cfg, aspect, dt);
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

        // What pulls the drop around the stage: the pointer, and the device's tilt.
        let (pointer, raw_tilt) = INPUT.with_borrow(|i| (i.pointer, i.tilt));
        let pointer = if cfg.pointer_on { pointer } else { None };
        let pointer = pointer.map(|p| [(p[0] - 0.5) * aspect[0], (p[1] - 0.5) * aspect[1]]);
        let raw_tilt = if cfg.tilt_on { raw_tilt } else { None };
        let fade = 1.0 - (-dt / 0.35).exp();
        self.pull += (if pointer.is_some() { 1.0 } else { 0.0 } - self.pull) * fade;
        let k = 1.0 - (-dt / TILT_TAU).exp();
        let raw = raw_tilt.unwrap_or([0.0; 2]);
        for a in 0..2 {
            self.tilt[a] += (raw[a].clamp(-1.0, 1.0) - self.tilt[a]) * k;
        }
        // Dead zone, then a soft curve that keeps small tilts small: a nudge drifts, it doesn't dart.
        let m = (self.tilt[0] * self.tilt[0] + self.tilt[1] * self.tilt[1]).sqrt();
        let slope = if m > TILT_DEAD { ((m - TILT_DEAD) / (1.0 - TILT_DEAD)).min(1.0).powf(1.2) } else { 0.0 };
        let downhill = if m > 1e-4 { [self.tilt[0] / m * slope, self.tilt[1] / m * slope] } else { [0.0; 2] };
        let tilt_g = TILT_G * cfg.tilt_g;
        // With nothing to pull it (no pointer, no sensor), it drifts back to the middle.
        let home = if raw_tilt.is_none() && !cfg.wrap { HOME_K * (1.0 - self.pull) } else { 0.0 };
        let pointer_g = POINTER_G * cfg.pointer_g * if cfg.repel { -1.0 } else { 1.0 };

        // Taps split the nearest bubble; "juntar todas" calls every drop home.
        let (taps, gather_gen) = INPUT.with_borrow_mut(|i| (std::mem::take(&mut i.taps), i.gather_gen));
        if cfg.split_on {
            for t in taps {
                self.split_nearest(&cfg, [(t[0] - 0.5) * aspect[0], (t[1] - 0.5) * aspect[1]]);
            }
        }
        if gather_gen != self.gather_gen {
            self.gather_gen = gather_gen;
            for d in &mut self.drops {
                if d.state == DropState::Free {
                    d.state = DropState::Return;
                }
            }
        }
        self.eject_cool = (self.eject_cool - dt).max(0.0);
        let eject_count = |t: f32, cfg: &Config| ((cfg.eject_count * (0.6 + 0.6 * t)).round() as usize).max(1);

        // The body leans toward the movement as a whole.
        let (mut cx, mut cy, mut w) = (0.0, 0.0, 0.0);
        for l in &self.lobes {
            cx += (l.target[0] - self.body[0]) * l.strength;
            cy += (l.target[1] - self.body[1]) * l.strength;
            w += l.strength;
        }
        let lean = if w > 0.01 { [cx / w * 0.22 * w.min(1.0), cy / w * 0.22 * w.min(1.0)] } else { [0.0, 0.0] };

        // Sudden movement rings the wobble modes.
        let rise = (self.energy - self.last_energy).max(0.0);
        self.last_energy = self.energy;
        if rise > 0.01 {
            self.ring(rise * cfg.jelly, true);
        }
        // A sudden burst of movement flings drops toward it.
        let jolt = (rise * 3.0).min(1.0);
        if cfg.eject_on && cfg.eject_motion && self.eject_cool <= 0.0 && rise > 0.02 && jolt > cfg.eject_threshold {
            let dir = norm(lean).unwrap_or_else(|| self.random_dir());
            self.eject(&cfg, dir, 1.4, 1.6, eject_count(jolt, &cfg));
            self.eject_cool = 0.25;
        }

        // Sound: beats ring the surface too; the bass swells the body; the mids hold the rim's
        // shapes open (mode 2 from the lowest mids up to mode 5 from the highest).
        let (audio, beat_gen, beat) = INPUT.with_borrow(|i| (i.audio, i.beat_gen, i.beat));
        let [_level, bass, treble, m0, m1, m2, m3] = audio;
        if beat_gen != self.beat_gen {
            self.beat_gen = beat_gen;
            if cfg.audio_beat > 0.0 {
                self.ring((0.25 + 0.6 * beat) * cfg.audio_beat * (0.4 + 0.6 * cfg.jelly), true);
            }
            // A hard beat spits drops out in every direction.
            if cfg.eject_on && cfg.eject_beat && self.eject_cool <= 0.0 && beat > cfg.eject_threshold {
                let dir = self.random_dir();
                self.eject(&cfg, dir, std::f32::consts::TAU, 1.8, eject_count(beat, &cfg));
                self.eject_cool = 0.2;
            }
        }
        let shape = [m0, m1, m2, m3].map(|b| (b * 0.045 * cfg.audio_shape).min(0.11));
        let swell = 1.0 + 0.3 * cfg.audio_pulse * bass.min(1.5);

        let n = ((dt / (1.0 / 240.0)).ceil() as usize).max(1);
        let h = dt / n as f32;
        let t = self.t;
        let mut impact: f32 = 0.0;
        // Which way is back from the wall that was hit (for the splash).
        let mut impact_n = [0.0f32; 2];
        let radius_goal = radius_of(&cfg, self.main_m);
        let drop_tilt = [tilt_g * downhill[0], tilt_g * downhill[1]];
        let wobble_c = 2.4 / (0.4 + 0.6 * cfg.jelly);
        for _ in 0..n {
            // The forces from outside (not drag): these are what stretch the drop.
            let mut ext = [tilt_g * downhill[0], tilt_g * downhill[1]];
            let mut drag = DRAG * cfg.viscosity;
            if let Some(p) = pointer {
                let d = [p[0] - self.body[0], p[1] - self.body[1]];
                let r2 = d[0] * d[0] + d[1] * d[1] + POINTER_SOFT * POINTER_SOFT;
                let g = pointer_g * self.pull / (r2 * r2.sqrt());
                ext[0] += g * d[0];
                ext[1] += g * d[1];
                // Thicker right under the pointer, so it swings in and settles instead of orbiting.
                if !cfg.repel {
                    drag += 3.0 * self.pull * (-(d[0] * d[0] + d[1] * d[1]) / 0.04).exp();
                }
            }
            let r = self.size.x;
            for a in 0..2 {
                let acc = ext[a] - home * self.body[a] - drag * self.vel[a];
                self.vel[a] += acc * h;
                self.body[a] += self.vel[a] * h;
                let half = aspect[a] * 0.5;
                if cfg.wrap {
                    // Fully off one edge → back in through the other.
                    let out = half + r * 1.3;
                    if self.body[a] > out {
                        self.body[a] -= 2.0 * out;
                    } else if self.body[a] < -out {
                        self.body[a] += 2.0 * out;
                    }
                } else {
                    // The walls are the stage's edges; the rim may squash past them a little.
                    let lim = (half - r * 0.85).max(0.0);
                    if self.body[a].abs() > lim {
                        self.body[a] = self.body[a].clamp(-lim, lim);
                        if self.vel[a] * self.body[a] > 0.0 {
                            if self.vel[a].abs() > impact {
                                impact = self.vel[a].abs();
                                impact_n = [0.0; 2];
                                impact_n[a] = -self.body[a].signum();
                            }
                            self.vel[a] *= -cfg.bounce;
                        }
                    }
                }
            }
            // The pull stretches the drop; a spring so it lags behind and jiggles.
            let mut goal = [ext[0] * 0.022 * cfg.deform, ext[1] * 0.022 * cfg.deform];
            let gl = (goal[0] * goal[0] + goal[1] * goal[1]).sqrt();
            let cap = 0.14 * cfg.deform.min(1.5);
            if gl > cap {
                goal = [goal[0] / gl * cap, goal[1] / gl * cap];
            }
            self.strain.step(goal, 90.0, 4.0 + 6.0 / (0.5 + cfg.jelly), h);

            self.center.step(lean, 40.0, 5.0, h);
            let breath = 0.006 * (t * 1.1).sin();
            self.size.step(radius_goal * (1.0 + 0.1 * self.energy) * swell + breath, 140.0, 9.0, h);
            for (m, s) in self.modes.iter_mut().enumerate() {
                let k = 120.0 + 60.0 * m as f32;
                s.step(shape[m], k, wobble_c, h);
                s.x = s.x.clamp(-0.12, 0.12);
            }
            let c = [self.body[0] + self.center.x[0], self.body[1] + self.center.x[1]];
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
            if !self.drops.is_empty() {
                let tilt = if cfg.child_follow { drop_tilt } else { [0.0; 2] };
                self.drops_substep(&cfg, aspect, h, pointer, pointer_g, tilt);
            }
        }
        // Slow drift of the wobble phases keeps the rim alive.
        for (m, p) in self.phases.iter_mut().enumerate() {
            *p += dt * (0.3 + 0.17 * m as f32);
        }

        // Hitting a wall makes it jiggle, and a hard hit splashes drops back off the wall.
        if impact > 0.05 {
            self.ring((impact * 0.5).min(0.6) * cfg.jelly, false);
            let hit = (impact / 2.5).min(1.0);
            if cfg.eject_on && cfg.eject_impact && self.eject_cool <= 0.0 && hit > cfg.eject_threshold {
                self.eject(&cfg, impact_n, 1.8, 0.6 + impact * 0.5, eject_count(hit, &cfg));
                self.eject_cool = 0.25;
            }
        }
        self.drops_settle(&cfg, dt);

        let center = [self.body[0] + self.center.x[0], self.body[1] + self.center.x[1]];
        let r = self.size.x;
        let mut lobes = [[0.0; 3]; GPU_LOBES];
        for (i, l) in self.lobes.iter().enumerate() {
            lobes[i] = [l.pos.x[0], l.pos.x[1], l.radius.x.max(0.0)];
        }
        // The bulge toward the pull: tucked inside the body when the pull is weak, swelling
        // past the rim as it grows, so the drop turns into a teardrop leaning at what pulls it.
        let sv = self.strain.x;
        let sl = (sv[0] * sv[0] + sv[1] * sv[1]).sqrt();
        if sl > 1e-4 {
            let m = (sl / 0.14).min(1.2);
            let dir = [sv[0] / sl, sv[1] / sl];
            let reach = r * (0.42 + 0.4 * m);
            lobes[LOBES] = [center[0] + dir[0] * reach, center[1] + dir[1] * reach, r * (0.26 + 0.26 * m)];
        }

        let mut modes = [0.0; MODES];
        let mut phases = self.phases;
        for m in 0..MODES {
            // A permanent small ripple plus whatever the kicks left ringing.
            modes[m] = self.modes[m].x + 0.006 * (t * (0.8 + m as f32 * 0.37) + m as f32).sin();
        }
        // Stretch into an ellipse along the pull and along the path: added to mode 2
        // (cos(2a + phase) peaks at a = α when phase = -2α).
        let speed = (self.vel[0] * self.vel[0] + self.vel[1] * self.vel[1]).sqrt();
        let along_path = (speed * 0.05).min(0.06) * cfg.deform.min(2.0);
        let along_pull = sl * 0.55;
        let mut re = modes[0] * phases[0].cos();
        let mut im = modes[0] * phases[0].sin();
        if along_path > 1e-4 {
            let a = self.vel[1].atan2(self.vel[0]);
            re += along_path * (-2.0 * a).cos();
            im += along_path * (-2.0 * a).sin();
        }
        if along_pull > 1e-4 {
            let a = sv[1].atan2(sv[0]);
            re += along_pull * (-2.0 * a).cos();
            im += along_pull * (-2.0 * a).sin();
        }
        modes[0] = (re * re + im * im).sqrt().min(0.2);
        phases[0] = im.atan2(re);
        let glow = (self.energy + cfg.audio_shine * (0.8 * treble + 0.2 * bass)).min(2.5);
        // Drops blend in softly (gooey bridges) when they fuse, or while pinching off / flowing
        // home; with fusing off they stay crisp marbles.
        let mut drops = [[0.0; 4]; MAX_DROPS];
        for (slot, d) in drops.iter_mut().zip(&self.drops) {
            let gooey = cfg.fuse || d.state != DropState::Free || d.age < COOLDOWN;
            let k = if gooey { 0.85 * d.r.x.min(r) } else { 0.12 * d.r.x };
            *slot = [d.pos[0], d.pos[1], d.r.x, k];
        }
        Pose { center, radius: r, lobes, modes, phases, energy: self.energy, glow, drops }
    }
}
