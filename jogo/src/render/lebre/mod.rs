//! Lebre. Parent-local coordinates are right, forward, up.
use super::Vec3;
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
const CAP: usize = 128;
pub(super) struct Frame {
    tracks: Vec<Track>,
    items: Vec<Instance>,
    counts: [[usize; N]; 3],
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            tracks: vec![Track::default(); CAP * 3],
            items: vec![Instance::zeroed(); 3 * N * CAP],
            counts: [[0; N]; 3],
        }
    }
}
impl Frame {
    pub(super) fn clear(&mut self) {
        self.counts = [[0; N]; 3]
    }
    fn put(&mut self, l: usize, i: usize, p: Vec3, b: Basis, light: [f32; 2], color: u32) {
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
        _w: &crate::world::World,
        eye: Vec3,
        t: f32,
        light: [f32; 2],
    ) -> bool {
        let d = (eye - m.pos).length();
        let idx = m.id as usize % self.tracks.len();
        let tr = &mut self.tracks[idx];
        if tr.id != Some(m.id) || t - tr.time > 0.5 {
            *tr = Track {
                id: Some(m.id),
                time: t,
                level: lod(d),
                ..Default::default()
            };
        }
        tr.level = level(d, tr.level);
        let dt = (t - tr.time).clamp(0., 0.05);
        tr.time = t;
        let v = m.vel.y;
        let launched = v > 3. && tr.v <= 0.;
        if launched || tr.v < -1. && v.abs() < 0.05 {
            tr.squash = 1.;
        }
        tr.v = v;
        tr.squash = (tr.squash - dt * 7.).max(0.);
        let target = if v.abs() > 0.001 {
            ((v + 5.) / 3.).clamp(0., 1.)
        } else {
            0.
        };
        tr.air += (target - tr.air) * (dt * 14.).min(1.);
        let clock = t + (m.id % 53) as f32;
        let turn = 0.23 * (clock * 1.7).sin().powi(5);
        let color = coat(m.id);
        let goal = 0.07
            + 0.87 * tr.air
            + 0.31 * tr.squash
            + if color == 5 { 0.63 * (1. - tr.air) } else { 0. };
        for (k, a) in tr.ears.iter_mut().enumerate() {
            let dir = k as f32 * 2. - 1.;
            a.step(goal + dir * turn * 0.36, dt);
        }
        let l = tr.level;
        let motion = Motion {
            t: clock,
            turn,
            ear: tr.ears.map(|e| e.x),
            air: tr.air,
            squash: tr.squash,
            color,
            baby: m.is_juvenile(),
            seed: m.id,
            hurt: m.hurt_timer > 0.,
        };
        self.pose(m.pos, m.yaw, light, l, motion)
    }
    fn pose(&mut self, p: Vec3, yaw: f32, light: [f32; 2], l: usize, m: Motion) -> bool {
        if self.counts[l][0] >= CAP {
            return false;
        }
        let (sn, cs) = yaw.sin_cos();
        let root = Basis(V(cs, 0., -sn), V(-sn, 0., -cs), V(0., 1., 0.));
        let scale = if m.baby { 0.55 } else { 1. };
        let flags = m.color + 8 * m.hurt as u32 + 16 * ((m.seed ^ (m.seed >> 32)) as u32 & 0xfffff);
        let mut put = |i, pos: Vec3, b: Basis, size: f32| {
            let s = scale * size;
            self.put(
                l,
                i,
                p + root.map(pos) * scale,
                root.chain(Basis(b.0 * s, b.1 * s, b.2 * s)),
                light,
                flags,
            )
        };
        let (j, q, t) = (m.air, m.squash, m.t);
        let killer = m.color == 5;
        let k = if killer { 1. - j } else { 0. };
        let mix = |a: f32, b: f32, c: f32| a + (b - a) * j + (c - a) * k;
        // Vertical travel comes from physics. Subtract the reference apex from airborne pivots.
        let breath = 0.009 * (t * 3.).sin();
        let mut body = Basis::rotate(mix(10., 24., 16.).to_radians(), 0., 0.);
        body.2 = body.2 * (1. - 0.17 * q + breath);
        put(
            0,
            V(0., mix(-0.08, -0.02, -0.1), 0.38 + 0.04 * k - 0.06 * q),
            body,
            1.,
        );
        let head = V(
            0.,
            mix(0.24, 0.50, 0.34),
            mix(0.72, 0.62, 0.68) - 0.1 * q + breath,
        );
        let big = if m.baby { 1.26 } else { 1. };
        let face = Basis::rotate(mix(0., 12., 6.).to_radians(), 0., m.turn);
        put(1, head, face, big);
        let nose = head + face.map(V(0., 0.18, -0.08)) * big;
        put(2, nose, face, big * (1. + 0.047 * (t * 18.).sin()));
        if killer {
            put(3, nose + face.map(V(0., 0.18, -0.115)) * big, face, big);
        }
        let base = [13., 14., 16.][l] / 32.;
        for i in 0..2 {
            let s = i as f32 * 2. - 1.;
            let twitch = if i == 0 {
                (t * 1.45).sin().max(0.).powi(32) * 0.33
            } else {
                0.
            };
            let ear = Basis::rotate(m.ear[i] - 0.21 * j, 0.14 * s + twitch, 0.);
            put(
                4 + i,
                head + face.map(V(s * 0.14, -0.08, 0.20)) * big,
                face.chain(ear),
                big,
            );
            let mut arm = Basis::rotate(
                (72. * j + k * if i == 0 { 52. } else { 38. }).to_radians(),
                0.,
                0.,
            );
            arm.2 = arm.2 * (1. - q * 0.19);
            put(
                6 + i,
                V(
                    s * 0.14,
                    mix(0.2, 0.305, 0.3),
                    base * (1. - q * 0.19) - 0.066 * j + 0.04 * k,
                ),
                arm,
                1.,
            );
            put(
                8 + i,
                V(
                    s * (0.285 - 0.015 * j),
                    mix(-0.24, -0.38, -0.26),
                    base + 0.14 * j + 0.118 * k,
                ),
                Basis::rotate((-82. * j - 14. * k).to_radians(), 0., s * 0.21 * j),
                1.,
            );
        }
        put(
            10,
            V(0., -0.58 + 0.04 * j, 0.38 + 0.18 * j - 0.07 * q),
            Basis::rotate(0., 0., 0.),
            1.,
        );
        true
    }
}
fn coat(id: u64) -> u32 {
    if id % 101 == 0 {
        5
    } else {
        (id % 5) as u32
    }
}
#[derive(Default, Clone, Copy)]
struct Spring {
    x: f32,
    v: f32,
}
impl Spring {
    fn step(&mut self, target: f32, dt: f32) {
        for _ in 0..4 {
            self.v += ((target - self.x) * 380. - self.v * 24.) * dt * 0.25;
            self.x += self.v * dt * 0.25;
        }
    }
}
#[derive(Default, Clone, Copy)]
struct Track {
    id: Option<u64>,
    time: f32,
    air: f32,
    squash: f32,
    v: f32,
    level: usize,
    ears: [Spring; 2],
}
#[derive(Default, Clone, Copy)]
struct Motion {
    t: f32,
    turn: f32,
    ear: [f32; 2],
    air: f32,
    squash: f32,
    color: u32,
    baby: bool,
    seed: u64,
    hurt: bool,
}
fn level(d: f32, old: usize) -> usize {
    match old {
        0 if d < 7. => 0,
        1 if (6. ..10.).contains(&d) => 1,
        2 if d >= 9. => 2,
        _ => lod(d),
    }
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn budget() {
        let mut prev = 13371;
        for l in 0..3 {
            let g = sculpt::build(l);
            assert_eq!(g.spans.len(), 11);
            assert!(g.spans.iter().all(|s| !s.is_empty()));
            let full = g.indices.len() / 3;
            let n = full - g.spans[3].len() / 3;
            eprintln!("LEBRE lod={l} base={n} teeth={full}");
            assert!(n < prev);
            prev = n;
        }
    }
    #[test]
    fn palette_and_teeth() {
        let mut f = Frame::default();
        for id in [5, 1, 7, 3, 9, 101] {
            let color = coat(id);
            f.pose(
                V(0., 0., 0.),
                0.,
                [1., 0.],
                0,
                Motion {
                    color,
                    seed: id,
                    ..Default::default()
                },
            );
            assert_eq!(f.items[f.counts[0][0] - 1].origin[3] as u32 & 7, color);
        }
        assert_eq!(f.counts[0][3], 1);
        assert_eq!(f.counts[0][0], 6);
    }
    #[test]
    fn spring_and_support() {
        let mut e = Spring::default();
        for j in 0..150 {
            e.step(if j < 50 { 0.94 } else { 0.07 }, 0.016);
            assert!(e.x.is_finite() && e.x.abs() < 1.2);
        }
        assert!((e.x - 0.07).abs() < 0.001);
        let mut f = Frame::default();
        for baby in [true, false] {
            f.clear();
            f.pose(
                V(0., 0., 0.),
                0.,
                [1., 0.],
                0,
                Motion {
                    baby,
                    ..Default::default()
                },
            );
            for i in 6..10 {
                let foot = f.items[i * CAP];
                assert!((foot.origin[1] - 13. / 32. * foot.basis[2][1]).abs() < 0.0001);
            }
            assert_eq!(f.items[CAP].basis[0][0] > f.items[0].basis[0][0], baby);
        }
    }
    #[test]
    fn distance_bands() {
        assert_eq!(
            [
                lod(8.),
                level(6.8, 0),
                level(9., 0),
                level(9.7, 1),
                level(15., 1),
                level(9.1, 2),
                level(8., 2)
            ],
            [1, 0, 1, 1, 2, 2, 1]
        );
    }
}
