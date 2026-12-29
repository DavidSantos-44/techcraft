//! Marfim. Parent-local coordinates are right, forward, up.
use super::Vec3;
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 25;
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
use std::f32::consts::{PI, TAU};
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
use crate::mobs::{Mob, MobKind, MobState};
const CAP: usize = 256;
pub(super) fn variant(kind: MobKind) -> Option<usize> {
    Some(match kind {
        MobKind::Skeleton => 0,
        MobKind::WitherSkeleton => 1,
        MobKind::Stray => 2,
        MobKind::Bogged => 3,
        _ => return None,
    })
}
#[derive(Clone, Copy, Default)]
struct Motion {
    v: usize,
    riding:bool,
    armor: [u8; 4],
    shorn: bool,
    time: f32,
    walk: f32,
    phase: f32,
    aim: f32,
    draw: f32,
    recoil: f32,
    strike: f32,
    hit: f32,
    fall: f32,
    pitch: f32,
}
fn smooth(t: f32) -> f32 {
    let u = t.clamp(0., 1.);
    u * u * (3. - 2. * u)
}
fn rot(x: f32, y: f32, z: f32) -> Basis {
    Basis::rotate(x.to_radians(), y.to_radians(), z.to_radians())
}
impl Joint {
    fn at(self, p: Vec3) -> Vec3 {
        self.offset + self.axes.map(p)
    }
}
fn show(i: usize, l: usize, m: Motion) -> bool {
    match i {
        12 | 15 => m.v != 1,
        13 => m.v != 1 && m.aim > 0.6 && m.recoil == 0. && m.draw > 0.,
        14 => m.v == 1,
        16 | 22 => m.v == 2 && l < 2,
        17 | 23 => m.v == 3 && l < 2,
        24 => m.v == 3 && l < 2 && !m.shorn,
        18..=21 => m.armor[i - 18] != 0,
        _ => true,
    }
}
// The nock and the pulling hand use the same displacement as the string shader.
fn nock(draw: f32) -> Vec3 {
    V(0.234 * draw, -0.203 - 0.345 * draw, 0.105 * draw)
}
fn pose(pos: Vec3, yaw: f32, m: Motion) -> [Joint; N] {
    let t = m.time;
    let aim = m.aim;
    let step = m.phase.sin() * m.walk;
    let roll = (t * 1.9).sin();
    let up = V(0., 0., 0.92 - 0.026 * m.walk * (1. - step.abs()));
    let mut a = [Joint {
        offset: up,
        axes: rot(0., 0., 0.),
    }; N];
    let chest = Joint {
        offset: up + V(0., 0., 0.08),
        axes: rot(roll - 5. * m.walk, 0., -16. * aim + 21. * m.strike),
    };
    a[1] = chest;
    a[2] = Joint {
        offset: chest.at(V(0., 0.01 * aim, 0.47)),
        axes: rot(
            3. * step + aim * m.pitch,
            0.,
            -4. * aim + (1. - aim) * 12. * (0.84 * t).sin(),
        ),
    };
    a[3] = Joint {
        offset: a[2].at(V(0., -0.04, 0.02)),
        axes: a[2]
            .axes
            .chain(rot(-12. * smooth(((t * 1.61).sin() - 0.69) / 0.31), 0., 0.)),
    };
    for k in 0..2 {
        let s = if k == 0 { -1. } else { 1. };
        let arm = 4 + 2 * k;
        let leg = 8 + 2 * k;
        let swing = step * s;
        let slash = if s > 0. { m.strike } else { 0. };
        let raise = if s < 0. { 88. } else { 62. };
        a[arm] = Joint {
            offset: chest.at(V(0.31 * s, 0., 0.42)),
            axes: rot(
                (24. * swing + 2. * roll) * (1. - aim) + raise * aim + slash * 112.,
                -4. * s * (1. - aim),
                0.,
            ),
        };
        a[arm + 1] = Joint {
            offset: a[arm].at(V(0., 0., -0.34)),
            axes: rot(
                (6. + 22. * swing + 6. * swing.abs()) * (1. - aim) + aim * 90. + slash * 132.,
                -3. * s * (1. - aim),
                0.,
            ),
        };
        a[leg] = Joint {
            offset: up + V(0.13 * s, -s * 0.02 * aim, -0.02),
            axes: rot(-25. * swing - 15. * s * aim, 2. * s, 0.),
        };
        if m.riding{a[leg].axes=rot(72.,-33.*s,0.);}
        let knee = a[leg].at(V(0., 0., -0.44));
        let angle = -6. * swing - 32. * swing.max(0.) + 7. * s * aim;
        let mut shin = rot(angle, 0., 0.);
        let edge = if angle > 0. { -0.0625 } else { 0.1875 };
        let lift = (m.phase.cos() * s).max(0.) * m.walk * 0.11;
        shin.2 = shin.2 * ((knee.z + edge * shin.1.z - lift) / (0.46 * shin.2.z)).clamp(0.77, 1.2);
        a[leg + 1] = Joint {
            offset: knee,
            axes: shin,
        };
        if m.riding{a[leg+1].axes=rot(0.,0.,0.);}
        a[20 + k] = a[leg];
    }
    let grip = a[5].at(V(0., 0., -0.337));
    a[12] = Joint {
        offset: grip,
        axes: rot(-9. * step + m.pitch * aim, 0., 180. * (1. - aim)),
    };
    let notch = nock(m.draw);
    let pull = a[12].at(notch);
    let target = a[12].at(nock(m.draw.max(m.recoil))) + V(0., -0.085 * m.recoil, 0.024 * m.recoil);
    if aim > 0. {
        let elbow = a[7].offset;
        let hand = a[7].at(V(0., 0., -0.337));
        let wrist = hand + (target - hand) * smooth((aim - 0.35) / 0.65);
        let z = (elbow - wrist) * (1. / 0.337);
        let x = V(0., 0., 1.).cross(z).normalized();
        if x.length() > 0.1 {
            a[7].axes = Basis(x, z.normalized().cross(x), z);
        }
    }
    let arrow_axis = (grip - pull).normalized();
    let right = arrow_axis.cross(a[12].axes.2).normalized();
    a[13] = Joint {
        offset: pull + arrow_axis * 0.44,
        axes: Basis(right, arrow_axis, right.cross(arrow_axis)),
    };
    a[14] = Joint {
        offset: a[7].at(V(0., 0., -0.337)),
        axes: rot(-145. + m.strike * 164. + step * 14., 0., 0.),
    };
    a[15] = Joint {
        offset: chest.at(V(0.1, -0.3, 0.28)),
        axes: chest.axes.chain(rot(0., 18., -14.)),
    };
    for (i, parent) in [
        (16, 1),
        (17, 1),
        (18, 2),
        (19, 1),
        (22, 2),
        (23, 2),
        (24, 2),
    ] {
        a[i] = a[parent];
    }
    let scale = if m.v == 1 { 1.18 } else { 1. };
    let base = facing(yaw);
    for (i, q) in a.iter_mut().enumerate() {
        if m.fall > 0. {
            let angle = i as f32 * 2.4;
            let f = m.fall;
            q.offset = q.offset + V(angle.cos(), angle.sin(), 0.) * (0.49 * f);
            q.offset.z = (q.offset.z - 2.9 * f * f).max(if i == 2 { 0.235 } else { 0.07 });
            q.axes = q
                .axes
                .chain(Basis::rotate(f * 4., angle.sin() * f, angle.cos() * f));
        }
        q.offset = pos + base.map(q.offset * scale);
        let b = base.chain(q.axes);
        let sz = scale * (1. - smooth((m.fall - 0.68) / 0.32));
        q.axes = Basis(b.0 * sz, b.1 * sz, b.2 * sz);
    }
    a
}
#[derive(Default, Clone, Copy)]
struct Track {
    id: Option<u64>,
    last: f32,
    cool: f32,
    release: f32,
    aim: f32,
}
impl Track {
    fn sample(&mut self, h: &Mob, eye: Vec3, t: f32, v: usize) -> (f32, Motion) {
        let delta = eye - h.pos - V(0., 1.55, 0.);
        let chase = matches!(h.state, MobState::Chase);
        let target = v != 1 && chase && delta.length() <= 16. && h.shoot_cooldown < 1.;
        let initial = self.id != Some(h.id) || t < self.last || t - self.last > 1.;
        if initial {
            *self = Self {
                id: Some(h.id),
                last: t,
                cool: h.shoot_cooldown,
                release: -5.,
                aim: target as u8 as f32,
            };
        }
        if h.shoot_cooldown > 1. && self.cool < h.shoot_cooldown {
            self.release = t;
        }
        let dt = t - self.last;
        self.last = t;
        self.cool = h.shoot_cooldown;
        let recoil = 1. - smooth((t - self.release) / 0.22);
        self.aim +=
            ((if target || recoil > 0. { 1. } else { 0. }) - self.aim).clamp(-dt * 4., dt * 4.);
        let aim = smooth(self.aim);
        let yaw = h.yaw + (((-delta.x).atan2(-delta.z) - h.yaw + PI).rem_euclid(TAU) - PI) * aim;
        let strike = if v == 1 {
            let u = 1. - h.attack_cooldown.clamp(0., 1.);
            smooth(u / 0.14) * (1. - smooth((u - 0.14) / 0.24))
        } else {
            0.
        };
        (
            yaw,
            Motion {
                v,
                time: h.age,
                walk: (h.vel.x.hypot(h.vel.z) / 2.).min(1.) * (1. - aim),
                phase: h.walk_phase,
                aim,
                draw: aim * smooth((0.95 - h.shoot_cooldown) / 0.85),
                recoil,
                strike,
                pitch: delta
                    .y
                    .atan2(delta.x.hypot(delta.z))
                    .to_degrees()
                    .clamp(-32., 32.),
                hit: (h.hurt_timer / 0.35).clamp(0., 1.),
                shorn: h.bogged_sheared(),
                ..Default::default()
            },
        )
    }
}
#[derive(Clone, Copy)]
struct Fall {
    v: usize,
    pos: Vec3,
    yaw: f32,
    t: f32,
}
pub(super) struct Frame {
    items: Vec<Instance>,
    counts: [[usize; N]; 3],
    tracks: [Track; CAP],
    falls: [Option<Fall>; 16],
    next: usize,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            items: vec![Instance::zeroed(); 3 * N * CAP],
            counts: [[0; N]; 3],
            tracks: [Track::default(); CAP],
            falls: [None; 16],
            next: 0,
        }
    }
}
impl Frame {
    pub(super) fn clear(&mut self) {
        self.counts = [[0; N]; 3];
    }
    pub(super) fn reset(&mut self) {
        self.clear();
        self.falls.fill(None);
        self.tracks.fill(Track::default());
    }
    pub(super) fn die(&mut self, v: usize, pos: Vec3, yaw: f32, t: f32) {
        self.falls[self.next] = Some(Fall { v, pos, yaw, t });
        self.next = (self.next + 1) % 16;
    }
    pub(super) fn deaths(&mut self, eye: Vec3, t: f32) {
        for i in 0..16 {
            if let Some(f) = self.falls[i] {
                let fall = (t - f.t) / 0.86;
                if !(0. ..1.).contains(&fall) {
                    self.falls[i] = None;
                    continue;
                }
                self.pack(
                    lod((eye - f.pos).length()),
                    f.pos,
                    f.yaw,
                    Motion {
                        v: f.v,
                        fall,
                        time: t,
                        ..Default::default()
                    },
                    [1., 0.],
                );
            }
        }
    }
    pub(super) fn add(&mut self, h: &Mob, eye: Vec3, t: f32, light: [f32; 2]) -> bool {
        let Some(v) = variant(h.kind) else {
            return false;
        };
        let start = (h.id.wrapping_mul(11400714819323198485) >> 56) as usize;
        let idx = (0..CAP)
            .map(|i| (i + start) % CAP)
            .find(|&i| {
                self.tracks[i].id == Some(h.id)
                    || self.tracks[i].id.is_none()
                    || t - self.tracks[i].last > 1.
            })
            .unwrap_or(start);
        let (yaw, mut m) = self.tracks[idx].sample(h, eye, t, v);
        if crate::horse::mounted(h.id){m.riding=true;m.armor[0]=2;}
        self.pack(lod((h.pos - eye).length()), h.pos, yaw, m, light)
    }
    fn pack(&mut self, l: usize, pos: Vec3, yaw: f32, m: Motion, light: [f32; 2]) -> bool {
        if self.counts[l][0] >= CAP {
            return false;
        }
        for (i, p) in pose(pos, yaw, m).into_iter().enumerate() {
            if !show(i, l, m) {
                continue;
            }
            let n = &mut self.counts[l][i];
            let armor = if (18..22).contains(&i) {
                m.armor[i - 18]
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
                style: [
                    m.v as f32,
                    armor as f32,
                    m.hit,
                    m.draw + 0.046 * m.recoil * (m.recoil * 23.).sin(),
                ],
            };
            *n += 1;
        }
        true
    }
    pub(super) fn gallery(&mut self, eye: Vec3, t: f32) {
        for i in 0..9 {
            let pos = if i < 4 {
                V(4.25 + i as f32 * 2.5, 141., 6.)
            } else {
                V(3. + (i - 4) as f32 * 2.5, 141., 0.)
            };
            let cycle = (t * 0.38).fract();
            let aim = if i == 0 {
                smooth((cycle - 0.16) / 0.21) * (1. - smooth((cycle - 0.78) / 0.21))
            } else {
                0.
            };
            let m = Motion {
                v: if i < 4 { i } else { 0 },
                time: t + i as f32,
                armor: [i.saturating_sub(3) as u8; 4],
                aim,
                draw: if cycle < 0.72 {
                    aim * smooth((cycle - 0.36) / 0.34)
                } else {
                    0.
                },
                recoil: if cycle >= 0.72 {
                    1. - smooth((cycle - 0.72) / 0.1)
                } else {
                    0.
                },
                strike: if i == 1 {
                    smooth((cycle - 0.35) / 0.25) * (1. - smooth((cycle - 0.6) / 0.15))
                } else {
                    0.
                },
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
    fn malhas_e_limites() {
        assert_eq!([23.99, 24., 48., 48.01].map(lod), [0, 1, 1, 2]);
        for (l, tris) in [22376, 2670, 554].into_iter().enumerate() {
            let mesh = sculpt::build(l);
            assert_eq!(mesh.indices.len(), tris * 3);
            assert_eq!(mesh.spans.len(), N);
            for (i, span) in mesh.spans.iter().enumerate() {
                assert_eq!(span.is_empty(), l == 2 && matches!(i, 16 | 17 | 22..=24));
            }
        }
    }

    #[test]
    fn equipamento_e_tosa_independentes() {
        for v in 0..4 {
            let m = Motion {
                v,
                armor: [0, 3, 2, 0],
                ..Default::default()
            };
            let mut f = Frame::default();
            assert!(f.pack(0, Vec3::ZERO, 0., m, [1., 0.]));
            let c = f.counts[0];
            assert_eq!(&c[18..22], &[0, 1, 1, 0]);
            assert_eq!(c[12] > 0, v != 1);
            assert_eq!(c[14] > 0, v == 1);
            assert_eq!(c[22] > 0, v == 2);
            assert_eq!(c[24] > 0, v == 3);
            assert!(!show(24, 0, Motion { shorn: true, ..m }));
        }
    }

    #[test]
    fn flecha_e_maos_acompanham_arco() {
        for draw in [0.2, 0.5, 1.] {
            let m = Motion {
                aim: 1.,
                draw,
                ..Default::default()
            };
            let a = pose(Vec3::ZERO, 0.3, m);
            let wrist = V(0., 0., -0.337);
            assert!((a[5].at(wrist) - a[12].offset).length() < 1e-5);
            assert!((a[7].at(wrist) - a[13].at(V(0., -0.44, 0.))).length() < 1e-5);
            assert!(show(13, 0, m));
            assert!(!show(13, 0, Motion { recoil: 1., ..m }));
        }
    }

    #[test]
    fn recuo_somente_apos_disparo() {
        let mut track = Track::default();
        let mut h = Mob::new(MobKind::Stray, Vec3::ZERO, 5);
        h.state = MobState::Chase;
        for (t, cool, expected) in [
            (0., 0., false),
            (0.1, 0.25, false),
            (0.3, 1.5, true),
            (0.6, 1.2, false),
        ] {
            h.shoot_cooldown = cool;
            assert_eq!(
                track.sample(&h, V(1., 1., 4.), t, 2).1.recoil > 0.,
                expected
            );
        }
    }
}
