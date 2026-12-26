//! Ocaso. Parent-local coordinates are right, forward, up.
use super::{push_box, App, GpuVertex, Vec3};
use crate::{
    endgame::Projectile,
    wither::{WitherBoss, WitherTarget, WITHER_CHARGE_SECS},
};
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 11;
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
mod poses;
use poses::PARTS;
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
fn delta(x: f32) -> f32 {
    (x + PI).rem_euclid(TAU) - PI
}
#[derive(Clone, Copy, Default)]
struct Motion {
    floor: f32,
    yaw: f32,
    aim: [[f32; 2]; 3],
    kick: [f32; 3],
    roar: f32,
    fall: f32,
    spin: f32,
    pulse: f32,
    next: usize,
    initialized: bool,
    armored: bool,
    charging: bool,
}
impl Motion {
    fn tick(
        &mut self,
        b: &WitherBoss,
        primary: Option<WitherTarget>,
        candidates: &[WitherTarget],
        dt: f32,
    ) -> [Option<Vec3>; 3] {
        let mut targets = [primary.map(|p| p.pos), None, None];
        if !self.initialized {
            self.yaw = b.yaw;
            self.armored = b.projectile_immune();
            self.charging = b.charging();
            self.initialized = true;
        }
        let yaw = targets[0].map_or(b.yaw, |p| {
            let d = p - b.pos;
            (-d.x).atan2(-d.z)
        });
        self.yaw += delta(yaw - self.yaw).clamp(-dt * 4., dt * 4.);
        let basis = facing(self.yaw);
        for i in 1..3 {
            let sign = if i == 1 { -1. } else { 1. };
            targets[i] = candidates
                .iter()
                .map(|c| c.pos)
                .filter(|p| {
                    let d = *p - b.pos;
                    !targets[..i].contains(&Some(*p))
                        && d.length() <= 48.
                        && d.length() >= 4.
                        && d.dot(basis.1) > 0.
                })
                .min_by(|a, bp| {
                    let score = |p: Vec3| {
                        let d = p - b.pos;
                        d.length() - 0.72 * sign * d.dot(basis.0)
                    };
                    score(*a).total_cmp(&score(*bp))
                });
        }
        self.roar = (self.roar - dt * 1.6).max(0.);
        if (b.projectile_immune() && !self.armored) || (!b.charging() && self.charging) {
            self.roar = 1.;
        }
        self.armored = b.projectile_immune();
        self.charging = b.charging();
        self.spin = (self.spin + dt * if b.charging() { 5.8 } else { 0.52 }).rem_euclid(TAU);
        let winding = targets[0].is_some() && b.shoot_cooldown < 0.46;
        self.pulse = (self.pulse
            + dt * if b.charging() || winding {
                13.
            } else if self.armored {
                7.
            } else {
                3.
            })
        .rem_euclid(TAU);
        for i in 0..3 {
            self.kick[i] = (self.kick[i] - dt * 3.6).max(0.);
            let p = PARTS[5 + 2 * i].rest;
            let head = b.pos + basis.map(V(p[0], p[1], p[2] - 2.47));
            let focus = targets[i].or_else(|| {
                if winding && i == self.next {
                    targets[0]
                } else {
                    None
                }
            });
            let (pitch, yaw) = if let Some(point) = focus {
                let d = point - head;
                (
                    d.y.atan2(d.x.hypot(d.z)).clamp(-0.72, 0.52),
                    (-d.dot(basis.0)).atan2(d.dot(basis.1)).clamp(-1.13, 1.13),
                )
            } else {
                let phase = b.age * 0.89 + i as f32 * 2.1;
                (
                    -0.09 + 0.095 * phase.cos(),
                    PARTS[5 + 2 * i].angles[2].to_radians() + 0.34 * phase.sin(),
                )
            };
            let ease = 1. - (-dt * 8.).exp();
            self.aim[i][0] += (pitch - self.aim[i][0]) * ease;
            self.aim[i][1] += (yaw - self.aim[i][1]) * ease;
        }
        targets
    }
    fn fire(&mut self, b: &WitherBoss, targets: [Option<Vec3>; 3], p: &mut Projectile) {
        let i = self.next;
        self.next = (i + 1) % 3;
        self.kick[i] = 1.;
        let head = pose(b, *self, None)[5 + 2 * i];
        let mouth = head.at(V(0., 0.55, -0.32));
        if let Some(point) = targets[i].or(targets[0]) {
            p.pos = mouth;
            p.vel = (point - mouth).normalized() * p.vel.length();
        }
    }
}
fn pose(b: &WitherBoss, m: Motion, reference: Option<f32>) -> [Joint; N] {
    let live = reference.is_none();
    let t = b.age;
    let world = facing(m.yaw);
    let hurt = (b.hurt_timer / 0.35).clamp(0., 1.);
    let origin = b.pos
        + V(
            0.,
            if live {
                (0.15 * (t * 1.8).sin()).max(m.floor + 2.40 - b.pos.y)
            } else {
                0.
            } - 2.47,
            0.,
        );
    let mut a = [Joint {
        offset: origin,
        axes: world,
    }; N];
    let attack = reference.unwrap_or(m.kick.into_iter().fold(m.roar, f32::max));
    for (i, p) in PARTS.iter().enumerate() {
        let idx = i.saturating_sub(5) / 2;
        let weight = if i >= 5 && live {
            m.kick[idx].max(m.roar)
        } else {
            attack
        };
        let mix = |x: [f32; 3], y: [f32; 3]| -> Vec3 {
            let c = |j: usize| x[j] + (y[j] - x[j]) * weight;
            V(c(0), c(1), c(2))
        };
        let loc = mix(p.rest, p.attack);
        let mut angles = mix(p.angles, p.strike) * (PI / 180.);
        let mut scale = if i >= 7 { 0.8 } else { 1. };
        let mut offset = if p.anchor {
            let parent = a[p.parent];
            parent.offset + parent.axes.map(loc) * (if i >= 7 { 1.25 } else { 1. })
        } else {
            origin + world.map(loc)
        };
        if live {
            match i {
                0 => {
                    angles.x -= 0.023 * b.vel.dot(world.1);
                    angles.y += b.vel.dot(world.0) * 0.018 + 0.052 * hurt * (t * 73.).sin();
                }
                1 => {
                    scale = (1. + 0.095 * m.pulse.sin())
                        * (1. - m.fall).powi(2)
                        * (1. - 0.86 * b.charge_timer / WITHER_CHARGE_SECS).max(0.12);
                }
                2 | 3 => {
                    let phase = t * 2.27 - (i - 2) as f32 * 0.94;
                    angles.x += 0.14 * phase.sin();
                    angles.y += 0.17 * phase.cos();
                }
                4 => angles.z += m.spin,
                5 | 7 | 9 => {
                    angles.x = if b.charging() { 0.42 } else { m.aim[idx][0] } + weight * 0.11;
                    angles.z = m.aim[idx][1];
                    offset = offset - world.1 * (m.kick[idx] * 0.105)
                        + world.map(V(
                            (idx as f32 * 2. - 2.).sin() * m.fall,
                            0.,
                            -2.1 * m.fall * m.fall,
                        ));
                    angles.y += m.fall * (idx as f32 - 0.7) * 2.7;
                }
                _ => {
                    angles.x = -0.105 - 0.036 * (t * 3. + idx as f32).sin()
                        + weight * (angles.x + 0.105)
                        - m.fall * 0.6;
                }
            }
        }
        let basis = if p.anchor {
            let v = a[p.parent].axes;
            Basis(v.0.normalized(), v.1.normalized(), v.2.normalized())
        } else {
            world
        };
        let r = basis.chain(Basis::rotate(angles.x, angles.y, angles.z));
        a[i] = Joint {
            axes: Basis(r.0 * scale, r.1 * scale, r.2 * scale),
            offset,
        };
    }
    a
}
pub(super) struct Frame {
    active: bool,
    instances: [Instance; N],
    level: usize,
    motion: Motion,
    death: Option<(WitherBoss, f32)>,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            active: false,
            instances: [Instance::zeroed(); N],
            level: 0,
            motion: Motion::default(),
            death: None,
        }
    }
}
impl Frame {
    pub(super) fn ground(&mut self, world: &crate::world::World, b: &WitherBoss) {
        let p = b.pos.block_pos();
        self.motion.floor = ((p.y - 4)..p.y)
            .rev()
            .find(|&y| world.is_solid(crate::math::IVec3::new(p.x, y, p.z)))
            .map_or(f32::NEG_INFINITY, |y| y as f32 + 1.);
    }
    pub(super) fn clear(&mut self) {
        self.active = false;
    }
    pub(super) fn die(&mut self, b: Option<WitherBoss>, t: f32) {
        self.death = b.map(|boss| (boss, t));
    }
    pub(super) fn step(
        &mut self,
        b: &WitherBoss,
        main: Option<WitherTarget>,
        candidates: &[WitherTarget],
        dt: f32,
        shot: Option<&mut Projectile>,
    ) -> bool {
        let old = self.motion.initialized && !self.motion.armored;
        let targets = self.motion.tick(b, main, candidates, dt.min(0.05));
        if let Some(p) = shot {
            self.motion.fire(b, targets, p);
        }
        old && self.motion.armored
    }
    fn pack(&mut self, b: &WitherBoss, m: Motion, eye: Vec3, reference: Option<f32>) -> [Joint; N] {
        self.active = true;
        self.level = lod((eye - b.pos).length());
        let mut a = pose(b, m, reference);
        if self.level == 2 {
            let d = (eye - a[1].offset).normalized();
            let right = if d.y.abs() > 0.99999 {
                V(1., 0., 0.)
            } else {
                V(-d.z, 0., d.x).normalized()
            };
            let up = V(-d.y * right.z, d.x.hypot(d.z), d.y * right.x);
            let size = a[1].axes.0.length();
            a[1].axes = Basis(right * size, d * size, up * size);
        }
        for (i, j) in a.into_iter().enumerate() {
            self.instances[i] = Instance {
                basis: [
                    row(j.axes.0, i as f32),
                    row(j.axes.1, self.level as f32),
                    row(j.axes.2, m.fall),
                ],
                origin: row(j.offset, m.pulse),
                style: [
                    b.projectile_immune() as u8 as f32,
                    b.charge_timer / WITHER_CHARGE_SECS,
                    (b.hurt_timer / 0.35).clamp(0., 1.),
                    m.roar,
                ],
            };
        }
        a
    }
}
fn mote(out: &mut Vec<GpuVertex>, p: Vec3, r: f32, angle: f32, bright: bool) {
    push_box(
        out,
        p,
        V(-r, -r, -r),
        V(r, r, r),
        angle,
        crate::texture::TILE_WOOL,
        crate::texture::TILE_WOOL,
        if bright {
            [0.61, 0.105, 0.93]
        } else {
            [0.048, 0.018, 0.064]
        },
        [0.75, 1.],
    );
}
pub(super) fn trail(out: &mut Vec<GpuVertex>, p: &Projectile) {
    for k in 1..=7 {
        let f = k as f32 / 7.;
        let angle = p.age * 12. + k as f32;
        mote(
            out,
            p.pos - p.vel * (f * 0.082).min(p.age) + V(angle.cos(), angle.sin(), 0.) * 0.112,
            0.083 * (1.1 - f),
            angle,
            k % 3 == 1,
        );
    }
}
impl App {
    pub(super) fn ocaso_frame(&self, t: f32, out: &mut Vec<GpuVertex>) {
        let mut f = self.ocaso.borrow_mut();
        let mut m = f.motion;
        let b = if let Some(b) = self.wither {
            if !m.initialized {
                m.yaw = b.yaw;
            }
            b
        } else if let Some((mut b, at)) = f.death {
            m.fall = (t - at) / 1.35;
            if !(0.0..1.).contains(&m.fall) {
                *f = Frame::default();
                return;
            }
            b.age += t - at;
            b.hurt_timer = 0.;
            b
        } else {
            return;
        };
        let a = f.pack(&b, m, self.player.eye(), None);
        if m.roar > 0. || m.fall > 0. {
            let spread = 1. - m.roar;
            for k in 0..48 {
                let phi = k as f32 * 2.4 + t;
                let center = if m.fall > 0. {
                    a[k % N].offset
                } else {
                    a[1].offset
                };
                let age = if m.fall > 0. { m.fall } else { spread };
                mote(
                    out,
                    center + V(phi.cos(), (phi * 1.71).sin(), phi.sin()) * (0.27 + age * 1.77),
                    0.068 * (1. - age),
                    phi,
                    k % 3 != 0,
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
    #[test]
    fn meshes() {
        for l in 0..3 {
            let mesh = sculpt::build(l);
            println!(
                "level {l} cells {} triangles {} spans {:?}",
                mesh.cells,
                mesh.indices.len() / 3,
                mesh.spans.iter().map(|r| r.len() / 3).collect::<Vec<_>>()
            );
            assert_eq!(mesh.spans.len(), N);
            for (i, r) in mesh.spans.iter().enumerate() {
                assert_eq!(r.is_empty(), l == 2 && i == 4);
            }
            assert!(mesh.indices.len() / 3 <= [48480, 13000, 4000][l]);
            let vertices = |i: usize| {
                mesh.indices[mesh.spans[i].start as usize..mesh.spans[i].end as usize]
                    .iter()
                    .map(|k| &mesh.vertices[*k as usize])
            };
            for i in [5, 7, 9] {
                assert!(vertices(i).any(|v| v.material == 6), "eyes {i} at {l}");
            }
            // Ray from the front through the center of the soul. Each quad has six indices.
            let front = |i: usize, z: f32| {
                mesh.indices[mesh.spans[i].start as usize..mesh.spans[i].end as usize]
                    .chunks_exact(6)
                    .filter_map(|q| {
                        let v = &mesh.vertices[q[0] as usize];
                        if v.normal[1] < 0.5 {
                            return None;
                        }
                        let p = v.pos;
                        let r = mesh.vertices[q[2] as usize].pos;
                        (p[0].min(r[0]) <= 0.
                            && p[0].max(r[0]) >= 0.
                            && p[2].min(r[2]) <= z
                            && p[2].max(r[2]) >= z)
                            .then_some(p[1])
                    })
                    .fold(-10f32, f32::max)
            };
            assert!(front(1, 0.) + 0.02 > front(0, -0.04), "core blocked at {l}");
            if l == 2 {
                assert_eq!(mesh.spans[1].len(), 6);
            }
        }
        assert_eq!([23.99, 24., 64., 64.01].map(lod), [0, 1, 1, 2]);
    }
    #[test]
    fn reference_anchors_and_clearance() {
        let b = WitherBoss::new(V(0., 2.47, 0.));
        for k in 0..=100 {
            let t = k as f32 / 100.;
            let a = pose(&b, Motion::default(), Some(t));
            for (i, p) in PARTS.iter().enumerate() {
                let point = V(p.rest[0], p.rest[1], p.rest[2]);
                if p.anchor {
                    let parent = a[p.parent];
                    let axes = parent.axes;
                    let expected = parent.offset
                        + Basis(
                            axes.0.normalized(),
                            axes.1.normalized(),
                            axes.2.normalized(),
                        )
                        .map(point);
                    assert!((expected - a[i].offset).length() < 0.0001);
                } else {
                    let end = V(p.attack[0], p.attack[1], p.attack[2]);
                    assert!(
                        (a[i].offset - facing(0.).map(point + (end - point) * t)).length() < 0.0001
                    );
                }
            }
            assert!(a[3].at(V(0., -0.02, -0.85)).y > 0.);
        }
    }
    #[test]
    fn aim_and_volley() {
        let mut b = WitherBoss::new(Vec3::ZERO);
        b.charge_timer = 0.;
        let mut f = Frame::default();
        let targets = [0., -7., 7.].map(|x| WitherTarget {
            pos: V(x, 0., -12.),
            is_player: false,
        });
        for _ in 0..40 {
            f.step(&b, Some(targets[0]), &targets, 0.05, None);
        }
        assert!(f.motion.aim[1][1] > 0.3 && f.motion.aim[2][1] < -0.3);
        let before = f.motion.aim[1][1];
        f.step(&b, Some(targets[0]), &[], 0.001, None);
        assert!((f.motion.aim[1][1] - before).abs() < 0.01);
        for i in 0..3 {
            let mut p = Projectile::new(
                crate::endgame::ProjectileKind::WitherSkull,
                b.pos,
                V(20., 0., 0.),
                8.,
            );
            f.step(&b, Some(targets[0]), &targets, 0.05, Some(&mut p));
            assert!(f.motion.kick[i] > 0.99);
            assert!((p.vel.length() - 20.).abs() < 0.001);
            assert!(
                (targets[i].pos - p.pos)
                    .normalized()
                    .dot(p.vel.normalized())
                    > 0.999
            );
            assert!(
                (p.pos - pose(&b, f.motion, None)[5 + i * 2].at(V(0., 0.55, -0.32))).length()
                    < 0.001
            );
        }
    }
    #[test]
    fn threshold_and_armored_flight() {
        use crate::{shell::Difficulty, wither::update_wither};
        let mut b = WitherBoss::new(V(0., 60., 0.));
        b.charge_timer = 0.;
        b.health = 151.;
        let mut f = Frame::default();
        f.step(&b, None, &[], 0.05, None);
        let mut plain = b;
        b.hurt(1., true);
        assert!(f.step(&b, None, &[], 0.05, None));
        assert!(!f.step(&b, None, &[], 0.05, None));
        b.hurt(10., true);
        assert_eq!(b.health, 150.);
        let target = Some(WitherTarget {
            pos: V(20., 60., 0.),
            is_player: true,
        });
        for boss in [&mut plain, &mut b] {
            update_wither(boss, target, Difficulty::Normal, 0.05);
        }
        assert!(b.vel.x > plain.vel.x && b.vel.y < plain.vel.y);
    }
    #[test]
    fn arrows_respect_walls_and_armor() {
        use crate::{
            block::{AIR, STONE},
            chunk::ChunkPos,
            endgame::ProjectileKind,
            math::IVec3,
        };
        let mut app = App::build(super::super::AudioEngine::silent_for_test);
        app.world.generate_area(ChunkPos::new(0, 0), 0);
        app.mobs.clear();
        for z in 7..=12 {
            app.world.set_block_quiet(IVec3::new(8, 110, z), AIR);
        }
        let mut b = WitherBoss::new(V(8.5, 110.5, 8.5));
        b.charge_timer = 0.;
        b.health = 158.;
        app.wither = Some(b);
        for (id, health) in [(STONE, 158.), (AIR, 150.), (AIR, 150.)] {
            app.world.set_block_quiet(IVec3::new(8, 110, 10), id);
            app.endgame.projectiles.push(Projectile::new(
                ProjectileKind::PlayerArrow,
                V(8.5, 110.5, 11.5),
                V(0., 0., -60.),
                8.,
            ));
            app.tick_projectiles(0.05, false);
            assert_eq!(app.wither.unwrap().health, health);
        }
    }
}
