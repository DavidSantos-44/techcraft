//! Irisara. Parent-local coordinates are right, forward, up.
use super::Vec3;
use bytemuck::{Pod, Zeroable};
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const N: usize = 13;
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
    if d < 8. {
        0
    } else if d <= 14. {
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
        _w: &crate::world::World,
        eye: Vec3,
        t: f32,
        light: [f32; 2],
    ) -> bool {
        let d = (eye - m.pos).length();
        let k = m.id as usize % self.tracks.len();
        let tr = &mut self.tracks[k];
        tr.level = if tr.id == Some(m.id) {
            level(d, tr.level)
        } else {
            lod(d)
        };
        tr.id = Some(m.id);
        let l = tr.level;
        let b = m.ave;
        let motion = Motion {
            t: t + (m.id % 31) as f32,
            phase: m.walk_phase,
            walk: m.vel.x.hypot(m.vel.z).min(1.),
            flight: b.flight,
            dance: b.dance,
            bank: b.bank,
            look: b.look,
            seat: b.shoulder,
            color: (m.id % 5) as u8,
            hurt: m.hurt_timer > 0.,
        };
        self.pose(m.pos, m.yaw, light, l, motion)
    }
    fn pose(&mut self, p: Vec3, yaw: f32, light: [f32; 2], l: usize, m: Motion) -> bool {
        if self.counts[l][0] >= CAP {
            return false;
        }
        let (sn, cs) = yaw.sin_cos();
        let root = Basis(V(cs, 0., -sn), V(-sn, 0., -cs), V(0., 1., 0.)).chain(Basis::rotate(
            0.,
            m.bank * m.flight,
            0.,
        ));
        let scale = if m.seat { 0.43 } else { 1. };
        let ground = if l < 2 { 0.4125 } else { 0.35 };
        let p = p - V(0., ground * (1. - m.flight) * scale, 0.);
        let mut put = |i, pos: Vec3, b: Basis| {
            self.put(
                l,
                i,
                p + root.map(pos) * scale,
                root.chain(Basis(b.0 * scale, b.1 * scale, b.2 * scale)),
                light,
                m.color + 8 * m.hurt as u8,
            )
        };
        let (t, f, d) = (m.t, m.flight, m.dance);
        let beat = (t * 8.).sin() * d;
        let step = m.phase.sin() * m.walk * (1. - f);
        let sway = beat * 0.085 + step * 0.035;
        let breath = 0.016 * (t * 3.).sin() + 0.025 * beat.abs();
        let body = V(sway, 0., 1.02 - 0.04 * f + breath);
        let rot = Basis::rotate(0.105 - 1.01 * f, -sway, beat * 0.19);
        put(0, body, rot);
        let head = V(
            sway,
            0.06 + 0.34 * f + step.abs() * 0.06,
            1.5 - 0.26 * f + breath,
        );
        let scan = ((t * 1.8).sin() * 4.).tanh() * 0.23;
        let look = if m.seat {
            m.look
        } else {
            scan * (1. - f) * (1. - d) - beat * 0.32
        };
        let face = Basis::rotate(-0.59 * f, if m.seat { -0.24 } else { beat * 0.32 }, look);
        for i in 1..4 {
            put(i, head, face);
        }
        put(
            11,
            head,
            face.chain(Basis::rotate(0.065 * (t * 3. - 0.5).sin(), 0., 0.)),
        );
        if (t * 1.45 + 1.).cos() < 0.993 {
            put(12, head, face);
        }
        for i in 0..2 {
            let s = i as f32 * 2. - 1.;
            let joint = V(
                s * (0.28 - 0.04 * f - 0.06 * d) + sway,
                -0.07 + 0.19 * f + 0.04 * d,
                1.26 - 0.12 * f + breath,
            );
            let wing = |lag: f32| {
                Basis::rotate(
                    0.14 - 0.31 * f,
                    -s * (0.175
                        + f * (1.26 + 0.81 * (t * 15. - lag).sin())
                        + d * 0.52
                        + beat * 0.16),
                    0.,
                )
            };
            let b = wing(0.);
            put(4 + i, joint, b);
            let tip = wing(0.54);
            let wrist = V(0., -0.12, -0.44);
            put(6 + i, joint + b.map(wrist) - tip.map(wrist), tip);
            put(
                9 + i,
                V(
                    s * 0.12,
                    0.07 - 0.17 * f + s * m.phase.cos() * m.walk * 0.07 * (1. - f),
                    0.60 + 0.20 * f + (step * s).max(0.) * 0.08,
                ),
                Basis::rotate(-1.12 * f, 0., 0.),
            );
        }
        let mut tail = Basis::rotate(
            if m.seat { -0.38 } else { -1.39 + 0.58 * f } + 0.04 * (t * 2.).sin(),
            0.09 * (t * 1.6).sin(),
            -m.bank * f - beat * 0.32,
        );
        tail.0 = tail.0 * (1. + 0.4 * f);
        put(
            8,
            V(-sway, -0.17 - 0.17 * f, 0.61 + 0.13 * f + breath),
            tail,
        );
        true
    }
}
#[derive(Default, Copy, Clone)]
struct Track {
    id: Option<u64>,
    level: usize,
}
#[derive(Default, Copy, Clone)]
struct Motion {
    t: f32,
    phase: f32,
    walk: f32,
    flight: f32,
    dance: f32,
    bank: f32,
    look: f32,
    seat: bool,
    color: u8,
    hurt: bool,
}
impl super::App {
    pub(super) fn tick_arara(&mut self, dt: f32) {
        let mut seat = self.player.on_ground.then(|| {
            let (s, c) = self.player.yaw.sin_cos();
            (
                self.player.pos + V(c * 0.39, 1.39, -s * 0.39),
                self.player.yaw,
            )
        });
        let owner = self
            .mobs
            .iter()
            .find(|m| m.kind == super::MobKind::Arara && m.ave.shoulder)
            .map(|m| m.id);
        for m in &mut self.mobs {
            if m.kind != super::MobKind::Arara || !self.world.is_resident(m.pos.block_pos()) {
                continue;
            }
            #[cfg(feature = "experimental-jukebox-audio")]
            let music = self.jukebox_audio_active.iter().any(|(key, _)| {
                key.dimension == self.world.dimension
                    && (V(key.at.x as f32, key.at.y as f32, key.at.z as f32) - m.pos).length() < 8.
            });
            #[cfg(not(feature = "experimental-jukebox-audio"))]
            let music = false;
            if crate::mobs::arara::step(
                m,
                &self.world,
                seat.filter(|_| owner.is_none() || owner == Some(m.id)),
                music,
                dt,
            ) {
                self.particles.spawn_note(
                    (m.pos + V(0., 1., 0.)).block_pos(),
                    ((m.age * 7.) % 24.) as u8,
                );
            }
            if m.ave.shoulder {
                seat = None;
            }
        }
    }
}
fn level(d: f32, old: usize) -> usize {
    match old {
        0 if d < 9. => 0,
        1 if (7. ..15.).contains(&d) => 1,
        2 if d >= 13. => 2,
        _ => lod(d),
    }
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn budgets() {
        let mut prev = 11619;
        for l in 0..3 {
            let g = sculpt::build(l);
            let n = g.indices.len() / 3;
            eprintln!("IRISARA lod={l} triangles={n}");
            assert!(n < prev && g.spans.iter().all(|s| !s.is_empty()));
            prev = n;
        }
    }
    #[test]
    fn ranges() {
        assert_eq!(
            [lod(7.), lod(8.), lod(15.), level(8.5, 0), level(13.5, 2)],
            [0, 1, 2, 0, 2]
        );
    }
    #[test]
    fn poses() {
        let mut f = Frame::default();
        for j in 0..50 {
            let x = j as f32 / 50.;
            f.pose(
                V(0., 0., 0.),
                0.,
                [1., 0.],
                0,
                Motion {
                    t: x * 6.,
                    flight: x,
                    dance: 1. - x,
                    color: j % 5,
                    ..Default::default()
                },
            );
        }
        assert_eq!(f.counts[0][0], 50);
        for item in &f.items {
            assert!(item.basis.iter().flatten().all(|v| v.is_finite()));
        }
    }
}
