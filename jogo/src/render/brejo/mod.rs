//! Brejo. Parent-local coordinates are right, forward, up.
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
const CAP: usize = 64;
pub(super) struct Frame {
    enabled: bool,
    origin: Option<Vec3>,
    dust: Vec<crate::anim::Particle>,
    last: f32,
    items: Vec<Instance>,
    counts: [[usize; N]; 3],
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            enabled: std::env::var_os("TECHCRAFT_BREJO").is_some(),
            origin: None,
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
    // Opt-in, visual-only actors. No persistence or simulation IDs.
    pub(super) fn scene(&mut self, w: &crate::world::World, eye: Vec3, t: f32) {
        self.clear();
        if !self.enabled {
            return;
        }
        let origin = *self.origin.get_or_insert(eye + V(0., 0., -5.));
        for j in 0..5 {
            let x = origin.x + (j as f32 - 2.) * 2.;
            let z = origin.z;
            let h = w.surface_height(x.floor() as i32, z.floor() as i32);
            if h < 0 {
                continue;
            }
            let mut p = V(x, h as f32 + 1., z);
            let mut wet = false;
            for _ in 0..64 {
                if !crate::block::is_water(w.get_block(p.block_pos())) {
                    break;
                }
                wet = true;
                p.y += 1.;
            }
            let swim = if wet || j >= 3 { 1. } else { 0. };
            if wet {
                p.y -= 0.56;
            }
            let phase = t.rem_euclid(3.);
            let jump = if j == 1 {
                (1. - ((phase - 1.) / 0.42).powi(2)).max(0.)
            } else {
                0.
            };
            let squat = if j == 1 {
                (1. - ((phase - 1.).abs() - 0.48).abs() / 0.12).max(0.)
            } else {
                0.
            };
            let reach = if j == 2
                && (0..=38).all(|k| !w.is_solid((p + V(0., 0.4, 0.6 + k as f32 / 32.)).block_pos()))
            {
                tongue(phase)
            } else {
                0.
            };
            if wet
                && ((j == 1 && (0.58..0.70).contains(&phase))
                    || (t + j as f32).rem_euclid(0.9) < 0.12)
            {
                self.dust.push(crate::anim::Particle {
                    pos: p + V(0.4, 0.55, -0.35),
                    vel: V(0.4, 1., -0.3),
                    tile: crate::texture::TILE_SNOW,
                    tint: [0.45, 0.78, 1.],
                    age: 0.,
                    life: 0.4,
                    size: 0.04,
                    gravity: 4.,
                    drag: 0.1,
                });
            }
            self.pose(p, eye, t, [0, 1, 2, 0, 3][j], jump, swim, reach, squat);
        }
    }
    fn pose(
        &mut self,
        p: Vec3,
        eye: Vec3,
        t: f32,
        color: u8,
        jump: f32,
        swim: f32,
        reach: f32,
        squat: f32,
    ) {
        let l = lod((eye - p).length());
        let root = Basis(V(-1., 0., 0.), V(0., 0., 1.), V(0., 1., 0.));
        let light = [1., 0.];
        if color == 3 {
            let head = p + V(0.04 * (5. * t).sin(), 0.45, 0.);
            self.put(
                l,
                11,
                head,
                root.chain(Basis::rotate(0., 0., 0.15 * (6. * t).sin())),
                light,
                color,
            );
            self.put(
                l,
                12,
                head - root.1 * 0.15,
                root.chain(Basis::rotate(0., 0., 0.55 * (6. * t - 1.).sin())),
                light,
                color,
            );
            return;
        }
        let pulse = (6. * t).sin() * 0.025
            + 0.15
                * (1. - (t.rem_euclid(3.) - 1.47).abs() * 8.).max(0.)
                * (reach > 0.) as u8 as f32;
        for i in 0..10 {
            let sign = if i % 2 == 0 { -1. } else { 1. };
            let paddle = if i >= 4 {
                0.76 + sign * 0.24 * (7. * t).sin()
            } else {
                1.
            };
            let mut q = BASE[i];
            for k in 0..6 {
                let a = q[k] + (NADANDO[i][k] - q[k]) * swim * paddle;
                let b = a + (PULANDO[i][k] - a) * jump;
                q[k] = b + (LINGUA[i][k] - b) * reach;
            }
            if i < 4 {
                q[2] -= 0.085 * squat;
                q[2] += 0.023 * swim * (5. * t).sin();
            }
            if i == 6 || i == 7 {
                q[3] += 18. * squat;
            }
            if i == 1 {
                q[3] += 1.6 * (t * 2.).sin();
            }
            if i == 2 || i == 3 {
                q[5] += ((p.x - eye.x) * 2.).clamp(-9., 9.);
            }
            let mut b = root.chain(Basis::rotate(
                q[3].to_radians(),
                q[4].to_radians(),
                q[5].to_radians(),
            ));
            if i == 1 {
                b.2 = b.2 * (1. + pulse);
            }
            if i == 2 || i == 3 {
                let blink = (1. - (t.rem_euclid(4.7) - 2.).abs() * 9.).max(0.);
                b.2 = b.2 * (1. - 0.88 * blink);
                q[2] -= 0.11 * blink;
            }
            self.put(l, i, p + root.map(V(q[0], q[1], q[2])), b, light, color);
        }
        if reach > 0. {
            let mouth = p + V(0., 0.40, 0.64);
            self.put(
                l,
                10,
                mouth,
                Basis(root.0, root.1 * reach, root.2),
                light,
                color,
            );
            let d = if t.rem_euclid(3.) < 1.2 { 1. } else { reach };
            self.put(l, 13, mouth + root.1 * (d + 0.04), root, light, color);
        }
    }
}
fn tongue(t: f32) -> f32 {
    ((t - 1.) * 7.).min((1.5 - t) * 4.).clamp(0., 1.)
}
include!("poses.rs");
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[test]
fn brejo_lod() {
    assert_eq!([15., 16., 32., 33.].map(lod), [0, 1, 1, 2]);
    let sizes = [0, 1, 2].map(|l| {
        let m = sculpt::build(l);
        assert!(m.spans.iter().all(|s| !s.is_empty()));
        let tri = |r: std::ops::Range<usize>| m.spans[r].iter().map(|s| s.len() / 3).sum::<usize>();
        println!(
            "BREJO {l} adulto {} lingua {} girino {}",
            tri(0..10),
            tri(10..11),
            tri(11..13)
        );
        tri(0..10)
    });
    assert!(sizes[0] > sizes[1] && sizes[1] > sizes[2]);
}
#[test]
fn brejo_motion() {
    let mut f = Frame::default();
    for i in 0..300 {
        let t = i as f32 / 100.;
        f.clear();
        for c in 0..4 {
            f.pose(
                Vec3::ZERO,
                V(0., 1., 0.),
                t,
                c,
                t.sin().abs(),
                0.,
                tongue(t),
                0.,
            );
        }
        assert_eq!(f.counts[0][0], 3);
        assert_eq!(f.counts[0][11], 1);
        assert_eq!(f.counts[0][10], if i > 100 && i < 150 { 3 } else { 0 });
        for k in 0..N {
            for a in &f.items[k * CAP..k * CAP + f.counts[0][k]] {
                assert!(a
                    .origin
                    .iter()
                    .chain(a.basis.iter().flatten())
                    .all(|v| v.is_finite()))
            }
        }
    }
}
