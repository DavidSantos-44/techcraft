//! Limo. Parent-local coordinates are right, forward, up.
use super::Vec3;
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 27;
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
#[derive(Clone, Copy)]
struct Joint {
    axes: Basis,
    offset: Vec3,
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
use std::f32::consts::PI;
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
use crate::mobs::{Mob, MobKind};
const CAP: usize = 256;
pub(super) fn variant(kind: MobKind) -> Option<usize> {
    Some(match kind {
        MobKind::Zombie => 0,
        MobKind::Husk => 1,
        MobKind::Drowned => 2,
        MobKind::ZombieVillager => 3,
        _ => return None,
    })
}
#[derive(Default, Clone, Copy)]
struct Motion {
    v: usize,
    baby: bool,
    swim: bool,
    time: f32,
    walk: f32,
    phase: f32,
    strike: f32,
    hit: f32,
    armor: [u8; 5],
}
fn show(i: usize, m: Motion) -> bool {
    match i {
        10..=15 => m.v == 1,
        16..=19 => m.v == 2,
        20 | 21 => m.v == 3,
        22..=26 => !m.baby && m.armor[i - 22] != 0,
        _ => true,
    }
}
fn joint(offset: Vec3, x: f32, y: f32, z: f32, scale: f32) -> Joint {
    let b = Basis::rotate(x.to_radians(), y.to_radians(), z.to_radians());
    Joint {
        offset,
        axes: Basis(b.0 * scale, b.1 * scale, b.2 * scale),
    }
}
impl Joint {
    fn at(self, p: Vec3) -> Vec3 {
        self.offset + self.axes.map(p)
    }
}
fn pose(pos: Vec3, yaw: f32, m: Motion) -> [Joint; N] {
    let [head, chest, arm, hand, leg, foot] = if m.baby {
        [0.8, 0.55, 0.6, 0.58, 0.5, 0.48]
    } else {
        [1.; 6]
    };
    let speed = if m.baby { 1.65 } else { 1. };
    let t = m.time * speed;
    let breath = (t * 2.45).sin();
    let phase = m.phase * speed;
    let sway = phase.sin() * m.walk;
    let lean = 4. + 5. * m.walk + 9. * m.strike + 1.5 * breath;
    let hip = V(
        0.035 * sway * chest,
        0.06 * m.strike * chest,
        0.38 * leg + 0.4 * foot - 0.018 * sway.abs() * leg,
    );
    let body = joint(hip, -lean, 3. * sway, 0., chest);
    let mut a = [body; N];
    a[0] = joint(
        body.at(V(0., 0., 0.72)),
        -8. - 5. * breath + 14. * (t * 0.69).cos().max(0.).powi(12),
        6. * (t * 1.3).sin(),
        6. * (t * 0.7).cos() - 16. * m.strike,
        head,
    );
    for k in 0..2 {
        let s = k as f32 * 2. - 1.;
        let i = 2 + 2 * k;
        let punch = if k == 1 { m.strike } else { 0. };
        let paddle = if m.swim { 43. * (t * 4.).sin() * s } else { 0. };
        let lift = if m.swim { 18. * (t * 4.).cos() } else { 0. };
        let tremor = (t * 14. + s).sin() * 1.4;
        let angle = 82. + 68. * punch - 9. * sway * s + 4. * (t * 2. + s).sin() + tremor + lift;
        a[i] = joint(
            body.at(V(0.345 * s, -0.015, 0.64)),
            angle,
            0.,
            -s * (4. + 12. * punch + paddle),
            arm,
        );
        a[i + 1] = joint(
            a[i].at(V(0., 0., -0.375)),
            88. + 32. * punch - 6. * sway * s + tremor + lift,
            0.,
            -s * (4. + 6. * punch + paddle),
            hand,
        );
        let j = i + 4;
        let bend = phase.cos().max(-1.) * s;
        a[j] = joint(
            hip + V(0.13 * s * chest, 0., 0.),
            24. * sway * s,
            0.,
            -2. * s,
            leg,
        );
        let knee = a[j].at(V(0.01 * s, 0., -0.38));
        let angle = 14. * sway * s - 23. * bend.max(0.) * m.walk;
        let mut shin = joint(knee, angle, 0., -s, foot);
        let toe = if angle > 0. { -0.094 } else { 0.188 };
        shin.axes.2 = shin.axes.2
            * ((knee.z + toe * shin.axes.1.z - 0.047 * bend.max(0.) * m.walk * foot)
                / (0.4 * shin.axes.2.z));
        a[j + 1] = shin;
    }
    for (i, parent) in [0, 1, 2, 6, 4, 8, 0, 1, 2, 4, 0, 1, 0, 1, 6, 8, 5]
        .into_iter()
        .enumerate()
    {
        a[10 + i] = a[parent];
    }
    let world = facing(yaw);
    for p in &mut a {
        p.offset = pos + world.map(p.offset);
        p.axes = world.chain(p.axes);
    }
    a
}
pub(super) struct Frame {
    items: Vec<Instance>,
    counts: [[usize; N]; 3],
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            items: vec![Instance::zeroed(); 3 * N * CAP],
            counts: [[0; N]; 3],
        }
    }
}
impl Frame {
    pub(super) fn clear(&mut self) {
        self.counts = [[0; N]; 3];
    }
    pub(super) fn add(&mut self, h: &Mob, eye: Vec3, swim: bool, light: [f32; 2]) -> bool {
        let Some(v) = variant(h.kind) else {
            return false;
        };
        let elapsed = crate::mobs::mob_def(h.kind).attack_cooldown_secs - h.attack_cooldown;
        let strike = if h.attack_cooldown > 0. {
            (elapsed * 8.).clamp(0., 1.) * (1. - (elapsed - 0.125) * 4.).clamp(0., 1.)
        } else {
            0.
        };
        self.pack(
            lod((h.pos - eye).length()),
            h.pos,
            h.yaw,
            Motion {
                v,
                baby: h.is_juvenile(),
                swim,
                time: h.age,
                phase: h.walk_phase,
                walk: (h.vel.x.hypot(h.vel.z) / 2.).min(1.),
                strike,
                hit: (h.hurt_timer / 0.35).clamp(0., 1.),
                ..Default::default()
            },
            light,
        )
    }
    #[cfg(feature = "qa-tridente")]
    pub(super) fn last_hand(&self, d: f32) -> Vec3 {
        let l = lod(d);
        let n = self.counts[l][5];
        let p = &self.items[(l * N + 5) * CAP + n - 1];
        let point = std::array::from_fn::<_, 3, _>(|k| p.origin[k] - 0.35 * p.basis[2][k]);
        V(point[0], point[1], point[2])
    }
    fn pack(&mut self, l: usize, pos: Vec3, yaw: f32, m: Motion, light: [f32; 2]) -> bool {
        if self.counts[l][0] >= CAP {
            return false;
        }
        for (i, p) in pose(pos, yaw, m).into_iter().enumerate() {
            if !show(i, m) {
                continue;
            }
            let n = &mut self.counts[l][i];
            let armor = if (22..27).contains(&i) {
                m.armor[i - 22]
            } else {
                0
            };
            self.items[(l * N + i) * CAP + *n] = Instance {
                basis: [
                    row(p.axes.0, i as f32),
                    row(p.axes.1, light[0]),
                    row(p.axes.2, light[1]),
                ],
                origin: row(p.offset, m.time),
                style: [m.v as f32, armor as f32, m.hit, 0.],
            };
            *n += 1;
        }
        true
    }
    pub(super) fn gallery(&mut self, eye: Vec3, t: f32) {
        for i in 0..10usize {
            let pos = V(3. + (i % 5) as f32 * 2.5, 141., if i < 5 { 6. } else { 0. });
            let m = Motion {
                v: if i < 4 { i } else { 0 },
                baby: i == 4,
                armor: [i.saturating_sub(4) as u8; 5],
                time: t + i as f32,
                strike: if i == 0 {
                    (t * 2.).sin().max(0.).powi(12)
                } else {
                    0.
                },
                swim: i == 2,
                ..Default::default()
            };
            self.pack(lod((eye - pos).length()), pos, PI, m, [1., 0.]);
        }
    }
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malhas() {
        assert_eq!([23.9, 24., 48., 49.].map(lod), [0, 1, 1, 2]);
        let mut last = usize::MAX;
        for l in 0..3 {
            let m = sculpt::build(l);
            assert_eq!(m.spans.len(), 27);
            assert!(m.spans.iter().all(|s| !s.is_empty()));
            assert!(m.vertices.iter().any(|v| v.material % 32 == 6));
            let n = m.indices.len() / 3;
            println!(
                "LOD {l} total {n} partes {:?}",
                m.spans.iter().map(|s| s.len() / 3).collect::<Vec<_>>()
            );
            assert!(n < last && n <= 29552);
            last = n;
        }
    }
    #[test]
    fn camadas() {
        for v in 0..4 {
            let m = Motion {
                v,
                armor: [1, 2, 3, 4, 5],
                ..Default::default()
            };
            assert_eq!((0..N).filter(|&i| show(i, m)).count(), [15, 21, 19, 17][v]);
            assert!(!show(26, Motion { baby: true, ..m }));
        }
    }
    #[test]
    fn juntas() {
        for baby in [true, false] {
            for strike in [0., 0.5, 1.] {
                let a = pose(
                    Vec3::ZERO,
                    0.,
                    Motion {
                        baby,
                        strike,
                        ..Default::default()
                    },
                );
                assert!((a[0].axes.0.length() - if baby { 0.8 } else { 1. }).abs() < 1e-5);
                assert!((a[4].at(V(0., 0., -0.375)) - a[5].offset).length() < 1e-5);
                assert!((a[5].offset - a[26].offset).length() < 1e-5);
                assert!(a[7].at(V(0., 0., -0.4)).y.abs() < 1e-5);
            }
        }
    }
}
