//! Prisma. Parent-local coordinates are right, forward, up.
use super::{push_box, App, GpuVertex, Vec3};
use crate::{
    endgame::{DragonBoss, DragonPhase},
    math::IVec3,
};
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 21;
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
fn anchor(i: usize) -> (usize, Vec3) {
    let s = if matches!(i, 9 | 10 | 13 | 14 | 17 | 18) {
        -1.
    } else {
        1.
    };
    match i {
        1 => (0, V(0., 1.83, 0.13)),
        2 | 3 => (i - 1, V(0., 1.48, 0.)),
        4 => (3, V(0., 0.47, -0.34)),
        5 => (0, V(0., -1.83, 0.)),
        6..=8 => (i - 1, V(0., -1.57, 0.)),
        9 | 11 => (0, V(s * 0.8, 0.70, 0.33)),
        10 | 12 => (i - 1, V(s * 3., 0.85, 0.)),
        13 | 15 | 17 | 19 => (
            0,
            V(
                s * if i < 17 { 0.59 } else { 0.82 },
                if i < 17 { 1.1 } else { -1.12 },
                -0.45,
            ),
        ),
        _ => (i - 1, V(s * 0.37, -0.38, -1.55)),
    }
}
fn lod(d: f32) -> usize {
    if d < 24. {
        0
    } else if d <= 64. {
        1
    } else {
        2
    }
}
#[derive(Clone, Copy, Default)]
struct Motion {
    phase: f32,
    land: f32,
    fire: f32,
    heal: f32,
    fall: f32,
}
fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn pose(b: &DragonBoss, m: Motion, t: f32, ground: impl Fn(Vec3) -> f32) -> [Joint; N] {
    let (sn, cs) = (b.yaw + m.fall * 2.9).sin_cos();
    let world = Basis(V(cs, 0., -sn), V(-sn, 0., -cs), V(0., 1., 0.));
    let land = smooth(m.land);
    let fly = 1. - land;
    let flame = m.fire;
    let hurt = (b.hurt_timer * 4.).min(1.);
    let beat = m.phase + hurt * (t * 23.).sin() * 0.45;
    let wave = |k: f32| (beat * 0.62 - k * 0.74).sin();
    let body = Joint {
        offset: b.pos + V(0., fly * 0.11 * wave(0.) - m.fall * m.fall * 3., 0.),
        axes: world.chain(Basis::rotate(fly * 0.042 * wave(0.), m.fall * 1.45, 0.)),
    };
    let mut a = [body; N];
    a[0].axes.0 = a[0].axes.0 * (1. + 0.027 * land * (2.4 * t).sin());
    let arch = land * (0.74 + 0.23 * flame) + 0.31 * hurt + fly * 0.09 * wave(-2.);
    let bend = -0.43 * land - 0.19 * flame + fly * 0.07 * wave(-1.);
    for i in 1..N {
        let (parent, p) = anchor(i);
        let offset = a[parent].at(p);
        let s = if matches!(i, 9 | 10 | 13 | 14 | 17 | 18) {
            -1.
        } else {
            1.
        };
        let rot = Basis::rotate;
        let mut axes = match i {
            1 => body.axes.chain(rot(arch, 0., 0.)),
            2 => a[1].axes.chain(rot(bend, 0., 0.)),
            3 => world.chain(rot(
                -0.18 * land - 0.48 * flame
                    + 0.18 * hurt
                    + fly * (b.vel.y * 0.032).clamp(-0.37, 0.3),
                0.,
                land * (1. - flame) * 0.46 * (t * 0.92).sin(),
            )),
            4 => a[3].axes.chain(rot(
                -0.05
                    - 0.69 * flame
                    - 0.18 * (b.phase == DragonPhase::Dive) as u8 as f32
                    - 0.41 * land * (1. - flame) * (t * 1.65).sin().max(0.).powi(6),
                0.,
                0.,
            )),
            5..=8 => a[parent].axes.chain(rot(
                fly * 0.077 * wave((i - 4) as f32) + land * [0.36, 0.14, -0.15, -0.31][i - 5],
                0.,
                fly * 0.14 * wave(i as f32) + land * 0.53,
            )),
            9..=12 => {
                let outer = i % 2 == 0;
                let flap = if outer {
                    (beat - std::f32::consts::TAU * 0.18).sin() * 0.48 - 0.18
                } else {
                    beat.sin() * 0.52 + 0.17
                };
                // Limit the downstroke while skimming the central island.
                let safe = smooth((b.pos.y - 165.) / 2.);
                let flap = flap.max(if outer { -0.40 } else { -0.23 } - safe);
                let lift = fly * flap * (1. - m.fall) + land * if outer { -1.54 } else { 1.18 }
                    - m.fall * 0.48;
                a[parent].axes.chain(rot(
                    0.,
                    -s * lift,
                    -s * land * if outer { 0.78 } else { 0.53 },
                ))
            }
            13 | 15 | 17 | 19 => {
                body.axes
                    .chain(rot(fly * (-0.92 + 0.07 * wave(i as f32)), 0., 0.))
            }
            _ => body.axes.chain(rot(-1.36 * fly * fly, 0., 0.)),
        };
        if i >= 14 && i % 2 == 0 && land > 0. {
            // Sole plane is shared across all three LODs.
            let floor = ground(offset + world.1 * 0.56);
            let height = (offset.y - floor).max(0.25);
            // Leave room for the toe as the lower leg swings through vertical.
            let stretch = height / 1.85;
            let toe_drop = 1.4 * axes.1.y.abs() + 0.6 * axes.0.y.abs();
            let limit = (height - toe_drop).max(0.1) / (1.85 * axes.2.y.max(0.01));
            axes.2 = axes.2 * (1. + land * (stretch - 1.)).min(limit);
        }
        a[i] = Joint { axes, offset };
    }
    a
}
pub(super) struct Frame {
    pub(super) active: bool,
    instances: [Instance; N],
    level: usize,
    motion: Motion,
    last: Option<f32>,
    death: Option<(DragonBoss, f32)>,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            active: false,
            instances: [Instance::zeroed(); N],
            level: 0,
            motion: Motion::default(),
            last: None,
            death: None,
        }
    }
}
impl Frame {
    pub(super) fn die(&mut self, b: Option<DragonBoss>, time: f32) {
        self.death = b.map(|b| (b, time));
    }
    fn pack(&mut self, a: [Joint; N], b: &DragonBoss, m: Motion, d: f32, t: f32) {
        self.active = true;
        self.level = lod(d);
        for (i, j) in a.into_iter().enumerate() {
            self.instances[i] = Instance {
                basis: [
                    row(j.axes.0, i as f32),
                    row(j.axes.1, m.phase),
                    row(j.axes.2, m.land),
                ],
                origin: row(j.offset, m.fall),
                style: [m.fire, m.heal, (b.hurt_timer * 4.).min(1.), t],
            };
        }
    }
}
impl App {
    pub(super) fn prism_frame(&self, t: f32, out: &mut Vec<GpuVertex>) {
        let mut f = self.prisma.borrow_mut();
        let (b, fall) = if let Some(b) = self.endgame.boss {
            f.death = None;
            (b, 0.)
        } else if let Some((b, at)) = f.death {
            let q = (t - at) / 2.4;
            if !(0.0..1.).contains(&q) {
                *f = Frame::default();
                return;
            }
            (b, q)
        } else {
            return;
        };
        let dt = f.last.map_or(0., |last| (t - last).clamp(0., 0.1));
        let target = match b.phase {
            DragonPhase::Perched => 1.,
            DragonPhase::Approach => 1. - ((b.pos - V(0.5, 165., 0.5)).length() / 8.).min(1.),
            _ => 0.,
        };
        let cloud = self
            .endgame
            .dragon_breath
            .clouds()
            .find(|c| c.source == crate::breath::BreathSource::PerchedFlame && c.is_alive());
        let fire = if cloud.is_some() && fall == 0. {
            1.
        } else {
            0.
        };
        let mut m = f.motion;
        if f.last.is_none() {
            m.land = target;
            m.fire = fire;
        }
        f.last = Some(t);
        m.land += (target - m.land).clamp(-dt * 1.6, dt * 2.6);
        m.phase += dt * (3.3 + 0.20 * b.vel.length().min(16.)) * (1. - fall);
        m.fire += (fire - m.fire).clamp(-dt * 3., dt * 6.);
        m.fall = fall;
        m.heal = if self.endgame.crystal_link.linked().is_some() {
            0.65 + 0.35 * (t * 8.).sin()
        } else {
            0.
        };
        f.motion = m;
        let a = pose(&b, m, t, |p| {
            let c = p.block_pos();
            ((c.y - 10)..=c.y)
                .rev()
                .find(|&y| self.world.is_solid(IVec3::new(c.x, y, c.z)))
                .map_or(161., |y| y as f32 + 1.)
        });
        f.pack(a, &b, m, (self.player.eye() - b.pos).length(), t);
        let mut spark = |p: Vec3, r: f32| {
            push_box(
                out,
                p,
                V(-r, -r, -r),
                V(r, r, r),
                t * 4.,
                crate::texture::TILE_WOOL,
                crate::texture::TILE_WOOL,
                [0.73, 0.09, 1.],
                [1., 1.],
            )
        };
        if let Some(c) = cloud.filter(|_| fall == 0.) {
            let mouth = a[3].at(V(0., 2.02, -0.43));
            for k in 0..32 {
                let u = (k as f32 / 32. + t * 1.75).fract();
                let spin = k as f32 * 2.4 + t;
                spark(
                    mouth + (c.pos - mouth) * u + V(spin.cos(), 0., spin.sin()) * (u * 0.62),
                    0.034 + 0.064 * u,
                );
            }
        }
        if fall > 0. {
            for k in 0..(fall * 150.) as usize {
                let q = t * 4. + k as f32 * 2.4;
                spark(
                    a[k % N].offset
                        + V(q.cos(), q.sin() * 0.6 + 1., (q * 1.3).sin()) * (fall * 2.7),
                    0.094 * (1. - fall),
                );
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mesh() {
        for l in 0..3 {
            let m = sculpt::build(l);
            println!(
                "LOD {l} cells {} triangles {} feet {:?}",
                m.cells,
                m.indices.len() / 3,
                m.indices[m.spans[14].start as usize..m.spans[14].end as usize]
                    .iter()
                    .map(|i| m.vertices[*i as usize].pos[2])
                    .fold(0f32, f32::min)
            );
            assert!(m.indices.len() / 3 <= [121202, 34000, 12000][l]);
            assert_eq!(m.spans.len(), N);
            let mut b = DragonBoss::new();
            b.pos = V(0.5, 165., 0.5);
            for step in 0..=24 {
                let land = step as f32 / 24.;
                let a = pose(
                    &b,
                    Motion {
                        land,
                        phase: land * 12.,
                        fire: land,
                        ..Default::default()
                    },
                    land,
                    |_| 161.,
                );
                for (i, span) in m.spans.iter().enumerate() {
                    let bottom = m.indices[span.start as usize..span.end as usize]
                        .iter()
                        .map(|idx| {
                            let [x, y, z] = m.vertices[*idx as usize].pos;
                            a[i].at(V(x, y, z)).y
                        })
                        .fold(f32::MAX, f32::min);
                    assert!(
                        bottom >= 160.999,
                        "LOD {l}, part {i}, step {step}, y={bottom}"
                    );
                    if step == 24 && i >= 14 && i % 2 == 0 {
                        assert!((bottom - 161.).abs() < 0.001);
                    }
                }
            }
            assert!(m.spans.iter().all(|r| !r.is_empty()));
            for mat in [EYE_ID, 6, 7, 8, 9] {
                assert!(m.vertices.iter().any(|v| v.material == mat));
            }
        }
    }
    const EYE_ID: u32 = 5;
    #[test]
    fn transient_effects() {
        use crate::breath::BreathSource;
        let mut app = App::build(super::super::AudioEngine::silent_for_test);
        let mut b = DragonBoss::new();
        b.phase = DragonPhase::Perched;
        b.pos = V(0.5, 165., 0.5);
        app.endgame.boss = Some(b);
        let mut v = Vec::new();
        app.prism_frame(0., &mut v);
        assert!(v.is_empty());
        app.endgame
            .dragon_breath
            .emit(BreathSource::PerchedFlame, V(0.5, 161., -6.5));
        app.prism_frame(0.1, &mut v);
        assert_eq!(v.len(), 32 * 36);
        assert_eq!(app.endgame.boss.unwrap().health, b.health);
        app.prisma.get_mut().die(app.endgame.boss.take(), 1.);
        app.prism_frame(2., &mut v);
        assert!(app.prisma.borrow().active && app.endgame.boss.is_none());
        app.prism_frame(3.5, &mut v);
        assert!(!app.prisma.borrow().active);
    }
    #[test]
    fn poses() {
        let mut b = DragonBoss::new();
        b.pos = V(0.5, 165., 0.5);
        for k in 0..121 {
            let t = k as f32 / 120.;
            let a = pose(
                &b,
                Motion {
                    land: t,
                    phase: 12. * t,
                    fire: t,
                    ..Default::default()
                },
                t,
                |_| 161.,
            );
            for i in 1..N {
                let (parent, p) = anchor(i);
                assert!(parent < i);
                assert!((a[parent].at(p) - a[i].offset).length() < 0.0001);
            }
        }
        assert_eq!([23.99, 24., 64., 64.01].map(lod), [0, 1, 1, 2]);
    }
}

#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
