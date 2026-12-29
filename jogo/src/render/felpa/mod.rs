//! Felpa. Parent-local coordinates are right, forward, up.
use super::Vec3;
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 17;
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
    if d < 6.5 {
        0
    } else if d <= 9.5 {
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
                sit: m.sit,
                sleep: m.sleep,
                time: m.t,
                level: lod(d),
            };
        }
        let a = 1. - (-9. * (m.t - tr.time).clamp(0., 0.1)).exp();
        tr.time = m.t;
        tr.sit += (m.sit - tr.sit) * a;
        tr.sleep += (m.sleep - tr.sleep) * a;
        m.sit = tr.sit;
        m.sleep = tr.sleep;
        tr.level = match tr.level {
            0 if d < 7. => 0,
            1 if (6. ..10.).contains(&d) => 1,
            2 if d >= 9. => 2,
            _ => lod(d),
        };
        let l = tr.level;
        // All entities reserve an entire rig, not partially clipped meshes.
        if self.counts[l][0] >= CAP { return false; }
        self.pose(p, yaw, light, l, m);
        true
    }
    pub(super) fn native_cat(&mut self, m: &crate::mobs::Mob, eye: Vec3, t: f32, light: [f32; 2]) -> bool {
        if m.kind != crate::mobs::MobKind::Cat || !(m.health > 0.) { return false; }
        // Ordinary Cat has the legacy black carrier. The separate signed
        // Cat QA atlas/owner and its interactions are not changed.
        let motion = Motion { t: t + (m.id % 43) as f32, phase: m.walk_phase,
            walk: (m.vel.length()*1.6).min(1.), coat: 1,
            baby: m.is_juvenile(), ..Default::default() };
        self.add(m.id, m.pos, eye, m.yaw, light, motion)
    }
    fn pose(&mut self, p: Vec3, yaw: f32, light: [f32; 2], l: usize, m: Motion) {
        use reference::POSES;
        let (s, c) = yaw.sin_cos();
        let root = Basis(V(c, 0., -s), V(-s, 0., -c), V(0., 1., 0.));
        let (t, f) = (m.t, m.phase);
        let h = m.sleep;
        let sit = m.sit * (1. - h);
        let free = 1. - h - sit;
        let w = m.walk * free;
        let step = f.sin() * w;
        let size = if m.baby { 0.52 } else { 1. };
        let hs = if m.baby { 1.24 } else { 1. };
        let lick = sit * ((t * 0.84).sin().max(0.)).powi(30);
        let blink = h > 0.6 || t.rem_euclid(4.83) < 0.13;
        let code = (m.coat as u32 + 16 * m.collar.unwrap_or(0) as u32 + 256 * blink as u32) as f32;
        let mut points = [Vec3::default(); N];
        let mut bases = [Basis::rotate(0., 0., 0.); N];
        for i in 0..N {
            let mut q = [0.; 6];
            for (j, val) in q.iter_mut().enumerate() {
                let a = POSES[0][i][j];
                *val = free * a + sit * POSES[2][i][j] + h * POSES[3][i][j];
            }
            let mut at = V(q[0], q[1], q[2]);
            let mut angle = q[3].to_radians();
            let mut turn = q[5].to_radians();
            let sign = if i % 2 == 0 { -1. } else { 1. };
            let wave = if matches!(i, 4 | 7 | 9 | 11) { 1. } else { -1. };
            let lift = f.cos().max(0.) * w;
            let rise = (wave * f.cos()).max(0.) * w;
            let stride = 0.105 * step.asin() * wave;
            match i {
                0 => {
                    angle += 0.035 * step;
                    at.z += 0.012 * lift - 0.10 * m.hunt;
                }
                1 => {
                    angle -= 0.07 * step + 0.42 * lick + 0.11 * m.hunt;
                    at.z += 0.01 * lift - 0.17 * m.hunt - 0.065 * lick;
                    turn += 0.07 * (t * 1.7).sin() * free;
                }
                2 | 3 => {
                    let origin = V(
                        POSES[0][1][0] * free + POSES[2][1][0] * sit + POSES[3][1][0] * h,
                        0.47 * free + 0.11 * sit + 0.34 * h,
                        0.70 * free + 0.79 * sit + 0.26 * h,
                    );
                    let base = Basis::rotate((-18. * h).to_radians(), 0., (-32. * h).to_radians());
                    let offset = at - origin;
                    at = points[1]
                        + bases[1].map(
                            V(offset.dot(base.0), offset.dot(base.1), offset.dot(base.2)) * hs,
                        );
                    turn +=
                        sign * 0.48 * (t * 2.1 + sign).sin().powi(17) + 0.13 * w * (f - 0.42).sin();
                    angle += 0.13 * w * (f - 0.3).sin() - 0.42 * lick;
                }
                4 | 5 => {
                    angle += 0.49 * step * wave;
                    at.z += 0.06 * rise;
                    if i == 4 {
                        angle += 0.42 * lick;
                        at.z += 0.31 * lick;
                        at.y += 0.075 * lick;
                    }
                }
                6 | 7 => {
                    at.z += 0.032 * rise;
                    angle += 0.49 * step * wave;
                }
                8 | 9 => {
                    at.y += 0.047 * step * wave;
                    at.z += 0.035 * rise;
                    angle += 0.42 * step * wave;
                }
                10 | 11 => {
                    at.y += stride;
                    at.z += 0.072 * rise;
                }
                12..=15 => {
                    let n = (i - 12) as f32;
                    at.x += free * 0.031 * n * (t * 2.3 - 0.55 * n).sin()
                        + w * 0.04 * n * (f - 0.42 * n).sin();
                    at.z += (0.09 - at.z) * m.hunt;
                    at.y -= n * 0.11 * m.hunt;
                }
                16 => {
                    at.z -= 0.14 * m.hunt;
                    at.z += 0.01 * lift;
                }
                _ => {}
            }
            points[i] = at;
            bases[i] = Basis::rotate(angle, if i == 0 { 0.036 * step } else { 0. }, turn);
        }
        // The local tail runs backwards along Y. Each piece ends at the next pivot.
        for i in 12..16 {
            let delta = if i < 15 {
                points[i + 1] - points[i]
            } else {
                bases[i].map(V(0., -0.213, 0.)) + V(0.043 * (t * 4.).sin(), 0., -0.12 * m.hunt)
            };
            let y = delta * (-32. / 7.);
            let axis = if y.normalized().z.abs() > 0.94 {
                V(0., 1., 0.)
            } else {
                V(0., 0., 1.)
            };
            let x = y.cross(axis).normalized();
            bases[i] = Basis(x, y, x.cross(y).normalized());
        }
        for i in 0..N {
            if i == 16 && (h > 0.55 || m.collar.is_none()) {
                continue;
            }
            let mut b = bases[i];
            if i == 0 {
                b.2 = b.2 * (1. + 0.02 * (t * 2.).sin() + 0.004 * (t * 33.).sin());
            }
            if i == 4 || i == 5 {
                let a = if i == 4 { lick } else { 0. };
                b.2 = b.2 * (1. - 0.15 * m.hunt - 0.27 * a);
            }
            if i == 8 || i == 9 {
                b.2 = (points[i] - points[i + 2]) * 4.;
            }
            let b = root.chain(b);
            let factor = size * if (1..=3).contains(&i) { hs } else { 1. };
            self.put(
                l,
                i,
                p + root.map(points[i]) * size,
                Basis(b.0 * factor, b.1 * factor, b.2 * factor),
                light,
                code,
            )
        }
    }
}
#[derive(Clone, Default)]
struct Track {
    key: Option<u64>,
    time: f32,
    sit: f32,
    sleep: f32,
    level: usize,
}
#[derive(Clone, Copy, Default)]
pub(super) struct Motion {
    pub t: f32,
    pub phase: f32,
    pub walk: f32,
    pub sit: f32,
    pub sleep: f32,
    pub hunt: f32,
    pub coat: u8,
    pub collar: Option<u8>,
    pub baby: bool,
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
fn smooth(x: f32) -> f32 {
    let a = x.clamp(0., 1.);
    a * a * (3. - 2. * a)
}
#[test]
fn felpa_geometry() {
    let mut prev = usize::MAX;
    for l in 0..3 {
        let mesh = sculpt::build(l);
        let base = mesh.indices.len() / 3;
        assert!(base < prev);
        prev = base;
        assert!(mesh.spans.iter().all(|s| !s.is_empty()));
        println!(
            "Felpa {l} base {base} sleep {}",
            base - mesh.spans[16].len() / 3
        );
    }
}
#[test]
fn felpa_joint_lod() {
    let mut f = Frame::default();
    for k in 0..=60 {
        f.clear();
        let m = Motion {
            sit: k as f32 / 60.,
            collar: Some(14),
            ..Default::default()
        };
        f.pose(Vec3::default(), 0., [1., 0.], 0, m);
        for i in 12..15 {
            let a = f.items[i * CAP];
            let b = f.items[(i + 1) * CAP];
            for j in 0..3 {
                assert!((a.origin[j] - a.basis[1][j] * 7. / 32. - b.origin[j]).abs() < 0.0001)
            }
        }
    }
    for i in 0..16 {
        assert!((f.items[i * CAP].origin[1] - reference::POSES[2][i][2]).abs() < 0.001)
    }
    for (d, l) in [
        (5., 0),
        (6.8, 0),
        (7.1, 1),
        (9.7, 1),
        (10.1, 2),
        (9.2, 2),
        (8., 1),
    ] {
        f.clear();
        f.add(
            1,
            Vec3::default(),
            V(0., 0., d),
            0.,
            [1., 0.],
            Motion::default(),
        );
        assert_eq!(f.counts[l][0], 1);
    }
}
