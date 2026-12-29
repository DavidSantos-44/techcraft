//! Cinta. Parent-local coordinates are right, forward, up.
use super::Vec3;
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 24;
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
        sound: Option<Vec3>,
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
        tr.phase = (tr.phase + speed * dt * 3.5).fract();
        let goal = if h.armadillo_rolled() { 1. } else { 0. };
        tr.curl = if goal > tr.curl {
            (tr.curl + dt / 0.26).min(1.)
        } else {
            (tr.curl - dt / 0.95).max(0.)
        };
        let turn = |p: Vec3| {
            let delta = p - h.pos;
            ((-delta.x).atan2(-delta.z) - h.yaw).sin()
        };
        let blend = 1. - (-dt * 9.).exp();
        tr.look += (if d < 4. { turn(eye) * 0.32 } else { 0. } - tr.look) * blend;
        tr.listen += (sound.map(turn).unwrap_or(0.) - tr.listen) * blend;
        let t = t + (h.id % 37) as f32;
        let walk = smooth(speed / 0.65);
        let mut m = Motion {
            t,
            walk,
            phase: tr.phase,
            curl: smooth(tr.curl),
            baby: h.is_juvenile(),
            sniff: (1. - walk) * smooth(((t * 0.74).sin() - 0.68) * 4.),
            look: tr.look,
            listen: tr.listen,
        };
        if demo && (901..=905).contains(&h.id) {
            m.walk = 0.;
            m.sniff = 0.;
            m.curl = 0.;
            m.look = 0.;
            match h.id {
                902 => {
                    m.walk = 1.;
                    m.phase = (t * 1.7).fract()
                }
                903 => {
                    m.sniff = 1.;
                    m.listen = t.sin()
                }
                904 => m.curl = 0.45,
                905 => m.curl = 1.,
                _ => {}
            }
        }
        let l = tr.l;
        self.pose(h.pos, h.yaw, light, l, m);
    }
    fn pose(&mut self, p: Vec3, yaw: f32, light: [f32; 2], l: usize, m: Motion) {
        use reference::POSES;
        let (s, c) = yaw.sin_cos();
        let root = Basis(V(c, 0., -s), V(-s, 0., -c), V(0., 1., 0.));
        let a = m.phase * std::f32::consts::TAU;
        let t = m.curl;
        let free = 1. - smooth(t / 0.45);
        let scale = if m.baby { 0.55 } else { 1. };
        let head_scale = if m.baby { 1.25 } else { 1. };
        let mut head = Vec3::ZERO;
        let nod = Basis::rotate(
            free * (0.045 * m.sniff * (m.t * 13.).sin() + m.walk * 0.03 * a.sin()),
            0.,
            free * m.look,
        );
        for i in 0..N {
            let mut q = POSES[0][i];
            let leg = (13..21).contains(&i);
            let diagonal = if matches!(i, 13 | 14 | 19 | 20) {
                1.
            } else {
                -1.
            };
            for k in 0..6 {
                let rest = q[k];
                let target = if leg {
                    let other = if i % 4 == 1 || i % 4 == 2 {
                        i + 2
                    } else {
                        i - 2
                    };
                    let own = POSES[2][i][k] - rest;
                    let opposite = POSES[2][other][k] - POSES[0][other][k];
                    rest + own * (0.5 + 0.5 * a.cos()) + opposite * (0.5 - 0.5 * a.cos())
                } else {
                    POSES[2][i][k]
                };
                let moving = rest + (target - rest) * m.walk + (POSES[1][i][k] - rest) * m.sniff;
                let half = POSES[3][i][k];
                q[k] = if t <= 0.45 {
                    moving + (half - moving) * t / 0.45
                } else {
                    half + (POSES[4][i][k] - half) * (t - 0.45) / 0.55
                };
            }
            let mut v = V(q[0], q[1], q[2]);
            if (1..=9).contains(&i) {
                let (y, z, angle) = arc(POSES[0][i][1], t);
                v = V(0., y, z - 0.015 * m.sniff * free);
                q[3] = angle.to_degrees();
            }
            if !leg {
                v.z += free * (0.009 * m.walk * (2. * a).sin() + 0.002 * (m.t * 2.).sin());
                v.x += free * 0.012 * m.walk * a.sin()
            }
            let mut b = Basis::rotate(q[3].to_radians(), q[4].to_radians(), q[5].to_radians());
            let mut size = scale;
            if i == 10 {
                head = v;
                b = nod.chain(b);
                size *= head_scale;
            }
            if i == 11 || i == 12 {
                v = head + nod.map((v - head) * head_scale);
                size *= head_scale;
                b = nod.chain(b).chain(Basis::rotate(
                    0.08 * free * (m.t * 3. + i as f32).sin(),
                    0.,
                    free * (0.6 * m.listen + 0.15 * (m.t * 2. + i as f32).sin()),
                ));
            }
            if m.baby && (10..=12).contains(&i) {
                let tuck = smooth((t - 0.45) / 0.55);
                if i > 10 {
                    v.y -= 0.045 * tuck;
                    v.z += 0.055 * tuck;
                }
                v.y -= 0.036 * tuck;
                v.z += 0.068 * (1. - free) * (1. - tuck) - 0.018 * tuck;
            }
            if leg && i % 2 == 0 {
                let lift = (diagonal * a.sin()).max(0.) * m.walk * free;
                v.z = (0.09375 + 0.001 + 0.061 * lift) * free + v.z * (1. - free);
                b = Basis::rotate(q[3].to_radians() * (1. - free), 0., 0.);
            }
            if i >= 21 {
                let wag = free * (m.t * 3. - i as f32 * 0.5).sin();
                v.x += 0.012 * (i - 20) as f32 * wag;
                b = b.chain(Basis::rotate(0., 0., 0.1 * wag));
            }
            self.put(
                l,
                i,
                p + root.map(v * scale),
                root.chain(Basis(b.0 * size, b.1 * size, b.2 * size)),
                light,
                p.y,
            );
        }
    }
}
// Half-angle form avoids cancellation as curvature approaches zero.
fn arc(s: f32, t: f32) -> (f32, f32, f32) {
    if t == 0. {
        return (s, 0.42, 0.);
    }
    let r = 0.08 / t;
    let angle = s / r;
    (
        r * angle.sin(),
        // All nine pivots in the authored half pose include 0.06 of lift.
        0.42 - 0.127 * t * t - 2. * r * (angle * 0.5).sin().powi(2)
            + 0.06 * smooth(if t <= 0.45 { t / 0.45 } else { (1. - t) / 0.55 }),
        -angle,
    )
}
#[derive(Clone, Default)]
struct Track {
    id: u64,
    time: f32,
    l: usize,
    phase: f32,
    curl: f32,
    look: f32,
    listen: f32,
}
#[derive(Default)]
struct Motion {
    t: f32,
    phase: f32,
    walk: f32,
    sniff: f32,
    curl: f32,
    baby: bool,
    look: f32,
    listen: f32,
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
