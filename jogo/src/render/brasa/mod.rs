//! Brasa. Parent-local coordinates are right, forward, up.
use super::Vec3;
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 7;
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
    } else if d <= 64. {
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
#[derive(Clone, Copy, Default)]
struct Motion {
    walk: f32,
    phase: f32,
    fuse: f32,
    cancel: f32,
    hit: f32,
    blue: f32,
    fall: f32,
    look: f32,
    pitch: f32,
    idle: f32,
    charged: bool,
}
fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn hysteresis(last: usize, d: f32) -> usize {
    match last {
        0 if d < 26. => 0,
        1 if (22. ..=66.).contains(&d) => 1,
        2 if d > 62. => 2,
        _ => lod(d),
    }
}
fn scale(f: f32) -> f32 {
    1. + 0.16 * smooth(f)
}
fn pose(pos: Vec3, yaw: f32, m: Motion) -> [Joint; N] {
    let root = facing(yaw).chain(Basis::rotate(0., m.fall * PI * 0.5, 0.));
    let size = scale(m.fuse);
    let pos = pos + V(0., 0.36 * m.fall, 0.);
    let step = m.phase.sin() * m.walk;
    let breath = 0.012 * (m.idle * 2.48).sin();
    let joint = |local: Vec3, rot: Basis| {
        let b = root.chain(rot);
        Joint {
            offset: pos + root.map(local * size),
            axes: Basis(b.0 * size, b.1 * size, b.2 * size),
        }
    };
    let body = joint(
        V(0.032 * step, 0., 0.405 + breath),
        Basis::rotate(-0.085 * m.walk, 0.04 * step, 0.),
    );
    let mut a = [body; N];
    a[1] = joint(
        V(0.043 * step, 0.028 + 0.073 * m.walk, 1.286 + breath),
        Basis::rotate(m.pitch - 0.29 * m.fuse, 0.042 * step, m.look),
    );
    for i in 0..4 {
        let s = if i % 2 == 0 { -1. } else { 1. };
        let front = if i < 2 { 1. } else { -1. };
        let stride = s * front * step;
        a[2 + i] = joint(
            V(0.202 * s, 0.204 * front, 0.40625 + 0.094 * stride.max(0.)),
            Basis::rotate(stride * 0.44, 0., 0.),
        );
    }
    a[6] = joint(Vec3::ZERO, Basis::rotate(0., 0., m.idle * 1.4));
    a
}
#[derive(Clone, Copy, Default)]
struct Track {
    key: Option<u64>,
    level: usize,
    last: f32,
    fuse: f32,
    cancel: f32,
    look: f32,
    charged: bool,
    blue: f32,
}
impl Track {
    fn sample(&mut self, g: &Mob, eye: Vec3, t: f32) -> Motion {
        self.sample_at(g,eye,t,None)
    }
    fn sample_at(&mut self,g:&Mob,eye:Vec3,t:f32,native:Option<f32>)->Motion{
        let d = (eye - g.pos).length();
        let f = native.unwrap_or_else(||g.creeper_fuse_progress());
        if self.key != Some(g.id) || t < self.last || t - self.last > 2. {
            *self = Self {
                key: Some(g.id),
                level: lod(d),
                last: t,
                fuse: f,
                charged: g.creeper_charged,
                ..Default::default()
            };
        }
        let dt = (t - self.last).min(0.15);
        self.last = t;
        self.level = hysteresis(self.level, d);
        self.cancel = if f > 0. {
            0.
        } else {
            (self.cancel + dt * 6.).min(1.)
        };
        self.fuse = if native.is_some(){f}else{f.max(self.fuse-dt*3.6)};
        self.blue = if !self.charged && g.creeper_charged {
            0.92
        } else {
            (self.blue - dt * 3.8).max(0.)
        };
        self.charged = g.creeper_charged;
        let delta = eye - g.pos - V(0., 1.55, 0.);
        let aim = matches!(g.state, MobState::Chase) || f > 0.;
        let target = if aim {
            ((-delta.x).atan2(-delta.z) - g.yaw + PI).rem_euclid(TAU) - PI
        } else {
            0.22 * (g.age * 1.15).sin()
        };
        self.look += (target.clamp(-0.76, 0.76) - self.look) * (1. - (-dt * 8.).exp());
        let near = self.level < 2;
        Motion {
            walk: (g.vel.x.hypot(g.vel.z) / 2.45).min(1.) * (1. - smooth(self.fuse * 4.)),
            phase: g.walk_phase * 1.66,
            fuse: self.fuse,
            cancel: self.cancel,
            hit: (g.hurt_timer / 0.35).clamp(0., 1.),
            blue: self.blue,
            charged: g.creeper_charged,
            look: if near { self.look } else { 0. },
            pitch: if near && aim {
                delta.y.atan2(delta.x.hypot(delta.z)).clamp(-0.25, 0.23)
            } else {
                0.
            },
            idle: if near { g.age } else { 0. },
            ..Default::default()
        }
    }
}
#[derive(Clone, Copy)]
struct Fallen {
    pos: Vec3,
    yaw: f32,
    start: f32,
}
pub(super) struct Frame {
    items: Vec<Instance>,
    counts: [usize; 3],
    aura: [usize; 3],
    tracks: [Track; CAP],
    fallen: [Option<Fallen>; 16],
    next: usize,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            items: vec![Instance::zeroed(); 3 * N * CAP],
            counts: [0; 3],
            aura: [0; 3],
            tracks: [Track::default(); CAP],
            fallen: [None; 16],
            next: 0,
        }
    }
}
impl Frame {
    pub(super) fn clear(&mut self) {
        self.counts = [0; 3];
        self.aura = [0; 3];
    }
    pub(super) fn reset(&mut self) {
        self.clear();
        self.tracks.fill(Track::default());
        self.fallen.fill(None);
    }
    pub(super) fn die(&mut self, pos: Vec3, yaw: f32, start: f32) {
        self.fallen[self.next] = Some(Fallen { pos, yaw, start });
        self.next = (self.next + 1) % 16;
    }
    fn pack(&mut self, l: usize, pos: Vec3, yaw: f32, m: Motion, t: f32) -> bool {
        let n = self.counts[l];
        if n == CAP {
            return false;
        }
        self.counts[l] += 1;
        let flash = (0.5 + 0.5 * (TAU * (2. * m.fuse + 4.25 * m.fuse * m.fuse)).sin()).powi(3)
            * smooth(m.fuse * 2.)
            * 0.88
            * (1. - smooth(m.cancel));
        for (i, j) in pose(pos, yaw, m).into_iter().enumerate() {
            let slot = if i == 6 {
                if !m.charged {
                    break;
                }
                self.aura[l] += 1;
                self.aura[l] - 1
            } else {
                n
            };
            self.items[(l * N + i) * CAP + slot] = Instance {
                basis: [
                    row(j.axes.0, i as f32),
                    row(j.axes.1, l as f32),
                    row(j.axes.2, m.fall),
                ],
                origin: row(j.offset, t),
                style: [m.fuse, flash, m.hit, m.blue],
            };
        }
        true
    }
    pub(super) fn add(&mut self, g: &Mob, eye: Vec3, t: f32) -> bool {
        self.add_at(g,eye,t,None)
    }
    pub(super) fn add_at(&mut self,g:&Mob,eye:Vec3,t:f32,native:Option<f32>)->bool{
        let start = (g.id.wrapping_mul(11400714819323198485) >> 56) as usize;
        let k = (0..CAP)
            .map(|i| (start + i) % CAP)
            .find(|&k| {
                self.tracks[k].key == Some(g.id)
                    || self.tracks[k].key.is_none()
                    || t - self.tracks[k].last > 2.
            })
            .unwrap_or(start);
        let m = self.tracks[k].sample_at(g, eye, t,native);
        self.pack(
            self.tracks[k].level,
            g.pos,
            g.yaw,
            m,
            t + (g.id % 23) as f32,
        )
    }
    pub(super) fn deaths(&mut self, eye: Vec3, t: f32) {
        for k in 0..16 {
            if let Some(f) = self.fallen[k] {
                let elapsed = t - f.start;
                if elapsed >= 0.84 {
                    self.fallen[k] = None;
                    continue;
                }
                self.pack(
                    lod((eye - f.pos).length()),
                    f.pos,
                    f.yaw,
                    Motion {
                        fall: smooth(elapsed / 0.84),
                        ..Default::default()
                    },
                    t,
                );
            }
        }
    }
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mobs::{charge_at_strike, MobKind};

