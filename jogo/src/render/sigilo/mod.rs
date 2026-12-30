//! Sigilo. Parent-local coordinates are right, forward, up.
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
fn hysteresis(last: usize, d: f32) -> usize {
    match last {
        0 if d < 26. => 0,
        1 if (22. ..50.).contains(&d) => 1,
        2 if d >= 46. => 2,
        _ => lod(d),
    }
}
use crate::mobs::{Mob, MobKind};
mod poses;
use poses::*;
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn ease(x: f32) -> f32 {
    let u = x.clamp(0., 1.);
    u * u * (3. - 2. * u)
}
fn rotation([x, y, z]: [f32; 3]) -> Basis {
    Basis::rotate(x.to_radians(), y.to_radians(), z.to_radians())
}

#[derive(Clone, Copy)]
struct Part {
    l: usize,
    k: usize,
    d: f32,
    data: Instance,
}
fn order(a: &Part, b: &Part) -> std::cmp::Ordering {
    match (a.k >= 11, b.k >= 11) {
        (true, true) => b.d.total_cmp(&a.d),
        _ => (a.k >= 11, a.l, a.k).cmp(&(b.k >= 11, b.l, b.k)),
    }
}
#[derive(Default)]
pub(super) struct Frame {
    parts: Vec<Part>,
    tracks: std::collections::HashMap<u64, (usize, u64)>,
    epoch: u64,
}
impl Frame {
    pub(super) fn reset(&mut self) {
        self.parts.clear();
        self.tracks.clear();
    }
    pub(super) fn clear(&mut self) {
        self.parts.clear();
        self.epoch += 1;
        if self.epoch % 120 == 0 {
            self.tracks.retain(|_, s| self.epoch - s.1 < 120);
        }
    }
    pub(super) fn add(&mut self, m: &Mob, eye: Vec3, inside: bool) {
        let d = (eye - m.pos).length();
        let track = self.tracks.entry(m.id).or_insert((lod(d), self.epoch));
        *track = (hysteresis(track.0, d), self.epoch);
        let l = track.0;
        let base = facing(m.yaw);
        let t = m.age;
        let mut emit = |k: usize, pos: Vec3, b: Basis, scale: f32, opacity: f32| {
            let delta = eye - pos;
            self.parts.push(Part {
                l,
                k,
                d: delta.length(),
                data: Instance {
                    basis: [
                        row(b.0 * scale, 0.),
                        row(b.1 * scale, 0.),
                        row(b.2 * scale, 0.),
                    ],
                    origin: row(pos, 1.),
                    style: [k as f32, t, opacity, inside as u8 as f32],
                },
            });
        };
        if m.kind == MobKind::Evoker {
            let (age, vex) = m.spell_fx.map_or((10., false), |(start, v)| (t - start, v));
            let cast = ease(age / 0.22) * ease((1.25 - age) / 0.36);
            let walk = (m.vel.x * m.vel.x + m.vel.z * m.vel.z).sqrt().min(1.);
            let step = m.walk_phase.sin() * walk;
            let mut p = [m.pos; 8];
            let mut b = [base; 8];
            for i in 0..8 {
                let pose = std::array::from_fn(|a| {
                    let stride = if i < 2 { walk } else { step };
                    let mut v = mix(REST[i][a], WALK[i][a], stride);
                    if i == 0 && a == 1 {
                        v += step * 2.;
                    }
                    mix(v, if vex { SUMMON[i][a] } else { FANGS[i][a] }, cast)
                });
                b[i] = base.chain(rotation(pose));
                let sign = if i < 5 { -1. } else { 1. };
                p[i] = match i {
                    0 => m.pos,
                    1 => m.pos + b[0].map(V(0., 0.01, 1.4)),
                    2 | 5 => m.pos + b[0].map(V(sign * 0.34, 0., 1.3)),
                    3 | 6 => p[i - 1] + b[i - 1].map(V(0., 0., -0.54)),
                    _ => m.pos + base.map(V(sign * 0.13, 0., 0.88)),
                };
                emit(i, p[i], b[i], 1., 1.);
                if cast > 0.001 && (i == 6 || i == 3 && vex) {
                    let hand = p[i] + b[i].map(V(0., 0., -0.23));
                    emit(
                        if i == 3 { 8 } else { 9 },
                        hand,
                        base.chain(Basis::rotate(t * 2., 0., t * sign * 4.)),
                        cast * (1. + 0.1 * (t * 9.).sin()),
                        1.,
                    );
                }
            }
            for &(pos, delay) in m.visible_fangs() {
                let rise = ease((0.32 - delay) / 0.29);
                if rise > 0.001 {
                    for sign in [-1., 1.] {
                        emit(
                            10,
                            pos + base.map(V(sign * 0.14, 0., 0.)),
                            base.chain(Basis::rotate(0., -sign * rise * 0.26, 0.)),
                            rise,
                            1.,
                        );
                    }
                }
            }
        } else {
            let fade = ease(t / 0.42) * ease((m.vex_lifetime() - t) / 0.65);
            if fade <= 0.001 {
                return;
            }
            let hit = (1. - m.attack_cooldown).clamp(0., 0.68);
            let attack = (hit * std::f32::consts::PI / 0.68).sin().powi(2);
            let center = m.pos + V(0., 0.4 + 0.046 * (t * 4.).sin(), 0.) + base.1 * (attack * 0.18);
            let mut p = [center; 6];
            let mut b = [base; 6];
            for i in 0..6 {
                let wing = i == 2 || i == 4;
                let mut pose = std::array::from_fn(|a| {
                    mix(
                        if inside { PHASE[i][a] } else { FLOAT[i][a] },
                        STRIKE[i][a],
                        attack,
                    )
                });
                if wing {
                    pose[2] += if i == 2 { 1. } else { -1. }
                        * (t * 29.).sin()
                        * if inside { 12. } else { 40. };
                }
                if i == 0 && !inside {
                    pose[0] -= m.vel.length().min(6.) * 3.;
                }
                if i == 5 {
                    pose[0] += attack * 85. * (hit * std::f32::consts::PI / 0.68).cos();
                }
                b[i] = base.chain(rotation(pose));
                let sign = if i < 3 { -1. } else { 1. };
                p[i] = match i {
                    0 => center,
                    1 | 3 => center + b[0].map(V(sign * 0.16, 0.02, -0.02)) * fade,
                    2 | 4 => center + b[0].map(V(sign * 0.13, -0.12, 0.04)) * fade,
                    _ => p[3] + b[3].map(V(0., 0., -0.25)) * fade,
                };
                emit(
                    11 + i,
                    p[i],
                    b[i],
                    fade,
                    fade * if wing {
                        0.62
                    } else if i == 5 {
                        1.
                    } else {
                        0.84
                    },
                );
            }
        }
    }
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn magic() {
        let mut m = Mob::new(MobKind::Evoker, Vec3::ZERO, 7);
        m.age = 1.;
        let mut f = Frame::default();
        for (spell, mask) in [
            (None, 0),
            (Some((0.6, true)), 3),
            (Some((0.6, false)), 2),
            (Some((-1., true)), 0),
        ] {
            m.spell_fx = spell;
            f.clear();
            f.add(&m, V(0., 0., 6.), false);
            assert_eq!(
                f.parts.iter().fold(0, |bits, p| bits
                    | match p.k {
                        8 => 1,
                        9 => 2,
                        _ => 0,
                    }),
                mask
            );
        }
    }
    #[test]
    fn flight() {
        let mut m = Mob::new(MobKind::Vex, Vec3::ZERO, 9);
        let mut f = Frame::default();
        let mut sample = |age, cooldown, phase| {
            m.age = age;
            m.attack_cooldown = cooldown;
            f.clear();
            f.add(&m, V(0., 0., 5.), phase);
            f.parts.iter().map(|p| p.data).collect::<Vec<_>>()
        };
        let a = sample(1., 0., false);
        let b = sample(1.05, 0., false);
        assert_ne!(a[2].basis, b[2].basis);
        assert_eq!((a[0].style[2], a[2].style[2]), (0.84, 0.62));
        assert_ne!(a[5].origin, sample(1., 0.66, false)[5].origin);
        assert_ne!(a[0].basis, sample(1., 0., true)[0].basis);
        assert!(sample(100., 0., false).is_empty());
    }
    #[test]
    fn sorted() {
        let mut f = Frame::default();
        for i in 0..150 {
            let mut m = Mob::new(MobKind::Vex, V(0., 0., ((i * 13) % 59) as f32), 2 * i + 1);
            m.age = 1.;
            f.add(&m, Vec3::ZERO, false);
        }
        f.parts.sort_unstable_by(order);
        assert_eq!(f.parts.len(), 900);
        assert!(f.parts.windows(2).all(|p| p[0].d >= p[1].d));
    }
    #[test]
    fn levels() {
        let mut level = 0;
        for (d, n) in [
            (25., 0),
            (27., 1),
            (23., 1),
            (51., 2),
            (47., 2),
            (45., 1),
            (21., 0),
        ] {
            level = hysteresis(level, d);
            assert_eq!(level, n);
        }
        let mut prev = usize::MAX;
        for l in 0..3 {
            let m = sculpt::build(l);
            let tri =
                |r: std::ops::Range<usize>| m.spans[r].iter().map(|v| v.len() / 3).sum::<usize>();
            println!(
                "LOD {l} base {} summon {} fangs {} vex {} tooth {}",
                tri(0..8),
                tri(0..10),
                tri(0..8) + tri(9..10),
                tri(11..17),
                tri(10..11)
            );
            assert!(m.spans.iter().all(|v| !v.is_empty()));
            for mat in [44, 53, 73, 154] {
                assert!(m.vertices.iter().any(|v| v.material == mat));
            }
            assert!(tri(0..17) < prev);
            prev = tri(0..17);
        }
    }
}
