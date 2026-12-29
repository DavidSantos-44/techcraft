//! Roseta. Parent-local coordinates are right, forward, up.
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
    if d < 6.5 {
        0
    } else if d <= 9.5 {
        1
    } else {
        2
    }
}
mod reference;
const CAP: usize = 128;
pub(super) struct Frame {
    tracks: Vec<Track>,
    items: Vec<Instance>,
    counts: [[usize; N]; 3],
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            tracks: vec![Track::default(); CAP],
            items: vec![Instance::zeroed(); 3 * N * CAP],
            counts: [[0; N]; 3],
        }
    }
}
impl Frame {
    pub(super) fn clear(&mut self) {
        self.counts = [[0; N]; 3]
    }
    fn put(&mut self, l: usize, i: usize, p: Vec3, b: Basis, light: [f32; 2], color: f32) {
        let n = &mut self.counts[l][i];
        if *n >= CAP {
            return;
        }
        self.items[(l * N + i) * CAP + *n] = Instance {
            basis: [row(b.0, i as f32), row(b.1, light[0]), row(b.2, light[1])],
            origin: row(p, color),
        };
        *n += 1;
    }
    pub(super) fn add(
        &mut self,
        key: u64,
        p: Vec3,
        eye: Vec3,
        yaw: f32,
        light: [f32; 2],
        mut m: Motion,
    ) -> bool {
        let d = (p - eye).length();
        if !d.is_finite() || d>64. {return false;}
        let i = (key % CAP as u64) as usize;
        let tr = &mut self.tracks[i];
        if tr.key != Some(key) {
            *tr = Track {
                key: Some(key),
                sit: m.sit,
                run: m.run,
                hunt: m.hunt,
                walk: m.walk,
                time: m.t,
                level: lod(d),
            };
        }
        let a = 1. - (-9. * (m.t - tr.time).clamp(0., 0.1)).exp();
        tr.time = m.t;
        tr.sit += (m.sit - tr.sit) * a;
        tr.run += (m.run - tr.run) * a;
        m.sit = tr.sit;
        m.run = tr.run;
        tr.hunt += (m.hunt - tr.hunt) * a;
        m.hunt = tr.hunt;
        tr.walk += (m.walk - tr.walk) * a;
        m.walk = tr.walk;
        tr.level = match tr.level {
            0 if d < 7. => 0,
            1 if (6. ..10.).contains(&d) => 1,
            2 if d >= 9. => 2,
            _ => lod(d),
        };
        let l=tr.level;if self.counts[l][0]>=CAP{return false;}
        self.pose(p,yaw,light,l,m);true
    }
    pub(super) fn native(&mut self,m:&crate::mobs::Mob,eye:Vec3,t:f32,light:[f32;2])->bool{
        use crate::mobs::{MobKind,MobState};
        if m.kind!=MobKind::Ocelot || !(m.health>0.) || (m.visual_scale()!=0.5&&m.visual_scale()!=1.){return false;}
        let speed=m.vel.x.hypot(m.vel.z);
        let ordinary=10.*crate::ocelot_contract::MOVEMENT_ATTRIBUTE as f32;
        let motion=Motion{t,phase:m.walk_phase,walk:(speed/ordinary).min(1.),
            run:if m.state==MobState::Flee{((speed/ordinary-0.8)/0.53).clamp(0.,1.)}else{0.},
            baby:m.visual_scale()==0.5,..Default::default()};
        // Trust remains Ocelot trust, never cat ownership, sit or hunt demo.
        self.add(m.id,m.pos,eye,m.yaw,light,motion)
    }
    fn pose(&mut self, p: Vec3, yaw: f32, light: [f32; 2], l: usize, m: Motion) {
        use reference::POSES;
        let (s, c) = yaw.sin_cos();
        let root = Basis(V(c, 0., -s), V(-s, 0., -c), V(0., 1., 0.));
        let (t, f) = (m.t, m.phase);

        let sit = m.sit;
        let run = m.run * (1. - sit);
        let hunt = m.hunt * (1. - sit - run);
        let flight = run * (0.5 + 0.5 * f.cos());
        let size = if m.baby { 0.5 } else { 1. };
        let hs = if m.baby { 1.2 } else { 1. };
        let code = (t.rem_euclid(4.4) < 0.1) as u8 as f32;
        let w = m.walk * (1. - sit - run);
        let mut points = [Vec3::ZERO; N];
        let mut bases = [root; N];
        for i in 0..N {
            let q: [f32; 6] = std::array::from_fn(|k| {
                POSES[0][i][k] * (1. - hunt - sit - flight)
                    + POSES[1][i][k] * hunt
                    + POSES[2][i][k] * flight
                    + POSES[3][i][k] * sit
            });
            let mut at = V(q[0], q[1], q[2]);
            let mut angle = q[3].to_radians();
            let mut yaw = q[5].to_radians();
            let dir = if matches!(i, 4 | 7 | 9 | 11) { 1. } else { -1. };
            let step = w * f.sin() * dir;
            let lift = w * (dir * f.cos()).max(0.) * 0.057;
            let mut roll = 0.;
            match i {
                0 => {
                    roll = w * 0.045 * f.sin();
                    at.z += 0.013 * w * f.cos().abs();
                }
                1 => {
                    angle += 0.018 * (t * 2.).sin();
                }
                2 | 3 => {
                    at = points[1] + (at - points[1]) * hs;
                    yaw += 0.25 * (t * 1.48 + i as f32).sin().max(0.).powi(20)
                        + 0.075 * w * (f - 0.56).sin();
                }
                4 | 5 => {
                    angle += step * 0.38 + run * 0.48 * f.sin();
                }
                6 | 7 => angle += step * 0.34,
                8 | 9 => {
                    at.y += step * 0.04;
                    at.z += lift * 0.6;
                }
                10 | 11 => {
                    at.y += step * 0.09 + run * 0.07 * f.sin();
                    at.z += lift;
                }
                12..=15 => {
                    let n = (i - 12) as f32;
                    at.x += n
                        * (1. - sit)
                        * (0.014 * (t * 2. - n * 0.55).sin() + w * 0.02 * (f - n * 0.55).sin());
                }
                _ => {}
            }
            points[i] = at;
            bases[i] = Basis::rotate(angle, roll, yaw);
            if i == 4 || i == 5 {
                let b = &mut bases[i];
                b.1.z *= flight;
                let height = at.z - lift;
                b.2 = b.2 * ((1. - flight) * height / (0.28125 * b.2.z) + flight);
            }
        }
        // The local tail runs backwards along Y. Each piece ends at the next pivot.
        for i in 12..16 {
            let delta = if i < 15 {
                points[i + 1] - points[i]
            } else {
                bases[i].map(V(0., -0.17, 0.)) + V(0.043 * (t * 4.).sin(), 0., 0.)
            };
            let y = delta * (-32. / 6.);
            let axis = if y.normalized().z.abs() > 0.94 {
                V(0., 1., 0.)
            } else {
                V(0., 0., 1.)
            };
            let x = y.cross(axis).normalized();
            bases[i] = Basis(x, y, x.cross(y).normalized());
        }
        for i in 0..N {
            let mut b = bases[i];
            if i == 0 {
                b.2 = b.2 * (1. + 0.02 * (t * 2.).sin() + 0.004 * (t * 33.).sin());
            }
            if i == 8 || i == 9 {
                b.2 = (points[i] - points[i + 2]) * 4.;
                b.1 = b.2.cross(b.0).normalized();
            }
            let b = root.chain(b);
            let factor = size * if (1..=3).contains(&i) { hs } else { 1. };
            self.put(
                l,
                i,
                p + root.map(points[i]) * size,
                Basis(b.0 * factor, b.1 * factor, b.2 * factor),
                light,
                code,
            )
        }
    }
}
#[derive(Clone, Default)]
struct Track {
    key: Option<u64>,
    time: f32,
    sit: f32,
    run: f32,
    level: usize,
    hunt: f32,
    walk: f32,
}
#[derive(Clone, Copy, Default)]
pub(super) struct Motion {
    pub t: f32,
    pub phase: f32,
    pub walk: f32,
    pub sit: f32,
    pub run: f32,
    pub hunt: f32,

