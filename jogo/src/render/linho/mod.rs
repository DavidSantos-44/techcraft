//! Visual-only rig. Local coordinates are right, forward, up.
use super::{App, Mob, MobKind, Vec3};
use bytemuck::{Pod, Zeroable};
use std::collections::HashMap;
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const V: fn(f32, f32, f32) -> Vec3 = Vec3::new;
use crate::mobs::MobState;
const PARTS: usize = 31;
const CAP: usize = 128;
fn pivot(i: usize) -> Vec3 {
    let s = if i % 2 == 1 { -1. } else { 1. };
    match i {
        0 => V(0., 0., 0.95),
        1 => V(0., 0., 1.34),
        2 => V(0., 0.24, 1.60),
        3 | 4 => V(s * 0.34, 0.02, 1.30),
        5 | 6 => V(s * 0.44, 0.18, 1.005),
        7 => V(0., 0.22, 0.86),
        8 => V(0., 0., 0.916),
        9 | 10 => V(s * 0.135, 0., 0.42),
        _ => Vec3::ZERO,
    }
}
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
impl Joint {
    fn at(self, p: Vec3) -> Vec3 {
        self.offset + self.axes.map(p)
    }
    fn child(self, i: usize, rotation: Basis) -> Self {
        let p = pivot(i);
        let axes = self.axes.chain(rotation);
        Self {
            axes,
            offset: self.at(p) - axes.map(p),
        }
    }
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
#[derive(Clone, Copy)]
struct Outfit {
    region: usize,
    job: usize,
    baby: bool,
}
impl Outfit {
    fn visible(self, i: usize) -> bool {
        let hat = matches!(self.job, 0 | 4 | 5);
        match i {
            7 => matches!(self.job, 0 | 2 | 4 | 6 | 8),
            11 => self.job == 8,
            12 => !hat && self.region >= 4,
            13 => !hat && self.region == 1,
            14 => self.region == 3,
            15 => self.region >= 5,
            16..=20 => self.job == [0, 1, 4, 5, 6][i - 16],
            21..=28 => i == 21 + self.job,
            30 => self.job == 2,
            29 => false,
            _ => true,
        }
    }
}
fn level(d: f32, last: usize) -> usize {
    if d < 14. || last == 0 && d < 18. {
        0
    } else if d < 32. || last != 2 && d < 38. {
        1
    } else {
        2
    }
}
#[derive(Clone, Copy, Default)]
struct Signal {
    at: f32,
    accepted: bool,
    id: u64,
}
struct History {
    place: (u64, i32, i32),
    region: usize,
    lod: usize,
}
pub(super) struct Frame {
    groups: [Vec<Instance>; PARTS * 3],
    cache: HashMap<u64, History>,
    count: usize,
    signal: Option<Signal>,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            groups: std::array::from_fn(|i| {
                Vec::with_capacity(if i == 29 { CAP * 6 } else { CAP })
            }),
            cache: HashMap::with_capacity(CAP * 2),
            count: 0,
            signal: None,
        }
    }
}
fn gesture(job: usize, t: f32, s: f32) -> (f32, f32) {
    let beat = (t * 5.).sin();
    match job {
        0 => (0.87 + beat * 0.23, -0.54 + beat * 0.37),
        1 => (0.85, 0.19 + 0.05 * beat * s),
        2 if s < 0. => (1.18, 0.25 + 0.84 * (t * 8.).cos()),
        2 => (0.72, -0.22),
        3 => (0.92, 0.38 + beat * 0.3),
        4 => (1., -0.22 + s * beat * 0.44),
        5 => (1.16 + 0.52 * beat, 0.48 * (t * 5.).cos()),
        6 => (0.86 + 0.24 * s * beat, -0.15),
        _ => (0., 0.),
    }
}
impl Frame {
    pub(super) fn reset(&mut self) {
        self.clear();
        self.signal = None;
        self.cache.clear();
    }
    pub(super) fn clear(&mut self) {
        for g in &mut self.groups {
            g.clear()
        }
        self.count = 0;
    }
    pub(super) fn trade(&mut self, id: u64, at: f32, accepted: bool) {
        self.signal = Some(Signal { id, at, accepted });
    }
    fn add(&mut self, m: &Mob, o: Outfit, eye: Vec3, t: f32, l: usize, light: [f32; 2]) {
        if self.count >= CAP {
            return;
        }
        self.count += 1;
        let near = l == 0;
        let sleeping = m.state == MobState::Sleep;
        let panic = near && m.state == MobState::Flee;
        let work = near && m.state == MobState::Work;
        let clock = t + (m.id % 107) as f32 * 0.67;
        let phase = m.walk_phase
            * if o.baby {
                1.45
            } else if panic {
                1.24
            } else {
                1.
            };
        let speed = if sleeping || l == 2 {
            0.
        } else {
            m.vel.x.hypot(m.vel.z).min(1.)
        };
        let swing = phase.sin() * speed;
        let breath = if near {
            (clock * if sleeping { 1.35 } else { 2.8 }).sin()
        } else {
            0.
        };
        let blink = sleeping || near && clock.rem_euclid(4.3) < 0.042;
        let (sn, cs) = m.yaw.sin_cos();
        let right = V(cs, 0., -sn);
        let front = V(-sn, 0., -cs);
        let up = V(0., 1., 0.);
        let axes = Basis(right, front, up).chain(Basis::rotate(
            if sleeping {
                std::f32::consts::FRAC_PI_2
            } else {
                0.
            },
            0.,
            0.,
        ));
        let scale = if o.baby {
            Basis(V(0.72, 0., 0.), V(0., 0.72, 0.), V(0., 0., 0.62))
        } else {
            Basis::rotate(0., 0., 0.)
        };
        let root = Joint {
            axes: axes.chain(scale),
            offset: m.pos
                + up * if sleeping {
                    if o.baby {
                        0.25
                    } else {
                        0.3125
                    }
                } else {
                    swing.abs() * if o.baby { 0.094 } else { 0.021 }
                },
        };
        let mut body = root.child(
            0,
            Basis::rotate(-0.09 * panic as u8 as f32, swing * 0.035, 0.),
        );
        body.axes.1 = body.axes.1 * (1. + 0.018 * breath);
        body.offset = body.offset + body.axes.2 * (breath * 0.006);
        let neck = body.at(pivot(1));
        let dir = eye - neck;
        let mut yaw = 0.;
        let mut pitch = 0.;
        if l < 2 && !sleeping && dir.dot(front) > 0. && dir.length() < 29. {
            yaw = (-dir.dot(right)).atan2(dir.dot(front)).clamp(-0.59, 0.59);
            pitch = (dir.y - 0.25).atan2(dir.x.hypot(dir.z)).clamp(-0.29, 0.28);
        }
        if work {
            pitch = -0.21 + 0.045 * (clock * 5.).sin();
            yaw *= 0.2;
        }
        let signal = self
            .signal
            .filter(|e| near && !sleeping && e.id == m.id && (0.0..0.85).contains(&(t - e.at)));
        if let Some(e) = signal {
            let beat = ((t - e.at) * 15.).sin();
            if e.accepted {
                pitch += beat * 0.19
            } else {
                yaw += beat * 0.35
            }
        }
        let mut head = body.child(
            1,
            Basis::rotate(pitch, swing * if o.baby { 0.105 } else { 0.016 }, yaw),
        );
        if o.baby {
            let a = axes.chain(Basis::rotate(pitch, swing * 0.14, yaw));
            head.axes = Basis(a.0 * 0.8, a.1 * 0.8, a.2 * 0.8);
            head.offset = neck - head.axes.map(pivot(1));
        }
        let mut joints = [body; PARTS];
        for i in [1, 2, 12, 13, 16, 17, 18, 19, 20] {
            joints[i] = head;
        }
        for k in 0..2 {
            let s = if k == 0 { -1. } else { 1. };
            joints[9 + k] = root.child(
                9 + k,
                Basis::rotate(s * swing * if panic { 0.94 } else { 0.56 }, 0., 0.),
            );
            let (spread, lift) = if panic {
                (1.39, -0.56 + s * swing * 0.85)
            } else if work {
                gesture(o.job, clock, s)
            } else {
                (0., 0.)
            };
            let arm = body.child(
                3 + k,
                Basis::rotate(if panic { s * swing * 0.48 } else { 0. }, 0., 0.),
            );
            joints[3 + k] = arm;
            joints[5 + k] = arm.child(
                5 + k,
                Basis::rotate(lift + s * swing * 0.019, 0., 0.).chain(Basis::rotate(
                    0.,
                    0.,
                    -s * spread,
                )),
            );
        }
        if o.region >= 5 {
            joints[15].offset = joints[15].offset + body.axes.1 * 0.09;
        }
        if work && o.job == 1 {
            joints[22].offset = joints[22].offset + body.axes.1 * 0.46;
        }
        if work && o.job == 2 {
            let grip = joints[5].at(V(0.185, 0.27, 1.06));
            let a = body
                .axes
                .chain(Basis::rotate(-2.5 + 0.71 * (clock * 8.).cos(), 0., 0.));
            joints[23] = Joint {
                axes: a,
                offset: grip - a.map(V(0.255, 0.294, 0.91)),
            };
        }
        let instance = |j: Joint, i: usize| Instance {
            basis: [
                row(j.axes.0, o.region as f32),
                row(j.axes.1, o.job as f32),
                row(j.axes.2, i as f32),
            ],
            origin: row(j.offset, blink as u8 as f32),
            style: [light[0], light[1], l as f32, (m.hurt_timer * 3.).min(1.)],
        };
        for (i, j) in joints.into_iter().enumerate() {
            if o.visible(i) {
                self.groups[l * PARTS + i].push(instance(j, i));
            }
        }
        if let Some(e) = signal.filter(|e| e.accepted) {
            for k in 0..6 {
                let age = t - e.at;
                let a = k as f32 * 2.4 + age;
                let r = 0.055 * (1. - age);
                self.groups[29].push(instance(
                    Joint {
                        axes: Basis(right * r, front * r, up * r),
                        offset: neck
                            + up * (0.5 + age)
                            + right * (a.sin() * 0.5)
                            + front * (a.cos() * 0.45),
                    },
                    29,
                ))
            }
        }
    }
}
impl App {
    pub(super) fn linen_instance(&self, m: &Mob, t: f32) -> bool {
        use crate::{biome::Biome::*, village::Profession::*};
        let mut f = self.linen.borrow_mut();
        if f.count >= CAP {
            return false;
        }
        let d = (m.pos - self.player.pos).length();
        let c = m.villager.map(|v| v.village_center).unwrap_or_default();
        let place = (self.base_seed, c.x, c.z);
        if f.cache.len() >= CAP * 2 && !f.cache.contains_key(&m.id) {
            f.cache.clear();
        }
        let sample = || History {
            place,
            region: match crate::biome::biome_at(place.0, c.x, c.z) {
                Desert | Beach => 1,
                Savanna => 2,
                Forest | Mountains => 3,
                SnowyTaiga => 4,
                DarkForest | PaleGarden | River | Lake => 5,
                Jungle => 6,
                _ => 0,
            },
            lod: level(d, 1),
        };
        let h = f.cache.entry(m.id).or_insert_with(sample);
        if h.place != place {
            *h = sample();
        }
        h.lod = level(d, h.lod);
        let l = h.lod;
        let o = Outfit {
            region: h.region,
            job: match m.villager.and_then(|v| v.profession) {
                Some(Farmer) => 0,
                Some(Librarian) => 1,
                Some(Smith) => 2,
                Some(Cleric) => 3,
                None => 8,
            },
            baby: m.is_juvenile(),
        };
        f.add(
            m,
            o,
            self.player.eye(),
            t,
            l,
            self.light_at(m.pos + V(0., 1.6, 0.)),
        );
        true
    }
    pub(super) fn linen_gallery(&self, t: f32) {
        if self.base_seed != 430077
            || !self
                .current_world
                .as_ref()
                .is_some_and(|w| w.slug == "astra-linho")
        {
            return;
        }
        let mut f = self.linen.borrow_mut();
        let saved = f.signal;
        for i in 0..77 {
            let (region, col) = (i / 11, i % 11);
            let p = V(8. + (col as f32 - 5.) * 1.9, 150., 8. - region as f32 * 5.);
            let mut m = Mob::new(MobKind::Villager, p, 430077 + i as u64);
            m.id = u64::MAX - i as u64;
            m.yaw = std::f32::consts::PI;
            let cycle = t.rem_euclid(24.);
            m.state = match cycle as u32 {
                5..=9 => MobState::Work,
                14..=17 => MobState::Flee,
                18..=21 => MobState::Sleep,
                _ => MobState::Idle,
            };
            if col == 10 || m.state == MobState::Flee || cycle >= 22. {
                m.vel.x = 1.;
                m.walk_phase = t * 7.;
            }
            f.signal = if (10.0..14.).contains(&cycle) {
                Some(Signal {
                    id: m.id,
                    at: t - cycle % 2.,
                    accepted: cycle < 12.,
                })
            } else {
                None
            };
            let d = (p - self.player.pos).length();
            if d < 80. {
                let h = f.cache.entry(m.id).or_insert(History {
                    place: (0, 0, 0),
                    region,
                    lod: 1,
                });
                h.lod = level(d, h.lod);
                let l = h.lod;
                f.add(
                    &m,
                    Outfit {
                        region,
                        job: if col == 10 { 8 } else { col },
                        baby: col == 10,
                    },
                    self.player.eye(),
                    t,
                    l,
                    [1., 0.],
                );
            }
        }
        f.signal = saved;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limits_and_pivots() {
        for (d, last, l) in [
            (15., 0, 0),
            (15., 1, 1),
            (18., 0, 1),
            (35., 1, 1),
            (35., 2, 2),
            (31., 2, 1),
            (45., 0, 2),
            (8., 2, 0),
        ] {
            assert_eq!(level(d, last), l);
        }
        let root = Joint {
            axes: Basis::rotate(0.1, -0.3, 0.7),
            offset: V(5., 1., -11.),
        };
        for i in 0..11 {
            let child = root.child(i, Basis::rotate(0.23, 0.51, 0.11));
            assert!((child.at(pivot(i)) - root.at(pivot(i))).length() < 0.00001);
        }
    }
    fn sample(f: &mut Frame, m: &Mob, l: usize, t: f32) {
        f.clear();
        f.add(
            m,
            Outfit {
                region: 1,
                job: 2,
                baby: m.is_juvenile(),
            },
            V(0., 1.7, -3.),
            t,
            l,
            [1., 0.],
        );
    }
    #[test]
    fn poses_and_signals() {
        let mut m = Mob::new(MobKind::Villager, Vec3::ZERO, 1);
        m.id = 0;
        m.yaw = 0.;
        let mut f = Frame::default();
        sample(&mut f, &m, 0, 0.);
        assert_eq!(f.groups[1][0].origin[3], 1.);
        let idle = f.groups[5][0];
        m.state = MobState::Work;
        sample(&mut f, &m, 0, 1.);
        assert_ne!(idle.basis[0], f.groups[5][0].basis[0]);
        for k in 0..3 {
            assert_eq!(f.groups[1][0].basis[k][..3], f.groups[2][0].basis[k][..3]);
        }
        m.state = MobState::Idle;
        f.trade(m.id, 1., true);
        sample(&mut f, &m, 0, 1.1);
        assert_eq!(f.groups[29].len(), 6);
        let nod = f.groups[1][0];
        f.trade(m.id, 1., false);
        sample(&mut f, &m, 0, 1.1);
        assert!(f.groups[29].is_empty());
        assert_ne!(nod.basis, f.groups[1][0].basis);
        m.state = MobState::Sleep;
        sample(&mut f, &m, 0, 1.2);
        assert!(f.groups[0][0].basis[2][1].abs() < 0.001);
        m.state = MobState::Flee;
        m.vel.x = 2.;
        m.walk_phase = 1.1;
        sample(&mut f, &m, 2, 1.2);
        let far = f.groups[PARTS * 2 + 5][0];
        m.walk_phase = 2.5;
        sample(&mut f, &m, 2, 2.2);
        assert_eq!(far.basis, f.groups[PARTS * 2 + 5][0].basis);
    }
    #[test]
    fn baby_and_save() {
        let mut app = App::build(super::super::AudioEngine::silent_for_test);
        app.player.pos = V(0., 0., 2.);
        let mut m = Mob::new(MobKind::Villager, Vec3::ZERO, 9);
        m.villager_baby = true;
        let before = crate::save::game_to_bytes(&app.world, None, &Default::default());
        assert!(app.linen_instance(&m, 1.));
        let f = app.linen.borrow();
        let head = f.groups[1][0];
        let top = head.origin[1] + 1.94 * head.basis[2][1];
        assert!((top - 1.31).abs() < 0.025);
        assert_eq!(f.groups[0][0].basis[2][1], 0.62);
        assert_eq!(
            before,
            crate::save::game_to_bytes(&app.world, None, &Default::default())
        );
        assert!(crate::save::game_from_bytes(&before).is_ok());
    }
    #[test]
    fn layers() {
        for l in 0..3 {
            let mesh = sculpt::build(l);
            let mut range = usize::MAX..0;
            for region in 0..7 {
                for job in 0..10 {
                    let o = Outfit {
                        region,
                        job,
                        baby: false,
                    };
                    assert!(
                        [12, 13, 16, 18, 19]
                            .into_iter()
                            .filter(|i| o.visible(*i))
                            .count()
                            <= 1
                    );
                    let n = (0..PARTS)
                        .filter(|i| o.visible(*i))
                        .map(|i| {
                            assert!(!mesh.spans[i].is_empty(), "lod {l} part {i}");
                            mesh.spans[i].len() / 3
                        })
                        .sum::<usize>();
                    assert!(n <= [10500, 3000, 192][l]);
                    range.start = range.start.min(n);
                    range.end = range.end.max(n);
                }
            }
            println!(
                "lod {l} triangles {range:?} total cells {} base {:?}",
                mesh.cells,
                mesh.spans[..11].iter().map(|r| r.len() / 3).sum::<usize>()
            );
        }
    }
}

#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