    #[test]
    fn distance_bands_hold_on_return() {
        assert_eq!([lod(23.), lod(24.), lod(64.), lod(65.)], [0, 1, 1, 2]);
        for (prev, d, next) in [
            (0, 25., 0),
            (0, 26., 1),
            (1, 22., 1),
            (1, 21., 0),
            (1, 66., 1),
            (1, 67., 2),
            (2, 63., 2),
            (2, 62., 1),
        ] {
            assert_eq!(hysteresis(prev, d), next);
        }
    }

    #[test]
    fn eyes_and_ground_contact_survive_resampling() {
        let mut budget = 16000;
        for level in 0..3 {
            let mesh = sculpt::build(level);
            assert_eq!(mesh.spans.len(), 7);
            let tris = mesh.indices.len() / 3;
            assert!(tris <= budget);
            budget = tris / 2;
            let part = |i: usize| {
                mesh.indices[mesh.spans[i].start as usize..mesh.spans[i].end as usize]
                    .iter()
                    .map(|j| mesh.vertices[*j as usize])
            };
            for mat in [7, 8] {
                assert!(part(1).any(|v| v.material % 16 == mat));
            }
            assert!(part(0).any(|v| v.material % 16 == 6));
            for fuse in [0., 0.5, 1.] {
                let joints = pose(
                    Vec3::ZERO,
                    0.,
                    Motion {
                        fuse,
                        ..Default::default()
                    },
                );
                for i in 2..6 {
                    let foot = joints[i];
                    let low = part(i)
                        .map(|v| foot.offset.y + foot.axes.2.y * v.pos[2])
                        .fold(f32::INFINITY, f32::min);
                    assert!(low.abs() < 0.00001);
                }
            }
        }
    }

