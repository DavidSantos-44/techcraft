//! Iris. Parent-local coordinates are right, forward, up.
use super::Vec3;
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 14;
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
    dust: Vec<crate::anim::Particle>,
    last: f32,
    items: Vec<Instance>,
    counts: [[usize; N]; 3],
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            order: Vec::with_capacity(3 * CAP),
            dust: Vec::with_capacity(CAP),
            last: 0.,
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
    pub(super) fn add(
        &mut self,
        m: &super::Mob,
        w: &crate::world::World,
        eye: Vec3,
        t: f32,
        light: [f32; 2],
    ) -> bool {
        let wet = crate::block::is_water(
            w.get_block((m.pos + V(0., m.def().height * 0.5, 0.)).block_pos()),
        );
        let time = t + (m.id % 89) as f32 * 0.13;
        let flip = turn(m.axolotl_remaining());
        if wet
            && flip == 0.
            && (m.pos - eye).length() < 16.
            && self.dust.len() < CAP
            && time.rem_euclid(0.85) < 0.12
        {
            self.dust.push(crate::anim::Particle {
                pos: m.pos + V(-m.yaw.sin() * 0.82, 0.46, -m.yaw.cos() * 0.82),
                vel: V(0.08 * time.sin(), 0.53, 0.),
                tile: crate::texture::TILE_SNOW,
                tint: [0.63, 0.89, 1.],
                age: 0.,
                life: 0.85,
                size: 0.045,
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
            m.axolotl_variant(),
            wet,
            flip,
            m.vel.length().min(1.),
            m.walk_phase,
        )
    }
    fn pose(
        &mut self,
        p: Vec3,
        eye: Vec3,
        t: f32,
        light: [f32; 2],
        yaw: f32,
        color: u8,
        wet: bool,
        flip: f32,
        speed: f32,
        step: f32,
    ) -> bool {
        let l = lod((p - eye).length());
        if self.counts[l][0] >= CAP {
            return false;
        }
        let (sn, cs) = yaw.sin_cos();
        let live = 1. - flip;
        let root = Basis(V(cs, 0., -sn), V(-sn, 0., -cs), V(0., 1., 0.)).chain(Basis::rotate(
            0.,
            flip * std::f32::consts::PI,
            0.,
        ));
        let wave = if wet { t * 5.4 } else { step };
        let amp = live
            * (if wet {
                0.18 + speed * 0.82
            } else {
                0.25 * speed
            });
        let center = p + V(
            0.,
            if wet {
                0.46 + 0.1 * flip + 0.04 * wave.sin() * live
            } else {
                0.37
            },
            0.,
        );
        let body = root.chain(Basis::rotate(0., 0., -0.175 * amp * wave.sin()));
        let head = root.chain(Basis::rotate(
            0.,
            0.,
            0.14 * amp * (wave + 0.8).sin() + 0.105 * flip,
        ));
        let nose = center + body.map(V(0., 0.6, 0.02 * live));
        let tail = center + body.map(V(0., -0.46, 0.));
        let fin = root.chain(Basis::rotate(0., 0., 0.454 * amp * (wave - 1.4).sin()));
        for i in 0..N {
            let (pos, b) = match i {
                0 => (nose, head),
                1 => (center, body),
                2 | 13 => (tail, fin),
                3..=8 => {
                    let k = (i - 3) % 3;
                    let side = if i < 6 { -1. } else { 1. };
                    let offset = V(
                        side * [0.34, 0.36, 0.35][k],
                        [0.04, -0.04, -0.12][k],
                        [0.1, 0.02, -0.06][k],
                    );
                    let flutter = (t * 3.3 + i as f32 * 0.87).sin() * live;
                    (
                        nose + head.map(offset),
                        head.chain(Basis::rotate(
                            0.,
                            side * (flip * 0.48 + flutter * (0.09 + amp * 0.19)),
                            side * (flutter * 0.12 - flip * 0.35),
                        )),
                    )
                }
                _ => {
                    let side = if i % 2 == 1 { -1. } else { 1. };
                    let front = i < 11;
                    let offset = V(
                        side * if front { 0.26 } else { 0.24 },
                        if front { 0.32 } else { -0.32 },
                        -0.12,
                    );
                    let stroke = wave.sin() * if front { 1. } else { -1. } * live * speed;
                    (
                        center + body.map(offset),
                        body.chain(Basis::rotate(
                            if wet { 0. } else { side * stroke * 0.45 },
                            0.,
                            stroke * 0.41,
                        )),
                    )
                }
            };
            if i == 13 {
                self.order.push((
                    (tail - fin.1 * 0.3 - eye).length(),
                    l,
                    i,
                    ((l * N + i) * CAP + self.counts[l][i]) as u32,
                ))
            }
            self.put(l, i, pos, b, light, color);
        }
        true
    }
}
fn turn(left: f32) -> f32 {
    let x = (left.min(crate::mobs_restantes::AXOLOTL_PLAY_DEAD_SECS - left) / 0.35).clamp(0., 1.);
    x * x * (3. - 2. * x)
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[test]
fn iris_turn() {
    assert_eq!([10., 9., 1., 0.].map(turn), [0., 1., 1., 0.]);
    let mut f = Frame::default();
    for c in 0..5 {
        f.clear();
        f.pose(
            Vec3::ZERO,
            V(0., 1., 0.),
            1.,
            [1., 0.],
            0.,
            c,
            true,
            1.,
            1.,
            0.,
        );
        assert_eq!(f.order.len(), 1);
        assert_eq!(f.items[2 * CAP].origin, f.items[13 * CAP].origin);
        assert_eq!(f.items[0].origin[3], c as f32);
        assert!(f.items[0].basis[2][1] < -0.99);
    }
}
#[test]
fn iris_lod() {
    assert_eq!([15., 16., 32., 33.].map(lod), [0, 1, 1, 2]);
    let counts = [0, 1, 2].map(|l| {
        let m = sculpt::build(l);
        assert!(m.spans.iter().all(|s| !s.is_empty()));
        m.indices.len() / 3
    });
    println!("IRIS {counts:?}");
    assert!(counts[0] > counts[1] && counts[1] > counts[2])
}