    pub baby: bool,
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[test]
fn roseta_joints() {
    let mut f = Frame::default();
    for l in 0..3 {
        let g = sculpt::build(l);
        assert_eq!(g.spans.len(), 16);
        if l == 0 {
            assert_eq!(g.indices.len() / 3, 4910);
        }
        assert!(g.spans.iter().all(|s| !s.is_empty()));
        println!("Roseta LOD {l} tris {}", g.indices.len() / 3);
    }
    for baby in [false, true] {
        for k in 0..=60 {
            let t = k as f32 / 60.;
            f.clear();
            f.pose(
                Vec3::ZERO,
                0.,
                [1., 0.],
                0,
                Motion {
                    t,
                    baby,
                    sit: t,
                    hunt: 1.,
                    ..Default::default()
                },
            );
            let get = |i: usize| f.items[i * CAP];
            let v = |a: [f32; 4]| V(a[0], a[1], a[2]);
            for (i, j, axis, d) in [
                (8, 10, 2, 8.),
                (9, 11, 2, 8.),
                (12, 13, 1, 6.),
                (13, 14, 1, 6.),
                (14, 15, 1, 6.),
            ] {
                assert!(
                    (v(get(i).origin) - v(get(i).basis[axis]) * (d / 32.) - v(get(j).origin))
                        .length()
                        < 1e-5
                );
            }
            assert!((get(10).origin[1] - get(10).basis[2][1] / 32.).abs() < 0.005);
        }
    }
    for (d, l) in [
        (5., 0),
        (6.9, 0),
        (7.1, 1),
        (9.9, 1),
        (10.2, 2),
        (9.1, 2),
        (8.9, 1),
        (5.9, 0),
    ] {
        f.add(
            0,
            Vec3::ZERO,
            V(d, 0., 0.),
            0.,
            [1., 0.],
            Default::default(),
        );
        assert_eq!(f.tracks[0].level, l);
    }
}

#[test]
fn native_roseta_body_half(){
    let mut f=Frame::default();let m=Motion::default();
    f.pose(Vec3::ZERO,0.,[1.,0.],0,m);
    let adult=f.items[0].basis[0];f.clear();
    f.pose(Vec3::ZERO,0.,[1.,0.],0,Motion{baby:true,..m});
    for i in 0..3{assert!((f.items[0].basis[0][i]-adult[i]*0.5).abs()<1e-4);}
}
