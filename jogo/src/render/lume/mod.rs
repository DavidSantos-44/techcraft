//! Lume. Parent-local coordinates are right, forward, up.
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
    pub(super) order: Vec<(f32, usize, usize, u32)>,
    look: Vec<(u64, f32, f32, f32)>,
    dust: Vec<crate::anim::Particle>,
    last: f32,
    deaths: Vec<(Vec3, f32, bool, f32)>,
    items: Vec<Instance>,
    counts: [[usize; N]; 3],
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            order: Vec::with_capacity(12 * CAP),
            look: Vec::with_capacity(CAP),
            dust: Vec::with_capacity(CAP),
            last: 0.,
            deaths: Vec::with_capacity(32),
            items: vec![Instance::zeroed(); 3 * N * CAP],
            counts: [[0; N]; 3],
        }
    }
}
impl Frame {
    pub(super) fn emit(&mut self, system: &mut crate::anim::ParticleSystem, t: f32) {
        if t - self.last < 0.09 {
            return;
        }
        self.last = t;
        for p in self.dust.drain(..) {
            system.spawn_particle(p);
        }
    }
    pub(super) fn clear(&mut self) {
        self.order.clear();
        self.dust.clear();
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
    pub(super) fn die(&mut self, p: Vec3, m: Option<&super::Mob>, t: f32) {
        if self.deaths.len() < 32 {
            self.deaths.push((p, m.map_or(0., |m| m.yaw), false, t))
        }
    }
    pub(super) fn fallen(&mut self, eye: Vec3, t: f32) {
        self.look.retain(|r| t - r.2 < 0.5 && t >= r.2);
        self.deaths.retain(|d| (0.0..0.65).contains(&(t - d.3)));
        for j in 0..self.deaths.len() {
            let (p, y, _, s) = self.deaths[j];
            self.pose(
                p,
                eye,
                t,
                [0.7, 0.],
                y,
                false,
                false,
                0.,
                0.,
                true,
                (t - s) / 0.65,
            );
        }
    }
    pub(super) fn add(
        &mut self,
        m: &super::Mob,
        eye: Vec3,
        t: f32,
        light: [f32; 2],
    ) -> Option<Vec3> {
        let mut lag = 0.;
        let speed = m.vel.length();
        let mut lift = m.vel.y.max(0.);
        if let Some((_, last, at, prev)) = self.look.iter_mut().find(|r| r.0 == m.id) {
            let dt = (t - *at).max(0.);
            let diff = *last - m.yaw;
            lag = diff.sin().atan2(diff.cos()) * (-8. * dt).exp();
            *last = m.yaw + lag;
            *at = t;
            lift += (speed - *prev).max(0.) * 4.;
            *prev = speed;
        } else if self.look.len() < CAP {
            self.look.push((m.id, m.yaw, t, speed))
        }
        let dance = m.allay_dancing();
        let held = m.allay_given().or(m.allay_carry()).is_some();
        let time = t + (m.id % 107) as f32 * 0.19;
        if (eye - m.pos).length() < 24. && self.dust.len() < CAP {
            let note = dance && (time * 9.).sin() > 0.85;
            // The shared note tile is transparent without an external pack.
            // Draw a small ascending quaver from the existing particle pool.
            if note && self.dust.len() + 9 < CAP {
                let dir = eye - m.pos;
                let right = V(dir.z, 0., -dir.x);
                let right = right * (0.034 / right.length().max(0.01));
                for (x, y) in [
                    (0, 0),
                    (1, 0),
                    (0, 1),
                    (1, 1),
                    (1, 2),
                    (1, 3),
                    (1, 4),
                    (2, 4),
                    (3, 3),
                ] {
                    self.dust.push(crate::anim::Particle {
                        pos: m.pos
                            + V(
                                time.cos() * 0.64,
                                0.72 + y as f32 * 0.034,
                                time.sin() * 0.64,
                            )
                            + right * x as f32,
                        vel: V(0., 0.75, 0.),
                        tile: crate::texture::TILE_SNOW,
                        tint: [0.52, 0.8, 1.],
                        age: 0.,
                        life: 0.8,
                        size: 0.039,
                        gravity: 0.,
                        drag: 0.,
                    });
                }
            }
            self.dust.push(crate::anim::Particle {
                pos: m.pos + V(time.cos() * 0.55, 0.35, time.sin() * 0.55),
                vel: V(0., 0.68, 0.),
                tile: crate::texture::TILE_SNOW,
                tint: [0.3, 0.92, 1.],
                age: 0.,
                life: 0.84,
                size: 0.026,
                gravity: 0.,
                drag: 0.1,
            });
        }
        self.pose(
            m.pos,
            eye,
            time,
            light,
            m.yaw,
            held,
            dance,
            lag,
            lift.min(1.),
            m.hurt_timer > 0.,
            0.,
        )
    }
    fn pose(
        &mut self,
        p: Vec3,
        eye: Vec3,
        t: f32,
        light: [f32; 2],
        yaw: f32,
        held: bool,
        dance: bool,
        lag: f32,
        lift: f32,
        hurt: bool,
        death: f32,
    ) -> Option<Vec3> {
        let l = lod((eye - p).length());
        if self.counts[l][0] >= CAP {
            return None;
        }
        let beat = (t * 6.).sin();
        let d = dance as u8 as f32;
        let (sn, cs) = (yaw + death * 5.).sin_cos();
        let root = Basis(V(cs, 0., -sn), V(-sn, 0., -cs), V(0., 1., 0.)).chain(Basis::rotate(
            -0.09 * lift,
            death * 1.55 + 0.14 * d * beat + 0.035 * (t * 2.).sin(),
            -0.245 * d * beat,
        ));
        let origin = p + V(
            0.,
            0.06 * (t * 2.8).sin() + 0.08 * d - 0.45 * death * death,
            0.,
        );
        for i in 0..N {
            let side = if i % 2 == 0 { -1. } else { 1. };
            let (offset, b) = match i {
                0 => (
                    V(0., 0., 0.92),
                    Basis::rotate(
                        -0.07 * (t * 2.).sin(),
                        0.09 * d * beat,
                        lag.clamp(-0.6, 0.6) + 0.13 * t.sin(),
                    ),
                ),
                1 => (V(0., 0., 0.55), Basis::rotate(0., 0., 0.)),
                2 | 3 => {
                    let (pitch, roll) = if dance && i == 2 {
                        (0.3, -2.25 + beat * 0.3)
                    } else if dance {
                        (0.75, -1.45)
                    } else if held {
                        (0.82, side * 0.42)
                    } else {
                        (0.13 * beat, -side * 0.55)
                    };
                    (V(side * 0.155, 0., 0.68), Basis::rotate(pitch, roll, 0.))
                }
                4 | 5 => (
                    V(side * 0.085, 0., 0.38),
                    Basis::rotate(side * beat * (0.16 + 0.12 * d), -side * 0.08, 0.),
                ),
                _ => {
                    let upper = i < 8;
                    let flap = (t * (24. + 8. * d) + if upper { 0. } else { 1.1 }).sin();
                    let yaw = side * (-0.44 + flap * (0.39 + 0.32 * lift));
                    (
                        V(
                            side * if upper { 0.1 } else { 0.09 },
                            -0.15,
                            if upper { 0.74 } else { 0.54 },
                        ),
                        Basis::rotate(
                            0.,
                            -side * (if upper { 0.35 } else { 0.21 } + flap * 0.16),
                            yaw,
                        ),
                    )
                }
            };
            let pos = origin + root.map(offset);
            let axes = root.chain(b);
            if i >= 6 {
                let center = pos
                    + axes.0 * (side * if i < 8 { 0.44 } else { 0.31 })
                    + axes.2 * if i < 8 { 0.11 } else { -0.14 };
                let idx = ((l * N + i) * CAP + self.counts[l][i]) as u32;
                self.order.push(((center - eye).length(), l, i, idx));
            }
            self.put(
                l,
                i,
                pos,
                axes,
                light,
                hurt as u8 + 2 * (i == 0 && t.rem_euclid(4.7) < 0.13) as u8,
            );
        }
        Some(origin + root.map(V(0.45 * d, 0.30, 0.50 + 0.14 * d)))
    }
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[test]
fn lume_pose() {
    let mut f = Frame::default();
    for j in 0..100 {
        f.clear();
        f.pose(
            Vec3::ZERO,
            V(0., 0., 2.),
            j as f32 * 0.1,
            [1., 0.],
            0.,
            true,
            j % 2 == 0,
            0.,
            1.,
            false,
            0.,
        );
        assert_eq!(f.order.len(), 4);
        for &(_, _, _, idx) in &f.order {
            let [x, y, z, _] = f.items[idx as usize].basis[0];
            assert!((x * x + y * y + z * z - 1.).abs() < 1e-5)
        }
    }
}
#[test]
fn lume_lod() {
    assert_eq!([15., 16., 32., 33.].map(lod), [0, 1, 1, 2]);
    let counts = [0, 1, 2].map(|l| {
        let m = sculpt::build(l);
        assert!(m.spans.iter().all(|s| !s.is_empty()));
        m.indices.len() / 3
    });
    println!("LUME {counts:?}");
    assert!(counts[0] > counts[1] && counts[1] > counts[2])
}
