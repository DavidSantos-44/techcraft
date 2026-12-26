//! Malha. Parent-local coordinates are right, forward, up.
use super::Vec3;
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 16;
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
use crate::mobs::{Mob, MobKind, MobState};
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
    look: f32,
    hit: f32,
    fall: f32,
}
fn coat(kind: MobKind) -> u8 {
    match kind {
        MobKind::MooshroomRed => 1,
        MobKind::MooshroomBrown => 2,
        _ => 0,
    }
}
fn show(i: usize, m: Motion) -> bool {
    match i {
        7 => !m.baby,
        13 | 14 => m.coat != 0,
        _ => true,
    }
}
fn pose(pos: Vec3, yaw: f32, m: Motion) -> [Joint; N] {
    let [body, head, snout, ear, horn, tail, leg] = if m.baby {
        [0.55, 0.85, 0.8, 0.8, 0.7, 0.6, 0.62]
    } else {
        [1.; 7]
    };
    let t = m.time;
    let phase = m.phase * if m.baby { 1.6 } else { 1. };
    let step = phase.sin() * m.walk;
    let r = m.root;
    let push = (t * 7.).sin() * r;
    let z = 0.68 * leg + 0.34 * body;
    let mut trunk = joint(
        V(0., 0., z + (0.01 * step.abs() - 0.01 * r) * body),
        1.5 * step - 2. * r,
        2. * step,
        2. * step,
        body,
    );
    trunk.axes.2 = trunk.axes.2 * (1. + 0.01 * (t * 2.2).sin());
    let mut a = [trunk; N];
    let head_z = (z + 0.08 * body - 0.02 * step * body) * (1. - r)
        + r * (0.55 * head - if m.baby { 0.01 } else { 0. });
    let head_pos = V(
        0.024 * push * body,
        (0.66 + 0.01 * step + 0.08 * r + 0.013 * push) * body,
        head_z,
    );
    let pitch = -5. * step - 50. * r;
    let turn = m.look * (1. - r) - 3. * step + 5. * push;
    let face = joint(head_pos, pitch, 0., turn, head);
    a[1] = face;
    let child = |offset, x, y, scale| {
        let mut j = joint(face.at(offset), x, y, 0., scale / head);
        j.axes = face.axes.chain(j.axes);
        j
    };
    a[2] = child(V(0., 0.28, -0.14), 0., 0., snout);
    let chew = (t * 4.).sin() * (r + (1. - r) * (t * 0.48).cos().max(0.));
    a[15] = child(V(0.015 * chew, 0.28, -0.14), 2. * chew, 0., snout);
    for k in 0..2 {
        let s = k as f32 * 2. - 1.;
        let lag = (phase - 0.55).sin() * m.walk;
        let flick = (t * 1.9 + s * 1.5).cos().max(0.).powi(24);
        a[3 + k] = child(
            V(s * 0.34, -0.06, 0.12),
            8. * r - 10. * lag * s + 14. * flick,
            s * (18. - 4. * r) + 9. * lag,
            ear,
        );
        a[5 + k] = child(V(s * 0.20, -0.08, 0.20), 0., 0., horn);
    }
    a[7] = joint(
        trunk.at(V(0., -0.28, -0.38)),
        2. * step,
        3. * step,
        0.,
        body,
    );
    let wag =
        (t * 1.45).sin() * 9. + 18. * step + 32. * (t * 5.).sin() * (t * 0.8).cos().max(0.).powi(6);
    a[8] = joint(trunk.at(V(0., -0.56, 0.26)), 6. * r, -wag * 0.52, wag, tail);
    for k in 0..4 {
        let dir = if k == 0 || k == 3 { 1. } else { -1. };
        let s = if k % 2 == 0 { -1. } else { 1. };
        let angle = step * dir * 23. + if k < 2 { -s * r * 7. } else { 0. };
        let lift = 0.06 * (phase.cos() * dir).max(0.) * m.walk;
        let mut limb = joint(
            V(
                0.21 * s * body,
                if k < 2 {
                    (0.38 - 0.02 * s * r) * body
                } else {
                    -0.38 * body
                },
                0.34 * leg,
            ),
            angle,
            0.,
            0.,
            leg,
        );
        limb.axes.2 = limb.axes.2
            * ((0.34 - lift - 0.125 * angle.to_radians().sin().abs())
                / (0.34 * angle.to_radians().cos()));
        a[k + 9] = limb;
    }
    a[13] = trunk;
    a[14] = child(V(0., 0., 0.25), 0., 0., body);
    let world = facing(yaw);
    let roll = Basis::rotate(0., m.fall * PI * 0.5, 0.);
    let origin = V(0., 0., z);
    for p in &mut a {
        p.offset = pos
            + world
                .map(origin + roll.map(p.offset - origin) - V(0., 0., m.fall * (z - 0.345 * body)));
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
            coat: coat(h.kind),
            hit: (h.hurt_timer / 0.35).clamp(0., 1.),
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
                style: [m.coat as f32, 0., m.hit, 0.],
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
                baby: k == 3,
                coat: [0, 1, 2, 0, 1, 0][k],
                root: if k == 0 || k == 4 {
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
    fn lod_and_layers() {
        assert_eq!([23.9, 24., 48., 49.].map(lod), [0, 1, 1, 2]);
        let mut last = usize::MAX;
        for l in 0..3 {
            let m = sculpt::build(l);
            let n = m.indices.len() / 3;
            let parts = m.spans.iter().map(|s| s.len() / 3).collect::<Vec<_>>();
            println!("LOD {l} total {n} parts {parts:?}");
            assert_eq!(parts.len(), 16);
            assert!(parts.iter().all(|&x| x > 0));
            assert!(n - parts[13] - parts[14] <= 15364 && n <= 20188 && n < last);
            last = n;
        }
    }
    #[test]
    fn grazing_anchors() {
        for baby in [false, true] {
            for j in 0..=10 {
                let a = pose(
                    Vec3::ZERO,
                    0.,
                    Motion {
                        baby,
                        root: j as f32 / 10.,
                        ..Default::default()
                    },
                );
                assert!((a[1].axes.0.length() - if baby { 0.85 } else { 1. }).abs() < 1e-5);
                for (k, p) in [
                    (2, V(0., 0.28, -0.14)),
                    (3, V(-0.34, -0.06, 0.12)),
                    (6, V(0.2, -0.08, 0.2)),
                    (14, V(0., 0., 0.25)),
                ] {
                    assert!((a[1].at(p) - a[k].offset).length() < 1e-5);
                }
                if j == 10 {
                    let y = a[15].at(V(0., 6. / 32., -5. / 32.)).y;
                    assert!((-0.005..0.012).contains(&y), "{y}");
                }
            }
        }
    }
    #[test]
    fn hooves_and_gait() {
        for k in 0..20 {
            let p = pose(
                Vec3::ZERO,
                0.,
                Motion {
                    walk: 1.,
                    phase: k as f32 * 0.3,
                    ..Default::default()
                },
            );
            for foot in &p[9..13] {
                let low = foot
                    .at(V(0., 0.125, -0.34))
                    .y
                    .min(foot.at(V(0., -0.125, -0.34)).y);
                assert!((-0.0001..0.061).contains(&low));
            }
            assert_eq!(p[9].axes.2, p[12].axes.2);
            assert_eq!(p[10].axes.2, p[11].axes.2);
        }
    }
    #[test]
    fn calf_and_shearing() {
        let mut f = Frame::default();
        for kind in [MobKind::MooshroomRed, MobKind::MooshroomBrown, MobKind::Cow] {
            f.clear();
            let h = Mob::new(kind, Vec3::ZERO, 11);
            assert!(f.add(&h, Vec3::ZERO, 1., [1., 0.]));
            assert_eq!(f.counts[0][13], kind.is_mooshroom() as usize);
            assert_eq!(f.counts[0][14], f.counts[0][13]);
        }
        assert!(!show(
            7,
            Motion {
                baby: true,
                ..Default::default()
            }
        ));
        f.clear();
        f.die(Vec3::ZERO, 1.);
        f.deaths(Vec3::ZERO, 1.6);
        assert_eq!(f.counts[0][0], 1);
        f.clear();
        f.deaths(Vec3::ZERO, 2.);
        assert_eq!(f.counts[0][0], 0);
    }
}
