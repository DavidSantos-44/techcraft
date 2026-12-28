//! Marcha. Parent-local coordinates are right, forward, up.
use super::Vec3;
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 13;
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
    saddle: bool,
    mud: bool,
    time: f32,
    walk: f32,
    phase: f32,
    root: f32,
    look: f32,
    hit: f32,
    fall: f32,
}
fn show(i: usize, m: Motion) -> bool {
    match i {
        10 => m.saddle && !m.baby,
        11 | 12 => m.mud,
        _ => true,
    }
}
fn pose(pos: Vec3, yaw: f32, m: Motion) -> [Joint; N] {
    let [body, head, snout, ear, tail, leg] = if m.baby {
        [0.55, 0.85, 0.8, 0.8, 0.6, 0.5]
    } else {
        [1.; 6]
    };
    let t = m.time;
    let phase = m.phase * if m.baby { 1.65 } else { 1. };
    let step = phase.sin() * m.walk;
    let r = m.root;
    let push = (t * 8.).sin() * r;
    let z = 0.36 * leg + 0.27 * body;
    let mut trunk = joint(
        V(0., 0., z + (0.01 * step.abs() - 0.01 * r) * body),
        1.5 * step - 3. * r,
        2. * step,
        2. * step,
        body,
    );
    trunk.axes.2 = trunk.axes.2 * (1. + 0.01 * (t * 2.6).sin());
    let mut a = [trunk; N];
    let head_z = (z + 0.03 * body + 0.01 * step * body) * (1. - r) + r * 0.42 * head;
    let head_pos = V(
        0.024 * push * body,
        (0.52 + 0.01 * step - 0.02 * r + 0.016 * push) * body,
        head_z,
    );
    let pitch = -4. * step - 38. * r;
    let turn = m.look * (1. - r) - 3. * step + 6. * push;
    let face = joint(head_pos, pitch, 0., turn, head);
    a[1] = face;
    let mut nose = face.at(V(0., 0.34, -0.06));
    nose.z += (0.197 * snout - nose.z) * r;
    a[2] = joint(nose, pitch, 0., turn, snout);
    for k in 0..2 {
        let s = 2. * k as f32 - 1.;
        let lag = (phase - 0.55).sin() * m.walk;
        let flick = (t * 1.9 + s * 1.5).cos().max(0.).powi(24);
        let mut anchor = face.at(V(s * (0.22 - 0.02 * r), 0., 0.26));
        anchor.y -= 0.24 * r * head;
        a[3 + k] = joint(
            anchor,
            8. - 32. * r + lag * s * 10. + 14. * flick,
            0.,
            s * (24. - 6. * r + lag * 6.) + turn,
            ear,
        );
    }
    let wag = (2. * t).sin() * 7. + 18. * step + 24. * r * (t * 11.).sin();
    a[5] = joint(trunk.at(V(0., -0.52, 0.15)), -14. * r, 0., wag, tail);
    for k in 0..4 {
        let dir = if k == 0 || k == 3 { 1. } else { -1. };
        let s = if k % 2 == 0 { -1. } else { 1. };
        let angle = step * dir * 23. + if k < 2 { -s * r * 9. } else { 0. };
        let lift = 0.045 * (phase.cos() * dir).max(0.) * m.walk;
        let mut limb = joint(
            V(
                0.19 * s * body,
                if k < 2 {
                    (0.34 - 0.02 * s * r) * body
                } else {
                    -0.36 * body
                },
                0.36 * leg,
            ),
            angle,
            0.,
            0.,
            leg,
        );
        limb.axes.2 = limb.axes.2
            * ((0.36 - lift - 0.09375 * angle.to_radians().sin().abs())
                / (0.36 * angle.to_radians().cos()));
        a[k + 6] = limb;
    }
    a[10] = trunk;
    a[11] = trunk;
    a[12] = face;
    let world = facing(yaw);
    let roll = Basis::rotate(0., m.fall * PI * 0.5, 0.);
    let origin = V(0., 0., z);
    for p in &mut a {
        p.offset = pos
            + world
                .map(origin + roll.map(p.offset - origin) - V(0., 0., m.fall * (z - 0.315 * body)));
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
    pub(super) fn add(&mut self, h: &Mob, eye: Vec3, t: f32, mud: bool, light: [f32; 2]) -> bool {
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
        let bearing = ((-delta.x).atan2(-delta.z) - h.yaw + PI).rem_euclid(2. * PI) - PI;
        let target = if d < 6. && bearing.abs() < 1.55 {
            bearing.to_degrees().clamp(-24., 24.) * (1. - walk)
        } else {
            0.
        };
        let look = prev.m.look + (target - prev.m.look).clamp(-dt * 90., dt * 90.);
        let m = Motion {
            time: h.age,
            walk,
            phase: h.walk_phase,
            baby: h.is_juvenile(),
            saddle: h.pig_saddled(),
            hit: (h.hurt_timer / 0.35).clamp(0., 1.),
            mud,
            root,
            look,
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
                style: [m.mud as u8 as f32, 0., m.hit, 0.],
            };
            *n += 1;
        }
        true
    }
    pub(super) fn gallery(&mut self, eye: Vec3, t: f32) {
        for k in 0..6 {
            let pos = V(3. + (k % 4) as f32 * 3., 141., if k < 4 { 8. } else { 3. });
            let m = Motion {
                time: t + k as f32,
                baby: k == 2,
                saddle: k == 1 || k == 4,
                mud: k == 3 || k == 4,
                root: if k == 0 {
                    (0.5 + 0.6 * (t * 1.7).sin()).clamp(0., 1.)
                } else {
                    0.
                },
                phase: t * 5.,
                walk: if k == 5 { 1. } else { 0. },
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
    fn grades() {
        assert_eq!([23.9, 24., 48., 49.].map(lod), [0, 1, 1, 2]);
        let mut last = usize::MAX;
        for l in 0..3 {
            let m = sculpt::build(l);
            let n = m.indices.len() / 3;
            let parts = m.spans.iter().map(|s| s.len() / 3).collect::<Vec<_>>();
            println!("LOD {l} total {n} parts {parts:?}");
            assert_eq!(parts.len(), 13);
            assert!(parts.iter().all(|&x| x > 0));
            assert!(parts[..10].iter().sum::<usize>() <= 10052 && n <= 15530 && n < last);
            last = n;
        }
    }
    #[test]
    fn graze_and_hooves() {
        for baby in [false, true] {
            let a = pose(
                Vec3::ZERO,
                0.,
                Motion {
                    baby,
                    root: 1.,
                    ..Default::default()
                },
            );
            assert!((a[1].axes.0.length() - if baby { 0.85 } else { 1. }).abs() < 1e-5);
            assert!((0. ..0.01).contains(&a[2].at(V(0., 5. / 32., -4. / 32.)).y));
            for k in 0..20 {
                let p = pose(
                    Vec3::ZERO,
                    0.,
                    Motion {
                        baby,
                        walk: 1.,
                        phase: k as f32 * 0.3,
                        ..Default::default()
                    },
                );
                for foot in &p[6..10] {
                    let low = foot
                        .at(V(0., 0.09375, -0.36))
                        .y
                        .min(foot.at(V(0., -0.09375, -0.36)).y);
                    assert!((-0.0001..0.046).contains(&low));
                }
                assert_eq!(p[6].axes.2, p[9].axes.2);
                assert_eq!(p[7].axes.2, p[8].axes.2);
            }
        }
    }
    #[test]
    fn layers_and_fall() {
        let mut f = Frame::default();
        let m = Motion {
            saddle: true,
            mud: true,
            ..Default::default()
        };
        assert!(f.pack(0, Vec3::ZERO, 0., m, [1., 0.]));
        assert_eq!(f.counts[0], [1; N]);
        assert!(!show(10, Motion { baby: true, ..m }));
        f.clear();
        f.die(Vec3::ZERO, 1.);
        f.deaths(Vec3::ZERO, 1.6);
        assert_eq!(f.counts[0][0], 1);
        f.clear();
        f.deaths(Vec3::ZERO, 2.);
        assert_eq!(f.counts[0][0], 0);
    }
}
