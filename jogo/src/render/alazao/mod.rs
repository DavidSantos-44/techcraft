//! Alazao. Parent-local coordinates are right, forward, up.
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
    style: [f32; 4],
}
fn row(p: Vec3, w: f32) -> [f32; 4] {
    [p.x, p.y, p.z, w]
}
use std::f32::consts::{PI, TAU};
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
use crate::horse::{HorseRecord, CAP};
#[derive(Default, Clone, Copy)]
struct Motion {
    time: f32,
    phase: f32,
    speed: f32,
    extended: f32,
    rear: f32,
    graze: f32,
    jump: f32,
    hit: f32,
    fall: f32,
    demo_foal: bool,
    native_visual:Option<(f32,u8,u8)>,
}
fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn size(h: &HorseRecord,demo_foal:bool) -> f32 {
    if demo_foal && h.id == 0xF0A1_0001 && !h.tamed {
        0.58
    } else {
        1.
    }
}
fn style(h: &HorseRecord, hit: f32) -> [f32; 4] {
    [
        (h.id % 7) as f32,
        ((h.id >> 12) & 7) as f32,
        h.armor.map_or(0, |a| a as u8) as f32,
        hit,
    ]
}
fn pitch(x: f32) -> Basis {
    Basis::rotate(x.to_radians(), 0., 0.)
}
impl Joint {
    fn at(self, p: Vec3) -> Vec3 {
        self.offset + self.axes.map(p)
    }
}
fn pose(h: &HorseRecord, m: Motion) -> [Joint; N] {
    let t = m.time;
    let walk = smooth(m.speed / 0.7);
    let e = m.extended;
    let r = m.rear;
    let j = m.jump;
    let g = m.graze;
    let stride = walk * (1. - e) * (1. - r) * (1. - j);
    let bounce = (m.phase * TAU * 2.).sin();
    let root = Joint {
        axes: Basis::rotate(
            (44. * r - 4. * e + 6. * j).to_radians(),
            0.025 * (TAU * m.phase).sin() * stride,
            0.,
        ),
        offset: V(
            0.,
            0.,
            1.02 + 0.22 * e + 0.29 * r - 0.034 * stride + 0.021 * bounce * stride,
        ),
    };
    let mut a = [root; N];
    a[0].axes.2 = root.axes.2 * (1. + 0.012 * (2.1 * t).sin());
    a[0].axes.1 = root.axes.1 * (1. + 0.045 * e);
    let neck_base = root.at(V(0., 0.58, 0.28));
    let mut neck = pitch(-34. * e + 38. * r - 116. * g - 12. * j + 3. * bounce * stride);
    neck.1 = neck.1 * (1. + 0.222 * g);
    neck.2 = neck.2 * (1. + 0.222 * g);
    a[1] = Joint {
        axes: neck,
        offset: neck_base,
    };
    a[2] = Joint {
        axes: pitch(
            -14. * e + 10. * r - 58. * g - 7. * j + 1.8 * (t * 1.4).sin() * (1. - g - r - e),
        ),
        offset: a[1].at(V(0., 0.3, 0.56)),
    };
    a[3] = Joint {
        axes: Basis::rotate(
            (-66. * e + 36. * r - 32. * j - 9. * stride * (1. + (TAU * m.phase - 0.6).sin()))
                .to_radians(),
            0.18 * (t * 2.1).sin(),
            0.,
        ),
        offset: root.at(V(0., -0.8, 0.42)),
    };
    a[3].axes.2 = a[3].axes.2 * (1. - 0.095 * r);
    for i in 0..4 {
        let k = 4 + 2 * i;
        let front = i < 2;
        let side = if i % 2 == 0 { -1. } else { 1. };
        let p = V(
            side * if front { 0.16 } else { 0.17 },
            if front { 0.52 } else { -0.56 },
            0.03,
        );
        let hip = root.at(p);
        let trot = smooth((m.speed - 1.8) / 2.);
        let cycle = (m.phase + [0., 0.5, 0.75 - 0.25 * trot, 0.25 - 0.25 * trot][i]).fract();
        let swing = if cycle < 0.5 {
            0.
        } else {
            ((cycle - 0.5) * TAU).sin()
        };
        let reach = if cycle < 0.5 {
            0.25 - cycle
        } else {
            0.5 * smooth(2. * cycle - 1.) - 0.25
        };
        // Stance translates opposite to the body. Solve both links in the sagittal plane.
        let forward = reach * 1.32 * stride;
        let down = hip.z - 0.185 * swing * stride;
        let alpha = forward.atan2(down);
        let bend =
            ((down.hypot(forward) / 1.05).clamp(0., 1.)).acos() * if front { 1. } else { -1. };
        let free = (1. - r - e - j).max(0.);
        let upper = (alpha + bend).to_degrees() * free
            + [56., 46., -62., -52.][i] * e
            + [60., 46., 40., 32.][i] * r
            + [54., 43., -49., -43.][i] * j;
        let lower = (alpha - bend).to_degrees() * free
            + [40., 20., -40., -20.][i] * e
            + [-34., -26., -24., -22.][i] * r
            + [-56., -42., -26., -18.][i] * j;
        a[k] = Joint {
            axes: pitch(upper),
            offset: hip,
        };
        let knee = a[k].at(V(0., if front { 0. } else { 0.03 }, -0.52));
        let mut shin = pitch(lower);
        // Adjust support length for the leading edge of the voxel hoof.
        let edge = if shin.1.z > 0. { -0.09375 } else { 0.125 };
        let contact = (1. - e) * (1. - j) * if front { 1. - r } else { 1. };
        let correction = ((knee.z + edge * shin.1.z - 0.185 * swing * stride)
            / (0.53 * shin.2.z.max(0.2)))
        .clamp(0.76, 1.19);
        shin.2 = shin.2 * (1. + (correction - 1.) * contact);
        a[k + 1] = Joint {
            axes: shin,
            offset: knee,
        };
    }
    a[12] = a[0];
    a[13] = a[2];
    a[14] = a[0];
    a[15] = a[2];
    let scale = m.native_visual.map_or_else(||size(h,m.demo_foal),|v|v.0);
    let world = facing(h.yaw).chain(Basis::rotate(0., m.fall * PI * 0.5, 0.));
    for joint in &mut a {
        joint.offset = h.pos + world.map(joint.offset * scale) + V(0., 0.32 * m.fall * scale, 0.);
        let b = world.chain(joint.axes);
        joint.axes = Basis(b.0 * scale, b.1 * scale, b.2 * scale);
    }
    a
}
#[derive(Default, Clone, Copy)]
struct Track {
    id: u32,
    last: f32,
    pos: Vec3,
    hp: f32,
    hit: f32,
    rear: f32,
    dead: f32,
    phase: f32,
    speed: f32,
    jump: f32,
}
pub(super) struct Frame {
    items: Vec<Instance>,
    counts: [[usize; N]; 3],
    tracks: Vec<Track>,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            items: vec![Instance::zeroed(); 3 * N * CAP],
            counts: [[0; N]; 3],
            tracks: vec![Track::default(); CAP],
        }
    }
}
impl Frame {
    pub(super) fn reset(&mut self) {
        self.clear();
        self.tracks.fill(Track::default());
    }
    pub(super) fn clear(&mut self) {
        self.counts = [[0; N]; 3];
    }
    pub(super) fn rear(&mut self, id: Option<u32>, now: f32) {
        if let Some(s) = self.tracks.iter_mut().find(|s| Some(s.id) == id) {
            s.rear = now;
        }
    }
    pub(super) fn add(
        &mut self,
        i: usize,
        h: &HorseRecord,
        d: f32,
        t: f32,
        ridden: bool,
        light: [f32; 2],
        demo_foal:bool,
    ) {
        self.add_with_native(i,h,d,t,ridden,light,demo_foal,None);
    }
    pub(super) fn add_with_native(&mut self,i:usize,h:&HorseRecord,d:f32,t:f32,ridden:bool,light:[f32;2],demo_foal:bool,native_visual:Option<(f32,u8,u8)>){
        let s = &mut self.tracks[i];
        let dt = t - s.last;
        if s.id != h.id || dt < 0. || dt > 0.55 {
            *s = Track {
                id: h.id,
                last: t,
                pos: h.pos,
                hp: h.health,
                hit: -5.,
                rear: -5.,
                dead: -5.,
                ..Default::default()
            };
        }
        let dt = t - s.last;
        let delta = h.pos - s.pos;
        if h.health < s.hp {
            s.hit = t;
            s.rear = t;
            if h.health <= 0. {
                s.dead = t;
            }
        }
        s.hp = h.health;
        s.pos = h.pos;
        s.last = t;
        if h.health <= 0. && t - s.dead > 1. {
            return;
        }
        let dist = delta.x.hypot(delta.z);
        if dt > 0. {
            s.speed += (dist / dt - s.speed) * (dt * 13.).min(1.);
            s.phase = (s.phase + dist / (1.32 + 1.9 * smooth((s.speed - 4.) / 2.))).fract();
            s.jump = if ridden && delta.y.abs() > dt * 0.18 {
                (s.jump + dt * 9.).min(1.)
            } else {
                (s.jump - dt * 6.).max(0.)
            };
        }
        let clock = t + (h.id % 151) as f32 * 0.73;
        let alive = h.health > 0.;
        let rear = if alive {
            (PI * ((t - s.rear) / 1.08).clamp(0., 1.)).sin().max(0.)
        } else {
            0.
        };
        let jump = s.jump * (1. - rear);
        let extended =
            smooth((s.speed - 4.) / 2.) * (0.5 + 0.5 * (s.phase * TAU).cos()) * (1. - rear - jump);
        let graze = if !ridden && alive {
            smooth(((clock * 0.43).cos() - 0.49) / 0.36) * (1. - rear)
        } else {
            0.
        };
        let m = Motion {
            time: clock,
            demo_foal,
            native_visual,
            phase: s.phase,
            speed: s.speed,
            extended,
            rear,
            jump,
            graze,
            hit: 1. - smooth((t - s.hit) / 0.29),
            fall: if alive {
                0.
            } else {
                smooth((t - s.dead) / 0.88)
            },
        };
        self.pack(lod(d), h, m, light);
    }
    fn pack(&mut self, l: usize, h: &HorseRecord, m: Motion, light: [f32; 2]) {
        for (k, p) in pose(h, m).into_iter().enumerate() {
            if (k == 12 || k == 13) && !h.saddled || k >= 14 && h.armor.is_none() {
                continue;
            }
            let n = &mut self.counts[l][k];
            self.items[(l * N + k) * CAP + *n] = Instance {
                basis: [
                    row(p.axes.0, k as f32),
                    row(p.axes.1, light[0]),
                    row(p.axes.2, light[1]),
                ],
                origin: row(p.offset, m.time),
                style: if let Some((_,coat,marks))=m.native_visual{
                    // Distinct style range; original approved rig's seven legacy palettes stay byte-identical.
                    [f32::from(coat)+8.,f32::from(marks)+8.,h.armor.map_or(0,|a|a as u8) as f32,m.hit]
                }else{style(h,m.hit)},
            };
            *n += 1;
        }
    }
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::horse::HorseArmor;
    fn adult() -> HorseRecord {
        HorseRecord {
            id: 1,
            pos: Vec3::ZERO,
            yaw: 0.,
            tamed: true,
            saddled: false,
            health: 30.,
            temper: 100,
            armor: None,
        }
    }
    #[test]
    fn shared_geometry_all_palettes_marks_and_layers() {
        let mut frame = Frame::default();
        let mesh = sculpt::build(0);
        let mut h = adult();
        for mask in 0..8 {
            for coat in 0..7 {
                let base = (mask << 12) + 7;
                h.id = base + (coat + 7 - base % 7) % 7;
                for armor in 0..=4 {
                    h.armor = HorseArmor::from_code(armor);
                    for saddled in [true, false] {
                        h.saddled = saddled;
                        frame.clear();
                        frame.pack(0, &h, Motion::default(), [1., 0.]);
                        assert_eq!(
                            frame.items[0].style,
                            [coat as f32, mask as f32, armor as f32, 0.]
                        );
                        assert_eq!(frame.counts[0][..12], [1; 12]);
                        assert_eq!(frame.counts[0][12..14], [saddled as usize; 2]);
                        assert_eq!(frame.counts[0][14..], [(armor != 0) as usize; 2]);
                    }
                }
            }
        }
        for mask in [16, 32, 64] {
            assert!(mesh.vertices.iter().any(|v| v.material & mask != 0));
        }
    }
    #[test]
    fn budget_atlas_and_lod() {
        let mut max = 11116;
        for l in 0..3 {
            let m = sculpt::build(l);
            assert!(m.cells <= 35889 && m.indices.len() / 3 <= max);
            assert_eq!(m.spans.len(), 16);
            assert!(m.spans.iter().all(|r| !r.is_empty()));
            max = m.indices.len() / 6;
        }
        assert_eq!([lod(23.99), lod(24.), lod(48.), lod(48.1)], [0, 1, 1, 2]);
        let tile = crate::texpack::decode_png(include_bytes!("atlas.png")).unwrap();
        assert_eq!((tile.width, tile.height), (512, 512));
    }
    #[test]
    fn foal_is_uniform_and_equipment_follows_parent() {
        let mut h = adult();
        h.id = 0xF0A1_0001;
        h.tamed = false;
        for m in [
            Motion::default(),
            Motion {
                rear: 1.,
                ..Default::default()
            },
            Motion {
                extended: 1.,
                ..Default::default()
            },
        ] {
            let q = pose(&h, Motion{demo_foal:true,..m});
            let big = pose(&adult(), m);
            let ordinary=pose(&h,m);
            assert_eq!(size(&h,false),1.);
            for i in 0..N {assert_eq!(ordinary[i].offset,big[i].offset);}
            for i in 0..N {
                assert!((q[i].offset - big[i].offset * 0.58).length() < 0.0001);
            }
            for (k, parent) in [(12, 0), (13, 2), (14, 0), (15, 2)] {
                assert_eq!(q[k].offset, q[parent].offset);
                assert_eq!(q[k].axes.2, q[parent].axes.2);
            }
        }
    }
    #[test]
    fn ground_and_pose_extremes() {
        for l in 0..3 {
            let mesh = sculpt::build(l);
            let low = |q: &[Joint; N], i: usize| {
                mesh.spans[i]
                    .clone()
                    .map(|index| {
                        let v = mesh.vertices[mesh.indices[index as usize] as usize].pos;
                        q[i].at(V(v[0], v[1], v[2])).y
                    })
                    .fold(f32::INFINITY, f32::min)
            };
            let sample = |m| pose(&adult(), m);
            let stand = sample(Motion::default());
            let gallop = sample(Motion {
                extended: 1.,
                ..Default::default()
            });
            let rear = sample(Motion {
                rear: 1.,
                ..Default::default()
            });
            let graze = sample(Motion {
                graze: 1.,
                ..Default::default()
            });
            assert!((-0.001..0.04).contains(&low(&graze, 2)));
            for i in [5, 7, 9, 11] {
                assert!(low(&stand, i).abs() < 0.001);
                assert!(low(&gallop, i) > 0.2);
                assert!(if i < 9 {
                    gallop[i].axes.2.z > 0.
                } else {
                    gallop[i].axes.2.z < 0.
                });
                if i >= 9 {
                    assert!(low(&rear, i).abs() < 0.002);
                    assert!(rear[i - 1].axes.2.z * rear[i].axes.2.z < 0.);
                }
                for n in 0..=32 {
                    let phase = n as f32 / 64.;
                    let q = sample(Motion {
                        phase,
                        speed: 1.,
                        ..Default::default()
                    });
                    if i == 5 {
                        assert!(
                            low(&q, i).abs() < 0.012,
                            "lod {l} phase {phase} y {}",
                            low(&q, i)
                        );
                    }
                    let joint = q[i - 1].at(V(0., if i < 9 { 0. } else { 0.03 }, -0.52));
                    assert!((joint - q[i].offset).length() < 0.0001);
                }
            }
        }
    }
    #[test]
    fn save_retains_identity_and_tack() {
        let mut w = crate::world::World::new(7);
        let rows: Vec<_> = (1..=4)
            .map(|n| HorseRecord {
                id: ((n as u32) << 12) + n as u32,
                armor: HorseArmor::from_code(n),
                saddled: true,
                ..adult()
            })
            .collect();
        assert!(w.set_horse_records(&rows));
        let got = crate::save::world_from_bytes(&crate::save::world_to_bytes(&w)).unwrap();
        assert_eq!(got.horse_records(), rows);
        for (r, h) in rows.iter().zip(got.horse_records()) {
            assert_eq!(style(r, 0.), style(h, 0.));
        }
    }
}

