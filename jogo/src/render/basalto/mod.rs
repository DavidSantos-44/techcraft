//! Basalto. Parent-local coordinates are right, forward, up.
use super::Vec3;
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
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
    if d < 16. {
        0
    } else if d <= 36. {
        1
    } else {
        2
    }
}
fn facing(yaw: f32) -> Basis {
    let (s, c) = yaw.sin_cos();
    Basis(V(c, 0., -s), V(-s, 0., -c), V(0., 1., 0.))
}
use crate::mobs::Mob;
const CAP: usize = 256;
const N: usize = 9;
fn scale(size: u8) -> f32 {
    size as f32 * 0.5
}
// Width, height, top, belt, core, feet, spread, pitch, yaw.
#[derive(Clone, Copy)]
struct Pose([f32; 9]);
const CLOSED: Pose = Pose([1., 1., 0.5, 0.5, 0.5, 0.5, 0., 0., 0.]);
const OPEN: Pose = Pose([1., 1., 1.22, 0.98, 0.98, 0.7, 0.1, -3., 2.]);
const AIR: Pose = Pose([0.94, 1.06, 1.18, 0.95, 0.93, 0.72, 0.06, -4., 3.]);
const UP: Pose = Pose([0.86, 1.18, 0.86, 0.72, 0.70, 0.58, 0.03, 0., 0.]);
const FLAT: Pose = Pose([1.24, 0.60, 0.30, 0.30, 0.30, 0.30, 0., 0., 0.]);
impl Pose {
    fn mix(self, b: Self, t: f32) -> Self {
        Self(std::array::from_fn(|i| {
            self.0[i] + (b.0[i] - self.0[i]) * t
        }))
    }
}
#[derive(Default, Clone, Copy)]
struct Track {
    id: Option<u64>,
    ground: bool,
    land: Option<f32>,
    born: Option<Vec3>,
    last: f32,
}
fn pose(h: &Mob, s: Track) -> Pose {
    let t = h.age;
    if s.born.is_some() && t < 0.23 {
        return OPEN.mix(CLOSED, t / 0.23);
    }
    if !h.slime.grounded {
        let v = h.vel.y / crate::slime::jump_velocity(h.kind, h.slime.size);
        return if v > 0.85 {
            UP.mix(FLAT, ((v - 0.85) / 0.15).min(1.))
        } else if v > 0.35 {
            AIR.mix(UP, (v - 0.35) * 2.)
        } else if v > 0. {
            OPEN.mix(AIR, v / 0.35)
        } else {
            OPEN.mix(CLOSED, (-v).min(1.) * 0.9)
        };
    }
    let mut p = CLOSED;
    p.0[2] += 0.01 * (1. + (t * 2.4).sin());
    if let Some(dt) = s.land.map(|a| t - a).filter(|d| (0.0..0.64).contains(d)) {
        p = p.mix(FLAT, (-7. * dt).exp() * (26. * dt).cos());
        p.0[2] += 0.07 * (1. - dt / 0.12).max(0.);
        p.0[3] += 0.03 * (1. - dt / 0.08).max(0.);
    }
    let prep = (1. - (h.slime.jump_left as f32 * 0.05 - h.slime.clock) / 0.19).clamp(0., 1.);
    p.mix(FLAT, prep * prep)
}
#[derive(Clone, Copy)]
struct Burst {
    at: Vec3,
    start: f32,
    size: f32,
}
pub(super) struct Frame {
    items: Vec<Instance>,
    counts: [[usize; N]; 3],
    tracks: [Track; CAP],
    bursts: Vec<Burst>,
    force_near: bool,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            items: vec![Instance::zeroed(); CAP * N * 3],
            counts: [[0; N]; 3],
            tracks: [Track::default(); CAP],
            bursts: Vec::with_capacity(CAP),
            force_near: false,
        }
    }
}
impl Frame {
    pub(super) fn reset(&mut self) {
        self.tracks.fill(Track::default());
        self.bursts.clear();
        self.counts = [[0; N]; 3];
    }
    fn put(
        &mut self,
        l: usize,
        i: usize,
        p: Vec3,
        b: Basis,
        size: [f32; 2],
        light: [f32; 2],
        pulse: f32,
    ) {
        let n = &mut self.counts[l][i];
        if *n == CAP {
            return;
        }
        self.items[(l * N + i) * CAP + *n] = Instance {
            basis: [
                row(b.0 * size[0], i as f32),
                row(b.1 * size[0], light[0]),
                row(b.2 * size[1], light[1]),
            ],
            origin: row(p, pulse),
        };
        *n += 1;
    }
    fn track(&mut self, id: u64) -> usize {
        self.tracks
            .iter()
            .position(|s| s.id == Some(id))
            .or_else(|| self.tracks.iter().position(|s| s.id.is_none()))
            .unwrap_or(id as usize % CAP)
    }
    fn burst(&mut self, at: Vec3, start: f32, size: f32) {
        if self.bursts.len() == CAP {
            self.bursts.swap_remove(0);
        }
        self.bursts.push(Burst { at, start, size });
    }
    pub(super) fn split(&mut self, h: &Mob, children: &[Mob], time: f32) {
        self.burst(h.pos, time, scale(h.slime.size));
        for child in children {
            let i = self.track(child.id);
            let delta = child.pos - h.pos;
            self.tracks[i] = Track {
                id: Some(child.id),
                born: Some(V(delta.x, 0., delta.z)),
                ..Default::default()
            };
        }
    }
    pub(super) fn clear(&mut self, eye: Vec3, time: f32) {
        self.counts = [[0; N]; 3];
        self.bursts
            .retain(|e| (0.0..1.).contains(&(time - e.start)));
        for k in 0..self.bursts.len() {
            let e = self.bursts[k];
            if lod((eye - e.at).length()) == 2 && !self.force_near {
                continue;
            }
            for j in 0..36 {
                let u = (time - e.start) / (0.5 + 0.5 * (j * 13 % 36) as f32 / 35.);
                if u >= 1. {
                    continue;
                }
                let a = j as f32 * 2.4;
                let r = 0.43 + u * 0.53;
                let p = e.at + V(a.cos() * r, u * (0.42 + a.sin().abs()), a.sin() * r) * e.size;
                self.put(
                    0,
                    7,
                    p,
                    facing(a + u),
                    [e.size * 0.45 * (1. - u); 2],
                    [1.; 2],
                    1.,
                );
            }
        }
    }
    pub(super) fn add(&mut self, h: &Mob, eye: Vec3, time: f32, light: [f32; 2]) -> bool {
        let l = if self.force_near {
            0
        } else {
            lod((h.pos - eye).length())
        };
        if self.counts[l][0] == CAP {
            return false;
        }
        let size = scale(h.slime.size);
        let k = self.track(h.id);
        let mut s = self.tracks[k];
        if s.id != Some(h.id) || s.last > h.age {
            s = Track {
                id: Some(h.id),
                ground: h.slime.grounded,
                ..Default::default()
            };
        }
        if s.ground != h.slime.grounded {
            if l < 2 {
                self.burst(h.pos, time, size)
            }
            s.ground = h.slime.grounded;
            s.land = s.ground.then_some(h.age);
        }
        s.last = h.age;
        self.tracks[k] = s;
        let Pose([w, z, top, belt, core, foot, r, pitch, yaw]) = pose(h, s);
        let root = facing(h.yaw);
        let b = root.chain(Basis::rotate(pitch.to_radians(), 0., yaw.to_radians()));
        let mut pos = h.pos;
        if let Some(delta) = s.born.filter(|_| h.age < 0.23) {
            let t = h.age / 0.23;
            pos = pos - delta * (1. - t) + V(0., 0.12 * (t * 3.141593).sin(), 0.);
        }
        for i in 0..if l == 2 { 1 } else { 7 } {
            if i == 6 && r <= 0.001 {
                continue;
            }
            let p = if l == 2 {
                V(0., 0., foot)
            } else {
                match i {
                    0 => V(0., 0., top),
                    1 => V(0., 0., belt),
                    6 => V(0., 0., core),
                    _ => V(
                        if i % 2 == 0 { -r } else { r },
                        if i < 4 { r } else { -r },
                        foot,
                    ),
                }
            };
            self.put(
                l,
                i,
                pos + root.map(p * size),
                b,
                [size * w, size * z],
                light,
                0.94 + 0.06 * (time * 2.7).sin(),
            );
        }
        if l < 2 {
            let u = (time * 1.4 + h.id as u16 as f32 * 0.01).fract();
            self.put(
                l,
                8,
                pos + V(0.18 * u.sin(), top + z * 0.5 + 0.4 * u, 0.) * size,
                root,
                [size * 0.72 * (1. - u); 2],
                light,
                1.,
            );
        }
        true
    }
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::mobs::MobKind;
    fn mob(size: u8) -> Mob {
        Mob::new_slime(MobKind::MagmaCube, V(0., 0., 0.), 41, size).unwrap()
    }
    #[test]
    fn sizes_and_split() {
        assert_eq!([1, 2, 4].map(scale), [0.5, 1., 2.]);
        for n in [4, 2, 1] {
            let mut m = mob(n);
            m.health = 0.;
            let kids = m.split_slime(&[]);
            if n == 1 {
                assert!(kids.is_empty())
            } else {
                assert!((2..=4).contains(&kids.len()));
                assert!(kids
                    .iter()
                    .all(|c| c.slime.size == n / 2 && c.kind == m.kind));
            }
        }
    }
    #[test]
    fn motion() {
        let mut f = Frame::default();
        let mut m = mob(2);
        m.slime.grounded = true;
        m.slime.jump_left = 10;
        f.add(&m, m.pos, 0., [1.; 2]);
        assert_eq!(f.counts[0][6], 0);
        m.slime.grounded = false;
        m.vel.y = 0.;
        f.add(&m, m.pos, 0., [1.; 2]);
        assert_eq!(f.counts[0][6], 1);
        assert_eq!(pose(&m, Track::default()).0, OPEN.0);
        m.slime.grounded = true;
        m.slime.jump_left = 0;
        assert!((pose(&m, Track::default()).0[1] - 0.6).abs() < 0.001);
    }
    #[test]
    fn levels() {
        assert_eq!([15., 16., 36., 37.].map(lod), [0, 1, 1, 2]);
        let totals = [0, 1, 2].map(|l| {
            let m = sculpt::build(l);
            if l == 2 {
                assert!(m.spans[1..7].iter().all(|s| s.is_empty()));
            }
            let t = m.spans[..7].iter().map(|s| s.len() / 3).sum::<usize>();
            println!("Basalto {l} closed {} open {t}", t - m.spans[6].len() / 3);
            t
        });
        assert!(totals[0] <= 20882);
        assert!(totals[0] > totals[1] && totals[1] > totals[2]);
    }
}
