//! Vesper. Parent-local coordinates are right, forward, up.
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
        m: &super::Mob,
        w: &crate::world::World,
        eye: Vec3,
        t: f32,
        light: [f32; 2],
    ) -> bool {
        let idx = m.id as usize % self.tracks.len();
        let d = (eye - m.pos).length();
        let tr = &mut self.tracks[idx];
        let sleep = m.bat_roosting as u8 as f32;
        if tr.id != Some(m.id) || t - tr.time > 0.6 {
            *tr = Track {
                id: Some(m.id),
                pos: m.pos,
                yaw: m.yaw,
                time: t,
                level: lod(d),
                hang: sleep,
                ..Default::default()
            };
        }
        tr.level = level(d, tr.level);
        let dt = (t - tr.time).clamp(0., 0.06);
        tr.time = t;
        tr.hang = (tr.hang + (2. * sleep - 1.) * dt * 2.5).clamp(0., 1.);
        let h = tr.hang * tr.hang * (3. - 2. * tr.hang);
        let delta = m.yaw - tr.yaw;
        let turn = delta.sin().atan2(delta.cos());
        tr.yaw += turn * (1. - (-12. * dt).exp());
        tr.pos = tr.pos + (m.pos - tr.pos) * (1. - (-20. * dt).exp());
        let clock = t + (m.id % 41) as f32;
        let flap = (clock * 31.).sin();
        for _ in 0..4 {
            tr.v += ((0.45 + 0.15 * flap + 0.22 * turn - tr.ear) * 330. - tr.v * 16.) * dt * 0.25;
            tr.ear += tr.v * dt * 0.25;
        }
        // The native collision body is shorter than the ears. Leave room for
        // the roll under the ceiling without moving the simulation body.
        let overhead = (m.pos + V(0., 0.92, 0.)).block_pos();
        let mut shift = 0.;
        for dy in 0..=1 {
            let cell = crate::math::IVec3::new(overhead.x, overhead.y + dy, overhead.z);
            if w.is_solid(cell) {
                shift = (tr.pos.y + 1.82 - cell.y as f32).max(0.);
                break;
            }
        }
        tr.clearance += (shift - tr.clearance) * (1. - (-16. * dt).exp());
        let state = *tr;
        let pose = Motion {
            t: clock,
            hang: h,
            closed: m.bat_roosting && h > 0.92,
            bank: turn.clamp(-0.56, 0.56),
            ear: state.ear,
        };
        self.pose(
            state.pos - V(0., state.clearance * (1. - h), 0.),
            state.yaw,
            light,
            state.level,
            pose,
        )
    }
    fn pose(&mut self, p: Vec3, yaw: f32, light: [f32; 2], l: usize, m: Motion) -> bool {
        if self.counts[l][0] >= CAP {
            return false;
        }
        let (sn, cs) = yaw.sin_cos();
        let (t, h) = (m.t, m.hang);
        let fly = 1. - h;
        let phase = 31. * t;
        let breath = 1. + 0.026 * (t * 2.).sin() * h;
        let root = Basis(V(cs, 0., -sn), V(-sn, 0., -cs), V(0., 1., 0.)).chain(Basis::rotate(
            0.,
            std::f32::consts::PI * h + m.bank * fly,
            0.,
        ));
        let center = p + V(
            0.,
            0.9 - 0.28 - 0.25 + fly * (0.25 + 0.044 * phase.cos())
                - 0.17 * (std::f32::consts::PI * h).sin(),
            0.,
        );
        let mut put = |i, loc, b: Basis, extra| {
            self.put(l, i, center + root.map(loc), root.chain(b), light, extra)
        };
        let mut torso = Basis::rotate(0.35 * fly, 0., 0.);
        torso.0 = torso.0 * breath;
        torso.1 = torso.1 * breath;
        put(0, V(0., 0., 0.), torso, 0.);
        let head = V(0., 0.14 - 0.01 * h, 0.34 + 0.08 * h);
        put(
            1,
            head,
            Basis::rotate(0.14 * fly, 0., -m.bank * fly * 0.36),
            m.closed as u8 as f32,
        );
        for i in 0..2 {
            let side = i as f32 * 2. - 1.;
            let ear = Basis::rotate(m.ear * fly, side * (0.14 + 0.39 * h), side * 0.42 * h);
            put(
                2 + i,
                head + V(side * (0.15 + 0.05 * h), -0.10 + 0.05 * h, 0.16 - 0.065 * h),
                ear,
                0.,
            );
            let angle = 0.68 * phase.sin() - 0.13;
            let mut wing = Basis::rotate(-0.24 * fly, -side * angle * fly, side * 0.10 * fly);
            wing.0 = wing.0 * (side * breath);
            let lag = 0.68 * ((phase - 0.92).sin() - phase.sin()) * fly;
            // One exactly representable integer carries two ten-bit channels.
            let signal = (h * 1023.).round() * 1024. + ((lag + 1.) * 511.).round();
            put(
                4 + i,
                V(side * (0.17 + 0.025 * h), -0.01 + 0.02 * h, 0.16 - 0.34 * h),
                wing,
                signal,
            );
            put(
                6 + i,
                V(side * 0.1, -0.04 + 0.06 * h, -0.26 - 0.02 * h),
                Basis::rotate(
                    (0.42 + 0.21 * (t * 13. + side).sin()) * fly,
                    0.,
                    -side * 0.1,
                ),
                0.,
            );
        }
        true
    }
}
#[derive(Clone, Copy, Default)]
struct Motion {
    t: f32,
    hang: f32,
    closed: bool,
    bank: f32,
    ear: f32,
}
#[derive(Clone, Copy, Default)]
struct Track {
    clearance: f32,
    id: Option<u64>,
    time: f32,
    level: usize,
    hang: f32,
    ear: f32,
    v: f32,
    yaw: f32,
    pos: Vec3,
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
    fn geometry() {
        let mut last = 12007;
        for l in 0..3 {
            let g = sculpt::build(l);
            assert_eq!(g.spans.len(), 8);
            assert!(g.spans.iter().all(|s| !s.is_empty()));
            let n = g.indices.len() / 3;
            eprintln!("VESPER lod={l} triangles={n}");
            assert!(n < last);
            last = n;
        }
    }
    #[test]
    fn roost_and_release() {
        let mut w = crate::world::World::new(crate::bat_native::SEED);
        w.insert_chunk(crate::chunk::Chunk::new(crate::chunk::ChunkPos::new(0, 0)));
        let ceiling = crate::math::IVec3::new(6, 70, 6);
        w.set_block(ceiling, crate::block::STONE);
        let mut bat = crate::bat_native::roost(&w, ceiling).unwrap();
        let mut frame = Frame::default();
        let player = bat.pos - V(0., 2., 0.);
        frame.add(&bat, &w, player, 0., [1., 0.]);
        assert_eq!(frame.items[CAP].origin[3], 1.);
        for i in [6, 7] {
            let leg = frame.items[i * CAP];
            assert!((leg.origin[1] - 0.25 * leg.basis[2][1] - 70.).abs() < 0.0001);
        }
        assert!(frame.items[CAP].origin[1] < frame.items[0].origin[1]);
        let old = bat.pos;
        crate::bat_native::step(&mut bat, &w, player, true, 0.05);
        assert!(!bat.bat_roosting && bat.pos.y < old.y);
        let mut prev = frame.items[CAP].origin[1];
        for j in 1..=60 {
            frame.clear();
            frame.add(&bat, &w, player, j as f32 / 60., [1., 0.]);
            let face = frame.items[CAP];
            assert_eq!(face.origin[3], 0.);
            assert!((prev - face.origin[1]).abs() < 0.16);
            prev = face.origin[1];
        }
        assert!(prev > frame.items[0].origin[1]);
    }
    #[test]
    fn batch_and_lod() {
        let mut frame = Frame::default();
        for j in 0..50 {
            let h = j as f32 / 49.;
            assert!(frame.pose(
                V(0., 0., 0.),
                h,
                [1., 0.],
                0,
                Motion {
                    hang: h,
                    t: h * 10.,
                    ..Default::default()
                }
            ));
        }
        assert_eq!(frame.counts[0], [50; N]);
        assert!(frame.items.iter().all(|i| i
            .basis
            .iter()
            .flatten()
            .chain(&i.origin)
            .all(|v| v.is_finite())));
        assert_eq!(
            [
                level(6.8, 0),
                level(9., 0),
                level(9.7, 1),
                level(15., 1),
                level(8., 2)
            ],
            [0, 1, 1, 2, 1]
        );
    }
}
