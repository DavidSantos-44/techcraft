//! Coral. Parent-local coordinates are right, forward, up.
use super::Vec3;
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 8;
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
    if d < 16. {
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
    last: f32,
    deaths: Vec<(Vec3, f32, bool, f32)>,
    items: Vec<Instance>,
    counts: [[usize; N]; 3],
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            dust: Vec::with_capacity(CAP),
            last: 0.,
            deaths: Vec::with_capacity(32),
            items: vec![Instance::zeroed(); 3 * N * CAP],
            counts: [[0; N]; 3],
        }
    }
}
impl Frame {
    pub(super) fn emit(&mut self, system: &mut crate::anim::ParticleSystem, t: f32) {
        if t - self.last < 0.09 {
            return;
        }
        self.last = t;
        for p in self.dust.drain(..) {
            system.spawn_particle(p);
        }
    }
    pub(super) fn clear(&mut self) {
        self.dust.clear();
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
    pub(super) fn die(&mut self, p: Vec3, m: Option<&super::Mob>, t: f32) {
        if self.deaths.len() < 32 {
            self.deaths.push((
                p,
                m.map_or(0., |m| m.yaw),
                m.is_some_and(|m| m.is_juvenile()),
                t,
            ))
        }
    }
    pub(super) fn fallen(&mut self, eye: Vec3, t: f32) {
        self.deaths.retain(|d| (0.0..0.65).contains(&(t - d.3)));
        for j in 0..self.deaths.len() {
            let (p, y, b, s) = self.deaths[j];
            self.pose(
                p,
                eye,
                t,
                [0.7, 0.],
                y,
                b,
                false,
                false,
                0.,
                0.,
                false,
                (t - s) / 0.65,
            );
        }
    }
    pub(super) fn add(
        &mut self,
        m: &super::Mob,
        w: &crate::world::World,
        eye: Vec3,
        t: f32,
        light: [f32; 2],
    ) -> bool {
        let wet = [0., 0.2]
            .into_iter()
            .any(|h| crate::block::is_water(w.get_block((m.pos + V(0., h, 0.)).block_pos())));
        let dig = m.turtle_digging();
        if !wet
            && self.dust.len() < CAP
            && (eye - m.pos).length() < 16.
            && (dig
                || m.vel.length() > 0.2
                    && w.get_block((m.pos - V(0., 0.05, 0.)).block_pos()) == crate::block::SAND)
        {
            let (a, b) = m.yaw.sin_cos();
            let rear = V(a, 0., b);
            let side = V(b, 0., -a) * m.walk_phase.sin().signum();
            let size = if m.is_juvenile() { 0.45 } else { 1. };
            self.dust.push(crate::anim::Particle {
                pos: m.pos + (rear * 0.54 + side * 0.43) * size + V(0., 0.06, 0.),
                vel: rear * if dig { 1.6 } else { 0.4 }
                    + side * 0.32
                    + V(0., if dig { 1.8 } else { 0.5 }, 0.),
                tile: crate::texture::TILE_SAND,
                tint: [1.; 3],
                age: 0.,
                life: 0.36,
                size: 0.045 * size,
                gravity: 10.,
                drag: 1.,
            });
        }
        self.pose(
            m.pos,
            eye,
            t,
            light,
            m.yaw,
            m.is_juvenile(),
            wet,
            dig,
            m.walk_phase,
            m.vel.length().min(1.),
            m.hurt_timer > 0.,
            0.,
        )
    }
    fn pose(
        &mut self,
        p: Vec3,
        eye: Vec3,
        t: f32,
        light: [f32; 2],
        yaw: f32,
        baby: bool,
        swim: bool,
        dig: bool,
        phase: f32,
        speed: f32,
        hurt: bool,
        death: f32,
    ) -> bool {
        let l = lod((eye - p).length());
        if self.counts[l][0] >= CAP {
            return false;
        }
        let s = if baby { 0.45 } else { 1. };
        let t = t * if baby { 1.45 } else { 1. };
        let wave = (phase + if baby { t * 1.2 } else { 0. }).sin();
        let pull = if swim {
            (t * 3.8 + phase).sin()
        } else {
            wave * speed
        };
        let d = dig as u8 as f32;
        let w = swim as u8 as f32;
        let (sn, cs) = yaw.sin_cos();
        let root = Basis(V(cs, 0., -sn), V(-sn, 0., -cs), V(0., 1., 0.)).chain(Basis::rotate(
            0.,
            death * 1.57,
            0.,
        ));
        let origin = p + V(0., s * (0.22 * w + 0.48 * death), 0.) + root.1 * (-0.1 * d * s);
        let breath = 1. + 0.01 * (t * 2.).sin();
        let body = Basis::rotate(
            (4. * w * pull - 6. * d).to_radians(),
            0.05 * pull,
            0.052 * w * pull,
        );
        for i in 0..N {
            let side = if i % 2 == 1 { -1. } else { 1. };
            let mut scale = if baby {
                match i {
                    2 => 0.68,
                    3..=6 => 0.42,
                    _ => s,
                }
            } else {
                1.
            };
            let (offset, angles) = match i {
                0 | 1 => {
                    if i == 1 {
                        scale *= breath
                    }
                    (V(0., 0., if i == 0 { 0.4 } else { 0.22 } + 0.04 * d), body)
                }
                2 => (
                    V(0., 0.62 + 0.04 * w + pull * 0.025, 0.34 + 0.02 * w),
                    Basis::rotate(
                        (6. * w - 14. * d).to_radians(),
                        0.,
                        0.314 * d + 0.15 * (t * 0.85).sin() * (1. - w),
                    ),
                ),
                3..=6 => {
                    let front = i < 5;
                    let action = if front {
                        pull
                    } else {
                        (phase - 0.8 + t * 3.8 * w).sin() * if swim { 1. } else { speed }
                    };
                    let roll = if swim {
                        // The exported power stroke is followed by an asymmetric recovery.
                        side * action * if front { 34. } else { 16. }
                            + (t * 3.8 + phase).cos() * if front { 19. } else { 9. }
                            - if front { 4. } else { 2. }
                    } else {
                        -side * (if front { 10. + 6. * d } else { 8. + 2. * d } + action * 6.)
                    };
                    let pitch = if !front && dig {
                        3. - side * 21. * (t * 9.).sin()
                    } else {
                        0.
                    };
                    let sweep = if swim {
                        side * action * 0.14
                    } else {
                        0.28 * action + 0.04 * (t * 2. + side).sin()
                    };
                    (
                        V(
                            side * if front { 0.42 } else { 0.4 },
                            if front { 0.38 } else { -0.42 },
                            if front { 0.26 } else { 0.24 } + 0.04 * d,
                        ),
                        Basis::rotate(pitch.to_radians(), roll.to_radians(), sweep),
                    )
                }
                _ => (
                    V(0., -0.62, 0.26 + 0.06 * d),
                    Basis::rotate(0.17 * d, 0., 0.14 * (t * 3.).sin()),
                ),
            };
            let b = root.chain(angles);
            let blink = i == 2 && t.rem_euclid(5.3) < 0.14;
            self.put(
                l,
                i,
                origin + root.map(offset * s),
                Basis(b.0 * scale, b.1 * scale, b.2 * scale),
                light,
                hurt as u8 + 2 * blink as u8,
            )
        }
        true
    }
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[test]
fn coral_lod() {
    assert_eq!([15., 16., 32., 33.].map(lod), [0, 1, 1, 2]);
    let counts = [0, 1, 2].map(|l| {
        let mesh = sculpt::build(l);
        assert!(mesh.spans.iter().all(|r| !r.is_empty()));
        mesh.indices.len() / 3
    });
    println!("CORAL {counts:?}");
    assert!(counts[0] > counts[1] && counts[1] > counts[2]);
}
#[test]
fn coral_baby() {
    let mut f = Frame::default();
    for i in 0..100 {
        f.clear();
        f.pose(
            V(0., 0., 0.),
            V(0., 0., 1.),
            i as f32,
            [1., 0.],
            0.,
            true,
            i % 2 == 0,
            false,
            0.,
            1.,
            false,
            0.,
        );
        for (j, expected) in [0.45, 0.45, 0.68, 0.42, 0.42, 0.42, 0.42, 0.45]
            .into_iter()
            .enumerate()
        {
            let [x, y, z, _] = f.items[j * CAP].basis[0];
            assert!(((x * x + y * y + z * z).sqrt() - expected).abs() < 0.005)
        }
    }
}
