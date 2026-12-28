//! Velo. Parent-local coordinates are right, forward, up.
use super::Vec3;
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 11;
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
    shorn: bool,
    hit: f32,
}
fn show(i: usize, m: Motion) -> bool {
    match i {
        0 => m.shorn,
        1 | 6 => !m.shorn,
        _ => true,
    }
}
fn pose(pos: Vec3, yaw: f32, m: Motion) -> [Joint; N] {
    let t = m.time;
    let g = m.root * m.root * (3. - 2. * m.root);
    let step = m.phase.sin() * m.walk;
    let size = |a| if m.baby { a } else { 1. };
    let s = size(0.55);
    let head = size(0.85);
    let bob = 0.012 * step.abs() + 0.005 * (t * 2.).sin();
    let bite = g * (t * 10.).sin();
    let body = joint(V(0., 0., (0.84 + bob) * s), step, 1.6 * step, step, s);
    let mut parts = [body; N];
    parts[1] = joint(
        body.offset,
        step,
        1.6 * step,
        step,
        size(0.58) * (1. + 0.008 * (t * 2.).sin()),
    );
    let muzzle = V(
        0.,
        (0.66 - 0.02 * g) * s + 0.07 * if m.baby { 1. } else { 0. },
        (0.96 + bob) * s * (1. - g) + (0.46 + 0.008 * bite) * head * g,
    );
    let face = joint(muzzle, -52. * g + 2. * bite + step, step, 0., head);
    parts[2] = face;
    parts[3] = face;
    for (k, side) in [-1., 1.].into_iter().enumerate() {
        let flick = (t * 2.3 + side).sin().max(0.).powi(18) * 20.;
        let lag = (m.phase - 0.65).sin() * m.walk * 7.;
        let ear = joint(
            face.at(V(side * 0.2, -0.04, 0.06)),
            12. * g,
            -side * (10. + 4. * g + lag),
            side * flick,
            size(0.8),
        );
        parts[4 + k] = Joint {
            axes: Basis(
                face.axes.0 * (1. / head),
                face.axes.1 * (1. / head),
                face.axes.2 * (1. / head),
            )
            .chain(ear.axes),
            ..ear
        };
    }
    parts[6] = joint(
        body.at(V(0., -0.56, 0.18)),
        0.,
        0.,
        (t * 4.).sin() * 9. + step * 14. - 10. * g,
        s,
    );
    for k in 0..4 {
        let front = k < 2;
        let left = k % 2 == 0;
        let angle = if front == left { 1. } else { -1. } * step * 24.
            + if front {
                g * if left { 8. } else { -6. }
            } else {
                0.
            };
        let leg = size(0.6);
        parts[7 + k] = joint(
            V(
                if left { -0.24 } else { 0.24 } * s,
                if front { 0.36 } else { -0.36 } * s,
                0.48 * leg,
            ),
            angle,
            0.,
            0.,
            leg,
        );
    }
    let base = facing(yaw);
    parts.map(|p| Joint {
        offset: pos + base.map(p.offset),
        axes: base.chain(p.axes),
    })
}
#[derive(Default, Clone, Copy)]
struct Track {
    id: Option<u64>,
    last: f32,

    m: Motion,
}
pub(super) struct Frame {
    items: Vec<Instance>,
    counts: [[usize; N]; 3],
    tracks: [Track; CAP],
    rainbow: Option<u64>,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            items: vec![Instance::zeroed(); 3 * N * CAP],
            counts: [[0; N]; 3],
            tracks: [Track::default(); CAP],
            rainbow: std::env::var("TECHCRAFT_VELO_ID")
                .ok()
                .and_then(|s| s.parse().ok()),
        }
    }
}
impl Frame {
    pub(super) fn reset(&mut self) {
        self.clear();
        self.tracks.fill(Track::default());
    }
    pub(super) fn clear(&mut self) {
        self.counts = [[0; N]; 3];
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
        let m = Motion {
            time: h.age,
            walk,
            phase: h.walk_phase,
            baby: h.is_juvenile(),
            coat: if self.rainbow == Some(h.id) {
                16
            } else {
                h.wool_color() as u8
            },
            hit: (h.hurt_timer / 0.35).clamp(0., 1.),
            root,
            shorn: h.is_sheared(),
        };
        self.tracks[slot] = Track {
            id: Some(h.id),
            last: t,

            m,
        };
        self.pack(lod(d), h.pos, h.yaw, m, light)
    }
    fn pack(&mut self, l: usize, pos: Vec3, yaw: f32, m: Motion, light: [f32; 2]) -> bool {
        if self.counts[l][2] >= CAP {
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
                style: [m.coat as f32, i as f32, m.hit, m.time],
            };
            *n += 1;
        }
        true
    }
}

#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fleece_and_lod() {
        assert_eq!([23., 24., 48., 49.].map(lod), [0, 1, 1, 2]);
        let mut previous = usize::MAX;
        for l in 0..3 {
            let mesh = sculpt::build(l);
            assert_eq!(mesh.spans.len(), N);
            assert!(mesh.spans.iter().all(|r| !r.is_empty()));
            let total = mesh.indices.len() / 3;
            let bare = total - (mesh.spans[1].len() + mesh.spans[6].len()) / 3;
            println!("Velo {l} total {total} shorn {bare}");
            assert!(total < previous);
            previous = total;
        }
    }
    #[test]
    fn flock_save() {
        use crate::{dye_palette::DyeColor, farm_save::*, mobs::MobKind};
        let mut frame = Frame::default();
        frame.rainbow = None;
        for c in DyeColor::ALL {
            for shorn in [false, true] {
                let record = FarmRecord {
                    id: 200 + c as u64,
                    kind: MobKind::Sheep,
                    pos: V(8., 120., 8.),
                    yaw: 0.,
                    health: 4.,
                    juvenile_ticks: 0,
                    cooldown_ticks: 0,
                    sheared: shorn,
                    wool_color: c,
                    egg_seconds_left: None,
                    extra: None,
                };
                let bytes = encode(&[record]).unwrap();
                let mut mobs = vec![];
                restore(&mut mobs, &decode(&bytes).unwrap().0, 0);
                let h = &mobs[0];
                assert_eq!((h.wool_color(), h.is_sheared()), (c, shorn));
                frame.clear();
                assert!(frame.add(h, h.pos, 1., [1., 0.]));
                assert_eq!(
                    frame.counts[0],
                    [
                        shorn as usize,
                        (!shorn) as usize,
                        1,
                        1,
                        1,
                        1,
                        (!shorn) as usize,
                        1,
                        1,
                        1,
                        1
                    ]
                );
                assert_eq!(frame.items[3 * super::CAP].style[0], c as u8 as f32);
            }
        }
    }
    #[test]
    fn lamb_gait() {
        for baby in [true, false] {
            let p = pose(
                V(0., 0., 0.),
                0.,
                Motion {
                    baby,
                    walk: 1.,
                    phase: 1.57,
                    ..Default::default()
                },
            );
            assert_eq!(p[7].axes.2.z, p[10].axes.2.z);
            assert!(p[7].axes.2.z * p[8].axes.2.z < 0.);
            assert!((p[2].axes.0.length() - if baby { 0.85 } else { 1. }).abs() < 0.001);
        }
    }
}
