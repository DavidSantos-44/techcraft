//! Serra. Parent-local coordinates are right, forward, up.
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
const CAP: usize = 256;
pub(super) struct Frame {
    tracks: Vec<Track>,
    native_len: usize,
    items: Vec<Instance>,
    counts: [[usize; N]; 3],
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            tracks: vec![Track::default(); CAP * 3],
            native_len: 0,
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
    // Native Lhama deliberately has no persistent ID. Observe the ordered
    // roster, and discard all history if continuity is not uniquely visible.
    // Actual add/remove owners call this after each structural mutation,
    // including remove + add between two draws returning to the same length.
    pub(super) fn begin_native(&mut self, native: &[crate::aldeia_zumbi::Lhama]) {
        let uncertain = self.native_len != native.len() || native.iter().enumerate().any(|(i,l)| {
            let Some(tr)=self.tracks.get(i) else { return true; };
            let Some(look)=tr.look else { return false; };
            if look != NativeLook::of(l) || !((l.pos-tr.p).length()<0.65) { return true; }
            // Two indistinguishable bodies both in the previous position's
            // observation radius must not inherit one another's shot/stride.
            native.iter().enumerate().any(|(j,other)| j!=i &&
                NativeLook::of(other)==look && (other.pos-tr.p).length()<0.65)
        });
        if uncertain { self.tracks.fill(Track::default()); }
        self.native_len = native.len();
    }
    pub(super) fn spit(&mut self, k: usize, time: f32, end: Vec3, l: &crate::aldeia_zumbi::Lhama) {
        if let Some(tr) = self.tracks.get_mut(k) {
            let look=NativeLook::of(l);
            if tr.look!=Some(look) || !((l.pos-tr.p).length()<0.65){*tr=Track::default();}
            tr.look=Some(look);tr.p=l.pos;
            // Exact contact already computed by the existing gameplay path.
            tr.shot=Some((time,end));
        }
    }
    pub(super) fn add(
        &mut self,
        k: usize,
        l: &crate::aldeia_zumbi::Lhama,
        eye: Vec3,
        t: f32,
        light: [f32; 2],
        trader: bool,
    ) -> bool {
        if !(l.vida > 0.) || !(l.pos - eye).length().is_finite() { return false; }
        let Some(tr) = self.tracks.get_mut(k) else {
            return false;
        };
        let look=NativeLook::of(l);
        if tr.look!=Some(look) || !((l.pos-tr.p).length()<0.65){*tr=Track::default();}
        tr.look=Some(look);
        let dt = (t - tr.time).clamp(0.001, 0.1);
        let distance = (l.pos - tr.p).length();
        if tr.time > 0. && t > tr.time && t - tr.time <= 0.25 && distance < 0.65 {
            tr.phase += distance * std::f32::consts::TAU / 0.805;
            tr.walk += ((distance / dt / 0.75).min(1.) - tr.walk) * (1. - (-18. * dt).exp());
        } else {
            tr.walk = 0.;tr.phase=0.;
        }
        tr.p = l.pos;
        tr.time = t;
        let d = (l.pos - eye).length();
        tr.lod = match tr.lod {
            0 if d < 7. => 0,
            1 if (6. ..10.).contains(&d) => 1,
            2 if d >= 9. => 2,
            _ => lod(d),
        };
        let shot = tr
            .shot
            .map(|(start, end)| (t - start, end))
            .filter(|(a, _)| (0. ..0.55).contains(a));
        let yaw = if let Some((age, end)) = shot {
            let delta = end - l.pos;
            let angle = delta.x.atan2(delta.z) - l.yaw;
            l.yaw
                + angle.sin().atan2(angle.cos()) * smooth(age / 0.14) * smooth((0.55 - age) / 0.22)
        } else {
            l.yaw
        };
        let m = Motion {
            phase: tr.phase,
            walk: tr.walk,
            t: t + k as f32 * 1.7,
            shot,
            trader,
            chest: l.bau,
            coat: if trader || l.cor.is_some() {
                0
            } else {
                (l.forca - 1) % 4
            },
            rug: l.cor.map(|c| c as u8),
            baby: false,
        };
        let level = tr.lod;
        self.pose(l.pos, yaw, light, level, m)
    }
    fn pose(&mut self, p: Vec3, yaw: f32, light: [f32; 2], l: usize, m: Motion) -> bool {
        if self.counts[l][0] >= CAP {
            return false;
        }
        let (s, c) = yaw.sin_cos();
        let root = Basis(V(c, 0., -s), V(s, 0., c), V(0., 1., 0.));
        let scale = if m.baby { 0.55 } else { 1. };
        let (t, f, w) = (m.t, m.phase, m.walk);
        let attack = m.shot.map_or(0., |(a, _)| {
            smooth(a / 0.14) * smooth((0.35 - a) / 0.18)
                - 0.18 * smooth((a - 0.19) / 0.08) * smooth((0.44 - a) / 0.16)
        });
        let bob = 0.013 * w * f.sin().abs();
        let breath = 1. + 0.012 * (2.6 * t).sin();
        let body = Basis::rotate(0., 0., 0.035 * w * f.sin());
        let neck = Basis::rotate(-0.14 * attack + 0.07 * w * f.sin(), 0., 0.);
        let base = V(0., 0.33 + 0.02 * attack, 1.1 + bob - 0.01 * attack);
        let top = base + neck.map(V(0., 0.02, 0.72 - 0.02 * attack));
        let head = Basis::rotate(
            -0.21 * attack - 0.05 * w * f.sin(),
            0.,
            0.22 * (t * 1.2).sin() * (1. - w) * (1. - attack),
        );
        let mut part = |i, at: Vec3, b: Basis, sz: f32, code: f32| {
            let b = root.chain(b);
            let q = sz * scale;
            self.put(
                l,
                i,
                p + root.map(at) * scale,
                Basis(b.0 * q, b.1 * q, b.2 * q),
                light,
                code,
            );
        };
        let coat = m.coat as f32;
        let center = V(0., 0., 0.98 + bob);
        part(
            0,
            center,
            Basis(body.0 * breath, body.1, body.2 * breath),
            1.,
            coat,
        );
        part(1, base, neck, 1., coat);
        let hs = if m.baby { 1.32 } else { 1. };
        part(2, top, head, hs, coat);
        for j in 0..2 {
            let sign = j as f32 * 2. - 1.;
            part(
                3 + j,
                top + head.map(V(sign * 0.085, -0.06, 0.1) * hs),
                head.chain(Basis::rotate(
                    0.53 * attack
                        + 0.24 * w * (f - 0.55).sin()
                        + 0.22 * (t * 2. + sign).sin().powi(15),
                    sign * (0.105 + 0.07 * attack),
                    0.,
                )),
                hs,
                coat,
            );
            if m.chest {
                part(
                    12 + j,
                    center + body.map(V(sign * 0.46, -0.03, 0.04)),
                    body,
                    1.,
                    0.,
                );
            }
        }
        for j in 0..4 {
            let phase = f + if j == 1 || j == 2 {
                std::f32::consts::PI
            } else {
                0.
            };
            let lift = phase.cos().max(0.) * w;
            let stride = 0.128 * phase.sin().asin() * w;
            let leg = Basis(
                V(1., 0., 0.),
                V(0., 1., 0.),
                V(0., -stride / 0.72, 1. - 0.18 * lift),
            );
            part(
                5 + j,
                V(
                    if j % 2 == 0 { -0.21 } else { 0.21 },
                    if j < 2 { 0.34 } else { -0.36 },
                    0.72,
                ),
                leg,
                1.,
                coat,
            );
        }
        part(
            9,
            V(0., -0.48, 1.14 + bob),
            Basis::rotate(0., 0., 0.35 * w * f.sin() + 0.38 * (t * 2.).sin().powi(9)),
            1.,
            coat,
        );
        if m.trader || m.rug.is_some() {
            let dye = if m.trader { 32 } else { 16 + m.rug.unwrap() };
            part(
                10,
                center,
                body,
                1.,
                dye as f32 + 0.45 + 0.4 * w * (f - 0.5).sin(),
            );
        }
        if m.trader {
            part(11, center, body, 1., 0.);
            part(
                14,
                V(0., 0.58, 1.38 + bob),
                Basis::rotate(0.24 * w * (f - 0.7).sin(), 0., 0.),
                1.,
                0.,
            );
        }
        if let Some((age, end)) = m.shot {
            let start = p + root.map(V(0., 0.84, 1.69)) * scale;
            for j in 0..4 {
                let u = (age - 0.15 - j as f32 * 0.026) / 0.29;
                if (0. ..1.).contains(&u) {
                    self.put(
                        l,
                        15,
                        start + (end - start) * u + V(0., 0.68 * u * (1. - u), 0.),
                        Basis(
                            root.0 * (1. / (j + 1) as f32),
                            root.1 * (1. / (j + 1) as f32),
                            root.2 * (1. / (j + 1) as f32),
                        ),
                        light,
                        0.,
                    );
                }
            }
        }
        true
    }
}
fn smooth(x: f32) -> f32 {
    let a = x.clamp(0., 1.);
    a * a * (3. - 2. * a)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct NativeLook { force:u8, tamed:bool, chest:bool, color:Option<u8>, carpet:Option<bool> }
impl NativeLook {
    fn of(l:&crate::aldeia_zumbi::Lhama)->Self{
        Self{force:l.forca,tamed:l.domada,chest:l.bau,color:l.cor.map(|c|c as u8),carpet:l.red_carpet_paid}
    }
}
#[derive(Default, Clone)]
struct Track {
    look:Option<NativeLook>,
    p: Vec3,
    time: f32,
    phase: f32,
    walk: f32,
    lod: usize,
    shot: Option<(f32, Vec3)>,
}
#[derive(Default, Clone, Copy)]
struct Motion {
    t: f32,
    phase: f32,
    walk: f32,
    trader: bool,
    chest: bool,
    baby: bool,
    rug: Option<u8>,
    coat: u8,
    shot: Option<(f32, Vec3)>,
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[test]
fn serra_geometry() {
    let mut prev = usize::MAX;
    for l in 0..3 {
        let mesh = sculpt::build(l);
        let tris = |i: usize| mesh.spans[i].len() / 3;
        let base = (0..11).map(tris).sum::<usize>();
        assert!(base < prev);
        prev = base;
        assert!(mesh.spans.iter().all(|s| !s.is_empty()));
        println!(
            "Serra {l} base {base} trader {} spit {}",
            (0..15).map(tris).sum::<usize>(),
            base + tris(15)
        );
    }
}

#[test]
fn serra_layers_and_contact() {
    let mut frame = Frame::default();
    for k in 0..60 {
        frame.clear();
        let phase = k as f32 * std::f32::consts::TAU / 60.;
        let m = Motion {
            walk: 1.,
            phase,
            chest: true,
            trader: true,
            shot: Some((k as f32 / 100., V(0., 1., 3.))),
            ..Default::default()
        };
        frame.pose(V(0., 0., 0.), 0., [1., 0.], 0, m);
        assert!(frame.counts[0][..15].iter().all(|&n| n == 1));
        let part = |i: usize| frame.items[i * CAP];
        let neck = part(1);
        let head = part(2);
        for axis in 0..3 {
            assert!(
                (neck.origin[axis] + 0.71 * neck.basis[2][axis] - head.origin[axis]).abs() < 0.04
            );
        }
        let height = |i| part(i).origin[1] - part(i).basis[2][1] * 23. / 32.;
        assert_eq!(height(5), height(8));
        assert!(height(5).min(height(6)).abs() < 0.003);
        if k == 27 {
            assert_eq!(frame.counts[0][15], 4);
        }
    }
    frame.clear();
    frame.pose(Vec3::default(), 0., [1., 0.], 0, Motion::default());
    assert_eq!(&frame.counts[0][10..], &[0; 6]);
}

#[test]
fn serra_native_identity_uncertainty_discards_history(){
    let mut f=Frame::default();
    let p=V(2.,70.,2.);let eye=p+V(0.,0.,4.);let light=[1.,0.];
    let a=crate::aldeia_zumbi::Lhama::nova(p,3);
    let mut b=a.clone();b.pos=p+V(0.,0.,2.);
    let mut roster=vec![a.clone(),b.clone()];
    f.begin_native(&roster);assert!(f.add(0,&roster[0],eye,1.,light,false));
    roster[0].pos.x+=0.1;f.begin_native(&roster);f.clear();
    assert!(f.add(0,&roster[0],eye,1.1,light,false));assert!(f.tracks[0].walk>0.);
    f.spit(0,1.1,p+V(0.,0.,3.),&roster[0]);assert!(f.tracks[0].shot.is_some());
    // Native owner removes one, then adds another before next draw. The
    // final vector length is the same, but no old slot animation survives.
    roster.remove(0);f.begin_native(&roster);
    roster.push(a.clone());f.begin_native(&roster);
    assert!(f.tracks.iter().all(|t|t.shot.is_none()&&t.walk==0.&&t.phase==0.));
    f.clear();assert!(f.add(0,&roster[0],eye,1.2,light,false));
    f.spit(0,1.2,p,&roster[0]);roster.swap(0,1);f.begin_native(&roster);
    assert!(f.tracks.iter().all(|t|t.shot.is_none()&&t.walk==0.));
    f.clear();assert!(f.add(0,&roster[0],eye,1.3,light,false));
    f.spit(0,1.3,p,&roster[0]);
    // Same signature, both possible continuations within the threshold.
    roster[1].pos=roster[0].pos+V(0.2,0.,0.);
    f.begin_native(&roster);assert!(f.tracks.iter().all(|t|t.shot.is_none()&&t.phase==0.));
    println!("SERRA_NATIVE_NO_HISTORY_TRANSFER_OK actual_remove_add_same_length=1 far_reorder=1 ambiguous_near=1");
}
