//! Estalo. Parent-local coordinates are right, forward, up.
use super::Vec3;
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 12;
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
    style: [f32; 4],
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
use crate::{math::IVec3, mobs::Mob, world::World};
mod angles;
use angles::*;
const CAP: usize = 128;
const OFF: [usize; 13] = [
    0, 128, 256, 384, 512, 640, 768, 896, 1024, 1152, 1280, 1536, 3584,
];
const STRIDE: usize = OFF[N];
#[derive(Default, Clone, Copy)]
struct Track {
    id: Option<u64>,
    level: usize,
    last: f32,
    phase: f32,
    walk: f32,
    yaw: f32,
    attack: f32,
    cooldown: f32,
}
impl Track {
    fn update(&mut self, m: &Mob, locked: bool) {
        let dt = (m.age - self.last).clamp(0., 0.1);
        self.last = m.age;
        if locked {
            return;
        }
        self.yaw = m.yaw;
        let moving = (m.vel.x * m.vel.x + m.vel.z * m.vel.z).sqrt().min(1.);
        self.walk += (moving - self.walk) * (dt * 6.).min(1.);
        self.phase += dt * 4.3 * self.walk;
        if m.attack_cooldown > self.cooldown {
            self.attack = 0.8;
        }
        self.cooldown = m.attack_cooldown;
        self.attack = (self.attack - dt).max(0.);
    }
    fn pose(self) -> [[f32; 3]; 10] {
        let mut pose = REST;
        let phase = self.phase + 0.25 * (2. * self.phase).sin();
        let hit = (self.attack * std::f32::consts::PI / 0.8).sin().powi(2);
        for i in 0..10 {
            let arm = matches!(i, 2 | 3 | 6 | 7);
            let limb = i >= 2;
            let swing = (phase - if arm { 0.65 } else { 0. }).sin();
            let other = if limb && swing < 0. {
                if i < 6 {
                    i + 4
                } else {
                    i - 4
                }
            } else {
                i
            };
            for a in 0..3 {
                let mut target = STEP[other][a];
                if other != i && a == 1 {
                    target = -target;
                }
                let amount = if limb {
                    swing.abs()
                } else {
                    0.8 + 0.2 * swing.abs()
                };
                let mut v = REST[i][a] + (target - REST[i][a]) * amount * self.walk;
                if a == 2 {
                    v += STILL[i][2] * swing * self.walk * if i == 1 { 0.18 } else { 0.8 };
                }
                pose[i][a] = (v + (HIT[i][a] - v) * hit).to_radians();
            }
        }
        pose
    }
}
pub(super) struct Frame {
    items: Vec<Instance>,
    counts: [[usize; N]; 3],
    tracks: [Track; CAP],
    bursts: Vec<(Vec3, Option<IVec3>, f32)>,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            items: vec![Instance::zeroed(); STRIDE * 3],
            counts: [[0; N]; 3],
            tracks: [Track::default(); CAP],
            bursts: Vec::new(),
        }
    }
}
fn center(p: IVec3) -> Vec3 {
    V(p.x as f32 + 0.5, p.y as f32 + 0.5, p.z as f32 + 0.5)
}
fn pulse(t: f32) -> f32 {
    0.87 + 0.19 * (t * 2.1).sin()
}
impl Frame {
    pub(super) fn burst(&mut self, pos: Vec3, to: Option<IVec3>, t: f32) {
        self.bursts.push((pos, to, t));
    }
    pub(super) fn begin(&mut self, eye: Vec3, t: f32, w: &World, mobs: &[Mob]) {
        self.clear();
        for c in w.chunks() {
            if c.hearts.is_empty() {
                continue;
            }
            let (x, z) = c.pos.origin();
            for &index in &c.hearts {
                let i = index as i32;
                let p = IVec3::new(x + i % 16, i / 256, z + i / 16 % 16);
                if (center(p) - eye).length() > 96. {
                    continue;
                }
                let active = mobs.iter().any(|m| m.creaking_heart() == Some(p));
                self.heart(p, t, active);
            }
        }
        self.bursts.retain(|&(_, _, start)| t - start < 0.85);
        for i in 0..self.bursts.len() {
            let (pos, to, start) = self.bursts[i];
            let age = (t - start).max(0.);
            for j in 0..48 {
                let a = j as f32 * 2.4;
                let root = pos + V(0., 1.35, 0.);
                let p = if let Some(h) = to.filter(|_| j < 32) {
                    root + (center(h) - root) * ((j as f32 / 32. + age).fract())
                } else {
                    root + V(
                        a.sin() * (0.12 + age),
                        a.cos() + age * (2. - 5. * age),
                        (a * 3.).cos() * (0.14 + age),
                    )
                };
                self.emit(
                    0,
                    11,
                    p,
                    facing(a + age),
                    1. - age,
                    1.,
                    if to.is_none() && j % 3 != 0 { 1. } else { 0. },
                );
            }
        }
    }
    fn heart(&mut self, p: IVec3, t: f32, active: bool) {
        self.emit(
            0,
            10,
            center(p),
            facing(0.),
            1.002,
            pulse(t),
            active as u8 as f32,
        );
    }
    pub(super) fn clear(&mut self) {
        self.counts = [[0; N]; 3];
    }
    pub(super) fn reset(&mut self) {
        self.clear();
        self.tracks.fill(Track::default());
        self.bursts.clear();
    }
    fn emit(&mut self, l: usize, k: usize, pos: Vec3, b: Basis, scale: f32, alpha: f32, hit: f32) {
        let n = &mut self.counts[l][k];
        if *n >= OFF[k + 1] - OFF[k] {
            return;
        }
        self.items[l * STRIDE + OFF[k] + *n] = Instance {
            basis: [
                row(b.0 * scale, 0.),
                row(b.1 * scale, 0.),
                row(b.2 * scale, 0.),
            ],
            origin: row(pos, 1.),
            style: [k as f32, alpha, hit, 0.],
        };
        *n += 1;
    }
    pub(super) fn add(&mut self, m: &Mob, eye: Vec3) -> bool {
        let d = (m.pos - eye).length();
        let slot = self
            .tracks
            .iter()
            .position(|s| s.id == Some(m.id))
            .or_else(|| self.tracks.iter().position(|s| s.id.is_none()))
            .unwrap_or(m.id as usize % CAP);
        let s = &mut self.tracks[slot];
        if s.id != Some(m.id) || s.last > m.age {
            *s = Track {
                id: Some(m.id),
                level: lod(d),
                last: m.age,
                yaw: m.yaw,
                ..Default::default()
            };
        }
        s.level = hysteresis(s.level, d);
        s.update(m, m.creaking_observed());
        let l = s.level;
        if self.counts[l][0] >= CAP {
            return false;
        }
        let base = facing(s.yaw);
        let angles = s.pose();
        let mut pos = [m.pos; 10];
        let mut basis = [base; 10];
        for i in 0..10 {
            let [x, y, z] = angles[i];
            basis[i] = base.chain(Basis::rotate(x, y, z));
            let sign = if i < 6 { -1. } else { 1. };
            pos[i] = match i {
                0 => m.pos + V(0., 1.32, 0.),
                1 => pos[0] + basis[0].map(V(0., 0., 0.95)),
                2 | 6 => pos[0] + basis[0].map(V(sign * 0.34, 0., 0.8)),
                4 | 8 => pos[0] + basis[0].map(V(sign * 0.16, 0., -0.02)),
                _ => {
                    pos[i - 1]
                        + basis[i - 1].map(V(0., 0., if i == 3 || i == 7 { -0.58 } else { -0.6 }))
                }
            };
            self.emit(l, i, pos[i], basis[i], 1., pulse(m.age), 0.);
        }
        true
    }
}
fn hysteresis(last: usize, d: f32) -> usize {
    match last {
        0 if d < 26. => 0,
        1 if (22. ..50.).contains(&d) => 1,
        2 if d >= 46. => 2,
        _ => lod(d),
    }
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn creaking_pose() {
        let mut m = Mob::new(crate::mobs::MobKind::Creaking, Vec3::ZERO, 5);
        m.age = 0.1;
        m.vel.x = 2.;
        m.attack_cooldown = 1.;
        let mut s = Track::default();
        s.update(&m, false);
        let frozen = s.pose();
        for _ in 0..120 {
            m.age += 0.016;
            m.yaw += 0.1;
            s.update(&m, true);
            assert_eq!(frozen, s.pose());
            assert_eq!(s.yaw, 0.);
        }
        assert!((pulse(0.) - pulse(0.75)).abs() > 0.18);
        m.age += 0.016;
        s.update(&m, false);
        assert_ne!(frozen, s.pose());
    }
    #[test]
    fn creaking_heart() {
        use crate::chunk::{Chunk, ChunkPos};
        let mut c = Chunk::new(ChunkPos::from_world(0, 0));
        c.set(2, 100, 3, crate::mobs_novos::CREAKING_HEART);
        let mut loaded = Chunk::from_blocks(c.pos, c.blocks().to_vec()).unwrap();
        assert_eq!(loaded.hearts, vec![25650]);
        loaded.set(2, 100, 3, crate::block::AIR);
        assert!(loaded.hearts.is_empty());
        let mut f = Frame::default();
        let p = IVec3::new(2, 100, 3);
        f.heart(p, 1., false);
        f.heart(p, 1., true);
        let a = f.items[OFF[10]];
        let b = f.items[OFF[10] + 1];
        assert_eq!(a.basis, b.basis);
        assert_eq!(a.origin, b.origin);
        assert_eq!((a.style[2], b.style[2]), (0., 1.));
    }
    #[test]
    fn creaking_levels() {
        let mut l = 0;
        for (d, next) in [
            (25., 0),
            (27., 1),
            (23., 1),
            (51., 2),
            (47., 2),
            (45., 1),
            (21., 0),
        ] {
            l = hysteresis(l, d);
            assert_eq!(l, next);
        }
        let mut prev = usize::MAX;
        for l in 0..3 {
            let m = sculpt::build(l);
            let tris = m.spans[..10].iter().map(|r| r.len() / 3).sum::<usize>();
            println!("LOD {l} mob {tris} heart {}", m.spans[10].len() / 3);
            assert!(tris < prev);
            prev = tris;
            assert!(m.spans.iter().all(|r| !r.is_empty()));
            assert!(
                m.indices[m.spans[1].start as usize..m.spans[1].end as usize]
                    .iter()
                    .any(|i| m.vertices[*i as usize].material == 84)
            );
        }
    }
}
