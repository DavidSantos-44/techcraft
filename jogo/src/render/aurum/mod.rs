//! Aurum. Parent-local coordinates are right, forward, up.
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
const CAP: usize = 256;
use crate::mobs::{Mob, MobKind};
#[derive(Clone, Copy, Default)]
struct Look {
    brute: bool,
    undead: bool,
    baby: bool,
    bow: bool,
    armor: bool,
    gold: bool,
    walk: f32,
    phase: f32,
    attack: f32,
    effect: usize,
}
impl Look {
    fn read(m: &Mob) -> Self {
        let brute = m.kind == MobKind::PiglinBrute;
        let undead = m.kind == MobKind::PigZombie;
        let elapsed = m.def().attack_cooldown_secs - m.attack_cooldown;
        // No inventory on this entity. Stable cosmetic choices only.
        let seed = m.id.rotate_left(17).wrapping_mul(0x9e3779b97f4a7c15) >> 32;
        Self {
            brute,
            undead,
            baby: m.is_juvenile(),
            effect: if m.hurt_timer > 0. {
                1
            } else if m.cerco.brilho > 0. {
                2
            } else if m.brilho_left() > 0. {
                3
            } else {
                0
            },
            bow: !brute && !undead && seed % 3 == 0,
            armor: (seed / 3) % 5 == 0,
            gold: m.escambando(),
            walk: (m.vel.x.hypot(m.vel.z) * 0.65).min(1.),
            phase: m.walk_phase * if m.is_juvenile() { 2. } else { 1. },
            attack: if m.attack_cooldown > 0. {
                (1. - elapsed / if brute { 0.86 } else { 0.6 }).clamp(0., 1.)
            } else {
                0.
            },
        }
    }
    fn show(self, i: usize) -> bool {
        if i < 10 {
            return true;
        }
        if self.baby {
            return false;
        }
        match i {
            10 => !self.brute && !self.bow && !self.gold,
            11 => self.bow && !self.gold,
            12 => self.brute && !self.gold,
            13 => self.gold,
            14..=17 => self.armor,
            _ => self.brute,
        }
    }
}
// Rest pivots and nonuniform scales from the supplied poses, in part order.
const BASE: [[f32; 6]; 10] = [
    [0.0, 0.02, 1.5, 1.0, 1.0, 1.0],
    [0.0, 0.0, 0.78, 1.0, 1.0, 1.0],
    [-0.39, 0.0, 1.42, 1.0, 1.0, 1.0],
    [-0.45, 0.05, 1.06, 1.0, 1.0, 1.0],
    [0.39, 0.0, 1.42, 1.0, 1.0, 1.0],
    [0.45, 0.05, 1.06, 1.0, 1.0, 1.0],
    [-0.14, 0.0, 0.78, 0.85, 0.85, 1.0],
    [-0.15, 0.0, 0.4, 0.85, 0.85, 1.0],
    [0.14, 0.0, 0.78, 0.85, 0.85, 1.0],
    [0.15, 0.0, 0.4, 0.85, 0.85, 1.0],
];
const BRUTO: [[f32; 6]; 10] = [
    [0.0, 0.02, 1.596, 1.08, 1.05, 1.05],
    [0.0, 0.0, 0.84, 1.22, 1.15, 1.06],
    [-0.4758, 0.0, 1.48, 1.45, 1.45, 1.05],
    [-0.549, 0.05, 1.12, 1.45, 1.45, 1.05],
    [0.4758, 0.0, 1.48, 1.45, 1.45, 1.05],
    [0.549, 0.05, 1.12, 1.45, 1.45, 1.05],
    [-0.14, 0.0, 0.84, 1.2325, 1.2325, 1.0],
    [-0.15, 0.0, 0.46, 1.2325, 1.2325, 1.0],
    [0.14, 0.0, 0.84, 1.2325, 1.2325, 1.0],
    [0.15, 0.0, 0.46, 1.2325, 1.2325, 1.0],
];
const BEBE: [[f32; 6]; 10] = [
    [0.0, 0.0104, 0.8, 0.8, 0.8, 0.8],
    [0.0, 0.0, 0.4056, 0.52, 0.52, 0.52],
    [-0.2028, 0.0, 0.7384, 0.52, 0.52, 0.52],
    [-0.234, 0.026, 0.5512, 0.52, 0.52, 0.52],
    [0.2028, 0.0, 0.7384, 0.52, 0.52, 0.52],
    [0.234, 0.026, 0.5512, 0.52, 0.52, 0.52],
    [-0.0728, 0.0, 0.4056, 0.442, 0.442, 0.52],
    [-0.078, 0.0, 0.208, 0.442, 0.442, 0.52],
    [0.0728, 0.0, 0.4056, 0.442, 0.442, 0.52],
    [0.078, 0.0, 0.208, 0.442, 0.442, 0.52],
];
fn pose(s: Look, t: f32) -> [Joint; N] {
    let rest = if s.baby {
        BEBE
    } else if s.brute {
        BRUTO
    } else {
        BASE
    };
    let wave = s.phase.sin() * s.walk;
    let sway = if s.undead {
        (t * 3.).sin() * 7.
    } else {
        wave * 2.
    };
    let strike = if s.gold || s.baby || s.bow {
        0.
    } else {
        (s.attack * std::f32::consts::PI).sin().powi(2)
    };
    let breath = 0.007 * (t * 2.7).sin() - 0.018 * wave.abs();
    let turn = 3. * wave - strike * 8.;
    let chest = Basis::rotate(0., sway.to_radians(), turn.to_radians());
    let mut parts = [Joint {
        offset: V(0., 0., 0.),
        axes: chest,
    }; N];
    for i in 0..10 {
        let [x, y, z, sx, sy, sz] = rest[i];
        let side = if i % 4 < 2 { 1. } else { -1. };
        let hand = if i < 4 { -1. } else { 1. };
        let mut p = V(x, y, z);
        if i >= 6 && s.brute {
            p.x *= 1.18;
        }
        let mut yaw: f32;
        let mut roll = 0.;
        let pitch = match i {
            0 => {
                yaw = (t * 0.95).sin() * 8. - strike * 12.;
                if s.gold {
                    -34.
                } else {
                    3. + wave * 3. - strike * 11.
                }
            }
            1 => {
                yaw = turn;
                roll = sway;
                -(2. + 5. * wave.abs() + 8. * strike + if s.gold { 7. } else { 0. })
            }
            2..=5 => {
                let lower = i % 2 == 1;
                yaw = hand * if lower { 5. } else { 7. };
                let mut a = if lower {
                    10. - hand * wave * 22.
                } else {
                    6. - hand * wave * 22.
                };
                if s.gold || s.bow && !s.baby {
                    let recoil = (s.attack * std::f32::consts::PI * 2.).sin();
                    yaw = hand * if lower { 15. } else { 27. };
                    a = if s.gold {
                        if lower {
                            86.
                        } else {
                            58.
                        }
                    } else if lower {
                        91. + 12. * recoil
                    } else {
                        74. + 8. * recoil - 35. * s.attack * (1. - s.attack)
                    };
                } else {
                    let target = if hand > 0. {
                        if lower {
                            130.
                        } else {
                            165.
                        }
                    } else if lower {
                        -30.
                    } else {
                        -24.
                    };
                    a += (target - a) * strike;
                }
                a
            }
            _ => {
                yaw = -side * if i % 2 == 0 { 2. } else { 1. };
                let a = 27. * side * wave;
                if i % 2 == 0 {
                    a
                } else {
                    a - 18. * (side * s.phase.cos()).max(0.) * s.walk
                }
            }
        };
        if i <= 5 {
            let hip = V(0., 0., rest[1][2]);
            p = hip + chest.map(p - hip) + V(0., if i == 0 && s.gold { 0.05 } else { 0. }, breath);
        }
        if i >= 3 && i % 2 == 1 {
            let parent = parts[i - 1];
            p = parent.offset
                + parent.axes.map(if i < 6 {
                    V(hand * 0.04, 0., -0.36)
                } else {
                    V(0., 0., -0.38)
                });
        }
        let b = Basis::rotate(pitch.to_radians(), roll.to_radians(), yaw.to_radians());
        let height = if i == 7 || i == 9 {
            sz * if s.brute { 1.13 } else { 0.985 }
        } else {
            sz
        };
        parts[i] = Joint {
            offset: p,
            axes: Basis(b.0 * sx, b.1 * sy, b.2 * height),
        };
    }
    for (i, parent) in [5, 5, 5, 5, 0, 1, 6, 8, 1, 3, 5].into_iter().enumerate() {
        parts[i + 10] = parts[parent];
    }
    parts
}
pub(super) struct Frame {
    items: Vec<Instance>,
    counts: [[usize; N]; 3],
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            items: vec![Instance::zeroed(); 3 * N * CAP],
            counts: [[0; N]; 3],
        }
    }
}
impl Frame {
    pub(super) fn clear(&mut self) {
        self.counts = [[0; N]; 3];
    }
    pub(super) fn add(&mut self, m: &Mob, eye: Vec3, t: f32, light: [f32; 2]) -> bool {
        let light = if m.brilho_left() > 0. {
            light.map(|v| v.max(0.95))
        } else {
            light
        };
        self.pack(m.pos, m.yaw, eye, t, light, Look::read(m))
    }
    fn pack(&mut self, pos: Vec3, yaw: f32, eye: Vec3, t: f32, light: [f32; 2], s: Look) -> bool {
        let l = lod((eye - pos).length());
        if self.counts[l][0] >= CAP {
            return false;
        }
        let root = facing(yaw);
        for (i, p) in pose(s, t).into_iter().enumerate() {
            if !s.show(i) {
                continue;
            }
            let b = root.chain(p.axes);
            let n = &mut self.counts[l][i];
            let tag = i
                + 128 * s.effect
                + if s.brute {
                    32
                } else if s.undead {
                    64
                } else {
                    0
                };
            self.items[(l * N + i) * CAP + *n] = Instance {
                basis: [row(b.0, tag as f32), row(b.1, light[0]), row(b.2, light[1])],
                origin: row(pos + root.map(p.offset), t + s.phase * 0.12),
            };
            *n += 1;
        }
        true
    }
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn states() {
        let mut m = Mob::new(MobKind::Piglin, V(0., 0., 0.), 37);
        m.hurt_timer = 0.1;
        assert_eq!(Look::read(&m).effect, 1);
        m.hurt_timer = 0.;
        m.infernal.brilho_left = 2.;
        assert_eq!(Look::read(&m).effect, 3);
        m.infernal.troca_left = 1.;
        let s = Look::read(&m);
        assert!(s.show(13) && !s.show(10) && !s.show(11));
    }
    #[test]
    fn outfits() {
        for i in 0..32 {
            let s = Look {
                brute: i & 1 != 0,
                bow: i & 2 != 0 && i & 1 == 0,
                gold: i & 4 != 0,
                baby: i & 8 != 0,
                armor: i & 16 != 0,
                ..Default::default()
            };
            assert_eq!(
                (10..14).filter(|&k| s.show(k)).count(),
                usize::from(!s.baby)
            );
            assert_eq!(s.show(14), s.armor && !s.baby);
            assert_eq!(s.show(18), s.brute && !s.baby);
        }
    }
    #[test]
    fn anchors() {
        for j in 0..100 {
            let t = j as f32 / 100.;
            let s = Look {
                walk: 1.,
                phase: 7. * t,
                attack: t,
                brute: j % 2 == 0,
                ..Default::default()
            };
            let p = pose(s, t);
            assert_eq!(p[12].offset, p[5].offset);
            assert_eq!(p[0].offset, p[14].offset);
            assert!((p[5].offset - p[4].offset).length() < 0.41);
        }
        let child = pose(
            Look {
                baby: true,
                ..Default::default()
            },
            0.,
        );
        assert!((child[0].axes.0.length() - 0.8).abs() < 0.001);
        assert!((child[1].axes.0.length() - 0.52).abs() < 0.001);
    }
    #[test]
    fn levels() {
        assert_eq!([23., 24., 48., 49.].map(lod), [0, 1, 1, 2]);
        let counts = [0, 1, 2].map(|l| {
            let mesh = sculpt::build(l);
            assert!(mesh.spans.iter().all(|s| !s.is_empty()));
            let parts: Vec<_> = mesh.spans.iter().map(|r| r.len() / 3).collect();
            if l == 0 {
                assert_eq!(parts[..11].iter().sum::<usize>(), 10936);
                assert_eq!(mesh.indices.len() / 3, 19410);
            }
            println!(
                "Aurum {l} sword {} total {} {parts:?}",
                parts[..11].iter().sum::<usize>(),
                mesh.indices.len() / 3
            );
            mesh.indices.len() / 3
        });
        assert!(counts[0] > counts[1] && counts[1] > counts[2]);
    }
}
