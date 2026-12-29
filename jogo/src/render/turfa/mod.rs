//! Turfa. Parent-local coordinates are right, forward, up.
use super::Vec3;
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 26;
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
    if d < 10.5 {
        0
    } else if d <= 20.5 {
        1
    } else {
        2
    }
}
#[cfg(test)]
mod gallery;
mod reference;
const CAP: usize = 128;
pub(super) struct Frame {
    tracks: Vec<Track>,
    items: Vec<Instance>,
    counts: [[usize; N]; 3],
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            tracks: vec![Track::default(); CAP],
            items: vec![Instance::zeroed(); 3 * N * CAP],
            counts: [[0; N]; 3],
        }
    }
}
impl Frame {
    pub(super) fn clear(&mut self) {
        self.counts = [[0; N]; 3]
    }
    fn put(&mut self, l: usize, i: usize, p: Vec3, b: Basis, light: [f32; 2], color: f32) {
        let n = &mut self.counts[l][i];
        if *n >= CAP {
            return;
        }
        self.items[(l * N + i) * CAP + *n] = Instance {
            basis: [row(b.0, i as f32), row(b.1, light[0]), row(b.2, light[1])],
            origin: row(p, color),
        };
        *n += 1;
    }
    pub(super) fn add(
        &mut self,
        h: &crate::mobs::Mob,
        eye: Vec3,
        t: f32,
        light: [f32; 2],
        demo: bool,
    ) {
        let d = (eye - h.pos).length();
        if d > 64. {
            return;
        }
        let slot = self
            .tracks
            .iter()
            .position(|a| a.id == h.id)
            .unwrap_or_else(|| {
                self.tracks
                    .iter()
                    .enumerate()
                    .min_by(|a, b| a.1.time.total_cmp(&b.1.time))
                    .unwrap()
                    .0
            });
        let tr = &mut self.tracks[slot];
        if tr.id != h.id {
            *tr = Track {
                id: h.id,
                l: lod(d),
                time: t,
                ..Default::default()
            }
        }
        let dt = (t - tr.time).clamp(0., 0.15);
        tr.time = t;
        tr.l = level(tr.l, d);
        let speed = h.vel.x.hypot(h.vel.z);
        tr.phase = (tr.phase + speed * dt * 1.45).fract();
        let left = h.sniff_left;
        let dig = if left > 0. && left < 1.25 { 1. } else { 0. };
        let sniff = if left >= 1.25 && left < 1.85 {
            0.
        } else if left >= 1.85 {
            1.
        } else {
            0.
        };
        let blend = 1. - (-dt * 10.).exp();
        tr.sniff += (sniff - tr.sniff) * blend;
        tr.dig += (dig - tr.dig) * blend;
        let delta = eye - h.pos;
        let turn = (-delta.x).atan2(-delta.z) - h.yaw;
        tr.look += (if d < 5. && speed < 0.1 && left <= 0. {
            turn.sin() * 0.32
        } else {
            0.
        } - tr.look)
            * blend;
        let mut m = Motion {
            t: t + (h.id % 43) as f32,
            phase: tr.phase,
            walk: smooth(speed / 0.65) * (1. - tr.dig - tr.sniff).max(0.),
            baby: h.is_juvenile(),
            dig: tr.dig,
            sniff: tr.sniff,
            look: tr.look,
        };
        if demo && h.pos.y > 208. && h.pos.z > 8. {
            m.walk = 0.;
            m.dig = 0.;
            m.sniff = 0.;
            match h.id {
                902 => {
                    m.walk = 1.;
                    m.phase = t.fract()
                }
                903 => m.sniff = 1.,
                904 => m.dig = 1.,
                _ => {}
            }
        }
        let l = tr.l;
        self.pose(h.pos, h.yaw, light, l, m)
    }
    fn pose(&mut self, p: Vec3, yaw: f32, light: [f32; 2], l: usize, m: Motion) {
        use reference::POSES;
        let (s, c) = yaw.sin_cos();
        let root = Basis(V(c, 0., -s), V(-s, 0., -c), V(0., 1., 0.));
        let t = m.t;
        let a = m.phase * std::f32::consts::TAU;
        let scale = if m.baby { 0.45 } else { 1. };
        let mut joints = [Vec3::ZERO; N];
        let mut axes = [root; N];
        for i in 0..N {
            let mut q = POSES[0][i];
            let leg = i.saturating_sub(8) / 3;
            let phase = a - (leg / 2) as f32 * std::f32::consts::TAU / 3.
                + (leg % 2) as f32 * std::f32::consts::PI;
            let swing = phase.cos().max(0.);
            for k in 0..6 {
                let rest = q[k];
                let step = if i < 8 {
                    POSES[3][i][k]
                } else {
                    let idx = if i % 3 == 1 {
                        10
                    } else if i % 3 == 2 {
                        8
                    } else {
                        9
                    };
                    let offset = if k < 3 { rest - POSES[0][idx][k] } else { 0. };
                    let support = if k < 3 {
                        rest + POSES[3][idx + 3][k] - POSES[0][idx + 3][k]
                    } else {
                        POSES[3][idx + 3][k]
                    };
                    support + (POSES[3][idx][k] + offset - support) * swing
                };
                q[k] += (step - rest) * m.walk
                    + (POSES[1][i][k] - rest) * m.sniff
                    + (POSES[2][i][k] - rest) * m.dig;
            }
            let mut v = V(q[0], q[1], q[2]);
            let mut b = Basis::rotate(q[3].to_radians(), q[4].to_radians(), q[5].to_radians());
            let extra = if m.baby {
                match i {
                    2 | 4..=7 => 1.22,
                    3 => 1.1,
                    _ => 1.,
                }
            } else {
                1.
            };
            if i < 8 {
                let pivot = if i >= 2 { joints[2] } else { Vec3::ZERO };
                let breath = (t * 1.7).sin() * 0.009 + m.walk * 0.018 * (3. * a).sin();
                let nod = Basis::rotate((t * 2.).sin() * 0.025, m.walk * 0.04 * a.sin(), m.look);
                if i >= 2 {
                    if i > 2 {
                        v = pivot
                            + nod.map(
                                (v + V(0., 0., breath) - pivot) * if m.baby { 1.22 } else { 1. },
                            )
                    } else {
                        v.z += breath
                    }
                    b = nod.chain(b);
                } else {
                    v.z += breath
                }
                if i == 1 {
                    b = b.chain(Basis::rotate(0., 0., 0.2 * (t * 3.).sin()))
                }
                if i == 4 || i == 5 {
                    let pulse = if i == 4 { -1. } else { 1. };
                    b = b.chain(Basis::rotate(
                        0.,
                        pulse
                            * (0.036 * (t * 2.).sin() * (1. - m.dig)
                                - 0.14 * m.sniff * (1. - (t * 14.).cos())),
                        0.,
                    ))
                }
                if i >= 6 {
                    b = b.chain(Basis::rotate(
                        0.08 * (t * 3. + i as f32).sin() + m.walk * 0.12 * a.sin(),
                        0.,
                        0.,
                    ))
                }
            } else {
                let segment = (i - 8) % 3;
                if segment > 0 {
                    v.y += m.walk * phase.sin() * 0.14 * segment as f32 * 0.5;
                }
                if leg == 0 && segment > 0 {
                    v.y += m.dig * 0.11 * (t * 10.).sin() * segment as f32;
                    v.z += m.dig * 0.05 * (1. + (t * 10.).cos())
                }
                if segment == 2 {
                    b = Basis::rotate(0., 0., 0.);
                    v.z = 0.125
                        + m.walk * 0.13 * swing
                        + if leg == 0 {
                            m.dig * 0.05 * (1. + (t * 10.).cos())
                        } else {
                            0.
                        }
                }
            }
            joints[i] = v;
            axes[i] = Basis(b.0 * extra, b.1 * extra, b.2 * extra);
        }
        for i in 0..N {
            let mut b = axes[i];
            if i >= 8 && (i - 8) % 3 != 2 {
                b.2 =
                    (joints[i] - joints[i + 1]) * (1. / if (i - 8) % 3 == 0 { 0.36 } else { 0.32 });
                b.1 = b.2.cross(b.0).normalized()
            }
            self.put(
                l,
                i,
                p + root.map(joints[i] * scale),
                root.chain(Basis(b.0 * scale, b.1 * scale, b.2 * scale)),
                light,
                p.y,
            );
        }
    }
}
#[derive(Default, Clone)]
struct Track {
    id: u64,
    l: usize,
    time: f32,
    phase: f32,
    sniff: f32,
    dig: f32,
    look: f32,
}
#[derive(Default)]
struct Motion {
    t: f32,
    phase: f32,
    walk: f32,
    sniff: f32,
    dig: f32,
    baby: bool,
    look: f32,
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
fn level(old: usize, d: f32) -> usize {
    match old {
        0 if d < 11. => 0,
        1 if (10. ..21.).contains(&d) => 1,
        2 if d >= 20. => 2,
        _ => lod(d),
    }
}
fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
