//! Rubra. Parent-local coordinates are right, forward, up.
use super::Vec3;
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 13;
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
    if d < 12. {
        0
    } else if d <= 32. {
        1
    } else {
        2
    }
}
const CAP: usize = 128;
pub(super) struct Frame {
    dust: Vec<crate::anim::Particle>,
    tracks: Vec<Track>,
    items: Vec<Instance>,
    counts: [[usize; N]; 3],
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            dust: Vec::with_capacity(CAP),
            tracks: vec![Track::default(); CAP * 3],
            items: vec![Instance::zeroed(); 3 * N * CAP],
            counts: [[0; N]; 3],
        }
    }
}
impl Frame {
    pub(super) fn emit(&mut self, system: &mut crate::anim::ParticleSystem) {
        for p in self.dust.drain(..) {
            system.spawn_particle(p);
        }
    }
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
        m: &super::Mob,
        w: &crate::world::World,
        eye: Vec3,
        t: f32,
        light: [f32; 2],
    ) -> bool {
        let age = m.fox_pounce_age();
        let d = (eye - m.pos).length();
        let k = m.id as usize % self.tracks.len();
        let tr = &mut self.tracks[k];
        if tr.id != Some(m.id) || t - tr.time > 1. {
            *tr = Track {
                id: Some(m.id),
                time: t,
                level: lod(d),
                rest: m.fox_sleeping() as u8 as f32,
                impact: -2.,
                ..Default::default()
            };
        }
        tr.level = level(d, tr.level);
        let dt = (t - tr.time).clamp(0., 0.1);
        tr.time = t;
        tr.rest += ((m.fox_sleeping() as u8 as f32) - tr.rest) * (dt * 5.);
        if age < 0.8 && m.vel.y < -0.1 {
            tr.falling = true;
        }
        if tr.falling && m.vel.y.abs() < 0.1 {
            tr.falling = false;
            let front = V(-m.yaw.sin(), 0., -m.yaw.cos());
            let at = m.pos + front * 0.48;
            if age < 0.9
                && [m.pos, at].iter().any(|p| {
                    [-0.1, 0.04].iter().any(|&y| {
                        matches!(
                            w.get_block((*p + V(0., y, 0.)).block_pos()),
                            crate::block::SNOW_BLOCK | crate::block::SNOW_LAYER
                        )
                    })
                })
            {
                tr.impact = t;
                for i in 0..16 {
                    if self.dust.len() >= CAP {
                        break;
                    }
                    let (s, c) = (i as f32 * 2.4).sin_cos();
                    self.dust.push(crate::anim::Particle {
                        pos: at + V(0., 0.1, 0.),
                        vel: V(s * 1.7, 1.8 + c, c * 1.7),
                        tile: crate::texture::TILE_SNOW,
                        tint: [0.85, 0.94, 1.],
                        age: 0.,
                        life: 0.54,
                        size: 0.07,
                        gravity: 7.,
                        drag: 0.1,
                    });
                }
            }
        }
        if age > 0.9 {
            tr.falling = false;
        }
        let since = t - tr.impact;
        let dive = if since < 0.5 {
            ((0.5 - since) / 0.24).clamp(0., 1.)
        } else if tr.falling {
            (-m.vel.y / 5.).min(1.)
        } else {
            0.
        };
        let speed = m.vel.x.hypot(m.vel.z);
        let motion = Motion {
            speed,
            phase: m.walk_phase,
            t: t + (m.id % 31) as f32,
            rest: tr.rest,
            dive,
            shake: if (0.45..0.9).contains(&since) {
                (since * 43.).sin() * (0.9 - since) * 35.
            } else {
                0.
            },
            crouch: if age < 0.12 { 1. - age / 0.12 } else { 0. },
            buried: since < 0.35,
            sniff: matches!(
                m.state,
                crate::mobs::MobState::FollowFood | crate::mobs::MobState::Wander
            ) && m.fox_held().is_none(),
            snow: m.fox_variant() == crate::raposa::Variante::Neve,
            baby: m.is_juvenile(),
            item: m.fox_held().is_some(),
            hurt: m.hurt_timer > 0.,
        };
        let l = tr.level;
        self.pose(m.pos, m.yaw, light, l, motion)
    }
    fn pose(&mut self, p: Vec3, yaw: f32, light: [f32; 2], l: usize, m: Motion) -> bool {
        if self.counts[l][0] >= CAP {
            return false;
        }
        let (sn, cs) = yaw.sin_cos();
        let root = Basis(V(cs, 0., -sn), V(-sn, 0., -cs), V(0., 1., 0.));
        let scale = if m.baby { 0.58 } else { 1. };
        let gait = (m.speed / 2.2).min(1.);
        let run = ((m.speed - 2.5) / 1.5).clamp(0., 1.);
        let beat = m.phase.sin();
        let stretch = run * beat.max(0.);
        let awake = (1. - m.dive) * (1. - m.rest);
        let item = m.item as u8 as f32;
        let mut nose = Vec3::ZERO;
        let mut tip = Vec3::ZERO;
        for i in 0..12 {
            if i == 11 && !m.item || i == 10 && l == 2 {
                continue;
            }
            let mut q = BASE[i];
            for k in 0..6 {
                q[k] += (ITEM[i][k] - q[k]) * item;
                q[k] += (CORRENDO[i][k] - q[k]) * stretch;
                q[k] += (PULANDO[i][k] - q[k]) * m.dive;
                q[k] += (DORMINDO[i][k] - q[k]) * m.rest;
            }
            let mut size = scale;
            if m.baby && (1..=4).contains(&i) {
                size = 0.75;
            }
            let bob = (0.023 * beat.abs() * gait - 0.12 * m.crouch) * awake;
            match i {
                0 => {
                    q[2] += bob + 0.012 * (m.t * 2.).sin();
                    q[4] += 3. * beat * gait * awake;
                    q[3] -= run * beat.min(0.) * 6. * awake;
                }
                1..=4 => {
                    q[2] += bob * 0.35 - 0.12 * m.buried as u8 as f32 * m.dive;
                    q[4] += m.shake;
                    if i == 2 && m.sniff {
                        q[3] -= (10. + 7. * (m.t * 9.).sin()) * awake;
                    }
                    if i >= 3 {
                        q[3] += awake * (run * 24. + 5. * (m.t * 4. + i as f32).sin());
                    }
                }
                5..=8 => {
                    let diagonal = if i == 5 || i == 8 { 1. } else { -1. };
                    let front = if i < 7 { 1. } else { -1. };
                    q[3] += awake
                        * (diagonal * beat * gait * (1. - run) * 28.
                            + front * run * beat.min(0.) * 34.);
                    q[2] += 0.012 * awake;
                }
                9 | 10 => {
                    // Keep the tail joint continuous as the base rises and the tip curls down.
                    if i == 9 {
                        q[3] -= 28. * awake * (1. - stretch);
                    } else {
                        q[3] += 14. * awake * (1. - stretch) + 30. * m.dive;
                        q[5] -= 13. * m.rest;
                    }
                    let lag = if i == 9 { 0. } else { 0.7 };
                    q[5] += awake * (8. + gait * 9.) * (m.t * 3. - lag).sin();
                    q[3] +=
                        awake * (5. * (m.phase - lag).sin() * gait - 12. * run * (1. - stretch));
                }
                _ => {}
            }
            let mut b = root.chain(Basis::rotate(
                q[3].to_radians(),
                q[4].to_radians(),
                q[5].to_radians(),
            ));
            let mut at = p + root.map(V(q[0], q[1], q[2])) * scale;
            if i == 2 {
                nose = at + b.map(V(0., 0.32, -0.09)) * size;
            }
            if i == 9 {
                if m.rest > 0. {
                    b = root.chain(Basis::rotate(
                        q[3].to_radians(),
                        0.,
                        (q[5] - 240. * m.rest).to_radians(),
                    ));
                }
                tip = at - b.1 * (0.52 * scale);
            }
            if i == 10 {
                at = tip;
            }
            if i == 11 {
                at = nose;
                b = root.chain(Basis::rotate(0.22 * beat * gait, 0., 0.));
            }
            let part = if i == 1 && m.rest > 0.5 { 12 } else { i };
            self.put(
                l,
                part,
                at,
                Basis(b.0 * size, b.1 * size, b.2 * size),
                light,
                m.snow as u8 + 2 * m.hurt as u8,
            );
        }
        true
    }
}
#[derive(Clone, Copy, Default)]
struct Track {
    id: Option<u64>,
    time: f32,
    level: usize,
    impact: f32,
    falling: bool,
    rest: f32,
}
#[derive(Clone, Copy, Default)]
struct Motion {
    speed: f32,
    t: f32,
    phase: f32,
    dive: f32,
    rest: f32,
    shake: f32,
    crouch: f32,
    buried: bool,
    sniff: bool,
    snow: bool,
    baby: bool,
    item: bool,
    hurt: bool,
}
fn level(d: f32, old: usize) -> usize {
    match old {
        0 if d < 13. => 0,
        1 if (11. ..33.).contains(&d) => 1,
        2 if d >= 31. => 2,
        _ => lod(d),
    }
}
include!("poses.rs");
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[test]
fn rubra_lod() {
    assert_eq!(
        [
            level(12.3, 0),
            level(11.7, 1),
            level(13.5, 0),
            level(32.4, 1),
            level(31.4, 2),
            level(34., 1)
        ],
        [0, 1, 1, 1, 2, 2]
    );
    let tris = [0, 1, 2].map(|l| {
        let m = sculpt::build(l);
        let base = m.spans[..11].iter().map(|s| s.len() / 3).sum::<usize>();
        println!(
            "RUBRA {l} base {base} item {}",
            base + m.spans[11].len() / 3
        );
        base
    });
    assert!(tris[0] > tris[1] && tris[1] > tris[2]);
}
#[test]
fn rubra_dive() {
    let mut f = Frame::default();
    for i in 0..100 {
        f.clear();
        f.pose(
            Vec3::ZERO,
            0.,
            [1., 0.],
            0,
            Motion {
                dive: i as f32 / 99.,
                ..Default::default()
            },
        );
        let tail = f.items[9 * CAP];
        let tip = f.items[10 * CAP];
        for k in 0..3 {
            assert!((tail.origin[k] - tail.basis[1][k] * 0.52 - tip.origin[k]).abs() < 1e-5);
        }
    }
    assert!(f.items[2 * CAP].basis[1][1] < -0.95);
    assert!(f.items[7 * CAP].basis[2][1] < 0.);
    assert!(f.items[10 * CAP].origin[1] > f.items[0].origin[1]);
}
#[test]
fn rubra_layers() {
    let mut f = Frame::default();
    for l in 0..3 {
        f.clear();
        f.pose(
            Vec3::ZERO,
            0.,
            [1., 0.],
            l,
            Motion {
                snow: true,
                baby: true,
                rest: 1.,
                item: true,
                ..Default::default()
            },
        );
        assert_eq!(f.counts[l][1], 0);
        assert_eq!(f.counts[l][12], 1);
        assert_eq!(f.counts[l][11], 1);
        assert_eq!(f.counts[l][10], usize::from(l != 2));
        let body = f.items[l * N * CAP];
        assert_eq!(body.origin[3], 1.);
        let head = f.items[(l * N + 12) * CAP];
        let length = |b: Instance| b.basis[0][..3].iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((length(body) - 0.58).abs() < 1e-5);
        assert!(length(head) > length(body));
    }
}
