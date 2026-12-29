//! Vigilia. Parent-local coordinates are right, forward, up.
use super::Vec3;
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 40;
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
            tracks: vec![Track::default(); crate::horse::CAP],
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
    pub(super) fn rear(&mut self, id: Option<u32>, now: f32) {
        if let Some(track) = self.tracks.iter_mut().find(|s| Some(s.id) == id) {
            track.rear = now;
        }
    }
    pub(super) fn horse(
        &mut self,
        i: usize,
        h: &crate::horse::HorseRecord,
        rot: bool,
        d: f32,
        t: f32,
        light: [f32; 2],
        demo: bool,
        charge: f32,
    ) {
        if h.health <= 0. {
            return;
        }
        let s = &mut self.tracks[i];
        let dt = t - s.last;
        if s.id != h.id || !(0.0..0.55).contains(&dt) {
            *s = Track {
                id: h.id,
                pos: h.pos,
                last: t,
                hp: h.health,
                rear: -10.,
                level: lod(d),
                ..Default::default()
            };
        }
        if h.health < s.hp {
            s.rear = t;
        }
        let delta = h.pos - s.pos;
        let dist = delta.x.hypot(delta.z);
        // Same stride and suspension timing as Alazão.
        if dt > 0. {
            s.speed += (dist / dt - s.speed) * (dt * 13.).min(1.);
            s.phase = (s.phase + dist / (1.32 + 1.9 * smooth((s.speed - 4.) / 2.))).fract();
            s.air = (s.air + dt * if delta.y.abs() > dt * 0.18 { 9. } else { -6. }).clamp(0., 1.);
        }
        s.hp = h.health;
        s.last = t;
        s.pos = h.pos;
        s.level = level(s.level, d);
        let l = s.level;
        let rear = (std::f32::consts::PI * ((t - s.rear) / 1.08).clamp(0., 1.))
            .sin()
            .max(charge);
        let mut m = Motion {
            t: t + (h.id % 151) as f32 * 0.73,
            phase: s.phase,
            speed: s.speed,
            air: s.air,
            rear,
            rot,
            saddle: h.saddled,
        };
        if demo {
            gallery::station(i, &mut m);
        }
        self.pose(h.pos, h.yaw, light, l, m)
    }
    fn pose(&mut self, p: Vec3, yaw: f32, light: [f32; 2], l: usize, m: Motion) {
        use reference::POSES;
        let (s, c) = yaw.sin_cos();
        let root = Basis(V(c, 0., -s), V(-s, 0., -c), V(0., 1., 0.));
        let t = m.t;
        let a = m.phase * std::f32::consts::TAU;
        let gallop = smooth((m.speed - 4.) / 2.);
        let ext = (m.air + (1. - m.air) * gallop * (0.5 + 0.5 * a.cos())) * (1. - m.rear);
        let stride = smooth(m.speed / 0.7) * (1. - ext - m.rear);
        let trot = smooth((m.speed - 1.8) / 2.);
        let mut joints = [Vec3::ZERO; 20];
        let mut axes = [root; 20];
        let sway = 0.026 * (1.6 * t).sin() * (1. - ext - m.rear);
        for i in 0..20 {
            let leg = (7..19).contains(&i);
            let k = if leg { (i - 7) / 3 } else { 0 };
            let cycle =
                a + std::f32::consts::TAU * [0., 0.5, 0.75 - 0.25 * trot, 0.25 - 0.25 * trot][k];
            let side = if k % 2 == 0 { 1. } else { -1. };
            let beat = cycle.sin() * side;
            let pair = if !leg || beat >= 0. {
                i
            } else if k % 2 == 0 {
                i + 3
            } else {
                i - 3
            };
            let q: [f32; 6] = std::array::from_fn(|j| {
                let b = POSES[0][i][j];
                let w = if leg && j == 0 { b } else { POSES[1][pair][j] };
                b + (POSES[2][i][j] - b) * ext
                    + (POSES[3][i][j] - b) * m.rear
                    + (w - b) * stride * beat.abs()
            });
            let mut v = V(q[0], q[1], q[2]);
            let mut pitch = q[3].to_radians();
            let mut roll = q[4].to_radians();
            let bob = 0.028 * (a * 2.).sin() * stride;
            if !leg || (i - 7) % 3 == 0 {
                v.z += bob;
            }
            if (2..=5).contains(&i) {
                v.y -= sway * 0.52;
                v.z += sway * 0.38;
            }
            match i {
                0 | 19 => roll += stride * 0.025 * a.sin(),
                1 => pitch += sway,
                2 => pitch -= sway,
                3 => pitch -= 0.12 * (5. * t).sin().abs() * (0.7 * t).cos().max(0.).powi(6),
                4 | 5 => {
                    roll += 0.24 * (7. * t + i as f32).sin() * (t + i as f32).sin().max(0.).powi(8)
                }
                6 => roll += 0.16 * (t * 2.7).sin() * (1. - ext),
                7..=18 if (i - 7) % 3 == 2 => {
                    let lift = 0.10 * cycle.cos().max(0.) * stride;
                    let raised = ext + if k < 2 { m.rear } else { 0. };
                    v.z = 0.09375 + lift + (v.z - 0.09375).max(0.) * raised;
                    pitch *= raised;
                }
                _ => {}
            }
            joints[i] = v;
            axes[i] = Basis::rotate(pitch, roll, q[5].to_radians());
        }
        for i in 0..if m.saddle { 20 } else { 19 } {
            let mut b = axes[i];
            if (7..19).contains(&i) && (i - 7) % 3 != 2 {
                let len = if (i - 7) % 3 == 0 { 0.42 } else { 0.38 };
                b.2 = (joints[i] - joints[i + 1]) * (1. / len);
                b.1 = b.2.cross(b.0).normalized();
            }
            self.put(
                l,
                i + 20 * m.rot as usize,
                p + root.map(joints[i]),
                root.chain(b),
                light,
                if i == 6 { t * 4. } else { p.y },
            );
        }
    }
}
fn level(old: usize, d: f32) -> usize {
    match old {
        0 if d < 11. => 0,
        1 if (10. ..21.).contains(&d) => 1,
        2 if d >= 20. => 2,
        _ => lod(d),
    }
}
fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
#[derive(Clone, Default)]
struct Track {
    id: u32,
    last: f32,
    pos: Vec3,
    speed: f32,
    phase: f32,
    hp: f32,
    rear: f32,
    level: usize,
    air: f32,
}
#[derive(Clone, Copy, Default)]
struct Motion {
    t: f32,
    phase: f32,
    speed: f32,
    rear: f32,
    air: f32,
    rot: bool,
    saddle: bool,
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[test]
fn night_horse_mesh() {
    for l in 0..3 {
        let mesh = sculpt::build(l);
        assert!(mesh.spans.iter().all(|r| !r.is_empty()));
        for first in [0, 20] {
            let bare: usize = mesh.spans[first..first + 19]
                .iter()
                .map(|r| r.len() / 3)
                .sum();
            if l == 0 {
                let total = bare + mesh.spans[first + 19].len() / 3;
                assert_eq!(
                    (bare, total),
                    if first == 0 {
                        (12836, 15964)
                    } else {
                        (19496, 22676)
                    }
                );
            }
            println!(
                "VIGILIA {l} {first} {} {bare}",
                bare + mesh.spans[first + 19].len() / 3
            );
        }
    }
    assert_eq!(
        [
            level(0, 10.7),
            level(1, 10.2),
            level(1, 21.),
            level(2, 20.1)
        ],
        [0, 1, 2, 2]
    );
    let mut f = Frame::default();
    for rot in [false, true] {
        let start = 20 * rot as usize;
        for n in 0..101 {
            f.clear();
            f.pose(
                Vec3::ZERO,
                0.,
                [1., 0.],
                0,
                Motion {
                    rot,
                    rear: n as f32 / 100.,
                    ..Default::default()
                },
            );
            for i in [15, 18] {
                assert_eq!(f.items[(start + i) * CAP].origin[1], 0.09375);
            }
            assert_eq!(f.counts[0][start + 19], 0);
        }
        f.clear();
        f.pose(
            Vec3::ZERO,
            0.,
            [1., 0.],
            0,
            Motion {
                rot,
                saddle: true,
                speed: 7.,
                ..Default::default()
            },
        );
        for i in [9, 12, 15, 18] {
            let foot = f.items[(start + i) * CAP].origin;
            assert!(foot[1] > 0.5);
            assert!(if i < 13 {
                foot[2] < -0.9
            } else {
                foot[2] > 0.9
            });
        }
        assert_eq!(f.counts[0][start + 19], 1);
    }
}
