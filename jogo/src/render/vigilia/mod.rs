//! Vigilia. Parent-local coordinates are right, forward, up.
use super::Vec3;
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 40;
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
    if d < 10.5 {
        0
    } else if d <= 20.5 {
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
            tracks: vec![Track::default(); crate::horse::CAP],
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
    // Only an existing typed native Skeleton horse can enter. No Zombie
    // gameplay route, special spawn, fake trap, or invented rear impulse.
    pub(super) fn native(&mut self,i:usize,h:&crate::horse::HorseRecord,species:crate::equine_cargo::Species,
        scale:f32,stride:(f32,f32),ridden:bool,d:f32,t:f32,light:[f32;2])->bool{
        if species!=crate::equine_cargo::Species::Skeleton || !(h.health>0.) || (scale!=0.5&&scale!=1.)
            || i>=self.tracks.len() || !d.is_finite() || d>64. || h.armor.is_some(){return false;}
        let s=&mut self.tracks[i];let dt=t-s.last;let delta=h.pos-s.pos;
        if s.id!=h.id || !(0.001..=0.25).contains(&dt) || delta.length()>=0.9{
            *s=Track{id:h.id,last:t,pos:h.pos,level:lod(d),..Default::default()};
        }else{
            let dist=delta.x.hypot(delta.z);
            s.speed+=(dist/dt-s.speed)*(dt*13.).min(1.);
            s.phase=(s.phase+dist/(1.32*scale+1.9*smooth((s.speed-4.)/2.))).fract();
        }
        if ridden {s.phase=(stride.0/std::f32::consts::TAU).rem_euclid(1.);if stride.1<=0.{s.speed=0.;}}
        s.last=t;s.pos=h.pos;s.level=level(s.level,d);let l=s.level;
        if self.counts[l][0]>=CAP{return false;}
        let m=Motion{t:t+(h.id%151) as f32*0.73,phase:s.phase,speed:s.speed,
            rot:false,saddle:h.saddled,..Default::default()};
        self.pose_scaled(h.pos,h.yaw,light,l,m,scale);true
    }
    #[cfg(test)]
    fn pose(&mut self,p:Vec3,yaw:f32,light:[f32;2],l:usize,m:Motion){self.pose_scaled(p,yaw,light,l,m,1.);}
    fn pose_scaled(&mut self, p: Vec3, yaw: f32, light: [f32; 2], l: usize, m: Motion, scale:f32) {
        use reference::POSES;
        let (s, c) = yaw.sin_cos();
        let root = Basis(V(c, 0., -s), V(-s, 0., -c), V(0., 1., 0.));
        let t = m.t;
        let a = m.phase * std::f32::consts::TAU;
        let gallop = smooth((m.speed - 4.) / 2.);
        let ext = (m.air + (1. - m.air) * gallop * (0.5 + 0.5 * a.cos())) * (1. - m.rear);
        let stride = smooth(m.speed / 0.7) * (1. - ext - m.rear);
        let trot = smooth((m.speed - 1.8) / 2.);
        let mut joints = [Vec3::ZERO; 20];
        let mut axes = [root; 20];
        let sway = 0.026 * (1.6 * t).sin() * (1. - ext - m.rear);
        for i in 0..20 {
            let leg = (7..19).contains(&i);
            let k = if leg { (i - 7) / 3 } else { 0 };
            let cycle =
                a + std::f32::consts::TAU * [0., 0.5, 0.75 - 0.25 * trot, 0.25 - 0.25 * trot][k];
            let side = if k % 2 == 0 { 1. } else { -1. };
            let beat = cycle.sin() * side;
            let pair = if !leg || beat >= 0. {
                i
            } else if k % 2 == 0 {
                i + 3
            } else {
                i - 3
            };
            let q: [f32; 6] = std::array::from_fn(|j| {
                let b = POSES[0][i][j];
                let w = if leg && j == 0 { b } else { POSES[1][pair][j] };
                b + (POSES[2][i][j] - b) * ext
                    + (POSES[3][i][j] - b) * m.rear
                    + (w - b) * stride * beat.abs()
            });
            let mut v = V(q[0], q[1], q[2]);
            let mut pitch = q[3].to_radians();
            let mut roll = q[4].to_radians();
            let bob = 0.028 * (a * 2.).sin() * stride;
            if !leg || (i - 7) % 3 == 0 {
                v.z += bob;
            }
            if (2..=5).contains(&i) {
                v.y -= sway * 0.52;
                v.z += sway * 0.38;
            }
            match i {
                0 | 19 => roll += stride * 0.025 * a.sin(),
                1 => pitch += sway,
                2 => pitch -= sway,
                3 => pitch -= 0.12 * (5. * t).sin().abs() * (0.7 * t).cos().max(0.).powi(6),
                4 | 5 => {
                    roll += 0.24 * (7. * t + i as f32).sin() * (t + i as f32).sin().max(0.).powi(8)
                }
                6 => roll += 0.16 * (t * 2.7).sin() * (1. - ext),
                7..=18 if (i - 7) % 3 == 2 => {
                    let lift = 0.10 * cycle.cos().max(0.) * stride;
                    let raised = ext + if k < 2 { m.rear } else { 0. };
                    v.z = 0.09375 + lift + (v.z - 0.09375).max(0.) * raised;
                    pitch *= raised;
                }
                _ => {}
            }
            joints[i] = v;
            axes[i] = Basis::rotate(pitch, roll, q[5].to_radians());
        }
        for i in 0..if m.saddle { 20 } else { 19 } {
            let mut b = axes[i];
            if (7..19).contains(&i) && (i - 7) % 3 != 2 {
                let len = if (i - 7) % 3 == 0 { 0.42 } else { 0.38 };
                b.2 = (joints[i] - joints[i + 1]) * (1. / len);
                b.1 = b.2.cross(b.0).normalized();
            }
            self.put(
                l,
                i + 20 * m.rot as usize,
                p+root.map(joints[i])*scale,
                {let basis=root.chain(b);Basis(basis.0*scale,basis.1*scale,basis.2*scale)},
                light,
                if i == 6 { t * 4. } else { p.y },
            );
        }
    }
}
fn level(old: usize, d: f32) -> usize {
    match old {
        0 if d < 11. => 0,
        1 if (10. ..21.).contains(&d) => 1,
        2 if d >= 20. => 2,
        _ => lod(d),
    }
}
fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
#[derive(Clone, Default)]
struct Track {
    id: u32,
    last: f32,
    pos: Vec3,
    speed: f32,
    phase: f32,
    level: usize,
}
#[derive(Clone, Copy, Default)]
struct Motion {
    t: f32,
    phase: f32,
    speed: f32,
    rear: f32,
    air: f32,
    rot: bool,
    saddle: bool,
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[test]
fn night_horse_mesh() {
    for l in 0..3 {
        let mesh = sculpt::build(l);
        assert!(mesh.spans.iter().all(|r| !r.is_empty()));
        for first in [0, 20] {
            let bare: usize = mesh.spans[first..first + 19]
                .iter()
                .map(|r| r.len() / 3)
                .sum();
            if l == 0 {
                let total = bare + mesh.spans[first + 19].len() / 3;
                assert_eq!(
                    (bare, total),
                    if first == 0 {
                        (12836, 15964)
                    } else {
                        (19496, 22676)
                    }
                );
            }
            println!(
                "VIGILIA {l} {first} {} {bare}",
                bare + mesh.spans[first + 19].len() / 3
            );
        }
    }
    assert_eq!(
        [
            level(0, 10.7),
            level(1, 10.2),
            level(1, 21.),
            level(2, 20.1)
        ],
        [0, 1, 2, 2]
    );
    let mut f = Frame::default();
    for rot in [false, true] {
        let start = 20 * rot as usize;
        for n in 0..101 {
            f.clear();
            f.pose(
                Vec3::ZERO,
                0.,
                [1., 0.],
                0,
                Motion {
                    rot,
                    rear: n as f32 / 100.,
                    ..Default::default()
                },
            );
            for i in [15, 18] {
                assert_eq!(f.items[(start + i) * CAP].origin[1], 0.09375);
            }
            assert_eq!(f.counts[0][start + 19], 0);
        }
        f.clear();
        f.pose(
            Vec3::ZERO,
            0.,
            [1., 0.],
            0,
            Motion {
                rot,
                saddle: true,
                speed: 7.,
                ..Default::default()
            },
        );
        for i in [9, 12, 15, 18] {
            let foot = f.items[(start + i) * CAP].origin;
            assert!(foot[1] > 0.5);
            assert!(if i < 13 {
                foot[2] < -0.9
            } else {
                foot[2] > 0.9
            });
        }
        assert_eq!(f.counts[0][start + 19], 1);
    }
}

#[test]
fn native_vigilia_body_half(){
    let mut f=Frame::default();let h=crate::horse::HorseRecord{id:29,pos:Vec3::ZERO,yaw:0.,temper:0,tamed:true,saddled:false,health:15.,armor:None};
    assert!(f.native(0,&h,crate::equine_cargo::Species::Skeleton,1.,(0.,0.),false,5.,1.,[1.,0.]));
    let adult=f.items[0].basis[0];f.clear();
    assert!(f.native(0,&h,crate::equine_cargo::Species::Skeleton,0.5,(0.,0.),false,5.,1.,[1.,0.]));
    for i in 0..3{assert!((f.items[0].basis[0][i]-adult[i]*0.5).abs()<1e-4);}
}
