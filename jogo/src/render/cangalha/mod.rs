//! Cangalha. Parent-local coordinates are right, forward, up.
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
    if d < 6.5 {
        0
    } else if d <= 9.5 {
        1
    } else {
        2
    }
}
use crate::horse::{HorseRecord, CAP};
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
    fn track(&mut self, i: usize, h: &HorseRecord) -> &mut Track {
        if self.tracks[i].id != Some(h.id) {
            if let Some(old) = self.tracks.iter().position(|a| a.id == Some(h.id)) {
                self.tracks.swap(i, old);
            }
        }
        let a = &mut self.tracks[i];
        if a.id != Some(h.id) {
            *a = Track {
                id: Some(h.id),
                pos: h.pos,
                ..Default::default()
            }
        }
        a
    }
    /// Actual native species/gear from HorseFleet, never an ordinary-horse alias.
    pub(super) fn native(&mut self, i: usize, h: &HorseRecord, species: crate::equine_cargo::Species,
        pack: bool, scale: f32, stride: (f32,f32), ridden: bool, t: f32, d: f32, light: [f32;2]) -> bool {
        use crate::equine_cargo::Species;
        if !matches!(species,Species::Donkey|Species::Mule) || !(h.health>0.) || i>=CAP ||
            (scale!=0.5&&scale!=1.) || !d.is_finite() || d>64. || h.armor.is_some(){return false;}
        let l=lod(d); if self.counts[l][0]>=CAP {return false;}
        let a=self.track(i,h);
        let dt=t-a.time;let ds=(h.pos-a.pos).length();
        if ridden {
            a.phase=stride.0;a.walk=stride.1.clamp(0.,1.);
        }else if a.time>0. && (0.001..=0.25).contains(&dt) && ds<0.9 {
            a.phase=(a.phase+ds*std::f32::consts::TAU/(0.65*scale))%std::f32::consts::TAU;
            a.walk+=((ds/dt/0.75).min(1.)-a.walk)*(1.-(-22.*dt).exp());
        }else{a.phase=0.;a.walk=0.;}
        a.time=t;a.pos=h.pos;
        let motion=Motion{phase:a.phase,walk:a.walk,t:t+(h.id%71) as f32,
            mule:species==Species::Mule,baby:scale==0.5,pack,saddle:h.saddled,..Default::default()};
        self.pose(h.pos,h.yaw,light,l,motion);true
    }
    fn pose(&mut self, p: Vec3, yaw: f32, light: [f32; 2], l: usize, m: Motion) {
        let (s, c) = yaw.sin_cos();
        let root = Basis(V(c, 0., -s), V(-s, 0., -c), V(0., 1., 0.));
        let scale = if m.baby { 0.5 } else { 1. };
        let (t, f, k, r) = (m.t, m.phase, m.kick, m.bray);
        let w = m.walk * (1. - m.plant) * (1. - k);
        let drop = m.plant * 0.44 + k * 0.25;
        let body = Basis::rotate(
            -0.28 * k,
            0.016 * (1. - w) * (t * 1.5).sin(),
            0.028 * w * f.sin(),
        );
        let center = V(0., 0., 0.86 + 0.01 * w * f.sin().abs() + 0.10 * k);
        let breath = 1. + 0.012 * (2.4 * t).sin();
        let base = center + body.map(V(0., 0.36 - 0.01 * r + 0.01 * w * f.sin(), 0.14 + 0.02 * r));
        let neck = body.chain(Basis::rotate(
            0.122 * r + 0.061 * w * f.sin() - drop,
            0.,
            0.,
        ));
        let top = base + neck.map(V(0., 0.31, 0.42));
        let head = body.chain(Basis::rotate(
            0.279 * r - 0.052 * w * f.sin() - drop,
            0.,
            0.,
        ));
        let hs = if m.baby { 1.22 } else { 1. };
        let coat = m.mule as u8 as f32;
        let mut part = |i, at: Vec3, b: Basis, sz: f32| {
            let b = root.chain(b);
            let q = sz * scale;
            self.put(
                l,
                i,
                p + root.map(at) * scale,
                Basis(b.0 * q, b.1 * q, b.2 * q),
                light,
                coat + if i == 2 { 0.88 * r } else { 0. },
            );
        };
        part(
            0,
            center,
            Basis(body.0 * breath, body.1, body.2 * breath),
            1.,
        );
        part(1, base, neck, 1.);
        part(2, top, head, hs);
        for j in 0..2 {
            let sign = j as f32 * 2. - 1.;
            let twitch = (t * (1.68 + sign * 0.19) + sign).sin().powi(13);
            let fold = 0.14 * r
                + 0.95 * m.plant
                + 0.18 * w * (f - 0.52 + sign * 0.12).sin()
                + 0.2 * twitch;
            part(
                3 + j,
                top + head.map(V(sign * 0.09, -0.09, 0.12) * hs),
                head.chain(Basis::rotate(
                    fold,
                    sign * (0.122 + 0.12 * twitch),
                    0.7 * twitch,
                )),
                hs,
            );
        }
        for j in 0..4 {
            let phase = f + if j == 1 || j == 2 {
                std::f32::consts::PI
            } else {
                0.
            };
            let lift = phase.cos().max(0.) * w;
            let stride = 0.1035 * phase.sin().asin() * w;
            let hip = center
                + body.map(V(
                    if j % 2 == 0 { -0.2 } else { 0.2 },
                    if j < 2 { 0.35 } else { -0.38 },
                    -0.24,
                ));
            let kick = if j >= 2 { k } else { 0. };
            let leg = Basis(
                V(1., 0., 0.),
                V(0., 1., 0.),
                V(0., (-stride) / 0.625, (hip.z - 0.1 * lift) / 0.625),
            );
            part(
                5 + j,
                hip,
                if kick > 0. {
                    Basis::rotate(-1.78 * kick, 0., 0.)
                } else {
                    leg
                },
                1.,
            );
        }
        part(
            9,
            center + body.map(V(0., -0.52, 0.18)),
            body.chain(Basis::rotate(
                0.,
                0.9 * k + 0.22 * w * f.sin() + 0.76 * (t * 1.65).sin().powi(19) * (t * 12.).sin(),
                0.,
            )),
            1.,
        );
        if !m.baby {
            if m.pack {
                for j in 0..2 {
                    part(
                        10 + j,
                        center
                            + body.map(V(
                                if j == 0 { -0.395 } else { 0.395 },
                                if m.saddle { -0.24 } else { -0.06 },
                                0.02,
                            )),
                        body,
                        1.,
                    )
                }
            }
            if m.pack || m.saddle {
                part(12, center, body, 1.)
            }
            if m.saddle {
                part(13, center + body.map(V(0., -0.02, 0.305)), body, 1.)
            }
        }
    }
}
#[derive(Default, Clone)]
struct Track {
    id: Option<u32>,
    pos: Vec3,
    time: f32,
    phase: f32,
    walk: f32,
}
#[derive(Default, Clone, Copy)]
struct Motion {
    t: f32,
    phase: f32,
    walk: f32,
    mule: bool,
    baby: bool,
    pack: bool,
    saddle: bool,
    bray: f32,
    plant: f32,
    kick: f32,
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[test]
fn cangalha_native_equipment(){
    use crate::equine_cargo::Species;
    let mut f=Frame::default();
    let mut h=HorseRecord{id:17,pos:Vec3::ZERO,yaw:0.,temper:100,tamed:true,saddled:false,health:15.,armor:None};
    assert!(f.native(0,&h,Species::Donkey,true,1.,(0.,0.),false,1.,5.,[1.,0.]));
    assert_eq!(f.counts[0][10..],[1,1,1,0]);
    f.clear();h.saddled=true;
    assert!(f.native(0,&h,Species::Mule,false,1.,(0.,0.),false,2.,8.,[1.,0.]));
    assert_eq!(f.counts[1][10..],[0,0,1,1]);
    f.clear();
    assert!(f.native(0,&h,Species::Mule,false,0.5,(0.,0.),false,3.,22.,[1.,0.]));
    assert_eq!(f.counts[2][10..],[0;4]);
    assert!(!f.native(0,&h,Species::Skeleton,false,1.,(0.,0.),false,3.,5.,[1.,0.]));
    assert!(!f.native(0,&h,Species::Zombie,false,1.,(0.,0.),false,3.,5.,[1.,0.]));
    assert!(!f.native(0,&h,Species::Donkey,false,0.55,(0.,0.),false,3.,5.,[1.,0.]));
}
#[test]
fn cangalha_geometry() {
    let mut prev = usize::MAX;
    for l in 0..3 {
        let mesh = sculpt::build(l);
        let tris = |i: usize| mesh.spans[i].len() / 3;
        let bare = (0..10).map(tris).sum::<usize>();
        assert!(bare < prev);
        prev = bare;
        assert!(mesh.spans.iter().all(|s| !s.is_empty()));
        println!(
            "Cangalha {l} bare {bare} pack {} saddle {}",
            (0..13).map(tris).sum::<usize>(),
            bare + tris(12) + tris(13)
        );
    }
}
#[test]
fn cangalha_poses() {
    let mut f = Frame::default();
    for k in 0..64 {
        f.clear();
        let phase = k as f32 * std::f32::consts::TAU / 64.;
        let baby = k % 2 == 0;
        let m = Motion {
            phase,
            walk: 1.,
            bray: phase.sin().abs(),
            baby,
            pack: true,
            saddle: true,
            ..Default::default()
        };
        f.pose(Vec3::default(), 0., [1., 0.], 0, m);
        assert_eq!(f.counts[0][10..], [(!baby) as usize; 4]);
        let part = |i: usize| f.items[i * CAP];
        let height = |i| part(i).origin[1] - part(i).basis[2][1] * 0.625;
        assert!((height(5) - height(8)).abs() < 0.001);
        assert!(height(5).min(height(6)).abs() < 0.001);
        for axis in 0..3 {
            let neck = part(1);
            assert!(
                (neck.origin[axis] + neck.basis[1][axis] * 0.31 + neck.basis[2][axis] * 0.42
                    - part(2).origin[axis])
                    .abs()
                    < 0.001
            );
        }
    }
}

#[test]
fn native_cangalha_body_half(){
    let mut f=Frame::default();let h=HorseRecord{id:29,pos:Vec3::ZERO,yaw:0.,temper:0,tamed:true,saddled:false,health:15.,armor:None};
    assert!(f.native(0,&h,crate::equine_cargo::Species::Donkey,false,1.,(0.,0.),false,1.,5.,[1.,0.]));
    let adult=f.items[0].basis[0];f.clear();
    assert!(f.native(0,&h,crate::equine_cargo::Species::Donkey,false,0.5,(0.,0.),false,1.,5.,[1.,0.]));
    for i in 0..3{assert!((f.items[0].basis[0][i]-adult[i]*0.5).abs()<1e-4);}
}
