//! Fenda. Parent-local coordinates are right, forward, up.
use super::Vec3;
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 18;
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
use crate::mobs::Mob;
const CAP: usize = 256;
fn joint(offset: Vec3, x: f32, y: f32, z: f32, scale: f32) -> Joint {
    let b = Basis::rotate(x.to_radians(), y.to_radians(), z.to_radians());
    Joint {
        offset,
        axes: Basis(b.0 * scale, b.1 * scale, b.2 * scale),
    }
}
const SCALE: f32 = 0.33;
const BACK: [(f32, f32); 6] = [
    (0.58, 0.235),
    (0.33, 0.25),
    (0.07, 0.26),
    (-0.18, 0.245),
    (-0.41, 0.22),
    (-0.61, 0.195),
];
fn pose(t: f32, phase: f32, speed: f32) -> [Joint; N] {
    let w = speed.min(1.);
    std::array::from_fn(|i| {
        let k = match i {
            0..=5 => i,
            6..=9 => 0,
            _ => 1 + (i - 10) / 2,
        };
        let (y, z) = BACK[k];
        let a = phase - k as f32 * 0.9;
        let wave = w * a.sin();
        let side = if i < 10 {
            if i < 8 {
                1.
            } else {
                -1.
            }
        } else if i % 2 == 0 {
            1.
        } else {
            -1.
        };
        let swing = side * w * (a + 0.9).sin();
        let yaw = match i {
            6 | 8 => 14. * wave + side * 6. * (t * 3.5).sin(),
            7 | 9 => 14. * wave + side * (4. + 4. * (t * 2.3).sin()),
            10.. => 22. * swing,
            _ => 14. * wave,
        };
        let bob = if i >= 10 {
            0.035 * swing.max(0.)
        } else {
            0.03 * w * (a - 0.371).cos().max(0.) + 0.008 * (1. - w) * (2.6 * t - y).sin()
        };
        joint(V(0.055 * wave, y, z + bob), 0., 0., yaw, SCALE)
    })
}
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
impl Frame {
    pub(super) fn clear(&mut self) {
        self.counts = [[0; N]; 3];
    }
    pub(super) fn add(&mut self, h: &Mob, eye: Vec3, t: f32, light: [f32; 2]) -> bool {
        self.add_scoped(h,eye,t,light,false)
    }
    // The ordinary fallback already applies [1,.35,.35] on a positive
    // native hurt_timer. The signed EMQ1 approved visual stays unchanged.
    #[cfg(feature="qa-fenda-ordinary-hurt-visual")]
    pub(super) fn add_ordinary(&mut self,h:&Mob,eye:Vec3,t:f32,light:[f32;2])->bool{
        self.add_scoped(h,eye,t,light,h.hurt_timer>0.)
    }
    fn add_scoped(&mut self,h:&Mob,eye:Vec3,t:f32,light:[f32;2],_ordinary_hurt:bool)->bool{
        #[cfg(feature="qa-fenda-ordinary-hurt-visual")] let tag=if _ordinary_hurt{-1.}else{t.max(0.)};
        #[cfg(not(feature="qa-fenda-ordinary-hurt-visual"))] let tag=t;
        let l = lod((eye - h.pos).length());
        if self.counts[l][0] >= CAP {
            return false;
        }
        let root = facing(h.yaw);
        for (i, p) in pose(t, h.walk_phase * 3., h.vel.x.hypot(h.vel.z))
            .into_iter()
            .enumerate()
        {
            let b = root.chain(p.axes);
            let n = &mut self.counts[l][i];
            self.items[(l * N + i) * CAP + *n] = Instance {
                basis: [row(b.0, i as f32), row(b.1, light[0]), row(b.2, light[1])],
                origin: row(h.pos + root.map(p.offset * SCALE), tag),
            };
            *n += 1;
        }
        true
    }
    #[cfg(feature="qa-fenda-ordinary-hurt-visual")]
    pub(super) fn witness_counts(&self)->(usize,usize){
        let mut all=0;let mut hurt=0;
        for l in 0..3{for i in 0..N{let n=self.counts[l][i];all+=n;
            let start=(l*N+i)*CAP;hurt+=self.items[start..start+n].iter().filter(|v|v.origin[3]<0.).count();
        }}
        (all,hurt)
    }
}
#[cfg(feature="qa-fenda-ordinary-hurt-visual")]
impl super::App{
    pub(super) fn fenda_visual_body(&self,m:&Mob,time:f32)->bool{
        let eye=self.player.eye();let light=self.light_at(m.pos+V(0.,0.1,0.));
        let mut frame=self.fenda.borrow_mut();
        // Exact prior fallback discriminator. Real ownership has already
        // been validated at load/save; never scan disk per rendered body.
        #[cfg(feature="qa-endermite-ordinary")]
        if self.endermite_session.is_none(){return frame.add_ordinary(m,eye,time,light);}
        frame.add(m,eye,time,light)
    }
}
pub(super) fn emit(pool: &mut crate::anim::ParticleSystem, m: &Mob, eye: Vec3, dt: f32) {
    let l = lod((eye - m.pos).length());
    if l == 2 {
        return;
    }
    let rate = if l == 0 { 16. } else { 6. };
    for tick in ((m.age - dt).max(0.) * rate) as u32..(m.age * rate) as u32 {
        let a = tick as f32 * 2.4;
        pool.spawn_particle(crate::anim::Particle {
            pos: m.pos + V(0.15 * a.cos(), 0.05 + 0.04 * (a * 7.).cos(), 0.22 * a.sin()),
            vel: V(0., 0.18, 0.),
            tile: crate::texture::TILE_SNOW,
            tint: [0.63, 0.08, 0.95],
            age: 0.,
            life: 0.9 + 0.299 * (a * 4.).sin(),
            size: 0.009,
            gravity: 0.,
            drag: 0.,
        });
    }
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[cfg(all(test,feature="qa-fenda-ordinary-hurt-visual"))]
mod ordinary_hurt_proof;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wave() {
        for j in 0..128 {
            let p = pose(0., j as f32 * 0.1, 1.);
            for part in p {
                assert!(part.offset.length().is_finite() && part.axes.0.length().is_finite());
            }
            for i in (10..18).step_by(2) {
                assert_eq!(p[i].axes.0.y, -p[i + 1].axes.0.y);
            }
            assert_eq!(p[6].offset.y, p[0].offset.y);
        }
        assert_ne!(pose(0., 0., 0.)[6].axes.0.y, pose(1., 0., 0.)[6].axes.0.y);
    }
    #[test]
    fn levels() {
        assert_eq!([23., 24., 48., 49.].map(lod), [0, 1, 1, 2]);
        let counts = [0, 1, 2].map(|l| {
            let mesh = sculpt::build(l);
            assert_eq!(mesh.spans.len(), N);
            assert!(mesh.spans.iter().all(|s| !s.is_empty()));
            mesh.indices.len() / 3
        });
        assert_eq!(counts[0], 6850);
        println!("Fenda triangles {counts:?}");
        assert!(counts[0] > counts[1] && counts[1] > counts[2]);
    }
    #[test]
    fn samples() {
        for (phase, x, z) in [(0.6, 0.031055, 0.264215), (2.4, 0.037150, 0.235)] {
            let p = pose(0., phase, 1.);
            assert!((p[0].offset.x - x).abs() < 0.0001);
            assert!((p[0].offset.z - z).abs() < 0.0001);
            assert!((p[2].axes.0.length() - SCALE).abs() < 0.00001);
        }
    }
    #[test]
    fn sparks() {
        let mut pool = crate::anim::ParticleSystem::new(32, 42);
        let eye = V(0., 0., 0.);
        let mut m = Mob::new(crate::mobs::MobKind::Endermite, eye, 17);
        m.age = 1.;
        emit(&mut pool, &m, V(0., 0., 50.), 1.);
        assert!(pool.is_empty());
        emit(&mut pool, &m, eye, 1.);
        assert_eq!(pool.len(), 16);
        assert!(pool
            .particles()
            .iter()
            .all(|p| p.vel.y > 0. && (0.6..=1.2).contains(&p.life)));
    }
}
