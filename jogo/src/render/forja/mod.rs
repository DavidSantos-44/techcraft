//! Forja. Parent-local coordinates are right, forward, up.
use super::{push_box, GpuVertex, Vec3};
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 9;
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
impl Joint {
    fn at(self, p: Vec3) -> Vec3 {
        self.offset + self.axes.map(p)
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
mod reference;
use crate::mobs::{Mob, MobState};
use reference::{ELBOW, POSES};
const CAP: usize = 256;
#[derive(Default, Clone, Copy)]
struct Motion {
    attack: f32,
    offer: f32,
    walk: f32,
    phase: f32,
    hit: f32,
    fall: f32,
    idle: f32,
}
fn smooth(x: f32) -> f32 {
    let v = x.clamp(0., 1.);
    v * v * (3. - 2. * v)
}
fn xyz([x, y, z]: [f32; 3]) -> Vec3 {
    V(x, y, z)
}
fn pose(pos: Vec3, yaw: f32, m: Motion) -> [Joint; N] {
    let root = facing(yaw).chain(Basis::rotate(m.fall * PI * 0.5, 0., 0.));
    let offset = pos + V(0., 0.40 * m.fall, 0.);
    let mut parts = [Joint { axes: root, offset }; N];
    let step = m.walk * m.phase.sin();
    let lag = m.walk * (m.phase - 0.37).sin();
    for i in 0..N {
        let lerp = |k: usize| {
            let a = xyz(POSES[0][i][k]);
            a + (xyz(POSES[1][i][k]) - a) * m.attack + (xyz(POSES[2][i][k]) - a) * m.offer
        };
        let mut p = lerp(0);
        let mut r = lerp(1);
        let s = if i < 5 { -1. } else { 1. };
        if i != 4 && i != 7 {
            p.z += 0.014 * (m.idle * 2.).sin();
            p.x += 0.052 * step;
            r.y += 2.4 * step;
        }
        match i {
            1 => {
                r.z += 11. * (m.idle * 0.79).sin();
                r.x += m.hit * 8.;
                p.y -= m.hit * 0.043;
            }
            2 | 5 => r.x -= s * lag * 18.,
            3 | 6 => r.x -= s * (m.phase - 0.61).sin() * m.walk * 4.,
            4 | 7 => {
                r.x += s * step * 21.;
                p.z += 0.10 * (s * step).max(0.);
            }
            _ => {}
        }
        let parent = if matches!(i, 3 | 6) {
            parts[i - 1].axes
        } else {
            root
        };
        let axes = parent.chain(Basis::rotate(
            r.x.to_radians(),
            r.y.to_radians(),
            r.z.to_radians(),
        ));
        let offset = match i {
            3 | 6 => parts[i - 1].at(xyz(ELBOW[(i - 3) / 3])),
            8 => parts[6].at(V(-0.24, 0.30, -1.02)),
            _ => offset + root.map(p),
        };
        parts[i] = Joint { offset, axes };
    }
    parts
}
#[derive(Clone, Copy)]
struct Fallen {
    pos: Vec3,
    yaw: f32,
    start: f32,
}
#[derive(Default, Clone, Copy)]
struct Track {
    key: Option<u64>,
    last: f32,
    stage: u8,
    offer: f32,
    step: i32,
    hurt_until: f32,
    burst: Option<(f32, bool, Vec3)>,
}
pub(super) struct Frame {
    items: Vec<Instance>,
    counts: [usize; 3],
    tracks: [Track; CAP],
    fallen: [Option<Fallen>; 16],
    next: usize,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            items: vec![Instance::zeroed(); 3 * N * CAP],
            counts: [0; 3],
            tracks: [Track::default(); CAP],
            fallen: [None; 16],
            next: 0,
        }
    }
}
impl Frame {
    pub(super) fn clear(&mut self) {
        self.counts = [0; 3];
    }
    pub(super) fn reset(&mut self) {
        self.clear();
        self.tracks.fill(Track::default());
        self.fallen.fill(None);
    }
    pub(super) fn die(&mut self, pos: Vec3, yaw: f32, start: f32) {
        self.fallen[self.next] = Some(Fallen { pos, yaw, start });
        self.next = (self.next + 1) % self.fallen.len();
    }
    fn pack(
        &mut self,
        l: usize,
        pos: Vec3,
        yaw: f32,
        m: Motion,
        stage: u8,
        combat: bool,
        t: f32,
    ) -> bool {
        let n = self.counts[l];
        if n >= CAP {
            return false;
        }
        self.counts[l] += 1;
        for (i, j) in pose(pos, yaw, m).into_iter().enumerate() {
            let size = if i == 8 {
                smooth(m.offer * 3. - 2.)
            } else {
                1.
            };
            self.items[(l * N + i) * CAP + n] = Instance {
                basis: [
                    row(j.axes.0 * size, i as f32),
                    row(j.axes.1 * size, 0.),
                    row(j.axes.2 * size, 0.),
                ],
                origin: row(j.offset, t),
                style: [stage as f32, m.hit, combat as u8 as f32, l as f32],
            };
        }
        true
    }
    pub(super) fn add(&mut self, g: &Mob, eye: Vec3, t: f32, out: &mut Vec<GpuVertex>) -> bool {
        let l = lod((g.pos - eye).length());
        let combat = g.state == MobState::Chase || g.attack_cooldown > 0.;
        let stage = crate::mob_model::golem_crack_stage(g.health);
        let phase = g.walk_phase * 0.72;
        let walk = (g.vel.x.hypot(g.vel.z) / 2.7).min(1.);
        let step = (phase / PI).floor() as i32;
        let slot = (g.id.wrapping_mul(11400714819323198485) >> 56) as usize;
        let idx = (0..CAP)
            .map(|n| (slot + n) % CAP)
            .find(|&k| {
                self.tracks[k].key == Some(g.id)
                    || self.tracks[k].key.is_none()
                    || t - self.tracks[k].last > 3.
            })
            .unwrap_or(slot);
        let track = &mut self.tracks[idx];
        if track.key != Some(g.id) {
            *track = Track {
                key: Some(g.id),
                last: t,
                stage,
                step,
                ..Default::default()
            };
        }
        let dt = (t - track.last).clamp(0., 0.15);
        track.last = t;
        if g.hurt_timer > 0. {
            track.hurt_until = t + 5.;
        }
        let cycle = (g.age + (g.id % 29) as f32) % 29.;
        let offering = !combat && t >= track.hurt_until && walk < 0.2 && cycle < 5.;
        track.offer = (track.offer + if offering { dt * 1.65 } else { -dt * 3.8 }).clamp(0., 1.);
        if l == 0 && ((step != track.step && walk > 0.3) || stage > track.stage) {
            track.burst = Some((t, stage > track.stage, g.pos));
        }
        if let Some((start, rust, base)) = track
            .burst
            .filter(|(start, _, _)| t - start < 0.29 && l == 0)
        {
            let f = (t - start) / 0.29;
            for i in 0..9 {
                let a = i as f32 * TAU / 9.;
                let r = V(0.031, 0.033, 0.031) * (1. - f);
                push_box(
                    out,
                    base + V(0., if rust { -f * f } else { 0.28 * f }, 0.)
                        + V(
                            a.sin() * (0.46 + f * 0.38),
                            if rust { 1.5 + a.sin() * 0.5 } else { 0.08 },
                            a.cos() * (0.46 + f * 0.38),
                        ),
                    r * -1.,
                    r,
                    0.,
                    crate::texture::TILE_IRON_DUST,
                    crate::texture::TILE_IRON_DUST,
                    [0.71, 0.47, 0.24],
                    [1., 0.],
                );
            }
        }
        track.step = step;
        track.stage = stage;
        let elapsed = g.def().attack_cooldown_secs - g.attack_cooldown;
        let attack = if g.throw_ready > 0. {
            0.19 * smooth(g.throw_ready)
        } else if g.attack_cooldown > 0. {
            (0.19 + 0.81 * smooth(elapsed / 0.12)) * (1. - smooth((elapsed - 0.22) / 0.32))
        } else {
            0.
        };
        let offer = smooth(track.offer) * (1. - attack);
        let weight = (1. - offer - attack).max(0.);
        let m = Motion {
            attack,
            offer,
            walk: walk * weight,
            phase,
            idle: g.age,
            hit: (g.hurt_timer * 3.).min(1.),
            ..Default::default()
        };
        self.pack(l, g.pos, g.yaw, m, stage, combat, t)
    }
    pub(super) fn deaths(&mut self, eye: Vec3, t: f32, out: &mut Vec<GpuVertex>) {
        for k in 0..self.fallen.len() {
            if let Some(f) = self.fallen[k] {
                let elapsed = t - f.start;
                if elapsed > 1.52 {
                    self.fallen[k] = None;
                    continue;
                }
                let fall = smooth(elapsed / 1.38);
                self.pack(
                    lod((eye - f.pos).length()),
                    f.pos,
                    f.yaw,
                    Motion {
                        fall,
                        ..Default::default()
                    },
                    3,
                    false,
                    t,
                );
                for i in 0..16 {
                    let a = i as f32 * 2.4;
                    let r = V(0.036, 0.026, 0.04) * (1. - fall);
                    push_box(
                        out,
                        f.pos + V(a.sin() * fall, 2.32 * (1. - fall), a.cos() * fall),
                        r * -1.,
                        r,
                        0.,
                        1,
                        1,
                        if i % 4 == 0 {
                            [0.92, 0.17, 0.08]
                        } else {
                            [0.32, 0.61, 0.14]
                        },
                        [1., 0.],
                    );
                }
            }
        }
    }
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mobs::MobKind;
    #[test]
    fn meshes_and_crack_masks() {
        for l in 0..3 {
            let m = sculpt::build(l);
            let tris = m.indices.len() / 3;
            println!("Forja LOD {l}: {} voxels {tris} triangles", m.cells);
            assert_eq!(m.spans.len(), N);
            assert!(tris <= [39508, 11000, 3000][l] && tris > 800);
            if l == 0 {
                assert!(m.cells.abs_diff(120164) < 1500);
            }
            assert_eq!(m.spans[8].is_empty(), l == 2);
            for stage in 1..4 {
                assert_eq!(m.vertices.iter().any(|v| v.material >> 6 == stage), l < 2);
            }
            assert!(m.vertices.iter().any(|v| (v.material & 63) % 10 == 9));
            if l == 2 {
                assert!(!m
                    .vertices
                    .iter()
                    .any(|v| matches!((v.material & 63) % 10, 4..=7)));
            }
        }
    }
    #[test]
    fn endpoints_and_wrist() {
        for k in 0..=100 {
            for offering in [false, true] {
                let t = k as f32 / 100.;
                let motion = Motion {
                    offer: if offering { t } else { 0. },
                    attack: if offering { 0. } else { t },
                    ..Default::default()
                };
                let joints = pose(Vec3::ZERO, 0., motion);
                for (i, arm) in [2, 5].into_iter().enumerate() {
                    assert!(
                        (joints[arm].at(xyz(ELBOW[i])) - joints[arm + 1].offset).length() < 1e-5
                    );
                }
                assert_eq!(joints[8].offset, joints[6].at(V(-0.24, 0.30, -1.02)));
                if k == 100 {
                    let pose = &POSES[if offering { 2 } else { 1 }];
                    for idx in [0, 1, 2, 4, 5, 7] {
                        assert!(
                            (joints[idx].offset - facing(0.).map(xyz(pose[idx][0]))).length()
                                < 1e-5
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn batches_and_offer_cancel() {
        assert_eq!([23.99, 24., 64., 64.01].map(lod), [0, 1, 1, 2]);
        let mut f = Frame::default();
        let mut out = Vec::new();
        let mut mob = Mob::new(MobKind::Golem, Vec3::ZERO, 29);
        mob.id = 29;
        mob.age = 1.;
        for i in 0..12 {
            f.clear();
            f.add(&mob, Vec3::ZERO, i as f32 / 10., &mut out);
        }
        assert!(f.items[8 * CAP].basis[0][0] > 0.9);
        mob.hurt_timer = 0.3;
        for i in 12..17 {
            f.clear();
            f.add(&mob, Vec3::ZERO, i as f32 / 10., &mut out);
        }
        assert_eq!(f.items[8 * CAP].basis[0][0], 0.);
        f.clear();
        for id in 0..10 {
            mob.id = id;
            assert!(f.add(&mob, Vec3::ZERO, 2., &mut out));
        }
        assert_eq!(f.counts, [10, 0, 0]);
        f.clear();
        f.die(Vec3::ZERO, 0., 2.);
        f.deaths(Vec3::ZERO, 2.6, &mut out);
        assert_eq!(f.counts[0], 1);
        f.clear();
        f.deaths(Vec3::ZERO, 4., &mut out);
        assert_eq!(f.counts[0], 0);
    }
    #[test]
    fn launch_only_when_damage_lands() {
        let mut mobs = vec![
            Mob::new(MobKind::Golem, Vec3::ZERO, 41),
            Mob::new(MobKind::Zombie, Vec3::ZERO, 43),
        ];
        let hits = [(mobs[1].id, 7., V(1., 0., 0.), Some(mobs[0].id))];
        let r = crate::item::ItemRegistry::new();
        crate::mobs::apply_mob_hits(&mut mobs, &hits, &r);
        assert_eq!(mobs[1].vel.y, 8.5);
        mobs[1].vel.y = 0.;
        let hits = [(mobs[1].id, 0., V(1., 0., 0.), Some(mobs[0].id))];
        crate::mobs::apply_mob_hits(&mut mobs, &hits, &r);
        assert_eq!(mobs[1].vel.y, 0.);
    }
}
