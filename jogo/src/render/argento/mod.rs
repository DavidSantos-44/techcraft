//! Argento. Parent-local coordinates are right, forward, up.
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
    if d < 12. {
        0
    } else if d <= 26. {
        1
    } else {
        2
    }
}
fn facing(yaw: f32) -> Basis {
    let (s, c) = yaw.sin_cos();
    Basis(V(c, 0., -s), V(-s, 0., -c), V(0., 1., 0.))
}
const CAP: usize = 64;
fn joint(offset: Vec3, x: f32, y: f32, z: f32, scale: f32) -> Joint {
    let b = Basis::rotate(x.to_radians(), y.to_radians(), z.to_radians());
    Joint {
        offset,
        axes: Basis(b.0 * scale, b.1 * scale, b.2 * scale),
    }
}
const SCALE: f32 = 0.4;
const BACK: [(f32, f32); 8] = [
    (0.62, 0.26),
    (0.38, 0.29),
    (0.14, 0.30),
    (-0.10, 0.29),
    (-0.32, 0.27),
    (-0.52, 0.24),
    (-0.70, 0.21),
    (-0.85, 0.18),
];
fn pose(t: f32, phase: f32, w: f32, opening: f32) -> [Joint; N] {
    std::array::from_fn(|i| {
        let k = match i {
            0..=7 => i,
            8 | 9 => 0,
            10..=17 => 1 + (i - 10) / 2,
            _ => 7,
        };
        let (y, z) = BACK[k];
        let a = phase - k as f32 * 0.75;
        let wave = w * a.sin();
        let side = if i % 2 == 0 { 1. } else { -1. };
        let swing = side * w * (2. * phase - (k as f32 - 1.) * 0.9).sin();
        let yaw = match i {
            8 | 9 => 10. * wave + side * 7. * (t * 4.5).sin(),
            10..=17 => 26. * swing,
            18..=20 => 10. * wave + (19. - i as f32) * 6. * (t * 3. - phase).sin(),
            _ => 10. * wave,
        };
        let leg = (10..18).contains(&i);
        let bob = if leg {
            0.048 * (side * w * (2. * phase - (k as f32 - 1.) * 0.9).cos()).max(0.)
        } else {
            0.022 * w * (a - 0.35).cos().max(0.) + 0.009 * (1. - w) * (t * 2.9 - y).sin()
        };
        joint(
            V(0.045 * wave, y, z + bob),
            if i < 8 { opening * 9. } else { 0. },
            0.,
            yaw,
            SCALE,
        )
    })
}
#[derive(Clone, Copy, Default)]
struct Track {
    from: Option<Vec3>,
    born: Option<f32>,
    phase: f32,
    yaw: f32,
}
pub(super) struct Frame {
    items: Vec<Instance>,
    counts: [[usize; N]; 3],
    tracks: Vec<Track>,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            items: vec![Instance::zeroed(); 3 * N * CAP],
            counts: [[0; N]; 3],
            tracks: vec![Track::default(); CAP],
        }
    }
}
impl Frame {
    pub(super) fn clear(&mut self) {
        self.counts = [[0; N]; 3];
    }
    pub(super) fn reset(&mut self) {
        self.tracks.fill(Track::default());
        self.clear();
    }
    pub(super) fn emerge(&mut self, index: usize, time: f32) {
        self.tracks[index] = Track {
            born: Some(time),
            ..Default::default()
        };
    }
    pub(super) fn remove(&mut self, i: usize, last: usize) {
        self.tracks.swap(i, last);
        self.tracks[last] = Track::default();
    }
    // Masmorra moves every quarter second. Keep the interpolation visual only.
    pub(super) fn step(&mut self, fish: &[crate::masmorra::Peixe]) {
        for (s, g) in self.tracks.iter_mut().zip(fish) {
            if let Some(prev) = s.from {
                let d = g.pos - prev;
                s.phase = (s.phase + stride(d)).rem_euclid(std::f32::consts::TAU);
            }
            s.from = Some(g.pos);
        }
        self.tracks[fish.len()..].fill(Track::default());
    }
    pub(super) fn render(
        &mut self,
        i: usize,
        end: Vec3,
        eye: Vec3,
        t: f32,
        clock: f32,
        light: [f32; 2],
    ) {
        let s = &mut self.tracks[i];
        let mut start = s.from.unwrap_or(end);
        if (end - start).length() > 1.41 {
            start = end;
        }
        let d = end - start;
        let u = (clock * 4.).clamp(0., 1.);
        let moving = stride(d);
        if moving > 0. {
            s.yaw = (-d.x).atan2(-d.z);
        }
        let yaw = s.yaw;
        let phase = s.phase + moving * u;
        let opening = s.born.map_or(0., |b| (1. - (t - b) / 0.26).clamp(0., 1.));
        let pos = start + d * u - V(0., 0.18 * opening, 0.);
        self.add(pos, eye, t, light, yaw, phase, moving.min(1.), opening);
    }
    fn add(
        &mut self,
        pos: Vec3,
        eye: Vec3,
        t: f32,
        light: [f32; 2],
        yaw: f32,
        phase: f32,
        w: f32,
        opening: f32,
    ) {
        let l = lod((eye - pos).length());
        if self.counts[l][0] >= CAP {
            return;
        }
        let root = facing(yaw);
        for (i, p) in pose(t, phase, w, opening).into_iter().enumerate() {
            let b = root.chain(p.axes);
            let n = &mut self.counts[l][i];
            self.items[(l * N + i) * CAP + *n] = Instance {
                basis: [row(b.0, i as f32), row(b.1, light[0]), row(b.2, light[1])],
                origin: row(pos + root.map(p.offset * SCALE), t),
            };
            *n += 1;
        }
    }
}
fn stride(d: Vec3) -> f32 {
    d.x.hypot(d.z) * 10.
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn animation() {
        for j in 0..128 {
            let p = pose(0., j as f32 * 0.1, 1., 0.);
            for part in p {
                assert!(part.offset.length().is_finite() && part.axes.0.length().is_finite());
            }
            for i in (10..18).step_by(2) {
                assert_eq!(p[i].axes.0.y, -p[i + 1].axes.0.y);
            }
            assert_eq!(p[8].offset, p[0].offset);
            assert_eq!(p[20].offset, p[7].offset);
        }
        assert!((pose(0., 0.6, 1., 0.)[3].offset.x + 0.044859).abs() < 0.0001);
        assert_ne!(
            pose(0., 0., 0., 0.)[8].axes.0.y,
            pose(1., 0., 0., 0.)[8].axes.0.y
        );
    }
    #[test]
    fn interpolate() {
        let mut f = Frame::default();
        let o = V(0., 0., 0.);
        f.emerge(0, 0.);
        f.tracks[0].from = Some(o);
        f.render(0, V(0.95, 0., 0.), o, 1., 0.125, [1.; 2]);
        assert!((f.items[0].origin[0] - 0.475 - 0.62 * SCALE).abs() < 0.001);
        f.reset();
        assert!(f.tracks[0].born.is_none());
    }
    #[test]
    fn levels() {
        assert_eq!([11., 12., 26., 27.].map(lod), [0, 1, 1, 2]);
        let counts = [0, 1, 2].map(|l| {
            let mesh = sculpt::build(l);
            assert_eq!(mesh.spans.len(), N);
            assert!(mesh.spans.iter().all(|s| !s.is_empty()));
            mesh.indices.len() / 3
        });
        assert_eq!(counts[0], 11466);
        println!("Argento triangles {counts:?}");
        assert!(counts[0] > counts[1] && counts[1] > counts[2]);
    }
}
