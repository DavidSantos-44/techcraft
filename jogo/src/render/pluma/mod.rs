//! Pluma. Parent-local coordinates are right, forward, up.
use super::Vec3;
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 10;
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
use crate::mobs::{Mob, MobState};
const CAP: usize = 256;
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
#[derive(Default, Clone, Copy)]
struct Motion {
    baby: bool,
    coat: u8,
    time: f32,
    walk: f32,
    phase: f32,
    root: f32,
    flight: f32,
    hit: f32,
    fall: f32,
}
// The save stores age and identity, but no plumage. Keep the selection stable per ID.
fn coat(id: u64, baby: bool) -> u8 {
    if baby {
        3
    } else {
        match id.wrapping_mul(0x9e3779b97f4a7c15) >> 62 {
            0 => 1,
            1 => 2,
            _ => 0,
        }
    }
}
fn show(i: usize, m: Motion) -> bool {
    !m.baby || !matches!(i, 3 | 4)
}
fn peck(t: f32) -> f32 {
    let u = t.rem_euclid(2.);
    if u < 1.2 {
        (u * PI * 2.5).sin().powi(4)
    } else {
        0.
    }
}
fn pose(pos: Vec3, yaw: f32, m: Motion) -> [Joint; N] {
    let [body, head, beak, wing, leg] = if m.baby {
        [0.52, 0.82, 0.78, 0.45, 0.58]
    } else {
        [1.; 5]
    };
    let speed = if m.baby { 1.55 } else { 1. };
    let t = m.time * speed;
    let phase = m.phase * speed;
    let f = m.flight;
    let r = m.root * (1. - f);
    let walk = m.walk * (1. - f) * (1. - r);
    let step = phase.sin() * walk;
    let tap = peck(t) * r;
    let z = 0.3 * leg + 0.22 * body;
    let mut trunk = joint(
        V(0., 0., z + (0.012 * step.abs() - 0.02 * r) * body),
        2. * step - 7. * r + 14. * f,
        2. * step,
        0.,
        body,
    );
    trunk.axes.2 = trunk.axes.2 * (1. + 0.01 * (t * 3.).sin());
    let mut a = [trunk; N];
    // A short thrust followed by a slower recovery, twice per stride.
    let thrust = ((phase * 2.).sin() + 0.38 * (phase * 4.).sin()) * walk;
    let idle = (1. - walk) * (1. - r) * (1. - f);
    let scan = (6. * (t * 1.65).sin()).tanh() * 14. * idle;
    let pitch = -4. * step - 58. * r - 6. * tap + 6. * f;
    let turn = scan - 3. * step + 4. * r * (t * 5.).sin();
    let y = (0.30 + 0.05 * thrust + 0.14 * r + 0.01 * f) * body;
    let high = z + 0.34 * body - 0.01 * step * body;
    let low = 0.47 * head;
    let mut face = joint(V(0., y, high * (1. - r) + low * r), pitch, 0., turn, head);
    let child = |face: Joint, offset, x, scale| {
        let mut j = joint(face.at(offset), x, 0., 0., scale / head);
        j.axes = face.axes.chain(j.axes);
        j
    };
    let bill = V(0., 0.155, -0.04);
    // At the bottom of each peck, place the front lower edge of the bill on the ground.
    let tip = child(face, bill, 0., beak).at(V(0., 5. / 32., -2. / 32.));
    face.offset.z -= tap * (tip.z - 0.002);
    a[1] = face;
    a[2] = child(face, bill, 0., beak);
    let lag = (phase - 0.65).sin() * walk + tap;
    a[3] = child(face, V(0., 0., 0.17), -5. * lag, body);
    a[4] = child(face, V(0., 0.12, -0.18), 8. * lag, body);
    for k in 0..2 {
        let s = 2. * k as f32 - 1.;
        let flap = 8. + 8. * r + 4. * step + (39. + 25. * (t * 30.).cos()) * f;
        a[k + 5] = joint(
            V(
                0.2 * s * body,
                (0.10 - 0.02 * r) * body,
                z + 0.1 * body + 0.01 * step * body,
            ),
            -18. * f,
            -s * flap,
            0.,
            wing,
        );
        let scratch = if k == 1 {
            r * (t * 3.).sin().max(0.).powi(4)
        } else {
            0.
        };
        let angle = -s * step * 26. + r * 6. - 26. * scratch + (-34. + 4. * s) * f;
        let lift = 0.046 * (phase.cos() * s).max(0.) * walk;
        let mut limb = joint(
            V(
                0.09 * s * leg,
                (0.02 - 0.04 * f - 0.03 * s * step - 0.04 * scratch) * body,
                0.3 * leg,
            ),
            angle,
            0.,
            0.,
            leg,
        );
        let edge = if angle > 0. { -0.094 } else { 0.1875 };
        let planted =
            (0.3 - lift + edge * angle.to_radians().sin()) / (0.3 * angle.to_radians().cos());
        limb.axes.2 = limb.axes.2 * (planted * (1. - f) + f);
        a[8 + k] = limb;
    }
    a[7] = joint(
        V(0., (-0.27 - 0.01 * r) * body, z + (0.14 + 0.02 * r) * body),
        -16. * r + 12. * f,
        0.,
        10. * step + 6. * (t * 2.).sin() * idle,
        wing,
    );
    let world = facing(yaw);
    let roll = Basis::rotate(0., m.fall * PI * 0.5, 0.);
    let origin = V(0., 0., z);
    for p in &mut a {
        p.offset = pos
            + world
                .map(origin + roll.map(p.offset - origin) - V(0., 0., m.fall * (z - 0.25 * body)));
        p.axes = world.chain(roll.chain(p.axes));
    }
    a
}
#[derive(Default, Clone, Copy)]
struct Track {
    id: Option<u64>,
    last: f32,
    pos: Vec3,
    yaw: f32,
    m: Motion,
}
pub(super) struct Frame {
    items: Vec<Instance>,
    counts: [[usize; N]; 3],
    tracks: [Track; CAP],
    falls: [Option<Track>; 16],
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
    pub(super) fn reset(&mut self) {
        self.clear();
        self.tracks.fill(Track::default());
        self.falls.fill(None);
    }
    pub(super) fn clear(&mut self) {
        self.counts = [[0; N]; 3];
    }
    pub(super) fn die(&mut self, pos: Vec3, t: f32) {
        let mut f = Track {
            pos,
            ..Default::default()
        };
        let mut nearest = 1.;
        for p in &self.tracks {
            let d = (p.pos - pos).length();
            if p.id.is_some() && t - p.last < 0.5 && d < nearest {
                f = *p;
                nearest = d;
            }
        }
        f.last = t;
        f.pos = pos;
        self.falls[self.next] = Some(f);
        self.next = (self.next + 1) % 16;
    }
    pub(super) fn deaths(&mut self, eye: Vec3, t: f32) {
        for k in 0..16 {
            if let Some(f) = self.falls[k] {
                let dt = t - f.last;
                if !(0. ..0.82).contains(&dt) {
                    self.falls[k] = None;
                    continue;
                }
                let u = (dt / 0.65).min(1.);
                self.pack(
                    lod((eye - f.pos).length()),
                    f.pos,
                    f.yaw,
                    Motion {
                        fall: u * u * (3. - 2. * u),
                        hit: (1. - dt * 4.).max(0.),
                        ..f.m
                    },
                    [1., 0.],
                );
            }
        }
    }
    pub(super) fn add(&mut self, h: &Mob, eye: Vec3, t: f32, light: [f32; 2]) -> bool {
        let delta = eye - h.pos;
        let d = delta.length();
        let slot = h.id as usize % CAP;
        let mut prev = self.tracks[slot];
        if prev.id != Some(h.id) {
            prev = Track::default();
        }
        let dt = if prev.id == Some(h.id) {
            (t - prev.last).clamp(0., 0.4)
        } else {
            0.4
        };
        let graze = matches!(h.state, MobState::Graze) as u8 as f32;
        let root = prev.m.root + (graze - prev.m.root).clamp(-dt * 3., dt * 3.);
        let walk = (h.vel.x.hypot(h.vel.z) / 1.6).min(1.);
        let flight = prev.m.flight
            + (((-h.vel.y - 0.2) * 2.).clamp(0., 1.) - prev.m.flight).clamp(-dt * 8., dt * 10.);
        let m = Motion {
            time: h.age,
            walk,
            phase: h.walk_phase,
            baby: h.is_juvenile(),
            coat: coat(h.id, h.is_juvenile()),
            hit: (h.hurt_timer / 0.35).clamp(0., 1.),
            root,
            flight,
            fall: 0.,
        };
        self.tracks[slot] = Track {
            id: Some(h.id),
            last: t,
            pos: h.pos,
            yaw: h.yaw,
            m,
        };
        self.pack(lod(d), h.pos, h.yaw, m, light)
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
            self.items[(l * N + i) * CAP + *n] = Instance {
                basis: [
                    row(p.axes.0, i as f32),
                    row(p.axes.1, light[0]),
                    row(p.axes.2, light[1]),
                ],
                origin: row(p.offset, m.time),
                style: [
                    m.coat as f32,
                    (m.time.rem_euclid(3.7) < 0.09) as u8 as f32,
                    m.hit,
                    0.,
                ],
            };
            *n += 1;
        }
        true
    }
    pub(super) fn gallery(&mut self, eye: Vec3, t: f32) {
        for k in 0..7 {
            let pos = V(
                5. + (k % 4) as f32 * 2.,
                141. + if k == 6 {
                    0.5 + 0.12 * (t * 4.).sin()
                } else {
                    0.
                },
                if k < 4 { 9. } else { 5. },
            );
            let m = Motion {
                time: t + k as f32,
                baby: k == 3,
                coat: [0, 1, 2, 3, 0, 1, 0][k],
                root: (k == 4) as u8 as f32,
                phase: t * 5.,
                walk: (k == 5) as u8 as f32,
                flight: (k == 6) as u8 as f32,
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
    fn lod_and_plumage() {
        assert_eq!([23.9, 24., 48., 49.].map(lod), [0, 1, 1, 2]);
        let mut last = usize::MAX;
        for l in 0..3 {
            let m = sculpt::build(l);
            let n = m.indices.len() / 3;
            let parts = m.spans.iter().map(|s| s.len() / 3).collect::<Vec<_>>();
            println!("LOD {l} total {n} parts {parts:?}");
            assert_eq!(parts.len(), 10);
            assert!(parts.iter().all(|&x| x > 0));
            assert!(n <= 7906 && n < last);
            last = n;
        }
        for c in 0..3 {
            assert!((0..20).any(|id| coat(id, false) == c));
        }
        assert_eq!(coat(123, true), 3);
    }
    #[test]
    fn peck_anchors() {
        for baby in [false, true] {
            let speed = if baby { 1.55 } else { 1. };
            for t in [0.2, 0.6, 1.] {
                let a = pose(
                    Vec3::ZERO,
                    0.,
                    Motion {
                        baby,
                        root: 1.,
                        time: t / speed,
                        ..Default::default()
                    },
                );
                for (k, p) in [
                    (2, V(0., 0.155, -0.04)),
                    (3, V(0., 0., 0.17)),
                    (4, V(0., 0.12, -0.18)),
                ] {
                    assert!((a[1].at(p) - a[k].offset).length() < 1e-5);
                }
                let tip = a[2].at(V(0., 5. / 32., -2. / 32.)).y;
                assert!((0. ..0.003).contains(&tip), "{tip}");
            }
        }
    }
    #[test]
    fn gait_and_wings() {
        for k in 0..20 {
            let a = pose(
                Vec3::ZERO,
                0.,
                Motion {
                    walk: 1.,
                    phase: k as f32 * 0.3,
                    ..Default::default()
                },
            );
            assert!(a[8].axes.2.z * a[9].axes.2.z <= 0.);
            for foot in &a[8..10] {
                let y = foot
                    .at(V(0., 0.1875, -0.3))
                    .y
                    .min(foot.at(V(0., -0.09375, -0.3)).y);
                assert!((-0.0001..0.047).contains(&y));
            }
        }
        let p = pose(
            Vec3::ZERO,
            0.,
            Motion {
                flight: 1.,
                ..Default::default()
            },
        );
        assert!(p[5].axes.2.x > 0.9 && p[6].axes.2.x < -0.9);
    }
    #[test]
    fn chick_and_fall() {
        let mut f = Frame::default();
        let m = Motion {
            baby: true,
            coat: 3,
            ..Default::default()
        };
        assert!(f.pack(0, Vec3::ZERO, 0., m, [1., 0.]));
        assert_eq!(f.counts[0], [1, 1, 1, 0, 0, 1, 1, 1, 1, 1]);
        let a = pose(Vec3::ZERO, 0., m);
        for (i, scale) in [(0, 0.52), (1, 0.82), (2, 0.78), (5, 0.45), (8, 0.58)] {
            assert!((a[i].axes.0.length() - scale).abs() < 1e-5);
        }
        f.clear();
        f.die(Vec3::ZERO, 1.);
        f.deaths(Vec3::ZERO, 1.6);
        assert_eq!(f.counts[0][0], 1);
        f.clear();
        f.deaths(Vec3::ZERO, 2.);
        assert_eq!(f.counts[0][0], 0);
    }
}
