//! Boreal. Parent-local coordinates are right, forward, up.
use super::Vec3;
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
        let d = (eye - m.pos).length();
        let k = m.id as usize % self.tracks.len();
        let tr = &mut self.tracks[k];
        let water =
            crate::block::is_water(w.get_block((m.pos + V(0., 0.7, 0.)).block_pos())) as u8 as f32;
        if tr.id != Some(m.id) || t - tr.time > 1. {
            *tr = Track {
                id: Some(m.id),
                time: t,
                level: lod(d),
                water,
                ..Default::default()
            };
        }
        let dt = (t - tr.time).clamp(0., 0.1);
        tr.time = t;
        tr.level = level(d, tr.level);
        tr.water += (water - tr.water) * dt * 6.;
        let def = m.def();
        let prep = m.state == crate::mobs::MobState::Chase && d < def.attack_range + 1.5;
        let raised = (m.bear_standing() || prep) && !m.is_juvenile();
        tr.up = (tr.up + dt * if raised { 2.8 } else { -2. }).clamp(0., 1.);
        let stand = ease(tr.up) * (1. - tr.water);
        let age = def.attack_cooldown_secs - m.attack_cooldown;
        let strike = if age < 0.32 {
            1. - ease(age / 0.32)
        } else if m.attack_cooldown > 0. {
            ease(1. - m.attack_cooldown / 0.18)
        } else {
            0.
        };
        let l = tr.level;
        let motion = Motion {
            t: t + (m.id % 47) as f32,
            phase: m.walk_phase * 3.6,
            speed: m.vel.x.hypot(m.vel.z),
            baby: m.is_juvenile(),
            hurt: m.hurt_timer > 0.,
            stand,
            water: tr.water,
            hit: strike * stand,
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
        let mut put = |i, pos: Vec3, b: Basis, size: f32| {
            let s = size * scale;
            self.put(
                l,
                i,
                p + root.map(pos) * scale,
                root.chain(Basis(b.0 * s, b.1 * s, b.2 * s)),
                light,
                2 * m.hurt as u8,
            );
        };
        let (r, h, t, w) = (m.stand, m.hit, m.t, m.water);
        let mix = |base: f32, up: f32, attack: f32| base + (up - base) * r + (attack - up) * h;
        let gait = (m.speed / 1.4).min(1.) * (1. - r) * (1. - w);
        let sway = m.phase.sin() * gait;
        let breath = 0.012 * (t * 2.).sin();
        let x = sway * 0.043;
        let z = breath + 0.023 * sway.abs();
        let body = V(x, mix(0., -0.14, -0.1), mix(0.84, 1.22, 1.16) + z);
        let spine = Basis::rotate(
            mix(0., 46., 40.).to_radians() + 0.14 * w,
            0.05 * sway,
            0.05 * sway - 0.07 * h,
        );
        put(0, body, spine, 1.);
        put(
            6,
            body + spine.map(V(0., -0.81, 0.12)),
            Basis::rotate(0.31 + r * 0.21, 0., 0.),
            1.,
        );
        let head = V(
            -x,
            mix(0.82, 0.28, 0.38),
            mix(1.02, 2.02, 1.88) + z + 0.18 * w,
        );
        let pitch = mix(0., 38., 18.).to_radians() + 0.04 * (t * 2.9).sin() - 0.05 * sway;
        let face = Basis::rotate(pitch, 0., -0.07 * sway);
        let big = if m.baby { 1.27 } else { 1. };
        put(1, head, face, big);
        let nose = head + face.map(V(0., 0.22, -0.08)) * big;
        put(2, nose, face, 1.);
        if l < 2 {
            let hinge = nose + face.map(V(0., 0., -3. / 32.));
            let jaw = face.chain(Basis::rotate(-mix(0., 36., 26.).to_radians(), 0., 0.));
            put(3, hinge, jaw, 1.);
            if r > 0.26 {
                put(19, hinge, jaw, 1.);
                put(20, hinge, face, 1.);
            }
        }
        for i in 0..4 {
            let side = if i % 2 == 0 { -1. } else { 1. };
            let front = i < 2;
            if front {
                let flick = ((t * 1.7 + side).sin().max(0.)).powi(24);
                put(
                    4 + i,
                    head + face.map(V(side * 0.23, -0.08, 0.25)) * big,
                    face.chain(Basis::rotate(flick * 0.4, 0., -side * 0.14)),
                    big,
                );
            }
            let swing = if front { -side } else { side };
            let mut joint = if front {
                V(
                    side * mix(0.27, 0.38, 0.35),
                    mix(0.46, 0.22, if i == 1 { 0.34 } else { 0.22 }),
                    mix(0.66, 1.56, if i == 1 { 1.3 } else { 1.44 }),
                )
            } else {
                V(side * (0.29 + r * 0.01), -0.52 + r * 0.14, 0.68 + 0.02 * r)
            };
            joint.z += z;
            let mut foot = V(
                joint.x,
                joint.y - 0.19 * m.phase.cos() * swing * gait,
                [5., 6., 8.][l] / 32. + 0.105 * (sway * swing).max(0.),
            );
            let mut tilt = 0.;
            if front {
                let punch = if i == 1 { h } else { 0.15 * h };
                foot.y += 0.6 * r - 0.14 * punch + w * (0.2 + side * 0.3 * (t * 5.).sin());
                foot.z += 1.36 * r - 0.64 * punch + w * (0.21 + 0.12 * side * (t * 5.).cos());
                tilt = -0.52 * punch - 0.3 * w;
            } else {
                foot.y += 0.17 * r;
                foot.z += 0.16 * w;
            }
            let mut knee = (joint + foot) * 0.5;
            knee.y += if front { -0.065 } else { 0.07 + r * 0.09 };
            if front {
                knee.z -= 0.16 * r;
            }
            for (index, a, b, len) in [(7 + i, joint, knee, 13.), (11 + i, knee, foot, 12.)] {
                let d = b - a;
                let mut axis = Basis::rotate(d.y.atan2(-d.z), 0., 0.);
                axis.2 = axis.2 * (d.length() * 32. / len);
                put(index, a, axis, 1.);
            }
            put(15 + i, foot, Basis::rotate(tilt, 0., 0.), 1.);
        }
        true
    }
}
fn ease(x: f32) -> f32 {
    let v = x.clamp(0., 1.);
    v * v * (3. - 2. * v)
}
#[derive(Default, Clone, Copy)]
struct Track {
    id: Option<u64>,
    time: f32,
    level: usize,
    up: f32,
    water: f32,
}
#[derive(Default, Clone, Copy)]
struct Motion {
    t: f32,
    phase: f32,
    speed: f32,
    baby: bool,
    hurt: bool,
    stand: f32,
    water: f32,
    hit: f32,
}
fn level(d: f32, old: usize) -> usize {
    match old {
        0 if d < 13. => 0,
        1 if (11. ..33.).contains(&d) => 1,
        2 if d >= 31. => 2,
        _ => lod(d),
    }
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[cfg(test)]
mod tests {
    use super::*;
    fn sample(m: Motion, l: usize) -> Frame {
        let mut f = Frame::default();
        assert!(f.pose(V(0., 0., 0.), 0., [1., 0.], l, m));
        f
    }
    #[test]
    fn budget() {
        let mut prev = 25743;
        for l in 0..3 {
            let g = sculpt::build(l);
            let count = |stand| {
                let f = sample(
                    Motion {
                        stand,
                        ..Default::default()
                    },
                    l,
                );
                g.spans
                    .iter()
                    .zip(f.counts[l])
                    .map(|(s, n)| s.len() * n / 3)
                    .sum::<usize>()
            };
            let base = count(0.);
            eprintln!("BOREAL lod={l} base={base} roar={}", count(1.));
            assert!(base > 0 && base < prev);
            prev = base;
        }
    }
    #[test]
    fn support_and_mouth() {
        for l in 0..3 {
            for j in 0..=40 {
                let r = j as f32 / 40.;
                let f = sample(
                    Motion {
                        stand: r,
                        ..Default::default()
                    },
                    l,
                );
                let item = |i: usize| f.items[(l * N + i) * CAP];
                assert!(item(0).basis[1][1] >= 0.);
                assert_eq!(f.counts[l][19], usize::from(r > 0.26 && l < 2));
                assert_eq!(f.counts[l][3], usize::from(l < 2));
                for i in 17..19 {
                    assert_eq!(item(i).origin[1], [5., 6., 8.][l] / 32.);
                }
                if j == 40 {
                    assert!(item(1).origin[1] > 2.);
                    assert!(item(0).basis[1][1] > 0.7);
                }
            }
        }
    }
    #[test]
    fn diagonal_step() {
        let f = sample(
            Motion {
                speed: 2.,
                phase: std::f32::consts::FRAC_PI_2,
                ..Default::default()
            },
            0,
        );
        let foot = |i: usize| f.items[i * CAP].origin[1];
        assert_eq!(foot(15), foot(18));
        assert!(foot(15) > foot(16));
        assert_eq!(foot(16), foot(17));
    }
    #[test]
    fn thresholds() {
        assert_eq!(
            [
                level(12.5, 0),
                level(13.1, 0),
                level(32.5, 1),
                level(33.2, 1),
                level(30., 2),
                level(10., 1)
            ],
            [0, 1, 1, 2, 1, 0]
        );
    }
}
