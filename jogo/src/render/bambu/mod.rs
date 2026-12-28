//! Bambu. Parent-local coordinates are right, forward, up.
use super::Vec3;
use bytemuck::{Pod, Zeroable};
mod gpu;
mod ground;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 19;
const V: fn(f32, f32, f32) -> Vec3 = Vec3::new;
#[derive(Clone, Copy)]
struct Basis(Vec3, Vec3, Vec3);
impl Basis {
    fn rotate(pitch: f32, roll: f32, yaw: f32) -> Self {
        let (a, b) = pitch.sin_cos();
        let (c, d) = roll.sin_cos();
        let (e, f) = yaw.sin_cos();
        Self(
            V(d * f, d * e, -c),
            V(a * c * f - b * e, a * c * e + b * f, a * d),
            V(b * c * f + a * e, b * c * e - a * f, b * d),
        )
    }
    fn map(self, p: Vec3) -> Vec3 {
        self.0 * p.x + self.1 * p.y + self.2 * p.z
    }
    fn chain(self, b: Self) -> Self {
        Self(self.map(b.0), self.map(b.1), self.map(b.2))
    }
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    basis: [[f32; 4]; 3],
    origin: [f32; 4],
}
fn row(p: Vec3, w: f32) -> [f32; 4] {
    [p.x, p.y, p.z, w]
}
fn lod(d: f32) -> usize {
    if d < 10.5 {
        0
    } else if d <= 20.5 {
        1
    } else {
        2
    }
}
#[cfg(test)]
mod gallery;
mod reference;
const CAP: usize = 128;
pub(super) struct Frame {
    tracks: Vec<Track>,
    items: Vec<Instance>,
    counts: [[usize; N]; 3],
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            tracks: vec![Track::default(); CAP],
            items: vec![Instance::zeroed(); 3 * N * CAP],
            counts: [[0; N]; 3],
        }
    }
}
impl Frame {
    pub(super) fn clear(&mut self) {
        self.counts = [[0; N]; 3]
    }
    fn put(&mut self, l: usize, i: usize, p: Vec3, b: Basis, light: [f32; 2], color: f32) {
        let n = &mut self.counts[l][i];
        if *n >= CAP {
            return;
        }
        self.items[(l * N + i) * CAP + *n] = Instance {
            basis: [row(b.0, i as f32), row(b.1, light[0]), row(b.2, light[1])],
            origin: row(p, color),
        };
        *n += 1;
    }
    fn add(&mut self, key: u32, p: Vec3, eye: Vec3, yaw: f32, light: [f32; 2], mut m: Motion) {
        let d = (p - eye).length();
        if d > 64. {
            return;
        }
        let i = key as usize % CAP;
        let tr = &mut self.tracks[i];
        if tr.key != Some(key) {
            *tr = Track {
                key: Some(key),
                sit: m.sit,
                sleep: m.sleep,
                walk: m.walk,
                time: m.t,
                level: lod(d),
            };
        }
        let a = 1. - (-9. * (m.t - tr.time).clamp(0., 0.1)).exp();
        tr.time = m.t;
        tr.sit += (m.sit - tr.sit) * a;
        tr.sleep += (m.sleep - tr.sleep) * a * 0.42;
        m.sit = tr.sit;
        m.sleep = tr.sleep;
        tr.walk += (m.walk - tr.walk) * a;
        m.walk = tr.walk;
        tr.level = match tr.level {
            0 if d < 11. => 0,
            1 if (10. ..21.).contains(&d) => 1,
            2 if d >= 20. => 2,
            _ => lod(d),
        };
        let l = tr.level;
        self.pose(p, yaw, light, l, m);
    }
    pub(super) fn panda(&mut self, m: &Mob, eye: Vec3, t: f32, light: [f32; 2], demo: bool) {
        let gene = m.panda_personalidade().to_u8() as usize;
        let (left, next) = m.panda_timers();
        let baby = m.is_juvenile();
        let asleep = gene == 1 && m.panda_held().is_none() && m.panda_sitting();
        let mut motion = Motion {
            t,
            phase: m.walk_phase,
            walk: (m.vel.x.hypot(m.vel.z) / 1.7).min(1.),
            baby,
            gene,
            sit: (m.panda_sitting() && !asleep) as u8 as f32,
            sleep: asleep as u8 as f32,
            roll: m.panda_roll_progress(),
            food: if m
                .panda_held()
                .is_some_and(|s| s.item == crate::panda::ITEM_BAMBU)
            {
                left
            } else {
                0.
            },
            sneeze: if baby {
                (1. - next / 0.55).clamp(0., 1.)
            } else {
                0.
            },
            afraid: gene == 3 && m.state == crate::mobs::MobState::Flee,
        };
        if let Some(station) = slot(m).filter(|_| demo) {
            motion.walk = 0.;
            motion.roll = 0.;
            motion.sleep = 0.;
            motion.sit = 0.;
            motion.food = 0.;
            match station {
                8 | 12 => {
                    motion.sit = 1.;
                    motion.food = 3. - t.rem_euclid(3.);
                }
                9 | 13 => motion.sleep = 1.,
                10 | 14 => motion.roll = (t.rem_euclid(3.) / 1.2).min(1.),
                _ => {}
            }
        }
        self.add(m.id as u32, m.pos, eye, m.yaw, light, motion);
    }
    fn pose(&mut self, p: Vec3, yaw: f32, light: [f32; 2], l: usize, m: Motion) {
        use reference::{FACE, POSES};
        let (s, c) = yaw.sin_cos();
        let root = Basis(V(c, 0., -s), V(-s, 0., -c), V(0., 1., 0.));
        let time = m.t;
        let scale = if m.baby { 0.5 } else { 1. };
        let head_scale = if m.baby { 1.18 } else { 1. };
        let flip = (m.roll * std::f32::consts::PI).sin().max(0.).powi(2);
        let rest = (1. - flip) * m.sleep;
        let sit = (1. - flip - rest) * m.sit;
        let free = 1. - flip - rest - sit;
        let wave = m.walk * free;
        let step = m.phase.sin() * wave;
        let sway = 0.035 * step
            + if m.afraid {
                0.014 * (time * 49.).sin()
            } else {
                0.
            };
        let spin = Basis::rotate(0., std::f32::consts::TAU * (m.roll + 0.5 * rest), 0.);
        let p = p + V(0., ground::offset(m), 0.);
        let mut head = Vec3::ZERO;
        let mut head_axis = root;

        let mut mouth = 0.;
        for i in 0..N {
            let face = &FACE[m.gene];
            if i == 18 && (m.food <= 0. || sit < 0.65) {
                continue;
            }
            if (10..18).contains(&i)
                && (face[i - 9][1] == 0. || l == 2 && matches!(i, 10 | 11 | 16 | 17))
            {
                continue;
            }
            let linked = (10..18).contains(&i);
            let mut q = [0.; 6];
            if linked {
                q = face[i - 9];
            } else {
                let j = i.min(10);
                for (k, r) in q.iter_mut().enumerate() {
                    let base = if i == 2 { face[0][k] } else { POSES[0][j][k] };
                    *r = base * free
                        + sit * POSES[1][j][k]
                        + rest * folded(2, j, k)
                        + flip * folded(3, j, k);
                }
            }
            let mut at = V(q[0], q[1], q[2]);
            let mut pitch = q[3].to_radians();
            let mut roll = q[4].to_radians();
            let mut turn = q[5].to_radians();
            let head_part = matches!(i,1..=4|10..=17);
            let size = if head_part { head_scale } else { 1. };
            match i {
                0 => {
                    at.x += sway;
                    roll += 0.06 * step;
                    at.z += 0.018 * wave * m.phase.cos().abs();
                }
                1 => {
                    at.x += sway * 0.35;
                    pitch += 0.25 * (m.sneeze * 4.6).sin() * m.sneeze;
                    head = at;
                }
                2 => {
                    at = head + (at - head) * head_scale;
                    if m.food > 0. {
                        pitch += 0.115 * (m.food * std::f32::consts::TAU * 2.).sin();
                    }
                    if m.gene == 4 {
                        pitch += 0.05 * (time * 18.).sin();
                    }

                    mouth = pitch;
                }
                3 | 4 => {
                    at = head + (at - head) * head_scale;
                    turn += 0.1 * wave * (m.phase - 0.5).sin()
                        + 0.1 * (time * 1.42 + i as f32).sin().max(0.).powi(18);
                }
                5..=8 => {
                    let side = if i == 5 || i == 8 { 1. } else { -1. };
                    pitch += side * 0.41 * step;
                    at.z += 0.062 * wave * (side * m.phase.cos()).max(0.);
                    at.x += sway * 0.5;
                }
                10..=17 => {
                    at = head + head_axis.map((at - V(0., 0.52, 0.84)) * head_scale);
                    if i < 12 {
                        roll = -turn;
                        turn = 0.;
                    }
                }
                _ => {}
            }
            let mut b = Basis::rotate(pitch, roll, turn);
            if i == 1 {
                head_axis = b;
            }
            if linked {
                b = head_axis.chain(b);
            }
            if i == 0 {
                b.2 = b.2 * (1. + 0.019 * (time * (2. - rest)).sin());
            }
            if i == 18 {
                let length = 0.55 + 0.45 * (m.food * 2.).ceil() / 6.;
                at = at + b.2 * (0.39 * (1. - length));
                b.2 = b.2 * length;
            }
            if matches!(i, 14 | 15) {
                at.z += 0.05 * mouth;
            }
            if matches!(i, 7 | 8) {
                b.2.z *= 1. - sit;
            }
            if i == 0 || i == 9 || (5..=8).contains(&i) {
                // Compress the underside against the support plane.
                let extent = match i {
                    0 => (7.8 * b.1.z.abs() + 2.9 * b.0.z.abs() + 2.7 * b.2.z.abs() + 10.) / 32.,
                    9 => 0.115,
                    _ => {
                        ((if i <= 6 { 20. } else { 19. }) * b.2.z.max(0.) + 6. * b.1.z.abs()) / 32.
                    }
                };
                if extent > at.z && flip < 0.01 {
                    let adjustment = at.z / extent;
                    b.0.z *= adjustment;
                    b.1.z *= adjustment;
                    b.2.z *= adjustment;
                }
            }
            if flip + rest > 0. {
                let pivot = V(0., 0., 0.66);
                let support = 0.66 - 0.24 * (flip + rest);
                at = V(0., 0., support) + spin.map(at - pivot);
                b = spin.chain(b);
            }
            let b = root.chain(b);
            let k = size * scale;
            self.put(
                l,
                i,
                p + root.map(at) * scale,
                Basis(b.0 * k, b.1 * k, b.2 * k),
                light,
                m.gene as f32,
            );
        }
    }
}
// Undo the half turn of the approved rolling pose before applying
// the continuous root rotation. Paired limbs swap sides upside down.
fn folded(pose: usize, j: usize, k: usize) -> f32 {
    let other = match j {
        3 | 5 | 7 => j + 1,
        4 | 6 | 8 => j - 1,
        _ => j,
    };
    let value = reference::POSES[pose][other][k];
    match k {
        0 | 5 => -value,
        2 => 1.08 - value,
        3 if (5..=8).contains(&j) => 180. - value,
        4 if j <= 2 => value - 180.,
        _ => value,
    }
}
use crate::mobs::{Mob, MobKind};
pub(super) const SEED: u64 = 20261229;
pub(super) fn slot(m: &Mob) -> Option<usize> {
    if m.kind == MobKind::Panda && m.farm_kept && (8200..8215).contains(&m.id) {
        Some((m.id - 8200) as usize)
    } else {
        None
    }
}
pub(super) fn showcase(mobs: &mut [Mob]) {
    for m in mobs {
        if let Some(i) = slot(m) {
            m.pos = V(2. + 4. * (i % 4) as f32, 209., 2. + 3. * (i / 4) as f32);
            m.yaw = std::f32::consts::PI;
            m.vel = Vec3::ZERO;
        }
    }
}
#[derive(Default, Clone)]
struct Track {
    key: Option<u32>,
    time: f32,
    sit: f32,
    sleep: f32,
    walk: f32,
    level: usize,
}
#[derive(Default, Clone, Copy)]
struct Motion {
    t: f32,
    phase: f32,
    walk: f32,
    baby: bool,
    gene: usize,
    sit: f32,
    sleep: f32,
    roll: f32,
    food: f32,
    sneeze: f32,
    afraid: bool,
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