#[cfg(all(test,feature="qa-horse-body-native"))]
#[test]
fn horse_native_body_rig_explicit_style_and_scale(){
    let mut frame=Frame::default();
    let h=HorseRecord{id:0xF0A1_0001,pos:Vec3::ZERO,yaw:0.,temper:0,tamed:false,saddled:false,health:20.,armor:None};
    let adult=pose(&h,Motion{native_visual:Some((1.,4,2)),demo_foal:true,..Default::default()});
    let baby=pose(&h,Motion{native_visual:Some((0.5,4,2)),demo_foal:false,..Default::default()});
    for i in 0..N{
        assert!((baby[i].offset-adult[i].offset*0.5).length()<1e-5);
        assert!((baby[i].axes.0-adult[i].axes.0*0.5).length()<1e-5);
    }
    for coat in 0..7u8{for mark in 0..5u8{
        frame.clear();frame.pack(0,&h,Motion{native_visual:Some((0.5,coat,mark)),..Default::default()},[1.,0.]);
        assert_eq!(frame.items[0].style,[8.+f32::from(coat),8.+f32::from(mark),0.,0.]);
    }}
    frame.clear();frame.pack(0,&h,Motion::default(),[1.,0.]);assert_eq!(frame.items[0].style,style(&h,0.));
    println!("HORSE_NATIVE_BODY_RIG_OK joints=16 half_scale=1 phenotype_pairs=35 legacy_style=1");
}
