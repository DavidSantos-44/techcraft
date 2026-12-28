//! Geodo. Parent-local coordinates are right, forward, up.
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
    items: Vec<Instance>,
    counts: [[usize; N]; 3],
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            items: vec![Instance::zeroed(); 3 * N * CAP],
            counts: [[0; N]; 3],
        }
    }
}
fn pose(open: f32, attack: f32, t: f32) -> (f32, f32) {
    let idle = 20. + 3. * (t * 2.).sin();
    (
        open * (idle + (62. - idle) * attack),
        0.4 + open * (0.26 + 0.14 * attack),
    )
}
impl Frame {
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
        p: Vec3,
        eye: Vec3,
        t: f32,
        light: [f32; 2],
        up: Vec3,
        open: f32,
        attack: f32,
        color: u8,
        death: f32,
    ) {
        let l = lod((eye - p).length());
        let front = if up.z.abs() < 0.5 {
            V(0., 0., 1.)
        } else {
            V(0., 1., 0.)
        };
        let b = Basis(front.cross(up), front, up);
        let (angle, z) = pose(open, attack, t);
        let floor = p - up * 0.14;
        self.put(l, 0, floor, b, light, color);
        self.put(
            l,
            1,
            floor + up * 0.5 - front * 0.5,
            b.chain(Basis::rotate((angle + 18. * death).to_radians(), 0., 0.)),
            light,
            color,
        );
        if open > 0.01 {
            self.put(
                l,
                2,
                floor
                    + up * (z - 0.36 - death * death * 0.4)
                    + front * (attack * 0.1 + death * 0.45),
                b.chain(Basis::rotate(-death, 0., 0.)),
                light,
                10,
            )
        }
        for i in 0..6 {
            let a = i as f32 * std::f32::consts::TAU / 6.;
            let wave = (t * 2. + i as f32 * std::f32::consts::PI).sin() * 0.14;
            let r = b.chain(Basis::rotate(wave, 0., a));
            self.put(l, i + 3, floor + r.1 * 0.32, r, light, color)
        }
        if l < 2 {
            for i in 0..6 {
                let a = i as f32 * 2.4 + t * 0.5;
                let h = (t * 0.48 + i as f32 / 6.).fract();
                self.spark(l, floor + b.map(V(a.cos() * 0.78, a.sin() * 0.78, h)), h)
            }
        }
    }
    fn spark(&mut self, l: usize, p: Vec3, h: f32) {
        let s = 0.55 * (1. - h);
        self.put(
            l,
            10,
            p,
            Basis(V(s, 0., 0.), V(0., s, 0.), V(0., 0., s)),
            [1., 1.],
            10,
        )
    }
    pub(super) fn bolt(&mut self, p: Vec3, v: Vec3, eye: Vec3, t: f32) {
        let l = lod((eye - p).length());
        self.put(l, 9, p, Basis::rotate(1.57, t * 3., t), [1., 1.], 10);
        if l < 2 {
            for i in 1..6 {
                let h = i as f32 / 6.;
                self.spark(
                    l,
                    p - v * (h * 2.) + V(0., (t * 16. + h * 9.).sin() * 0.04, 0.),
                    h,
                )
            }
        }
    }
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[test]
fn articulation() {
    assert_eq!(pose(0., 0., 0.), (0., 0.4));
    let (angle, height) = pose(1., 1., 0.);
    assert_eq!(angle, 62.);
    assert!((height - 0.8).abs() < 1e-6);
    assert!((pose(1., 0., 0.).1 - 0.66).abs() < 0.001);
    assert_eq!([15.99, 16., 32., 32.01].map(lod), [0, 1, 1, 2]);
    let counts = [0, 1, 2].map(|l| sculpt::build(l).indices.len() / 3);
    println!("GEODO triangles {counts:?}");
    assert!(counts[0] > counts[1] && counts[1] > counts[2]);
}
