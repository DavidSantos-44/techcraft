//! Mare. Parent-local coordinates are right, forward, up.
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
const CAP: usize = 512;
pub(super) struct Frame {
    dust: Vec<crate::anim::Particle>,
    last: f32,
    items: Vec<Instance>,
    counts: [[usize; N]; 3],
}
impl Default for Frame {
    fn default() -> Self {
        Self {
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
        let center = m.pos + V(0., 0.4, 0.);
        let wet = crate::block::is_water(w.get_block(center.block_pos()));
        let time = t + (m.id % 137) as f32 * 0.13;
        if wet
            && (eye - center).length() < 16.
            && self.dust.len() < CAP
            && time.rem_euclid(1.26) < 0.12
        {
            self.dust.push(crate::anim::Particle {
                pos: center + V(0.36 * time.sin(), 0., 0.36 * time.cos()),
                vel: V(0.05, 0.64, 0.),
                tile: crate::texture::TILE_SNOW,
                tint: [0.63, 0.85, 1.],
                age: 0.,
                life: 0.9,
                size: 0.038,
                gravity: 0.,
                drag: 0.1,
            });
        }
        let v = m.vel;
        let moving = if wet { (v.length() / 0.8).min(1.) } else { 0. };
        let tilt = -(v.x * v.x + v.z * v.z).sqrt().atan2(v.y) * moving;
        let jet = if m.aggro_timer > 4.65 {
            1.
        } else {
            (0.5 - 0.5 * m.walk_phase.cos()).powi(2)
        };
        self.pose(
            center,
            eye,
            time,
            light,
            m.yaw,
            m.kind == super::MobKind::GlowSquid,
            tilt,
            jet,
            moving,
        )
    }
    fn pose(
        &mut self,
        p: Vec3,
        eye: Vec3,
        t: f32,
        light: [f32; 2],
        yaw: f32,
        glow: bool,
        tilt: f32,
        jet: f32,
        moving: f32,
    ) -> bool {
        let l = lod((eye - p).length());
        if self.counts[l][2] + 8 > CAP {
            return false;
        }
        let (sn, cs) = yaw.sin_cos();
        let root = Basis(V(cs, 0., -sn), V(-sn, 0., -cs), V(0., 1., 0.)).chain(Basis::rotate(
            tilt,
            0.,
            0.035 * (t * 1.4).sin(),
        ));
        let close = jet * moving;
        let head = p + root.2 * (0.02 * close) + V(0., 0.038 * (t * 1.6).sin() * (1. - moving), 0.);
        let radius = 1. - 0.105 * close + 0.015 * (t * 2.6).sin();
        let mantle = Basis(
            root.0 * radius,
            root.1 * radius,
            root.2 * (1. + 0.04 * close),
        );
        let col = glow as u8;
        self.put(
            l,
            0,
            head + root.2 * (0.24 - 0.01 * close),
            mantle,
            light,
            col,
        );
        self.put(l, 1, head, root, light, col);
        for n in 0..8 {
            let a = (n as f32 + 0.5) * std::f32::consts::FRAC_PI_4;
            let radial = root.chain(Basis::rotate(0., 0., a));
            let mut pin = head + radial.0 * (0.2 - 0.08 * close) - root.2 * 0.21;
            for k in 0..5 {
                let wave = (t * (2. + moving * 2.) + a - k as f32 * 0.72).sin();
                let bend = [0.36, 0.57, 0.17, -0.41, -0.82][k] * (1. - 0.84 * close);
                let sweep = bend + 0.42 * moving * (1. - jet) - 0.12 * close
                    + wave * (0.055 + 0.024 * k as f32) * (1. - 0.6 * close);
                let b = radial.chain(Basis::rotate(0.08 * wave, -sweep, 0.));
                // Restore the radius of thin limbs after conservative grid aggregation.
                let width = match (l, k) {
                    (2, 3..) => 0.32,
                    (2, _) | (1, 3..) => 0.5,
                    _ => 1.,
                };
                self.put(
                    l,
                    2 + k,
                    pin,
                    Basis(b.0 * width, b.1 * width, b.2),
                    light,
                    col,
                );
                pin = pin - b.2 * (7. / 32.);
            }
        }
        true
    }
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[test]
fn mare_chain() {
    let mut f = Frame::default();
    for frame in 0..100 {
        f.clear();
        let t = frame as f32 * 0.1;
        assert!(f.pose(
            Vec3::ZERO,
            V(0., 0., 1.),
            t,
            [1., 0.],
            t,
            frame % 2 == 0,
            -0.5,
            t.sin().abs(),
            1.
        ));
        assert_eq!(f.counts[0], [1, 1, 8, 8, 8, 8, 8]);
        for k in 2..6 {
            for n in 0..8 {
                let a = f.items[k * CAP + n];
                let b = f.items[(k + 1) * CAP + n];
                for axis in 0..3 {
                    assert!(
                        (a.origin[axis] - a.basis[2][axis] * 7. / 32. - b.origin[axis]).abs()
                            < 1e-5
                    )
                }
            }
        }
    }
}
#[test]
fn mare_lod() {
    assert_eq!([15., 16., 32., 33.].map(lod), [0, 1, 1, 2]);
    let counts = [0, 1, 2].map(|l| {
        let m = sculpt::build(l);
        assert!(m.spans.iter().all(|s| !s.is_empty()));
        m.spans
            .iter()
            .enumerate()
            .map(|(i, r)| r.len() / 3 * if i < 2 { 1 } else { 8 })
            .sum::<usize>()
    });
    println!("MARE {counts:?}");
    assert!(counts[0] > counts[1] && counts[1] > counts[2])
}
