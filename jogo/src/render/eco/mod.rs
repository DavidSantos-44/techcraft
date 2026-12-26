//! Eco. Parent-local coordinates are right, forward, up.
use super::{push_box, GpuVertex, Vec3};
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 10;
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
fn delta(x: f32) -> f32 {
    (x + PI).rem_euclid(TAU) - PI
}
use crate::cidade_ancestral::guardiao::{Ataque, Guardiao};
#[derive(Default, Clone, Copy)]
struct Motion {
    listen: f32,
    sonic: f32,
    arm: f32,
    rage: f32,
    hit: f32,
    walk: f32,
    phase: f32,
    fall: f32,
    rise: f32,
    turn: f32,
}
fn ease(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
fn elbow(s: f32) -> Vec3 {
    V(s * 0.20, 0., -0.98)
}
fn pose(pos: Vec3, yaw: f32, m: Motion, t: f32) -> [Joint; N] {
    let world = facing(yaw);
    let breath = (t * 2.7).sin();
    let step = m.phase.sin() * m.walk;
    let pitch =
        (-16. * m.listen - 20. * m.sonic + 6. * m.hit - 39. * m.fall - 13. * m.rise).to_radians();
    let body = Joint {
        axes: world.chain(Basis::rotate(pitch, 0.064 * step, 0.)),
        offset: pos
            + world.map(V(
                0.08 * step,
                0.,
                1.26 + 0.021 * breath - 0.55 * ease(m.fall * 3.),
            )),
    };
    let mut a = [body; N];
    let child = |p: Vec3, r: Basis| Joint {
        offset: body.at(p),
        axes: body.axes.chain(r),
    };
    let glow = 1. + 0.038 * (t * 4.).sin() + 0.11 * m.sonic;
    a[1] = child(
        V(0., 0.52, 0.78),
        Basis(V(glow, 0., 0.), V(0., glow, 0.), V(0., 0., glow)),
    );
    a[2] = child(
        V(0., 0., 1.20),
        Basis::rotate(
            -pitch * 0.82 + 0.086 * (t * 2.7 - 0.48).sin(),
            0.06 * (m.phase - 0.52).sin() * m.walk,
            0.,
        ),
    );
    a[3] = child(
        V(0., 0.18 + 0.20 * m.sonic, 1.36),
        Basis::rotate(
            -0.454 * m.listen - 0.52 * m.rise + 0.24 * m.sonic + 0.045 * (t * 2.7 - 0.43).sin(),
            0.17 * m.listen * (t * 2.).sin(),
            m.turn,
        ),
    );
    for i in 0..2 {
        let s = 2. * i as f32 - 1.;
        let swing = (m.phase - 0.38).sin() * m.walk * s;
        let punch = if i == 0 { m.arm } else { 0. };
        a[4 + i] = child(
            V(0.92 * s, 0., 1.18),
            Basis::rotate(
                -pitch - 0.31 * swing - 0.68 * m.sonic + 2.32 * punch,
                -0.57 * s * m.sonic,
                0.,
            ),
        );
        let arm = a[4 + i];
        a[6 + i] = Joint {
            offset: arm.at(elbow(s)),
            axes: arm.axes.chain(Basis::rotate(
                0.046 + 0.13 * punch + 0.08 * (m.phase - 0.8).sin() * m.walk * s,
                0.,
                0.,
            )),
        };
        a[8 + i] = Joint {
            offset: pos
                + world.map(V(
                    0.324 * s,
                    0.,
                    1.26 + 0.081 * (step * s).max(0.) - 0.55 * ease(m.fall * 3.),
                )),
            axes: world.chain(Basis::rotate(
                0.31 * step * s - 1.08 * ease(m.fall * 3.),
                0.,
                0.,
            )),
        };
    }
    a
}
pub(super) struct Frame {
    active: bool,
    level: usize,
    instances: [Instance; N],
    last: Option<(Vec3, f32)>,
    yaw: f32,
    m: Motion,
    strike: Option<(Ataque, f32, Vec3)>,
    dead: Option<(Vec3, f32, f32)>,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            active: false,
            level: 0,
            instances: [Instance::zeroed(); N],
            last: None,
            yaw: 0.,
            m: Motion::default(),
            strike: None,
            dead: None,
        }
    }
}
impl Frame {
    pub(super) fn clear(&mut self) {
        self.active = false;
    }
    pub(super) fn attack(&mut self, a: Ataque, t: f32, p: Vec3) {
        self.strike = Some((a, t, p));
    }
    pub(super) fn die(&mut self, g: &Guardiao, t: f32) {
        self.dead = Some((g.pos, g.yaw, t));
    }
    fn pack(&mut self, pos: Vec3, yaw: f32, m: Motion, eye: Vec3, t: f32) -> [Joint; N] {
        self.active = true;
        self.level = lod((eye - pos).length());
        let mut a = pose(pos, yaw, m, t);
        if self.level == 2 {
            a[1].offset = a[0].at(V(0., 0.71, 0.78));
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
                origin: row(j.offset, t * 4.),
                style: [m.rage, m.sonic, m.hit, 0.],
            };
        }
        a
    }
    pub(super) fn render(
        &mut self,
        g: Option<&Guardiao>,
        t: f32,
        eye: Vec3,
        out: &mut Vec<GpuVertex>,
    ) {
        let dust = |out: &mut Vec<GpuVertex>, p: Vec3, r: f32, c: [f32; 3]| {
            let d = V(r, r, r);
            push_box(out, p, d * -1., d, 0., 1, 1, c, [1., 0.]);
        };
        let cyan = [0.12, 0.97, 0.89];
        let Some(g) = g else {
            if let Some((pos, yaw, start)) = self.dead {
                let f = (t - start) / 1.52;
                if f < 1. {
                    self.pack(
                        pos - V(0., 1.4 * ease(f * 2. - 1.), 0.),
                        yaw,
                        Motion {
                            fall: f,
                            ..Default::default()
                        },
                        eye,
                        t,
                    );
                    for i in 0..36 {
                        let a = i as f32 * 2.4;
                        dust(
                            out,
                            pos + V(a.cos() * f, (a + 3. * f).sin() + 1.4, a.sin() * f),
                            0.048 * (1. - f),
                            cyan,
                        );
                    }
                    return;
                }
            }
            if self.last.is_some() || self.dead.is_some() {
                *self = Self::default();
            }
            return;
        };
        self.dead = None;
        let (prev, last) = self.last.unwrap_or((g.pos, t));
        if self.last.is_none() {
            self.yaw = g.yaw;
        }
        let dt = (t - last).clamp(0., 0.12);
        self.last = Some((g.pos, t));
        let d = (prev - g.pos).length().min(0.21);
        let m = &mut self.m;
        m.walk = (m.walk * (-dt * 8.).exp() + d * 2.8).min(1.);
        m.phase += d * 4.;
        let target = g.alvos.iter().max_by_key(|a| a.ira);
        m.rage = target.map_or(0., |a| a.ira as f32 / 150.);
        let turn = delta(g.yaw - self.yaw);
        self.yaw += turn * ease(dt * 8.).max(dt * 3.);
        m.turn = turn.clamp(-0.57, 0.57);
        m.hit = g.ferido as f32 / 8.;
        m.rise = 1. - ease(g.altura());
        let distance = (eye - g.pos).length();
        let warn = if target.is_some_and(|a| {
            a.id == 1 && a.ira >= 80 && (a.local - eye + V(0., 1.62, 0.)).length() < 3.
        }) && distance < 15.5
        {
            ease(1. - g.espera as f32 / 13.)
        } else {
            0.
        };
        let mut sonic = if (eye - g.pos - V(0., 1.62, 0.)).length() > 2.6 {
            warn
        } else {
            0.
        };
        let mut arm = warn - sonic;
        let mut beam = None;
        if let Some((kind, start, to)) = self.strike {
            let elapsed = t - start;
            match kind {
                Ataque::Sonico if elapsed < 0.68 => {
                    sonic = 1. - ease((elapsed - 0.24) / 0.44);
                    beam = Some((to, elapsed));
                }
                Ataque::Golpe if elapsed < 0.42 => {
                    arm = (1. - ease((elapsed - 0.11) / 0.25)) * (m.arm.max(ease(elapsed / 0.1)));
                }
                _ => self.strike = None,
            }
        }
        let smooth = 1. - (-dt * 12.).exp();
        m.sonic += (sonic - m.sonic) * smooth;
        m.arm += (arm - m.arm) * smooth;
        m.listen += ((1. - m.walk)
            * (1. - m.sonic)
            * (1. - m.arm)
            * if target.is_some() {
                1.
            } else {
                ease((t * 0.91).sin())
            }
            - m.listen)
            * smooth
            * 0.42;
        let motion = *m;
        let pos = g.pos
            + V(
                0.025 * motion.rise * (t * 76.).sin(),
                -4.38 * motion.rise,
                0.,
            );
        let joints = self.pack(pos, self.yaw, motion, eye, t);
        if let Some((to, elapsed)) = beam {
            let from = joints[1].offset;
            let dir = (to - from).normalized();
            let side = V(dir.z, 0., -dir.x).normalized();
            let up = dir.cross(side);
            for i in 0..48 {
                let a = i as f32 * TAU / 48.;
                let center = from + (to - from) * ease(elapsed * 2.);
                dust(
                    out,
                    center + (side * a.cos() + up * a.sin()) * (0.23 + elapsed),
                    0.046,
                    cyan,
                );
                if elapsed < 0.24 {
                    dust(out, from + (to - from) * (i as f32 / 48.), 0.065, cyan);
                }
            }
        }
        if self.level == 0 && (g.emergindo > 0 || motion.walk > 0.4) {
            for i in 0..15 {
                let a = i as f32 * 2.4;
                let f = if g.emergindo > 0 {
                    (a + t * 3.).fract()
                } else {
                    (motion.phase / PI).fract() * 3.
                };
                if f < 1. {
                    let r = if g.emergindo > 0 { 1.1 } else { 0.32 };
                    dust(
                        out,
                        g.pos + V(r * a.cos(), f * (1. - f) * 1.2, r * a.sin()),
                        0.045 * (1. - f),
                        [0.19, 0.14, 0.23],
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
    #[test]
    fn geometry() {
        for l in 0..3 {
            let mesh = sculpt::build(l);
            println!(
                "LOD {l} cells {} triangles {}",
                mesh.cells,
                mesh.indices.len() / 3
            );
            assert_eq!(mesh.spans.len(), N);
            assert!((1..=236712).contains(&mesh.cells));
            for (i, s) in mesh.spans.iter().enumerate() {
                assert_eq!(s.is_empty(), l == 2 && i == 2);
            }
            assert!(mesh.indices.len() / 3 <= 98000);
        }
    }
    #[test]
    fn anchors() {
        for k in 0..101 {
            let t = k as f32 / 100.;
            let a = pose(
                V(0., 0., 0.),
                t,
                Motion {
                    listen: 1. - t,
                    sonic: t,
                    arm: t,
                    ..Default::default()
                },
                t,
            );
            for i in 0..2 {
                assert!((a[4 + i].at(elbow(i as f32 * 2. - 1.)) - a[6 + i].offset).length() < 1e-5);
            }
            assert!((a[0].at(V(0., 0.52, 0.78)) - a[1].offset).length() < 1e-5);
        }
    }
    #[test]
    fn levels() {
        assert_eq!([23.99, 24., 64., 64.1].map(lod), [0, 1, 1, 2]);
    }
}

#[cfg(test)]
#[test]
fn emergence_listen_strike() {
    let world = crate::world::World::new(7);
    let p = V(0., 40., 0.);
    let mut g = Guardiao {
        pos: p,
        vida: 500.,
        alvos: vec![],
        emergindo: 60,
        silencio: 0,
        espera: 0,
        idade: 0,
        yaw: 0.,
        ferido: 0,
    };
    let eye = p + V(0., 1.6, -8.);
    let mut f = Frame::default();
    let mut out = Vec::with_capacity(4096);
    for i in 0..60 {
        out.clear();
        f.render(Some(&g), i as f32 / 20., eye, &mut out);
        assert!(f.active);
        assert!(!g.ferir(100., p));
        assert_eq!(g.vida, 500.);
        assert_eq!(g.tick(&world, None), None);
    }
    g.irritar(1, p, 35);
    for i in 60..80 {
        f.render(Some(&g), i as f32 / 20., eye, &mut out);
    }
    assert!(f.m.listen > 0.9);
    g.irritar(1, eye, 100);
    let attack = g.tick(&world, Some(eye)).unwrap();
    assert_eq!(attack, Ataque::Sonico);
    f.attack(attack, 4., eye);
    f.render(Some(&g), 4.1, eye, &mut out);
    assert!(f.m.sonic > 0.6);
    assert!(!out.is_empty());
    f.die(&g, 5.);
    f.render(None, 5.5, eye, &mut out);
    assert!(f.active);
    f.render(None, 7., eye, &mut out);
    assert!(!f.active);
}
