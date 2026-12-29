//! Escarpa. Parent-local coordinates are right, forward, up.
use super::Vec3;
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 22;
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
mod gallery;
pub(super) use gallery::{demo, showcase};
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
    pub(super) fn add(
        &mut self,
        key: u32,
        p: Vec3,
        eye: Vec3,
        yaw: f32,
        light: [f32; 2],
        mut m: Motion,
    ) {
        let d = (p - eye).length();
        if d > 64. {
            return;
        }
        let i = key as usize % CAP;
        let tr = &mut self.tracks[i];
        if tr.key != Some(key) {
            *tr = Track {
                key: Some(key),
                run: m.run,
                jump: m.jump,
                walk: m.walk,
                time: m.t,
                level: lod(d),
            };
        }
        let a = 1. - (-9. * (m.t - tr.time).clamp(0., 0.1)).exp();
        tr.time = m.t;
        tr.jump += (m.jump - tr.jump) * a;
        m.jump = tr.jump;
        tr.run += (m.run - tr.run) * a;
        m.run = tr.run;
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
    fn pose(&mut self, p: Vec3, yaw: f32, light: [f32; 2], l: usize, m: Motion) {
        use reference::POSES;
        let (s, c) = yaw.sin_cos();
        let root = Basis(V(c, 0., -s), V(-s, 0., -c), V(0., 1., 0.));
        let t = m.t;
        let ram = m.run.max(if m.prep { 0.78 } else { 0. });
        let jump = m.jump * (1. - ram);
        let scream = if m.scream { 1. - ram - jump } else { 0. };
        let stride = m.walk * (1. - ram - jump) * m.phase.sin();
        let size = if m.baby { 0.5 } else { 1. };
        let mut joints = [Vec3::ZERO; N];
        let mut axes = [root; N];
        let facing = root.1;
        let right = root.0;
        let look = if m.look.length() < 5. && m.look.length() > 0.01 {
            -m.look
                .dot(right)
                .atan2(m.look.dot(facing))
                .clamp(-0.55, 0.55)
        } else {
            0.
        };
        let turn = Basis::rotate(0., 0., look * (1. - ram - jump) * (1. - m.walk));
        for i in 0..N {
            let leg = (9..21).contains(&i);
            let pair = if leg && stride < 0. {
                if (i - 9) / 3 % 2 == 0 {
                    i + 3
                } else {
                    i - 3
                }
            } else {
                i
            };
            let q: [f32; 6] = std::array::from_fn(|k| {
                let base = POSES[0][i][k];
                let mut air = POSES[2][i][k];
                if k == 2 {
                    air -= 0.72
                }
                let walk = if leg && k == 0 {
                    base
                } else {
                    POSES[1][pair][k]
                };
                base + (air - base) * jump
                    + (POSES[3][i][k] - base) * ram
                    + (POSES[4][i][k] - base) * scream
                    + (walk - base) * stride.abs() * if leg { 1. } else { 1. - scream }
            });
            let mut v = V(q[0], q[1], q[2]);
            let mut pitch = q[3].to_radians();
            let mut roll = q[4].to_radians();
            let mut yaw = q[5].to_radians();
            let dip = m.dip;
            if i < 9 || i == 21 || leg && (i - 9) % 3 == 0 {
                v.z -= dip * 0.095;
            }
            match i {
                0 => {
                    roll += stride * 0.04;
                    v.z += 0.007 * (t * 2.).sin();
                }
                1 => {
                    v.z += 0.022 * stride;
                    v.y -= 0.09 * m.recoil;
                    pitch += 0.08 * m.milk;
                }
                2 => pitch -= 0.08 * (t * 6.).sin().abs() * ((t * 0.75).sin().max(0.) + m.milk),
                5 | 6 => roll += 0.18 * (t * 5. + i as f32).sin() * (0.3 + m.walk),
                7 | 8 => {
                    v = joints[1];
                    pitch = axes[1].1.z.asin();
                    roll = 0.;
                    yaw = 0.;
                }
                9..=20 => {
                    let diagonal = matches!((i - 9) / 3, 0 | 3);
                    match (i - 9) % 3 {
                        1 => v.z -= dip * 0.05,
                        2 => {
                            let lift =
                                (m.phase.cos() * if diagonal { 1. } else { -1. }).max(0.) * m.walk;
                            let ground = 0.09375 + 0.07 * lift;
                            // Front hooves settle first as the airborne blend fades.
                            let air = if i < 15 {
                                (jump * 1.5 - 0.5).max(0.)
                            } else {
                                jump
                            };
                            v.z = ground + (v.z - ground).max(0.) * air;
                            pitch *= air;
                            if i == 11 && m.prep {
                                v.y += 0.1 * (t * 15.).sin();
                                v.z += 0.06 * (t * 15.).cos().max(0.);
                            }
                        }
                        _ => {}
                    }
                }
                21 => roll += 0.3 * (t * 5.).sin(),
                _ => {}
            }
            if (2..=6).contains(&i) {
                let local = V(q[0], q[1], q[2]);
                let base = V(0., 0.62, 1.04);
                let target = base
                    + (V(0., 0.58, 1.14) - base) * jump
                    + (V(0., 0.7, 0.74) - base) * ram
                    + (V(0., 0.6, 1.08) - base) * scream;
                v = joints[1] + turn.map((local - target) * if m.baby { 1.18 } else { 1. });
            }
            joints[i] = v;
            let b = Basis::rotate(pitch, roll, yaw);
            axes[i] = if (1..=8).contains(&i) {
                turn.chain(b)
            } else {
                b
            };
        }
        for i in 0..N {
            if matches!(i, 7 | 8) && !m.scream
                || matches!(i, 3 | 4) && m.horns & (1 << (i - 3)) == 0
            {
                continue;
            }
            let mut b = axes[i];
            if (9..21).contains(&i) && (i - 9) % 3 != 2 {
                b.2 = (joints[i] - joints[i + 1]) * if (i - 9) % 3 == 0 { 3.2 } else { 4. };
                b.1 = b.2.cross(b.0).normalized();
            }
            let scale = size
                * if m.baby {
                    match i {
                        1 | 5..=8 => 1.18,
                        2 => 0.8,
                        3 | 4 => 0.6,
                        _ => 1.,
                    }
                } else {
                    1.
                };
            self.put(
                l,
                i,
                p + root.map(joints[i] * size),
                root.chain(Basis(b.0 * scale, b.1 * scale, b.2 * scale)),
                light,
                p.y,
            );
        }
    }
}
#[derive(Clone, Default)]
struct Track {
    key: Option<u32>,
    time: f32,
    run: f32,
    jump: f32,
    walk: f32,
    level: usize,
}
#[derive(Clone, Copy, Default)]
pub(super) struct Motion {
    pub t: f32,
    pub phase: f32,
    pub walk: f32,
    pub run: f32,
    pub jump: f32,
    pub dip: f32,
    pub recoil: f32,
    pub baby: bool,
    pub prep: bool,
    pub horns: u8,
    pub scream: bool,
    pub milk: f32,
    pub look: Vec3,
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[test]
fn goat_lods() {
    for l in 0..3 {
        let mesh = sculpt::build(l);
        let n = |i: usize| mesh.spans[i].len() / 3;
        let all = mesh.indices.len() / 3;
        assert!(mesh.spans.iter().all(|r| !r.is_empty()));
        println!(
            "ESCARPA {l} {} {} {}",
            all - n(7) - n(8),
            all,
            all - n(7) - n(8) - n(4)
        );
    }
    let mut f = Frame::default();
    for (d, l) in [(5., 0), (10.9, 0), (12., 1), (21., 2), (20.1, 2), (16., 1)] {
        for mask in 0..4 {
            f.clear();
            f.add(
                1,
                Vec3::ZERO,
                V(d, 0., 0.),
                0.,
                [1., 0.],
                Motion {
                    horns: mask,
                    scream: mask == 3,
                    ..Default::default()
                },
            );
            assert_eq!(f.counts[l][0], 1);
            for i in 3..5 {
                assert_eq!(f.counts[l][i], (mask as usize >> (i - 3)) & 1)
            }
            assert_eq!(f.counts[l][7], (mask == 3) as usize);
        }
    }
}
#[test]
fn goat_stride_landing_and_kid() {
    let mut f = Frame::default();
    for sign in [-1., 1.] {
        f.clear();
        f.pose(
            Vec3::ZERO,
            0.,
            [1., 0.],
            0,
            Motion {
                phase: sign * std::f32::consts::FRAC_PI_2,
                walk: 1.,
                ..Default::default()
            },
        );
        for (i, side) in [(11, 1.), (14, -1.), (17, -1.), (20, 1.)] {
            assert!((-f.items[i * CAP].origin[2] - reference::POSES[0][i][1]) * side * sign > 0.03);
        }
    }
    for step in 0..=100 {
        f.clear();
        f.pose(
            Vec3::ZERO,
            0.,
            [1., 0.],
            0,
            Motion {
                baby: true,
                horns: 3,
                jump: step as f32 / 100.,
                ..Default::default()
            },
        );
        for i in [11, 14, 17, 20] {
            assert!(f.items[i * CAP].origin[1] >= 0.5 * 0.09375);
        }
        for (i, scale) in [(1, 0.59), (2, 0.4), (3, 0.3)] {
            let x = f.items[i * CAP].basis[0];
            assert!((V(x[0], x[1], x[2]).length() - scale).abs() < 1e-5);
        }
    }
}
