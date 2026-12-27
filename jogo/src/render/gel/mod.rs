//! Gel. Parent-local coordinates are right, forward, up.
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
    style: [f32; 4],
}
fn row(p: Vec3, w: f32) -> [f32; 4] {
    [p.x, p.y, p.z, w]
}
fn lod(d: f32) -> usize {
    if d < 24. {
        0
    } else if d <= 48. {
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
const BUBBLES: usize = 28;
const DROPS: usize = 40;
const SLOTS: usize = CAP * (2 + BUBBLES + DROPS);
fn scale(n: u8) -> f32 {
    n as f32 * 0.5
}
#[derive(Clone, Copy, Debug)]
struct Pose {
    width: f32,
    height: f32,
    inner: f32,
    tall: f32,
    lag: f32,
    pitch: f32,
    turn: f32,
}
impl Pose {
    const BASE: Self = Self::new(1., 1., 1., 1., 0., 0., 0.);
    const FLAT: Self = Self::new(1.28, 0.54, 1.18, 0.66, 0.03, 0., 0.);
    const UP: Self = Self::new(0.8, 1.32, 0.86, 1.18, -0.1, 0., 0.);
    const AIR: Self = Self::new(0.93, 1.10, 0.96, 1.05, -0.05, -4., 3.);
    const fn new(
        width: f32,
        height: f32,
        inner: f32,
        tall: f32,
        lag: f32,
        pitch: f32,
        turn: f32,
    ) -> Self {
        Self {
            width,
            height,
            inner,
            tall,
            lag,
            pitch,
            turn,
        }
    }
    fn mix(self, q: Self, f: f32) -> Self {
        let v = |a: f32, b: f32| a + (b - a) * f;
        Self::new(
            v(self.width, q.width),
            v(self.height, q.height),
            v(self.inner, q.inner),
            v(self.tall, q.tall),
            v(self.lag, q.lag),
            v(self.pitch, q.pitch),
            v(self.turn, q.turn),
        )
    }
}
#[derive(Clone, Copy, Default)]
struct Track {
    id: Option<u64>,
    ground: bool,
    last: f32,
    land: Option<f32>,
    born: Option<Vec3>,
}
fn pose(h: &Mob, state: Track) -> Pose {
    let t = h.age;
    if state.born.is_some() && t < 0.18 {
        return Pose::FLAT.mix(Pose::BASE, t / 0.18);
    }
    if !h.slime.grounded {
        return if h.vel.y > 0. {
            Pose::AIR.mix(Pose::UP, (h.vel.y / 5.).min(1.))
        } else {
            Pose::AIR.mix(Pose::BASE, (-h.vel.y / 7.).min(0.8))
        };
    }
    let height = 1. + 0.04 * (t * 2.5).sin();
    let core = 1. + 0.04 * (t * 2.5 - 0.6).sin();
    let mut p = Pose::new(
        height.sqrt().recip(),
        height,
        core.sqrt().recip(),
        core,
        0.,
        0.,
        0.,
    );
    if let Some(land) = state.land {
        let dt = t - land;
        if dt < 0.65 {
            p = p.mix(Pose::FLAT, (-7. * dt).exp() * (25. * dt).cos());
        }
    }
    let prep = (1. - (h.slime.jump_left as f32 * 0.05 - h.slime.clock) / 0.19).clamp(0., 1.);
    p.mix(Pose::FLAT, prep * prep)
}
#[derive(Clone, Copy)]
struct Burst {
    at: Vec3,
    start: f32,
    size: f32,
}
#[derive(Clone, Copy)]
struct Layer {
    dist: f32,
    l: usize,
    first: u32,
    n: u32,
    burst: bool,
}
pub(super) struct Frame {
    cores: [Vec<Instance>; 3],
    items: Vec<Instance>,
    layers: Vec<Layer>,
    tracks: [Track; CAP],
    bursts: Vec<Burst>,
    force_near: bool,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            cores: std::array::from_fn(|_| Vec::with_capacity(CAP)),
            items: Vec::with_capacity(SLOTS),
            layers: Vec::with_capacity(CAP * 2),
            tracks: [Track::default(); CAP],
            bursts: Vec::with_capacity(CAP),
            force_near: false,
        }
    }
}
fn instance(p: Vec3, b: Basis, w: f32, z: f32, alpha: f32, hit: f32) -> Instance {
    Instance {
        basis: [row(b.0 * w, 0.), row(b.1 * w, 0.), row(b.2 * z, 0.)],
        origin: row(p, 1.),
        style: [alpha, hit, 0., 0.],
    }
}
fn distance(a: &Instance, eye: Vec3) -> f32 {
    (V(a.origin[0], a.origin[1], a.origin[2]) - eye).length()
}
impl Frame {
    pub(super) fn reset(&mut self) {
        self.tracks.fill(Track::default());
        self.bursts.clear();
        for list in &mut self.cores {
            list.clear();
        }
        self.items.clear();
        self.layers.clear();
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
        for list in &mut self.cores {
            list.clear();
        }
        self.items.clear();
        self.layers.clear();
        self.bursts
            .retain(|e| time >= e.start && time - e.start < 0.8);
        for e in &self.bursts {
            let age = time - e.start;
            let first = self.items.len();
            for j in 0..DROPS {
                let u = age / (0.4 + 0.4 * (j * 13 % 40) as f32 / 39.);
                if u >= 1. {
                    continue;
                }
                let a = j as f32 * 2.4;
                let r = 0.32 + u * (0.4 + 0.4 * a.sin().abs());
                let center = e.at
                    + V(
                        a.cos() * r,
                        0.05 + u * (1. - u) * (0.8 + 0.7 * a.cos().abs()),
                        a.sin() * r,
                    ) * e.size;
                let w = e.size * (0.06 - 0.03 * u);
                self.items.push(instance(
                    center,
                    facing(a),
                    w,
                    1.3 * w,
                    0.68 * (1. - u * u),
                    0.,
                ));
            }
            self.items[first..]
                .sort_unstable_by(|a, b| distance(b, eye).total_cmp(&distance(a, eye)));
            self.layers.push(Layer {
                dist: (eye - e.at).length(),
                l: 0,
                first: first as u32,
                n: (self.items.len() - first) as u32,
                burst: true,
            });
        }
    }
    pub(super) fn add(&mut self, h: &Mob, eye: Vec3, time: f32) -> bool {
        if self.cores.iter().map(Vec::len).sum::<usize>() >= CAP {
            return false;
        }
        let size = scale(h.slime.size);
        let slot = self.track(h.id);
        let mut s = self.tracks[slot];
        let grounded = h.slime.grounded;
        if s.id != Some(h.id) || s.last > h.age {
            s = Track {
                id: Some(h.id),
                ground: grounded,
                ..Default::default()
            };
        }
        if s.ground != grounded {
            self.burst(h.pos, time, size);
            if grounded {
                s.land = Some(h.age);
            }
        }
        s.ground = grounded;
        s.last = h.age;
        self.tracks[slot] = s;
        let p = pose(h, s);
        let u = (h.age / 0.45).min(1.);
        let kick = s.born.unwrap_or(Vec3::ZERO) * (u * (1. - u) * 2.);
        let pos = h.pos + kick + V(0., 0.5 * p.height * size, 0.);
        let dist = (pos - eye).length();
        let l = if self.force_near { 0 } else { lod(dist) };
        let b = facing(h.yaw).chain(Basis::rotate(p.pitch.to_radians(), 0., p.turn.to_radians()));
        let first = self.items.len() as u32;
        self.cores[l].push(instance(
            pos + b.2 * (p.lag * size),
            b,
            p.inner * size,
            p.tall * size,
            1.,
            (h.hurt_timer * 2.).min(0.65),
        ));
        self.items
            .push(instance(pos, b, p.width * size, p.height * size, 0.31, 0.));
        if l < 2 {
            for j in 0..BUBBLES {
                let a = j as f32 * 2.39996;
                let (x, y) = a.sin_cos();
                let r = 0.366 / (x.abs().max(y.abs()));
                let z = (h.age * 0.081 + j as f32 * 0.143).rem_euclid(0.72) - 0.36;
                let y = if y > 0. && x.abs() * r < 0.29 { -y } else { y };
                let q = pos + b.map(V(x * r * p.width, y * r * p.width, z * p.height)) * size;
                let w = (0.025 + 0.018 * a.sin().abs()) * size * p.width.min(p.height);
                self.items.push(instance(q, b, w, w, 0.38, 0.));
            }
            self.items[first as usize + 1..]
                .sort_unstable_by(|a, b| distance(b, eye).total_cmp(&distance(a, eye)));
        }
        self.layers.push(Layer {
            dist,
            l,
            first,
            n: if l == 2 { 0 } else { BUBBLES as u32 },
            burst: false,
        });
        true
    }
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::mobs::MobKind;
    #[test]
    fn sizes_and_extremes() {
        assert_eq!([1, 2, 4].map(scale), [0.5, 1., 2.]);
        let mut h = Mob::new_slime(MobKind::Slime, Vec3::ZERO, 3, 2).unwrap();
        h.slime.grounded = true;
        let s = Track::default();
        let p = pose(&h, s);
        assert_eq!((p.width, p.height, p.tall), (1.28, 0.54, 0.66));
        h.slime.grounded = false;
        h.vel.y = 6.;
        let p = pose(&h, s);
        assert_eq!((p.width, p.height, p.lag), (0.8, 1.32, -0.1));
        h.slime.grounded = true;
        h.slime.jump_left = 10;
        for i in 0..90 {
            h.age = i as f32 / 60.;
            let p = pose(
                &h,
                Track {
                    land: Some(0.),
                    ..s
                },
            );
            assert!((0.85..1.2).contains(&(p.width * p.width * p.height)));
        }
    }
    #[test]
    fn division() {
        for size in [4, 2, 1] {
            let mut h = Mob::new_slime(MobKind::Slime, Vec3::ZERO, 101, size).unwrap();
            h.health = 0.;
            let children = h.split_slime(&[]);
            if size == 1 {
                assert!(children.is_empty());
            } else {
                assert!((2..=4).contains(&children.len()));
            }
            let mut frame = Frame::default();
            frame.split(&h, &children, 1.);
            frame.clear(Vec3::ZERO, 1.1);
            assert_eq!(frame.items.len(), 40);
            for child in children {
                assert_eq!(child.slime.size, size / 2);
                let s = frame.track(child.id);
                assert_eq!(pose(&child, frame.tracks[s]).height, 0.54);
            }
        }
    }
    #[test]
    fn levels() {
        assert_eq!([23.9, 24., 48., 49.].map(lod), [0, 1, 1, 2]);
        let mut prev = usize::MAX;
        for l in 0..3 {
            let m = sculpt::build(l);
            let n: Vec<_> = m.spans.iter().map(|r| r.len() / 3).collect();
            let base = n[0] + n[1] + n[2] + if l == 2 { 0 } else { BUBBLES * n[3] };
            println!("Gel {l} {n:?} base {base}");
            assert!(base < prev);
            prev = base;
            if l == 2 {
                assert_eq!(n[1], 12);
                assert_eq!(n[2], 0);
            }
        }
    }
}
