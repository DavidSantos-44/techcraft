//! Trama. Parent-local coordinates are right, forward, up.
use super::Vec3;
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 22;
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
    } else if d <= 64. {
        1
    } else {
        2
    }
}
fn facing(yaw: f32) -> Basis {
    let (s, c) = yaw.sin_cos();
    Basis(V(c, 0., -s), V(-s, 0., -c), V(0., 1., 0.))
}
use crate::{
    math::IVec3,
    mobs::{Mob, MobKind},
    world::World,
};
const CAP: usize = 256;
#[derive(Clone, Copy, Default)]
struct Motion {
    cave: bool,
    phase: f32,
    walk: f32,
    wall: f32,
    ceiling: f32,
    floor_gap: Option<f32>,
    roof_gap: Option<f32>,
    hit: f32,
    fall: f32,
    attack: f32,
    crouch: f32,
    jump: f32,
    idle: f32,
}
fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn scale(cave: bool) -> f32 {
    if cave {
        0.68
    } else {
        1.
    }
}
fn hysteresis(last: usize, d: f32) -> usize {
    match last {
        0 if d < 26. => 0,
        1 if (22. ..=66.).contains(&d) => 1,
        2 if d > 62. => 2,
        _ => lod(d),
    }
}
// The support half-cycle moves back by precisely half a stride.
const STRIDE: f32 = 0.84;
fn step(leg: usize, phase: f32) -> (f32, f32) {
    let t = (phase
        + if (leg % 4 + leg / 4) % 2 == 0 {
            0.
        } else {
            0.5
        })
    .rem_euclid(1.);
    if t < 0.5 {
        ((0.25 - t) * STRIDE, 0.)
    } else {
        (
            (smooth(2. * t - 1.) - 0.5) * STRIDE * 0.5,
            0.173 * ((2. * t - 1.) * PI).sin(),
        )
    }
}
fn segment(a: Vec3, b: Vec3, normal: Vec3, length: f32) -> Joint {
    let y = b - a;
    let x = y.normalized().cross(normal).normalized();
    Joint {
        axes: Basis(x, y * (1. / length), x.cross(y.normalized())),
        offset: a,
    }
}
fn pose(pos: Vec3, yaw: f32, m: Motion) -> [Joint; N] {
    let size = scale(m.cave);
    let surface = Basis::rotate((m.wall + m.ceiling) * PI * 0.5, 0., 0.);
    let tilt = Basis::rotate(-0.20944 * (m.wall - m.ceiling) - 0.06 * m.walk, 0., 0.);
    let face = facing(yaw);
    let root = face
        .chain(surface)
        .chain(Basis::rotate(0., PI * m.fall, 0.));
    let origin = pos + face.map(V(0., 0.35 * m.wall, 0.5 * m.ceiling + 0.98 * size * m.fall));
    let swing = (TAU * m.phase).sin() * m.walk;
    let body = V(
        0.027 * swing,
        0.,
        0.5 + 0.026 * swing - 0.093 * m.crouch + 0.08 * m.jump + 0.105 * m.wall * (1. - m.ceiling),
    );
    let rot = tilt.chain(Basis::rotate(0., 0.045 * swing, 0.));
    let center = |p| body + rot.map(p);
    let mut joints = [Joint {
        axes: rot,
        offset: body,
    }; N];
    joints[0].offset = center(V(0., -0.527, 0.112));
    joints[0].axes.2 = rot.2 * (1. + 0.035 * (m.idle * 2.4).sin());
    joints[1].offset = center(V(0., 0.053, 0.));
    joints[2].offset = center(V(0., 0.557, 0.));
    let gape = 0.12 + 0.075 * (m.idle * 2.9).sin() + 0.61 * m.attack + 0.25 * m.jump;
    for k in 0..2 {
        let s = k as f32 * 2. - 1.;
        joints[3 + k] = Joint {
            axes: rot.chain(Basis::rotate(gape, -s * gape, 0.)),
            offset: center(V(s * 0.134, 0.758, -0.113)),
        };
    }
    joints[21].offset = joints[2].offset;
    for i in 0..8 {
        let s = if i < 4 { -1. } else { 1. };
        let k = i % 4;
        let (travel, lift) = step(i, m.phase);
        let hip = center(V(0.228 * s, 0.27 - 0.144 * k as f32, 0.));
        let mut tip = V(
            s * [1.09, 1.434, 1.414, 1.074][k],
            [1.03, 0.427, -0.353, -1.01][k] + travel * m.walk,
            lift * m.walk,
        );
        tip.x *= 1. + m.jump * 0.09;
        tip = tip * (1. - m.fall) + V(0.35 * s, hip.y, 0.73) * m.fall;
        // Unfold a planted foot along the two adjacent support planes.
        // Express it back in the moving frame before solving the knee.
        if m.fall == 0. && (m.roof_gap.is_some() || m.floor_gap.is_some()) {
            let along = tip.y * size;
            let lift = tip.z * size;
            let anchor = 0.35 * m.wall;
            let rise = 0.5 * m.ceiling;
            let (forward, height) = if let Some(roof) = m.roof_gap {
                let u = along + rise - roof;
                (
                    0.35 - u.max(0.) - lift * (1. - m.ceiling),
                    roof + u.min(0.) - lift * m.ceiling,
                )
            } else if let Some(gap) = m.floor_gap {
                let u = along + anchor - 0.35 + gap;
                (
                    0.35 + u.min(0.) - lift * m.wall,
                    u.max(0.) - gap + lift * (1. - m.wall),
                )
            } else {
                (anchor - lift, along)
            };
            let q = V(tip.x, (forward - anchor) / size, (height - rise) / size);
            tip = V(q.x, q.dot(surface.1), q.dot(surface.2));
        }
        // Analytic two-link IK. Bend outward and up in the support frame.
        let line = tip - hip;
        let d = line.length().max(0.001);
        let axis = line * (1. / d);
        let hint = V(s * 0.32, 0., 1.);
        let along = (d * d + 0.74 * 0.74 - 0.95 * 0.95) / (2. * d);
        let knee = hip
            + axis * along
            + (hint - axis * axis.dot(hint)).normalized()
                * (0.74 * 0.74 - along * along).max(0.001).sqrt();
        let n = V(0., 1., 0.);
        joints[5 + i * 2] = segment(hip, knee, n, 0.74);
        joints[6 + i * 2] = segment(knee, tip, n, 0.95);
    }
    for j in &mut joints {
        j.offset = origin + root.map(j.offset * size);
        let b = root.chain(j.axes);
        j.axes = Basis(b.0 * size, b.1 * size, b.2 * size);
    }
    joints
}
#[derive(Clone, Copy, Default)]
struct Track {
    key: Option<u64>,
    level: usize,
    last: f32,
    prev: Vec3,
    phase: f32,
    wall: f32,
    ceiling: f32,
    yaw: f32,
}
impl Track {
    fn sample(&mut self, g: &Mob, eye: Vec3, t: f32, world: &World) -> Motion {
        let d = (eye - g.pos).length();
        let cave = g.kind == MobKind::CaveSpider;
        let climb = cave && g.cave_climbing;
        let mut yaw = g.yaw;
        let mut roof_gap = None;
        let mut floor_gap = None;
        if climb {
            let p = g.pos;
            let solid = |v: Vec3| {
                world.is_solid(IVec3::new(
                    v.x.floor() as i32,
                    v.y.floor() as i32,
                    v.z.floor() as i32,
                ))
            };
            let gap = (p.y + 0.002).fract();
            if solid(p - V(0., gap + 0.02, 0.)) {
                floor_gap = Some(gap);
            }
            // Detect the ceiling before the front claws reach it.
            let clearance = (p.y + 0.48).ceil() - p.y;
            if clearance <= 1.1 && solid(p + V(0., clearance + 0.01, 0.)) {
                roof_gap = Some(clearance);
            }
            let mut best = -2.;
            for a in [0., PI * 0.5, PI, -PI * 0.5] {
                let normal = facing(a).1;
                let score = normal.dot(facing(g.yaw).1);
                if score > best && solid(p + normal * 0.39 + V(0., 0.22, 0.)) {
                    best = score;
                    yaw = a;
                }
            }
        }
        let wall = climb as u8 as f32;
        let ceiling = roof_gap.is_some_and(|gap| gap < 0.54) as u8 as f32;
        if self.key != Some(g.id) || t < self.last || t - self.last > 2. {
            *self = Self {
                key: Some(g.id),
                level: lod(d),
                last: t,
                prev: g.pos,
                wall,
                ceiling,
                yaw,
                phase: 0.,
            };
        }
        let dt = (t - self.last).min(0.1);
        let delta = g.pos - self.prev;
        self.prev = g.pos;
        self.last = t;
        self.level = hysteresis(self.level, d);
        let approach = |a: f32, b: f32| a + (b - a).clamp(-dt * 3.6, dt * 3.6);
        self.wall = approach(self.wall, wall);
        self.ceiling = approach(self.ceiling, ceiling);
        self.yaw += ((yaw - self.yaw + PI).rem_euclid(TAU) - PI).clamp(-dt * 11., dt * 11.);
        let distance = delta.x.hypot(delta.z).hypot(delta.y * self.wall);
        self.phase = (self.phase + distance.min(0.52) / (STRIDE * scale(cave))).fract();
        let near = self.level < 2;
        let clock = g.attack_cooldown / g.def().attack_cooldown_secs;
        Motion {
            cave,
            floor_gap,
            roof_gap,
            wall: smooth(self.wall),
            ceiling: smooth(self.ceiling),
            phase: self.phase,
            walk: (distance / (dt.max(0.0001) * 0.35)).min(1.),
            hit: (g.hurt_timer / 0.35).clamp(0., 1.),
            idle: if near { g.age } else { 0. },
            crouch: if near && clock > 0. && (eye - g.pos).length() < g.def().attack_range + 0.7 {
                1. - smooth(clock / 0.17)
            } else {
                0.
            },
            attack: if near {
                smooth((clock - 0.62) / 0.32)
            } else {
                0.
            },
            jump: if near && !climb {
                smooth(g.vel.y.abs() / 3.)
            } else {
                0.
            },
            fall: 0.,
        }
    }
}
#[derive(Clone, Copy)]
struct Fallen {
    cave: bool,
    pos: Vec3,
    yaw: f32,
    start: f32,
}
pub(super) struct Frame {
    items: Vec<Instance>,
    counts: [usize; 3],
    drops: [usize; 3],
    tracks: [Track; CAP],
    fallen: [Option<Fallen>; 16],
    next: usize,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            items: vec![Instance::zeroed(); 3 * N * CAP],
            counts: [0; 3],
            drops: [0; 3],
            tracks: [Track::default(); CAP],
            fallen: [None; 16],
            next: 0,
        }
    }
}
impl Frame {
    pub(super) fn clear(&mut self) {
        self.counts = [0; 3];
        self.drops = [0; 3];
    }
    pub(super) fn reset(&mut self) {
        self.clear();
        self.tracks.fill(Track::default());
        self.fallen.fill(None);
    }
    pub(super) fn die(&mut self, kind: MobKind, pos: Vec3, yaw: f32, start: f32) {
        self.fallen[self.next] = Some(Fallen {
            cave: kind == MobKind::CaveSpider,
            pos,
            yaw,
            start,
        });
        self.next = (self.next + 1) % 16;
    }
    fn pack(&mut self, l: usize, pos: Vec3, yaw: f32, m: Motion, t: f32) -> bool {
        let n = self.counts[l];
        if n == CAP {
            return false;
        }
        self.counts[l] += 1;
        for (i, j) in pose(pos, yaw, m).into_iter().enumerate() {
            let slot = if i == 21 {
                if !m.cave {
                    break;
                }
                self.drops[l] += 1;
                self.drops[l] - 1
            } else {
                n
            };
            self.items[(l * N + i) * CAP + slot] = Instance {
                basis: [
                    row(j.axes.0, i as f32),
                    row(j.axes.1, l as f32),
                    row(j.axes.2, m.fall),
                ],
                origin: row(j.offset, t),
                style: [m.cave as u8 as f32, m.attack, m.hit, m.idle],
            };
        }
        true
    }
    pub(super) fn add(&mut self, g: &Mob, eye: Vec3, t: f32, world: &World) -> bool {
        let start = (g.id.wrapping_mul(11400714819323198485) >> 56) as usize;
        let k = (0..CAP)
            .map(|i| (start + i) % CAP)
            .find(|&k| {
                self.tracks[k].key == Some(g.id)
                    || self.tracks[k].key.is_none()
                    || t - self.tracks[k].last > 2.
            })
            .unwrap_or(start);
        let m = self.tracks[k].sample(g, eye, t, world);
        self.pack(
            self.tracks[k].level,
            g.pos,
            self.tracks[k].yaw,
            m,
            t + (g.id % 23) as f32,
        )
    }
    pub(super) fn deaths(&mut self, eye: Vec3, t: f32) {
        for k in 0..16 {
            if let Some(f) = self.fallen[k] {
                let elapsed = t - f.start;
                if elapsed >= 0.84 {
                    self.fallen[k] = None;
                    continue;
                }
                self.pack(
                    lod((eye - f.pos).length()),
                    f.pos,
                    f.yaw,
                    Motion {
                        cave: f.cave,
                        fall: smooth(elapsed / 0.84),
                        ..Default::default()
                    },
                    t,
                );
            }
        }
    }
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;

#[cfg(test)]
mod tests {
    use super::*;
    fn foot(j: [Joint; N], i: usize) -> Vec3 {
        let upper = j[5 + i * 2];
        let lower = j[6 + i * 2];
        assert!((upper.offset + upper.axes.1 * 0.74 - lower.offset).length() < 0.0001);
        lower.offset + lower.axes.1 * 0.95
    }
    #[test]
    fn geometry_and_distance_bands() {
        assert_eq!([lod(23.), lod(24.), lod(64.), lod(65.)], [0, 1, 1, 2]);
        for (prev, d, next) in [
            (0, 25., 0),
            (0, 26., 1),
            (1, 22., 1),
            (1, 21., 0),
            (1, 66., 1),
            (1, 67., 2),
            (2, 63., 2),
            (2, 62., 1),
        ] {
            assert_eq!(hysteresis(prev, d), next);
        }
        let mut budget = 36000;
        for l in 0..3 {
            let mesh = sculpt::build(l);
            assert_eq!(mesh.spans.len(), 22);
            assert!(mesh.spans.iter().all(|s| !s.is_empty()));
            let n = mesh.indices.len() / 3;
            assert!(n <= budget);
            budget = n / 2;
            let has = |id| mesh.vertices.iter().any(|v| v.material % 16 == id);
            assert!(has(6) && has(10));
            assert_eq!(has(3), l < 2);
        }
    }
    #[test]
    fn variant_selects_scale_palette_and_drops() {
        let mut f = Frame::default();
        for cave in [false, true] {
            let m = Motion {
                cave,
                ..Default::default()
            };
            let size = if cave { 0.68 } else { 1. };
            let js = pose(Vec3::ZERO, 0., m);
            assert!((js[2].axes.0.length() - size).abs() < 0.0001);
            f.pack(0, Vec3::ZERO, 0., m, 0.);
            assert_eq!(f.items[cave as usize].style[0], cave as u8 as f32);
            assert_eq!(f.drops[0], cave as usize);
        }
        f.clear();
        assert_eq!(f.drops, [0; 3]);
    }
    #[test]
    fn stance_cancels_translation_in_both_sizes() {
        for cave in [false, true] {
            for i in 0..8 {
                let phase = if [0, 2, 5, 7].contains(&i) { 0. } else { 0.5 };
                let sample = |u: f32| {
                    foot(
                        pose(
                            V(0., 0., -u * STRIDE * scale(cave)),
                            0.,
                            Motion {
                                cave,
                                walk: 1.,
                                phase: phase + u,
                                ..Default::default()
                            },
                        ),
                        i,
                    )
                };
                assert!((sample(0.05) - sample(0.45)).length() < 0.0001);
                assert!(sample(0.25).y.abs() < 0.0001);
                assert!(sample(0.75).y > 0.1);
            }
        }
    }
    #[test]
    fn floor_wall_and_ceiling_support() {
        for ceiling in [false, true] {
            let mut prev = None;
            for k in 0..=100 {
                let t = k as f32 / 100.;
                let m = Motion {
                    cave: true,
                    wall: if ceiling { 1. } else { t },
                    ceiling: if ceiling { t } else { 0. },
                    roof_gap: ceiling.then_some(1. - 0.5 * t),
                    floor_gap: if ceiling { None } else { Some(t * 0.7) },
                    ..Default::default()
                };
                let p = pose(Vec3::ZERO, 0., m);
                for i in 0..8 {
                    let q = foot(p, i);
                    let on_wall = (q.z + 0.35).abs() < 0.0001;
                    let horizontal = if ceiling { 1. - 0.5 * t } else { -t * 0.7 };
                    assert!(on_wall || (q.y - horizontal).abs() < 0.0001);
                    if let Some(last) = prev {
                        assert!((foot(last, i) - q).length() < 0.025);
                    }
                }
                prev = Some(p);
            }
        }
    }
    #[test]
    fn reload_uses_existing_archive() {
        let mut world = World::new(17);
        let encode = |w: &World| crate::save::game_to_bytes(w, None, &Default::default());
        let old = encode(&world);
        assert!(crate::save::game_from_bytes(&old).is_ok());
        let cave = Mob::new(MobKind::CaveSpider, V(1., 90., 1.), 431);
        assert!(world.set_qa_cave_spiders(&[cave]));
        let mut restored = crate::save::game_from_bytes(&encode(&world)).unwrap();
        let mut mobs = Vec::new();
        assert!(crate::cave_spider::restore(
            &mut mobs,
            &restored.world.take_cave_spider_records()
        ));
        assert_eq!(mobs[0].kind, MobKind::CaveSpider);
        assert_eq!(old, encode(&restored.world));
    }
}
