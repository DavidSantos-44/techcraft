//! Faisca. Parent-local coordinates are right, forward, up.
use super::Vec3;
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 6;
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
use crate::mobs::{Mob, MobState};
use std::f32::consts::{FRAC_PI_2, TAU};
const CAP: usize = 128;
// Head, flame, rods, orbs, individual sparks/smoke, projected shadow.
const OFF: [usize; 7] = [0, CAP, 2 * CAP, 14 * CAP, 20 * CAP, 110 * CAP, 111 * CAP];
const STRIDE: usize = OFF[N];
const RINGS: [(f32, f32, f32, f32, f32); 3] = [
    (0.4, 1.16, 0., 1., 34.),
    (0.48, 0.87, 45., -1.4, -40.),
    (0.37, 0.58, 22., 1.8, 46.),
];
const ORBS: [[f32; 3]; 3] = [[-0.42, 0.78, 1.30], [0.05, 0.95, 1.05], [0.48, 0.72, 1.42]];
fn rod(i: usize, phase: f32, attack: f32) -> (Vec3, Basis) {
    let (r, h, start, speed, tilt) = RINGS[i / 4];
    let angle = start.to_radians() + phase * speed + (i % 4) as f32 * FRAC_PI_2;
    let (s, c) = angle.sin_cos();
    let r = r * (1. + 0.22 * attack);
    let tangential = tilt * (1. + 0.25 * attack);
    let radial = 14. + 3. * attack;
    let rot = Basis::rotate((-tangential).to_radians(), radial.to_radians(), angle);
    (
        V(c * r, s * r, h + if i < 4 { 0.05 * attack } else { 0. }),
        rot,
    )
}
#[derive(Clone, Copy, Default)]
struct Spin {
    id: Option<u64>,
    last: f32,
    extra: f32,
    heat: f32,
}
pub(super) struct Frame {
    items: Vec<Instance>,
    counts: [[usize; N]; 3],
    spin: [Spin; CAP],
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            items: vec![Instance::zeroed(); STRIDE * 3],
            counts: [[0; N]; 3],
            spin: [Spin::default(); CAP],
        }
    }
}
impl Frame {
    pub(super) fn clear(&mut self) {
        self.counts = [[0; N]; 3];
    }
    pub(super) fn reset(&mut self) {
        self.clear();
        self.spin.fill(Spin::default());
    }
    fn emit(&mut self, l: usize, k: usize, pos: Vec3, b: Basis, scale: f32, alpha: f32, hit: f32) {
        let n = &mut self.counts[l][k];
        if *n >= OFF[k + 1] - OFF[k] {
            return;
        }
        self.items[l * STRIDE + OFF[k] + *n] = Instance {
            basis: [
                row(b.0 * scale, 0.),
                row(b.1 * scale, 0.),
                row(b.2 * scale, 0.),
            ],
            origin: row(pos, 1.),
            style: [k as f32, alpha, hit, 0.],
        };
        *n += 1;
    }
    fn particles(&mut self, l: usize, pos: Vec3, t: f32, heat: f32) {
        if l == 2 {
            return;
        }
        for j in 0..64 {
            let smoke = j >= 48;
            let index = if smoke { j - 48 } else { j };
            let rate = if smoke { 8. } else { 40. };
            let born = (t / (if smoke { 2. } else { 1.2 })
                - index as f32 / (if smoke { 16. } else { 48. }))
            .floor();
            let age = t - born * (if smoke { 2. } else { 1.2 }) - index as f32 / rate;
            let seed = j as f32 * 2.39996 + born * 3.71;
            let life = (if smoke { 1.5 } else { 0.9 }) * (1. + 0.33 * seed.sin());
            if age >= life
                || (l == 1 && j % 2 == 1)
                || (!smoke && (j * 17 % 40) as f32 >= 18. + heat * 22.)
            {
                continue;
            }
            let a = seed + age * 3.;
            let r = 0.33 + 0.16 * (seed * 17.).sin();
            let p = pos + V(a.cos() * r, 0.38 + age * 1.48, a.sin() * r);
            let fade = (1. - age / life).clamp(0., 1.);
            self.emit(
                l,
                4,
                p,
                facing(a),
                if smoke {
                    0.65 + age * 0.52
                } else {
                    0.38 + 0.24 * fade
                },
                if smoke { -0.44 * fade } else { fade.sqrt() },
                0.,
            );
        }
    }
    pub(super) fn add(&mut self, h: &Mob, eye: Vec3, world: &crate::world::World) -> bool {
        let d = (eye - h.pos).length();
        let l = lod(d);
        if self.counts[l][0] >= CAP {
            return false;
        }
        let t = h.age;
        let cd = h.shoot_cooldown;
        let charge = matches!(h.state, MobState::Chase) && d <= 26. && cd < 0.85;
        let desired = if charge {
            ((0.85 - cd) * 3.).min(1.)
        } else {
            ((cd - 1.65) * 3.).clamp(0., 1.)
        };
        let spin = &mut self.spin[h.id as usize % CAP];
        if spin.id != Some(h.id) || t < spin.last {
            *spin = Spin {
                id: Some(h.id),
                last: t,
                extra: 0.,
                heat: desired,
            };
        }
        let dt = t - spin.last;
        spin.heat += (desired - spin.heat) * (dt * 12.).min(1.);
        spin.extra = (spin.extra + dt * spin.heat * 2.4) % (TAU * 5.);
        spin.last = t;
        let heat = spin.heat;
        let phase = t * 1.45 + spin.extra;
        let base = facing(h.yaw);
        let bob = 0.14 * (t * 2.4).sin();
        let pos = h.pos + V(0.027 * (t * 1.8).sin(), bob, 0.);
        let hit = (h.hurt_timer * 2.).clamp(0., 0.8);
        self.emit(
            l,
            0,
            pos + V(0., 1.48, 0.),
            base.chain(Basis::rotate((6. * heat).to_radians(), 0.025 * t.sin(), 0.)),
            1.,
            1.,
            hit,
        );
        self.emit(
            l,
            1,
            pos + V(0., 0.98, 0.),
            base.chain(Basis::rotate(0., 0., 2. * phase)),
            1. + 0.045 * (t * 9.).sin(),
            1.,
            hit,
        );
        for i in 0..12 {
            let (p, b) = rod(i, phase, heat);
            self.emit(l, 2, pos + base.map(p), base.chain(b), 1., 1., hit);
        }
        if charge {
            for [x, y, z] in ORBS {
                self.emit(
                    l,
                    3,
                    pos + base.map(V(x, y, z)),
                    base,
                    desired.max(0.01),
                    1.,
                    0.,
                );
            }
        }
        self.particles(l, h.pos, t + (h.id % 97) as f32 * 0.17, heat);
        let f = h.pos;
        for delta in 0..12 {
            let y = f.y.floor() as i32 - delta;
            if world.is_solid(crate::math::IVec3::new(
                f.x.floor() as i32,
                y,
                f.z.floor() as i32,
            )) {
                let mut axes = facing(0.);
                axes.2 = axes.2 * 0.002;
                self.emit(l, 5, V(f.x, y as f32 + 1.006, f.z), axes, 12., 1., 0.);
                break;
            }
        }
        true
    }
    pub(super) fn shot(&mut self, p: &crate::endgame::Projectile, eye: Vec3) -> bool {
        let l = lod((p.pos - eye).length());
        if self.counts[l][3] + 3 > OFF[4] - OFF[3] {
            return false;
        }
        let yaw = (-p.vel.x).atan2(-p.vel.z);
        let b = facing(yaw);
        let start = p.pos - p.vel * p.age;
        for (i, [x, y, z]) in ORBS.into_iter().enumerate() {
            let delay = i as f32 * 0.115;
            let u = ((p.age - delay) / 0.26).clamp(0., 1.);
            let q = start + b.map(V(x, y, z - 1.22));
            let center = q + (p.pos - q) * u;
            if i > 0 && u >= 1. {
                continue;
            }
            self.emit(l, 3, center, b, 1., 1., 0.);
            if l < 2 && u > 0. {
                for j in 1..=8 >> l {
                    let k = j as f32;
                    let a = k * 2.4 + p.age * 15.;
                    self.emit(
                        l,
                        4,
                        center - p.vel.normalized() * (0.13 + 0.055 * k)
                            + b.map(V(a.sin() * 0.08, 0., a.cos() * 0.08)),
                        b,
                        0.86 - k * 0.06,
                        1. - k * 0.08,
                        0.,
                    );
                }
            }
        }
        true
    }
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{mobs::MobKind, world::World};
    #[test]
    fn geometry() {
        assert_eq!([23.9, 24., 48., 49.].map(lod), [0, 1, 1, 2]);
        let mut prev = usize::MAX;
        for l in 0..3 {
            let m = sculpt::build(l);
            let tri: Vec<_> = m.spans.iter().map(|r| r.len() / 3).collect();
            let idle = tri[0] + tri[1] + 12 * tri[2];
            println!(
                "Faisca {l} {tri:?} base {idle} attack {}",
                idle + 3 * tri[3]
            );
            assert!(idle < prev && tri.iter().all(|&n| n > 0));
            prev = idle;
        }
    }
    #[test]
    fn rings() {
        for heat in [0., 0.5, 1.] {
            for i in 0..12 {
                let (p, b) = rod(i, 0., heat);
                let q = rod(i, 0.01, heat).0;
                let sign = RINGS[i / 4].3.signum();
                assert!((p.x * q.y - p.y * q.x) * sign > 0.);
                assert!((p.x * b.2.y - p.y * b.2.x) * sign > 0.15);
                assert!(p.x * b.2.x + p.y * b.2.y > 0.);
                assert!(p.z - 0.14 - b.2.z * 0.32 > 0.);
                assert!((p.x.hypot(p.y) - RINGS[i / 4].0 * (1. + 0.22 * heat)).abs() < 0.0001);
            }
        }
    }
    #[test]
    fn volley() {
        let mut f = Frame::default();
        let w = World::new(33);
        let pos = V(0., 1., 0.);
        let mut h = Mob::new(MobKind::Blaze, pos, 7);
        h.state = MobState::Chase;
        h.shoot_cooldown = 0.2;
        assert!(f.add(&h, pos, &w));
        assert_eq!(&f.counts[0][..4], &[1, 1, 12, 3]);
        assert!(f.counts[0][4] > 0);
        f.clear();
        h.shoot_cooldown = 2.5;
        f.add(&h, pos, &w);
        assert_eq!(f.counts[0][3], 0);
        let mut p = crate::endgame::Projectile::new(
            crate::endgame::ProjectileKind::BlazeFireball,
            pos,
            V(0., 0., 14.),
            5.,
        );
        for (age, n) in [(0., 3), (0.4, 2), (0.6, 1)] {
            f.clear();
            p.age = age;
            assert!(f.shot(&p, pos));
            assert_eq!(f.counts[0][3], n);
        }
        f.clear();
        f.add(&h, V(0., 1., 60.), &w);
        assert_eq!(f.counts[2][4], 0);
    }
}