    #[test]
    fn cancellation_relaxes_scale() {
        let g = Mob::new(MobKind::Creeper, Vec3::ZERO, 41);
        let mut track = Track {
            key: Some(g.id),
            fuse: 1.,
            ..Default::default()
        };
        let mut prev = scale(1.);
        assert_eq!(prev, 1.16);
        for t in [0.1, 0.2, 0.3] {
            let m = track.sample(&g, Vec3::ZERO, t);
            assert!(scale(m.fuse) < prev);
            prev = scale(m.fuse);
        }
        assert_eq!(prev, 1.);
    }

    #[test]
    fn strike_aura_and_flash_are_local() {
        let mut mobs = [
            Mob::new(MobKind::Creeper, Vec3::ZERO, 41),
            Mob::new(MobKind::Creeper, V(4., 0., 0.), 42),
            Mob::new(MobKind::Zombie, Vec3::ZERO, 43),
        ];
        let mut track = Track::default();
        track.sample(&mobs[0], Vec3::ZERO, 0.);
        charge_at_strike(&mut mobs, Vec3::ZERO);
        assert_eq!(
            mobs.each_ref().map(|m| m.creeper_charged),
            [true, false, false]
        );
        let mut m = track.sample(&mobs[0], Vec3::ZERO, 0.1);
        assert!(m.blue > 0.);
        m.hit = 1.;
        m.fuse = 1.;
        let mut frame = Frame::default();
        frame.pack(0, Vec3::ZERO, 0., m, 0.);
        frame.pack(0, Vec3::ZERO, 0., Motion::default(), 0.);
        assert_eq!(frame.aura, [1, 0, 0]);
        for i in 0..6 {
            assert!(frame.items[i * CAP].style.iter().all(|x| *x > 0.));
            assert_eq!(frame.items[i * CAP + 1].style, [0.; 4]);
        }
        frame.clear();
        frame.pack(0, Vec3::ZERO, 0., Motion::default(), 0.);
        assert_eq!(frame.aura, [0; 3]);
    }
}

#[cfg(all(test,feature="qa-creeper-native-visual-clock"))]
#[test]
fn native_creeper_approved_rig_receives_clock_fraction_without_second_smoothing(){
    use crate::{creeper_fuse_native::Observation,mobs::MobKind};
    let mut m=Mob::new(MobKind::Creeper,Vec3::ZERO,71);
    let mut rng=crate::slime_spawn::SchedulerRandom::direct_reference_seed(17);
    assert!(crate::creeper_finalize::apply(&mut m,&mut rng));m.positive_ordinary_spawn();
    assert!(m.attach_native_creeper_entity(1));
    let o=Observation{identity:1,distance_sq:4.,visible:true};
    m.native_creeper_entity_step(1,Some(o),Some(o),true,true).unwrap();
    m.native_creeper_entity_step(2,Some(o),Some(o),true,true).unwrap();
    let f=m.native_creeper_visual_fraction(0.5).unwrap();assert_eq!(f,0.5/28.);
    let mut track=Track{key:Some(m.id),fuse:0.95,last:1.,..Default::default()};
    let pose=track.sample_at(&m,Vec3::ZERO,1.01,Some(f));
    assert_eq!(pose.fuse,f);assert_eq!(track.fuse,f);
    let mut frame=Frame::default();assert!(frame.add_at(&m,Vec3::ZERO,1.01,Some(f)));
    assert_eq!(frame.items[0].style[0],f);
    let legacy=Mob::new(MobKind::Creeper,Vec3::ZERO,72);assert!(legacy.native_creeper_visual_fraction(0.5).is_none());
    println!("CREEPER_NATIVE_RIG_CLOCK_OK actual_native_fraction=1 no_double_easing=1 approved_pack=1 legacy_absent=1");
}
