//! Ambar. Parent-local coordinates are right, forward, up.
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
    order: Vec<(f32, usize, usize, u32)>,
    deaths: Vec<(Bee, f32)>,
    items: Vec<Instance>,
    counts: [[usize; N]; 3],
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            dust: Vec::with_capacity(CAP),
            tracks: vec![Track::default(); CAP * 3],
            order: Vec::with_capacity(12 * CAP),
            deaths: Vec::with_capacity(32),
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
        self.order.clear();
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
    pub(super) fn begin(&mut self, eye: Vec3, t: f32) {
        self.clear();
        self.deaths
            .retain(|&(_, at)| (0. ..0.48).contains(&(t - at)));
        for j in 0..self.deaths.len() {
            let (b, at) = self.deaths[j];
            let age = t - at;
            self.pose(
                b.pos - V(0., 5. * age * age, 0.),
                eye,
                [1., 0.],
                b.yaw,
                t,
                1.,
                0.,
                0.,
                1.,
                false,
                b.nectar,
                b.phase == Phase::Stung,
                age < 0.10,
                age * 8.,
                0.,
            );
        }
    }
    pub(super) fn hit(&mut self, b: Bee, t: f32) {
        let k = b.id as usize % self.tracks.len();
        self.tracks[k].flash = t + 0.12;
        if b.health <= 0. && self.deaths.len() < 32 {
            self.deaths.push((b, t));
            self.grains(b.pos, 12);
        }
    }
    fn grains(&mut self, p: Vec3, count: usize) {
        for i in 0..count {
            if self.dust.len() >= CAP {
                break;
            }
            let (s, c) = (i as f32 * 2.4).sin_cos();
            self.dust.push(crate::anim::Particle {
                pos: p,
                vel: V(s, 0.35, c) * if count == 1 { 0.18 } else { 1. },
                tile: crate::texture::TILE_SNOW,
                tint: [1., 0.65, 0.03],
                age: 0.,
                life: 0.55,
                size: 0.035,
                gravity: 4.,
                drag: 0.2,
            });
        }
    }
    pub(super) fn add(&mut self, b: &Bee, eye: Vec3, t: f32, light: [f32; 2], scale: f32) -> bool {
        let k = b.id as usize % self.tracks.len();
        let r = &mut self.tracks[k];
        if r.id != Some(b.id) || t - r.time > 1. {
            *r = Track {
                id: Some(b.id),
                pos: b.pos,
                yaw: b.yaw,
                time: t,
                beat: b.id as f32 % 6.,
                ..Default::default()
            };
        }
        let dt = (t - r.time).clamp(0., 0.1);
        let distance = (eye - b.pos).length();
        let angry = b.phase == Phase::Angry;
        let stung = b.phase == Phase::Stung;
        let landing = b.phase == Phase::Pollinate
            || (b.phase == Phase::Return
                && b.hive.is_some_and(|h| {
                    (b.pos - V(h.x as f32 + 0.5, h.y as f32 + 0.5, h.z as f32 + 0.5)).length()
                        < 1.45
                }));
        if dt > 0. {
            let d = (b.pos - r.pos).length();
            r.speed += ((d / dt / 2.5).min(1.) - r.speed) * (dt * 6.);
            r.fold += ((landing as u8 as f32) - r.fold) * (dt * 9.);
            r.turn += (((b.yaw - r.yaw).sin() / dt).clamp(-2., 2.) - r.turn) * (dt * 7.);
            r.beat = (r.beat + dt * 86. * (1. - r.fold)) % std::f32::consts::TAU;
        }
        r.yaw = b.yaw;
        r.pos = b.pos;
        r.time = t;
        let falling = if stung {
            (b.timer as f32 - 1190.).max(0.) / 10.
        } else {
            0.
        };
        let shed = b.nectar && t >= r.next && distance < 32. && !landing;
        if shed {
            r.next = t + 0.18;
        }
        let burst = falling > 0.8 && !r.burst;
        if burst {
            r.burst = true;
        }
        let (speed, fold, turn, flash, beat) = (r.speed, r.fold, r.turn, t < r.flash, r.beat);
        if shed {
            self.grains(b.pos - V(0., 0.4 * scale, 0.), 1);
        }
        if burst {
            self.grains(b.pos - V(0., falling, 0.), 10);
        }
        self.pose(
            b.pos - V(0., falling * falling, 0.),
            eye,
            light,
            b.yaw,
            t + 0.37 * (b.id % 97) as f32,
            scale,
            speed,
            turn,
            fold,
            angry,
            b.nectar,
            stung,
            flash,
            falling * 4.,
            beat,
        )
    }
    fn pose(
        &mut self,
        p: Vec3,
        eye: Vec3,
        light: [f32; 2],
        yaw: f32,
        t: f32,
        scale: f32,
        speed: f32,
        turn: f32,
        fold: f32,
        angry: bool,
        pollen: bool,
        stung: bool,
        flash: bool,
        spin: f32,
        beat: f32,
    ) -> bool {
        let l = lod((eye - p).length());
        if self.counts[l][0] >= CAP {
            return false;
        }
        let strike = if angry {
            ((1.65 - (eye - p).length()) / 0.8).clamp(0., 1.)
        } else {
            0.
        };
        let (sn, cs) = yaw.sin_cos();
        let root = Basis(V(cs, 0., -sn), V(-sn, 0., -cs), V(0., 1., 0.)).chain(Basis::rotate(
            0.,
            spin - turn * 0.13,
            strike * std::f32::consts::PI,
        ));
        let center =
            p + V(
                0.,
                scale * (0.05 * (t * 3.).sin() * (1. - fold) - 0.11 * fold),
                0.,
            ) + V(-sn, 0., -cs) * (0.14 * strike);
        let flags = angry as u8
            + 2 * ((!angry && t.rem_euclid(4.3) < 0.095 && t > 0.1) as u8)
            + 4 * flash as u8;
        for i in 0..N {
            if (i == 4 && stung) || (i == 11 && !pollen) || (i >= 14 && (l == 2 || fold > 0.75)) {
                continue;
            }
            let k = if i >= 14 { i - 2 } else { i };
            let mut q = BASE[k];
            for j in 0..6 {
                q[j] = if angry {
                    BRAVA[k][j]
                } else {
                    q[j] + speed * (VOANDO[k][j] - q[j])
                };
            }
            let mut bits = flags;
            match i {
                0 => q[5] += turn * 6. + (2. * t).sin() * 4.,
                2 | 3 => q[3] += 8. * (6. * t + i as f32).sin(),
                4 => {
                    q[2] = if angry { 0.59 } else { 0.55 + speed * 0.06 };
                    q[3] = if angry { -26. } else { 0. };
                }
                5..=10 => q[3] += 9. * (5. * t + i as f32).sin() * (1. - fold),
                11 => {
                    q[2] = if angry { 0.64 } else { 0.6 + speed * 0.12 };
                    q[3] = if angry { 6. } else { speed * 8. };
                }
                12..=15 => {
                    let side = if i % 2 == 0 { -1. } else { 1. };
                    let phase = beat + side * 0.058;
                    let stroke = if i >= 14 {
                        -35. * phase.sin().signum()
                    } else {
                        35. * phase.sin()
                    };
                    q[4] = -side * ((28. + stroke) * (1. - fold) + 6. * fold);
                    q[5] = -side * 63. * fold;
                    bits = if i >= 14 { 24 } else { 8 };
                }
                _ => {}
            }
            let b = root.chain(Basis::rotate(
                q[3].to_radians(),
                q[4].to_radians(),
                q[5].to_radians(),
            ));
            let at = center + root.map(V(q[0], q[1], q[2] - 0.6)) * scale;
            if i >= 12 {
                let centroid =
                    at + b.map(V(if i % 2 == 0 { -0.44 } else { 0.44 }, -0.22, 0.)) * scale;
                let idx = ((l * N + i) * CAP + self.counts[l][i]) as u32;
                self.order.push(((centroid - eye).length(), l, i, idx));
            }
            self.put(
                l,
                i,
                at,
                Basis(b.0 * scale, b.1 * scale, b.2 * scale),
                light,
                bits,
            );
        }
        true
    }
}
use crate::bee::{Bee, Phase};
#[derive(Clone, Copy, Default)]
struct Track {
    id: Option<u32>,
    time: f32,
    pos: Vec3,
    yaw: f32,
    speed: f32,
    turn: f32,
    fold: f32,
    next: f32,
    flash: f32,
    beat: f32,
    burst: bool,
}
include!("poses.rs");
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[test]
fn ambar_lod() {
    let tris = [0, 1, 2].map(|l| {
        let m = sculpt::build(l);
        assert!(m.spans.iter().all(|s| !s.is_empty()));
        let sum = |r: std::ops::Range<usize>| m.spans[r].iter().map(|s| s.len() / 3).sum::<usize>();
        let base = sum(0..11) + sum(12..14);
        println!(
            "AMBAR {l} base {base} voo {} polen {}",
            base + if l == 2 { 0 } else { sum(14..16) },
            base + sum(11..12)
        );
        base
    });
    assert!(tris[0] > tris[1] && tris[1] > tris[2]);
}
#[test]
fn ambar_states() {
    let mut f = Frame::default();
    for i in 0..120 {
        f.clear();
        let t = i as f32 / 60.;
        let far = i >= 100;
        f.pose(
            Vec3::ZERO,
            V(0., 0., if far { 40. } else { 4. }),
            [1., 0.],
            0.,
            t,
            1.,
            0.,
            0.,
            0.,
            i < 40,
            i >= 40,
            i >= 80,
            false,
            0.,
            t * 86.,
        );
        let l = if far { 2 } else { 0 };
        assert_eq!(f.counts[l][4], (i < 80) as usize);
        assert_eq!(f.counts[l][11], (i >= 40) as usize);
        assert_eq!(f.order.len(), if far { 2 } else { 4 });
        assert_eq!(f.items[l * N * CAP].origin[3] as u8 & 1, (i < 40) as u8);
    }
}
#[test]
fn ambar_colony() {
    let mut b = Bee {
        id: 7,
        pos: V(0., 1., 0.),
        hive: None,
        flower: None,
        phase: Phase::Pollinate,
        nectar: false,
        timer: 0,
        health: 10.,
        yaw: 0.,
        crop_cooldown: 0,
        fertilized: 0,
    };
    let mut f = Frame::default();
    for n in 0..45 {
        let t = n as f32 / 60.;
        f.begin(Vec3::ZERO, t);
        assert!(f.add(&b, Vec3::ZERO, t, [1., 0.], 1.));
    }
    assert_eq!(f.order.len(), 2);
    b.phase = Phase::Return;
    b.nectar = true;
    f.begin(Vec3::ZERO, 1.);
    f.add(&b, Vec3::ZERO, 1., [1., 0.], 1.);
    assert_eq!(f.counts[0][11], 1);
    assert!(!f.dust.is_empty());
    b.health = 0.;
    f.hit(b, 1.);
    f.begin(Vec3::ZERO, 1.05);
    assert_eq!(f.counts[0][0], 1);
    f.begin(Vec3::ZERO, 1.6);
    assert_eq!(f.counts[0][0], 0);
}
