//! Esteira. Parent-local coordinates are right, forward, up.
use super::Vec3;
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 9;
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
    if d < 16. {
        0
    } else if d <= 32. {
        1
    } else {
        2
    }
}
const CAP: usize = 128;
pub(super) struct Frame {
    dust: Vec<crate::anim::Particle>,
    tracks: Vec<Track>,
    items: Vec<Instance>,
    counts: [[usize; N]; 3],
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            dust: Vec::with_capacity(CAP),
            tracks: vec![Track::default(); CAP * 3],
            items: vec![Instance::zeroed(); 3 * N * CAP],
            counts: [[0; N]; 3],
        }
    }
}
impl Frame {
    pub(super) fn emit(&mut self, system: &mut crate::anim::ParticleSystem) {
        for p in self.dust.drain(..) {
            system.spawn_particle(p);
        }
    }
    pub(super) fn clear(&mut self) {
        self.counts = [[0; N]; 3]
    }
    fn put(&mut self, l: usize, i: usize, p: Vec3, b: Basis, light: [f32; 2], color: u8) {
        let n = &mut self.counts[l][i];
        if *n >= CAP {
            return;
        }
        self.items[(l * N + i) * CAP + *n] = Instance {
            basis: [row(b.0, i as f32), row(b.1, light[0]), row(b.2, light[1])],
            origin: row(p, color as f32),
        };
        *n += 1;
    }
    pub(super) fn add(
        &mut self,
        m: &super::Mob,
        w: &crate::world::World,
        eye: Vec3,
        t: f32,
        light: [f32; 2],
    ) -> bool {
        let p = m.pos + V(0., m.def().height * 0.5, 0.);
        let wet = crate::block::is_water(w.get_block(p.block_pos()));
        let speed = (m.vel.length() / 6.).min(1.);
        let v = m.vel;
        let horizontal = (v.x * v.x + v.z * v.z).sqrt();
        let yaw = if horizontal > 0.2 {
            (-v.x).atan2(-v.z)
        } else {
            m.yaw
        };
        let pitch = v.y.atan2(horizontal.max(0.4)).clamp(-0.98, 0.98) * speed;
        let slot = m.id as usize % self.tracks.len();
        let idx = (0..8)
            .map(|k| (slot + k) % self.tracks.len())
            .find(|&k| self.tracks[k].id == Some(m.id))
            .or_else(|| {
                (0..8)
                    .map(|k| (slot + k) % self.tracks.len())
                    .find(|&k| self.tracks[k].id.is_none() || t - self.tracks[k].time > 1.)
            })
            .unwrap_or(slot);
        let tr = &mut self.tracks[idx];
        if tr.id != Some(m.id) || t - tr.time > 1. {
            *tr = Track {
                id: Some(m.id),
                time: t,
                wet,
                yaw,
                phase: (m.id % 31) as f32,
                ..Default::default()
            };
        }
        let dt = (t - tr.time).clamp(0., 0.1);
        let crossing = tr.wet != wet;
        if dt > 0. {
            let turn = (yaw - tr.yaw).sin() / dt;
            tr.bank += ((-turn * 0.17).clamp(-0.32, 0.32) - tr.bank) * (dt * 8.).min(1.);
            tr.phase = (tr.phase + dt * (1.4 + 7. * speed)) % std::f32::consts::TAU;
        }
        tr.time = t;
        tr.wet = wet;
        tr.yaw = yaw;
        if crossing && !wet && v.y > 1. {
            tr.leap = true
        }
        if wet || w.is_solid((m.pos - V(0., 0.05, 0.)).block_pos()) {
            tr.leap = false
        }
        let arc = if tr.leap {
            (1. - pitch.abs()).max(0.)
        } else {
            0.
        };
        let (sn, cs) = yaw.sin_cos();
        let forward = V(-sn, 0., -cs);
        let near = (eye - p).length() < 32.;
        if near && (crossing || wet && t >= tr.next) {
            tr.next = t + if speed > 0.7 { 0.08 } else { 1.35 };
            let count = if crossing {
                if wet {
                    18
                } else {
                    10
                }
            } else if speed > 0.7 {
                2
            } else {
                1
            };
            for n in 0..count {
                if self.dust.len() == CAP {
                    break;
                }
                let (s, c) = (n as f32 * 2.4).sin_cos();
                let pos = if crossing {
                    p + forward * if wet { 0.55 } else { 0. }
                } else if n == 0 {
                    p + forward * 0.65 + V(0., 0.27, 0.)
                } else {
                    p - forward
                };
                self.dust.push(crate::anim::Particle {
                    pos,
                    vel: if crossing {
                        V(s * 1.7, 1.8 + c, c * 1.7)
                    } else {
                        V(0., 0.65, 0.)
                    },
                    tile: crate::texture::TILE_SNOW,
                    tint: if n % 2 == 0 {
                        [0.62, 0.86, 1.]
                    } else {
                        [0.9, 0.97, 1.]
                    },
                    age: 0.,
                    life: 0.55,
                    size: 0.04,
                    gravity: if crossing { 7. } else { 0. },
                    drag: 0.1,
                });
            }
        }
        let (phase, bank) = (tr.phase, tr.bank);
        self.pose(
            p,
            eye,
            light,
            yaw,
            pitch,
            bank,
            phase,
            speed,
            arc,
            m.visual_scale(),
        )
    }
    fn pose(
        &mut self,
        p: Vec3,
        eye: Vec3,
        light: [f32; 2],
        yaw: f32,
        pitch: f32,
        bank: f32,
        phase: f32,
        speed: f32,
        arc: f32,
        scale: f32,
    ) -> bool {
        let l = lod((eye - p).length());
        if self.counts[l][0] >= CAP {
            return false;
        }
        let (sn, cs) = yaw.sin_cos();
        let root = Basis(V(cs, 0., -sn), V(-sn, 0., -cs), V(0., 1., 0.))
            .chain(Basis::rotate(pitch, bank, 0.));
        let gain = 0.12 + 0.88 * speed;
        for i in 0..N {
            let mut q = BASE[i];
            let j = [1, 0, 2, 3, 4, 5, 2, 1, 1][i];
            let wave = phase - j as f32 * 0.84;
            let amp = [0.034, 0.048, 0.068, 0.098, 0.139, 0.205][j] * gain;
            q[2] += amp * wave.sin();
            q[3] += gain * wave.cos() * [3., 4., 7., 11., 17., 27.][j];
            if i == 5 {
                q[3] += gain * 4. * (2. * wave).sin();
            }
            if i >= 7 {
                let sign = q[0].signum();
                let fold = (sign * bank).max(0.);
                q[3] = 0.;
                for k in 4..6 {
                    q[k] += (NADANDO[i][k] - q[k]) * (0.35 * speed + 0.12 * phase.sin())
                }
                q[4] += sign * fold * 40.;
                q[5] -= sign * fold * 28.;
            }
            for k in 0..6 {
                q[k] += (SALTANDO[i][k] - q[k]) * arc;
            }
            let b = root.chain(Basis::rotate(
                q[3].to_radians(),
                q[4].to_radians(),
                q[5].to_radians(),
            ));
            self.put(
                l,
                i,
                p + root.map(V(q[0], q[1], q[2])) * scale,
                Basis(b.0 * scale, b.1 * scale, b.2 * scale),
                light,
                0,
            );
        }
        true
    }
}
#[derive(Default, Clone, Copy)]
struct Track {
    id: Option<u64>,
    time: f32,
    yaw: f32,
    bank: f32,
    phase: f32,
    wet: bool,
    leap: bool,
    next: f32,
}
include!("poses.rs");
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[test]
fn esteira_wave() {
    let mut f = Frame::default();
    for n in 0..240 {
        f.clear();
        let t = n as f32 * 0.07;
        let arc = if n < 120 { 0. } else { t.sin().abs() };
        assert!(f.pose(Vec3::ZERO, Vec3::ZERO, [1., 0.], 0., 0., 0., t, 1., arc, 1.));
        for (i, j) in [(1, 0), (0, 2), (2, 3), (3, 4), (4, 5)] {
            let a = f.items[i * CAP].origin;
            let b = f.items[j * CAP].origin;
            assert_eq!(a[0], 0.);
            let dist = (a[1] - b[1]).hypot(a[2] - b[2]);
            assert!(dist < 0.48);
        }
    }
}
#[test]
fn esteira_lod() {
    assert_eq!([15., 16., 32., 33.].map(lod), [0, 1, 1, 2]);
    let tris = [0, 1, 2].map(|l| {
        let m = sculpt::build(l);
        assert!(m.spans.iter().all(|s| !s.is_empty()));
        m.indices.len() / 3
    });
    println!("ESTEIRA {tris:?}");
    assert!(tris[0] > tris[1] && tris[1] > tris[2]);
}
#[test]
fn esteira_school() {
    let mut f = Frame::default();
    for n in 0..CAP {
        assert!(f.pose(
            Vec3::ZERO,
            Vec3::ZERO,
            [1., 0.],
            0.,
            0.,
            0.,
            n as f32,
            1.,
            0.,
            1.
        ));
    }
    assert!(!f.pose(Vec3::ZERO, Vec3::ZERO, [1., 0.], 0., 0., 0., 0., 1., 0., 1.));
    assert_eq!(f.counts[0], [CAP; N]);
    let amplitude = |i: usize| {
        f.items[i * CAP..(i + 1) * CAP]
            .iter()
            .map(|v| (v.origin[1] - BASE[i][2]).abs())
            .fold(0f32, f32::max)
    };
    for (a, b) in [(1, 0), (0, 2), (2, 3), (3, 4), (4, 5)] {
        assert!(amplitude(a) < amplitude(b));
    }
    f.clear();
    assert_eq!(f.counts, [[0; N]; 3]);
}
