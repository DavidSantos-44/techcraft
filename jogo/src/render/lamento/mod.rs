//! Lamento. Parent-local coordinates are right, forward, up.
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
mod angles;
const CAP: usize = 96;
const OFF: [usize; N + 1] = [
    0,
    CAP,
    2 * CAP,
    3 * CAP,
    6 * CAP,
    65 * CAP,
    66 * CAP,
    75 * CAP,
    84 * CAP,
    93 * CAP,
    102 * CAP,
];
const STRIDE: usize = OFF[N];
#[derive(Default, Clone, Copy)]
struct Track {
    id: Option<u64>,
    level: usize,
    phase: f32,
    last: f32,
    heat: f32,
}
pub(super) struct Frame {
    items: Vec<Instance>,
    counts: [[usize; N]; 3],
    tracks: [Track; CAP],
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            items: vec![Instance::zeroed(); STRIDE * 3],
            counts: [[0; N]; 3],
            tracks: [Track::default(); CAP],
        }
    }
}
impl Frame {
    pub(super) fn clear(&mut self) {
        self.counts = [[0; N]; 3];
    }
    pub(super) fn reset(&mut self) {
        self.clear();
        self.tracks.fill(Track::default());
    }
    fn emit(&mut self, l: usize, k: usize, pos: Vec3, b: Basis, scale: f32, alpha: f32, hit: f32) {
        let n = &mut self.counts[l][k];
        if *n >= OFF[k + 1] - OFF[k] {
            return;
        }
        self.items[l * STRIDE + OFF[k] + *n] = Instance {
            basis: [
                row(b.0 * scale, 0.),
                row(b.1 * scale, 0.),
                row(b.2 * scale, 0.),
            ],
            origin: row(pos, 1.),
            style: [k as f32, alpha, hit, 0.],
        };
        *n += 1;
    }
    fn motes(&mut self, l: usize, center: Vec3, t: f32, attack: bool) {
        if l == 2 {
            return;
        }
        let n = if attack { 35 } else { 12 };
        for j in 0..n {
            let seed = j as f32 * 2.39996;
            let u = (t / if attack { 1. } else { 1.5 } + j as f32 / n as f32).fract();
            let a = seed + 0.17 * t;
            let p = center
                + V(
                    a.sin() * 2.67,
                    if attack { u * 3.8 - 2. } else { 1.1 - u * 3.7 },
                    a.cos() * 2.67,
                );
            let opacity = (u * std::f32::consts::PI).sin();
            self.emit(
                l,
                4,
                p,
                facing(a),
                0.7 + 0.35 * seed.sin(),
                opacity,
                if !attack {
                    0.
                } else if j % 4 == 0 {
                    1.
                } else {
                    2.
                },
            );
        }
    }
    pub(super) fn add(&mut self, h: &Mob, eye: Vec3, world: &crate::world::World) -> bool {
        let d = (eye - h.pos).length();
        let t = h.age;
        let (attack, charge) = face(h, d);
        let slot = self
            .tracks
            .iter()
            .position(|s| s.id == Some(h.id))
            .or_else(|| self.tracks.iter().position(|s| s.id.is_none()))
            .unwrap_or(h.id as usize % CAP);
        let state = &mut self.tracks[slot];
        if state.id != Some(h.id) || t < state.last {
            *state = Track {
                id: Some(h.id),
                level: lod(d),
                last: t,
                phase: t,
                heat: attack as u8 as f32,
            };
        }
        let dt = (t - state.last).min(0.5);
        state.level = hysteresis(state.level, d);
        state.heat += (attack as u8 as f32 - state.heat) * (dt * 6.).min(1.);
        state.phase += dt * (1. + state.heat * 1.25);
        state.last = t;
        let Track {
            phase,
            heat,
            level: l,
            ..
        } = *state;
        if self.counts[l][0] >= CAP {
            return false;
        }
        let f = h.pos;
        let floor = (0..22).find_map(|j| {
            let y = f.y.floor() as i32 - j;
            world
                .is_solid(crate::math::IVec3::new(
                    f.x.floor() as i32,
                    y,
                    f.z.floor() as i32,
                ))
                .then_some(y as f32 + 1.)
        });
        let mut center = f + V(
            0.09 * (t * 0.7).sin(),
            2.22 + 0.35 * (t * 1.3).sin(),
            0.07 * (t * 0.85).cos(),
        );
        if let Some(y) = floor {
            center.y = center.y.max(y + 5.12 + 0.35 * (t * 1.3).sin());
            let mut b = facing(0.);
            b.2 = b.2 * 0.002;
            self.emit(l, 5, V(center.x, y + 0.01, center.z), b, 53., 1., 0.);
        }
        let yaw = facing(h.yaw);
        let tilt = Basis::rotate(
            (h.vel.z * 0.022).clamp(-0.055, 0.055),
            (h.vel.x * 0.022).clamp(-0.055, 0.055),
            0.,
        );
        let base = facing(0.).chain(tilt).chain(Basis::rotate(0., 0., h.yaw));
        let hit = (h.hurt_timer * 2.).clamp(0., 0.8);
        self.emit(l, 0, center, base, 1., 1., hit);
        self.emit(l, if attack { 2 } else { 1 }, center, base, 1., 1., hit);
        if charge > 0. {
            self.emit(
                l,
                3,
                center + base.map(V(0., 2.05, -0.62)),
                yaw,
                charge,
                1.,
                0.,
            );
        }
        for i in 0..9 {
            let mut p = center + base.map(root(i));
            if l == 2 {
                self.emit(l, 9, p, base.chain(bend(i, 1, phase, heat)), 1., 1., hit);
            } else {
                for j in 0..3 {
                    let b = base.chain(bend(i, j, phase, heat));
                    self.emit(l, 6 + j, p, b, 1., 1., hit);
                    p = p - b.2 * 0.86;
                }
            }
        }
        self.motes(l, center, t + h.id.rem_euclid(17) as f32, attack);
        true
    }
    pub(super) fn shot(&mut self, p: &crate::endgame::Projectile, eye: Vec3) -> bool {
        let l = lod((p.pos - eye).length());
        if self.counts[l][3] >= OFF[4] - OFF[3] {
            return false;
        }
        let dir = p.vel.normalized();
        let q = p.pos + dir * (2.05 * (1. - p.age / 0.34).max(0.));
        self.emit(l, 3, q, facing(p.age * 4.), 1., 1., 0.);
        if l < 2 {
            for j in 0..16 {
                let v = j as f32;
                let a = v * 2.4 + p.age * 6.;
                self.emit(
                    l,
                    4,
                    q - dir * (0.55 + v * 0.09) + V(a.sin() * 0.22, v * 0.023, a.cos() * 0.22),
                    facing(a),
                    1.8 - v * 0.06,
                    1. - v / 16.,
                    if j % 3 == 0 { 1. } else { 2. },
                );
            }
        }
        true
    }
}
fn root(i: usize) -> Vec3 {
    V(
        (i % 3) as f32 * 1.12 - 1.12,
        (i / 3) as f32 * 1.12 - 1.12,
        -1.88,
    )
}
fn bend(i: usize, j: usize, phase: f32, heat: f32) -> Basis {
    let wave = phase * 1.75 + 2.4 * i as f32 - j as f32 * 0.83;
    let amp = [1.6, 5., 10.][j];
    let angle = |k: usize, v: f32| {
        let a = angles::REST[i][j][k];
        (a + heat * (angles::STRIKE[i][j][k] - a) + amp * v).to_radians()
    };
    Basis::rotate(angle(0, wave.sin()), angle(1, wave.cos()), 0.)
}
fn face(h: &Mob, d: f32) -> (bool, f32) {
    let cd = h.shoot_cooldown;
    let charging = matches!(h.state, MobState::Chase) && d <= 40. && cd < 1.;
    (
        charging || cd > 3.12,
        if charging { (1. - cd).sqrt() } else { 0. },
    )
}
fn hysteresis(last: usize, d: f32) -> usize {
    match last {
        0 if d < 26. => 0,
        1 if (22. ..50.).contains(&d) => 1,
        2 if d >= 46. => 2,
        _ => lod(d),
    }
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{mobs::MobKind, world::World};
    #[test]
    fn exclusive_faces_and_charge() {
        let mut h = Mob::new(MobKind::Ghast, V(0., 10., 0.), 3);
        let world = World::new(42);
        let mut frame = Frame::default();
        for (state, cd, open, orb) in [
            (MobState::Idle, 0., 0, 0),
            (MobState::Chase, 0.7, 1, 1),
            (MobState::Chase, 3.5, 1, 0),
            (MobState::Chase, 2.9, 0, 0),
        ] {
            frame.clear();
            h.state = state;
            h.shoot_cooldown = cd;
            assert!(frame.add(&h, h.pos, &world));
            assert_eq!(&frame.counts[0][..4], &[1, 1 - open, open, orb]);
            assert_eq!(&frame.counts[0][6..], &[9, 9, 9, 0]);
            assert!(frame.counts[0][4] > 0);
        }
        frame.clear();
        frame.add(&h, V(80., 10., 0.), &world);
        assert_eq!(&frame.counts[2][6..], &[0, 0, 0, 9]);
        assert_eq!(frame.counts[2][4], 0);
    }
    #[test]
    fn hysteresis_both_ways() {
        let mut level = 0;
        for (d, expected) in [
            (24., 0),
            (26., 1),
            (23., 1),
            (21., 0),
            (49., 2),
            (47., 2),
            (45., 1),
            (49., 1),
            (50., 2),
            (2., 0),
        ] {
            level = hysteresis(level, d);
            assert_eq!(level, expected);
        }
    }
    #[test]
    fn chains_stay_below_shell() {
        for i in 0..9 {
            for tick in 0..240 {
                for heat in [0., 0.25, 0.5, 0.75, 1.] {
                    let mut p = root(i);
                    for j in 0..3 {
                        let b = bend(i, j, tick as f32 * 0.034, heat);
                        let next = p - b.2 * 0.86;
                        assert!(next.length().is_finite() && next.z < p.z);
                        assert!(((next - p).length() - 0.86).abs() < 0.0001);
                        // Only the attachment collar at the root may overlap the underside.
                        if j > 0 {
                            assert!(p.z + 0.55 < -1.8125);
                        }
                        p = next;
                    }
                }
            }
        }
    }
    #[test]
    fn budget() {
        let mut previous = usize::MAX;
        for l in 0..3 {
            let m = sculpt::build(l);
            let n: Vec<_> = m.spans.iter().map(|s| s.len() / 3).collect();
            let shared = n[0] + 9 * n[6..].iter().sum::<usize>();
            let calm = shared + n[1];
            let attack = shared + n[2] + n[3];
            println!("Lamento {l} {n:?} calm {calm} attack {attack}");
            assert!(calm < previous && n[..6].iter().all(|&v| v > 0));
            assert_eq!(n[9] > 0, l == 2);
            for &idx in &m.indices[m.spans[0].start as usize..m.spans[0].end as usize] {
                let v = m.vertices[idx as usize];
                assert!(v.pos.iter().zip(v.normal).map(|(p, n)| p * n).sum::<f32>() > 1.5);
            }
            previous = calm;
        }
    }
}
