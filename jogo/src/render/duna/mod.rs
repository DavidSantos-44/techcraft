//! Duna. Parent-local coordinates are right, forward, up.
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
        key: u64,
        p: Vec3,
        eye: Vec3,
        yaw: f32,
        light: [f32; 2],
        mut m: Motion,
    ) -> bool {
        let d = (p - eye).length();
        if !d.is_finite() || d > 64. {
            return false;
        }
        let i = (key % CAP as u64) as usize;
        let tr = &mut self.tracks[i];
        if tr.key != Some(key) {
            *tr = Track {
                key: Some(key),
                run: m.run,
                walk: m.walk,
                time: m.t,
                level: lod(d),
            };
        }
        let a = 1. - (-9. * (m.t - tr.time).clamp(0., 0.1)).exp();
        tr.time = m.t;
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
        // All entities reserve an entire rig, not partially clipped meshes.
        if self.counts[l][0] >= CAP { return false; }
        self.pose(p, yaw, light, l, m);
        true
    }
    pub(super) fn native_camel(&mut self, m: &crate::mobs::Mob, eye: Vec3, t: f32, light: [f32; 2]) -> bool {
        if m.kind != crate::mobs::MobKind::Camel || !(m.health > 0.) { return false; }
        let motion = Motion { t, phase: m.walk_phase,
            walk: (m.vel.x.hypot(m.vel.z)*0.75).min(1.),
            sit: m.camel_sitting() as u8 as f32,
            run: m.camel_dashing() as u8 as f32,
            saddle: m.mount_saddled(), baby: m.is_juvenile() };
        self.add(m.id, m.pos, eye, m.yaw, light, motion)
    }
    fn pose(&mut self, p: Vec3, yaw: f32, light: [f32; 2], l: usize, m: Motion) {
        use reference::POSES;
        let (s, c) = yaw.sin_cos();
        let root = Basis(V(c, 0., -s), V(-s, 0., -c), V(0., 1., 0.));
        let (t, f) = (m.t, m.phase);
        let size = if m.baby { 0.55 } else { 1. };
        let step = m.walk * (1. - m.sit) * (1. - m.run);
        let stride = f.sin() * step;
        let dash = m.run * (1. - m.sit);
        let ease = |x: f32| x * x * (3. - 2. * x);
        let a = ease((2. * m.sit).min(1.));
        let b = ease((2. * m.sit - 1.).max(0.));
        let mut joints = [Vec3::ZERO; N];
        let mut axes = [root; N];
        for i in 0..N {
            let leg = (7..19).contains(&i);
            let left = leg && (i - 7) / 3 % 2 == 0;
            let pair = if !leg || stride >= 0. {
                i
            } else if left {
                i + 3
            } else {
                i - 3
            };
            let q: [f32; 6] = std::array::from_fn(|k| {
                let base = POSES[0][i][k];
                let mut walk = POSES[3][pair][k];
                if leg && k == 0 {
                    walk = base
                }
                if k == 4 && !leg {
                    walk *= stride.signum()
                }
                base + (POSES[1][i][k] - base) * a
                    + (POSES[2][i][k] - POSES[1][i][k]) * b
                    + (walk - base) * stride.abs()
                    + (POSES[4][i][k] - base) * dash
            });
            let mut p = V(q[0], q[1], q[2]);
            let (mut pitch, mut roll, yaw) =
                (q[3].to_radians(), q[4].to_radians(), q[5].to_radians());
            let swing = 0.012 * (1.7 * t).sin() - 0.03 * stride;
            match i {
                1 => pitch += swing,
                2..=6 => {
                    p.y -= swing * if i == 2 { 0.42 } else { 0.82 };
                    if i == 4 {
                        pitch -= 0.10 * (6. * t).sin().abs() * (0.7 * t).cos().max(0.);
                    }
                    if i >= 5 {
                        roll += 0.19
                            * (t * 8. + i as f32).sin()
                            * (t * 1.2 + i as f32).cos().max(0.).powi(8)
                            + 0.09 * step * (f - 0.55).sin();
                    }
                    if m.baby && i >= 4 {
                        p = joints[3] + (p - joints[3]) * 1.23;
                    }
                }
                7..=18 => match (i - 7) % 3 {
                    1 => p.z = p.z.max(0.105),
                    2 => {
                        let lift = (if left { f.cos() } else { -f.cos() }).max(0.) * step;
                        p.z = 0.125 + 0.11 * lift + dash * (POSES[4][i][2] - 0.125).max(0.);
                        pitch *= dash;
                    }
                    _ => {}
                },
                19 | 20 => {
                    let flick = 0.19 * (f - 0.4).sin() * step
                        + 0.48 * (t * 6.).sin() * (t * 0.9).sin().max(0.).powi(10);
                    roll += flick;
                    if i == 20 {
                        p.x -= 0.34 * flick;
                        roll += flick * 0.5;
                    }
                }
                _ => {}
            }
            joints[i] = p;
            axes[i] = Basis::rotate(pitch, roll, yaw);
        }
        for i in 0..N {
            if i == 21 && (!m.saddle || m.baby) {
                continue;
            }
            let mut basis = axes[i];
            if (7..19).contains(&i) && (i - 7) % 3 != 2 {
                basis.2 = (joints[i] - joints[i + 1]) * 2.;
                basis.1 = basis.2.cross(basis.0).normalized();
            }
            let h = size
                * if m.baby && (3..=6).contains(&i) {
                    1.23
                } else {
                    1.
                };
            self.put(
                l,
                i,
                p + root.map(joints[i] * size),
                root.chain(Basis(basis.0 * h, basis.1 * h, basis.2 * h)),
                light,
                if i == 0 { b } else { p.y },
            );
        }
    }
}
#[derive(Clone, Default)]
struct Track {
    key: Option<u64>,
    time: f32,
    run: f32,
    level: usize,
    walk: f32,
}
#[derive(Clone, Copy, Default)]
pub(super) struct Motion {
    pub t: f32,
    pub phase: f32,
    pub walk: f32,
    pub sit: f32,
    pub run: f32,
    pub saddle: bool,
    pub baby: bool,
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[test]
fn camel_lods() {
    for l in 0..3 {
        let mesh = sculpt::build(l);
        assert_eq!(mesh.spans.len(), N);
        assert!(mesh.spans.iter().all(|r| !r.is_empty()));
        println!(
            "DUNA {l} {} {}",
            mesh.spans[20].end / 3,
            mesh.indices.len() / 3
        );
    }
    let mut frame = Frame::default();
    for (distance, level) in [
        (9., 0),
        (10.8, 0),
        (12., 1),
        (20.8, 1),
        (22., 2),
        (20.1, 2),
        (18., 1),
        (9., 0),
    ] {
        frame.clear();
        frame.add(
            1,
            Vec3::ZERO,
            V(distance, 0., 0.),
            0.,
            [1., 0.],
            Motion {
                baby: true,
                saddle: true,
                ..Default::default()
            },
        );
        assert_eq!(frame.counts[level][0], 1);
        assert_eq!(frame.counts[level][21], 0);
    }
    for n in 0..101 {
        frame.clear();
        frame.pose(
            Vec3::ZERO,
            0.,
            [1., 0.],
            0,
            Motion {
                sit: n as f32 / 100.,
                ..Default::default()
            },
        );
        for i in [9, 12, 15, 18] {
            assert_eq!(frame.items[i * CAP].origin[1], 0.125);
        }
    }
}
#[test]
fn camel_pacing_and_knees() {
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
                saddle: true,
                ..Default::default()
            },
        );
        assert_eq!(f.counts[0][21], 1);
        for (i, side) in [(9, 1.), (12, -1.), (15, 1.), (18, -1.)] {
            let rest = reference::POSES[0][i][1];
            assert!((-f.items[i * CAP].origin[2] - rest) * side * sign > 0.05);
            for j in [i - 2, i - 1] {
                let a = f.items[j * CAP];
                let b = f.items[(j + 1) * CAP];
                for axis in 0..3 {
                    assert!(
                        (a.origin[axis] - a.basis[2][axis] * 0.5 - b.origin[axis]).abs() < 1e-5
                    );
                }
            }
        }
    }
}
